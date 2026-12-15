//! Fixed-size protocols: the input thread never opens, decodes, scales or encodes files.
use crate::model::{Member, Stamp, bytes, show};
use crossbeam_channel::{Receiver, Sender, TryRecvError, bounded};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use ratatui::{
    Frame,
    crossterm::terminal,
    layout::{Rect, Size},
    widgets::{Block, Clear, Paragraph, Wrap},
};
use ratatui_image::{
    Image,
    picker::cap_parser::{Parser, QueryStdioOptions, Response},
    protocol::{Protocol, halfblocks::Halfblocks, iterm2::Iterm2, kitty::Kitty, sixel::Sixel},
};
use rustix::fs::{CWD, Mode as FileMode, OFlags, ResolveFlags, openat2};
use std::{
    collections::VecDeque,
    env,
    fs::{File, OpenOptions},
    hash::{BuildHasher, RandomState},
    io::{self, Cursor, IsTerminal, Read, Write},
    os::unix::fs::OpenOptionsExt,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

mod video;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewKind {
    Still,
    /// A frame at `percent` (one tile), or 2–4 evenly spaced frames.
    Video {
        tiles: u8,
        percent: u8,
    },
}

const DEBOUNCE: Duration = Duration::from_millis(115);
const MAX_INPUT: u64 = 32 << 20;
const MAX_PIXELS: u64 = 24_000_000;
const CACHE_BYTES: usize = 12 << 20;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Text,
    Blocks,
    Kitty,
    Sixel,
    Iterm2,
}

#[derive(Clone, Copy)]
struct Display {
    mode: Mode,
    cell: (u16, u16),
    tmux: bool,
}

impl Display {
    fn new(mode: &str) -> Self {
        let term = env::var("TERM").unwrap_or_default();
        let program = env::var("TERM_PROGRAM").unwrap_or_default();
        let tmux = env::var_os("TMUX").is_some() || term.starts_with("tmux") || program == "tmux";
        let mut display = Self {
            mode: Mode::Blocks,
            cell: (8, 16),
            tmux,
        };
        display.mode = match mode {
            "text" => Mode::Text,
            "kitty" => Mode::Kitty,
            "sixel" => Mode::Sixel,
            "iterm2" => Mode::Iterm2,
            "auto" if term == "dumb" => Mode::Text,
            "auto" if tmux || !term.starts_with("screen") => {
                let iterm = !tmux
                    && (matches!(program.as_str(), "iTerm.app" | "WezTerm")
                        || env::var_os("ITERM_SESSION_ID").is_some());
                let capabilities = probe(tmux).unwrap_or_default();
                display.cell = capabilities.cell.unwrap_or(display.cell);
                capabilities.preferred(iterm)
            }
            _ => Mode::Blocks,
        };
        if mode != "auto"
            && matches!(display.mode, Mode::Iterm2 | Mode::Sixel | Mode::Kitty)
            && let Ok(w) = terminal::window_size()
            && w.columns > 0
            && w.rows > 0
        {
            let cell = (w.width / w.columns, w.height / w.rows);
            if valid_cell(cell) {
                display.cell = cell;
            }
        }
        display
    }

    fn bounds(self, size: Size) -> (u32, u32) {
        let (w, h) = if self.mode == Mode::Blocks {
            (1, 2)
        } else {
            self.cell
        };
        (
            (u32::from(size.width) * u32::from(w)).min(640),
            (u32::from(size.height) * u32::from(h)).min(480),
        )
    }

    fn encode(self, image: DynamicImage) -> Option<Protocol> {
        let (w, h) = if self.mode == Mode::Blocks {
            (1, 2)
        } else {
            self.cell
        };
        let size = Size::new(
            (image.width() as u16).div_ceil(w),
            (image.height() as u16).div_ceil(h),
        );
        let protocol = match self.mode {
            Mode::Text => return None,
            Mode::Blocks => Protocol::Halfblocks(Halfblocks::new(image, size).ok()?),
            Mode::Kitty => {
                let id = (RandomState::new().hash_one(0u8) as u32).max(1);
                Protocol::Kitty(Kitty::new(image, size, id, self.tmux, false, false).ok()?)
            }
            Mode::Sixel => Protocol::Sixel(Sixel::new(image, size, self.tmux).ok()?),
            Mode::Iterm2 => Protocol::ITerm2(Iterm2::new(image, size, self.tmux).ok()?),
        };
        Some(protocol)
    }
}

#[derive(Default)]
struct Capabilities {
    kitty: bool,
    sixel: bool,
    cell: Option<(u16, u16)>,
}

impl Capabilities {
    fn preferred(&self, iterm: bool) -> Mode {
        if self.kitty {
            Mode::Kitty
        } else if iterm {
            Mode::Iterm2
        } else if self.sixel && self.cell.is_some() {
            Mode::Sixel
        } else {
            Mode::Blocks
        }
    }
}

fn valid_cell((w, h): (u16, u16)) -> bool {
    (1..=128).contains(&w) && (1..=256).contains(&h)
}

// Picker in ratatui-image 12 runs `tmux set ... allow-passthrough on`, even
// for halfblocks. Use the protocol parser directly; never change tmux settings.
fn probe(tmux: bool) -> io::Result<Capabilities> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() || terminal::is_raw_mode_enabled()?
    {
        return Ok(Capabilities::default());
    }
    let mut tty = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(OFlags::NONBLOCK.bits() as i32)
        .open("/dev/tty")?;
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = terminal::disable_raw_mode();
        }
    }
    terminal::enable_raw_mode()?;
    let _restore = Restore;
    let deadline = Instant::now() + Duration::from_millis(250);
    tty.write_all(Parser::query(tmux, QueryStdioOptions::default()).as_bytes())?;
    parse_probe(tty, deadline)
}

fn parse_probe(mut tty: impl Read, deadline: Instant) -> io::Result<Capabilities> {
    let mut caps = Capabilities::default();
    let mut parser = Parser::new();
    let mut byte = [0];
    let mut remaining = 2048;
    while remaining > 0 && Instant::now() < deadline {
        match tty.read(&mut byte) {
            Ok(0) => break,
            Ok(_) => remaining -= 1,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(3));
                continue;
            }
            Err(e) => return Err(e),
        }
        for response in parser.push(byte[0] as char) {
            match response {
                Response::Kitty => caps.kitty = true,
                Response::Sixel => caps.sixel = true,
                Response::CellSize(Some(cell)) if valid_cell(cell) => caps.cell = Some(cell),
                Response::Status => return Ok(caps),
                _ => {}
            }
        }
    }
    Ok(caps)
}

#[derive(Clone, PartialEq, Eq)]
struct Target {
    kind: PreviewKind,
    member: Member,
    size: Size,
}
struct Job {
    generation: u64,
    target: Target,
}
struct Output {
    generation: u64,
    status: String,
    protocol: Option<Protocol>,
}

pub struct Preview {
    pending: Sender<Job>,
    queued: Receiver<Job>,
    results: Receiver<Output>,
    generation: Arc<AtomicU64>,
    current: Option<Target>,
    ready: Option<Output>,
    display: Display,
    other: Option<Box<Preview>>,
    decoding_video: Arc<std::sync::atomic::AtomicBool>,
}

impl Preview {
    pub fn new(mode: &str) -> Self {
        Self::from_display(Display::new(mode))
    }

    fn from_display(display: Display) -> Self {
        let (pending, queued) = bounded(1);
        let (tx, results) = bounded(1);
        let jobs = queued.clone();
        let generation = Arc::new(AtomicU64::new(0));
        let active = generation.clone();
        let decoding_video = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let busy = decoding_video.clone();
        let _ = thread::Builder::new()
            .name("preview".into())
            .spawn(move || worker(display, jobs, tx, active, busy));
        Self {
            pending,
            queued,
            results,
            generation,
            current: None,
            ready: None,
            display,
            other: None,
            decoding_video,
        }
    }

    pub fn hide(&mut self) {
        if let Some(other) = &mut self.other {
            other.hide();
        }
        // The next Ratatui frame replaces the image cells (including Kitty
        // placeholders and Sixel/iTerm2 Skip cells) with ordinary cells.
        self.generation.fetch_add(1, Ordering::Relaxed);
        self.current = None;
        self.ready = None;
        let _ = self.queued.try_recv();
    }

    pub fn changed(&mut self) -> bool {
        self.poll() | self.other.as_mut().is_some_and(|other| other.poll())
    }

    fn poll(&mut self) -> bool {
        let generation = self.generation.load(Ordering::Relaxed);
        match self.results.try_recv() {
            Ok(out) if self.current.is_some() && generation == out.generation => {
                self.ready = Some(out);
                true
            }
            Err(TryRecvError::Disconnected) if self.current.is_some() && self.ready.is_none() => {
                self.ready = Some(Output {
                    generation,
                    status: "Preview worker unavailable".into(),
                    protocol: None,
                });
                true
            }
            _ => false,
        }
    }

    pub fn draw(&mut self, frame: &mut Frame, area: Rect, member: Option<&Member>) {
        self.draw_kind(frame, area, member, PreviewKind::Still);
    }

    pub fn compare(&mut self, frame: &mut Frame, area: Rect, left: &Member, right: &Member) {
        let half = area.width / 2;
        self.draw_one(
            frame,
            Rect::new(area.x, area.y, half, area.height),
            Some(left),
            PreviewKind::Still,
        );
        let other = self
            .other
            .get_or_insert_with(|| Box::new(Self::from_display(self.display)));
        other.draw(
            frame,
            Rect::new(area.x + half, area.y, area.width - half, area.height),
            Some(right),
        );
    }

    pub fn draw_kind(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        member: Option<&Member>,
        kind: PreviewKind,
    ) {
        if let Some(other) = &mut self.other {
            other.hide();
        }
        self.draw_one(frame, area, member, kind);
    }

    fn draw_one(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        member: Option<&Member>,
        kind: PreviewKind,
    ) {
        frame.render_widget(Clear, area);
        let block = Block::bordered().title(format!(" Preview · {:?} ", self.display.mode));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let Some(member) = member.filter(|_| !inner.is_empty()) else {
            self.hide();
            frame.render_widget(Paragraph::new("Select a file"), inner);
            return;
        };
        let path_rows = (inner.height / 5).clamp(1, 5);
        let path = Rect::new(inner.x, inner.y, inner.width, path_rows);
        frame.render_widget(
            Paragraph::new(show(&member.path)).wrap(Wrap { trim: false }),
            path,
        );
        let info = Rect::new(
            inner.x,
            path.bottom(),
            inner.width,
            inner.height.saturating_sub(path_rows).min(3),
        );
        let image = Rect::new(
            inner.x,
            info.bottom(),
            inner.width,
            inner.bottom() - info.bottom(),
        );
        let size = Size::new(image.width.min(256), image.height.min(128));
        if !self
            .current
            .as_ref()
            .is_some_and(|t| t.kind == kind && t.size == size && t.member == *member)
        {
            self.hide();
            let generation = self.generation.load(Ordering::Relaxed);
            let target = Target {
                kind,
                member: member.clone(),
                size,
            };
            let _ = self.pending.try_send(Job {
                generation,
                target: target.clone(),
            });
            self.current = Some(target);
        }
        let (sec, ns) = member.stamp.mtime;
        let modified = chrono::DateTime::from_timestamp(sec, ns as u32)
            .map(|t| t.format("%Y-%m-%d %H:%M:%S UTC").to_string())
            .unwrap_or_else(|| sec.to_string());
        let status = self.ready.as_ref().map_or("Loading…", |r| &r.status);
        let role = if member.reference {
            " · protected"
        } else {
            ""
        };
        frame.render_widget(
            Paragraph::new(format!(
                "{}{}\n{}\n{}",
                bytes(member.stamp.size),
                role,
                modified,
                status
            )),
            info,
        );
        if let Some(protocol) = self.ready.as_ref().and_then(|r| r.protocol.as_ref()) {
            let s = protocol.size();
            let centered = Rect::new(
                image.x + image.width.saturating_sub(s.width) / 2,
                image.y + image.height.saturating_sub(s.height) / 2,
                s.width.min(image.width),
                s.height.min(image.height),
            );
            frame.render_widget(Image::new(protocol), centered);
        }
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.hide();
        // Let the worker kill and reap an active video helper before the
        // main process exits. Never wait indefinitely for filesystem I/O.
        let start = Instant::now();
        while self.decoding_video.load(Ordering::Acquire)
            && start.elapsed() < Duration::from_secs(1)
        {
            thread::sleep(Duration::from_millis(10));
        }
    }
}

fn worker(
    display: Display,
    jobs: Receiver<Job>,
    results: Sender<Output>,
    active: Arc<AtomicU64>,
    busy: Arc<std::sync::atomic::AtomicBool>,
) {
    let mut cache = Cache::default();
    while let Ok(mut job) = jobs.recv() {
        while let Ok(newer) = jobs.recv_timeout(DEBOUNCE) {
            job = newer;
        }
        let cancelled = || active.load(Ordering::Relaxed) != job.generation;
        if cancelled() {
            continue;
        }
        busy.store(
            matches!(job.target.kind, PreviewKind::Video { .. }),
            Ordering::Release,
        );
        let (status, protocol) = match load_active(display, &job.target, &mut cache, &cancelled) {
            Ok(value) => value,
            Err(message) => (message.to_owned(), None),
        };
        busy.store(false, Ordering::Release);
        if cancelled() {
            continue;
        }
        if results
            .send(Output {
                generation: job.generation,
                status,
                protocol,
            })
            .is_err()
        {
            break;
        }
    }
}

// Cache pixels, not protocols: Kitty's one-shot transmission flag belongs
// to one presentation, and a terminal can evict an old image at any time.
struct Thumbnail {
    kind: PreviewKind,
    stamp: Stamp,
    size: Size,
    details: String,
    image: DynamicImage,
}
#[derive(Default)]
struct Cache(VecDeque<Thumbnail>);
impl Cache {
    fn insert(&mut self, item: Thumbnail) {
        self.0.push_front(item);
        while self.0.len() > 24
            || self
                .0
                .iter()
                .map(|t| t.image.as_bytes().len())
                .sum::<usize>()
                > CACHE_BYTES
        {
            self.0.pop_back();
        }
    }
}

fn checked_file(member: &Member) -> io::Result<File> {
    let fd = openat2(
        CWD,
        &member.path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NOCTTY,
        FileMode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?;
    let file = File::from(fd);
    let meta = file.metadata()?;
    if !meta.is_file() || Stamp::from_meta(&meta) != member.stamp {
        return Err(io::Error::other("File changed"));
    }
    Ok(file)
}

type Loaded = Result<(String, Option<Protocol>), &'static str>;
#[cfg(test)]
fn load(display: Display, target: &Target, cache: &mut Cache) -> Loaded {
    load_active(display, target, cache, &|| false)
}

fn load_active(
    display: Display,
    target: &Target,
    cache: &mut Cache,
    cancelled: &dyn Fn() -> bool,
) -> Loaded {
    let member = &target.member;
    let stamp = &member.stamp;
    if target.kind == PreviewKind::Still && stamp.size > MAX_INPUT {
        return Err("File exceeds preview limit");
    }
    let file = checked_file(member).map_err(|_| "Unavailable or changed")?;
    let thumb = if let Some(pos) = cache
        .0
        .iter()
        .position(|t| t.kind == target.kind && t.stamp == *stamp && t.size == target.size)
    {
        cache.0.remove(pos).unwrap()
    } else if let PreviewKind::Video { tiles, percent } = target.kind {
        let bounds = display.bounds(target.size);
        let (details, image) = video::sheet(
            &file,
            bounds,
            display.mode == Mode::Text,
            tiles,
            percent,
            cancelled,
        )?;
        let Some(image) = image else {
            checked_file(member).map_err(|_| "Unavailable or changed")?;
            return Ok((details, None));
        };
        Thumbnail {
            kind: target.kind,
            stamp: stamp.clone(),
            size: target.size,
            details,
            image,
        }
    } else {
        // Reject unrelated files after a signature read, especially on a NAS.
        let mut data = vec![0; stamp.size.min(64) as usize];
        (&file).read_exact(&mut data).map_err(|_| "Read failed")?;
        let format = match image::guess_format(&data) {
            Ok(
                f @ (ImageFormat::Png
                | ImageFormat::Jpeg
                | ImageFormat::Gif
                | ImageFormat::Bmp
                | ImageFormat::Tiff
                | ImageFormat::WebP),
            ) => f,
            _ => return Err("Not a supported image"),
        };
        let remaining = stamp.size + 1 - data.len() as u64;
        data.reserve_exact(remaining as usize);
        (&file)
            .take(remaining)
            .read_to_end(&mut data)
            .map_err(|_| "Read failed")?;
        if data.len() as u64 != stamp.size
            || file.metadata().map(|m| Stamp::from_meta(&m)).ok().as_ref() != Some(stamp)
        {
            return Err("File changed");
        }
        let mut reader = ImageReader::with_format(Cursor::new(data), format);
        let mut limits = Limits::default();
        limits.max_image_width = Some(16384);
        limits.max_image_height = Some(16384);
        limits.max_alloc = Some(128 << 20);
        reader.limits(limits.clone());
        let mut decoder = reader
            .into_decoder()
            .map_err(|_| "Corrupt or oversized image")?;
        let (w, h) = decoder.dimensions();
        let details = format!("{format:?} · {w}×{h}");
        if display.mode == Mode::Text || target.size.width == 0 || target.size.height == 0 {
            return Ok((details, None));
        }
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS {
            return Ok((format!("{details} · size limit"), None));
        }
        limits
            .reserve(decoder.total_bytes())
            .map_err(|_| "Decode limit")?;
        decoder.set_limits(limits).map_err(|_| "Decode limit")?;
        let original = DynamicImage::from_decoder(decoder).map_err(|_| "Corrupt image")?;
        let (x, y) = display.bounds(target.size);
        let image = original.thumbnail(x.min(w), y.min(h)).into_rgba8().into();
        Thumbnail {
            kind: target.kind,
            stamp: stamp.clone(),
            size: target.size,
            details,
            image,
        }
    };
    let protocol = display.encode(thumb.image.clone());
    let mut details = thumb.details.clone();
    if protocol.is_none() {
        details.push_str(" · text fallback");
    }
    checked_file(member).map_err(|_| "Unavailable or changed")?;
    if cancelled() {
        return Err("Cancelled");
    }
    cache.insert(thumb);
    Ok((details, protocol))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend, buffer::Buffer, widgets::Widget};
    use std::{fs, os::unix::fs::symlink, path::Path};

    fn target(path: &Path) -> Target {
        Target {
            kind: PreviewKind::Still,
            member: Member {
                path: path.into(),
                stamp: Stamp::read(path).unwrap(),
                reference: false,
            },
            size: Size::new(18, 9),
        }
    }

    fn fixture(path: &Path) -> Target {
        let img = image::RgbImage::from_fn(81, 37, |x, y| image::Rgb([x as u8, y as u8, 120]));
        img.save_with_format(path, ImageFormat::Png).unwrap();
        target(path)
    }

    #[test]
    fn probe_selects_only_confirmed_protocols_and_has_a_deadline() {
        let deadline = Instant::now() + Duration::from_secs(2);
        for (response, expected) in [
            ("\x1b_Gi=31;OK\x1b\\\x1b[0n", Mode::Kitty),
            ("\x1b[?64;4c\x1b[6;16;8t\x1b[0n", Mode::Sixel),
            ("\x1b[?64;4c\x1b[6;0;0t\x1b[0n", Mode::Blocks),
            ("\x1b[0n\x1b_Gi=31;OK\x1b\\", Mode::Blocks),
        ] {
            assert_eq!(
                parse_probe(response.as_bytes(), deadline)
                    .unwrap()
                    .preferred(false),
                expected
            );
        }
        assert_eq!(
            parse_probe(io::repeat(0), Instant::now())
                .unwrap()
                .preferred(false),
            Mode::Blocks
        );
        assert_eq!(
            parse_probe(io::repeat(0), deadline)
                .unwrap()
                .preferred(false),
            Mode::Blocks
        );
        assert!(Instant::now() < deadline);
    }

    #[test]
    fn real_encoders_scale_and_send_inline_and_clear_via_diff() {
        let dir = tempfile::tempdir().unwrap();
        let t = fixture(&dir.path().join("unnamed"));
        let area = Rect::new(0, 0, t.size.width, t.size.height);
        for (mode, token) in [
            ("kitty", "t=d"),
            ("sixel", "\x1bP"),
            ("iterm2", "File=inline=1"),
            ("blocks", ""),
        ] {
            let mut display = Display::new(mode);
            display.tmux = false;
            let (details, protocol) = load(display, &t, &mut Cache::default()).unwrap();
            assert_eq!(details, "Png · 81×37");
            let protocol = protocol.unwrap();
            assert!(protocol.size().width <= area.width && protocol.size().height <= area.height);
            let blank = Buffer::empty(area);
            let mut buf = blank.clone();
            Image::new(&protocol).render(area, &mut buf);
            assert!(buf[(0, 0)].symbol().contains(token), "{mode}");
            assert!(!buf[(0, 0)].symbol().contains("t=s"));
            assert_eq!(
                buf.diff(&blank).len(),
                protocol.size().width as usize * protocol.size().height as usize,
                "{mode}"
            );
        }
        let (details, protocol) = load(Display::new("text"), &t, &mut Cache::default()).unwrap();
        assert_eq!(details, "Png · 81×37");
        assert!(protocol.is_none());
    }

    #[test]
    fn cache_checks_version_size_and_substitution_before_reuse() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("image");
        let mut t = fixture(&path);
        let mut cache = Cache::default();
        let display = Display::new("blocks");
        for _ in 0..2 {
            load(display, &t, &mut cache).unwrap();
        }
        assert_eq!(cache.0.len(), 1);
        t.size.width -= 1;
        load(display, &t, &mut cache).unwrap();
        assert_eq!(cache.0.len(), 2);
        fs::write(&path, b"not an image").unwrap();
        assert_eq!(
            load(display, &t, &mut cache).err(),
            Some("Unavailable or changed")
        );
        assert_eq!(
            load(display, &target(&path), &mut cache).err(),
            Some("Not a supported image")
        );
        let moved = dir.path().join("original");
        fs::rename(&path, &moved).unwrap();
        symlink(&moved, &path).unwrap();
        let mut link = target(&moved);
        link.member.path = path;
        assert!(checked_file(&link.member).is_err());
        let alias = dir.path().join("alias");
        symlink(dir.path(), &alias).unwrap();
        link.member.path = alias.join("original");
        assert!(checked_file(&link.member).is_err());
    }

    #[test]
    fn corrupt_oversized_and_cache_limits() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("broken");
        fs::write(&path, b"\x89PNG\r\n\x1a\n").unwrap();
        let display = Display::new("blocks");
        let mut cache = Cache::default();
        assert_eq!(
            load(display, &target(&path), &mut cache).err(),
            Some("Corrupt or oversized image")
        );
        File::create(&path).unwrap().set_len(MAX_INPUT + 1).unwrap();
        let t = target(&path);
        assert_eq!(
            load(display, &t, &mut cache).err(),
            Some("File exceeds preview limit")
        );
        for _ in 0..16 {
            cache.insert(Thumbnail {
                kind: PreviewKind::Still,
                stamp: t.member.stamp.clone(),
                size: t.size,
                details: String::new(),
                image: DynamicImage::new_rgba8(640, 480),
            });
        }
        assert_eq!(cache.0.len(), CACHE_BYTES / (640 * 480 * 4));
    }

    #[test]
    fn video_sheet_seek_cache_and_text_fallback() {
        use std::process::Command;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("movie.mp4");
        crate::child::capture(
            Command::new("ffmpeg")
                .env_remove("FFREPORT")
                .args([
                    "-nostdin",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=s=80x48:r=8:d=2",
                    "-threads",
                    "1",
                    "-c:v",
                    "mpeg4",
                ])
                .arg(&path),
            || false,
            Duration::from_secs(5),
            1024,
        )
        .unwrap();
        let mut t = target(&path);
        let mut cache = Cache::default();
        let display = Display::new("blocks");
        assert_eq!(
            load(display, &t, &mut cache).err(),
            Some("Not a supported image")
        );
        t.kind = PreviewKind::Video {
            tiles: 4,
            percent: 0,
        };
        let (details, protocol) = load(Display::new("text"), &t, &mut cache).unwrap();
        assert_eq!(details, "mpeg4 · 80×48 · 2.0s");
        assert!(protocol.is_none() && cache.0.is_empty());
        // Let capture spawn the probe before invalidating its generation.
        let started = std::cell::Cell::new(false);
        assert_eq!(
            load_active(display, &t, &mut cache, &|| started.replace(true)).err(),
            Some("Cancelled")
        );
        assert!(load(display, &t, &mut cache).unwrap().1.is_some());
        let sheet = cache.0[0].image.to_rgb8();
        for (x, y) in [(0, 0), (9, 0), (0, 9), (9, 9)] {
            assert!(
                image::imageops::crop_imm(&sheet, x, y, 9, 9)
                    .to_image()
                    .as_raw()
                    .iter()
                    .any(|&v| v > 0)
            );
        }
        for percent in [0, 100, 0] {
            t.kind = PreviewKind::Video { tiles: 1, percent };
            assert!(load(display, &t, &mut cache).unwrap().1.is_some());
        }
        assert_eq!(cache.0.len(), 3);
        assert_ne!(cache.0[0].image, cache.0[1].image);
        let mut terminal = Terminal::new(TestBackend::new(60, 20)).unwrap();
        let mut preview = Preview::new("blocks");
        for tiles in [2, 3] {
            let kind = PreviewKind::Video { tiles, percent: 0 };
            terminal
                .draw(|f| preview.draw_kind(f, f.area(), Some(&t.member), kind))
                .unwrap();
            assert!(preview.ready.is_none());
            let deadline = Instant::now() + Duration::from_secs(10);
            while !preview.changed() {
                assert!(Instant::now() < deadline);
                thread::sleep(Duration::from_millis(5));
            }
            assert!(preview.ready.as_ref().unwrap().protocol.is_some());
        }
        assert_eq!(Stamp::read(&path).unwrap(), t.member.stamp);
        fs::write(&path, b"changed").unwrap();
        assert_eq!(
            load(display, &t, &mut cache).err(),
            Some("Unavailable or changed")
        );
    }

    #[test]
    fn async_draw_ignores_late_results_after_resize_navigation_and_hide() {
        let dir = tempfile::tempdir().unwrap();
        let first = fixture(&dir.path().join("first"));
        let second = fixture(&dir.path().join("second\x1b"));
        let mut terminal = Terminal::new(TestBackend::new(60, 20)).unwrap();
        let mut preview = Preview::new("blocks");
        let mut draw = |p: &mut Preview, width, member| {
            terminal
                .draw(|f| p.draw(f, Rect::new(0, 0, width, 20), Some(member)))
                .unwrap();
        };
        draw(&mut preview, 60, &first.member);
        let deadline = Instant::now() + Duration::from_secs(4);
        while preview.results.is_empty() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        }
        draw(&mut preview, 48, &first.member);
        assert!(!preview.changed());
        draw(&mut preview, 48, &second.member);
        assert!(preview.ready.is_none());
        while !preview.changed() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        }
        draw(&mut preview, 48, &second.member);
        assert!(preview.ready.as_ref().unwrap().protocol.is_some());
        assert!(
            terminal
                .backend()
                .buffer()
                .content
                .iter()
                .all(|c| !c.symbol().contains('\x1b'))
        );
        preview.hide();
        assert!(preview.ready.is_none() && preview.current.is_none());
    }
}

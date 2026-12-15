//! Seek only in the pinned local file; never give a decoder the reviewed path.
use crate::child::capture;
use image::{DynamicImage, RgbImage, imageops};
use rustix::{
    io::{FdFlags, fcntl_dupfd_cloexec, fcntl_setfd},
    process::{Resource, Rlimit, getrlimit, setrlimit},
};
use serde_json::Value;
use std::{
    fs::File,
    io,
    os::{fd::AsRawFd, unix::process::CommandExt},
    process::Command,
    time::{Duration, Instant},
};

const BUDGET: Duration = Duration::from_secs(8);
// Exclude playlists, image sequences and other indirect demuxers as well as
// denying all network protocols. Use the complete FFmpeg demuxer alias lists.
const FORMATS: &str =
    "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm,avi,asf,mpeg,mpegts,flv,ogg,mxf,rm,dv,yuv4mpegpipe";
const UNSUPPORTED: &str = "Unsupported video/codec or corrupt file";

type Result<T> = std::result::Result<T, &'static str>;

struct Decoder<'a> {
    file: &'a File,
    deadline: Instant,
    cancelled: &'a dyn Fn() -> bool,
}

impl Decoder<'_> {
    fn run(&self, cmd: &mut Command, frame: Option<(f64, &str)>, limit: usize) -> Result<Vec<u8>> {
        let probe = cmd.get_program() == "ffprobe";
        let fd = fcntl_dupfd_cloexec(self.file, 3).map_err(|_| "Cannot pin video")?;
        cmd.env_remove("FFREPORT").args([
            "-v",
            "error",
            "-max_alloc",
            "134217728",
            "-protocol_whitelist",
            "file",
            "-format_whitelist",
            FORMATS,
            "-probesize",
            "4194304",
            "-analyzeduration",
            "3000000",
            "-threads",
            "1",
            "-max_pixels",
            "24000000",
        ]);
        if let Some((seconds, _)) = frame {
            cmd.args(["-ss", &format!("{seconds:.6}")]);
        }
        cmd.arg("-i")
            .arg(format!("/proc/self/fd/{}", fd.as_raw_fd()));
        if let Some((_, filter)) = frame {
            cmd.args([
                "-map",
                "0:V:0",
                "-vf",
                filter,
                "-frames:v",
                "1",
                "-threads",
                "1",
                "-f",
                "rawvideo",
                "pipe:1",
            ]);
        }
        let cap = Some(
            getrlimit(Resource::As)
                .current
                .unwrap_or(u64::MAX)
                .min(2 << 30),
        );
        // SAFETY: only async-signal-safe descriptor/limit syscalls after fork;
        // no allocation or parent-wide inheritable descriptor window.
        unsafe {
            cmd.pre_exec(move || {
                fcntl_setfd(&fd, FdFlags::empty())?;
                setrlimit(
                    Resource::As,
                    Rlimit {
                        current: cap,
                        maximum: cap,
                    },
                )?;
                setrlimit(
                    Resource::Core,
                    Rlimit {
                        current: Some(0),
                        maximum: Some(0),
                    },
                )?;
                Ok(())
            });
        }
        let remaining = self
            .deadline
            .checked_duration_since(Instant::now())
            .ok_or("Video preview timed out")?;
        capture(cmd, self.cancelled, remaining, limit).map_err(|e| {
            if (self.cancelled)() {
                "Cancelled"
            } else if e
                .downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::NotFound)
            {
                if probe {
                    "ffprobe not installed"
                } else {
                    "ffmpeg not installed"
                }
            } else if Instant::now() >= self.deadline {
                "Video preview timed out"
            } else {
                UNSUPPORTED
            }
        })
    }
}

pub(super) fn sheet(
    file: &File,
    (width, height): (u32, u32),
    text: bool,
    tiles: u8,
    percent: u8,
    cancelled: &dyn Fn() -> bool,
) -> Result<(String, Option<DynamicImage>)> {
    if !(1..=4).contains(&tiles) || (tiles == 1 && percent > 100) {
        return Err("Invalid video preview settings");
    }
    let decoder = Decoder {
        file,
        deadline: Instant::now() + BUDGET,
        cancelled,
    };
    let mut probe = Command::new("ffprobe");
    probe.args([
        "-select_streams",
        "V:0",
        "-show_entries",
        "stream=codec_name,width,height,duration,avg_frame_rate:format=duration",
        "-of",
        "json",
    ]);
    let info: Value =
        serde_json::from_slice(&decoder.run(&mut probe, None, 16384)?).map_err(|_| UNSUPPORTED)?;
    let stream = &info["streams"][0];
    let w = stream["width"].as_u64().ok_or(UNSUPPORTED)?;
    let h = stream["height"].as_u64().ok_or(UNSUPPORTED)?;
    if w == 0 || h == 0 || w.saturating_mul(h) > super::MAX_PIXELS {
        return Err("Unsupported video codec or size");
    }
    let codec = stream["codec_name"].as_str().ok_or(UNSUPPORTED)?;
    let duration = [&stream["duration"], &info["format"]["duration"]]
        .into_iter()
        .find_map(|v| {
            v.as_str()?
                .parse::<f64>()
                .ok()
                .filter(|s| *s > 0. && s.is_finite())
        });
    let mut details = format!("{codec} · {w}×{h}");
    let Some(duration) = duration else {
        return Ok((format!("{details} · duration unknown"), None));
    };
    details.push_str(&format!(" · {duration:.1}s"));
    let cols = u32::from(tiles.min(2));
    let rows = u32::from(tiles).div_ceil(cols);
    let (x, y) = (width / cols, height / rows);
    if text || x == 0 || y == 0 {
        return Ok((details, None));
    }
    // Accurate seeking discards frames before the requested timestamp, so
    // cap even a 100% request at the estimated start of the final frame.
    let frame_time = stream["avg_frame_rate"]
        .as_str()
        .and_then(|r| r.split_once('/'))
        .and_then(|(n, d)| Some(d.parse::<f64>().ok()? / n.parse::<f64>().ok()?))
        .filter(|s| *s > 0. && s.is_finite())
        .unwrap_or(0.1);
    let mut sheet = RgbImage::new(x * cols, y * rows);
    for i in 0..u32::from(tiles) {
        let fraction = if tiles == 1 {
            f64::from(percent) / 100.
        } else {
            (f64::from(i) + 0.5) / f64::from(tiles)
        };
        let seek = (duration * fraction).min((duration - frame_time - 0.001).max(0.));
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-nostdin", "-filter_threads", "1"]);
        // Output options must follow the input. Raw RGB keeps the byte cap
        // exact and avoids another untrusted image decoder in the UI process.
        let filter = format!(
            "scale={x}:{y}:force_original_aspect_ratio=decrease,format=rgb24,pad={x}:{y}:(ow-iw)/2:(oh-ih)/2"
        );
        let limit = (x * y * 3) as usize;
        let pixels = decoder.run(&mut cmd, Some((seek, &filter)), limit)?;
        let frame = RgbImage::from_raw(x, y, pixels).ok_or(UNSUPPORTED)?;
        imageops::replace(
            &mut sheet,
            &frame,
            (i % cols * x).into(),
            (i / cols * y).into(),
        );
    }
    Ok((details, Some(sheet.into())))
}

//! Transform private copies only. Never hand a decoder an original as
//! writable output. Publication uses the already-open source directory.
mod jxl;

use super::*;
use crate::{child, model::OptimizeOptions};
use czkawka_core::tools::{
    exif_remover::core::{clean_exif_tags, exif_tag_group_to_string},
    video_optimizer::{HardwareEncoder, NoiseReductionMethod, VideoCodec},
};
use little_exif::{exif_tag::ExifTag, filetype::FileExtension, metadata::Metadata};
use std::{io::BufReader, os::unix::fs::FileExt, process::Command, time::Duration};

fn encoding(s: OptimizeOptions) -> (VideoCodec, HardwareEncoder) {
    use HardwareEncoder::*;
    (
        s.video_codec(),
        [None, Nvenc, Vaapi, Qsv, VideoToolbox, Amf][s.encoder],
    )
}

pub(super) fn summary(s: OptimizeOptions) -> String {
    let (codec, encoder) = encoding(s);
    let output = if s.automatic() {
        "automatic codec and quality".into()
    } else {
        format!(
            "{codec:?} / {} · quality {}{}",
            if encoder == HardwareEncoder::None {
                "software"
            } else {
                encoder.as_display_name()
            },
            s.quality,
            s.encoding_preset()
                .map_or_else(String::new, |v| format!(" · {v}"))
        )
    };
    format!(
        "MP4 · {output} · {} · {} · {}",
        if s.resize {
            format!("max {}×{}", s.width, s.height)
        } else {
            "keep scale".into()
        },
        if s.denoise {
            format!("denoise {}", s.strength)
        } else {
            "no denoise".into()
        },
        if s.smaller {
            "require smaller"
        } else {
            "may grow"
        }
    )
}

pub(super) fn destination(source: &Member, finding: &Finding) -> Result<(PathBuf, bool)> {
    let path = &source.path;
    let (dest, replace) = match finding {
        Finding::Exif { replace, .. } => {
            ensure!(
                source.stamp.size <= 128 << 20,
                "image over 128 MiB validation limit"
            );
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .context("no image extension")?;
            ensure!(
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "jpg" | "jpeg" | "jfif" | "png" | "webp" | "tif" | "tiff" | "jxl"
                ),
                "cannot independently verify this image format"
            );
            (
                path.with_extension(format!("czkawka_cleaned_exif.{ext}")),
                *replace,
            )
        }
        Finding::Video { options: s, .. } => {
            s.validate()?;
            ensure!(
                !s.replace
                    || path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4")),
                "only MP4 can be replaced; choose separate output"
            );
            ensure!(
                s.automatic() || s.codec > 1 || s.quality <= 51,
                "H264/H265 quality must be 0..51"
            );
            let suffix = [
                "czkawka_optimized.mp4",
                "czkawka_cropped_blackbars.mp4",
                "czkawka_cropped_staticcontent.mp4",
            ][s.mode];
            (path.with_extension(suffix), s.replace)
        }
        _ => bail!("missing modification evidence"),
    };
    if replace {
        ensure!(source.stamp.links == 1, "cannot replace a shared inode");
        Ok((path.clone(), true))
    } else {
        Ok((dest, false))
    }
}

fn image_limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(256 << 20);
    limits
}

fn pixels(path: &Path) -> Result<blake3::Hash> {
    let mut reader = image::ImageReader::open(path)?.with_guessed_format()?;
    let limits = image_limits();
    // Do not validate just the first frame and silently lose other images.
    let open = || File::open(path).map(BufReader::new);
    let single = match reader.format() {
        Some(image::ImageFormat::Png) => {
            !image::codecs::png::PngDecoder::with_limits(open()?, limits.clone())?.is_apng()?
        }
        Some(image::ImageFormat::WebP) => {
            !image::codecs::webp::WebPDecoder::new(open()?)?.has_animation()
        }
        Some(image::ImageFormat::Tiff) => !tiff::decoder::Decoder::new(open()?)?.more_images(),
        Some(image::ImageFormat::Jpeg) => true,
        _ => false,
    };
    ensure!(single, "requires a supported single-image file");
    reader.limits(limits);
    let image = reader
        .decode()
        .context("image cannot be independently decoded")?;
    let mut h = blake3::Hasher::new();
    h.update(&image.width().to_le_bytes());
    h.update(&image.height().to_le_bytes());
    h.update(&[
        image.color().bits_per_pixel() as u8,
        image.color().channel_count(),
    ]);
    h.update(image.as_bytes());
    Ok(h.finalize())
}

fn inspect_image(path: &Path, stop: &Stop) -> Result<(Vec<ExifTag>, blake3::Hash)> {
    running(stop)?;
    let data = fs::read(path)?;
    std::panic::catch_unwind(|| -> Result<_> {
        // Private stage names carry no extension. Validate the actual format
        // on both sides of the edit, not just the reviewed filename.
        let ext = FileExtension::auto_detect(&mut io::Cursor::new(&data))
            .context("unknown image format")?;
        let jxl = if ext == FileExtension::JXL {
            Some(jxl::pixels(&data, stop).context("JPEG XL validation failed")?)
        } else {
            None
        };
        let meta = Metadata::new_from_vec(&data, ext)?;
        drop(data);
        let digest = match jxl {
            Some(digest) => digest,
            None => pixels(path)?,
        };
        Ok(((&meta).into_iter().cloned().collect(), digest))
    })
    .map_err(|_| anyhow::anyhow!("image or EXIF validation failed"))?
}

fn clean_tags(path: &Path, tags: &[(u16, String)], stop: &Stop) -> Result<()> {
    let key = |t: &ExifTag| (t.as_u16(), exif_tag_group_to_string(t.get_group()));
    let (mut retained, digest) = inspect_image(path, stop)?;
    ensure!(
        !tags.is_empty()
            && tags
                .iter()
                .all(|t| retained.iter().any(|entry| key(entry) == *t)),
        "EXIF selection changed"
    );
    retained.retain(|entry| !tags.contains(&key(entry)));
    running(stop)?;
    let count = clean_exif_tags(path.to_str().context("invalid stage path")?, tags, true)
        .map_err(anyhow::Error::msg)?;
    ensure!(count > 0, "no tags removed");
    let (after, output_digest) = inspect_image(path, stop)?;
    ensure!(
        after.iter().all(|entry| !tags.contains(&key(entry))),
        "requested tags still present"
    );
    // Match retained values, not just tag IDs. Never put the values in logs.
    for entry in retained {
        ensure!(
            after.contains(&entry),
            "retained EXIF tag changed or missing"
        );
    }
    ensure!(
        digest == output_digest,
        "decoded pixels or image data changed"
    );
    Ok(())
}

#[derive(serde::Deserialize)]
struct Probe {
    streams: Vec<Stream>,
    format: Format,
}
#[derive(serde::Deserialize)]
struct Format {
    duration: String,
}
#[derive(serde::Deserialize)]
struct Stream {
    codec_type: String,
    codec_name: String,
    nb_read_packets: String,
    width: Option<u32>,
    height: Option<u32>,
}

fn local_command(tool: &str, stage: &File) -> Command {
    let mut cmd = Command::new(tool);
    // chdir happens before exec closes the inherited directory descriptor.
    // The encoder sees only fixed relative names inside our pinned stage.
    cmd.current_dir(fdpath(stage));
    cmd.env_remove("FFREPORT").args([
        "-v",
        "error",
        "-protocol_whitelist",
        "file",
        "-format_whitelist",
        "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm,avi,mpegts,mpeg,flv,ogg,asf",
    ]);
    cmd
}

fn probe(stage: &File, path: &Path, stop: &Stop) -> Result<Probe> {
    let data = child::capture(
        local_command("ffprobe", stage)
            .args([
                "-count_packets",
                "-show_entries",
                "format=duration:stream=codec_type,codec_name,width,height,nb_read_packets",
                "-of",
                "json",
            ])
            .arg(name(path)),
        || stop.load(Ordering::Relaxed),
        Duration::from_secs(1800),
        256 << 10,
    )?;
    let p: Probe = serde_json::from_slice(&data)?;
    ensure!(
        p.streams.iter().filter(|s| s.codec_type == "video").count() == 1
            && p.streams
                .iter()
                .all(|s| matches!(s.codec_type.as_str(), "audio" | "video")),
        "requires one video and optional audio; additional streams would be lost"
    );
    Ok(p)
}

fn transcode(
    stage: &File,
    input: &Path,
    output: &Path,
    finding: &Finding,
    worker: &Worker,
) -> Result<Stamp> {
    let Finding::Video {
        options: s,
        crop,
        dimensions,
    } = finding
    else {
        bail!("no video settings")
    };
    let stop = &worker.stop;
    let _ = worker.progress.try_send("Checking input streams".into());
    let before = probe(stage, input, stop)?;
    let input_name = name(input);
    let output_name = name(output);
    let original = before
        .streams
        .iter()
        .find(|s| s.codec_type == "video")
        .unwrap();
    ensure!(
        (original.width, original.height) == (Some(dimensions.0), Some(dimensions.1)),
        "changed dimensions"
    );
    let (codec, encoder) = encoding(*s);
    let name = if s.automatic() {
        "MP4 default"
    } else if encoder == HardwareEncoder::None {
        codec.as_str()
    } else {
        encoder
            .encoder_name_for_codec(codec)
            .context("unsupported hardware/codec pair")?
    };
    let mut cmd = local_command("ffmpeg", stage);
    cmd.args([
        "-nostdin",
        "-n",
        "-xerror",
        "-threads",
        "2",
        "-filter_threads",
        "2",
    ]);
    if !s.automatic() && encoder == HardwareEncoder::Vaapi {
        let device = czkawka_core::common::ffmpeg_utils::find_vaapi_device()
            .context("no VAAPI render device")?;
        cmd.args(["-vaapi_device", &device]);
    }
    cmd.args(["-noautorotate", "-i"]).arg(input_name).args([
        "-map",
        "0:v:0",
        "-map",
        "0:a?",
        "-map_metadata",
        "0",
        "-c:a",
        "copy",
        "-fps_mode",
        "passthrough",
        "-threads",
        "2",
    ]);
    if !s.automatic() {
        cmd.args(["-c:v", name])
            .args(encoder.quality_args(s.quality));
        if let Some(preset) = s.encoding_preset() {
            cmd.args(["-preset", preset]);
        }
    }
    let mut filters = Vec::new();
    let mut expected = *dimensions;
    if let Some((l, t, r, b)) = *crop {
        ensure!(
            l < r && t < b && r <= dimensions.0 && b <= dimensions.1,
            "invalid crop"
        );
        expected = (r - l, b - t);
        filters.push(format!("crop={}:{}:{l}:{t}:exact=1", r - l, b - t));
    }
    if s.resize {
        filters.push(format!(
            "scale=w='min(iw,{})':h='min(ih,{})':force_original_aspect_ratio=decrease:force_divisible_by=2",
            s.width, s.height
        ));
    }
    if s.denoise
        && let Some(filter) = NoiseReductionMethod::Hqdn3d.to_ffmpeg_filter(s.strength)
    {
        filters.push(filter);
    }
    if !s.automatic() && encoder == HardwareEncoder::Vaapi {
        filters.push("format=nv12,hwupload".into());
    }
    if !filters.is_empty() {
        cmd.arg("-vf").arg(filters.join(","));
    }
    let mut last = std::time::Instant::now();
    child::capture(
        cmd.arg(output_name),
        || {
            if last.elapsed() >= Duration::from_millis(500) {
                let _ = worker.progress.try_send(format!(
                    "Encoding {name} · {} written",
                    bytes(output.metadata().map_or(0, |m| m.len()))
                ));
                last = std::time::Instant::now();
            }
            stop.load(Ordering::Relaxed)
        },
        Duration::from_secs(6 * 3600),
        4096,
    )
    .with_context(|| format!("FFmpeg {name} failed; check encoder/device, container and space"))?;
    let _ = worker
        .progress
        .try_send("Verifying encoded video and audio".into());
    let stamp = Stamp::read(output)?;
    let after = probe(stage, output, stop)?;
    let video = after
        .streams
        .iter()
        .find(|s| s.codec_type == "video")
        .unwrap();
    let w = video.width.context("missing width")?;
    let h = video.height.context("missing height")?;
    ensure!(
        (s.automatic() || video.codec_name == codec.as_ffprobe_codec_name())
            && video.nb_read_packets == original.nb_read_packets,
        "video codec or packet count mismatch"
    );
    ensure!(
        if s.resize {
            w > 0 && h > 0 && w <= s.width.min(expected.0) && h <= s.height.min(expected.1)
        } else {
            (w, h) == expected
        },
        "unexpected output size"
    );
    let audio = |p: &Probe| {
        p.streams
            .iter()
            .filter(|s| s.codec_type == "audio")
            .map(|s| (s.codec_name.clone(), s.nb_read_packets.clone()))
            .collect::<Vec<_>>()
    };
    ensure!(audio(&before) == audio(&after), "audio streams changed");
    let duration = before.format.duration.parse::<f64>()?;
    let actual = after.format.duration.parse::<f64>()?;
    ensure!(
        duration > 0. && actual > 0. && (duration - actual).abs() < 0.25,
        "duration changed"
    );
    child::capture(
        local_command("ffmpeg", stage)
            .args(["-nostdin", "-xerror", "-threads", "2", "-i"])
            .arg(output_name)
            .args(["-map", "0", "-f", "null", "-"]),
        || stop.load(Ordering::Relaxed),
        Duration::from_secs(6 * 3600),
        4096,
    )
    .context("output decode failed")?;
    Ok(stamp)
}

pub(super) fn publish(
    source: &Checked<'_>,
    dest: &Target,
    finding: &Finding,
    worker: &Worker,
) -> Result<String> {
    let stop = &worker.stop;
    source.check()?;
    dest.anchor.check()?;
    ensure!(
        dest.path.parent() == source.path.parent(),
        "destination moved"
    );
    let dir = &source.dir;
    let stage = tempfile::Builder::new()
        .prefix(".kijanka-")
        .permissions(fs::Permissions::from_mode(0o700))
        .disable_cleanup(true)
        .tempdir_in(fdpath(dir))?
        .keep();
    let stage_path = parent(source.path).join(name(&stage));
    let stage_fd = directory_via_parent(dir, &stage)
        .with_context(|| format!("Cannot pin stage; inspect {stage_path:?}"))?;
    let work = fdpath(&stage_fd);
    let input = work.join("input");
    let encoded = work.join("verified.mp4");
    // Do not recursively remove a substituted directory, or allow a
    // destructor to delete the original after a successful exchange.
    let mut cleanup = Cleanup {
        dir,
        stage: &stage_fd,
        path: stage,
        enabled: false,
    };
    cleanup
        .check()
        .with_context(|| format!("Inspect private stage {stage_path:?}"))?;
    ensure!(
        fs::read_dir(&work)?.next().is_none(),
        "Expected empty private stage at {stage_path:?}"
    );
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&input)
        .with_context(|| format!("Could not create private copy in {stage_path:?}"))?;
    cleanup.enabled = true;
    let mut offset = 0;
    let mut last_update = std::time::Instant::now();
    let mut buf = vec![0; 1024 * 1024];
    let mut h = blake3::Hasher::new();
    while offset < source.stamp.size {
        running(stop)?;
        let limit = (source.stamp.size - offset).min(buf.len() as u64) as usize;
        let n = source.file.read_at(&mut buf[..limit], offset)?;
        ensure!(n != 0, "source truncated");
        file.write_all(&buf[..n])?;
        h.update(&buf[..n]);
        offset += n as u64;
        if last_update.elapsed() >= Duration::from_millis(500) {
            let _ = worker.progress.try_send(format!(
                "Staging {} / {}",
                bytes(offset),
                bytes(source.stamp.size)
            ));
            last_update = std::time::Instant::now();
        }
    }
    let copy = Stamp::from_meta(&file.metadata()?);
    drop(file);
    let _ = worker
        .progress
        .try_send("Verifying private input copy".into());
    source.check()?;
    ensure!(
        digest(&File::open(&input)?, Algorithm::Blake3, stop)? == h.finalize().to_hex().as_str(),
        "staging verification failed"
    );
    running(stop)?;
    ensure!(
        Stamp::read(&input)? == copy && copy.links == 1,
        "staged copy changed"
    );
    let (output, verified) = match finding {
        Finding::Exif { tags, .. } => {
            let _ = worker
                .progress
                .try_send("Checking pixels and EXIF tags".into());
            clean_tags(&input, tags, stop)?;
            let stamp = Stamp::read(&input)?;
            ensure!(stamp.id == copy.id, "staged image replaced");
            (&input, stamp)
        }
        Finding::Video { options, .. } => {
            let stamp = transcode(&stage_fd, &input, &encoded, finding, worker)?;
            ensure!(
                !options.smaller || stamp.size < source.stamp.size,
                "output not smaller: {} → {} bytes",
                source.stamp.size,
                stamp.size
            );
            (&encoded, stamp)
        }
        _ => bail!("wrong operation"),
    };
    let out: File = sys::openat(
        &stage_fd,
        name(output),
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK,
        Mode::empty(),
    )?
    .into();
    ensure!(
        verified.links == 1 && Stamp::from_meta(&out.metadata()?) == verified,
        "validated output changed"
    );
    out.set_permissions(fs::Permissions::from_mode(
        source.file.metadata()?.mode() & 0o777,
    ))?;
    out.sync_all()?;
    let expected = Stamp::from_meta(&out.metadata()?);
    ensure!(
        expected.links == 1 && expected.size > 0 && Stamp::read(output)? == expected,
        "staged output changed"
    );
    dest.anchor.check()?;
    writable(parent(source.path), &worker.roots)?;
    source.check()?;
    running(stop)?;
    let replace = dest.path == source.path;
    let target = name(&dest.path);
    let staged = name(output);
    cleanup.check()?;
    let flags = if replace {
        RenameFlags::EXCHANGE
    } else {
        RenameFlags::NOREPLACE
    };
    if let Err(e) = sys::renameat_with(&stage_fd, staged, dir, target, flags) {
        // On an ambiguous failure do not unlink a potentially displaced file.
        if Stamp::read(output).ok().as_ref() != Some(&expected) {
            cleanup.enabled = false;
            return Err(e).with_context(|| format!("check source and recovery {stage_path:?}"));
        }
        return Err(e.into());
    }
    cleanup.enabled = false;
    // Never let automatic temporary-directory cleanup delete a displaced
    // original. Check both identities first; preserve any ambiguous recovery.
    let verify = || -> Result<()> {
        #[cfg(test)]
        ensure!(
            !FAIL_AFTER_EXCHANGE.replace(false),
            "injected post-exchange failure"
        );
        cleanup.check()?;
        dest.anchor.check()?;
        let published = Stamp::read(&dest.path)?;
        ensure!(
            published.id == expected.id
                && published.size == expected.size
                && published.mtime == expected.mtime
                && published.links == 1,
            "published output changed"
        );
        if replace {
            let old = Stamp::read(output)?;
            ensure!(
                old.id == source.stamp.id
                    && old.size == source.stamp.size
                    && old.mtime == source.stamp.mtime
                    && old.links == 1,
                "displaced source changed"
            );
        }
        Ok(())
    };
    verify().with_context(|| {
        format!(
            "publication uncertain; inspect {:?} and recovery {:?}",
            dest.path,
            stage_path.join(staged)
        )
    })?;
    cleanup.remove().with_context(|| {
        format!("published and verified output; check remaining staging {stage_path:?}")
    })?;
    Ok(format!(
        "{} → {} bytes ({:+}) · ",
        source.stamp.size,
        expected.size,
        expected.size as i128 - source.stamp.size as i128
    ))
}

struct Cleanup<'a> {
    dir: &'a File,
    stage: &'a File,
    path: PathBuf,
    enabled: bool,
}
impl Cleanup<'_> {
    fn check(&self) -> Result<()> {
        let current = self.path.symlink_metadata()?;
        let pinned = self.stage.metadata()?;
        ensure!(
            current.is_dir()
                && (current.dev(), current.ino()) == (pinned.dev(), pinned.ino())
                && pinned.uid() == rustix::process::geteuid().as_raw()
                && pinned.mode() & 0o077 == 0,
            "private staging directory changed"
        );
        Ok(())
    }
    fn remove(&self) -> Result<()> {
        self.check()?;
        for entry in ["input", "verified.mp4"] {
            match sys::unlinkat(self.stage, entry, AtFlags::empty()) {
                Ok(()) | Err(rustix::io::Errno::NOENT) => (),
                Err(e) => return Err(e.into()),
            }
        }
        sys::unlinkat(self.dir, name(&self.path), AtFlags::REMOVEDIR)?;
        Ok(())
    }
}
impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        if self.enabled {
            let _ = self.remove();
        }
    }
}

fn directory_via_parent(parent: &File, path: &Path) -> Result<File> {
    Ok(sys::openat(
        parent,
        name(path),
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::DIRECTORY,
        Mode::empty(),
    )?
    .into())
}

#[cfg(test)]
thread_local! {
    static FAIL_AFTER_EXCHANGE: std::cell::Cell<bool> = const {std::cell::Cell::new(false)};
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Profile, Tool};
    use crossbeam_channel::unbounded;

    #[test]
    fn exchange_failure_keeps_displaced_original_at_reported_path() {
        let root = tempfile::tempdir().unwrap();
        let photo = root.path().join("photo.jpg");
        image::RgbImage::new(32, 32).save(&photo).unwrap();
        let mut metadata = Metadata::new();
        metadata.set_tag(ExifTag::Artist("Private".into()));
        metadata.write_to_file(&photo).unwrap();
        let original = fs::read(&photo).unwrap();
        let before = Stamp::read(&photo).unwrap();
        let mut p = Profile {
            tool: Tool::ExifRemoval,
            include: vec![root.path().to_owned()],
            ..Default::default()
        };
        p.exif.replace = true;
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, _) = unbounded();
        let results = crate::scan::run(&p, stop.clone(), tx.clone()).unwrap();
        let marked = HashSet::from([photo.clone()]);
        let plan = plan(&results, &marked, &HashMap::new(), Action::CleanExif, false).unwrap();
        FAIL_AFTER_EXCHANGE.set(true);
        let batch = execute_with_updates(plan, stop, tx);
        assert!(batch.completed.is_empty());
        assert_eq!(batch.updates.get(&0), Some(&None));
        let report = batch.lines.join("\n");
        assert!(
            report.contains("injected post-exchange failure"),
            "{report}"
        );
        let directory = fs::read_dir(root.path())
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.is_dir())
            .unwrap();
        let saved = directory.join("input");
        assert!(report.contains(&format!("{saved:?}")), "{report}");
        assert_eq!(Stamp::read(&saved).unwrap().id, before.id);
        assert_eq!(fs::read(saved).unwrap(), original);
        assert_ne!(Stamp::read(&photo).unwrap().id, before.id);
    }
}

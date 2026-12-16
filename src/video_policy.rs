//! Core 12.0.2 and similario 0.2.1 launch bare program names. Give them
//! *only* a private PATH, never a fallback to an unrestricted decoder.
use anyhow::{Context, Result, ensure};
use rustix::fs::{Access, access};
use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    os::unix::{
        fs::{PermissionsExt, symlink},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};
use tempfile::TempDir;

// Include complete demuxer alias lists. No playlist, concat, sequence or
// other indirect input formats. Output formats (including pipes) are separate.
const FORMATS: &str = concat!(
    "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm,avi,asf,mpeg,mpegts,flv,ogg,mxf,rm,dv,yuv4mpegpipe,",
    "mpegvideo,h264,hevc,av1,obu,ivf,roq,nsv,smk,bink"
);

struct Tools {
    dir: PathBuf,
    original: OsString,
}
static TOOLS: OnceLock<Tools> = OnceLock::new();

fn restricted(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    cmd.env_remove("FFREPORT")
        .args(["-protocol_whitelist", "file", "-format_whitelist", FORMATS]);
    cmd
}

// Preview and publication supply their own pinned/staged inputs. Apply the
// same policy directly, even when used from the library without the TUI.
pub(crate) fn command(name: &str) -> Command {
    match TOOLS.get() {
        Some(tools) => restricted(&tools.dir.join(format!("real-{name}"))),
        None => restricted(Path::new(name)),
    }
}

pub(crate) fn require_shims() -> Result<()> {
    ensure!(
        TOOLS
            .get()
            .is_some_and(|tools| env::var_os("PATH").as_deref() == Some(tools.dir.as_os_str())),
        "Video input restrictions not initialized"
    );
    Ok(())
}

// The inspection subprocess initializes a fresh private PATH before Core runs.
pub(crate) fn worker(cmd: &mut Command) {
    if let Some(tools) = TOOLS.get() {
        cmd.env("PATH", &tools.original);
    }
}

fn host(path: &OsStr, name: &str) -> Option<PathBuf> {
    env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|file| file.is_file() && access(file, Access::EXEC_OK).is_ok())
}

/// Handle Core's private helper invocations before parsing TUI arguments.
pub fn dispatch_helper() -> Result<()> {
    let mut args = env::args_os();
    let argv0 = args.next().context("missing program name")?;
    if let Some(name @ ("ffprobe" | "ffmpeg")) =
        Path::new(&argv0).file_name().and_then(OsStr::to_str)
    {
        return dispatch(name, args.collect());
    }
    Ok(())
}

/// Keep the guard alive through the TUI/inspection run; removing it cannot
/// expose host PATH.
///
/// # Safety
/// The process must still be single-threaded (changes PATH).
pub unsafe fn install() -> Result<TempDir> {
    let original = env::var_os("PATH").unwrap_or_default();
    let exe = fs::read_link("/proc/self/exe")?;
    // Fixed sticky parent: no relative, colon-separated or scan-controlled TMPDIR.
    let dir = tempfile::Builder::new()
        .prefix(".kijanka-video-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in("/tmp")?;
    for name in ["ffmpeg", "ffprobe"] {
        if let Some(real) = host(&original, name) {
            ensure!(real.canonicalize()? != exe, "recursive video helper");
            symlink(real, dir.path().join(format!("real-{name}")))?;
            symlink(&exe, dir.path().join(name))?;
        }
    }
    // ratatui-image and crossterm also look up these host helpers.
    for name in ["tmux", "tput"] {
        if let Some(real) = host(&original, name) {
            symlink(real, dir.path().join(name))?;
        }
    }
    TOOLS
        .set(Tools {
            dir: dir.path().to_owned(),
            original,
        })
        .map_err(|_| anyhow::anyhow!("video policy already installed"))?;
    // SAFETY: caller guarantees no concurrent environment readers.
    unsafe { env::set_var("PATH", dir.path()) };
    Ok(dir)
}

fn dispatch(name: &str, args: Vec<OsString>) -> Result<()> {
    let dir = PathBuf::from(env::var_os("PATH").context("missing video helper directory")?);
    ensure!(
        dir.is_absolute() && fs::read_link(dir.join(name))? == fs::read_link("/proc/self/exe")?,
        "invalid video helper directory"
    );
    let real = dir.join(format!("real-{name}"));
    let mut cmd = if args == ["-version"] {
        Command::new(real)
    } else {
        validate(name, &args)?;
        restricted(&real)
    };
    Err(cmd.env_remove("FFREPORT").args(args).exec().into())
}

fn validate(name: &str, args: &[OsString]) -> Result<()> {
    // Core and similario pass a native absolute path. Keep it opaque; only
    // options are UTF-8. Match the audited input/output shapes, not a generic
    // FFmpeg grammar: no extra inputs, overrides or forced demuxers.
    let words: Vec<_> = args.iter().map(|s| s.to_str().unwrap_or("")).collect();
    let input = match name {
        "ffprobe" => {
            let (_, options) = words.split_last().context("missing probe input")?;
            let options = options
                .strip_prefix(&["-v", "error"])
                .context("unexpected probe options")?;
            if !options.is_empty() {
                let options = options
                    .strip_prefix(&["-show_format", "-show_streams"])
                    .context("unexpected probe fields")?;
                let options = options
                    .strip_prefix(&["-select_streams", "v:0"])
                    .unwrap_or(options);
                ensure!(
                    matches!(
                        options,
                        ["-print_format", "json"] | ["-print_format", "json", "-count_frames"]
                    ),
                    "unexpected probe output"
                );
            }
            args.len() - 1
        }
        "ffmpeg" => {
            let i = words
                .iter()
                .position(|&w| w == "-i")
                .context("missing video input")?;
            let options = &words[..i];
            let output = words.get(i + 2..).context("missing video path")?;
            if options == ["-v", "error", "-xerror", "-threads", "1"] {
                ensure!(output == ["-f", "null", "-"], "unexpected decode output");
            } else {
                let options = options
                    .strip_prefix(&["-hide_banner", "-loglevel", "error"])
                    .unwrap_or(options);
                let seek = options
                    .strip_prefix(&["-threads", "1", "-ss"])
                    .context("unexpected video input options")?;
                ensure!(
                    matches!(seek, [_] | [_, "-t", _]),
                    "unexpected seek options"
                );
                let output = match output {
                    ["-vf", _, rest @ ..] => rest,
                    rest => rest,
                };
                let frames = output
                    .strip_prefix(&["-vframes"])
                    .context("missing frame count")?;
                ensure!(
                    matches!(
                        frames,
                        ["1", "-f", "image2pipe", "-vcodec", "png", "pipe:1"]
                            | [_, "-f", "rawvideo", "-pix_fmt", "gray", "pipe:1"]
                    ),
                    "unexpected frame output"
                );
            }
            i + 1
        }
        _ => anyhow::bail!("unexpected video helper"),
    };
    ensure!(
        Path::new(&args[input]).is_absolute(),
        "expected absolute video input"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuse_unrecognized_inputs_or_overrides() {
        let check = |name, args: &str| {
            let args = args
                .split_whitespace()
                .map(OsString::from)
                .collect::<Vec<_>>();
            validate(name, &args).is_ok()
        };
        assert!(!check("ffprobe", "-v error http://example.invalid/video"));
        assert!(!check(
            "ffprobe",
            "-v error -format_whitelist concat /video"
        ));
        assert!(!check(
            "ffmpeg",
            "-v error -xerror -threads 1 -i /one -i /two -f null -"
        ));
        assert!(!check(
            "ffmpeg",
            "-protocol_whitelist http -i /one -f null -"
        ));
        assert!(check(
            "ffmpeg",
            "-threads 1 -ss 1.5 -i /movie -vframes 1 -f image2pipe -vcodec png pipe:1"
        ));
        assert!(check(
            "ffmpeg",
            "-hide_banner -loglevel error -threads 1 -ss 0 -t 5 -i /movie -vf scale=64:64 -vframes 2 -f rawvideo -pix_fmt gray pipe:1"
        ));
    }

    #[test]
    fn input_policy_is_file_only_and_excludes_indirect_formats() {
        let cmd = command("ffprobe");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(
            args,
            ["-protocol_whitelist", "file", "-format_whitelist", FORMATS]
        );
        for forbidden in ["concat", "hls", "dash", "image2", "sdp", "m3u8"] {
            assert!(!FORMATS.split(',').any(|name| name == forbidden));
        }
    }
}

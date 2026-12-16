use super::*;
use crate::{
    child,
    model::{Finding, Inspection},
};
use czkawka_core::{
    common::{consts::*, traits::ResultEntry},
    tools::{
        bad_extensions::{BadExtensions, BadExtensionsParameters},
        bad_names::{BadNames, BadNamesParameters, NameIssues},
        big_file::{BigFile, BigFileParameters, SearchMode},
        broken_files::{BrokenEntry, BrokenFiles, BrokenFilesParameters, CheckedTypes},
    },
};
use std::process::Command;

fn checks(settings: &Inspection) -> (CheckedTypes, Vec<&'static str>) {
    let mut flags = CheckedTypes::empty();
    let mut ext = Vec::new();
    let mut add = |enabled, kind, types: &[&[&'static str]]| {
        if enabled {
            flags |= kind;
            ext.extend(types.iter().flat_map(|t| t.iter().copied()));
        }
    };
    add(
        settings.image,
        CheckedTypes::IMAGE,
        &[IMAGE_RS_BROKEN_FILES_EXTENSIONS],
    );
    add(
        settings.audio,
        CheckedTypes::AUDIO,
        &[AUDIO_FILES_CONTENT_EXTENSIONS],
    );
    add(settings.pdf, CheckedTypes::PDF, &[PDF_FILES_EXTENSIONS]);
    add(
        settings.archive,
        CheckedTypes::ARCHIVE,
        &[
            ZIP_FILES_EXTENSIONS,
            SEVENZ_FILES_EXTENSIONS,
            GZ_FILES_EXTENSIONS,
            TAR_FILES_EXTENSIONS,
            ZST_FILES_EXTENSIONS,
            BZ2_FILES_EXTENSIONS,
            XZ_FILES_EXTENSIONS,
        ],
    );
    add(settings.font, CheckedTypes::FONT, &[FONT_FILES_EXTENSIONS]);
    add(
        settings.markup,
        CheckedTypes::MARKUP,
        &[
            JSON_FILES_EXTENSIONS,
            XML_FILES_EXTENSIONS,
            TOML_FILES_EXTENSIONS,
            YAML_FILES_EXTENSIONS,
            SVG_FILES_EXTENSIONS,
        ],
    );
    add(
        settings.video_probe,
        CheckedTypes::VIDEO_FFPROBE,
        &[VIDEO_FILES_EXTENSIONS],
    );
    add(
        settings.video_decode,
        CheckedTypes::VIDEO_FFMPEG,
        &[VIDEO_FILES_EXTENSIONS],
    );
    (flags, ext)
}

/// Private read-only process entrypoint. A corrupt file must not take down
/// the terminal, and Core's in-process archive decoders cannot be interrupted.
pub fn check_worker() -> Result<()> {
    child::limit_memory(2048)?;
    let mut args = std::env::args_os().skip(2);
    let flags = args.next().context("missing checks")?;
    let flags = CheckedTypes::from_bits(flags.to_str().context("bad checks")?.parse()?)
        .context("unknown checks")?;
    if flags.intersects(CheckedTypes::VIDEO_FFPROBE | CheckedTypes::VIDEO_FFMPEG) {
        crate::video_policy::require_shims()?;
    }
    let paths = args.map(PathBuf::from).collect::<Vec<_>>();
    ensure!(!paths.is_empty() && paths.len() <= 16, "bad check batch");
    for p in &paths {
        checked_stamp(p)?;
    }
    let mut core = BrokenFiles::new(BrokenFilesParameters::new(flags));
    core.set_included_paths(paths);
    core.set_delete_method(DeleteMethod::None);
    core.set_use_cache(false);
    core.search(&Arc::default(), None);
    let m = core.get_text_messages();
    let error = m.critical.clone().or_else(|| m.errors.first().cloned());
    serde_json::to_writer(io::stdout(), &(error, &m.warnings, core.get_broken_files()))?;
    Ok(())
}

impl Scan<'_> {
    pub(super) fn inspect(&self, out: &mut Results) -> Result<()> {
        let s = &self.profile.inspection;
        match self.profile.tool {
            Tool::BadNames => {
                let issues = NameIssues {
                    uppercase_extension: s.lower_extension,
                    emoji_used: s.emoji,
                    space_at_start_or_end: s.trim,
                    non_ascii_graphical: s.ascii,
                    restricted_charset_allowed: s.restrict.then(|| s.allowed.chars().collect()),
                    remove_duplicated_non_alphanumeric: s.repeated,
                };
                ensure!(!issues.is_empty(), "Choose at least one name rule");
                let core = self.find(BadNames::new(BadNamesParameters::new(issues)), out)?;
                for e in core.get_bad_names_files() {
                    let path = Path::new(&e.new_name);
                    if path.file_name() != Some(path.as_os_str())
                        || e.path.file_name().and_then(|s| s.to_str()).is_none()
                    {
                        out.warnings.push(format!(
                            "Skipped unsafe or ambiguous correction for {}",
                            show(&e.path)
                        ));
                        continue;
                    }
                    self.correction(out, e, e.path.with_file_name(&e.new_name), "name rules")?;
                }
            }
            Tool::BadExtensions => {
                let core = self.find(
                    BadExtensions::new(BadExtensionsParameters {
                        include_files_without_extension: s.no_extension,
                    }),
                    out,
                )?;
                for e in core.get_bad_extensions_files() {
                    let reason = format!(
                        "detected {} · current {} · valid {}",
                        e.proper_extension,
                        if e.current_extension.is_empty() {
                            "(none)"
                        } else {
                            &e.current_extension
                        },
                        e.proper_extensions_group
                    );
                    self.correction(out, e, e.path.with_extension(&e.proper_extension), &reason)?;
                }
            }
            Tool::BrokenFiles => self.broken(out)?,
            _ => bail!("Not an inspection tool"),
        }
        Ok(())
    }

    fn correction(
        &self,
        out: &mut Results,
        e: &impl ResultEntry,
        dest: PathBuf,
        reason: &str,
    ) -> Result<()> {
        let why = format!(
            "→ {} · {}",
            show(dest.file_name().context("invalid correction")?.as_ref()),
            clean(reason)
        );
        let before = out.groups.len();
        self.single(out, e, why)?;
        if out.groups.len() > before {
            out.findings
                .insert(e.get_path().into(), Finding::Rename(dest));
        }
        Ok(())
    }

    fn broken(&self, out: &mut Results) -> Result<()> {
        let settings = &self.profile.inspection;
        let (flags, extensions) = checks(settings);
        ensure!(!flags.is_empty(), "Choose at least one format check");
        if settings.video_probe || settings.video_decode {
            crate::video_policy::require_shims()?;
            ensure!(
                czkawka_core::common::ffmpeg_utils::check_if_ffprobe_ffmpeg_exists(),
                "Video checks require ffmpeg and ffprobe on this host"
            );
        }

        // Core's broken-file checks silently omit some unreadable inputs and
        // classify others as corrupt. Use Core's nonempty-file collector to
        // separate access diagnostics and to cap the work in each decoder.
        let listing = self.find(
            BigFile::new(BigFileParameters::new(usize::MAX, SearchMode::BiggestFiles)),
            out,
        )?;
        let mut files = Vec::new();
        for e in listing.get_big_files() {
            self.check()?;
            if !self.allowed(&e.path)
                || !(self.profile.min..=self.profile.max).contains(&e.size)
                || !e
                    .path
                    .extension()
                    .and_then(|v| v.to_str())
                    .is_some_and(|ext| extensions.contains(&ext.to_ascii_lowercase().as_str()))
            {
                continue;
            }
            if e.path.to_str().is_none() {
                out.warnings
                    .push(format!("Skipped ambiguous path: {}", show(&e.path)));
                continue;
            }
            match checked_stamp(&e.path).and_then(|stamp| {
                use rustix::fs::{CWD, Mode, OFlags, ResolveFlags, openat2};
                let f = fs::File::from(openat2(
                    CWD,
                    &e.path,
                    OFlags::RDONLY | OFlags::NONBLOCK,
                    Mode::empty(),
                    ResolveFlags::NO_SYMLINKS,
                )?);
                ensure!(stamp == Stamp::from_meta(&f.metadata()?), "changed");
                Ok(stamp)
            }) {
                Ok(stamp) => files.push((&e.path, stamp)),
                Err(err) => out
                    .warnings
                    .push(clean(&format!("Unreadable {}: {err:#}", show(&e.path)))),
            }
        }
        for (index, batch) in files.chunks(16).enumerate() {
            self.check()?;
            let _ = self.progress.try_send(format!(
                "Inspecting files · {}/{}",
                index * 16,
                files.len()
            ));
            let mut cmd = Command::new("/proc/self/exe");
            crate::video_policy::worker(&mut cmd);
            cmd.arg("--internal-check-inputs")
                .arg(flags.bits().to_string())
                .args(batch.iter().map(|(p, _)| p))
                .env("RAYON_NUM_THREADS", "2");
            let reply = child::capture(
                &mut cmd,
                || self.stop.load(Ordering::Relaxed),
                Duration::from_secs(120),
                4 << 20,
            );
            self.check()?;
            let (error, warnings, broken): (Option<String>, Vec<String>, Vec<BrokenEntry>) =
                match reply {
                    Ok(bytes) => {
                        serde_json::from_slice(&bytes).context("invalid inspection reply")?
                    }
                    Err(err) => {
                        for (path, _) in batch {
                            out.warnings.push(clean(&format!(
                                "Inspection incomplete {}: {err:#}",
                                show(path)
                            )));
                        }
                        continue;
                    }
                };
            if let Some(e) = error {
                bail!("{}", clean(&e));
            }
            out.warnings.extend(warnings.iter().map(|m| clean(m)));
            for e in broken {
                let Some((_, stamp)) = batch.iter().find(|(path, _)| **path == e.path) else {
                    bail!("unexpected path in inspection response")
                };
                let reason = e.get_error_string();
                if checked_stamp(&e.path).as_ref().ok() != Some(stamp)
                    || fs::File::open(&e.path).is_err()
                    || reason.contains("Failed to run ff")
                {
                    out.warnings.push(clean(&format!(
                        "Could not verify {}: {reason}",
                        show(&e.path)
                    )));
                    continue;
                }
                let checks = e
                    .errors
                    .iter()
                    .filter(|(_, e)| e.is_some())
                    .map(|(k, _)| format!("{k:?}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.single(out, &e, clean(&format!("{checks}: {reason}")))?;
            }
        }
        Ok(())
    }
}

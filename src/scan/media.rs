use super::*;
use crate::model::{ImageOptions, MusicOptions};
use czkawka_core::{
    common::traits::ResultEntry,
    re_exported::{FilterType, HashAlg},
    tools::{
        same_music::{
            MusicSimilarity, SameMusic, SameMusicParameters, core::get_similar_music_cache_file,
        },
        similar_images::{
            GeometricInvariance, SimilarImages, SimilarImagesParameters,
            core::get_similar_images_cache_file,
        },
        similar_videos::{
            SimilarVideos, SimilarVideosParameters,
            core::{get_similar_videos_audio_cache_file, get_similar_videos_cache_file},
        },
    },
};
use std::collections::HashSet;

fn images(s: ImageOptions) -> SimilarImagesParameters {
    SimilarImagesParameters::new(
        s.difference,
        [8, 16, 32, 64][s.size],
        [
            HashAlg::Gradient,
            HashAlg::Mean,
            HashAlg::Blockhash,
            HashAlg::VertGradient,
            HashAlg::DoubleGradient,
            HashAlg::Median,
        ][s.algorithm],
        [
            FilterType::Lanczos3,
            FilterType::Nearest,
            FilterType::Triangle,
            FilterType::Gaussian,
            FilterType::CatmullRom,
        ][s.filter],
        s.exclude_size,
        s.exclude_resolution,
        [
            GeometricInvariance::Off,
            GeometricInvariance::MirrorFlip,
            GeometricInvariance::MirrorFlipRotate90,
        ][s.geometry],
    )
}

pub(super) fn cache_files(p: &Profile) -> Vec<String> {
    match p.tool {
        Tool::SimilarImages => {
            let a = images(p.image);
            vec![get_similar_images_cache_file(
                a.hash_size,
                a.hash_alg,
                a.image_filter,
                a.geometric_invariance,
            )]
        }
        Tool::SimilarVideos => {
            let s = p.video;
            vec![
                get_similar_videos_cache_file(s.skip, s.seconds, s.crop, s.windows),
                get_similar_videos_audio_cache_file(),
            ]
        }
        Tool::SameMusic => vec![
            get_similar_music_cache_file(true),
            get_similar_music_cache_file(false),
        ],
        _ => vec![],
    }
}

fn music(s: MusicOptions) -> Result<(SameMusicParameters, String)> {
    let mut tags = MusicSimilarity::empty();
    let mut labels = Vec::new();
    for (enabled, flag, label) in [
        (s.title, MusicSimilarity::TRACK_TITLE, "title"),
        (s.artist, MusicSimilarity::TRACK_ARTIST, "artist"),
        (s.year, MusicSimilarity::YEAR, "year"),
        (s.length, MusicSimilarity::LENGTH, "duration"),
        (s.genre, MusicSimilarity::GENRE, "genre"),
        (s.bitrate, MusicSimilarity::BITRATE, "bitrate"),
    ] {
        if enabled {
            tags |= flag;
            labels.push(label);
        }
    }
    let method = if s.audio {
        CheckingMethod::AudioContent
    } else {
        CheckingMethod::AudioTags
    };
    if s.audio && tags.is_empty() {
        // Core expects a nonempty mask even when tags are not compared.
        tags = MusicSimilarity::TRACK_TITLE;
    }
    ensure!(
        !tags.is_empty(),
        "Choose one or more tags or enable content comparison"
    );
    let segment = s.segment as f32 / 100.;
    let score = s.difference as f64 / 100.;
    let why = if s.audio {
        format!(
            "audio fingerprint · segment > {segment}s · score < {score}{}",
            if s.similar_titles {
                " · similar titles"
            } else {
                ""
            }
        )
    } else {
        format!(
            "{}tags: {}",
            if s.approximate { "approx. " } else { "" },
            labels.join(" + ")
        )
    };
    Ok((
        SameMusicParameters::new(
            tags,
            s.approximate,
            method,
            segment,
            score,
            s.similar_titles,
        ),
        why,
    ))
}

impl Scan<'_> {
    fn media_core<T: CommonData + Search>(
        &self,
        mut finder: T,
        out: &mut Results,
        cache: bool,
    ) -> Result<T> {
        configure(
            &mut finder,
            self.profile,
            self.included,
            self.excluded,
            cache,
        )?;
        search(&mut finder, self.stop, self.progress, out, self.started)?;
        Ok(finder)
    }

    pub(super) fn compare(&self, out: &mut Results, cache: bool) -> Result<()> {
        match out.evidence {
            Evidence::Images(s) => {
                let opts = images(s);
                let why = format!(
                    "{:?} {} · Hamming ≤ {} · {:?}",
                    opts.hash_alg, opts.hash_size, opts.max_difference, opts.geometric_invariance
                );
                let finder = self.media_core(SimilarImages::new(opts), out, cache)?;
                self.groups(out, finder.get_similar_images(), why, |e| {
                    format!("Δ{} · {}×{}", e.difference, e.width, e.height)
                })
            }
            Evidence::Videos(s) => {
                if !s.audio {
                    crate::video_policy::require_shims()?;
                    ensure!(
                        czkawka_core::common::ffmpeg_utils::check_if_ffprobe_ffmpeg_exists(),
                        "Visual comparison requires ffmpeg and ffprobe on this host"
                    );
                }
                let opts = SimilarVideosParameters::new(
                    s.tolerance as i32,
                    s.exclude_size,
                    s.exclude_resolution,
                    s.skip,
                    s.seconds,
                    s.crop,
                    s.windows,
                    s.duration_pct as f64,
                    s.window_pct as f64 / 100.,
                    s.subclip_pct as f64 / 100.,
                    false,
                    s.percent as u8,
                    false,
                    2,
                    s.audio,
                    s.coverage as f64,
                    s.difference as f64 / 100.,
                    s.ratio as f64 / 100.,
                    s.minimum,
                );
                let why = if s.audio {
                    format!(
                        "audio fingerprint · ≥{}% · score < {}",
                        s.coverage, opts.maximum_difference
                    )
                } else {
                    format!(
                        "visual · tolerance {} · {}×{}s · ≥{}%",
                        s.tolerance, s.windows, s.seconds, s.window_pct
                    )
                };
                let finder = self.media_core(SimilarVideos::new(opts), out, cache)?;
                self.groups(out, finder.get_similar_videos(), why, |e| {
                    let mut details = vec![
                        e.codec
                            .clone()
                            .unwrap_or_else(|| "audio fingerprint".into()),
                    ];
                    if let (Some(w), Some(h)) = (e.width, e.height) {
                        details.push(format!("{w}×{h}"));
                    }
                    if let Some(duration) = e.duration {
                        details.push(format!("{duration:.2}s"));
                    }
                    if let Some(fps) = e.fps {
                        details.push(format!("{fps:.2} fps"));
                    }
                    if let Some(rate) = e.bitrate {
                        details.push(format!("{rate} bps"));
                    }
                    details.join(" · ")
                })
            }
            Evidence::Music(s) => {
                let (opts, why) = music(s)?;
                let finder = self.media_core(SameMusic::new(opts), out, cache)?;
                self.groups(out, finder.get_duplicated_music_entries(), why, |e| {
                    format!(
                        "{} — {} · {} · {} · {}s · {} kbps",
                        e.track_artist, e.track_title, e.year, e.genre, e.length, e.bitrate
                    )
                })
            }
            _ => bail!("Not a comparison scan"),
        }
    }

    fn groups<T: ResultEntry>(
        &self,
        out: &mut Results,
        groups: &[Vec<T>],
        why: String,
        describe: impl Fn(&T) -> String,
    ) -> Result<()> {
        let mut paths = HashSet::new();
        for group in groups {
            self.check()?;
            let mut files = Vec::new();
            for entry in group {
                self.check()?;
                let path = entry.get_path();
                ensure!(self.allowed(path), "Unexpected media path {}", show(path));
                if !paths.insert(path) {
                    out.warnings
                        .push(format!("Skipped overlapping result {}", show(path)));
                    continue;
                }
                let Ok(stamp) = checked_stamp(path) else {
                    out.warnings.push(format!("Cannot verify {}", show(path)));
                    continue;
                };
                if stamp.size != entry.get_size()
                    || stamp.mtime.0.max(0) as u64 != entry.get_modified_date()
                {
                    out.warnings
                        .push(format!("Changed during scan: {}", show(path)));
                    continue;
                }
                files.push(Member {
                    path: path.into(),
                    stamp,
                    reference: under(path, &out.references),
                });
                out.details.insert(path.into(), clean(&describe(entry)));
            }
            if eligible(&files, &out.references) {
                files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
                out.groups.push(Group {
                    key: why.clone(),
                    files,
                });
            }
        }
        Ok(())
    }
}

use super::*;
use crate::model::Finding;
use czkawka_core::{
    common::traits::ResultEntry,
    tools::{
        exif_remover::{ExifRemover, ExifRemoverParameters},
        video_optimizer::{
            VideoCropParams, VideoCroppingMechanism, VideoOptimizer, VideoOptimizerParameters,
            VideoTranscodeParams,
        },
    },
};

impl Scan<'_> {
    pub(super) fn modify(&self, out: &mut Results) -> Result<()> {
        let p = self.profile;
        match out.evidence {
            Evidence::Exif(opts) => {
                let finder = self.find(
                    ExifRemover::new(ExifRemoverParameters::new(p.ignored_tags.clone())),
                    out,
                )?;
                for e in finder.get_exif_files() {
                    let names = e
                        .exif_tags
                        .iter()
                        .map(|t| format!("{} ({}/{:#06x})", t.name, t.group, t.code))
                        .collect::<Vec<_>>();
                    if names.is_empty() {
                        continue;
                    }
                    self.modified_entry(
                        out,
                        e,
                        format!("Remove: {}", clean(&names.join(", "))),
                        Finding::Exif {
                            replace: opts.replace,
                            tags: e
                                .exif_tags
                                .iter()
                                .map(|t| (t.code, t.group.clone()))
                                .collect(),
                        },
                    )?;
                }
            }
            Evidence::Optimize(s) => {
                crate::video_policy::require_shims()?;
                ensure!(
                    czkawka_core::common::ffmpeg_utils::check_if_ffprobe_ffmpeg_exists(),
                    "Install ffmpeg and ffprobe on the host for video optimization"
                );
                let params = if s.mode == 0 {
                    VideoOptimizerParameters::VideoTranscode(VideoTranscodeParams::new(
                        p.excluded_codecs.clone(),
                        false,
                        10,
                        false,
                        2,
                    ))
                } else {
                    let method = if s.mode == 1 {
                        VideoCroppingMechanism::BlackBars
                    } else {
                        VideoCroppingMechanism::StaticContent
                    };
                    VideoOptimizerParameters::VideoCrop(VideoCropParams::with_custom_params(
                        method,
                        s.threshold as u8,
                        s.coverage as u8,
                        s.samples as usize,
                        s.minimum,
                        false,
                        10,
                        false,
                        2,
                    ))
                };
                let finder = self.find(VideoOptimizer::new(params), out)?;
                for e in finder.get_video_transcode_entries() {
                    self.modified_entry(
                        out,
                        e,
                        clean(&format!(
                            "{} {}×{} · {:.2}s",
                            e.codec, e.width, e.height, e.duration
                        )),
                        Finding::Video {
                            options: s,
                            crop: None,
                            dimensions: (e.width, e.height),
                        },
                    )?;
                }
                for e in finder.get_video_crop_entries() {
                    self.modified_entry(
                        out,
                        e,
                        clean(&format!(
                            "{} {}×{} · {:.2}s · crop LTRB {:?}",
                            e.codec, e.width, e.height, e.duration, e.new_image_dimensions
                        )),
                        Finding::Video {
                            options: s,
                            crop: Some(e.new_image_dimensions),
                            dimensions: (e.width, e.height),
                        },
                    )?;
                }
            }
            _ => bail!("Not a modification tool"),
        }
        Ok(())
    }

    fn modified_entry(
        &self,
        out: &mut Results,
        e: &impl ResultEntry,
        description: String,
        finding: Finding,
    ) -> Result<()> {
        let prior = out.groups.len();
        self.single(out, e, description)?;
        if out.groups.len() > prior {
            out.findings.insert(e.get_path().into(), finding);
        }
        Ok(())
    }
}

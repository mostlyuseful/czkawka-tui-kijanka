//! The upstream template is an editable view of the encoding settings.
//! Parse it into typed options. No user string is passed through to FFmpeg.
use crate::model::OptimizeOptions;
use anyhow::{Context, Result, bail, ensure};
use czkawka_core::tools::video_optimizer::{NoiseReductionMethod, VideoCodec};

const CODECS: [VideoCodec; 4] = [
    VideoCodec::H264,
    VideoCodec::H265,
    VideoCodec::Av1,
    VideoCodec::Vp9,
];

impl OptimizeOptions {
    pub(crate) const PRESETS: &'static [&'static str] = &[
        "",
        "ultrafast",
        "superfast",
        "veryfast",
        "faster",
        "fast",
        "medium",
        "slow",
        "slower",
        "veryslow",
    ];

    pub(super) fn automatic(self) -> bool {
        self.mode != 0 && self.crop_auto
    }

    pub(super) fn video_codec(self) -> VideoCodec {
        CODECS[self.codec]
    }

    pub(super) fn encoding_preset(self) -> Option<&'static str> {
        (self.encoder == 0 && self.codec < 2 && self.preset != 0 && !self.automatic())
            .then(|| Self::PRESETS[self.preset])
    }

    pub fn template(self) -> String {
        let mut line = format!(
            "ffmpeg -i {{PATH}} -nostdin -c:v {} -crf {}",
            self.video_codec().as_str(),
            self.quality
        );
        if let Some(preset) = self.encoding_preset() {
            line.push_str(&format!(" -preset {preset}"));
        }
        let mut filters = Vec::new();
        if self.resize {
            filters.push(format!(
                "scale='min({},iw):min({},ih):force_original_aspect_ratio=decrease'",
                self.width, self.height
            ));
        }
        if self.denoise
            && let Some(filter) = NoiseReductionMethod::Hqdn3d.to_ffmpeg_filter(self.strength)
        {
            filters.push(filter);
        }
        if !filters.is_empty() {
            line.push_str(&format!(" -vf {}", filters.join(",")));
        }
        line.push_str(" -c:a copy");
        line
    }

    pub fn parse_template(mut self, line: &str) -> Result<Self> {
        ensure!(
            self.encoder == 0 && self.mode == 0,
            "Use software transcode mode"
        );
        let mut words = line.split_whitespace();
        ensure!(words.next() == Some("ffmpeg"), "Expected ffmpeg");
        self.resize = false;
        self.denoise = false;
        self.preset = 0;
        let mut seen = std::collections::HashSet::new();
        while let Some(flag) = words.next() {
            ensure!(seen.insert(flag), "Duplicate argument: {flag}");
            if flag == "-nostdin" {
                continue;
            }
            let value = words.next().context("Missing template argument")?;
            match flag {
                "-i" if value == "{PATH}" => (),
                "-c:a" if value == "copy" => (),
                "-c:v" => {
                    self.codec = CODECS
                        .iter()
                        .position(|c| c.as_str() == value)
                        .context("Unsupported software codec")?
                }
                "-crf" => self.quality = value.parse()?,
                "-preset" => {
                    self.preset = Self::PRESETS
                        .iter()
                        .position(|&p| p == value)
                        .context("Unsupported preset")?
                }
                "-vf" => self.parse_filters(value)?,
                _ => bail!("Unsupported argument or value: {flag}"),
            }
        }
        for flag in ["-i", "-c:v", "-crf", "-c:a"] {
            ensure!(seen.contains(flag), "Missing {flag} in template");
        }
        ensure!(
            self.preset == 0 || self.codec < 2,
            "Presets require H264 or H265"
        );
        ensure!(
            self.codec > 1 || self.quality <= 51,
            "H264/H265 CRF must be 0..51"
        );
        self.validate()?;
        Ok(self)
    }

    fn parse_filters(&mut self, value: &str) -> Result<()> {
        let mut rest = value;
        if let Some(scale) = rest.strip_prefix("scale='min(") {
            let (width, scale) = scale
                .split_once(",iw):min(")
                .context("Invalid scale width")?;
            let (height, tail) = scale
                .split_once(",ih):force_original_aspect_ratio=decrease'")
                .context("Invalid scale height")?;
            self.width = width.parse()?;
            self.height = height.parse()?;
            self.resize = true;
            if tail.is_empty() {
                return Ok(());
            }
            rest = tail
                .strip_prefix(',')
                .context("Expected comma before denoise")?;
        }
        self.strength = (1..=10)
            .find(|&n| NoiseReductionMethod::Hqdn3d.to_ffmpeg_filter(n).as_deref() == Some(rest))
            .context("Only generated scale and HQDN3D filters supported")?;
        self.denoise = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_typed_encoding_options_survive_template_edits() {
        let s = OptimizeOptions {
            preset: 3,
            resize: true,
            denoise: true,
            ..Default::default()
        };
        let base = OptimizeOptions::default();
        assert_eq!(base.parse_template(&s.template()).unwrap(), s);
        let text = s.template();
        for bad in [
            text.replace("{PATH}", "elsewhere"),
            text.replace("ffmpeg", "other"),
            format!("{text} -y output"),
            format!("{text} -i {{PATH}}"),
            text.replace("hqdn3d", "other"),
        ] {
            assert!(s.parse_template(&bad).is_err());
        }
    }
}

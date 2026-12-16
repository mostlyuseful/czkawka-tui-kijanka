//! JPEG XL stills. The generic image adapter renders a first frame even
//! for animations, so use the decoder directly and check the whole input.
use super::{Stop, image_limits, running};
use anyhow::{Context, Result, ensure};
use image::EncodableLayout;
use jxl_oxide::{AllocTracker, InitializeResult, JxlImage, JxlThreadPool};

/// little_exif 0.6.23 advances by the raw 32-bit box size when clearing
/// metadata. In particular a zero (extends-to-EOF) size would never advance.
/// Require bounded boxes and retain every non-EXIF byte, including profiles
/// and compressed pixel data, in addition to checking decoded samples.
fn container(mut bytes: &[u8]) -> Result<blake3::Hasher> {
    let mut hash = blake3::Hasher::new();
    hash.update(b"JPEG XL still");
    let mut exif = false;
    while !bytes.is_empty() {
        let header = bytes.get(..8).context("truncated JPEG XL box header")?;
        let len = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
        ensure!(
            len >= 8 && len <= bytes.len(),
            "invalid or unsupported JPEG XL box length"
        );
        let (item, tail) = bytes.split_at(len);
        // The editor inspects four payload bytes even for non-EXIF boxes.
        ensure!(bytes.len() >= 12, "short final JPEG XL box");
        if &header[4..] == b"Exif" || item[4..].starts_with(b"brobExif") {
            ensure!(!exif && len >= 12, "ambiguous JPEG XL EXIF data");
            exif = true;
        } else {
            hash.update(item);
        }
        bytes = tail;
    }
    ensure!(exif, "missing JPEG XL EXIF box");
    Ok(hash)
}

pub(super) fn pixels(data: &[u8], stop: &Stop) -> Result<blake3::Hash> {
    let mut hash = container(data)?;
    let limits = image_limits();
    let mut decoder = JxlImage::builder()
        .pool(JxlThreadPool::none())
        .alloc_tracker(AllocTracker::with_limit(
            limits.max_alloc.context("missing JPEG XL memory limit")? as usize,
        ))
        .build_uninit();
    // Feed the complete container, not just the prefix up to the first
    // displayable image. The decoder rejects duplicate codestream boxes.
    ensure!(
        decoder
            .feed_bytes(data)
            .map_err(anyhow::Error::from_boxed)?
            == data.len(),
        "incomplete JPEG XL container"
    );
    let InitializeResult::Initialized(mut image) =
        decoder.try_init().map_err(anyhow::Error::from_boxed)?
    else {
        anyhow::bail!("incomplete JPEG XL header");
    };
    image.finalize().map_err(anyhow::Error::from_boxed)?;
    let meta = &image.image_header().metadata;
    ensure!(
        meta.animation.is_none()
            && meta.preview.is_none()
            && image.num_loaded_frames() == 1
            && image.num_loaded_keyframes() == 1
            && image.is_loading_done(),
        "requires one complete JPEG XL still"
    );
    ensure!(
        meta.ec_info.len() <= 1 && meta.ec_info.iter().all(|extra| extra.is_alpha()),
        "unsupported JPEG XL extra channels"
    );
    limits.check_dimensions(image.width(), image.height())?;
    running(stop)?;
    let render = image.render_frame(0).map_err(anyhow::Error::from_boxed)?;
    let mut stream = render.stream();
    let (width, height, channels) = (stream.width(), stream.height(), stream.channels());
    ensure!(
        width == image.width()
            && height == image.height()
            && channels as usize == image.pixel_format().channels(),
        "unexpected JPEG XL dimensions or channel count"
    );
    for value in [width, height, channels] {
        hash.update(&value.to_le_bytes());
    }
    // Stream full-precision samples (including alpha), without allocating
    // a second frame or rounding higher bit depths down to 8 bits.
    let mut row = vec![0f32; width as usize * channels as usize];
    for _ in 0..height {
        running(stop)?;
        ensure!(
            stream.write_to_buffer(&mut row) == row.len(),
            "incomplete JPEG XL pixels"
        );
        hash.update(row.as_bytes());
    }
    Ok(hash.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_single_bounded_exif_box_may_change() {
        let exif: &[u8] = b"\0\0\0\x0cExif1234";
        let stream: &[u8] = b"\0\0\0\x0cjxlcdata";
        let sample = [exif, stream].concat();
        let digest = container(&sample).unwrap().finalize();
        let edited = [stream, b"\0\0\0\x0cExif5678"].concat();
        assert_eq!(digest, container(&edited).unwrap().finalize());
        let changed = [exif, b"\0\0\0\x0cjxlcxxxx"].concat();
        assert_ne!(digest, container(&changed).unwrap().finalize());

        assert!(container(stream).is_err());
        for invalid in [exif, b"\0\0\0\0jxlcdata", b"\0\0\0\x0djxlcdata", b"short"] {
            let bytes = [sample.as_slice(), invalid].concat();
            assert!(container(&bytes).is_err());
        }
    }
}

use jpeg_decoder::{DecodeScale, Decoder, Error, PixelFormat, UnsupportedFeature};
use std::io::Cursor;

const PHOTO_420: &[u8] = include_bytes!("fixtures/scaled_photo_420.jpg");
const PHOTO_422: &[u8] = include_bytes!("fixtures/scaled_photo_422.jpg");
const PROGRESSIVE_444: &[u8] = include_bytes!("fixtures/scaled_progressive_444.jpg");
const GRAY: &[u8] = include_bytes!("fixtures/scaled_gray.jpg");
const CMYK: &[u8] = include_bytes!("fixtures/scaled_cmyk.jpg");

fn decode_full(data: &[u8]) -> (Vec<u8>, u16, u16, PixelFormat) {
    let mut decoder = Decoder::new(Cursor::new(data));
    let pixels = decoder.decode().expect("full decode");
    let info = decoder.info().expect("info");
    (pixels, info.width, info.height, info.pixel_format)
}

fn decode_scaled(data: &[u8], scale: DecodeScale) -> (Vec<u8>, u16, u16, PixelFormat) {
    let mut decoder = Decoder::new(Cursor::new(data));
    let dimensions = decoder.set_scale(scale).expect("set_scale");
    let pixels = decoder.decode().expect("scaled decode");
    let info = decoder.info().expect("info");
    assert_eq!(dimensions, (info.width, info.height));
    (pixels, info.width, info.height, info.pixel_format)
}

fn box_downsample(
    pixels: &[u8],
    width: usize,
    height: usize,
    channels: usize,
    dest_width: usize,
    dest_height: usize,
) -> Vec<u8> {
    let mut out = vec![0u8; dest_width * dest_height * channels];
    for dy in 0..dest_height {
        let y0 = dy * height / dest_height;
        let y1 = ((dy + 1) * height / dest_height).max(y0 + 1).min(height);
        for dx in 0..dest_width {
            let x0 = dx * width / dest_width;
            let x1 = ((dx + 1) * width / dest_width).max(x0 + 1).min(width);
            let count = ((y1 - y0) * (x1 - x0)) as u32;
            for channel in 0..channels {
                let mut sum = 0u32;
                for y in y0..y1 {
                    for x in x0..x1 {
                        sum += u32::from(pixels[(y * width + x) * channels + channel]);
                    }
                }
                out[(dy * dest_width + dx) * channels + channel] = (sum / count) as u8;
            }
        }
    }
    out
}

fn mean_abs_error(left: &[u8], right: &[u8]) -> f64 {
    assert_eq!(left.len(), right.len());
    let total: u64 = left
        .iter()
        .zip(right)
        .map(|(&a, &b)| u64::from(a.abs_diff(b)))
        .sum();
    total as f64 / left.len() as f64
}

#[test]
fn explicit_scales_have_predictable_dimensions_for_all_modes() {
    let cases: [(&[u8], u16, u16, PixelFormat); 5] = [
        (PHOTO_420, 101, 77, PixelFormat::RGB24),
        (PHOTO_422, 101, 77, PixelFormat::RGB24),
        (PROGRESSIVE_444, 77, 53, PixelFormat::RGB24),
        (GRAY, 101, 77, PixelFormat::L8),
        (CMYK, 61, 47, PixelFormat::CMYK32),
    ];
    for (data, width, height, format) in cases {
        let bytes_per_pixel = format.pixel_bytes();
        for scale in DecodeScale::ALL {
            let (pixels, out_width, out_height, out_format) = decode_scaled(data, scale);
            let expected = scale.dimensions(width, height);
            assert_eq!((out_width, out_height), expected, "{scale:?}");
            assert_eq!(out_format, format);
            assert_eq!(
                pixels.len(),
                usize::from(out_width) * usize::from(out_height) * bytes_per_pixel
            );
            assert!(pixels.iter().any(|&value| value != pixels[0]));
        }
    }
}

#[test]
fn scaled_decodes_track_full_resolution_box_downsample() {
    for (data, width, height) in [
        (PHOTO_420, 101u16, 77u16),
        (PHOTO_422, 101, 77),
        (PROGRESSIVE_444, 77, 53),
        (GRAY, 101, 77),
    ] {
        let (full, full_width, full_height, format) = decode_full(data);
        assert_eq!((full_width, full_height), (width, height));
        let channels = format.pixel_bytes();
        assert_eq!(
            full.len(),
            usize::from(width) * usize::from(height) * channels
        );
        for scale in [DecodeScale::Half, DecodeScale::Quarter, DecodeScale::Eighth] {
            let (scaled, out_width, out_height, out_format) = decode_scaled(data, scale);
            assert_eq!(out_format, format);
            let reference = box_downsample(
                &full,
                usize::from(width),
                usize::from(height),
                channels,
                usize::from(out_width),
                usize::from(out_height),
            );
            let error = mean_abs_error(&scaled, &reference);
            assert!(
                error <= 8.0,
                "{scale:?} {out_width}x{out_height} mean abs error {error}"
            );
        }
    }
}

#[test]
fn scale_to_fit_never_exceeds_the_bound_when_a_scale_fits() {
    let data = PHOTO_420;
    let cases = [
        ((101u16, 77u16), (101u16, 77u16), (101u16, 77u16)),
        ((100, 77), (51, 39), (51, 39)),
        ((64, 64), (51, 39), (51, 39)),
        ((51, 39), (51, 39), (51, 39)),
        ((50, 39), (26, 20), (26, 20)),
        ((33, 33), (26, 20), (26, 20)),
        ((26, 20), (26, 20), (26, 20)),
        ((25, 20), (13, 10), (13, 10)),
        ((13, 10), (13, 10), (13, 10)),
        // Coarsest supported scale is 1/8, so a smaller bound falls back to
        // 1/8 and leaves final resampling to the caller.
        ((12, 10), (13, 10), (13, 10)),
        ((0, 0), (13, 10), (13, 10)),
    ];
    for ((max_w, max_h), (expected_w, expected_h), _) in cases {
        let mut decoder = Decoder::new(Cursor::new(data));
        let returned = decoder.scale_to_fit(max_w, max_h).expect("scale_to_fit");
        let info = decoder.info().expect("info");
        assert_eq!(returned, (info.width, info.height));
        assert_eq!(returned, (expected_w, expected_h), "bound {max_w}x{max_h}");
        let pixels = decoder.decode().expect("decode fit");
        assert_eq!(
            pixels.len(),
            usize::from(expected_w) * usize::from(expected_h) * 3
        );
    }

    let mut decoder = Decoder::new(Cursor::new(PROGRESSIVE_444));
    assert_eq!(decoder.scale_to_fit(39, 27).expect("fit"), (39, 27));
    let mut decoder = Decoder::new(Cursor::new(PROGRESSIVE_444));
    assert_eq!(decoder.scale_to_fit(38, 27).expect("fit"), (20, 14));
}

#[test]
fn cap_at_or_above_full_size_leaves_pixels_unchanged() {
    let (full, width, height, _) = decode_full(PHOTO_422);
    for bound in [(width, height), (width + 1, height + 17), (1000, 1000)] {
        let mut decoder = Decoder::new(Cursor::new(PHOTO_422));
        assert_eq!(
            decoder.scale_to_fit(bound.0, bound.1).expect("fit"),
            (width, height)
        );
        let pixels = decoder.decode().expect("decode");
        assert_eq!(pixels, full);
    }
    let (_, full_width, full_height, _) = decode_scaled(PHOTO_422, DecodeScale::Full);
    assert_eq!((full_width, full_height), (width, height));
}

#[test]
fn upstream_scale_cover_selection_is_preserved() {
    let mut decoder = Decoder::new(Cursor::new(PHOTO_420));
    assert_eq!(decoder.scale(64, 64).expect("scale"), (101, 77));
    let mut decoder = Decoder::new(Cursor::new(PHOTO_420));
    assert_eq!(decoder.scale(51, 51).expect("scale"), (51, 39));
}

#[test]
fn scaled_staged_bands_match_full_scaled_decode() {
    for data in [PHOTO_420, PHOTO_422, PROGRESSIVE_444, GRAY, CMYK] {
        for scale in DecodeScale::ALL {
            let (full, full_width, full_height, format) = decode_scaled(data, scale);
            let bytes_per_pixel = format.pixel_bytes();
            let mut decoder = Decoder::new(Cursor::new(data));
            assert_eq!(
                decoder.set_scale(scale).expect("set_scale"),
                (full_width, full_height)
            );
            let mut staged = Vec::new();
            let mut bands = Vec::new();
            decoder
                .decode_with_bands(5, |band| {
                    assert_eq!(band.width, u32::from(full_width));
                    assert!(band.height <= 5);
                    assert_eq!(
                        band.data.len(),
                        band.width as usize * band.height as usize * bytes_per_pixel
                    );
                    staged.extend_from_slice(band.data);
                    bands.push((band.y, band.height));
                    true
                })
                .expect("staged scaled decode");
            let mut next_y = 0u32;
            for (y, height) in bands {
                assert_eq!(y, next_y);
                assert!(height > 0);
                next_y += height;
            }
            assert_eq!(next_y, u32::from(full_height));
            assert_eq!(staged, full, "{scale:?}");
        }
    }
}

#[test]
fn scaled_staged_cancellation_and_callback_abort() {
    let mut decoder = Decoder::new(Cursor::new(PHOTO_420));
    decoder
        .scale_to_fit(26, 20)
        .expect("scale_to_fit quarter set");
    let error = decoder
        .decode_with_bands(4, |_band| false)
        .expect_err("sink cancel");
    assert!(matches!(error, Error::Cancelled));

    let mut decoder = Decoder::new(Cursor::new(PROGRESSIVE_444));
    decoder
        .scale_to_fit(20, 14)
        .expect("scale_to_fit quarter set");
    let error = decoder
        .decode_with_bands(3, |_band| false)
        .expect_err("progressive sink cancel");
    assert!(matches!(error, Error::Cancelled));

    let mut decoder = Decoder::new(Cursor::new(PHOTO_420));
    decoder
        .scale_to_fit(13, 10)
        .expect("scale_to_fit eighth set");
    decoder.set_cancel_callback(|| true);
    let error = decoder
        .decode_with_bands(4, |_band| true)
        .expect_err("callback cancel");
    assert!(matches!(error, Error::Cancelled));
}

#[test]
fn lossless_scaling_is_rejected() {
    // SOI + SOF3 (lossless) for a 1x1 8-bit grayscale image.
    let lossless = [
        0xFF, 0xD8, 0xFF, 0xC3, 0x00, 0x0B, 8, 0, 1, 0, 1, 1, 1, 0x11, 0, 0xFF, 0xD9,
    ];
    for result in [
        Decoder::new(Cursor::new(lossless)).set_scale(DecodeScale::Half),
        Decoder::new(Cursor::new(lossless)).scale_to_fit(1, 1),
        Decoder::new(Cursor::new(lossless)).scale(1, 1),
    ] {
        assert!(matches!(
            result,
            Err(Error::Unsupported(UnsupportedFeature::LosslessScaling))
        ));
    }
}

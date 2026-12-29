use crate::model::MODEL_SIZE;

pub fn preprocess_rgba(rgba: &[u8], width: usize, height: usize) -> Vec<f32> {
    preprocess_rgba_crop(rgba, width, height, 0, 0, width, height)
}

pub fn preprocess_rgba_crop(
    rgba: &[u8],
    width: usize,
    height: usize,
    crop_x: usize,
    crop_y: usize,
    crop_w: usize,
    crop_h: usize,
) -> Vec<f32> {
    preprocess_rgba_crop_sized(
        rgba, width, height, crop_x, crop_y, crop_w, crop_h, MODEL_SIZE,
    )
}

pub fn preprocess_rgba_crop_sized(
    rgba: &[u8],
    width: usize,
    height: usize,
    crop_x: usize,
    crop_y: usize,
    crop_w: usize,
    crop_h: usize,
    target_size: usize,
) -> Vec<f32> {
    let mut bgr = vec![0u8; width * height * 3];
    let pixels = rgba.chunks_exact(4);
    for (index, pixel) in pixels.enumerate() {
        let base = index * 3;
        bgr[base] = pixel[2];
        bgr[base + 1] = pixel[1];
        bgr[base + 2] = pixel[0];
    }
    let (bw, bh) = if crop_w > 0 && crop_h > 0 {
        (crop_w, crop_h)
    } else {
        (width, height)
    };
    if bw != width || bh != height || crop_x != 0 || crop_y != 0 {
        let mut cropped = vec![0u8; bw * bh * 3];
        for y in 0..bh {
            let sy = (crop_y + y).min(height.saturating_sub(1));
            let src = (sy * width + crop_x.min(width.saturating_sub(1))) * 3;
            let copy_w = bw.min(width.saturating_sub(crop_x));
            cropped[y * bw * 3..y * bw * 3 + copy_w * 3]
                .copy_from_slice(&bgr[src..src + copy_w * 3]);
        }
        return build_tensor(
            &resize_bilinear(&cropped, bw, bh, target_size, target_size),
            target_size,
        );
    }
    build_tensor(
        &resize_bilinear(&bgr, width, height, target_size, target_size),
        target_size,
    )
}

fn build_tensor(resized: &[u8], target_size: usize) -> Vec<f32> {
    let plane = target_size * target_size;
    let mut out = vec![0.0f32; 3 * plane];
    let scale = 1.0f32 / 255.0;
    for index in 0..plane {
        let src = index * 3;
        out[index] = resized[src] as f32 * scale;
        out[plane + index] = resized[src + 1] as f32 * scale;
        out[2 * plane + index] = resized[src + 2] as f32 * scale;
    }
    out
}

fn resize_bilinear(
    src: &[u8],
    width: usize,
    height: usize,
    target_w: usize,
    target_h: usize,
) -> Vec<u8> {
    let mut out = vec![0u8; target_w * target_h * 3];
    let x_taps: Vec<(usize, usize, f64)> = (0..target_w)
        .map(|x| {
            let source_x = (x as f64 + 0.5) * width as f64 / target_w as f64 - 0.5;
            let x0 = source_x.floor().max(0.0) as usize;
            let x1 = (x0 + 1).min(width - 1);
            let wx = (source_x - x0 as f64).clamp(0.0, 1.0);
            (x0, x1, wx)
        })
        .collect();
    for y in 0..target_h {
        let source_y = (y as f64 + 0.5) * height as f64 / target_h as f64 - 0.5;
        let y0 = source_y.floor().max(0.0) as usize;
        let y1 = (y0 + 1).min(height - 1);
        let wy = (source_y - y0 as f64).clamp(0.0, 1.0);
        let row0 = y0 * width * 3;
        let row1 = y1 * width * 3;
        for (x, &(x0, x1, wx)) in x_taps.iter().enumerate() {
            let i0 = row0 + x0 * 3;
            let i1 = row0 + x1 * 3;
            let j0 = row1 + x0 * 3;
            let j1 = row1 + x1 * 3;
            let o = (y * target_w + x) * 3;
            for channel in 0..3 {
                let top =
                    f64::from(src[i0 + channel]) * (1.0 - wx) + f64::from(src[i1 + channel]) * wx;
                let bottom =
                    f64::from(src[j0 + channel]) * (1.0 - wx) + f64::from(src[j1 + channel]) * wx;
                out[o + channel] = (top * (1.0 - wy) + bottom * wy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

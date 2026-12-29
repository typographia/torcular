use std::sync::Mutex;

static ATLAS: Mutex<Vec<f32>> = Mutex::new(Vec::new());
static WEIGHTS: Mutex<Vec<u8>> = Mutex::new(Vec::new());

fn ensure_weights(len: usize) -> *mut u8 {
    let mut buf = WEIGHTS.lock().unwrap();
    if buf.len() < len {
        buf.resize(len, 0);
    }
    buf.as_mut_ptr()
}

fn ensure(len: usize) -> *mut f32 {
    let mut buf = ATLAS.lock().unwrap();
    if buf.len() < len {
        buf.resize(len, 0.0);
    }
    buf.as_mut_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn tl_pack_atlas_nchw(
    input: *const f32,
    channels: usize,
    in_pix: usize,
    pix_w: usize,
    pix_rows: usize,
    in_cg: usize,
) -> *mut f32 {
    let out_len = pix_w * pix_rows * in_cg * 4;
    let out = ensure(out_len);
    let plane = pix_rows * pix_w * 4;
    for cg in 0..in_cg {
        let c0 = cg * 4;
        let dst = out.add(cg * plane);
        if c0 + 3 < channels {
            let p0 = input.add(c0 * in_pix);
            let p1 = input.add((c0 + 1) * in_pix);
            let p2 = input.add((c0 + 2) * in_pix);
            let p3 = input.add((c0 + 3) * in_pix);
            let mut p = 0usize;
            while p + 4 <= in_pix {
                let d = dst.add(p * 4);
                *d = *p0.add(p);
                *d.add(1) = *p1.add(p);
                *d.add(2) = *p2.add(p);
                *d.add(3) = *p3.add(p);
                *d.add(4) = *p0.add(p + 1);
                *d.add(5) = *p1.add(p + 1);
                *d.add(6) = *p2.add(p + 1);
                *d.add(7) = *p3.add(p + 1);
                *d.add(8) = *p0.add(p + 2);
                *d.add(9) = *p1.add(p + 2);
                *d.add(10) = *p2.add(p + 2);
                *d.add(11) = *p3.add(p + 2);
                *d.add(12) = *p0.add(p + 3);
                *d.add(13) = *p1.add(p + 3);
                *d.add(14) = *p2.add(p + 3);
                *d.add(15) = *p3.add(p + 3);
                p += 4;
            }
            while p < in_pix {
                let d = dst.add(p * 4);
                *d = *p0.add(p);
                *d.add(1) = *p1.add(p);
                *d.add(2) = *p2.add(p);
                *d.add(3) = *p3.add(p);
                p += 1;
            }
        } else {
            let avail = channels.saturating_sub(c0);
            for p in 0..in_pix {
                let d = dst.add(p * 4);
                *d = if avail > 0 {
                    *input.add(c0 * in_pix + p)
                } else {
                    0.0
                };
                *d.add(1) = if avail > 1 {
                    *input.add((c0 + 1) * in_pix + p)
                } else {
                    0.0
                };
                *d.add(2) = if avail > 2 {
                    *input.add((c0 + 2) * in_pix + p)
                } else {
                    0.0
                };
                *d.add(3) = 0.0;
            }
        }
    }
    out
}

#[no_mangle]
pub unsafe extern "C" fn tl_pack_atlas_tokens(
    input: *const f32,
    tokens: usize,
    cols: usize,
    pix_w: usize,
    pix_rows: usize,
    in_cg: usize,
) -> *mut f32 {
    let out_len = pix_w * pix_rows * in_cg * 4;
    let out = ensure(out_len);
    let plane = pix_rows * pix_w * 4;
    for cg in 0..in_cg {
        let c = cg * 4;
        let dst = out.add(cg * plane);
        for t in 0..tokens {
            let s = input.add(t * cols + c);
            let d = dst.add(t * 4);
            *d = *s;
            *d.add(1) = *s.add(1);
            *d.add(2) = *s.add(2);
            *d.add(3) = *s.add(3);
        }
    }
    out
}

#[no_mangle]
pub unsafe extern "C" fn tl_pack_w3(src: *const u8, out_c: usize, in_c: usize) -> *mut u8 {
    let plane = out_c * in_c;
    let out = ensure_weights(9 * plane);
    for oc in 0..out_c {
        let row = src.add(oc * in_c * 9);
        let dst = out.add(oc * in_c);
        for ic in 0..in_c {
            let s = row.add(ic * 9);
            let base = dst.add(ic);
            *base = *s;
            *base.add(plane) = *s.add(1);
            *base.add(2 * plane) = *s.add(2);
            *base.add(3 * plane) = *s.add(3);
            *base.add(4 * plane) = *s.add(4);
            *base.add(5 * plane) = *s.add(5);
            *base.add(6 * plane) = *s.add(6);
            *base.add(7 * plane) = *s.add(7);
            *base.add(8 * plane) = *s.add(8);
        }
    }
    out
}

#[no_mangle]
pub unsafe extern "C" fn tl_pack_wgen(
    src: *const u8,
    out_c: usize,
    in_c: usize,
    taps: usize,
    out_c4: usize,
    in_c4: usize,
) -> *mut u8 {
    let out_len = taps * out_c4 * in_c4;
    let out = ensure_weights(out_len);
    std::ptr::write_bytes(out, 0, out_len);
    for oc in 0..out_c {
        let row = src.add(oc * in_c * taps);
        for ic in 0..in_c {
            let s = row.add(ic * taps);
            for tap in 0..taps {
                *out.add((tap * out_c4 + oc) * in_c4 + ic) = *s.add(tap);
            }
        }
    }
    out
}

#[no_mangle]
pub unsafe extern "C" fn tl_pack_wdw(src: *const u8, channels: usize, taps: usize) -> *mut u8 {
    let cg_count = channels / 4;
    let out = ensure_weights(channels * taps);
    for oc in 0..channels {
        let cg = oc >> 2;
        let r = oc & 3;
        let row = src.add(oc * taps);
        for tap in 0..taps {
            *out.add((tap * cg_count + cg) * 4 + r) = *row.add(tap);
        }
    }
    out
}

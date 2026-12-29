use crate::simd::Vec8;
use std::collections::HashMap;

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
extern "C" {
    fn tl_webgl2_available() -> i32;
    fn tl_webgl2_conv1x1(
        input: *const f32,
        in_c: usize,
        spatial: usize,
        weights: *const u8,
        scales: *const f32,
        bias: *const f32,
        out_c: usize,
        output: *mut f32,
        activation: usize,
        input_handle: i32,
        hold_out: i32,
        handle_out: *mut i32,
    ) -> i32;
    fn tl_webgl2_conv3x3(
        input: *const f32,
        in_c: usize,
        in_h: usize,
        in_w: usize,
        weights: *const u8,
        scales: *const f32,
        bias: *const f32,
        out_c: usize,
        stride: usize,
        out_h: usize,
        out_w: usize,
        output: *mut f32,
        activation: usize,
        input_handle: i32,
    ) -> i32;
    fn tl_webgl2_convgen(
        input: *const f32,
        in_c: usize,
        in_h: usize,
        in_w: usize,
        weights: *const u8,
        scales: *const f32,
        bias: *const f32,
        out_c: usize,
        kh: usize,
        kw: usize,
        stride_h: usize,
        stride_w: usize,
        pad_h: usize,
        pad_w: usize,
        dil_h: usize,
        dil_w: usize,
        out_h: usize,
        out_w: usize,
        output: *mut f32,
        activation: usize,
    ) -> i32;
    fn tl_webgl2_slow_transfer() -> i32;
    fn tl_webgl2_pin_encoder(input: *const f32, tokens: usize, cols: usize) -> i32;
    fn tl_webgl2_unpin_encoder(handle: i32);
    fn tl_webgl2_sample_value(params: *const usize) -> i32;
    fn tl_webgl2_s2r_closure(adjacency: *const f32, n: usize, output: *mut f32) -> i32;
    fn tl_webgl2_upsample2x(
        input_handle: i32,
        in_c: usize,
        in_h: usize,
        in_w: usize,
        handle_out: *mut i32,
    ) -> i32;
    fn tl_webgl2_read_pinned(handle: i32, output: *mut f32) -> i32;
    fn tl_webgl2_self_attention(params: *const usize) -> i32;
    fn tl_webgl2_depthwise(
        input: *const f32,
        channels: usize,
        in_h: usize,
        in_w: usize,
        weights: *const u8,
        scales: *const f32,
        bias: *const f32,
        out_c: usize,
        kh: usize,
        kw: usize,
        stride_h: usize,
        stride_w: usize,
        pad_h: usize,
        pad_w: usize,
        dil_h: usize,
        dil_w: usize,
        out_h: usize,
        out_w: usize,
        output: *mut f32,
        activation: usize,
    ) -> i32;
    fn tl_webgl2_backbone_block(params: *const usize) -> i32;
    fn tl_webgl2_backbone_dw_block(params: *const usize) -> i32;
    fn tl_webgl2_csp_block(params: *const usize) -> i32;
    fn tl_webgl2_stems(params: *const usize) -> i32;
    fn tl_webgl2_linear_pair(params: *const usize) -> i32;
    fn tl_webgl2_backbone_dw_chain(params: *const usize) -> i32;
    fn tl_webgl2_conv1x1_pair(
        input: *const f32,
        in_c: usize,
        spatial: usize,
        w1: *const u8,
        s1: *const f32,
        b1: *const f32,
        mid_c: usize,
        w2: *const u8,
        s2: *const f32,
        b2: *const f32,
        out_c: usize,
        output: *mut f32,
        act1: usize,
        act2: usize,
    ) -> i32;
    fn tl_webgl2_bottleneck(
        input: *const f32,
        in_c: usize,
        in_h: usize,
        in_w: usize,
        w3: *const u8,
        s3: *const f32,
        b3: *const f32,
        w1: *const u8,
        s1: *const f32,
        b1: *const f32,
        out_c: usize,
        output: *mut f32,
    ) -> i32;
    fn tl_webgl2_mlp(
        input: *const f32,
        tokens: usize,
        fc1w: *const u8,
        fc1s: *const f32,
        fc1b: *const f32,
        fc2w: *const u8,
        fc2s: *const f32,
        fc2b: *const f32,
        in_c: usize,
        hidden: usize,
        out_c: usize,
        output: *mut f32,
        act: i32,
    ) -> i32;
    fn tl_webgl2_linear_direct(
        input: *const f32,
        tokens: usize,
        weights: *const u8,
        scales: *const f32,
        bias: *const f32,
        rows: usize,
        cols: usize,
        output: *mut f32,
    ) -> i32;
    fn tl_webgl2_linear(
        input: *const f32,
        tokens: usize,
        weights: *const u8,
        scales: *const f32,
        bias: *const f32,
        rows: usize,
        cols: usize,
        output: *mut f32,
    ) -> i32;
    fn tl_webgl2_encoder_head(
        input: *const f32,
        tokens: usize,
        cols: usize,
        mask: *const f32,
        enc_w: *const u8,
        enc_s: *const f32,
        enc_b: *const f32,
        enc_rows: usize,
        ln_w: *const f32,
        ln_b: *const f32,
        eps: f32,
        sc_w: *const u8,
        sc_s: *const f32,
        sc_b: *const f32,
        sc_rows: usize,
        scores: *mut f32,
        states_handle: *mut i32,
    ) -> i32;
    fn tl_webgl2_gather_rows(
        handle: i32,
        indices: *const u32,
        count: usize,
        output: *mut f32,
    ) -> i32;
    fn tl_webgl2_reset();
}

#[cfg(target_arch = "wasm32")]
fn uninit_output(len: usize) -> Vec<std::mem::MaybeUninit<f32>> {
    let mut buf = Vec::with_capacity(len);
    unsafe {
        buf.set_len(len);
    }
    buf
}

#[cfg(target_arch = "wasm32")]
unsafe fn assume_written(buf: Vec<std::mem::MaybeUninit<f32>>) -> Vec<f32> {
    let len = buf.len();
    let cap = buf.capacity();
    let ptr = buf.as_ptr() as *mut f32;
    std::mem::forget(buf);
    Vec::from_raw_parts(ptr, len, cap)
}

pub fn linear_pair_gpu(
    first: &Linear,
    second: &Linear,
    input: &[f32],
    tokens: usize,
) -> Option<(Vec<f32>, Vec<f32>)> {
    #[cfg(target_arch = "wasm32")]
    {
        let cols = first.weight.cols;
        let rows1 = first.weight.rows;
        let rows2 = second.weight.rows;
        if tokens == 0
            || cols == 0
            || rows1 == 0
            || rows2 == 0
            || cols % 4 != 0
            || rows1 % 4 != 0
            || rows2 % 4 != 0
            || second.weight.cols != cols
            || input.len() < tokens.saturating_mul(cols)
        {
            return None;
        }
        if unsafe { tl_webgl2_available() } == 0 {
            return None;
        }
        let mut out1 = uninit_output(tokens * rows1);
        let mut out2 = uninit_output(tokens * rows2);
        let mut params = [0usize; 13];
        params[0] = input.as_ptr() as usize;
        params[1] = tokens;
        params[2] = first.weight.raw_data().as_ptr() as usize;
        params[3] = first.weight.scales_slice().as_ptr() as usize;
        params[4] = first.bias.as_ptr() as usize;
        params[5] = rows1;
        params[6] = cols;
        params[7] = second.weight.raw_data().as_ptr() as usize;
        params[8] = second.weight.scales_slice().as_ptr() as usize;
        params[9] = second.bias.as_ptr() as usize;
        params[10] = rows2;
        params[11] = out1.as_mut_ptr() as usize;
        params[12] = out2.as_mut_ptr() as usize;
        let ok = unsafe { tl_webgl2_linear_pair(params.as_ptr()) };
        if ok == 1 {
            return Some((unsafe { assume_written(out1) }, unsafe {
                assume_written(out2)
            }));
        }
    }
    let _ = (first, second, input, tokens);
    None
}

#[cfg(target_arch = "wasm32")]
pub fn mlp_gpu(
    fc1: &Linear,
    fc2: &Linear,
    input: &[f32],
    tokens: usize,
    act: i32,
) -> Option<Vec<f32>> {
    let in_c = fc1.weight.cols;
    let hidden = fc1.weight.rows;
    let out_c = fc2.weight.rows;
    if in_c == 0
        || hidden == 0
        || out_c == 0
        || tokens == 0
        || hidden % 4 != 0
        || out_c % 4 != 0
        || fc2.weight.cols != hidden
        || input.len() < tokens * in_c
    {
        return None;
    }
    if unsafe { tl_webgl2_available() } == 0 {
        return None;
    }
    let mut output = uninit_output(tokens * out_c);
    let ok = unsafe {
        tl_webgl2_mlp(
            input.as_ptr(),
            tokens,
            fc1.weight.raw_data().as_ptr(),
            fc1.weight.scales_slice().as_ptr(),
            fc1.bias.as_ptr(),
            fc2.weight.raw_data().as_ptr(),
            fc2.weight.scales_slice().as_ptr(),
            fc2.bias.as_ptr(),
            in_c,
            hidden,
            out_c,
            output.as_mut_ptr() as *mut f32,
            act,
        )
    };
    if ok == 1 {
        Some(unsafe { assume_written(output) })
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
pub fn self_attention_gpu(
    q_proj: &Linear,
    k_proj: &Linear,
    v_proj: &Linear,
    out_proj: &Linear,
    qk_input: &[f32],
    v_input: &[f32],
    tokens: usize,
    dim: usize,
) -> Option<Vec<f32>> {
    #[cfg(target_arch = "wasm32")]
    {
        if tokens == 0
            || dim != 256
            || qk_input.len() != tokens * dim
            || v_input.len() != tokens * dim
        {
            return None;
        }
        for lin in [q_proj, k_proj, v_proj, out_proj] {
            if lin.weight.rows != dim || lin.weight.cols != dim || lin.bias.len() != dim {
                return None;
            }
        }
        if unsafe { tl_webgl2_available() } == 0 {
            return None;
        }
        let mut output = uninit_output(tokens * dim);
        let mut params = [0usize; 17];
        params[0] = qk_input.as_ptr() as usize;
        params[1] = v_input.as_ptr() as usize;
        params[2] = tokens;
        params[3] = dim;
        params[4] = q_proj.weight.raw_data().as_ptr() as usize;
        params[5] = q_proj.weight.scales_slice().as_ptr() as usize;
        params[6] = q_proj.bias.as_ptr() as usize;
        params[7] = k_proj.weight.raw_data().as_ptr() as usize;
        params[8] = k_proj.weight.scales_slice().as_ptr() as usize;
        params[9] = k_proj.bias.as_ptr() as usize;
        params[10] = v_proj.weight.raw_data().as_ptr() as usize;
        params[11] = v_proj.weight.scales_slice().as_ptr() as usize;
        params[12] = v_proj.bias.as_ptr() as usize;
        params[13] = out_proj.weight.raw_data().as_ptr() as usize;
        params[14] = out_proj.weight.scales_slice().as_ptr() as usize;
        params[15] = out_proj.bias.as_ptr() as usize;
        params[16] = output.as_mut_ptr() as usize;
        let ok = unsafe { tl_webgl2_self_attention(params.as_ptr()) };
        if ok == 1 {
            return Some(unsafe { assume_written(output) });
        }
    }
    let _ = (
        q_proj, k_proj, v_proj, out_proj, qk_input, v_input, tokens, dim,
    );
    None
}

pub fn pin_encoder_matrix(input: &[f32], tokens: usize, cols: usize) -> i32 {
    #[cfg(target_arch = "wasm32")]
    {
        if tokens == 0 || cols == 0 || input.len() != tokens.saturating_mul(cols) {
            return 0;
        }
        if unsafe { tl_webgl2_available() } == 0 {
            return 0;
        }
        return unsafe { tl_webgl2_pin_encoder(input.as_ptr(), tokens, cols) };
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (input, tokens, cols);
        0
    }
}

pub fn unpin_encoder_matrix(handle: i32) {
    #[cfg(target_arch = "wasm32")]
    {
        if handle > 0 {
            unsafe {
                tl_webgl2_unpin_encoder(handle);
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = handle;
    }
}

pub fn encoder_head_gpu(
    input: &[f32],
    mask: &[f32],
    tokens: usize,
    cols: usize,
    enc_output: &Linear,
    norm: &LayerNorm,
    score_head: &Linear,
) -> Option<(Vec<f32>, i32, i32)> {
    #[cfg(target_arch = "wasm32")]
    {
        let enc_rows = enc_output.out_features();
        let sc_rows = score_head.out_features();
        let token_groups = tokens.saturating_add(3) / 4;
        if tokens == 0
            || cols == 0
            || cols % 4 != 0
            || input.len() != tokens.saturating_mul(cols)
            || mask.len() != token_groups.saturating_mul(4)
            || enc_output.weight.cols != cols
            || enc_rows == 0
            || enc_rows % 4 != 0
            || norm.weight.len() != enc_rows
            || norm.bias.len() != enc_rows
            || score_head.weight.cols != enc_rows
            || sc_rows == 0
        {
            return None;
        }
        if unsafe { tl_webgl2_available() } == 0 {
            return None;
        }
        let mut scores = uninit_output(tokens);
        let mut states_handle = 0i32;
        let handle = unsafe {
            tl_webgl2_encoder_head(
                input.as_ptr(),
                tokens,
                cols,
                mask.as_ptr(),
                enc_output.weight.raw_data().as_ptr(),
                enc_output.weight.scales_slice().as_ptr(),
                enc_output.bias.as_ptr(),
                enc_rows,
                norm.weight.as_ptr(),
                norm.bias.as_ptr(),
                norm.eps,
                score_head.weight.raw_data().as_ptr(),
                score_head.weight.scales_slice().as_ptr(),
                score_head.bias.as_ptr(),
                sc_rows,
                scores.as_mut_ptr() as *mut f32,
                &mut states_handle,
            )
        };
        if handle > 0 && states_handle > 0 {
            return Some((unsafe { assume_written(scores) }, handle, states_handle));
        }
    }
    let _ = (input, mask, tokens, cols, enc_output, norm, score_head);
    None
}

pub fn gather_rows_gpu(handle: i32, indices: &[usize], cols: usize) -> Option<Vec<f32>> {
    #[cfg(target_arch = "wasm32")]
    {
        let count = indices.len();
        if handle <= 0 || count == 0 || cols == 0 || cols % 4 != 0 {
            return None;
        }
        let mut idx = Vec::with_capacity(count);
        for &i in indices {
            idx.push(u32::try_from(i).ok()?);
        }
        let mut out = uninit_output(count.saturating_mul(cols));
        let ok = unsafe {
            tl_webgl2_gather_rows(handle, idx.as_ptr(), count, out.as_mut_ptr() as *mut f32)
        };
        if ok == 1 {
            return Some(unsafe { assume_written(out) });
        }
    }
    let _ = (handle, indices, cols);
    None
}

#[allow(clippy::too_many_arguments)]
pub fn sample_value_proj_gpu(
    handle: i32,
    offsets: &[f32],
    weights: &[f32],
    rects: &[f32],
    value_proj: &Linear,
    out_proj: &Linear,
    shapes: &[(usize, usize)],
    starts: &[usize],
    queries: usize,
    dim: usize,
) -> Option<Vec<f32>> {
    #[cfg(target_arch = "wasm32")]
    {
        if handle <= 0 || dim != 256 || queries == 0 || shapes.len() != 3 || starts.len() != 3 {
            return None;
        }
        if value_proj.weight.rows != dim
            || value_proj.weight.cols != dim
            || value_proj.bias.len() != dim
            || out_proj.weight.rows != dim
            || out_proj.weight.cols != dim
            || out_proj.bias.len() != dim
            || rects.len() != queries * 4
            || offsets.len() != queries * 8 * 24
            || weights.len() != queries * 8 * 12
        {
            return None;
        }
        let mut output = uninit_output(queries * dim);
        let mut params = [0usize; 22];
        params[0] = handle as usize;
        params[1] = offsets.as_ptr() as usize;
        params[2] = weights.as_ptr() as usize;
        params[3] = rects.as_ptr() as usize;
        params[4] = value_proj.weight.raw_data().as_ptr() as usize;
        params[5] = value_proj.weight.scales_slice().as_ptr() as usize;
        params[6] = value_proj.bias.as_ptr() as usize;
        params[7] = output.as_mut_ptr() as usize;
        params[8] = shapes[0].0;
        params[9] = shapes[0].1;
        params[10] = starts[0];
        params[11] = shapes[1].0;
        params[12] = shapes[1].1;
        params[13] = starts[1];
        params[14] = shapes[2].0;
        params[15] = shapes[2].1;
        params[16] = starts[2];
        params[17] = queries;
        params[18] = dim;
        params[19] = out_proj.weight.raw_data().as_ptr() as usize;
        params[20] = out_proj.weight.scales_slice().as_ptr() as usize;
        params[21] = out_proj.bias.as_ptr() as usize;
        let ok = unsafe { tl_webgl2_sample_value(params.as_ptr()) };
        if ok == 1 {
            return Some(unsafe { assume_written(output) });
        }
    }
    let _ = (
        handle, offsets, weights, rects, value_proj, out_proj, shapes, starts, queries, dim,
    );
    None
}

#[cfg(target_arch = "wasm32")]
pub fn slow_transfer_profile() -> bool {
    unsafe { tl_webgl2_slow_transfer() != 0 }
}

pub fn webgl2_reset() {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        tl_webgl2_reset();
    }
}

pub const DTYPE_INT8: u8 = 1;
pub const DTYPE_Q4_DEPRECATED: u8 = 2;

struct Entry {
    kind: u8,
    dims: Vec<usize>,
    data_offset: usize,
    data_len: usize,
    scale_offset: usize,
    scale_len: usize,
}

pub struct ModelFile {
    bytes: Vec<u8>,
    entries: HashMap<String, Entry>,
}

impl ModelFile {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, String> {
        if bytes.len() < 16 || &bytes[..4] != b"TLM1" {
            return Err("bad layout model magic".to_string());
        }
        let version = read_u32(&bytes, 4)?;
        if version != 1 {
            return Err(format!("unsupported layout model version {version}"));
        }
        let dtype = read_u32(&bytes, 8)? as u8;
        if dtype == DTYPE_Q4_DEPRECATED {
            return Err(
                "layout model q4 quantization is deprecated; export with --dtype int8".to_string(),
            );
        }
        if dtype != DTYPE_INT8 {
            return Err(format!("unsupported layout model dtype {dtype}"));
        }
        let count = read_u32(&bytes, 12)? as usize;
        let mut pos = 16usize;
        let mut raw_entries = Vec::with_capacity(count);
        for _ in 0..count {
            if pos + 2 > bytes.len() {
                return Err("truncated layout model header".to_string());
            }
            let name_len = u16::from_le_bytes([bytes[pos], bytes[pos + 1]]) as usize;
            pos += 2;
            if pos + name_len > bytes.len() {
                return Err("truncated layout model tensor name".to_string());
            }
            let name = std::str::from_utf8(&bytes[pos..pos + name_len])
                .map_err(|e| format!("bad tensor name: {e}"))?
                .to_string();
            pos += name_len;
            if pos + 2 > bytes.len() {
                return Err("truncated layout model tensor header".to_string());
            }
            let kind = bytes[pos];
            let rank = bytes[pos + 1] as usize;
            pos += 2;
            if pos + rank * 4 + 32 > bytes.len() {
                return Err("truncated layout model tensor dims".to_string());
            }
            let mut dims = Vec::with_capacity(rank);
            for _ in 0..rank {
                dims.push(read_u32(&bytes, pos)? as usize);
                pos += 4;
            }
            let data_offset = read_u64(&bytes, pos)? as usize;
            let data_len = read_u64(&bytes, pos + 8)? as usize;
            let scale_offset = read_u64(&bytes, pos + 16)? as usize;
            let scale_len = read_u64(&bytes, pos + 24)? as usize;
            pos += 32;
            raw_entries.push((
                name,
                Entry {
                    kind,
                    dims,
                    data_offset,
                    data_len,
                    scale_offset,
                    scale_len,
                },
            ));
        }
        let data_start = pos;
        let mut entries = HashMap::with_capacity(count);
        for (name, mut entry) in raw_entries {
            let total = bytes
                .len()
                .checked_sub(data_start)
                .ok_or_else(|| "bad layout model data".to_string())?;
            if entry.data_offset + entry.data_len > total {
                return Err(format!("tensor {name} data out of bounds"));
            }
            if entry.scale_len > 0 && entry.scale_offset + entry.scale_len > total {
                return Err(format!("tensor {name} scales out of bounds"));
            }
            entry.data_offset += data_start;
            if entry.scale_len > 0 {
                entry.scale_offset += data_start;
            }
            entries.insert(name, entry);
        }
        Ok(Self { bytes, entries })
    }

    pub fn f32_vec(&self, name: &str) -> Result<Vec<f32>, String> {
        let entry = self
            .entries
            .get(name)
            .ok_or_else(|| format!("missing tensor {name}"))?;
        if entry.kind != 0 || entry.data_len % 4 != 0 {
            return Err(format!("tensor {name} is not f32"));
        }
        let slice = &self.bytes[entry.data_offset..entry.data_offset + entry.data_len];
        let mut out = Vec::with_capacity(entry.data_len / 4);
        for chunk in slice.chunks_exact(4) {
            out.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
        Ok(out)
    }

    pub fn scalar(&self, name: &str) -> Result<f32, String> {
        let values = self.f32_vec(name)?;
        values
            .first()
            .copied()
            .ok_or_else(|| format!("tensor {name} is empty"))
    }

    pub fn quant(&self, name: &str) -> Result<QMatrix, String> {
        let entry = self
            .entries
            .get(name)
            .ok_or_else(|| format!("missing tensor {name}"))?;
        if entry.kind != 1 || entry.dims.len() != 2 {
            return Err(format!("tensor {name} is not a quantized matrix"));
        }
        let rows = entry.dims[0];
        let cols = entry.dims[1];
        let data = &self.bytes[entry.data_offset..entry.data_offset + entry.data_len];
        let scale_bytes = &self.bytes[entry.scale_offset..entry.scale_offset + entry.scale_len];
        if scale_bytes.len() != rows * 4 {
            return Err(format!("tensor {name} has wrong scale count"));
        }
        let mut scales = Vec::with_capacity(rows);
        for chunk in scale_bytes.chunks_exact(4) {
            scales.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
        let expected = rows * cols;
        if data.len() != expected {
            return Err(format!(
                "tensor {name} has {} data bytes, expected {expected}",
                data.len()
            ));
        }
        let mut row_sums = Vec::with_capacity(rows);
        for r in 0..rows {
            let row = &data[r * cols..(r + 1) * cols];
            let mut sum = 0i32;
            for &b in row {
                sum += b as i8 as i32;
            }
            row_sums.push(sum);
        }
        Ok(QMatrix {
            rows,
            cols,
            data: data.to_vec(),
            scales,
            row_sums,
        })
    }

    pub fn linear(&self, prefix: &str) -> Result<Linear, String> {
        let weight = self.quant(&format!("{prefix}.weight"))?;
        let bias = self.f32_vec(&format!("{prefix}.bias"))?;
        if bias.len() != weight.rows {
            return Err(format!("{prefix}: bias length mismatch"));
        }
        Ok(Linear { weight, bias })
    }

    pub fn conv(
        &self,
        prefix: &str,
        kernel: (usize, usize),
        stride: usize,
        pad: usize,
        dilation: usize,
        groups: usize,
    ) -> Result<Conv2d, String> {
        self.conv_asym(
            prefix,
            kernel,
            (stride, stride),
            (pad, pad),
            (dilation, dilation),
            groups,
        )
    }

    pub fn conv_asym(
        &self,
        prefix: &str,
        kernel: (usize, usize),
        stride: (usize, usize),
        pad: (usize, usize),
        dilation: (usize, usize),
        groups: usize,
    ) -> Result<Conv2d, String> {
        let weight = self.quant(&format!("{prefix}.weight"))?;
        let bias = self.f32_vec(&format!("{prefix}.bias"))?;
        let (kh, kw) = kernel;
        if weight.rows % groups != 0 || weight.cols % (kh * kw) != 0 {
            return Err(format!("{prefix}: invalid conv weight shape"));
        }
        let in_per_group = weight.cols / (kh * kw);
        if bias.len() != weight.rows {
            return Err(format!("{prefix}: invalid conv bias length"));
        }
        let out_per_group = weight.rows / groups;
        Ok(Conv2d {
            weight,
            bias,
            allow_int8: true,
            groups,
            in_per_group,
            out_per_group,
            kh,
            kw,
            stride_h: stride.0,
            stride_w: stride.1,
            pad_h: pad.0,
            pad_w: pad.1,
            dil_h: dilation.0,
            dil_w: dilation.1,
        })
    }
}

fn read_u32(bytes: &[u8], pos: usize) -> Result<u32, String> {
    if pos + 4 > bytes.len() {
        return Err("truncated layout model header".to_string());
    }
    Ok(u32::from_le_bytes([
        bytes[pos],
        bytes[pos + 1],
        bytes[pos + 2],
        bytes[pos + 3],
    ]))
}

fn read_u64(bytes: &[u8], pos: usize) -> Result<u64, String> {
    if pos + 8 > bytes.len() {
        return Err("truncated layout model header".to_string());
    }
    Ok(u64::from_le_bytes([
        bytes[pos],
        bytes[pos + 1],
        bytes[pos + 2],
        bytes[pos + 3],
        bytes[pos + 4],
        bytes[pos + 5],
        bytes[pos + 6],
        bytes[pos + 7],
    ]))
}

#[derive(Clone)]
pub struct QMatrix {
    pub rows: usize,
    pub cols: usize,
    data: Vec<u8>,
    scales: Vec<f32>,
    #[allow(dead_code)]
    row_sums: Vec<i32>,
}

impl QMatrix {
    pub fn dequant_row(&self, row: usize, out: &mut [f32]) {
        let scale = self.scales[row];
        let start = row * self.cols;
        let bytes = &self.data[start..start + self.cols];
        for (i, slot) in out.iter_mut().take(self.cols).enumerate() {
            *slot = f32::from(bytes[i] as i8) * scale;
        }
    }

    #[allow(dead_code)]
    pub fn raw_data(&self) -> &[u8] {
        &self.data
    }

    #[allow(dead_code)]
    pub fn scales_slice(&self) -> &[f32] {
        &self.scales
    }

    #[allow(dead_code)]
    pub fn row_sums_slice(&self) -> &[i32] {
        &self.row_sums
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "relaxed-simd"))]
fn quantize_nhwc(input: &[f32], cols: usize, tokens: usize) -> (Vec<u8>, Vec<f32>) {
    let mut xq = vec![0u8; tokens * cols];
    let mut xscales = vec![0.0f32; tokens];
    let mut inv_scales = vec![0.0f32; tokens];
    let low = Vec8::splat(-64.0);
    let high = Vec8::splat(63.0);
    let offset = Vec8::splat(64.0);
    let zero = Vec8::splat(0.0);
    let mut qbuf = [0.0f32; 8];
    for r in 0..tokens {
        let row = &input[r * cols..(r + 1) * cols];
        let mut m = 0.0f32;
        let mut k = 0usize;
        while k + 8 <= cols {
            Vec8::load(row, k).abs().store(&mut qbuf, 0);
            for lane in 0..8 {
                if qbuf[lane] > m {
                    m = qbuf[lane];
                }
            }
            k += 8;
        }
        while k < cols {
            let v = row[k].abs();
            if v > m {
                m = v;
            }
            k += 1;
        }
        if m > 0.0 {
            let sc = m / 63.0;
            xscales[r] = sc;
            inv_scales[r] = 1.0 / sc;
        }
        let inv = Vec8::splat(inv_scales[r]);
        let base = r * cols;
        let mut k = 0usize;
        while k + 8 <= cols {
            let vv = Vec8::load(row, k);
            let q = zero.mul_add(vv, inv).round().max(low).min(high).add(offset);
            q.store(&mut qbuf, 0);
            for lane in 0..8 {
                xq[base + k + lane] = qbuf[lane] as u8;
            }
            k += 8;
        }
        while k < cols {
            let v = row[k] * inv_scales[r];
            let q = if v >= 0.0 {
                (v + 0.5) as i32
            } else {
                (v - 0.5) as i32
            };
            xq[base + k] = (q.clamp(-64, 63) + 64) as u8;
            k += 1;
        }
    }
    (xq, xscales)
}

#[cfg(all(target_arch = "wasm32", target_feature = "relaxed-simd"))]
fn quantize_nchw_to_nhwc(input: &[f32], cols: usize, spatial: usize) -> (Vec<u8>, Vec<f32>) {
    let mut max_abs = vec![0.0f32; spatial];
    let mut s = 0usize;
    while s + 8 <= spatial {
        let mut mv = Vec8::splat(0.0);
        for ic in 0..cols {
            let v = Vec8::load(input, ic * spatial + s).abs();
            mv = mv.max(v);
        }
        mv.store(&mut max_abs, s);
        s += 8;
    }
    while s < spatial {
        let mut m = 0.0f32;
        for ic in 0..cols {
            let v = input[ic * spatial + s].abs();
            if v > m {
                m = v;
            }
        }
        max_abs[s] = m;
        s += 1;
    }
    let mut xscales = vec![0.0f32; spatial];
    let mut inv_scales = vec![0.0f32; spatial];
    for s in 0..spatial {
        let m = max_abs[s];
        if m > 0.0 {
            let sc = m / 63.0;
            xscales[s] = sc;
            inv_scales[s] = 1.0 / sc;
        }
    }
    let mut xq = vec![0u8; cols * spatial];
    let c_block = 16usize;
    let s_block = 8usize;
    let low = Vec8::splat(-64.0);
    let high = Vec8::splat(63.0);
    let offset = Vec8::splat(64.0);
    let zero = Vec8::splat(0.0);
    let mut qbuf = [0.0f32; 8];
    let mut block = [[0u8; 16]; 8];
    let mut kb = 0usize;
    while kb < cols {
        let c_end = (kb + c_block).min(cols);
        let width = c_end - kb;
        let mut sb = 0usize;
        while sb + s_block <= spatial {
            let inv = Vec8::load(&inv_scales, sb);
            for c in kb..c_end {
                let vv = Vec8::load(input, c * spatial + sb);
                let q = zero.mul_add(vv, inv).round().max(low).min(high).add(offset);
                q.store(&mut qbuf, 0);
                let ci = c - kb;
                for lane in 0..8 {
                    block[lane][ci] = qbuf[lane] as u8;
                }
            }
            for lane in 0..8 {
                let dst = (sb + lane) * cols + kb;
                xq[dst..dst + width].copy_from_slice(&block[lane][..width]);
            }
            sb += s_block;
        }
        while sb < spatial {
            let inv = inv_scales[sb];
            for c in kb..c_end {
                let v = input[c * spatial + sb] * inv;
                let q = if v >= 0.0 {
                    (v + 0.5) as i32
                } else {
                    (v - 0.5) as i32
                };
                xq[sb * cols + c] = (q.clamp(-64, 63) + 64) as u8;
            }
            sb += 1;
        }
        kb += c_block;
    }
    (xq, xscales)
}

#[cfg(all(target_arch = "wasm32", target_feature = "relaxed-simd"))]
fn int8_dot_gemm_into(
    wdata: &[u8],
    wscales: &[f32],
    row_sums: &[i32],
    bias: &[f32],
    xq: &[u8],
    xscales: &[f32],
    rows: usize,
    cols: usize,
    n_count: usize,
    output: &mut [f32],
    out_row_stride: usize,
    out_col_stride: usize,
) {
    use core::arch::wasm32::*;
    macro_rules! hsum {
        ($v:expr) => {{
            let v = $v;
            i32x4_extract_lane::<0>(v)
                + i32x4_extract_lane::<1>(v)
                + i32x4_extract_lane::<2>(v)
                + i32x4_extract_lane::<3>(v)
        }};
    }
    let m_block = 64usize.min(rows.max(1));
    let n_block = 128usize;
    let zero = i32x4_splat(0);
    let mut m0 = 0usize;
    while m0 < rows {
        let m_len = (rows - m0).min(m_block);
        let mut n0 = 0usize;
        while n0 < n_count {
            let n_end = (n0 + n_block).min(n_count);
            let mut ms = 0usize;
            while ms + 4 <= m_len {
                let oc = m0 + ms;
                let wbase = unsafe { wdata.as_ptr().add(oc * cols) };
                let w0 = wbase;
                let w1 = unsafe { wbase.add(cols) };
                let w2 = unsafe { wbase.add(cols * 2) };
                let w3 = unsafe { wbase.add(cols * 3) };
                let ws0 = wscales[oc];
                let ws1 = wscales[oc + 1];
                let ws2 = wscales[oc + 2];
                let ws3 = wscales[oc + 3];
                let rs0 = row_sums[oc];
                let rs1 = row_sums[oc + 1];
                let rs2 = row_sums[oc + 2];
                let rs3 = row_sums[oc + 3];
                let b0 = bias[oc];
                let b1 = bias[oc + 1];
                let b2 = bias[oc + 2];
                let b3 = bias[oc + 3];
                let mut s = n0;
                while s + 2 <= n_end {
                    let xp0 = unsafe { xq.as_ptr().add(s * cols) };
                    let xp1 = unsafe { xq.as_ptr().add((s + 1) * cols) };
                    let mut a00 = zero;
                    let mut a01 = zero;
                    let mut a02 = zero;
                    let mut a03 = zero;
                    let mut a10 = zero;
                    let mut a11 = zero;
                    let mut a12 = zero;
                    let mut a13 = zero;
                    let mut kk = 0usize;
                    while kk < cols {
                        unsafe {
                            let xv0 = v128_load(xp0.add(kk) as *const v128);
                            let xv1 = v128_load(xp1.add(kk) as *const v128);
                            let wv = v128_load(w0.add(kk) as *const v128);
                            a00 = i32x4_relaxed_dot_i8x16_i7x16_add(wv, xv0, a00);
                            a10 = i32x4_relaxed_dot_i8x16_i7x16_add(wv, xv1, a10);
                            let wv = v128_load(w1.add(kk) as *const v128);
                            a01 = i32x4_relaxed_dot_i8x16_i7x16_add(wv, xv0, a01);
                            a11 = i32x4_relaxed_dot_i8x16_i7x16_add(wv, xv1, a11);
                            let wv = v128_load(w2.add(kk) as *const v128);
                            a02 = i32x4_relaxed_dot_i8x16_i7x16_add(wv, xv0, a02);
                            a12 = i32x4_relaxed_dot_i8x16_i7x16_add(wv, xv1, a12);
                            let wv = v128_load(w3.add(kk) as *const v128);
                            a03 = i32x4_relaxed_dot_i8x16_i7x16_add(wv, xv0, a03);
                            a13 = i32x4_relaxed_dot_i8x16_i7x16_add(wv, xv1, a13);
                        }
                        kk += 16;
                    }
                    let xs0 = xscales[s];
                    let xs1 = xscales[s + 1];
                    let v00 = (hsum!(a00) - 64 * rs0) as f32 * ws0 * xs0 + b0;
                    let v01 = (hsum!(a01) - 64 * rs1) as f32 * ws1 * xs0 + b1;
                    let v02 = (hsum!(a02) - 64 * rs2) as f32 * ws2 * xs0 + b2;
                    let v03 = (hsum!(a03) - 64 * rs3) as f32 * ws3 * xs0 + b3;
                    let v10 = (hsum!(a10) - 64 * rs0) as f32 * ws0 * xs1 + b0;
                    let v11 = (hsum!(a11) - 64 * rs1) as f32 * ws1 * xs1 + b1;
                    let v12 = (hsum!(a12) - 64 * rs2) as f32 * ws2 * xs1 + b2;
                    let v13 = (hsum!(a13) - 64 * rs3) as f32 * ws3 * xs1 + b3;
                    let base = oc * out_row_stride + s * out_col_stride;
                    output[base] = v00;
                    output[base + out_col_stride] = v10;
                    output[base + out_row_stride] = v01;
                    output[base + out_row_stride + out_col_stride] = v11;
                    output[base + out_row_stride * 2] = v02;
                    output[base + out_row_stride * 2 + out_col_stride] = v12;
                    output[base + out_row_stride * 3] = v03;
                    output[base + out_row_stride * 3 + out_col_stride] = v13;
                    s += 2;
                }
                while s < n_end {
                    let xp = unsafe { xq.as_ptr().add(s * cols) };
                    let mut a0 = zero;
                    let mut a1 = zero;
                    let mut a2 = zero;
                    let mut a3 = zero;
                    let mut kk = 0usize;
                    while kk < cols {
                        unsafe {
                            let xv = v128_load(xp.add(kk) as *const v128);
                            let wv = v128_load(w0.add(kk) as *const v128);
                            a0 = i32x4_relaxed_dot_i8x16_i7x16_add(wv, xv, a0);
                            let wv = v128_load(w1.add(kk) as *const v128);
                            a1 = i32x4_relaxed_dot_i8x16_i7x16_add(wv, xv, a1);
                            let wv = v128_load(w2.add(kk) as *const v128);
                            a2 = i32x4_relaxed_dot_i8x16_i7x16_add(wv, xv, a2);
                            let wv = v128_load(w3.add(kk) as *const v128);
                            a3 = i32x4_relaxed_dot_i8x16_i7x16_add(wv, xv, a3);
                        }
                        kk += 16;
                    }
                    let xs = xscales[s];
                    let base = oc * out_row_stride + s * out_col_stride;
                    output[base] = (hsum!(a0) - 64 * rs0) as f32 * ws0 * xs + b0;
                    output[base + out_row_stride] = (hsum!(a1) - 64 * rs1) as f32 * ws1 * xs + b1;
                    output[base + out_row_stride * 2] =
                        (hsum!(a2) - 64 * rs2) as f32 * ws2 * xs + b2;
                    output[base + out_row_stride * 3] =
                        (hsum!(a3) - 64 * rs3) as f32 * ws3 * xs + b3;
                    s += 1;
                }
                ms += 4;
            }
            while ms < m_len {
                let oc = m0 + ms;
                let wrow = unsafe { wdata.as_ptr().add(oc * cols) };
                let ws = wscales[oc];
                let rs = row_sums[oc];
                let bias_v = bias[oc];
                for s in n0..n_end {
                    let xptr = unsafe { xq.as_ptr().add(s * cols) };
                    let mut a = zero;
                    let mut kk = 0usize;
                    while kk < cols {
                        let xv = unsafe { v128_load(xptr.add(kk) as *const v128) };
                        a = i32x4_relaxed_dot_i8x16_i7x16_add(
                            unsafe { v128_load(wrow.add(kk) as *const v128) },
                            xv,
                            a,
                        );
                        kk += 16;
                    }
                    let v = (hsum!(a) - 64 * rs) as f32 * ws * xscales[s] + bias_v;
                    output[oc * out_row_stride + s * out_col_stride] = v;
                }
                ms += 1;
            }
            n0 = n_end;
        }
        m0 += m_len;
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "relaxed-simd"))]
fn int8_dot_gemm(
    wdata: &[u8],
    wscales: &[f32],
    row_sums: &[i32],
    bias: &[f32],
    xq: &[u8],
    xscales: &[f32],
    rows: usize,
    cols: usize,
    spatial: usize,
    token_major: bool,
) -> Vec<f32> {
    let mut output = vec![0.0f32; rows * spatial];
    let (out_row_stride, out_col_stride) = if token_major {
        (1usize, rows)
    } else {
        (spatial, 1usize)
    };
    int8_dot_gemm_into(
        wdata,
        wscales,
        row_sums,
        bias,
        xq,
        xscales,
        rows,
        cols,
        spatial,
        &mut output,
        out_row_stride,
        out_col_stride,
    );
    output
}

#[cfg(all(target_arch = "wasm32", target_feature = "relaxed-simd"))]
fn int8_linear_forward(weight: &QMatrix, bias: &[f32], input: &[f32], tokens: usize) -> Vec<f32> {
    let cols = weight.cols;
    let (xq, xscales) = quantize_nhwc(input, cols, tokens);
    int8_dot_gemm(
        weight.raw_data(),
        weight.scales_slice(),
        weight.row_sums_slice(),
        bias,
        &xq,
        &xscales,
        weight.rows,
        cols,
        tokens,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
fn backbone_block_gpu_inner(
    layers: &[&Conv2d],
    agg0: &Conv2d,
    agg1: &Conv2d,
    input: &[f32],
    in_c: usize,
    h: usize,
    w: usize,
    downsample: Option<&Conv2d>,
    want_full: bool,
    projection: Option<&Conv2d>,
    input_tex: i32,
    hold: bool,
) -> Option<(Vec<f32>, Option<Vec<f32>>, i32)> {
    #[cfg(target_arch = "wasm32")]
    {
        if layers.len() != 6 {
            return None;
        }
        let spatial = h * w;
        if spatial == 0
            || in_c == 0
            || in_c % 4 != 0
            || (input_tex <= 0 && input.len() != in_c * spatial)
        {
            return None;
        }
        let layer_out = layers[0].out_channels();
        if layer_out == 0 || layer_out % 4 != 0 {
            return None;
        }
        for (i, layer) in layers.iter().enumerate() {
            if layer.groups != 1
                || layer.kh != 3
                || layer.kw != 3
                || layer.stride_h != 1
                || layer.stride_w != 1
                || layer.pad_h != 1
                || layer.pad_w != 1
                || layer.dil_h != 1
                || layer.dil_w != 1
            {
                return None;
            }
            let expected_in = if i == 0 { in_c } else { layer_out };
            if layer.in_per_group != expected_in || layer.out_channels() != layer_out {
                return None;
            }
        }
        for conv in [agg0, agg1] {
            if conv.groups != 1
                || conv.kh != 1
                || conv.kw != 1
                || conv.stride_h != 1
                || conv.stride_w != 1
                || conv.pad_h != 0
                || conv.pad_w != 0
            {
                return None;
            }
        }
        let concat_c = in_c.saturating_add(6 * layer_out);
        if agg0.in_per_group != concat_c {
            return None;
        }
        let mid_c = agg0.out_channels();
        if mid_c == 0 || mid_c % 4 != 0 || agg1.in_per_group != mid_c {
            return None;
        }
        let out_c = agg1.out_channels();
        if out_c == 0 || out_c % 4 != 0 {
            return None;
        }
        let proj_out_c = if let Some(p) = projection {
            if !want_full || downsample.is_none() {
                return None;
            }
            if p.groups != 1
                || p.kh != 1
                || p.kw != 1
                || p.stride_h != 1
                || p.stride_w != 1
                || p.pad_h != 0
                || p.pad_w != 0
                || p.dil_h != 1
                || p.dil_w != 1
                || p.in_per_group != out_c
            {
                return None;
            }
            let pc = p.out_channels();
            if pc == 0 || pc % 4 != 0 {
                return None;
            }
            pc
        } else {
            out_c
        };
        let (out_h, out_w) = if let Some(ds) = downsample {
            if h % 2 != 0
                || w % 2 != 0
                || ds.groups != out_c
                || ds.in_per_group != 1
                || ds.out_per_group != 1
                || ds.out_channels() != out_c
                || ds.kh != 3
                || ds.kw != 3
                || ds.stride_h != 2
                || ds.stride_w != 2
                || ds.pad_h != 1
                || ds.pad_w != 1
                || ds.dil_h != 1
                || ds.dil_w != 1
            {
                return None;
            }
            let (dh, dw) = ds.out_size(h, w);
            if dh != h / 2 || dw != w / 2 {
                return None;
            }
            (dh, dw)
        } else {
            (h, w)
        };
        let per_pixel = in_c
            .saturating_mul(layer_out)
            .saturating_mul(9)
            .saturating_add(layer_out.saturating_mul(layer_out).saturating_mul(45))
            .saturating_add(concat_c.saturating_mul(mid_c))
            .saturating_add(mid_c.saturating_mul(out_c))
            .saturating_add(out_c.saturating_mul(proj_out_c));
        if per_pixel.saturating_mul(spatial) < 8_000_000 {
            return None;
        }
        if unsafe { tl_webgl2_available() } == 0 {
            return None;
        }
        let mut params = [0usize; 43];
        params[0] = input.as_ptr() as usize;
        params[1] = in_c;
        params[2] = layer_out;
        params[3] = h;
        params[4] = w;
        for (i, layer) in layers.iter().enumerate() {
            let off = 5 + i * 3;
            params[off] = layer.weight.raw_data().as_ptr() as usize;
            params[off + 1] = layer.weight.scales_slice().as_ptr() as usize;
            params[off + 2] = layer.bias.as_ptr() as usize;
        }
        params[23] = agg0.weight.raw_data().as_ptr() as usize;
        params[24] = agg0.weight.scales_slice().as_ptr() as usize;
        params[25] = agg0.bias.as_ptr() as usize;
        params[26] = mid_c;
        params[27] = agg1.weight.raw_data().as_ptr() as usize;
        params[28] = agg1.weight.scales_slice().as_ptr() as usize;
        params[29] = agg1.bias.as_ptr() as usize;
        params[30] = out_c;
        if let Some(ds) = downsample {
            params[32] = ds.weight.raw_data().as_ptr() as usize;
            params[33] = ds.weight.scales_slice().as_ptr() as usize;
            params[34] = ds.bias.as_ptr() as usize;
        }
        if let Some(p) = projection {
            params[36] = p.weight.raw_data().as_ptr() as usize;
            params[37] = p.weight.scales_slice().as_ptr() as usize;
            params[38] = p.bias.as_ptr() as usize;
            params[39] = proj_out_c;
        }
        if input_tex > 0 {
            params[40] = input_tex as usize;
        }
        let mut handle_out = 0i32;
        if hold {
            params[41] = 1;
            params[42] = &mut handle_out as *mut i32 as usize;
        }
        let mut output = uninit_output(out_c * out_h * out_w);
        params[31] = output.as_mut_ptr() as usize;
        let mut full_output = if want_full {
            let mut full = uninit_output(proj_out_c * spatial);
            params[35] = full.as_mut_ptr() as usize;
            Some(full)
        } else {
            None
        };
        let ok = unsafe { tl_webgl2_backbone_block(params.as_ptr()) };
        if ok == 1 {
            let full = full_output.take().map(|buf| unsafe { assume_written(buf) });
            if handle_out > 0 {
                return Some((Vec::new(), full, handle_out));
            }
            return Some((unsafe { assume_written(output) }, full, 0));
        }
    }
    let _ = (
        layers, agg0, agg1, input, in_c, h, w, downsample, want_full, projection, input_tex, hold,
    );
    None
}

#[allow(clippy::too_many_arguments)]
pub fn backbone_block_gpu(
    layers: &[&Conv2d],
    agg0: &Conv2d,
    agg1: &Conv2d,
    input: &[f32],
    in_c: usize,
    h: usize,
    w: usize,
    downsample: Option<&Conv2d>,
    input_tex: i32,
    hold: bool,
) -> Option<(Vec<f32>, i32)> {
    backbone_block_gpu_inner(
        layers, agg0, agg1, input, in_c, h, w, downsample, false, None, input_tex, hold,
    )
    .map(|(down, _, handle)| (down, handle))
}

#[allow(clippy::too_many_arguments)]
pub fn backbone_block_gpu_dual(
    layers: &[&Conv2d],
    agg0: &Conv2d,
    agg1: &Conv2d,
    input: &[f32],
    in_c: usize,
    h: usize,
    w: usize,
    downsample: &Conv2d,
    projection: Option<&Conv2d>,
    input_tex: i32,
    hold: bool,
) -> Option<(Vec<f32>, Vec<f32>, i32)> {
    backbone_block_gpu_inner(
        layers,
        agg0,
        agg1,
        input,
        in_c,
        h,
        w,
        Some(downsample),
        true,
        projection,
        input_tex,
        hold,
    )
    .map(|(down, full, handle)| (down, full.unwrap_or_default(), handle))
}

#[allow(clippy::too_many_arguments)]
pub fn backbone_dw_block_gpu(
    layers: &[(&Conv2d, &Conv2d)],
    agg0: &Conv2d,
    agg1: &Conv2d,
    input: &[f32],
    in_c: usize,
    h: usize,
    w: usize,
    residual: bool,
    projection: Option<&Conv2d>,
    input_tex: i32,
) -> Option<Vec<f32>> {
    #[cfg(target_arch = "wasm32")]
    {
        if layers.len() != 6 {
            return None;
        }
        let spatial = h * w;
        if spatial == 0
            || in_c == 0
            || in_c % 4 != 0
            || (input_tex <= 0 && input.len() != in_c * spatial)
        {
            return None;
        }
        let layer_out = layers[0].0.out_channels();
        if layer_out == 0 || layer_out % 4 != 0 {
            return None;
        }
        for (i, (c1, c2)) in layers.iter().enumerate() {
            let expected_in = if i == 0 { in_c } else { layer_out };
            if c1.groups != 1
                || c1.kh != 1
                || c1.kw != 1
                || c1.stride_h != 1
                || c1.stride_w != 1
                || c1.pad_h != 0
                || c1.pad_w != 0
                || c1.in_per_group != expected_in
                || c1.out_channels() != layer_out
            {
                return None;
            }
            if c2.groups != layer_out
                || c2.in_per_group != 1
                || c2.out_per_group != 1
                || c2.out_channels() != layer_out
                || c2.kh != 5
                || c2.kw != 5
                || c2.stride_h != 1
                || c2.stride_w != 1
                || c2.pad_h != 2
                || c2.pad_w != 2
                || c2.dil_h != 1
                || c2.dil_w != 1
            {
                return None;
            }
        }
        for conv in [agg0, agg1] {
            if conv.groups != 1
                || conv.kh != 1
                || conv.kw != 1
                || conv.stride_h != 1
                || conv.stride_w != 1
                || conv.pad_h != 0
                || conv.pad_w != 0
            {
                return None;
            }
        }
        let concat_c = in_c.saturating_add(6 * layer_out);
        if agg0.in_per_group != concat_c {
            return None;
        }
        let mid_c = agg0.out_channels();
        if mid_c == 0 || mid_c % 4 != 0 || agg1.in_per_group != mid_c {
            return None;
        }
        let out_c = agg1.out_channels();
        if out_c == 0 || out_c % 4 != 0 || (residual && in_c != out_c) {
            return None;
        }
        let proj_out_c = if let Some(p) = projection {
            if p.groups != 1
                || p.kh != 1
                || p.kw != 1
                || p.stride_h != 1
                || p.stride_w != 1
                || p.pad_h != 0
                || p.pad_w != 0
                || p.dil_h != 1
                || p.dil_w != 1
                || p.in_per_group != out_c
            {
                return None;
            }
            let pc = p.out_channels();
            if pc == 0 || pc % 4 != 0 {
                return None;
            }
            pc
        } else {
            out_c
        };
        let per_pixel = in_c
            .saturating_mul(layer_out)
            .saturating_add(layer_out.saturating_mul(25).saturating_mul(5))
            .saturating_add(concat_c.saturating_mul(mid_c))
            .saturating_add(mid_c.saturating_mul(out_c))
            .saturating_add(out_c.saturating_mul(proj_out_c));
        if per_pixel.saturating_mul(spatial) < 8_000_000 {
            return None;
        }
        if unsafe { tl_webgl2_available() } == 0 {
            return None;
        }
        let mut params = [0usize; 56];
        params[0] = input.as_ptr() as usize;
        params[1] = in_c;
        params[2] = layer_out;
        params[3] = h;
        params[4] = w;
        params[5] = if residual { 1 } else { 0 };
        for (i, (c1, c2)) in layers.iter().enumerate() {
            let off = 6 + i * 6;
            params[off] = c1.weight.raw_data().as_ptr() as usize;
            params[off + 1] = c1.weight.scales_slice().as_ptr() as usize;
            params[off + 2] = c1.bias.as_ptr() as usize;
            params[off + 3] = c2.weight.raw_data().as_ptr() as usize;
            params[off + 4] = c2.weight.scales_slice().as_ptr() as usize;
            params[off + 5] = c2.bias.as_ptr() as usize;
        }
        params[42] = agg0.weight.raw_data().as_ptr() as usize;
        params[43] = agg0.weight.scales_slice().as_ptr() as usize;
        params[44] = agg0.bias.as_ptr() as usize;
        params[45] = mid_c;
        params[46] = agg1.weight.raw_data().as_ptr() as usize;
        params[47] = agg1.weight.scales_slice().as_ptr() as usize;
        params[48] = agg1.bias.as_ptr() as usize;
        params[49] = out_c;
        if let Some(p) = projection {
            params[51] = p.weight.raw_data().as_ptr() as usize;
            params[52] = p.weight.scales_slice().as_ptr() as usize;
            params[53] = p.bias.as_ptr() as usize;
            params[54] = proj_out_c;
        }
        if input_tex > 0 {
            params[55] = input_tex as usize;
        }
        let mut output = uninit_output(proj_out_c * spatial);
        params[50] = output.as_mut_ptr() as usize;
        let ok = unsafe { tl_webgl2_backbone_dw_block(params.as_ptr()) };
        if ok == 1 {
            return Some(unsafe { assume_written(output) });
        }
    }
    let _ = (
        layers, agg0, agg1, input, in_c, h, w, residual, projection, input_tex,
    );
    None
}

#[allow(dead_code)]
pub struct DwBlockRef<'a> {
    pub layers: [(&'a Conv2d, &'a Conv2d); 6],
    pub agg0: &'a Conv2d,
    pub agg1: &'a Conv2d,
    pub residual: bool,
}

#[cfg(target_arch = "wasm32")]
fn dw_block_layout(
    layers: &[(&Conv2d, &Conv2d)],
    agg0: &Conv2d,
    agg1: &Conv2d,
    in_c: usize,
    residual: bool,
) -> Option<(usize, usize, usize)> {
    if layers.len() != 6 || in_c == 0 || in_c % 4 != 0 {
        return None;
    }
    let layer_out = layers[0].0.out_channels();
    if layer_out == 0 || layer_out % 4 != 0 {
        return None;
    }
    for (i, (c1, c2)) in layers.iter().enumerate() {
        let expected_in = if i == 0 { in_c } else { layer_out };
        if c1.groups != 1
            || c1.kh != 1
            || c1.kw != 1
            || c1.stride_h != 1
            || c1.stride_w != 1
            || c1.pad_h != 0
            || c1.pad_w != 0
            || c1.in_per_group != expected_in
            || c1.out_channels() != layer_out
        {
            return None;
        }
        if c2.groups != layer_out
            || c2.in_per_group != 1
            || c2.out_per_group != 1
            || c2.out_channels() != layer_out
            || c2.kh != 5
            || c2.kw != 5
            || c2.stride_h != 1
            || c2.stride_w != 1
            || c2.pad_h != 2
            || c2.pad_w != 2
            || c2.dil_h != 1
            || c2.dil_w != 1
        {
            return None;
        }
    }
    for conv in [agg0, agg1] {
        if conv.groups != 1
            || conv.kh != 1
            || conv.kw != 1
            || conv.stride_h != 1
            || conv.stride_w != 1
            || conv.pad_h != 0
            || conv.pad_w != 0
        {
            return None;
        }
    }
    let concat_c = in_c.saturating_add(6 * layer_out);
    if agg0.in_per_group != concat_c {
        return None;
    }
    let mid_c = agg0.out_channels();
    if mid_c == 0 || mid_c % 4 != 0 || agg1.in_per_group != mid_c {
        return None;
    }
    let out_c = agg1.out_channels();
    if out_c == 0 || out_c % 4 != 0 || (residual && in_c != out_c) {
        return None;
    }
    Some((layer_out, mid_c, out_c))
}

pub fn backbone_dw_chain_gpu(
    blocks: &[DwBlockRef],
    input: &[f32],
    in_c: usize,
    h: usize,
    w: usize,
    downsample: Option<&Conv2d>,
    want_full: bool,
    projection: Option<&Conv2d>,
    input_tex: i32,
    hold: bool,
) -> Option<(Vec<f32>, Option<Vec<f32>>, i32)> {
    #[cfg(target_arch = "wasm32")]
    {
        let spatial = h * w;
        if blocks.is_empty() || blocks.len() > 8 || spatial == 0 || in_c == 0 {
            return None;
        }
        if input_tex <= 0 && input.len() != in_c.saturating_mul(spatial) {
            return None;
        }
        let mut layouts = Vec::with_capacity(blocks.len());
        let mut expected = in_c;
        for block in blocks {
            let (layer_out, mid_c, out_c) = dw_block_layout(
                &block.layers,
                block.agg0,
                block.agg1,
                expected,
                block.residual,
            )?;
            let concat_c = expected.saturating_add(6 * layer_out);
            let per_pixel = expected
                .saturating_mul(layer_out)
                .saturating_add(layer_out.saturating_mul(25).saturating_mul(5))
                .saturating_add(concat_c.saturating_mul(mid_c))
                .saturating_add(mid_c.saturating_mul(out_c));
            if per_pixel.saturating_mul(spatial) < 8_000_000 {
                return None;
            }
            layouts.push((layer_out, mid_c, out_c));
            expected = out_c;
        }
        let (out_h, out_w) = if let Some(ds) = downsample {
            if h % 2 != 0 || w % 2 != 0 {
                return None;
            }
            if ds.groups != expected
                || ds.in_per_group != 1
                || ds.out_per_group != 1
                || ds.out_channels() != expected
                || ds.kh != 3
                || ds.kw != 3
                || ds.stride_h != 2
                || ds.stride_w != 2
                || ds.pad_h != 1
                || ds.pad_w != 1
                || ds.dil_h != 1
                || ds.dil_w != 1
            {
                return None;
            }
            let (dh, dw) = ds.out_size(h, w);
            if dh != h / 2 || dw != w / 2 {
                return None;
            }
            (dh, dw)
        } else {
            (h, w)
        };
        if unsafe { tl_webgl2_available() } == 0 {
            return None;
        }
        let final_c = expected;
        let proj_out_c = if let Some(p) = projection {
            if !want_full || downsample.is_none() {
                return None;
            }
            if p.groups != 1
                || p.kh != 1
                || p.kw != 1
                || p.stride_h != 1
                || p.stride_w != 1
                || p.pad_h != 0
                || p.pad_w != 0
                || p.dil_h != 1
                || p.dil_w != 1
                || p.in_per_group != final_c
            {
                return None;
            }
            let pc = p.out_channels();
            if pc == 0 || pc % 4 != 0 {
                return None;
            }
            pc
        } else {
            final_c
        };
        let mut output = uninit_output(final_c * out_h * out_w);
        let mut full_output = if want_full && downsample.is_some() {
            Some(uninit_output(proj_out_c * spatial))
        } else {
            None
        };
        let n = blocks.len();
        let extra_base = 2 + n * 51;
        let mut flat = vec![0usize; extra_base + 11];
        let mut handle_out = 0i32;
        flat[0] = n;
        flat[1] = output.as_mut_ptr() as usize;
        let mut expected = in_c;
        for (bi, block) in blocks.iter().enumerate() {
            let base = 2 + bi * 51;
            let (layer_out, mid_c, out_c) = layouts[bi];
            let p = &mut flat[base..base + 51];
            p[0] = if bi == 0 { input.as_ptr() as usize } else { 0 };
            p[1] = expected;
            p[2] = layer_out;
            p[3] = h;
            p[4] = w;
            p[5] = if block.residual { 1 } else { 0 };
            for (i, (c1, c2)) in block.layers.iter().enumerate() {
                let off = 6 + i * 6;
                p[off] = c1.weight.raw_data().as_ptr() as usize;
                p[off + 1] = c1.weight.scales_slice().as_ptr() as usize;
                p[off + 2] = c1.bias.as_ptr() as usize;
                p[off + 3] = c2.weight.raw_data().as_ptr() as usize;
                p[off + 4] = c2.weight.scales_slice().as_ptr() as usize;
                p[off + 5] = c2.bias.as_ptr() as usize;
            }
            p[42] = block.agg0.weight.raw_data().as_ptr() as usize;
            p[43] = block.agg0.weight.scales_slice().as_ptr() as usize;
            p[44] = block.agg0.bias.as_ptr() as usize;
            p[45] = mid_c;
            p[46] = block.agg1.weight.raw_data().as_ptr() as usize;
            p[47] = block.agg1.weight.scales_slice().as_ptr() as usize;
            p[48] = block.agg1.bias.as_ptr() as usize;
            p[49] = out_c;
            expected = out_c;
        }
        if let Some(ds) = downsample {
            flat[extra_base] = ds.weight.raw_data().as_ptr() as usize;
            flat[extra_base + 1] = ds.weight.scales_slice().as_ptr() as usize;
            flat[extra_base + 2] = ds.bias.as_ptr() as usize;
        }
        if let Some(p) = projection {
            flat[extra_base + 4] = p.weight.raw_data().as_ptr() as usize;
            flat[extra_base + 5] = p.weight.scales_slice().as_ptr() as usize;
            flat[extra_base + 6] = p.bias.as_ptr() as usize;
            flat[extra_base + 7] = proj_out_c;
        }
        if let Some(full) = full_output.as_mut() {
            flat[extra_base + 3] = full.as_mut_ptr() as usize;
        }
        if input_tex > 0 {
            flat[extra_base + 8] = input_tex as usize;
        }
        if hold {
            flat[extra_base + 9] = 1;
            flat[extra_base + 10] = &mut handle_out as *mut i32 as usize;
        }
        let ok = unsafe { tl_webgl2_backbone_dw_chain(flat.as_ptr()) };
        if ok == 1 {
            let full = full_output.take().map(|buf| unsafe { assume_written(buf) });
            if handle_out > 0 {
                return Some((Vec::new(), full, handle_out));
            }
            return Some((unsafe { assume_written(output) }, full, 0));
        }
    }
    let _ = (
        blocks, input, in_c, h, w, downsample, want_full, projection, input_tex, hold,
    );
    None
}

#[allow(clippy::too_many_arguments)]
pub fn csp_block_gpu(
    conv1: &Conv2d,
    conv2: &Conv2d,
    bottlenecks: &[(&Conv2d, &Conv2d)],
    inputs: &[(&[f32], usize)],
    h: usize,
    w: usize,
) -> Option<Vec<f32>> {
    csp_block_gpu_inner(
        conv1,
        conv2,
        bottlenecks,
        inputs,
        h,
        w,
        None,
        false,
        false,
        0,
        0,
    )
    .map(|(out, _, _)| out)
}

#[allow(clippy::too_many_arguments)]
pub fn csp_block_proj_gpu(
    conv1: &Conv2d,
    conv2: &Conv2d,
    bottlenecks: &[(&Conv2d, &Conv2d)],
    inputs: &[(&[f32], usize)],
    h: usize,
    w: usize,
    projection: &Conv2d,
    keep_raw: bool,
) -> Option<(Vec<f32>, Option<Vec<f32>>)> {
    csp_block_gpu_inner(
        conv1,
        conv2,
        bottlenecks,
        inputs,
        h,
        w,
        Some(projection),
        keep_raw,
        false,
        0,
        0,
    )
    .map(|(out, raw, _)| (out, raw))
}

#[allow(clippy::too_many_arguments)]
pub fn csp_block_proj_hold_gpu(
    conv1: &Conv2d,
    conv2: &Conv2d,
    bottlenecks: &[(&Conv2d, &Conv2d)],
    inputs: &[(&[f32], usize)],
    h: usize,
    w: usize,
    projection: &Conv2d,
) -> Option<(Vec<f32>, i32)> {
    csp_block_gpu_inner(
        conv1,
        conv2,
        bottlenecks,
        inputs,
        h,
        w,
        Some(projection),
        false,
        true,
        0,
        0,
    )
    .and_then(|(out, _, handle)| {
        if handle > 0 {
            Some((out, handle))
        } else {
            None
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub fn csp_block_hold_a_gpu(
    conv1: &Conv2d,
    conv2: &Conv2d,
    bottlenecks: &[(&Conv2d, &Conv2d)],
    inputs: &[(&[f32], usize)],
    h: usize,
    w: usize,
    input_a_handle: i32,
) -> Option<i32> {
    csp_block_gpu_inner(
        conv1,
        conv2,
        bottlenecks,
        inputs,
        h,
        w,
        None,
        false,
        true,
        input_a_handle,
        0,
    )
    .and_then(|(_, _, handle)| if handle > 0 { Some(handle) } else { None })
}

#[allow(clippy::too_many_arguments)]
pub fn csp_block_proj_hold_a_gpu(
    conv1: &Conv2d,
    conv2: &Conv2d,
    bottlenecks: &[(&Conv2d, &Conv2d)],
    inputs: &[(&[f32], usize)],
    h: usize,
    w: usize,
    projection: &Conv2d,
    input_a_handle: i32,
) -> Option<(Vec<f32>, i32)> {
    csp_block_gpu_inner(
        conv1,
        conv2,
        bottlenecks,
        inputs,
        h,
        w,
        Some(projection),
        false,
        true,
        input_a_handle,
        0,
    )
    .and_then(|(out, _, handle)| {
        if handle > 0 {
            Some((out, handle))
        } else {
            None
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub fn csp_block_proj_hold_raw_gpu(
    conv1: &Conv2d,
    conv2: &Conv2d,
    bottlenecks: &[(&Conv2d, &Conv2d)],
    inputs: &[(&[f32], usize)],
    h: usize,
    w: usize,
    projection: &Conv2d,
) -> Option<(Vec<f32>, Vec<f32>, i32)> {
    csp_block_gpu_inner(
        conv1,
        conv2,
        bottlenecks,
        inputs,
        h,
        w,
        Some(projection),
        true,
        true,
        0,
        0,
    )
    .and_then(|(out, raw, handle)| {
        if handle > 0 {
            raw.map(|raw| (out, raw, handle))
        } else {
            None
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub fn csp_block_proj_hold_raw_b_gpu(
    conv1: &Conv2d,
    conv2: &Conv2d,
    bottlenecks: &[(&Conv2d, &Conv2d)],
    inputs: &[(&[f32], usize)],
    h: usize,
    w: usize,
    projection: &Conv2d,
    input_b_handle: i32,
) -> Option<(Vec<f32>, Vec<f32>, i32)> {
    csp_block_gpu_inner(
        conv1,
        conv2,
        bottlenecks,
        inputs,
        h,
        w,
        Some(projection),
        true,
        true,
        0,
        input_b_handle,
    )
    .and_then(|(out, raw, handle)| {
        if handle > 0 {
            raw.map(|raw| (out, raw, handle))
        } else {
            None
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub fn csp_block_proj_b_gpu(
    conv1: &Conv2d,
    conv2: &Conv2d,
    bottlenecks: &[(&Conv2d, &Conv2d)],
    inputs: &[(&[f32], usize)],
    h: usize,
    w: usize,
    projection: &Conv2d,
    keep_raw: bool,
    input_b_handle: i32,
) -> Option<(Vec<f32>, Option<Vec<f32>>)> {
    csp_block_gpu_inner(
        conv1,
        conv2,
        bottlenecks,
        inputs,
        h,
        w,
        Some(projection),
        keep_raw,
        false,
        0,
        input_b_handle,
    )
    .map(|(out, raw, _)| (out, raw))
}

#[allow(clippy::too_many_arguments)]
fn csp_block_gpu_inner(
    conv1: &Conv2d,
    conv2: &Conv2d,
    bottlenecks: &[(&Conv2d, &Conv2d)],
    inputs: &[(&[f32], usize)],
    h: usize,
    w: usize,
    projection: Option<&Conv2d>,
    keep_raw: bool,
    hold_raw: bool,
    input_a_handle: i32,
    input_b_handle: i32,
) -> Option<(Vec<f32>, Option<Vec<f32>>, i32)> {
    #[cfg(target_arch = "wasm32")]
    {
        if bottlenecks.len() != 3 || inputs.is_empty() || inputs.len() > 2 {
            return None;
        }
        let spatial = h * w;
        let in_c: usize = inputs.iter().map(|(_, c)| *c).sum();
        if spatial == 0 || in_c == 0 {
            return None;
        }
        if input_b_handle > 0 && inputs.len() < 2 {
            return None;
        }
        for (i, (slice, c)) in inputs.iter().enumerate() {
            if (i == 0 && input_a_handle > 0) || (i == 1 && input_b_handle > 0) {
                if *c == 0 {
                    return None;
                }
            } else if slice.len() != c.saturating_mul(spatial) {
                return None;
            }
        }
        for conv in [conv1, conv2] {
            if conv.groups != 1
                || conv.kh != 1
                || conv.kw != 1
                || conv.stride_h != 1
                || conv.stride_w != 1
                || conv.pad_h != 0
                || conv.pad_w != 0
                || conv.in_per_group != in_c
            {
                return None;
            }
        }
        let out_c = conv1.out_channels();
        if out_c == 0 || conv2.out_channels() != out_c {
            return None;
        }

        let proj_out_c = if let Some(p) = projection {
            if p.groups != 1
                || p.kh != 1
                || p.kw != 1
                || p.stride_h != 1
                || p.stride_w != 1
                || p.pad_h != 0
                || p.pad_w != 0
                || p.dil_h != 1
                || p.dil_w != 1
                || p.in_per_group != out_c
            {
                return None;
            }
            let pc = p.out_channels();
            if pc == 0 || pc % 4 != 0 {
                return None;
            }
            pc
        } else {
            out_c
        };
        for (b1, b2) in bottlenecks {
            if b1.groups != 1
                || b1.kh != 3
                || b1.kw != 3
                || b1.stride_h != 1
                || b1.stride_w != 1
                || b1.pad_h != 1
                || b1.pad_w != 1
                || b1.dil_h != 1
                || b1.dil_w != 1
                || b1.in_per_group != out_c
                || b1.out_channels() != out_c
            {
                return None;
            }
            if b2.groups != 1
                || b2.kh != 1
                || b2.kw != 1
                || b2.stride_h != 1
                || b2.stride_w != 1
                || b2.pad_h != 0
                || b2.pad_w != 0
                || b2.in_per_group != out_c
                || b2.out_channels() != out_c
            {
                return None;
            }
        }
        if in_c % 4 != 0 || out_c % 4 != 0 {
            return None;
        }
        if inputs.len() == 2 && spatial % 4 != 0 {
            return None;
        }
        let per_pixel = in_c
            .saturating_mul(out_c)
            .saturating_mul(2)
            .saturating_add(out_c.saturating_mul(out_c).saturating_mul(30));
        if per_pixel.saturating_mul(spatial) < 8_000_000 {
            return None;
        }
        if unsafe { tl_webgl2_available() } == 0 {
            return None;
        }
        let mut params = [0usize; 41];
        params[0] = inputs[0].0.as_ptr() as usize;
        params[1] = in_c;
        params[2] = h;
        params[3] = w;
        params[4] = out_c;
        params[5] = conv1.weight.raw_data().as_ptr() as usize;
        params[6] = conv1.weight.scales_slice().as_ptr() as usize;
        params[7] = conv1.bias.as_ptr() as usize;
        params[8] = conv2.weight.raw_data().as_ptr() as usize;
        params[9] = conv2.weight.scales_slice().as_ptr() as usize;
        params[10] = conv2.bias.as_ptr() as usize;
        for (k, (b1, b2)) in bottlenecks.iter().enumerate() {
            let off = 11 + k * 6;
            params[off] = b1.weight.raw_data().as_ptr() as usize;
            params[off + 1] = b1.weight.scales_slice().as_ptr() as usize;
            params[off + 2] = b1.bias.as_ptr() as usize;
            params[off + 3] = b2.weight.raw_data().as_ptr() as usize;
            params[off + 4] = b2.weight.scales_slice().as_ptr() as usize;
            params[off + 5] = b2.bias.as_ptr() as usize;
        }
        let final_held = hold_raw && projection.is_none();
        let mut output = uninit_output(if final_held { 0 } else { proj_out_c * spatial });
        let mut raw_output = if projection.is_some() && keep_raw {
            Some(uninit_output(out_c * spatial))
        } else {
            None
        };
        let mut raw_handle = 0i32;
        params[29] = if final_held {
            0
        } else {
            output.as_mut_ptr() as usize
        };
        if inputs.len() == 2 {
            params[30] = inputs[1].0.as_ptr() as usize;
            params[31] = inputs[0].1;
        }
        if let Some(raw) = raw_output.as_mut() {
            params[32] = raw.as_mut_ptr() as usize;
        }
        if let Some(p) = projection {
            params[33] = p.weight.raw_data().as_ptr() as usize;
            params[34] = p.weight.scales_slice().as_ptr() as usize;
            params[35] = p.bias.as_ptr() as usize;
            params[36] = proj_out_c;
        }
        if hold_raw {
            params[37] = 1;
            params[38] = (&mut raw_handle as *mut i32) as usize;
        }
        if input_a_handle > 0 {
            params[39] = input_a_handle as usize;
        }
        if input_b_handle > 0 {
            params[40] = input_b_handle as usize;
        }
        let ok = unsafe { tl_webgl2_csp_block(params.as_ptr()) };
        if ok == 1 {
            let raw = raw_output.take().map(|buf| unsafe { assume_written(buf) });
            let out = if final_held {
                Vec::new()
            } else {
                unsafe { assume_written(output) }
            };
            return Some((out, raw, raw_handle));
        }
    }
    let _ = (
        conv1,
        conv2,
        bottlenecks,
        inputs,
        h,
        w,
        projection,
        keep_raw,
        hold_raw,
        input_a_handle,
        input_b_handle,
    );
    None
}

#[allow(clippy::too_many_arguments)]
pub fn stems_gpu(
    stem1: &Conv2d,
    stem2a: &Conv2d,
    stem2b: &Conv2d,
    stem3: &Conv2d,
    stem4: &Conv2d,
    input: &[f32],
    input_size: usize,
    hold: bool,
) -> Option<(Vec<f32>, i32)> {
    #[cfg(target_arch = "wasm32")]
    {
        let ok = |c: &Conv2d,
                  kh: usize,
                  kw: usize,
                  stride: usize,
                  pad: usize,
                  in_c: usize,
                  out_c: usize| {
            c.groups == 1
                && c.kh == kh
                && c.kw == kw
                && c.stride_h == stride
                && c.stride_w == stride
                && c.pad_h == pad
                && c.pad_w == pad
                && c.dil_h == 1
                && c.dil_w == 1
                && c.in_per_group == in_c
                && c.weight.cols == in_c * kh * kw
                && c.weight.rows == out_c
                && c.bias.len() == out_c
        };
        if input_size < 8
            || input_size % 4 != 0
            || input.len() != 3 * input_size * input_size
            || !ok(stem1, 3, 3, 2, 1, 3, 32)
            || !ok(stem2a, 2, 2, 1, 0, 32, 16)
            || !ok(stem2b, 2, 2, 1, 0, 16, 32)
            || !ok(stem3, 3, 3, 2, 1, 64, 32)
            || !ok(stem4, 1, 1, 1, 0, 32, 48)
        {
            return None;
        }
        if unsafe { tl_webgl2_available() } == 0 {
            return None;
        }
        let h3 = input_size / 4;
        let out_c = 48usize;
        let mut output = uninit_output(out_c * h3 * h3);
        let mut handle_out = 0i32;
        let mut params = [0usize; 20];
        params[0] = input.as_ptr() as usize;
        params[1] = input_size;
        params[2] = output.as_mut_ptr() as usize;
        let convs = [stem1, stem2a, stem2b, stem3, stem4];
        for (i, conv) in convs.iter().enumerate() {
            let off = 3 + i * 3;
            params[off] = conv.weight.raw_data().as_ptr() as usize;
            params[off + 1] = conv.weight.scales_slice().as_ptr() as usize;
            params[off + 2] = conv.bias.as_ptr() as usize;
        }
        if hold {
            params[18] = 1;
            params[19] = &mut handle_out as *mut i32 as usize;
        }
        let ok = unsafe { tl_webgl2_stems(params.as_ptr()) };
        if ok == 1 {
            if handle_out > 0 {
                return Some((Vec::new(), handle_out));
            }
            return Some((unsafe { assume_written(output) }, 0));
        }
    }
    let _ = (stem1, stem2a, stem2b, stem3, stem4, input, input_size, hold);
    None
}

#[allow(clippy::too_many_arguments)]
pub fn conv1x1_pair_relu(
    conv1: &Conv2d,
    conv2: &Conv2d,
    input: &[f32],
    in_c: usize,
    h: usize,
    w: usize,
) -> Option<Vec<f32>> {
    #[cfg(target_arch = "wasm32")]
    {
        let spatial = h * w;
        if spatial == 0 || input.len() != in_c.saturating_mul(spatial) {
            return None;
        }
        for conv in [conv1, conv2] {
            if conv.groups != 1
                || conv.kh != 1
                || conv.kw != 1
                || conv.stride_h != 1
                || conv.stride_w != 1
                || conv.pad_h != 0
                || conv.pad_w != 0
            {
                return None;
            }
        }
        if conv1.in_per_group != in_c {
            return None;
        }
        let mid_c = conv1.out_channels();
        if conv2.in_per_group != mid_c {
            return None;
        }
        let out_c = conv2.out_channels();
        if in_c == 0
            || mid_c == 0
            || out_c == 0
            || in_c % 4 != 0
            || mid_c % 4 != 0
            || out_c % 4 != 0
        {
            return None;
        }
        let mac = in_c
            .saturating_add(out_c)
            .saturating_mul(mid_c)
            .saturating_mul(spatial);
        if mac < 8_000_000 {
            return None;
        }
        if unsafe { tl_webgl2_available() } == 0 {
            return None;
        }
        let mut output = uninit_output(out_c * spatial);
        let ok = unsafe {
            tl_webgl2_conv1x1_pair(
                input.as_ptr(),
                in_c,
                spatial,
                conv1.weight.raw_data().as_ptr(),
                conv1.weight.scales_slice().as_ptr(),
                conv1.bias.as_ptr(),
                mid_c,
                conv2.weight.raw_data().as_ptr(),
                conv2.weight.scales_slice().as_ptr(),
                conv2.bias.as_ptr(),
                out_c,
                output.as_mut_ptr() as *mut f32,
                1,
                1,
            )
        };
        if ok == 1 {
            return Some(unsafe { assume_written(output) });
        }
    }
    let _ = (conv1, conv2, input, in_c, h, w);
    None
}

#[allow(clippy::too_many_arguments)]
pub fn bottleneck_sum_silu(
    conv1: &Conv2d,
    conv2: &Conv2d,
    input: &[f32],
    channels: usize,
    h: usize,
    w: usize,
) -> Option<Vec<f32>> {
    #[cfg(target_arch = "wasm32")]
    {
        if conv1.groups != 1 || conv2.groups != 1 {
            return None;
        }
        if conv1.kh != 3
            || conv1.kw != 3
            || conv1.stride_h != 1
            || conv1.stride_w != 1
            || conv1.pad_h != 1
            || conv1.pad_w != 1
            || conv1.dil_h != 1
            || conv1.dil_w != 1
        {
            return None;
        }
        if conv2.kh != 1
            || conv2.kw != 1
            || conv2.stride_h != 1
            || conv2.stride_w != 1
            || conv2.pad_h != 0
            || conv2.pad_w != 0
            || conv2.dil_h != 1
            || conv2.dil_w != 1
        {
            return None;
        }
        let out_c = conv1.out_channels();
        if conv2.out_channels() != out_c {
            return None;
        }
        if channels == 0 || out_c == 0 || channels % 4 != 0 || out_c % 4 != 0 {
            return None;
        }
        let in_c = conv1.in_per_group;
        let in_c2 = conv2.in_per_group;
        if in_c != channels || in_c2 != channels {
            return None;
        }
        let spatial = h * w;
        if spatial == 0 || spatial > 65_536 {
            return None;
        }
        let mac = channels
            .saturating_mul(out_c)
            .saturating_mul(9)
            .saturating_mul(spatial);
        if mac < 8_000_000 {
            return None;
        }
        if unsafe { tl_webgl2_available() } == 0 {
            return None;
        }
        let mut output = uninit_output(out_c * spatial);
        let ok = unsafe {
            tl_webgl2_bottleneck(
                input.as_ptr(),
                channels,
                h,
                w,
                conv1.weight.raw_data().as_ptr(),
                conv1.weight.scales_slice().as_ptr(),
                conv1.bias.as_ptr(),
                conv2.weight.raw_data().as_ptr(),
                conv2.weight.scales_slice().as_ptr(),
                conv2.bias.as_ptr(),
                out_c,
                output.as_mut_ptr() as *mut f32,
            )
        };
        if ok == 1 {
            return Some(unsafe { assume_written(output) });
        }
    }
    let _ = (conv1, conv2, input, channels, h, w);
    None
}

#[derive(Clone)]
pub struct Linear {
    pub weight: QMatrix,
    pub bias: Vec<f32>,
}

impl Linear {
    pub fn out_features(&self) -> usize {
        self.weight.rows
    }

    pub fn forward(&self, input: &[f32], tokens: usize) -> Vec<f32> {
        #[cfg(target_arch = "wasm32")]
        if let Some(out) = self.forward_webgl2(input, tokens) {
            return out;
        }
        self.forward_cpu(input, tokens)
    }

    #[cfg(target_arch = "wasm32")]
    fn forward_webgl2(&self, input: &[f32], tokens: usize) -> Option<Vec<f32>> {
        let rows = self.weight.rows;
        let cols = self.weight.cols;
        if rows == 0 || cols == 0 || tokens == 0 || cols % 4 != 0 {
            return None;
        }
        let mac = rows.saturating_mul(cols).saturating_mul(tokens);
        if rows % 4 != 0 && mac < 8_000_000 {
            return None;
        }
        let min_mac = if slow_transfer_profile() {
            64_000_000
        } else {
            32_000_000
        };
        let small_tokens = rows <= 1024 && cols <= 1024 && tokens <= 1024 && mac >= 1_000_000;
        if rows % 4 == 0 && mac >= min_mac && !small_tokens {
            // large aligned linear: use the tiled GEMM path below
        } else {
            if rows % 4 == 0 && !small_tokens {
                return None;
            }
            if unsafe { tl_webgl2_available() } == 0 {
                return None;
            }
            let mut output = uninit_output(tokens * rows);
            let ok = unsafe {
                tl_webgl2_linear_direct(
                    input.as_ptr(),
                    tokens,
                    self.weight.raw_data().as_ptr(),
                    self.weight.scales_slice().as_ptr(),
                    self.bias.as_ptr(),
                    rows,
                    cols,
                    output.as_mut_ptr() as *mut f32,
                )
            };
            return if ok == 1 {
                Some(unsafe { assume_written(output) })
            } else {
                None
            };
        }
        if unsafe { tl_webgl2_available() } == 0 {
            return None;
        }
        let mut output = uninit_output(tokens * rows);
        let ok = unsafe {
            tl_webgl2_linear(
                input.as_ptr(),
                tokens,
                self.weight.raw_data().as_ptr(),
                self.weight.scales_slice().as_ptr(),
                self.bias.as_ptr(),
                rows,
                cols,
                output.as_mut_ptr() as *mut f32,
            )
        };
        if ok == 1 {
            Some(unsafe { assume_written(output) })
        } else {
            None
        }
    }

    fn forward_cpu(&self, input: &[f32], tokens: usize) -> Vec<f32> {
        let rows = self.weight.rows;
        let cols = self.weight.cols;
        debug_assert_eq!(input.len(), tokens * cols);
        let mut output = vec![0.0f32; tokens * rows];
        let m_block = 64usize.min(rows.max(1));
        let n_block = 64usize.min(tokens.max(1));
        let mut weight_tile = vec![0.0f32; m_block * cols];
        let unrolled = cols / 8 * 8;
        let mut m0 = 0usize;
        while m0 < rows {
            let m_len = (rows - m0).min(m_block);
            for r in 0..m_len {
                let dst = &mut weight_tile[r * cols..(r + 1) * cols];
                self.weight.dequant_row(m0 + r, dst);
            }
            let mut t0 = 0usize;
            while t0 < tokens {
                let t_len = (tokens - t0).min(n_block);
                let mut ms = 0usize;
                while ms + 4 <= m_len {
                    let r0 = &weight_tile[ms * cols..(ms + 1) * cols];
                    let r1 = &weight_tile[(ms + 1) * cols..(ms + 2) * cols];
                    let r2 = &weight_tile[(ms + 2) * cols..(ms + 3) * cols];
                    let r3 = &weight_tile[(ms + 3) * cols..(ms + 4) * cols];
                    let oc = m0 + ms;
                    let b0 = self.bias[oc];
                    let b1 = self.bias[oc + 1];
                    let b2 = self.bias[oc + 2];
                    let b3 = self.bias[oc + 3];
                    for tt in 0..t_len {
                        let t = t0 + tt;
                        let x = &input[t * cols..(t + 1) * cols];
                        let mut a0 = Vec8::splat(0.0);
                        let mut a1 = Vec8::splat(0.0);
                        let mut a2 = Vec8::splat(0.0);
                        let mut a3 = Vec8::splat(0.0);
                        let mut k = 0usize;
                        while k < unrolled {
                            let xv = Vec8::load(x, k);
                            a0 = a0.mul_add(xv, Vec8::load(r0, k));
                            a1 = a1.mul_add(xv, Vec8::load(r1, k));
                            a2 = a2.mul_add(xv, Vec8::load(r2, k));
                            a3 = a3.mul_add(xv, Vec8::load(r3, k));
                            k += 8;
                        }
                        let mut s0 = a0.sum_lanes();
                        let mut s1 = a1.sum_lanes();
                        let mut s2 = a2.sum_lanes();
                        let mut s3 = a3.sum_lanes();
                        while k < cols {
                            let xv = x[k];
                            s0 += xv * r0[k];
                            s1 += xv * r1[k];
                            s2 += xv * r2[k];
                            s3 += xv * r3[k];
                            k += 1;
                        }
                        output[t * rows + oc] = b0 + s0;
                        output[t * rows + oc + 1] = b1 + s1;
                        output[t * rows + oc + 2] = b2 + s2;
                        output[t * rows + oc + 3] = b3 + s3;
                    }
                    ms += 4;
                }
                while ms < m_len {
                    let row = &weight_tile[ms * cols..(ms + 1) * cols];
                    let oc = m0 + ms;
                    let bias = self.bias[oc];
                    for tt in 0..t_len {
                        let t = t0 + tt;
                        let x = &input[t * cols..(t + 1) * cols];
                        output[t * rows + oc] = bias + dot(x, row);
                    }
                    ms += 1;
                }
                t0 += t_len;
            }
            m0 += m_len;
        }
        output
    }

    pub fn forward_quantized(&self, input: &[f32], tokens: usize) -> Vec<f32> {
        #[cfg(target_arch = "wasm32")]
        if let Some(out) = self.forward_webgl2(input, tokens) {
            return out;
        }
        #[cfg(all(target_arch = "wasm32", target_feature = "relaxed-simd"))]
        if self.weight.cols % 16 == 0 && self.weight.cols > 0 && tokens > 0 {
            return int8_linear_forward(&self.weight, &self.bias, input, tokens);
        }
        self.forward_cpu(input, tokens)
    }
}

#[derive(Clone)]
pub struct Conv2d {
    pub weight: QMatrix,
    pub bias: Vec<f32>,
    pub allow_int8: bool,
    pub groups: usize,
    pub in_per_group: usize,
    pub out_per_group: usize,
    pub kh: usize,
    pub kw: usize,
    pub stride_h: usize,
    pub stride_w: usize,
    pub pad_h: usize,
    pub pad_w: usize,
    pub dil_h: usize,
    pub dil_w: usize,
}

impl Conv2d {
    pub fn out_channels(&self) -> usize {
        self.weight.rows
    }

    pub fn in_channels(&self) -> usize {
        self.in_per_group * self.groups
    }

    pub fn out_size(&self, h: usize, w: usize) -> (usize, usize) {
        let oh = (h + 2 * self.pad_h - self.dil_h * (self.kh - 1) - 1) / self.stride_h + 1;
        let ow = (w + 2 * self.pad_w - self.dil_w * (self.kw - 1) - 1) / self.stride_w + 1;
        (oh, ow)
    }

    pub fn forward(&self, input: &[f32], channels: usize, h: usize, w: usize) -> Vec<f32> {
        self.forward_act(input, channels, h, w, 0)
    }

    pub fn forward_act(
        &self,
        input: &[f32],
        channels: usize,
        h: usize,
        w: usize,
        activation: usize,
    ) -> Vec<f32> {
        debug_assert_eq!(input.len(), channels * h * w);
        debug_assert_eq!(channels, self.in_channels());
        #[cfg(target_arch = "wasm32")]
        if let Some(out) = self.forward_webgl2(input, h, w, activation) {
            return out;
        }
        let mut output = self.forward_cpu(input, channels, h, w);
        match activation {
            1 => relu_inplace(&mut output),
            2 => silu_inplace(&mut output),
            _ => {}
        }
        output
    }

    fn forward_cpu(&self, input: &[f32], channels: usize, h: usize, w: usize) -> Vec<f32> {
        if self.groups == 1
            && self.stride_h == 1
            && self.stride_w == 1
            && self.kh == 1
            && self.kw == 1
            && self.pad_h == 0
            && self.pad_w == 0
        {
            return self.forward_1x1(input, channels, h, w);
        }
        if self.groups == 1
            && self.stride_h == 2
            && self.stride_w == 2
            && self.kh == 3
            && self.kw == 3
            && self.pad_h == 1
            && self.pad_w == 1
            && self.dil_h == 1
            && self.dil_w == 1
        {
            let (oh, ow) = self.out_size(h, w);
            let spatial = oh * ow;
            let in_c = self.weight.cols / 9;
            let mut xcol = vec![0.0f32; self.weight.cols * spatial];
            for ic in 0..in_c {
                let base_in = ic * h * w;
                for ky in 0..3usize {
                    for kx in 0..3usize {
                        let dst_plane = (ic * 9 + ky * 3 + kx) * spatial;
                        for oy in 0..oh {
                            let iy = oy as isize * 2 + ky as isize - 1;
                            if iy < 0 || iy >= h as isize {
                                continue;
                            }
                            let src_row = base_in + iy as usize * w;
                            let dst_row = dst_plane + oy * ow;
                            for ox in 0..ow {
                                let ix = ox as isize * 2 + kx as isize - 1;
                                if ix >= 0 && ix < w as isize {
                                    xcol[dst_row + ox] = input[src_row + ix as usize];
                                }
                            }
                        }
                    }
                }
            }
            return self.gemm_flat(&xcol, spatial);
        }
        if self.groups == 1
            && self.stride_h == 1
            && self.stride_w == 1
            && self.kh == 3
            && self.kw == 3
            && self.pad_h == 1
            && self.pad_w == 1
            && self.dil_h == 1
            && self.dil_w == 1
            && h >= 2
            && w >= 2
        {
            return self.forward_winograd(input, channels, h, w);
        }
        let (oh, ow) = self.out_size(h, w);
        let oc_total = self.out_channels();
        let mut output = vec![0.0f32; oc_total * oh * ow];
        let ph = h + 2 * self.pad_h;
        let pw = w + 2 * self.pad_w;
        let needs_pad = self.pad_h > 0 || self.pad_w > 0;
        let padded;
        let src: &[f32] = if needs_pad {
            padded = pad_input(input, channels, h, w, self.pad_h, self.pad_w);
            &padded
        } else {
            input
        };
        let mut w_row = vec![0.0f32; self.weight.cols];
        let grouped = self.groups != 1;
        if !grouped && self.stride_h == 1 && self.stride_w == 1 {
            let mut rows = [
                vec![0.0f32; self.weight.cols],
                vec![0.0f32; self.weight.cols],
                vec![0.0f32; self.weight.cols],
                vec![0.0f32; self.weight.cols],
            ];
            let mut oc = 0usize;
            while oc + 4 <= oc_total {
                for j in 0..4 {
                    self.weight.dequant_row(oc + j, &mut rows[j]);
                }
                let ksize = self.kh * self.kw;
                for oy in 0..oh {
                    let mut ox = 0usize;
                    while ox + 8 <= ow {
                        let bias = Vec8::splat(self.bias[oc]);
                        let mut a0 = bias;
                        let mut a1 = Vec8::splat(self.bias[oc + 1]);
                        let mut a2 = Vec8::splat(self.bias[oc + 2]);
                        let mut a3 = Vec8::splat(self.bias[oc + 3]);
                        for ic in 0..self.in_per_group {
                            let in_plane = ic * ph * pw;
                            let w_base = ic * ksize;
                            for ky in 0..self.kh {
                                let row = in_plane + (oy + ky * self.dil_h) * pw;
                                for kx in 0..self.kw {
                                    let idx = w_base + ky * self.kw + kx;
                                    let base = row + ox + kx * self.dil_w;
                                    let x = Vec8::load(src, base);
                                    let w0 = rows[0][idx];
                                    let w1 = rows[1][idx];
                                    let w2 = rows[2][idx];
                                    let w3 = rows[3][idx];
                                    if w0 != 0.0 {
                                        a0 = a0.scaled_add(w0, x);
                                    }
                                    if w1 != 0.0 {
                                        a1 = a1.scaled_add(w1, x);
                                    }
                                    if w2 != 0.0 {
                                        a2 = a2.scaled_add(w2, x);
                                    }
                                    if w3 != 0.0 {
                                        a3 = a3.scaled_add(w3, x);
                                    }
                                }
                            }
                        }
                        let plane = oh * ow;
                        a0.store(&mut output, (oc) * plane + oy * ow + ox);
                        a1.store(&mut output, (oc + 1) * plane + oy * ow + ox);
                        a2.store(&mut output, (oc + 2) * plane + oy * ow + ox);
                        a3.store(&mut output, (oc + 3) * plane + oy * ow + ox);
                        ox += 8;
                    }
                    while ox < ow {
                        let mut a0 = self.bias[oc];
                        let mut a1 = self.bias[oc + 1];
                        let mut a2 = self.bias[oc + 2];
                        let mut a3 = self.bias[oc + 3];
                        let ksize = self.kh * self.kw;
                        for ic in 0..self.in_per_group {
                            let in_plane = ic * ph * pw;
                            let w_base = ic * ksize;
                            for ky in 0..self.kh {
                                let row = in_plane + (oy + ky * self.dil_h) * pw;
                                for kx in 0..self.kw {
                                    let idx = w_base + ky * self.kw + kx;
                                    let x = src[row + ox + kx * self.dil_w];
                                    a0 += rows[0][idx] * x;
                                    a1 += rows[1][idx] * x;
                                    a2 += rows[2][idx] * x;
                                    a3 += rows[3][idx] * x;
                                }
                            }
                        }
                        let plane = oh * ow;
                        output[oc * plane + oy * ow + ox] = a0;
                        output[(oc + 1) * plane + oy * ow + ox] = a1;
                        output[(oc + 2) * plane + oy * ow + ox] = a2;
                        output[(oc + 3) * plane + oy * ow + ox] = a3;
                        ox += 1;
                    }
                }
                oc += 4;
            }
            while oc < oc_total {
                self.weight.dequant_row(oc, &mut w_row);
                let out_base = oc * oh * ow;
                for oy in 0..oh {
                    for ox in 0..ow {
                        let mut acc = self.bias[oc];
                        for ic in 0..self.in_per_group {
                            let in_plane = ic * ph * pw;
                            let w_base = ic * self.kh * self.kw;
                            for ky in 0..self.kh {
                                let row = in_plane + (oy + ky * self.dil_h) * pw;
                                for kx in 0..self.kw {
                                    acc += w_row[w_base + ky * self.kw + kx]
                                        * src[row + ox + kx * self.dil_w];
                                }
                            }
                        }
                        output[out_base + oy * ow + ox] = acc;
                    }
                }
                oc += 1;
            }
        } else if !grouped {
            let mut rows = [
                vec![0.0f32; self.weight.cols],
                vec![0.0f32; self.weight.cols],
                vec![0.0f32; self.weight.cols],
                vec![0.0f32; self.weight.cols],
            ];
            let mut oc = 0usize;
            while oc + 4 <= oc_total {
                for j in 0..4 {
                    self.weight.dequant_row(oc + j, &mut rows[j]);
                }
                let ksize = self.kh * self.kw;
                let plane = oh * ow;
                for oy in 0..oh {
                    let mut ox = 0usize;
                    while ox + 4 <= ow {
                        let mut acc = [[
                            self.bias[oc],
                            self.bias[oc + 1],
                            self.bias[oc + 2],
                            self.bias[oc + 3],
                        ]; 4];
                        for ic in 0..self.in_per_group {
                            let in_plane = ic * ph * pw;
                            let w_base = ic * ksize;
                            for ky in 0..self.kh {
                                let row = in_plane + (oy * self.stride_h + ky * self.dil_h) * pw;
                                for kx in 0..self.kw {
                                    let idx = w_base + ky * self.kw + kx;
                                    let base = row + ox * self.stride_w + kx * self.dil_w;
                                    let step = self.stride_w;
                                    let w0 = rows[0][idx];
                                    let w1 = rows[1][idx];
                                    let w2 = rows[2][idx];
                                    let w3 = rows[3][idx];
                                    for lane in 0..4 {
                                        let x = src[base + lane * step];
                                        acc[lane][0] += w0 * x;
                                        acc[lane][1] += w1 * x;
                                        acc[lane][2] += w2 * x;
                                        acc[lane][3] += w3 * x;
                                    }
                                }
                            }
                        }
                        let base_out = oy * ow + ox;
                        for lane in 0..4 {
                            output[oc * plane + base_out + lane] = acc[lane][0];
                            output[(oc + 1) * plane + base_out + lane] = acc[lane][1];
                            output[(oc + 2) * plane + base_out + lane] = acc[lane][2];
                            output[(oc + 3) * plane + base_out + lane] = acc[lane][3];
                        }
                        ox += 4;
                    }
                    while ox < ow {
                        let mut a0 = self.bias[oc];
                        let mut a1 = self.bias[oc + 1];
                        let mut a2 = self.bias[oc + 2];
                        let mut a3 = self.bias[oc + 3];
                        for ic in 0..self.in_per_group {
                            let in_plane = ic * ph * pw;
                            let w_base = ic * ksize;
                            for ky in 0..self.kh {
                                let row = in_plane + (oy * self.stride_h + ky * self.dil_h) * pw;
                                for kx in 0..self.kw {
                                    let idx = w_base + ky * self.kw + kx;
                                    let x = src[row + ox * self.stride_w + kx * self.dil_w];
                                    a0 += rows[0][idx] * x;
                                    a1 += rows[1][idx] * x;
                                    a2 += rows[2][idx] * x;
                                    a3 += rows[3][idx] * x;
                                }
                            }
                        }
                        let base_out = oy * ow + ox;
                        output[oc * plane + base_out] = a0;
                        output[(oc + 1) * plane + base_out] = a1;
                        output[(oc + 2) * plane + base_out] = a2;
                        output[(oc + 3) * plane + base_out] = a3;
                        ox += 1;
                    }
                }
                oc += 4;
            }
            while oc < oc_total {
                self.weight.dequant_row(oc, &mut w_row);
                let out_base = oc * oh * ow;
                for oy in 0..oh {
                    for ox in 0..ow {
                        let mut acc = self.bias[oc];
                        for ic in 0..self.in_per_group {
                            let in_plane = ic * ph * pw;
                            let w_base = ic * self.kh * self.kw;
                            for ky in 0..self.kh {
                                let row = in_plane + (oy * self.stride_h + ky * self.dil_h) * pw;
                                for kx in 0..self.kw {
                                    acc += w_row[w_base + ky * self.kw + kx]
                                        * src[row + ox * self.stride_w + kx * self.dil_w];
                                }
                            }
                        }
                        output[out_base + oy * ow + ox] = acc;
                    }
                }
                oc += 1;
            }
        } else if self.stride_h == 1 && self.stride_w == 1 {
            for oc in 0..oc_total {
                self.weight.dequant_row(oc, &mut w_row);
                let group = oc / self.out_per_group;
                let in_base = group * self.in_per_group;
                let out_base = oc * oh * ow;
                for oy in 0..oh {
                    let mut ox = 0usize;
                    while ox + 8 <= ow {
                        let mut acc = Vec8::splat(self.bias[oc]);
                        for ic in 0..self.in_per_group {
                            let in_plane = (in_base + ic) * ph * pw;
                            let w_ic = ic * self.kh * self.kw;
                            for ky in 0..self.kh {
                                let row = in_plane + (oy + ky * self.dil_h) * pw;
                                for kx in 0..self.kw {
                                    let wv = w_row[w_ic + ky * self.kw + kx];
                                    let base = row + ox + kx * self.dil_w;
                                    acc = acc.scaled_add(wv, Vec8::load(src, base));
                                }
                            }
                        }
                        acc.store(&mut output, out_base + oy * ow + ox);
                        ox += 8;
                    }
                    while ox < ow {
                        let mut acc = self.bias[oc];
                        for ic in 0..self.in_per_group {
                            let in_plane = (in_base + ic) * ph * pw;
                            let w_ic = ic * self.kh * self.kw;
                            for ky in 0..self.kh {
                                let row = in_plane + (oy + ky * self.dil_h) * pw;
                                for kx in 0..self.kw {
                                    acc += w_row[w_ic + ky * self.kw + kx]
                                        * src[row + ox + kx * self.dil_w];
                                }
                            }
                        }
                        output[out_base + oy * ow + ox] = acc;
                        ox += 1;
                    }
                }
            }
        } else {
            for oc in 0..oc_total {
                self.weight.dequant_row(oc, &mut w_row);
                let group = oc / self.out_per_group;
                let in_base = group * self.in_per_group;
                let out_base = oc * oh * ow;
                for oy in 0..oh {
                    for ox in 0..ow {
                        let mut acc = self.bias[oc];
                        for ic in 0..self.in_per_group {
                            let in_plane = (in_base + ic) * ph * pw;
                            let w_ic = ic * self.kh * self.kw;
                            for ky in 0..self.kh {
                                let row = in_plane + (oy * self.stride_h + ky * self.dil_h) * pw;
                                for kx in 0..self.kw {
                                    acc += w_row[w_ic + ky * self.kw + kx]
                                        * src[row + ox * self.stride_w + kx * self.dil_w];
                                }
                            }
                        }
                        output[out_base + oy * ow + ox] = acc;
                    }
                }
            }
        }
        output
    }
    pub fn forward_zero_pad_ne(
        &self,
        input: &[f32],
        channels: usize,
        h: usize,
        w: usize,
        activation: usize,
    ) -> Vec<f32> {
        #[cfg(target_arch = "wasm32")]
        {
            let mac = channels
                .saturating_mul(self.out_channels())
                .saturating_mul(self.kh)
                .saturating_mul(self.kw)
                .saturating_mul(h)
                .saturating_mul(w);
            if mac >= 8_000_000 && unsafe { tl_webgl2_available() } != 0 {
                let mut output = uninit_output(self.out_channels() * h * w);
                let ok = unsafe {
                    tl_webgl2_convgen(
                        input.as_ptr(),
                        channels,
                        h,
                        w,
                        self.weight.raw_data().as_ptr(),
                        self.weight.scales_slice().as_ptr(),
                        self.bias.as_ptr(),
                        self.out_channels(),
                        self.kh,
                        self.kw,
                        self.stride_h,
                        self.stride_w,
                        self.pad_h,
                        self.pad_w,
                        self.dil_h,
                        self.dil_w,
                        h,
                        w,
                        output.as_mut_ptr() as *mut f32,
                        activation,
                    )
                };
                if ok == 1 {
                    return unsafe { assume_written(output) };
                }
            }
        }
        let nh = h + 1;
        let nw = w + 1;
        let mut padded = vec![0.0f32; channels * nh * nw];
        for ch in 0..channels {
            for y in 0..h {
                let src = (ch * h + y) * w;
                let dst = (ch * nh + y) * nw;
                padded[dst..dst + w].copy_from_slice(&input[src..src + w]);
            }
        }
        let mut output = self.forward_cpu(&padded, channels, nh, nw);
        match activation {
            1 => relu_inplace(&mut output),
            2 => silu_inplace(&mut output),
            _ => {}
        }
        output
    }

    pub fn forward_handle_webgl2(
        &self,
        h: usize,
        w: usize,
        activation: usize,
        input_handle: i32,
    ) -> Option<Vec<f32>> {
        #[cfg(target_arch = "wasm32")]
        {
            let out_c = self.out_channels();
            let in_c = self.in_per_group;
            if self.groups != 1
                || in_c == 0
                || out_c == 0
                || self.kh != 3
                || self.kw != 3
                || self.pad_h != 1
                || self.pad_w != 1
                || self.stride_h != self.stride_w
                || (self.stride_h != 1 && self.stride_h != 2)
                || self.dil_h != 1
                || self.dil_w != 1
                || in_c % 4 != 0
                || out_c % 4 != 0
                || input_handle <= 0
            {
                return None;
            }
            let (oh, ow) = self.out_size(h, w);
            let spatial = oh * ow;
            if spatial == 0 || unsafe { tl_webgl2_available() } == 0 {
                return None;
            }
            let mut output = uninit_output(out_c * spatial);
            let ok = unsafe {
                tl_webgl2_conv3x3(
                    std::ptr::null(),
                    in_c,
                    h,
                    w,
                    self.weight.raw_data().as_ptr(),
                    self.weight.scales_slice().as_ptr(),
                    self.bias.as_ptr(),
                    out_c,
                    self.stride_h,
                    oh,
                    ow,
                    output.as_mut_ptr() as *mut f32,
                    activation,
                    input_handle,
                )
            };
            return if ok == 1 {
                Some(unsafe { assume_written(output) })
            } else {
                None
            };
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (h, w, activation, input_handle);
            None
        }
    }

    pub fn forward_conv1x1_hold_only(
        &self,
        input: &[f32],
        h: usize,
        w: usize,
        activation: usize,
        input_handle: i32,
    ) -> Option<i32> {
        #[cfg(target_arch = "wasm32")]
        {
            let out_c = self.out_channels();
            let in_c = self.in_per_group;
            let spatial = h * w;
            if self.groups != 1
                || self.kh != 1
                || self.kw != 1
                || self.stride_h != 1
                || self.stride_w != 1
                || self.pad_h != 0
                || self.pad_w != 0
                || self.dil_h != 1
                || self.dil_w != 1
                || in_c != self.in_channels()
                || in_c == 0
                || out_c == 0
                || in_c % 4 != 0
                || out_c % 4 != 0
                || spatial == 0
                || (input_handle <= 0 && input.len() != in_c * spatial)
            {
                return None;
            }
            if unsafe { tl_webgl2_available() } == 0 {
                return None;
            }
            let mut handle = 0i32;
            let ok = unsafe {
                tl_webgl2_conv1x1(
                    if input_handle > 0 {
                        std::ptr::null()
                    } else {
                        input.as_ptr()
                    },
                    in_c,
                    spatial,
                    self.weight.raw_data().as_ptr(),
                    self.weight.scales_slice().as_ptr(),
                    self.bias.as_ptr(),
                    out_c,
                    std::ptr::null_mut(),
                    activation,
                    input_handle,
                    1,
                    &mut handle,
                )
            };
            return if ok == 1 && handle > 0 {
                Some(handle)
            } else {
                None
            };
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (input, h, w, activation, input_handle);
            None
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn forward_webgl2(
        &self,
        input: &[f32],
        h: usize,
        w: usize,
        activation: usize,
    ) -> Option<Vec<f32>> {
        let out_c = self.out_channels();
        if out_c == 0 {
            return None;
        }
        let (oh, ow) = self.out_size(h, w);
        let spatial = oh * ow;
        if spatial == 0 {
            return None;
        }
        if self.groups != 1 {
            if self.groups != out_c
                || self.in_per_group != 1
                || self.out_per_group != 1
                || out_c % 4 != 0
            {
                return None;
            }
            let channels = self.groups;
            let mac = channels
                .saturating_mul(self.kh)
                .saturating_mul(self.kw)
                .saturating_mul(spatial);
            if mac < 4_000_000 {
                return None;
            }
            if unsafe { tl_webgl2_available() } == 0 {
                return None;
            }
            let mut output = uninit_output(out_c * spatial);
            let ok = unsafe {
                tl_webgl2_depthwise(
                    input.as_ptr(),
                    channels,
                    h,
                    w,
                    self.weight.raw_data().as_ptr(),
                    self.weight.scales_slice().as_ptr(),
                    self.bias.as_ptr(),
                    out_c,
                    self.kh,
                    self.kw,
                    self.stride_h,
                    self.stride_w,
                    self.pad_h,
                    self.pad_w,
                    self.dil_h,
                    self.dil_w,
                    oh,
                    ow,
                    output.as_mut_ptr() as *mut f32,
                    activation,
                )
            };
            return if ok == 1 {
                Some(unsafe { assume_written(output) })
            } else {
                None
            };
        }
        let in_c = self.in_per_group;
        if in_c == 0 {
            return None;
        }
        if unsafe { tl_webgl2_available() } == 0 {
            return None;
        }
        let mac = in_c
            .saturating_mul(out_c)
            .saturating_mul(self.kh)
            .saturating_mul(self.kw)
            .saturating_mul(spatial);
        let aligned = in_c % 4 == 0 && out_c % 4 == 0;
        if self.kh == 1
            && self.kw == 1
            && self.stride_h == 1
            && self.stride_w == 1
            && self.pad_h == 0
            && self.pad_w == 0
            && aligned
            && mac >= 16_000_000
        {
            let mut output = uninit_output(out_c * spatial);
            let ok = unsafe {
                tl_webgl2_conv1x1(
                    input.as_ptr(),
                    in_c,
                    spatial,
                    self.weight.raw_data().as_ptr(),
                    self.weight.scales_slice().as_ptr(),
                    self.bias.as_ptr(),
                    out_c,
                    output.as_mut_ptr() as *mut f32,
                    activation,
                    0,
                    0,
                    std::ptr::null_mut(),
                )
            };
            return if ok == 1 {
                Some(unsafe { assume_written(output) })
            } else {
                None
            };
        }
        if self.kh == 3
            && self.kw == 3
            && self.pad_h == 1
            && self.pad_w == 1
            && self.stride_h == self.stride_w
            && (self.stride_h == 1 || self.stride_h == 2)
            && self.dil_h == 1
            && self.dil_w == 1
            && aligned
            && mac >= 16_000_000
        {
            let mut output = uninit_output(out_c * spatial);
            let ok = unsafe {
                tl_webgl2_conv3x3(
                    input.as_ptr(),
                    in_c,
                    h,
                    w,
                    self.weight.raw_data().as_ptr(),
                    self.weight.scales_slice().as_ptr(),
                    self.bias.as_ptr(),
                    out_c,
                    self.stride_h,
                    oh,
                    ow,
                    output.as_mut_ptr() as *mut f32,
                    activation,
                    0,
                )
            };
            return if ok == 1 {
                Some(unsafe { assume_written(output) })
            } else {
                None
            };
        }
        if mac >= 8_000_000 {
            let mut output = uninit_output(out_c * spatial);
            let ok = unsafe {
                tl_webgl2_convgen(
                    input.as_ptr(),
                    in_c,
                    h,
                    w,
                    self.weight.raw_data().as_ptr(),
                    self.weight.scales_slice().as_ptr(),
                    self.bias.as_ptr(),
                    out_c,
                    self.kh,
                    self.kw,
                    self.stride_h,
                    self.stride_w,
                    self.pad_h,
                    self.pad_w,
                    self.dil_h,
                    self.dil_w,
                    oh,
                    ow,
                    output.as_mut_ptr() as *mut f32,
                    activation,
                )
            };
            return if ok == 1 {
                Some(unsafe { assume_written(output) })
            } else {
                None
            };
        }
        None
    }

    fn forward_1x1(&self, input: &[f32], _in_c: usize, h: usize, w: usize) -> Vec<f32> {
        self.gemm_flat(input, h * w)
    }

    #[cfg(all(target_arch = "wasm32", target_feature = "relaxed-simd"))]
    fn gemm_flat_int8(&self, input: &[f32], spatial: usize) -> Option<Vec<f32>> {
        let in_c = self.weight.cols;
        let out_c = self.out_channels();
        if !self.allow_int8 || in_c % 16 != 0 || in_c == 0 || spatial == 0 {
            return None;
        }
        let (xq, xscales) = quantize_nchw_to_nhwc(input, in_c, spatial);
        Some(int8_dot_gemm(
            self.weight.raw_data(),
            self.weight.scales_slice(),
            self.weight.row_sums_slice(),
            &self.bias,
            &xq,
            &xscales,
            out_c,
            in_c,
            spatial,
            false,
        ))
    }

    fn gemm_flat(&self, input: &[f32], spatial: usize) -> Vec<f32> {
        #[cfg(all(target_arch = "wasm32", target_feature = "relaxed-simd"))]
        if let Some(out) = self.gemm_flat_int8(input, spatial) {
            return out;
        }
        let out_c = self.out_channels();
        let in_c = self.weight.cols;
        debug_assert_eq!(input.len(), in_c * spatial);
        let mut output = vec![0.0f32; out_c * spatial];
        let m_block = 64usize;
        let n_block = 64usize;
        let mut weight_tile = vec![0.0f32; m_block * in_c];
        let mut oc_base = 0usize;
        while oc_base < out_c {
            let m_len = (out_c - oc_base).min(m_block);
            for r in 0..m_len {
                let dst = &mut weight_tile[r * in_c..(r + 1) * in_c];
                self.weight.dequant_row(oc_base + r, dst);
            }
            let mut n0 = 0usize;
            while n0 < spatial {
                let n_len = (spatial - n0).min(n_block);
                let mut m_sub = 0usize;
                while m_sub + 4 <= m_len {
                    let r0 = &weight_tile[m_sub * in_c..(m_sub + 1) * in_c];
                    let r1 = &weight_tile[(m_sub + 1) * in_c..(m_sub + 2) * in_c];
                    let r2 = &weight_tile[(m_sub + 2) * in_c..(m_sub + 3) * in_c];
                    let r3 = &weight_tile[(m_sub + 3) * in_c..(m_sub + 4) * in_c];
                    let oc = oc_base + m_sub;
                    let b0 = self.bias[oc];
                    let b1 = self.bias[oc + 1];
                    let b2 = self.bias[oc + 2];
                    let b3 = self.bias[oc + 3];
                    let mut s = 0usize;
                    while s + 8 <= n_len {
                        let at = n0 + s;
                        let mut a0 = Vec8::splat(b0);
                        let mut a1 = Vec8::splat(b1);
                        let mut a2 = Vec8::splat(b2);
                        let mut a3 = Vec8::splat(b3);
                        let rp0 = r0.as_ptr();
                        let rp1 = r1.as_ptr();
                        let rp2 = r2.as_ptr();
                        let rp3 = r3.as_ptr();
                        let mut ic = 0usize;
                        while ic + 2 <= in_c {
                            let x0 = Vec8::load(input, ic * spatial + at);
                            let x1 = Vec8::load(input, (ic + 1) * spatial + at);
                            unsafe {
                                a0 = a0
                                    .scaled_add_ptr(rp0.add(ic), x0)
                                    .scaled_add_ptr(rp0.add(ic + 1), x1);
                                a1 = a1
                                    .scaled_add_ptr(rp1.add(ic), x0)
                                    .scaled_add_ptr(rp1.add(ic + 1), x1);
                                a2 = a2
                                    .scaled_add_ptr(rp2.add(ic), x0)
                                    .scaled_add_ptr(rp2.add(ic + 1), x1);
                                a3 = a3
                                    .scaled_add_ptr(rp3.add(ic), x0)
                                    .scaled_add_ptr(rp3.add(ic + 1), x1);
                            }
                            ic += 2;
                        }
                        if ic < in_c {
                            let x = Vec8::load(input, ic * spatial + at);
                            unsafe {
                                a0 = a0.scaled_add_ptr(rp0.add(ic), x);
                                a1 = a1.scaled_add_ptr(rp1.add(ic), x);
                                a2 = a2.scaled_add_ptr(rp2.add(ic), x);
                                a3 = a3.scaled_add_ptr(rp3.add(ic), x);
                            }
                        }
                        a0.store(&mut output, oc * spatial + at);
                        a1.store(&mut output, (oc + 1) * spatial + at);
                        a2.store(&mut output, (oc + 2) * spatial + at);
                        a3.store(&mut output, (oc + 3) * spatial + at);
                        s += 8;
                    }
                    while s < n_len {
                        let at = n0 + s;
                        let mut a0 = b0;
                        let mut a1 = b1;
                        let mut a2 = b2;
                        let mut a3 = b3;
                        for ic in 0..in_c {
                            let x = input[ic * spatial + at];
                            a0 += r0[ic] * x;
                            a1 += r1[ic] * x;
                            a2 += r2[ic] * x;
                            a3 += r3[ic] * x;
                        }
                        output[oc * spatial + at] = a0;
                        output[(oc + 1) * spatial + at] = a1;
                        output[(oc + 2) * spatial + at] = a2;
                        output[(oc + 3) * spatial + at] = a3;
                        s += 1;
                    }
                    m_sub += 4;
                }
                while m_sub < m_len {
                    let row = &weight_tile[m_sub * in_c..(m_sub + 1) * in_c];
                    let oc = oc_base + m_sub;
                    let bias = self.bias[oc];
                    let mut s = 0usize;
                    while s + 8 <= n_len {
                        let at = n0 + s;
                        let mut a = Vec8::splat(bias);
                        for ic in 0..in_c {
                            unsafe {
                                a = a.scaled_add(
                                    *row.get_unchecked(ic),
                                    Vec8::load(input, ic * spatial + at),
                                );
                            }
                        }
                        a.store(&mut output, oc * spatial + at);
                        s += 8;
                    }
                    while s < n_len {
                        let at = n0 + s;
                        let mut a = bias;
                        for ic in 0..in_c {
                            a += row[ic] * input[ic * spatial + at];
                        }
                        output[oc * spatial + at] = a;
                        s += 1;
                    }
                    m_sub += 1;
                }
                n0 += n_len;
            }
            oc_base += m_len;
        }
        output
    }

    fn forward_winograd(&self, input: &[f32], channels: usize, h: usize, w: usize) -> Vec<f32> {
        if h >= 4 && w >= 4 && h * w >= 2500 {
            return self.forward_winograd4(input, h, w);
        }
        self.forward_winograd2(input, channels, h, w)
    }

    fn forward_winograd4(&self, input: &[f32], h: usize, w: usize) -> Vec<f32> {
        let in_c = self.in_per_group;
        let out_c = self.out_channels();
        let tiles_h = (h + 3) / 4;
        let tiles_w = (w + 3) / 4;
        let tiles = tiles_h * tiles_w;
        let ph = tiles_h * 4 + 2;
        let pw = tiles_w * 4 + 2;
        let mut padded = vec![0.0f32; in_c * ph * pw];
        for ic in 0..in_c {
            for y in 0..h {
                let src = (ic * h + y) * w;
                let dst = (ic * ph + y + 1) * pw + 1;
                padded[dst..dst + w].copy_from_slice(&input[src..src + w]);
            }
        }
        let mut row = vec![0.0f32; self.weight.cols];
        let stride = out_c * in_c;
        let mut u = vec![0.0f32; 36 * stride];
        for oc in 0..out_c {
            self.weight.dequant_row(oc, &mut row);
            for ic in 0..in_c {
                let g = &row[ic * 9..ic * 9 + 9];
                let mut t = [[0.0f32; 3]; 6];
                for kx in 0..3 {
                    let g0 = g[kx];
                    let g1 = g[3 + kx];
                    let g2 = g[6 + kx];
                    t[0][kx] = 0.25 * g0;
                    t[1][kx] = -(g0 + g1 + g2) / 6.0;
                    t[2][kx] = (-g0 + g1 - g2) / 6.0;
                    t[3][kx] = (g0 + 2.0 * g1 + 4.0 * g2) / 24.0;
                    t[4][kx] = (g0 - 2.0 * g1 + 4.0 * g2) / 24.0;
                    t[5][kx] = g2;
                }
                let base = oc * in_c + ic;
                for a in 0..6 {
                    let x0 = t[a][0];
                    let x1 = t[a][1];
                    let x2 = t[a][2];
                    let vals = [
                        0.25 * x0,
                        -(x0 + x1 + x2) / 6.0,
                        (-x0 + x1 - x2) / 6.0,
                        (x0 + 2.0 * x1 + 4.0 * x2) / 24.0,
                        (x0 - 2.0 * x1 + 4.0 * x2) / 24.0,
                        x2,
                    ];
                    for b in 0..6 {
                        u[(a * 6 + b) * stride + base] = vals[b];
                    }
                }
            }
        }
        let mut output = vec![0.0f32; out_c * h * w];
        let tb = 32usize.min(tiles.max(1));
        let mut v = vec![0.0f32; 36 * in_c * tb];
        let mut m = vec![0.0f32; 36 * out_c * tb];
        let mut block_start = 0usize;
        while block_start < tiles {
            let block_len = (tiles - block_start).min(tb);
            for local in 0..block_len {
                let tile = block_start + local;
                let ty = tile / tiles_w;
                let tx = tile % tiles_w;
                let start_y = ty * 4;
                let start_x = tx * 4;
                for ic in 0..in_c {
                    let plane = ic * ph * pw;
                    let mut d = [[0.0f32; 6]; 6];
                    for j in 0..6 {
                        let rowp = plane + (start_y + j) * pw + start_x;
                        d[j].copy_from_slice(&padded[rowp..rowp + 6]);
                    }
                    let mut tmp = [[0.0f32; 6]; 6];
                    for k in 0..6 {
                        let z0 = d[0][k];
                        let z1 = d[1][k];
                        let z2 = d[2][k];
                        let z3 = d[3][k];
                        let z4 = d[4][k];
                        let z5 = d[5][k];
                        tmp[0][k] = 4.0 * z0 - 5.0 * z2 + z4;
                        tmp[1][k] = -4.0 * z1 - 4.0 * z2 + z3 + z4;
                        tmp[2][k] = 4.0 * z1 - 4.0 * z2 - z3 + z4;
                        tmp[3][k] = -2.0 * z1 - z2 + 2.0 * z3 + z4;
                        tmp[4][k] = 2.0 * z1 - z2 - 2.0 * z3 + z4;
                        tmp[5][k] = 4.0 * z1 - 5.0 * z3 + z5;
                    }
                    let v_ic = ic * tb + local;
                    let v_stride = in_c * tb;
                    for a in 0..6 {
                        let z = tmp[a];
                        let at = [
                            4.0 * z[0] - 5.0 * z[2] + z[4],
                            -4.0 * z[1] - 4.0 * z[2] + z[3] + z[4],
                            4.0 * z[1] - 4.0 * z[2] - z[3] + z[4],
                            -2.0 * z[1] - z[2] + 2.0 * z[3] + z[4],
                            2.0 * z[1] - z[2] - 2.0 * z[3] + z[4],
                            4.0 * z[1] - 5.0 * z[3] + z[5],
                        ];
                        for b in 0..6 {
                            v[(a * 6 + b) * v_stride + v_ic] = at[b];
                        }
                    }
                }
            }
            for ab in 0..36 {
                let u_base = ab * out_c * in_c;
                let v_base = ab * in_c * tb;
                let m_base = ab * out_c * tb;
                let mut oc = 0usize;
                while oc + 4 <= out_c {
                    let w0 = &u[u_base + oc * in_c..u_base + (oc + 1) * in_c];
                    let w1 = &u[u_base + (oc + 1) * in_c..u_base + (oc + 2) * in_c];
                    let w2 = &u[u_base + (oc + 2) * in_c..u_base + (oc + 3) * in_c];
                    let w3 = &u[u_base + (oc + 3) * in_c..u_base + (oc + 4) * in_c];
                    let wp0 = w0.as_ptr();
                    let wp1 = w1.as_ptr();
                    let wp2 = w2.as_ptr();
                    let wp3 = w3.as_ptr();
                    let mut t = 0usize;
                    while t + 8 <= block_len {
                        let mut a0 = Vec8::splat(0.0);
                        let mut a1 = Vec8::splat(0.0);
                        let mut a2 = Vec8::splat(0.0);
                        let mut a3 = Vec8::splat(0.0);
                        let mut ic = 0usize;
                        while ic + 2 <= in_c {
                            let x0 = Vec8::load(&v, v_base + ic * tb + t);
                            let x1 = Vec8::load(&v, v_base + (ic + 1) * tb + t);
                            unsafe {
                                a0 = a0
                                    .scaled_add_ptr(wp0.add(ic), x0)
                                    .scaled_add_ptr(wp0.add(ic + 1), x1);
                                a1 = a1
                                    .scaled_add_ptr(wp1.add(ic), x0)
                                    .scaled_add_ptr(wp1.add(ic + 1), x1);
                                a2 = a2
                                    .scaled_add_ptr(wp2.add(ic), x0)
                                    .scaled_add_ptr(wp2.add(ic + 1), x1);
                                a3 = a3
                                    .scaled_add_ptr(wp3.add(ic), x0)
                                    .scaled_add_ptr(wp3.add(ic + 1), x1);
                            }
                            ic += 2;
                        }
                        if ic < in_c {
                            let x = Vec8::load(&v, v_base + ic * tb + t);
                            unsafe {
                                a0 = a0.scaled_add_ptr(wp0.add(ic), x);
                                a1 = a1.scaled_add_ptr(wp1.add(ic), x);
                                a2 = a2.scaled_add_ptr(wp2.add(ic), x);
                                a3 = a3.scaled_add_ptr(wp3.add(ic), x);
                            }
                        }
                        a0.store(&mut m, m_base + oc * tb + t);
                        a1.store(&mut m, m_base + (oc + 1) * tb + t);
                        a2.store(&mut m, m_base + (oc + 2) * tb + t);
                        a3.store(&mut m, m_base + (oc + 3) * tb + t);
                        t += 8;
                    }
                    while t < block_len {
                        let mut a0 = 0.0f32;
                        let mut a1 = 0.0f32;
                        let mut a2 = 0.0f32;
                        let mut a3 = 0.0f32;
                        for ic in 0..in_c {
                            let x = v[v_base + ic * tb + t];
                            a0 += w0[ic] * x;
                            a1 += w1[ic] * x;
                            a2 += w2[ic] * x;
                            a3 += w3[ic] * x;
                        }
                        m[m_base + oc * tb + t] = a0;
                        m[m_base + (oc + 1) * tb + t] = a1;
                        m[m_base + (oc + 2) * tb + t] = a2;
                        m[m_base + (oc + 3) * tb + t] = a3;
                        t += 1;
                    }
                    oc += 4;
                }
                while oc < out_c {
                    let w = &u[u_base + oc * in_c..u_base + (oc + 1) * in_c];
                    for t in 0..block_len {
                        let mut acc = 0.0f32;
                        for ic in 0..in_c {
                            acc += w[ic] * v[v_base + ic * tb + t];
                        }
                        m[m_base + oc * tb + t] = acc;
                    }
                    oc += 1;
                }
            }
            for oc in 0..out_c {
                let bias = self.bias[oc];
                let out_plane = oc * h * w;
                let m_base_oc = oc * tb;
                for local in 0..block_len {
                    let tile = block_start + local;
                    let ty = tile / tiles_w;
                    let tx = tile % tiles_w;
                    let mb = m_base_oc + local;
                    let mut t = [[0.0f32; 6]; 4];
                    for b in 0..6 {
                        let z0 = m[(0 * 6 + b) * out_c * tb + mb];
                        let z1 = m[(1 * 6 + b) * out_c * tb + mb];
                        let z2 = m[(2 * 6 + b) * out_c * tb + mb];
                        let z3 = m[(3 * 6 + b) * out_c * tb + mb];
                        let z4 = m[(4 * 6 + b) * out_c * tb + mb];
                        let z5 = m[(5 * 6 + b) * out_c * tb + mb];
                        t[0][b] = z0 + z1 + z2 + z3 + z4;
                        t[1][b] = z1 - z2 + 2.0 * z3 - 2.0 * z4;
                        t[2][b] = z1 + z2 + 4.0 * z3 + 4.0 * z4;
                        t[3][b] = z1 - z2 + 8.0 * z3 - 8.0 * z4 + z5;
                    }
                    let y = ty * 4;
                    let x = tx * 4;
                    for r in 0..4 {
                        let z = t[r];
                        let v0 = (z[0] + z[1] + z[2] + z[3] + z[4] + bias) as f32;
                        let v1 = (z[1] - z[2] + 2.0 * z[3] - 2.0 * z[4] + bias) as f32;
                        let v2 = (z[1] + z[2] + 4.0 * z[3] + 4.0 * z[4] + bias) as f32;
                        let v3 = (z[1] - z[2] + 8.0 * z[3] - 8.0 * z[4] + z[5] + bias) as f32;
                        let yy = y + r;
                        if yy < h {
                            let dst = out_plane + yy * w + x;
                            if x < w {
                                output[dst] = v0;
                            }
                            if x + 1 < w {
                                output[dst + 1] = v1;
                            }
                            if x + 2 < w {
                                output[dst + 2] = v2;
                            }
                            if x + 3 < w {
                                output[dst + 3] = v3;
                            }
                        }
                    }
                }
            }
            block_start += block_len;
        }
        output
    }

    fn forward_winograd2(&self, input: &[f32], _channels: usize, h: usize, w: usize) -> Vec<f32> {
        let in_c = self.in_per_group;
        let out_c = self.out_channels();
        let tiles_h = (h + 1) / 2;
        let tiles_w = (w + 1) / 2;
        let tiles = tiles_h * tiles_w;
        let ph = h + 2 + (h & 1);
        let pw = w + 2 + (w & 1);
        let mut padded = vec![0.0f32; in_c * ph * pw];
        for ic in 0..in_c {
            for y in 0..h {
                let src = (ic * h + y) * w;
                let dst = (ic * ph + y + 1) * pw + 1;
                padded[dst..dst + w].copy_from_slice(&input[src..src + w]);
            }
        }
        let mut weight_f32 = vec![0.0f32; self.weight.cols];
        let mut u = vec![0.0f32; 16 * out_c * in_c];
        for oc in 0..out_c {
            self.weight.dequant_row(oc, &mut weight_f32);
            for ic in 0..in_c {
                let g = &weight_f32[ic * 9..ic * 9 + 9];
                let mut t = [[0.0f32; 4]; 3];
                for j in 0..3 {
                    let g0 = g[j * 3];
                    let g1 = g[j * 3 + 1];
                    let g2 = g[j * 3 + 2];
                    t[j][0] = g0;
                    t[j][1] = 0.5 * (g0 + g1 + g2);
                    t[j][2] = 0.5 * (g0 - g1 + g2);
                    t[j][3] = g2;
                }
                let base = oc * in_c + ic;
                let stride = out_c * in_c;
                for b in 0..4 {
                    let r0 = t[0][b];
                    let r1 = t[1][b];
                    let r2 = t[2][b];
                    u[(0 * 4 + b) * stride + base] = r0;
                    u[(1 * 4 + b) * stride + base] = 0.5 * (r0 + r1 + r2);
                    u[(2 * 4 + b) * stride + base] = 0.5 * (r0 - r1 + r2);
                    u[(3 * 4 + b) * stride + base] = r2;
                }
            }
        }
        let mut output = vec![0.0f32; out_c * h * w];
        let tb = 32usize.min(tiles.max(1));
        let mut v = vec![0.0f32; 16 * in_c * tb];
        let mut m = vec![0.0f32; 16 * out_c * tb];
        let mut block_start = 0usize;
        while block_start < tiles {
            let block_len = (tiles - block_start).min(tb);
            for local in 0..block_len {
                let tile = block_start + local;
                let ty = tile / tiles_w;
                let tx = tile % tiles_w;
                let start_y = ty * 2;
                let start_x = tx * 2;
                for ic in 0..in_c {
                    let plane = ic * ph * pw;
                    let mut d = [[0.0f32; 4]; 4];
                    for j in 0..4 {
                        let row = plane + (start_y + j) * pw + start_x;
                        d[j][0] = padded[row];
                        d[j][1] = padded[row + 1];
                        d[j][2] = padded[row + 2];
                        d[j][3] = padded[row + 3];
                    }
                    let mut tmp = [[0.0f32; 4]; 4];
                    for k in 0..4 {
                        tmp[0][k] = d[0][k] - d[2][k];
                        tmp[1][k] = d[1][k] + d[2][k];
                        tmp[2][k] = d[2][k] - d[1][k];
                        tmp[3][k] = d[1][k] - d[3][k];
                    }
                    let v_ic = ic * tb + local;
                    let stride = in_c * tb;
                    for a in 0..4 {
                        let r = tmp[a];
                        v[(a * 4 + 0) * stride + v_ic] = r[0] - r[2];
                        v[(a * 4 + 1) * stride + v_ic] = r[1] + r[2];
                        v[(a * 4 + 2) * stride + v_ic] = r[2] - r[1];
                        v[(a * 4 + 3) * stride + v_ic] = r[1] - r[3];
                    }
                }
            }
            for ab in 0..16 {
                let u_base = ab * out_c * in_c;
                let v_base = ab * in_c * tb;
                let m_base = ab * out_c * tb;
                let mut oc = 0usize;
                while oc + 4 <= out_c {
                    let w0 = &u[u_base + oc * in_c..u_base + (oc + 1) * in_c];
                    let w1 = &u[u_base + (oc + 1) * in_c..u_base + (oc + 2) * in_c];
                    let w2 = &u[u_base + (oc + 2) * in_c..u_base + (oc + 3) * in_c];
                    let w3 = &u[u_base + (oc + 3) * in_c..u_base + (oc + 4) * in_c];
                    let mut t = 0usize;
                    while t + 8 <= block_len {
                        let mut a0 = Vec8::splat(0.0);
                        let mut a1 = Vec8::splat(0.0);
                        let mut a2 = Vec8::splat(0.0);
                        let mut a3 = Vec8::splat(0.0);
                        let wp0 = w0.as_ptr();
                        let wp1 = w1.as_ptr();
                        let wp2 = w2.as_ptr();
                        let wp3 = w3.as_ptr();
                        let mut ic = 0usize;
                        while ic + 2 <= in_c {
                            let x0 = Vec8::load(&v, v_base + ic * tb + t);
                            let x1 = Vec8::load(&v, v_base + (ic + 1) * tb + t);
                            unsafe {
                                a0 = a0
                                    .scaled_add_ptr(wp0.add(ic), x0)
                                    .scaled_add_ptr(wp0.add(ic + 1), x1);
                                a1 = a1
                                    .scaled_add_ptr(wp1.add(ic), x0)
                                    .scaled_add_ptr(wp1.add(ic + 1), x1);
                                a2 = a2
                                    .scaled_add_ptr(wp2.add(ic), x0)
                                    .scaled_add_ptr(wp2.add(ic + 1), x1);
                                a3 = a3
                                    .scaled_add_ptr(wp3.add(ic), x0)
                                    .scaled_add_ptr(wp3.add(ic + 1), x1);
                            }
                            ic += 2;
                        }
                        if ic < in_c {
                            let x = Vec8::load(&v, v_base + ic * tb + t);
                            unsafe {
                                a0 = a0.scaled_add_ptr(wp0.add(ic), x);
                                a1 = a1.scaled_add_ptr(wp1.add(ic), x);
                                a2 = a2.scaled_add_ptr(wp2.add(ic), x);
                                a3 = a3.scaled_add_ptr(wp3.add(ic), x);
                            }
                        }
                        a0.store(&mut m, m_base + oc * tb + t);
                        a1.store(&mut m, m_base + (oc + 1) * tb + t);
                        a2.store(&mut m, m_base + (oc + 2) * tb + t);
                        a3.store(&mut m, m_base + (oc + 3) * tb + t);
                        t += 8;
                    }
                    while t < block_len {
                        let mut a0 = 0.0f32;
                        let mut a1 = 0.0f32;
                        let mut a2 = 0.0f32;
                        let mut a3 = 0.0f32;
                        for ic in 0..in_c {
                            let x = v[v_base + ic * tb + t];
                            a0 += w0[ic] * x;
                            a1 += w1[ic] * x;
                            a2 += w2[ic] * x;
                            a3 += w3[ic] * x;
                        }
                        m[m_base + oc * tb + t] = a0;
                        m[m_base + (oc + 1) * tb + t] = a1;
                        m[m_base + (oc + 2) * tb + t] = a2;
                        m[m_base + (oc + 3) * tb + t] = a3;
                        t += 1;
                    }
                    oc += 4;
                }
                while oc < out_c {
                    let w = &u[u_base + oc * in_c..u_base + (oc + 1) * in_c];
                    for t in 0..block_len {
                        let mut acc = 0.0f32;
                        for ic in 0..in_c {
                            acc += w[ic] * v[v_base + ic * tb + t];
                        }
                        m[m_base + oc * tb + t] = acc;
                    }
                    oc += 1;
                }
            }
            for oc in 0..out_c {
                let bias = self.bias[oc];
                let out_plane = oc * h * w;
                for local in 0..block_len {
                    let tile = block_start + local;
                    let ty = tile / tiles_w;
                    let tx = tile % tiles_w;
                    let mb = oc * tb + local;
                    let mut mm = [[0.0f32; 4]; 4];
                    for a in 0..4 {
                        for b in 0..4 {
                            mm[a][b] = m[(a * 4 + b) * out_c * tb + mb];
                        }
                    }
                    let mut t_out = [[0.0f32; 4]; 2];
                    for b in 0..4 {
                        let c0 = mm[0][b];
                        let c1 = mm[1][b];
                        let c2 = mm[2][b];
                        let c3 = mm[3][b];
                        t_out[0][b] = c0 + c1 + c2;
                        t_out[1][b] = c1 - c2 - c3;
                    }
                    let y00 = t_out[0][0] + t_out[0][1] + t_out[0][2] + bias;
                    let y01 = t_out[0][1] - t_out[0][2] - t_out[0][3] + bias;
                    let y10 = t_out[1][0] + t_out[1][1] + t_out[1][2] + bias;
                    let y11 = t_out[1][1] - t_out[1][2] - t_out[1][3] + bias;
                    let y = ty * 2;
                    let x = tx * 2;
                    if y < h {
                        if x < w {
                            output[out_plane + y * w + x] = y00;
                        }
                        if x + 1 < w {
                            output[out_plane + y * w + x + 1] = y01;
                        }
                    }
                    if y + 1 < h {
                        if x < w {
                            output[out_plane + (y + 1) * w + x] = y10;
                        }
                        if x + 1 < w {
                            output[out_plane + (y + 1) * w + x + 1] = y11;
                        }
                    }
                }
            }
            block_start += block_len;
        }
        output
    }
}

#[inline]
pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let mut i = 0usize;
    let mut acc0 = Vec8::splat(0.0);
    let mut acc1 = Vec8::splat(0.0);
    let mut acc2 = Vec8::splat(0.0);
    let mut acc3 = Vec8::splat(0.0);
    while i + 32 <= n {
        acc0 = acc0.mul_add(Vec8::load(a, i), Vec8::load(b, i));
        acc1 = acc1.mul_add(Vec8::load(a, i + 8), Vec8::load(b, i + 8));
        acc2 = acc2.mul_add(Vec8::load(a, i + 16), Vec8::load(b, i + 16));
        acc3 = acc3.mul_add(Vec8::load(a, i + 24), Vec8::load(b, i + 24));
        i += 32;
    }
    while i + 8 <= n {
        acc0 = acc0.mul_add(Vec8::load(a, i), Vec8::load(b, i));
        i += 8;
    }
    let mut acc = acc0.add(acc1).add(acc2).add(acc3).sum_lanes();
    while i < n {
        acc += a[i] * b[i];
        i += 1;
    }
    acc
}

fn pad_input(
    input: &[f32],
    channels: usize,
    h: usize,
    w: usize,
    pad_h: usize,
    pad_w: usize,
) -> Vec<f32> {
    let ph = h + 2 * pad_h;
    let pw = w + 2 * pad_w;
    let mut out = vec![0.0f32; channels * ph * pw];
    for ch in 0..channels {
        for y in 0..h {
            let src = (ch * h + y) * w;
            let dst = (ch * ph + y + pad_h) * pw + pad_w;
            out[dst..dst + w].copy_from_slice(&input[src..src + w]);
        }
    }
    out
}

#[derive(Clone)]
pub struct LayerNorm {
    pub weight: Vec<f32>,
    pub bias: Vec<f32>,
    pub eps: f32,
}

impl LayerNorm {
    pub fn from_file(file: &ModelFile, prefix: &str, eps: f32) -> Result<Self, String> {
        let weight = file.f32_vec(&format!("{prefix}.weight"))?;
        let bias = file.f32_vec(&format!("{prefix}.bias"))?;
        if weight.len() != bias.len() {
            return Err(format!("{prefix}: layernorm length mismatch"));
        }
        Ok(Self { weight, bias, eps })
    }

    pub fn forward_inplace(&self, x: &mut [f32], tokens: usize) {
        let dim = self.weight.len();
        debug_assert_eq!(x.len(), tokens * dim);
        let inv_dim = 1.0 / dim as f32;
        for t in 0..tokens {
            let row = &mut x[t * dim..(t + 1) * dim];
            let mut acc = Vec8::splat(0.0);
            let mut i = 0usize;
            while i + 8 <= dim {
                acc = acc.add(Vec8::load(row, i));
                i += 8;
            }
            let mut mean = acc.sum_lanes();
            while i < dim {
                mean += row[i];
                i += 1;
            }
            mean *= inv_dim;
            let mean_v = Vec8::splat(mean);
            let mut var_acc = Vec8::splat(0.0);
            i = 0;
            while i + 8 <= dim {
                let d = Vec8::load(row, i).sub(mean_v);
                var_acc = var_acc.mul_add(d, d);
                i += 8;
            }
            let mut var = var_acc.sum_lanes();
            while i < dim {
                let d = row[i] - mean;
                var += d * d;
                i += 1;
            }
            let inv = 1.0 / libm::sqrtf(var * inv_dim + self.eps);
            let inv_v = Vec8::splat(inv);
            i = 0;
            while i + 8 <= dim {
                let d = Vec8::load(row, i).sub(mean_v);
                let w = Vec8::load(&self.weight, i);
                let b = Vec8::load(&self.bias, i);
                d.mul(inv_v).mul(w).add(b).store(row, i);
                i += 8;
            }
            while i < dim {
                row[i] = (row[i] - mean) * inv * self.weight[i] + self.bias[i];
                i += 1;
            }
        }
    }
}

#[inline]
pub fn fast_exp_neg(x: f32) -> f32 {
    if x < -87.0 {
        return 0.0;
    }
    let t = x * 1.4426950408889634;
    let n = libm::floorf(t);
    let f = t - n;
    let p = 1.0
        + f * (0.69314718
            + f * (0.24022651 + f * (0.05550411 + f * (0.00961813 + f * 0.00133336))));
    let bits = ((n as i32 + 127) << 23) as u32;
    p * f32::from_bits(bits)
}

pub fn sigmoid(x: f32) -> f32 {
    if x >= 0.0 {
        let e = fast_exp_neg(-x);
        1.0 / (1.0 + e)
    } else {
        let e = fast_exp_neg(x);
        e / (1.0 + e)
    }
}

pub fn silu_inplace(x: &mut [f32]) {
    for v in x.iter_mut() {
        let x = *v;
        *v = x * sigmoid(x);
    }
}

pub fn relu_inplace(x: &mut [f32]) {
    let zero = Vec8::splat(0.0);
    let mut i = 0usize;
    while i + 8 <= x.len() {
        Vec8::load(x, i).max(zero).store(x, i);
        i += 8;
    }
    while i < x.len() {
        if x[i] < 0.0 {
            x[i] = 0.0;
        }
        i += 1;
    }
}

pub fn gelu_inplace(x: &mut [f32]) {
    for v in x.iter_mut() {
        let x = *v;
        *v = 0.5 * x * (1.0 + erf(x * 0.7071067811865476));
    }
}

fn erf(x: f32) -> f32 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = libm::fabsf(x);
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let y = 1.0
        - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t
            * libm::expf(-x * x);
    sign * y
}

pub fn softmax_row(row: &mut [f32]) {
    let mut max = f32::NEG_INFINITY;
    for v in row.iter() {
        if *v > max {
            max = *v;
        }
    }
    let mut sum = 0.0f32;
    for v in row.iter_mut() {
        *v = fast_exp_neg(*v - max);
        sum += *v;
    }
    let inv = 1.0 / sum;
    for v in row.iter_mut() {
        *v *= inv;
    }
}

pub fn upsample2x_gpu(input_handle: i32, in_c: usize, in_h: usize, in_w: usize) -> Option<i32> {
    #[cfg(target_arch = "wasm32")]
    {
        if input_handle <= 0 || in_c == 0 || in_h == 0 || in_w == 0 {
            return None;
        }
        if unsafe { tl_webgl2_available() } == 0 {
            return None;
        }
        let mut handle = 0i32;
        let ok = unsafe { tl_webgl2_upsample2x(input_handle, in_c, in_h, in_w, &mut handle) };
        if ok == 1 && handle > 0 {
            Some(handle)
        } else {
            None
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (input_handle, in_c, in_h, in_w);
        None
    }
}

pub fn read_pinned_gpu(handle: i32, len: usize) -> Option<Vec<f32>> {
    #[cfg(target_arch = "wasm32")]
    {
        if handle <= 0 || len == 0 {
            return None;
        }
        let mut output = uninit_output(len);
        let ok = unsafe { tl_webgl2_read_pinned(handle, output.as_mut_ptr() as *mut f32) };
        if ok == 1 {
            Some(unsafe { assume_written(output) })
        } else {
            None
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (handle, len);
        None
    }
}

pub fn s2r_closure_gpu(adjacency: &[f32], n: usize) -> Option<Vec<f32>> {
    #[cfg(target_arch = "wasm32")]
    {
        if n == 0 || n % 4 != 0 || adjacency.len() != n * n {
            return None;
        }
        if unsafe { tl_webgl2_available() } == 0 {
            return None;
        }
        let mut output = uninit_output(n * n);
        let ok = unsafe {
            tl_webgl2_s2r_closure(adjacency.as_ptr(), n, output.as_mut_ptr() as *mut f32)
        };
        return if ok == 1 {
            Some(unsafe { assume_written(output) })
        } else {
            None
        };
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (adjacency, n);
        None
    }
}

pub fn matmul(a: &[f32], a_rows: usize, a_cols: usize, b: &[f32], b_cols: usize) -> Vec<f32> {
    debug_assert_eq!(b.len(), a_cols * b_cols);
    let mut out = vec![0.0f32; a_rows * b_cols];
    let mut j = 0usize;
    while j + 8 <= b_cols {
        for i in 0..a_rows {
            let arow = &a[i * a_cols..(i + 1) * a_cols];
            let mut acc = Vec8::splat(0.0);
            for k in 0..a_cols {
                acc = acc.scaled_add(arow[k], Vec8::load(b, k * b_cols + j));
            }
            acc.store(&mut out, i * b_cols + j);
        }
        j += 8;
    }
    while j < b_cols {
        for i in 0..a_rows {
            let arow = &a[i * a_cols..(i + 1) * a_cols];
            let mut acc = 0.0f32;
            for k in 0..a_cols {
                acc += arow[k] * b[k * b_cols + j];
            }
            out[i * b_cols + j] = acc;
        }
        j += 1;
    }
    out
}

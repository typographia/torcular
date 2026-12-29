use crate::simd::Vec8;
use std::collections::HashMap;

pub const DTYPE_INT8: u8 = 1;
pub const DTYPE_Q4: u8 = 2;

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
    data_start: usize,
    dtype: u8,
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
        if dtype != DTYPE_INT8 && dtype != DTYPE_Q4 {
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
        Ok(Self {
            bytes,
            data_start,
            dtype,
            entries,
        })
    }

    pub fn has(&self, name: &str) -> bool {
        self.entries.contains_key(name)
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
        let q4 = self.dtype == DTYPE_Q4;
        let group_size = 32usize;
        let groups = if q4 {
            (cols + group_size - 1) / group_size
        } else {
            1
        };
        let scale_count = rows * groups;
        if scale_bytes.len() != scale_count * 4 {
            return Err(format!("tensor {name} has wrong scale count"));
        }
        let mut scales = Vec::with_capacity(scale_count);
        for chunk in scale_bytes.chunks_exact(4) {
            scales.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
        let expected = if q4 {
            rows * groups * (group_size / 2)
        } else {
            rows * cols
        };
        if data.len() != expected {
            return Err(format!(
                "tensor {name} has {} data bytes, expected {expected}",
                data.len()
            ));
        }
        Ok(QMatrix {
            rows,
            cols,
            data: data.to_vec(),
            scales,
            q4,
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
    q4: bool,
}

impl QMatrix {
    pub fn data_bytes(&self) -> usize {
        self.data.len()
    }

    pub fn dequant_row(&self, row: usize, out: &mut [f32]) {
        let scale = self.scales[row];
        if self.q4 {
            let group_size = 32usize;
            let groups = (self.cols + group_size - 1) / group_size;
            let row_bytes = groups * (group_size / 2);
            let row_start = row * row_bytes;
            for (i, slot) in out.iter_mut().take(self.cols).enumerate() {
                let g = i / group_size;
                let within = i % group_size;
                let byte = self.data[row_start + g * (group_size / 2) + within / 2];
                let nibble = if within % 2 == 0 {
                    byte & 0x0F
                } else {
                    byte >> 4
                };
                let value = if nibble < 8 {
                    nibble as i8
                } else {
                    nibble as i8 - 16
                };
                *slot = f32::from(value) * self.scales[row * groups + g];
            }
        } else {
            let start = row * self.cols;
            let bytes = &self.data[start..start + self.cols];
            for (i, slot) in out.iter_mut().take(self.cols).enumerate() {
                *slot = f32::from(bytes[i] as i8) * scale;
            }
        }
    }

    pub fn row_scale(&self, row: usize) -> f32 {
        let groups = if self.q4 { (self.cols + 31) / 32 } else { 1 };
        self.scales[row * groups]
    }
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

    pub fn in_features(&self) -> usize {
        self.weight.cols
    }

    pub fn forward(&self, input: &[f32], tokens: usize) -> Vec<f32> {
        let rows = self.weight.rows;
        let cols = self.weight.cols;
        debug_assert_eq!(input.len(), tokens * cols);
        let mut output = vec![0.0f32; tokens * rows];
        let mut row = vec![0.0f32; cols];
        for oc in 0..rows {
            self.weight.dequant_row(oc, &mut row);
            let bias = self.bias[oc];
            for t in 0..tokens {
                let x = &input[t * cols..(t + 1) * cols];
                output[t * rows + oc] = bias + dot(x, &row);
            }
        }
        output
    }
}

#[derive(Clone)]
pub struct Conv2d {
    pub weight: QMatrix,
    pub bias: Vec<f32>,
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
        debug_assert_eq!(input.len(), channels * h * w);
        debug_assert_eq!(channels, self.in_channels());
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
    fn forward_1x1(&self, input: &[f32], in_c: usize, h: usize, w: usize) -> Vec<f32> {
        let out_c = self.out_channels();
        let spatial = h * w;
        let mut output = vec![0.0f32; out_c * spatial];
        let mut rows = [
            vec![0.0f32; in_c],
            vec![0.0f32; in_c],
            vec![0.0f32; in_c],
            vec![0.0f32; in_c],
        ];
        let mut oc = 0usize;
        while oc + 4 <= out_c {
            for j in 0..4 {
                self.weight.dequant_row(oc + j, &mut rows[j]);
            }
            let r0 = &rows[0];
            let r1 = &rows[1];
            let r2 = &rows[2];
            let r3 = &rows[3];
            let b0 = self.bias[oc];
            let b1 = self.bias[oc + 1];
            let b2 = self.bias[oc + 2];
            let b3 = self.bias[oc + 3];
            let mut s = 0usize;
            while s + 8 <= spatial {
                let mut a0 = Vec8::splat(b0);
                let mut a1 = Vec8::splat(b1);
                let mut a2 = Vec8::splat(b2);
                let mut a3 = Vec8::splat(b3);
                for ic in 0..in_c {
                    let x = Vec8::load(input, ic * spatial + s);
                    a0 = a0.scaled_add(r0[ic], x);
                    a1 = a1.scaled_add(r1[ic], x);
                    a2 = a2.scaled_add(r2[ic], x);
                    a3 = a3.scaled_add(r3[ic], x);
                }
                a0.store(&mut output, oc * spatial + s);
                a1.store(&mut output, (oc + 1) * spatial + s);
                a2.store(&mut output, (oc + 2) * spatial + s);
                a3.store(&mut output, (oc + 3) * spatial + s);
                s += 8;
            }
            while s < spatial {
                let mut a0 = b0;
                let mut a1 = b1;
                let mut a2 = b2;
                let mut a3 = b3;
                for ic in 0..in_c {
                    let x = input[ic * spatial + s];
                    a0 += r0[ic] * x;
                    a1 += r1[ic] * x;
                    a2 += r2[ic] * x;
                    a3 += r3[ic] * x;
                }
                output[oc * spatial + s] = a0;
                output[(oc + 1) * spatial + s] = a1;
                output[(oc + 2) * spatial + s] = a2;
                output[(oc + 3) * spatial + s] = a3;
                s += 1;
            }
            oc += 4;
        }
        let mut single = vec![0.0f32; in_c];
        while oc < out_c {
            self.weight.dequant_row(oc, &mut single);
            let bias = self.bias[oc];
            let mut s = 0usize;
            while s + 8 <= spatial {
                let mut a = Vec8::splat(bias);
                for ic in 0..in_c {
                    a = a.scaled_add(single[ic], Vec8::load(input, ic * spatial + s));
                }
                a.store(&mut output, oc * spatial + s);
                s += 8;
            }
            while s < spatial {
                let mut a = bias;
                for ic in 0..in_c {
                    a += single[ic] * input[ic * spatial + s];
                }
                output[oc * spatial + s] = a;
                s += 1;
            }
            oc += 1;
        }
        output
    }

    fn forward_winograd(&self, input: &[f32], channels: usize, h: usize, w: usize) -> Vec<f32> {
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
                        for ic in 0..in_c {
                            let x = Vec8::load(&v, v_base + ic * tb + t);
                            a0 = a0.scaled_add(w0[ic], x);
                            a1 = a1.scaled_add(w1[ic], x);
                            a2 = a2.scaled_add(w2[ic], x);
                            a3 = a3.scaled_add(w3[ic], x);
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
        for t in 0..tokens {
            let row = &mut x[t * dim..(t + 1) * dim];
            let mut mean = 0.0f32;
            for v in row.iter() {
                mean += *v;
            }
            mean /= dim as f32;
            let mut var = 0.0f32;
            for v in row.iter() {
                let d = *v - mean;
                var += d * d;
            }
            let inv = 1.0 / libm::sqrtf(var / dim as f32 + self.eps);
            for i in 0..dim {
                row[i] = (row[i] - mean) * inv * self.weight[i] + self.bias[i];
            }
        }
    }
}

pub fn sigmoid(x: f32) -> f32 {
    if x >= 0.0 {
        1.0 / (1.0 + libm::expf(-x))
    } else {
        let e = libm::expf(x);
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
    for v in x.iter_mut() {
        if *v < 0.0 {
            *v = 0.0;
        }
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
        *v = libm::expf(*v - max);
        sum += *v;
    }
    let inv = 1.0 / sum;
    for v in row.iter_mut() {
        *v *= inv;
    }
}

pub fn matmul(a: &[f32], a_rows: usize, a_cols: usize, b: &[f32], b_cols: usize) -> Vec<f32> {
    debug_assert_eq!(b.len(), a_cols * b_cols);
    let mut out = vec![0.0f32; a_rows * b_cols];
    for i in 0..a_rows {
        for j in 0..b_cols {
            let mut acc = 0.0f32;
            for k in 0..a_cols {
                acc += a[i * a_cols + k] * b[k * b_cols + j];
            }
            out[i * b_cols + j] = acc;
        }
    }
    out
}

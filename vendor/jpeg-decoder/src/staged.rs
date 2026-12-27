//! Row-band staged decode helpers added for Torcular.
//!
//! The upstream decoder always materialises the full output image.  This
//! module adds an additive callback API that emits horizontal bands of the
//! output as MCU-row strips are finished, keeping only a small rolling window
//! of component rows in memory.  The pixel maths is shared with the normal
//! decode path (`dequantize_and_idct_block`, `Upsampler`, the same colour
//! conversion functions), so staged output is byte-exact against `decode()`.

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use crate::decoder::{choose_color_convert_func, CancelCallback, ColorTransform};
use crate::error::{Error, Result};
use crate::idct::dequantize_and_idct_block;
use crate::parser::{Component, Dimensions, FrameInfo};
use crate::upsampler::Upsampler;
use crate::worker::{RowData, Worker};

/// One horizontal band emitted by [`crate::Decoder::decode_with_bands`].
///
/// `data` is only valid for the duration of the callback; copy it if the
/// band must outlive the call.  Rows are interleaved in the same pixel format
/// as [`crate::Decoder::info`] (`L8`, `RGB24` or `CMYK32`) and the transform
/// has already been applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band<'a> {
    /// Top row of the band in output pixels, zero based.
    pub y: u32,
    /// Full output width in pixels.
    pub width: u32,
    /// Number of rows in this band.  At most the `band_rows` requested from
    /// `decode_with_bands`, except that the final band may be shorter.
    pub height: u32,
    /// Interleaved pixel bytes, `width * height * bytes_per_pixel` long.
    pub data: &'a [u8],
}

pub(crate) fn cancel_requested(callback: &Option<CancelCallback>) -> bool {
    callback.as_ref().is_some_and(|check| check())
}

struct Strip {
    data: Vec<u8>,
    base_row: usize,
    rows: usize,
}

struct BandEmitter<'a> {
    components: Vec<Component>,
    output_size: Dimensions,
    color_convert: Option<fn(&[Vec<u8>], &mut [u8])>,
    upsampler: Option<Upsampler>,
    band_rows: usize,
    sink: &'a mut dyn for<'b> FnMut(Band<'b>) -> bool,
    cancel: Option<CancelCallback>,
    incoming: Vec<Option<Strip>>,
    last: Vec<Option<Strip>>,
    lookbehind: Vec<Option<Vec<u8>>>,
    next_round: usize,
    finished: bool,
}

impl<'a> BandEmitter<'a> {
    fn new(
        components: Vec<Component>,
        output_size: Dimensions,
        color_transform: ColorTransform,
        band_rows: u16,
        sink: &'a mut dyn for<'b> FnMut(Band<'b>) -> bool,
        cancel: Option<CancelCallback>,
    ) -> Result<Self> {
        let count = components.len();
        let (color_convert, upsampler) = if count == 1 {
            (None, None)
        } else {
            (
                Some(choose_color_convert_func(count, color_transform)?),
                Some(Upsampler::new(
                    &components,
                    output_size.width,
                    output_size.height,
                )?),
            )
        };
        Ok(Self {
            components,
            output_size,
            color_convert,
            upsampler,
            band_rows: usize::from(band_rows.max(1)),
            sink,
            cancel,
            incoming: (0..count).map(|_| None).collect(),
            last: (0..count).map(|_| None).collect(),
            lookbehind: (0..count).map(|_| None).collect(),
            next_round: 0,
            finished: false,
        })
    }

    fn check_cancel(&self) -> Result<()> {
        if cancel_requested(&self.cancel) {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }

    fn push_strip(&mut self, component_index: usize, data: Vec<u8>) -> Result<()> {
        let component = self
            .components
            .get(component_index)
            .ok_or_else(|| Error::Format("staged component index out of range".to_owned()))?;
        let rows = component.vertical_sampling_factor as usize * component.dct_scale;
        let line_stride = component.block_size.width as usize * component.dct_scale;
        if data.len() != rows * line_stride {
            return Err(Error::Format(
                "staged coefficient strip has unexpected size".to_owned(),
            ));
        }
        if self.incoming[component_index].is_some() {
            return Err(Error::Format(
                "duplicate staged strip for one MCU row".to_owned(),
            ));
        }
        let base_row = self.next_round * rows;
        self.incoming[component_index] = Some(Strip {
            data,
            base_row,
            rows,
        });
        if self.incoming.iter().all(Option::is_some) {
            self.complete_round()?;
        }
        Ok(())
    }

    fn complete_round(&mut self) -> Result<()> {
        let incoming: Vec<Strip> = self
            .incoming
            .iter_mut()
            .map(|slot| {
                slot.take()
                    .ok_or_else(|| Error::Format("incomplete staged MCU row".to_owned()))
            })
            .collect::<Result<_>>()?;
        if self.last.iter().all(Option::is_some) {
            let previous: Vec<Strip> = self
                .last
                .iter_mut()
                .map(|slot| {
                    slot.take()
                        .ok_or_else(|| Error::Format("incomplete staged strip".to_owned()))
                })
                .collect::<Result<_>>()?;
            let region_round = self.next_round.saturating_sub(1);
            self.emit_region(region_round, &previous, Some(&incoming))?;
            for (index, strip) in previous.iter().enumerate() {
                let line_stride = strip.data.len() / strip.rows;
                let start = strip.data.len() - line_stride;
                self.lookbehind[index] = Some(strip.data[start..].to_vec());
            }
            for (index, strip) in incoming.into_iter().enumerate() {
                self.last[index] = Some(strip);
            }
        } else {
            for (index, strip) in incoming.into_iter().enumerate() {
                self.last[index] = Some(strip);
            }
        }
        self.next_round += 1;
        Ok(())
    }

    fn emit_region(
        &mut self,
        region_round: usize,
        strips: &[Strip],
        next: Option<&[Strip]>,
    ) -> Result<()> {
        let count = self.components.len();
        if strips.len() != count || next.is_some_and(|next| next.len() != count) {
            return Err(Error::Format(
                "staged component strip count mismatch".to_owned(),
            ));
        }
        let mut band_data = Vec::with_capacity(count);
        let mut base_rows = Vec::with_capacity(count);
        for (index, strip) in strips.iter().enumerate() {
            let component = &self.components[index];
            let line_stride = component.block_size.width as usize * component.dct_scale;
            let lookbehind = self.lookbehind[index].as_deref();
            let has_lookbehind = strip.base_row > 0 && lookbehind.is_some();
            let base_row = if has_lookbehind {
                strip.base_row - 1
            } else {
                strip.base_row
            };
            let mut data = Vec::with_capacity(line_stride * (strip.rows + 2));
            if has_lookbehind {
                data.extend_from_slice(lookbehind.unwrap());
            }
            data.extend_from_slice(&strip.data);
            if let Some(next) = next {
                data.extend_from_slice(&next[index].data[..line_stride]);
            }
            band_data.push(data);
            base_rows.push(base_row);
        }

        let dct_scale = self.components[0].dct_scale;
        let vertical_sampling = self
            .components
            .iter()
            .map(|component| component.vertical_sampling_factor as usize)
            .max()
            .ok_or_else(|| Error::Format("staged image has no components".to_owned()))?;
        let region_height = vertical_sampling * dct_scale;
        let y0 = region_round * region_height;
        let output_height = self.output_size.height as usize;
        if y0 >= output_height {
            return Ok(());
        }
        let y1 = ((region_round + 1) * region_height).min(output_height);
        let output_width = self.output_size.width as usize;
        let line_size = if count == 1 {
            output_width
        } else {
            output_width * count
        };
        let mut region = vec![0u8; (y1 - y0) * line_size];

        if count == 1 {
            let stride = self.components[0].block_size.width as usize * dct_scale;
            for y in y0..y1 {
                let local = y.checked_sub(base_rows[0]).ok_or_else(|| {
                    Error::Format("staged row precedes component band".to_owned())
                })?;
                let start = local * stride;
                let end = start + output_width;
                if end > band_data[0].len() {
                    return Err(Error::Format(
                        "staged component row is outside the band".to_owned(),
                    ));
                }
                let destination = &mut region[(y - y0) * line_size..][..output_width];
                destination.copy_from_slice(&band_data[0][start..end]);
            }
        } else {
            let upsampler = self
                .upsampler
                .as_ref()
                .ok_or_else(|| Error::Format("staged upsampler missing".to_owned()))?;
            let convert = self
                .color_convert
                .ok_or_else(|| Error::Format("staged colour conversion missing".to_owned()))?;
            for y in y0..y1 {
                let destination = &mut region[(y - y0) * line_size..][..line_size];
                upsampler.upsample_and_interleave_row_band(
                    &band_data,
                    &base_rows,
                    y,
                    output_width,
                    destination,
                    convert,
                );
            }
        }

        let width = u32::from(self.output_size.width);
        let mut offset = 0usize;
        let band_rows = self.band_rows.max(1);
        while offset < y1 - y0 {
            self.check_cancel()?;
            let rows = band_rows.min((y1 - y0) - offset);
            let band = Band {
                y: (y0 + offset) as u32,
                width,
                height: rows as u32,
                data: &region[offset * line_size..(offset + rows) * line_size],
            };
            if !(self.sink)(band) {
                return Err(Error::Cancelled);
            }
            offset += rows;
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<()> {
        if self.finished {
            return Ok(());
        }
        self.finished = true;
        if self.last.iter().all(Option::is_some) {
            let previous: Vec<Strip> = self
                .last
                .iter_mut()
                .map(|slot| {
                    slot.take()
                        .ok_or_else(|| Error::Format("incomplete staged strip".to_owned()))
                })
                .collect::<Result<_>>()?;
            let region_round = self.next_round.saturating_sub(1);
            self.emit_region(region_round, &previous, None)?;
        }
        Ok(())
    }
}

/// Worker that accepts rows and discards them; used when the staged decoder
/// already stored all coefficients and renders bands after EOI.
pub(crate) struct NullWorker;

impl Worker for NullWorker {
    fn start(&mut self, _row_data: RowData) -> Result<()> {
        Ok(())
    }

    fn append_row(&mut self, _row: (usize, Vec<i16>)) -> Result<()> {
        Ok(())
    }

    fn get_result(&mut self, _index: usize) -> Result<Vec<u8>> {
        Ok(Vec::new())
    }
}

/// Builds one MCU-row strip of component samples from its block coefficients.
pub(crate) fn idct_coefficients_strip(
    component: &Component,
    quantization_table: &[u16; 64],
    coefficients: &[i16],
    cancel: &Option<CancelCallback>,
) -> Result<Vec<u8>> {
    if cancel_requested(cancel) {
        return Err(Error::Cancelled);
    }
    let dct_scale = component.dct_scale;
    let block_width = component.block_size.width as usize;
    let block_rows = component.vertical_sampling_factor as usize;
    let block_count = block_width * block_rows;
    if coefficients.len() != block_count * 64 {
        return Err(Error::Format(
            "staged coefficient row has unexpected length".to_owned(),
        ));
    }
    let line_stride = block_width * dct_scale;
    let rows = block_rows * dct_scale;
    let mut data = vec![0u8; line_stride * rows];
    let mut cancel_counter = 64u32;
    for block in 0..block_count {
        if cancel.is_some() {
            cancel_counter -= 1;
            if cancel_counter == 0 {
                if cancel_requested(cancel) {
                    return Err(Error::Cancelled);
                }
                cancel_counter = 64;
            }
        }
        let x = (block % block_width) * dct_scale;
        let y = (block / block_width) * dct_scale;
        let block_coefficients: &[i16; 64] = coefficients[block * 64..(block + 1) * 64]
            .try_into()
            .map_err(|_| Error::Format("invalid coefficient block".to_owned()))?;
        let output = &mut data[y * line_stride + x..];
        dequantize_and_idct_block(
            dct_scale,
            block_coefficients,
            quantization_table,
            line_stride,
            output,
        );
    }
    Ok(data)
}

/// Worker used by `Decoder::decode_with_bands` for single-scan sequential
/// JPEGs: every appended MCU row is IDCT'd into strips and immediately folded
/// into the rolling band emitter.
pub(crate) struct StagedSequentialWorker<'a> {
    emitter: BandEmitter<'a>,
    local_to_frame: Vec<usize>,
    quantization_tables: Vec<Option<Arc<[u16; 64]>>>,
    finished: bool,
}

impl<'a> StagedSequentialWorker<'a> {
    pub(crate) fn new(
        frame: &FrameInfo,
        color_transform: ColorTransform,
        component_indices: &[usize],
        band_rows: u16,
        sink: &'a mut dyn for<'b> FnMut(Band<'b>) -> bool,
        cancel: Option<CancelCallback>,
    ) -> Result<Self> {
        let emitter = BandEmitter::new(
            frame.components.clone(),
            frame.output_size,
            color_transform,
            band_rows,
            sink,
            cancel,
        )?;
        Ok(Self {
            emitter,
            local_to_frame: component_indices.to_vec(),
            quantization_tables: (0..component_indices.len()).map(|_| None).collect(),
            finished: false,
        })
    }
}

impl Worker for StagedSequentialWorker<'_> {
    fn start(&mut self, row_data: RowData) -> Result<()> {
        let local = row_data.index;
        let frame_index = *self
            .local_to_frame
            .get(local)
            .ok_or_else(|| Error::Format("staged component index out of range".to_owned()))?;
        let expected = self
            .emitter
            .components
            .get(frame_index)
            .ok_or_else(|| Error::Format("staged component mapping out of range".to_owned()))?;
        if expected.identifier != row_data.component.identifier {
            return Err(Error::Format(
                "staged component mapping does not match frame".to_owned(),
            ));
        }
        let slot = self
            .quantization_tables
            .get_mut(local)
            .ok_or_else(|| Error::Format("staged component index out of range".to_owned()))?;
        *slot = Some(row_data.quantization_table);
        Ok(())
    }

    fn append_row(&mut self, (local, coefficients): (usize, Vec<i16>)) -> Result<()> {
        self.emitter.check_cancel()?;
        let frame_index = *self
            .local_to_frame
            .get(local)
            .ok_or_else(|| Error::Format("staged component index out of range".to_owned()))?;
        let quantization_table = self
            .quantization_tables
            .get(local)
            .and_then(Option::as_ref)
            .ok_or_else(|| Error::Format("staged worker started without a table".to_owned()))?
            .clone();
        let component = self
            .emitter
            .components
            .get(frame_index)
            .cloned()
            .ok_or_else(|| Error::Format("staged component mapping out of range".to_owned()))?;
        let cancel = self.emitter.cancel.clone();
        let strip =
            idct_coefficients_strip(&component, &quantization_table, &coefficients, &cancel)?;
        self.emitter.push_strip(frame_index, strip)
    }

    fn get_result(&mut self, _index: usize) -> Result<Vec<u8>> {
        if !self.finished {
            self.emitter.finish()?;
            self.finished = true;
        }
        Ok(Vec::new())
    }
}

/// IDCTs one completed component's coefficient plane into its u8 sample
/// plane (rows in MCU-row order, width `block_size.width * dct_scale`).
pub(crate) fn render_component_samples(
    component: &Component,
    quantization_table: &[u16; 64],
    coefficients: &[i16],
    cancel: &Option<CancelCallback>,
) -> Result<Vec<u8>> {
    let block_width = component.block_size.width as usize;
    let block_rows_per_round = component.vertical_sampling_factor as usize;
    let block_rows = component.block_size.height as usize;
    if block_rows_per_round == 0 || block_rows % block_rows_per_round != 0 {
        return Err(Error::Format(
            "component block height does not match sampling factor".to_owned(),
        ));
    }
    let rounds = block_rows / block_rows_per_round;
    let coefficients_per_round = block_rows_per_round * block_width * 64;
    if coefficients.len() != rounds * coefficients_per_round {
        return Err(Error::Format(
            "component coefficient plane has unexpected length".to_owned(),
        ));
    }
    let line_stride = block_width * component.dct_scale;
    let rows_per_round = block_rows_per_round * component.dct_scale;
    let mut plane = Vec::with_capacity(rounds * rows_per_round * line_stride);
    for round in 0..rounds {
        let start = round * coefficients_per_round;
        let end = start + coefficients_per_round;
        let strip = idct_coefficients_strip(
            component,
            quantization_table,
            &coefficients[start..end],
            cancel,
        )?;
        plane.extend_from_slice(&strip);
    }
    Ok(plane)
}

/// Emits horizontal bands from one completed u8 sample plane per component.
pub(crate) fn render_bands_from_samples(
    frame: &FrameInfo,
    samples: &[Vec<u8>],
    color_transform: ColorTransform,
    band_rows: u16,
    sink: &mut dyn for<'b> FnMut(Band<'b>) -> bool,
    cancel: Option<CancelCallback>,
) -> Result<()> {
    if samples.len() < frame.components.len() {
        return Err(Error::Format(
            "not all components have samples".to_owned(),
        ));
    }
    let mut emitter = BandEmitter::new(
        frame.components.clone(),
        frame.output_size,
        color_transform,
        band_rows,
        sink,
        cancel.clone(),
    )?;
    for round in 0..frame.mcu_size.height as usize {
        if cancel_requested(&cancel) {
            return Err(Error::Cancelled);
        }
        for (index, component) in frame.components.iter().enumerate() {
            let rows = component.vertical_sampling_factor as usize * component.dct_scale;
            let line_stride = component.block_size.width as usize * component.dct_scale;
            let start = round * rows * line_stride;
            let end = start + rows * line_stride;
            let strip = samples[index]
                .get(start..end)
                .ok_or_else(|| Error::Format("staged component sample row out of range".to_owned()))?;
            emitter.push_strip(index, strip.to_vec())?;
        }
    }
    emitter.finish()
}

/// Decodes an already-parsed frame from its stored coefficient arrays in
/// horizontal bands.  Used for progressive JPEGs and multi-scan sequential
/// JPEGs, where the full coefficient store is unavoidable until EOI.
pub(crate) fn render_bands_from_coefficients(
    frame: &FrameInfo,
    coefficients: &[Vec<i16>],
    quantization_tables: &[Option<Arc<[u16; 64]>>; 4],
    color_transform: ColorTransform,
    band_rows: u16,
    sink: &mut dyn for<'b> FnMut(Band<'b>) -> bool,
    cancel: Option<CancelCallback>,
) -> Result<()> {
    if coefficients.len() < frame.components.len() {
        return Err(Error::Format(
            "not all components have coefficients".to_owned(),
        ));
    }
    let mut emitter = BandEmitter::new(
        frame.components.clone(),
        frame.output_size,
        color_transform,
        band_rows,
        sink,
        cancel.clone(),
    )?;
    for round in 0..frame.mcu_size.height as usize {
        if cancel_requested(&cancel) {
            return Err(Error::Cancelled);
        }
        for (index, component) in frame.components.iter().enumerate() {
            let quantization_table = quantization_tables
                .get(component.quantization_table_index)
                .and_then(Option::as_ref)
                .ok_or_else(|| Error::Format("use of unset quantization table".to_owned()))?;
            let block_width = component.block_size.width as usize;
            let block_rows = component.vertical_sampling_factor as usize;
            let start = round * block_rows * block_width * 64;
            let end = start + block_rows * block_width * 64;
            let strip_coefficients = coefficients[index]
                .get(start..end)
                .ok_or_else(|| Error::Format("staged coefficient row out of range".to_owned()))?;
            let strip = idct_coefficients_strip(
                component,
                quantization_table,
                strip_coefficients,
                &cancel,
            )?;
            emitter.push_strip(index, strip)?;
        }
    }
    emitter.finish()
}

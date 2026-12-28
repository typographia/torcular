use std::fmt;

use crate::Envelope;

/// Frame header magic; bump the last byte on an incompatible layout change.
pub const FRAME_MAGIC: [u8; 4] = *b"TPL1";

/// `magic | u32 envelope length | u32 blob length`, little endian.
pub const HEADER_BYTES: usize = 12;

/// Refuse frames that cannot be a page raster or a plausible result.
pub const MAX_FRAME_BYTES: usize = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    Encode(String),
    Decode(String),
    BadMagic,
    Truncated,
    TooLarge,
    TrailingBytes,
}

impl fmt::Display for FrameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Encode(message) => write!(formatter, "encode frame: {message}"),
            Self::Decode(message) => write!(formatter, "decode frame: {message}"),
            Self::BadMagic => formatter.write_str("bad frame magic"),
            Self::Truncated => formatter.write_str("truncated frame"),
            Self::TooLarge => formatter.write_str("frame exceeds the size limit"),
            Self::TrailingBytes => formatter.write_str("trailing bytes after frame"),
        }
    }
}

impl std::error::Error for FrameError {}

/// Encodes one envelope plus its binary side buffer.
///
/// The envelope is MessagePack with named keys.  The blob is opaque to this
/// crate; [`crate::BlobRef`] offsets index into it.
pub fn encode_frame(envelope: &Envelope, blob: &[u8]) -> Result<Vec<u8>, FrameError> {
    let envelope =
        rmp_serde::to_vec_named(envelope).map_err(|error| FrameError::Encode(error.to_string()))?;
    let envelope_len = u32::try_from(envelope.len()).map_err(|_| FrameError::TooLarge)?;
    let blob_len = u32::try_from(blob.len()).map_err(|_| FrameError::TooLarge)?;
    let total = HEADER_BYTES
        .checked_add(envelope.len())
        .and_then(|value| value.checked_add(blob.len()))
        .ok_or(FrameError::TooLarge)?;
    if total > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge);
    }
    let mut frame = Vec::with_capacity(total);
    frame.extend_from_slice(&FRAME_MAGIC);
    frame.extend_from_slice(&envelope_len.to_le_bytes());
    frame.extend_from_slice(&blob_len.to_le_bytes());
    frame.extend_from_slice(&envelope);
    frame.extend_from_slice(blob);
    Ok(frame)
}

/// Splits a frame into its envelope and binary side buffer.
pub fn decode_frame(frame: &[u8]) -> Result<(Envelope, Vec<u8>), FrameError> {
    if frame.len() < HEADER_BYTES {
        return Err(FrameError::Truncated);
    }
    if frame[..4] != FRAME_MAGIC {
        return Err(FrameError::BadMagic);
    }
    let envelope_len = u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]) as usize;
    let blob_len = u32::from_le_bytes([frame[8], frame[9], frame[10], frame[11]]) as usize;
    let expected = HEADER_BYTES
        .checked_add(envelope_len)
        .and_then(|value| value.checked_add(blob_len))
        .ok_or(FrameError::TooLarge)?;
    if expected > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge);
    }
    if frame.len() < expected {
        return Err(FrameError::Truncated);
    }
    if frame.len() > expected {
        return Err(FrameError::TrailingBytes);
    }
    let envelope = rmp_serde::from_slice(&frame[HEADER_BYTES..HEADER_BYTES + envelope_len])
        .map_err(|error| FrameError::Decode(error.to_string()))?;
    let blob = frame[HEADER_BYTES + envelope_len..].to_vec();
    Ok((envelope, blob))
}

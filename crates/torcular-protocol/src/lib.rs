//! Wire contract between the PDF side and a pluggable page-analysis
//! capability.
//!
//! The Rust types are the single source of truth: `serde` defines the
//! encoding and `ts-rs` derives the TypeScript view.  MessagePack is the wire
//! format; JSON stays available for fixtures, CLI debugging and the existing
//! `translate-dual --analysis` contract.
//!
//! Coordinates in [`PageRaster`] describe the raster; every box in
//! [`AnalyzeResult`] is in raster pixels (top-left origin).  Mapping to PDF
//! points is the host's job, using [`PageGeometry::to_user`].
//!
//! Regenerating the TypeScript view: `cargo test -p torcular-protocol` writes
//! `crates/torcular-web/sdk/contracts/*.ts` from the `#[ts(export_to)]`
//! attributes.  CI must follow it with `git diff --exit-code`, so a change to
//! a Rust type that is not reflected in the checked-in TypeScript fails the
//! build instead of drifting.

mod frame;
mod types;

pub use frame::{decode_frame, encode_frame, FrameError, FRAME_MAGIC, MAX_FRAME_BYTES};
pub use types::*;

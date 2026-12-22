//! Experimental harness/re-export for the Type 4 PostScript -> WebAssembly
//! emitter now owned by `torcular-content` behind its `ps-jit` feature.
//!
//! The compiler source lives in `torcular-content/src/ps_jit.rs` so the
//! renderer and the web adapter do not need a separate crate dependency; this
//! package remains the standalone test/benchmark harness.
pub use torcular_content::ps_jit::*;

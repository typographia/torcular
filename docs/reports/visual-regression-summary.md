# Random visual regression summary (2026-12-22)

Tool: `tools/random-visual-regression.py` (random PDF/page from host
libraries, Torcular vs pdfium at 96 dpi; mismatch evidence includes
`pdfium-gold.png`, `torcular.png`, amplified `diff.png`, and MuPDF/pdf.js
opinions).

| batch | samples | pages | mismatches | disposition |
|---|---:|---:|---:|---|
| `visual-random-20261222a` | 16 | 16 | 2 | Both fixed: `复杂` p19 and `The NURBS Book` p5 were JBIG2 `/ImageMask` polarity bugs (now max diff 1 vs pdfium) |
| `visual-random-20261222b` | 24 | 24 | 3 | 2 small Typst test fixtures (reference font/AA floor; MuPDF closer to pdfium but all engines differ), 1 `Ask 2022.07~08` p36 CMYK photo (all 3 engines differ; reference JPEG/color floor) |
| `visual-books-20261222` | 32 | 32 | 2 | `《论语.汉法对照》` p174 fixed by device-edge snap (now exact); `Ask` p35 CMYK photo reference-level |
| `visual-books-20261222c` | 20 | 20 | 1 | `Tuttle Chinese...` p346 photo/CMYK reference-level (all engines differ) |
| `visual-downloads-20261222` | 24 | 24 | 5 | All reference-level math/CJK/formula pages where MuPDF/pdfium differ by a similar or larger floor; no drawing bug reproduced |
| total | 116 | 116 | 13 (3 fixed, 10 reference-level) | 2 real bug classes fixed (JBIG2 mask polarity on 2 pages, tile image outer-rect snap on 1 page); 10 remaining mismatches are reference-level (MuPDF/pdf.js differ from pdfium by the same photo/JPEG/AA floor) and archived with gold screenshots |

Fixed regression tests added in `crates/torcular-render/src/cpu/tests.rs`:
`jbig2_image_mask_uses_mask_polarity_and_decode` and
`tile_render_keeps_one_to_one_page_image_unresampled`.

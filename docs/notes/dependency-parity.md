# Dependency parity audit: AA, hinting and font substitution

> 2026-11-27, branch deps/parity-audit.  Question: are the remaining raster
> differences caused by inconsistent lower-level dependencies, and should we
> fork a library under coreseekdev?

## Short answer

No new fork is justified by the current evidence.  Font substitution and
hinting are no longer the residual; every page that still differs from live
pdfium is either (a) our output matches the checked-in golden and the live
oracle disagrees, (b) a registered pdfium gap, or (c) another registered
reference-rasterisation difference.  No page above 0.005 is left unexplained,
and none is attributed to a tiny-skia kernel.  tiny-skia already has a
coreseekdev fork; that is where any renderer-library change belongs, but the
fork currently has no justified change.  Bundling FreeType 2.14.3 made every
tested page worse than the system FreeType 2.14.2, so freetype-sys should not
be forked to chase the version string.

## Existing forks and version matrix

| crate | source | version | notes |
|---|---|---|---|
| tiny-skia | path ../tiny-skia, coreseekdev/tiny-skia | 0.12.0 | blend low-side clip, 8x8 ordered dither, PadX1 stops, upstream 0.12 |
| hayro-jbig2 / hayro-jpeg2000 | path ../hayro, coreseekdev/hayro | 0.4 / 0.5 | torcular-patches branch (jbig2/jpx parity) |
| lopdf | vendor/lopdf, coreseekdev/lopdf | 0.45.0 | stream fence recovery, lenient parsing |
| skrifa | crates.io | 0.45.1 | latest 0.50.0 |
| stet-fonts | crates.io | 0.8.4 | latest 0.11.0 |
| freetype-sys | crates.io | 0.23.0 | links system FreeType 2.14.2 |
| jpeg-decoder / png | crates.io | 0.3.2 / 0.18 | no patch |

There is no skrifa, stet-fonts or freetype-sys fork under coreseekdev.  The
three existing renderer forks are the ones the tree already uses.

## FreeType version experiment (no fork)

System header: FreeType 2.14.2.  freetype-sys bundled: 2.13.2.  pdfium's
README records 2.14.3.  A local freetype-sys branch was built with the
FreeType 2.14.3 source and linked with the bundled feature, then compared to
the system-linked build at the golden resolution:

| page | system 2.14.2 vs live pdfium | bundled 2.14.3 vs live pdfium |
|---|---|---|
| example_017 | 0.00123 | 0.00356 |
| example_027 | 0.00130 | 0.00176 |
| example_050 | 0.00122 | 0.00156 |
| 3bigpreview | 0.00743 | 0.00860 |
| ch_1 | 0.00093 | 0.00093 |

The 2.14.3 build is worse on every changed page; the system 2.14.2 is closer.
The experiment was reverted.  Do not fork freetype-sys to pin 2.14.3.  A
future FreeType fork would need pdfium's exact source plus its custom
ftoption.h, not just a version number.

## Residual triangulation: us / golden / live pdfium

The raster gate passes 829/829 against golden-or-live (808 pass, 21
golden-only, 0 fail).  This tool renders us and live pdfium next to the
checked-in golden on the same pages; MAE values below are at the golden's DPI.

| page | us-golden | live-golden | us-live | reading |
|---|---|---|---|---|
| gradient_many_stops | 0.00061 | 0.36089 | 0.36067 | our output matches golden; the live pdfium dump disagrees with its own golden |
| bug_743 | 0.02392 | 0.00000 | 0.02392 | registered Type3 + pattern gap; we follow the spec, pdfium does not paint it |
| 1m_diff_lsjdf | 0.01049 | 0.00103 | 0.01054 | registered divergence: corrupt-file recovery, not raster AA.  The file defines object 8 twice; pdfium keeps the first body (`lsjdf`), we and pdf.js keep the later `XXXX` (`tools/known-differences.toml`) |
| 3_interpolate_image | 0.00914 | 0.00105 | 0.00809 | registered reference-rasterisation gap: pdfium and MuPDF ignore `/CalRGB` on image samples, we convert like the spec, pdf.js, Poppler and Ghostscript.  The DeviceRGB image on the same page matches live to 0.0001, so resampling is aligned (`tools/known-differences.toml`) |
| 3bigpreview | 0.00745 | 0.00064 | 0.00743 | registered reference-rasterisation: pdfium rounds the fractional tile step (spec asks for multiples of `/XStep`), plus the substitute CJK face (`tools/known-differences.toml`) |
| xfermodes2 | 0.00210 | 0.00676 | 0.00586 | golden and live pdfium disagree; our output is closer to golden |
| TCPDF example_063 | 0.08145 | 0.08174 | 0.00497 | stale golden; our output is within 0.005 of live pdfium (AA) |
| TCPDF example_048 | 0.04378 | 0.04314 | 0.00468 | same: golden stale, us-live small |

Only six pages are above 0.005 against live pdfium, and all six are registered
reference disagreements or gaps: `gradient_many_stops`, `bug_743`,
`1m_diff_lsjdf`, `3_interpolate_image`, `3bigpreview` and `xfermodes2`.  No
renderer residual above the gate threshold is left; in particular no page
isolates path AA.  ch_1 now measures 0.00093 against live pdfium;
example_027/050 are 0.0012-0.0013.  The older notes claiming 0.0968 for ch_1
and 0.02 for the TCPDF examples were measured against the stale goldens.

## What this means for forks

- **freetype-sys / skrifa / stet-fonts**: no concrete defect is implicated.
  FreeType 2.14.3 regressed; skrifa and stet version lag has no matching
  failing page.  Do not fork or upgrade them without a fixture that isolates
  the bug.
- **tiny-skia**: no residual above the gate threshold is attributed to it any
  more.  The page that used to stand for path AA (`1m_diff_lsjdf`) is a
  corrupt-file recovery divergence, the image page (`3_interpolate_image`) is
  a CalRGB policy gap, and `3bigpreview` is a registered
  reference-rasterisation entry.  Its unused analytic path (`scan::exact_aa`)
  was measured and rejected; see the next section.
- **gradient_many_stops**: not a library issue.  Our output matches the
  checked-in golden; live pdfium-dump is the outlier (likely a pdfium/harness
  gradient difference).  Leave the gate's golden verdict intact.
- **bug_743**: registered pdfium gap; per AGENTS.md the spec wins, so do not
  copy pdfium's no-paint behavior.

## Analytic AA (`exact_aa`) A/B: no-go

The fork carries an unused analytic-coverage path: `scan::exact_aa` and
`Pixmap::fill_path_exact_aa` (added with the dither commit, never called).
It was wired to every glyph that reaches the vector-path arm
(`DrawOp::Path { glyph: Some, .. }`) and measured against the current 4x4
supersampling, at each page's golden DPI:

| page | baseline us-live | exact_aa us-live | ink px (baseline / exact) |
|---|---|---|---|
| ch_1 | 0.00093 | 0.11863 | 42494 / 2474 |
| 3bigpreview | 0.00743 | 0.04678 | - |
| 1m_diff_lsjdf | 0.01054 | 0.00792 | dropped almost all ink |
| TCPDF 017/027/048/050/063 | unchanged | unchanged | identical bitmaps |

Two independent defects:

1. As committed, `flatten_path` scaled `MoveTo` coordinates by `SUBPIX` and
   then `LineTo`/`Close` scaled `last` again, so every contour landed far
   outside the clip: `ch_1` rendered 0 ink pixels.  With the bookkeeping
   fixed (device pixels in `last`, `SUBPIX` applied only at segment emit)
   the glyphs appear but are wrong (2474 ink px vs 42494).
2. The per-row sweep turns each edge crossing into the full horizontal span
   `[min(x0,x1), max(x0,x1)]` with the edge's winding sign.  That is not the
   area integral: a slanted or curved edge must contribute the trapezoid it
   covers, and adjacent edges of a contour have different spans.  For CJK
   outlines the positive and negative bars cancel, which is the near-empty
   `ch_1` result.  Fixing this means a real ftgrays/Skia-style coverage
   accumulator, not a local patch.

The page set also shows where path AA can matter at all: TCPDF pages are
bit-identical because their text goes through `DrawOp::Glyph` and FreeType
coverage (`TEXT_GAMMA`), which already matches pdfium.  `exact_aa` only
affects glyphs that fall back to vector paths (`ch_1`, Type1/Type3-style
runs in `3bigpreview`).  Verdict: do not enable it; it is a prototype that
needs a rewrite, and it would regress the only pages it touches.

## Reproduction

    tools/raster-live-diff.py --corpus ../refs/engines/pdfium/testing/corpus

It renders every golden pair against live pdfium and prints the top MAE pages
plus, with the default 32 px `--blocks` grid, the worst block on each page and
the worst blocks across the corpus.  The per-page `peak` and the block
`share` are what surface local defects that a page average hides:
`3_interpolate_image` was 0.0081 page MAE but 0.26 in the CalRGB quadrant, and
`1m_diff_lsjdf` was a whole text run.  Use `--blocks 0` for the old
page-level-only report, `--top-blocks`/`--top-peak` to change the lists, and
`--json` for machine-readable output.

`--types` adds a content label per block from `torcular render --type-map`
(a second PNG): `text`, `image`, `vector` (path fill/stroke), `tiling` (a
small pattern cell repeated over a fill area, like wallpaper or a hatch) and
`shading` (a gradient).  Categories are painted in priority order
(shading < vector < tiling < image < text) and only pixels that differ over
the 8-level threshold vote, so the label names the content responsible for
the difference rather than the block's background.  `unlabelled` means the
block differs while our display list paints nothing there, which is a
missing-content signal: `octest.pdf`'s OCG-dependent "Design" text shows up
that way (page MAE 0.00086, block 0.158 with 52% of the page's error).

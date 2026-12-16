# Reader surface: torcular vs pdfium / pdf.js / mupdf / pypdf (2026-12-14)

Independent audit of what torcular can do today as a *read-only PDF reader*,
compared against the four mainstream implementations.  Everything on the
torcular side is cited from the current tree (`file:line`); everything on the
reference side comes from the API/module inventory listed in the appendix.

This note complements `reader-gap-plan.md` (which is a work plan).  It does
not re-open any `accepted` item from that plan.

## Where the references came from

`refs/` is absent in this checkout.  `refs.lock` pins `embedpdf/pdfium`
(72c5eb1), `mozilla/pdf.js` (f70fabb) and `rust/pdfcraft`, but `pdfcraft` is
pinned to a `file:///home/...` path that no longer exists, so it stays a
behavioural reference only (AGENTS.md already forbids citing it as a rule
source).  Substitutes used for this audit:

| reference | source used | surface extracted |
| --- | --- | --- |
| pdfium | `coreseekdev/pdfium` fork (`embedpdf/main`, 5674 files) + 20 `public/fpdf_*.h` | 512 `FPDF_CALLCONV` exports, grouped per header |
| pdf.js | `mozilla/pdf.js` partial clone (blobless, depth 1) | `src/core` + `src/display` module inventory |
| mupdf | `ArtifexSoftware/mupdf` partial clone | `include/mupdf/pdf/*.h`, `include/mupdf/fitz/*.h` |
| pypdf | `py-pdf/pypdf` partial clone | `pypdf/` module inventory |

`PyPDF2` is archived upstream; `pypdf` is its maintained successor and the
surface quoted here is pypdf's.

## Verdict

As a *renderer and text engine* torcular is at or beyond pdfium on the corpus
it gates against (829 checked / 808 pass at 72 dpi, `reader-gap-plan.md`), and
it exceeds every reference in two areas no reference has: translation
write-back and canonical content manifests.

As a *document reader product* the gap is not in drawing a page.  It is in
everything a reader does **to** a document:

1. **No page-level document operations.**  There is no import / merge / split /
   insert / delete / rotate / extract.  pdfium ships `FPDF_ImportPages`
   (`fpdf_ppo.h`, 7 funcs), mupdf `pdf_clean.h`, pypdf a full `PdfWriter`
   (`_writer.py` + `_page.py`).  Torcular's writer only *appends* to an
   existing document.
2. **Annotation authoring is 6 subtypes wide.**  `create_*_annotation` covers
   FreeText, text Stamp, caller-supplied Stamp, Ink, Caret, Highlight
   (`crates/torcular-write/src/annotation.rs:71,567,659,780,869,940`).  pdfium
   creates/edits every standard subtype plus file-attachment annotations
   (`fpdf_annot.h`, 129 funcs).
3. **Search exposes one policy.**  Line text, case-insensitive, no match-case /
   whole-word / regex / char-level hit (wasm SDK: `search` returns whole
   matching lines, `sdk/torcular.d.ts`).  pdfium has
   `FPDFText_FindStart/FindNext/FindPrev` with flags, char boxes and bounded
   text (`fpdf_text.h`).
4. **No progressive rendering, no linearization awareness.**  Zero symbols for
   `progressive`/`Linearized` in the tree; pdfium has `fpdf_progressive.h` and
   `fpdf_dataavail.h` (hint tables for byte-range downloads).  The wasm
   `PdfLoader` (`append`/`append_at`/`missing_ranges`) is a range loader, not
   a hint-table consumer.
5. **Scripting breadth is a host callback.**  Field actions reach a provider
   (`torcular js --run …` needs the `js-qjs` feature), and document/open
   actions are exposed (`reader-gap-plan.md`, JS-2).  pdf.js runs AcroForm JS
   and a full XFA runtime including FormCalc (`src/core/xfa/formcalc_*.js`),
   mupdf embeds MuJS (`pdf/javascript.h`).
6. **Read-only metadata, attachments, images.**  `document_metadata` only
   reads (`crates/torcular-content/src/metadata.rs:26`); attachments are listed
   and saved, never added; there is no image-extraction command.  pypdf and
   mupdf (EPDF `SetMetaText`, the annot/attachment families) write all three.
7. **Signature verification only.**  CMS/RSA/ECDSA/OCSP/RFC3161/chain checks
   are implemented (`reader-gap-plan.md`), but nothing creates a signature;
   mupdf `pdf_sign_signature` does.
8. **Damaged-file recovery is deliberately absent** (spec-strict rejection,
   `reader-gap-plan.md` PARSE-1).  pdfium opens both known-bad fixtures through
   its recovery scan.
9. **Non-goals already recorded**: 3D/PRC, rich media, measure, OCR, redaction
   *application*, dynamic XFA/FormCalc, a print pipeline and a full editor.
   pdf.js has an editor layer and 3D/annotation editing; mupdf has
   `pdf/recolor`, deskew, hyphen, barcode and story/EPUB.

## Capability matrix

`+` implemented · `~` partial · `-` absent · `n/a` not applicable

| capability | torcular | pdfium | pdf.js | mupdf | pypdf |
| --- | --- | --- | --- | --- | --- |
| xref table + stream, object streams | + | + | + | + | + |
| incremental-update reading | + | + | + | + | + |
| damaged-xref recovery | - (accepted) | + | ~ | + | ~ |
| RC4 / AES-128 / AES-256 decrypt | + (`vendor/lopdf/src/document.rs:498`) | + | + | + | + |
| Adobe.PubSec decrypt | + (`content/src/pubsec.rs`) | - | + | - | - |
| Flate/LZW/A85/AHex/RL filters | + | + | + | + | + |
| DCT / JPX / JBIG2 / CCITT G4 | + | + | + | + | + (via PIL) |
| CCITT G3, JBIG2 MQ repair | - | + | ~ | + | ~ |
| vector + text + image raster | + | + | + | + | n/a |
| shadings 1-7, patterns 1/2, type 3 | + | + | + | + | n/a |
| transparency groups / soft masks / blends | + | + | + | + | n/a |
| ICC (in-tree CMS, DeviceN, Separation) | + | + (lcms) | + (browser) | + (lcms) | - |
| viewer `/AA`, `/OpenAction` | + | + | + | + | - |
| progressive render | - | + | + | + | n/a |
| byte-range / linearized loading | ~ (`PdfLoader`) | + | + | + | n/a |
| text extraction (per char, bidi) | + | + | + | + | ~ |
| text search with flags | ~ | + | + | + | ~ |
| layout/reading order, doc model | + (3 orders) | ~ | + | + (`structured-text`) | ~ (`layout_mode`) |
| outline / links / page labels | + | + | + | + | + |
| attachments read | + | + | + | + | + |
| attachments write | - | + (EPDF) | - | + | + (append) |
| thumbnails | + (CLI/GUI) | + | + | + | - |
| AcroForm read/fill/flatten/submit | + | + | + | + | ~ |
| XFDF import/export | + | + | + | + | + (FDF) |
| XFA static layout/render/write | + | + (static) | + (full) | ~ | - |
| XFA dynamic / FormCalc | - (non-goal) | + | + | - | - |
| AcroForm JavaScript | ~ (host provider) | + (V8) | + | + (MuJS) | - |
| structure tree + a11y report | + | + | + | + (`structured-text`) | ~ |
| signature verify | + | ~ | ~ | ~ | ~ |
| signature create | - | - | ~ (editor) | + | - |
| annotation read / AP render | + | + | + | + | + |
| annotation authoring | ~ (6 subtypes) | + | + (editor) | + | ~ |
| redaction marks / apply | ~ / - | ~ / - | + / + | ~ / - | - |
| page import/merge/split/rotate | - | + | ~ (via editor) | + (`clean`) | + |
| metadata read / write | + / - | + / + | + / ~ | + / + | + / + |
| image extraction | - | + | ~ | + | + |
| encryption on write | - | + (EPDF) | - | + | + |
| print pipeline | - (host) | ~ | ~ | + | n/a |
| SVG / GPU / wasm output | + (+ wgpu, wasm) | + (Skia) | + (SVG/WebGPU) | + | n/a |

## Detail: the gaps that actually block a reader

### 1. Document assembly (highest impact)

Everything a "reader + light editor" product needs — extract pages, build a
combined packet, rotate a scan, drop a blank page — requires a page-tree
writer.  torcular has `clone_page_without_text`
(`crates/torcular-write/src/translate/clone.rs`, `clone_page_without_text`) and an append-only overlay path,
but no public page operations.  The pieces exist (the writer already rewrites
page dicts, resources and xref); what is missing is an API and the
`/Pages` rebuild, inherited-attribute resolution and annotation/link retarget.

Comparator: pdfium `FPDF_ImportPages` / `FPDF_ImportPagesByIndex`
(`fpdf_ppo.h`, 7 funcs); mupdf `pdf_clean` (garbage collect, page reorder);
pypdf `PdfWriter.add_page/insert_page/remove_page/append` (`_writer.py`).

### 2. Annotation editing breadth

Read side is complete: subtypes, rect, quad points, colour, flags, contents,
author, URI, modification date (wasm `Annotation`), plus generated appearances
for /RV-rich widgets and redaction marking stage.  The authoring side is six
constructors.  Missing against pdfium's `fpdf_annot.h`: Text/note (`/Text`),
Underline/StrikeOut/Squiggly, Square/Circle/Line/Polygon/PolyLine, Popup
linkage, FileAttachment, Sound/Movie (non-goal), and generic editing of an
existing annotation (`EPDFAnnot_SetColor/SetOpacity/SetBorderStyle`).

### 3. Search policy

`torcular search <file> <query>` matches text lines case-insensitively and
reports the containing line plus `matchStart/matchLength` (wasm `SearchHit`).
There is no match-case, whole-word, diacritic-insensitive, page-range
regex, or char-index hit; pdfium exposes all of that through
`FPDFText_FindStart` flags and `FPDFText_GetBoundedText`, and pdf.js through
`TextLayerBuilder` + `PDFFindController`.

### 4. Progressive render / linearization

pdfium `fpdf_progressive.h` renders in bands with a deadline; pdf.js streams
operator lists per page chunk.  torcular renders a page as one job (native
band parallelism exists — PERF-1 — but no partial-result callback), and the
wasm loader can accept `append_at` ranges yet never reads a `/Linearized`
hint table, so it cannot answer "what bytes do I need first".

### 5. Metadata / attachments / images are read-only

`document_metadata` (`content/src/metadata.rs:26`) returns title/author/etc.
The writer never sets `/Info` or XMP; `attachments --save` extracts, but
nothing embeds; no command writes a page image back out.  pypdf's
`PdfWriter.add_metadata`, `add_attachment` and image-object extraction are the
model.

### 6. Signature creation

Verification is unusually deep (external trust, OCSP, RFC 3161, name
constraints).  Creation is absent; a host can only annotate.  mupdf
(`pdf_sign_signature`, `pdf_signature.h`) shows the minimum: build /ByteRange,
hash, sign, write /Contents incrementally.

## Suggested order

- **P0** page operations (`import_pages`, `delete_page`, `rotate_page`,
  `reorder`, `merge`) — unblocks every packet/scan workflow and is pure
  writer work on top of the existing xref rewrite.
- **P1** annotation subtype completion (note, underline/strikeout/squiggly,
  square/circle/line/polygon/polyline) + edit-existing (`/C`, `/CA`, `/BS`);
  search flags; `/Info` + XMP write.
- **P2** attachment writer, image extractor, signature create, progressive
  render callback, `/Linearized` hint consumption in `PdfLoader`.

## Appendix: reference surface inventory

pdfium (coreseekdev fork, 512 exports):

| header | funcs | header | funcs |
| --- | --- | --- | --- |
| fpdf_annot | 129 | fpdf_text | 36 |
| fpdf_edit | 118 | fpdf_structtree | 31 |
| fpdf_formfill | 42 | fpdf_transformpage | 19 |
| fpdfview | 70 | fpdf_attachment | 16 |
| fpdf_doc | 54 | fpdf_dataavail | 8 |
| fpdf_signature | 8 | fpdf_ppo | 7 |
| fpdf_javascript | 5 | fpdf_ext | 4 |
| fpdf_progressive | 4 | fpdf_catalog | 4 |
| fpdf_thumbnail | 3 | fpdf_save | 2 |
| fpdf_searchex | 2 | fpdf_flatten | 1 |

The fork adds an `EPDF_*` layer over upstream: metadata write
(`EPDF_SetMetaText`), bookmark/action creation (`EPDFBookmark_Create`,
`EPDFAction_CreateURI`, `EPDFDest_CreateXYZ`), encryption set/remove
(`EPDF_SetEncryption`, `EPDF_RemoveEncryption`), page rotation, and
annotation-bitmap rendering (`EPDF_RenderAnnotBitmap`).

pdf.js (`src/core`): streams for all filters incl. `brotli_stream`,
`jpx_stream`, `jbig2_stream`, `ccitt_stream`, `jpeg_stream`; `crypto.js`
(AES/RC4), `colorspace.js` + `icc_colorspace.js`, `struct_tree.js`,
`text_extraction.js` + `bidi.js`, `font_substitutions.js`, `flattener.js`,
`writer.js`, `editor/`, and a complete `xfa/` tree (bind, datasets, layout,
formcalc_lexer, formcalc_parser, som, template, signature, stylesheet) plus
`postscript/` (Type 4 calculator with a WASM compiler).
`src/display`: `text_layer.js`, `annotation_layer.js`, `xfa_layer.js`,
`optional_content_config.js`, `svg_factory.js`, `webgpu.js`,
`editor/` (free text, ink, highlight, stamp, signature, alt text).

mupdf: `pdf/{annot,clean,cmap,crypt,document,event,font,form,image-rewriter,
interpret,javascript,name-table,object,page,parse,recolor,resource,xref,
zugferd}.h`; `fitz/{archive,barcode,bidi,css,deskew,display-list,html,
hyphen,link,outline,output-svg,separation,shade,story,structured-text,
transition,tree,xml}.h`.

pypdf: `_reader/_writer/_page/_doc_common/_encryption/_page_labels/_cmap`,
`_text_extraction` (+ `_layout_mode` fixed-width page), `filters.py`,
`generic/*` (annotations, appearance stream, font, image xobject, link,
outline, rectangle), `xmp.py`, `papersizes.py`, `pagerange.py`.

## Caveats

- The pdfium numbers are this fork's, not upstream b8125; upstream lacks the
  `EPDF_*` additions and therefore *more* of the write-side gaps close.
- pdf.js XFA support is real but its `xfa/` tree is the reference
  implementation for dynamic XFA, which torcular lists as a non-goal
  (`reader-gap-plan.md`, JS-1).
- pdfcraft is pinned to a dead local path; nothing here depends on it.

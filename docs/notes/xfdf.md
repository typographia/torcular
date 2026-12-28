# XFDF form-data and annotation import/export

> 2026-11-26; annotations added 2026-12-28.  Adobe XML Forms Data Format.

## Commands

```sh
# Export AcroForm field values and annotations
torcular forms form.pdf --xfdf-out values.xfdf

# Fill fields and apply annotations; writes one incremental revision by default
torcular forms form.pdf --xfdf-in values.xfdf --out filled.pdf
#   optional: --flatten (form fields), --incremental
```

Fields are matched by the fully qualified XFDF `name`.  Text and choice fields
use `<value>`; button fields use their current appearance state (`Yes`/`Off`).
The writer regenerates widget appearances and can flatten fields or write an
incremental update.  Fields without a value are omitted; unknown field names on
import are ignored.

`<annots>` carries the common annotation model (`Text`, `Link`, `Highlight`,
`Underline`, `StrikeOut`, `Squiggly`, `Square`, `Circle`, `Line`, `Polygon`,
`PolyLine`, `Ink`, `Caret`, `Stamp`, `FreeText`).  Geometry is in PDF user-space
points with XFDF's 0-based `page`.  Export emits deterministic attributes and
child elements for text, geometry, colour/fill/opacity/border, FreeText `/DA`
style and alignment, and link URI.  Import matches an existing indirect
annotation on the same page by `/NM` name and subtype and updates only changed
keys (regenerating `/AP` when style, geometry or contents changed); an
unmatched annotation is created on that page.  Fields and annotations are
applied in a single transaction, preserving the source byte prefix when
incremental saving is possible.

## Limits

- Annotations without `/NM` export without a name, so import creates a new
  annotation rather than updating in place.
- Supported annotation types are those in `annot_model`; widgets, popups and
  redaction annotations are ignored in `<annots>`, and `Link` exports only URI
  actions (internal `/Dest` is not represented).
- XFDF colours quantise to `#rrggbb`; `flatten` bakes form fields only and
  leaves annotations intact.
- Multi-select choice fields export one `<value>` per selected option; import
  passes the combined value as before because the choice writer takes one
  export value.
- The direct writer path opens the original file without a password, so XFDF
  import is limited to unencrypted forms.

Implementation: `crates/torcular-write/src/xfdf/mod.rs` (`export`/`parse` remain
field-only compatibility helpers; `export_document`/`parse_document` add
`<annots>`).

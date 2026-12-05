# XFDF form-data import/export

> 2026-11-26.  AcroForm value sets in Adobe's XML Forms Data Format.

## Commands

```sh
# Export every field value (stdout with "-")
torcular forms form.pdf --xfdf-out values.xfdf

# Fill a copy from an XFDF value set
torcular forms form.pdf --xfdf-in values.xfdf --out filled.pdf
#   optional: --flatten, --incremental
```

Fields are matched by the fully qualified XFDF `name`.  Text and choice
fields use `<value>`; button fields use their current appearance state
(`Yes`/`Off`).  The writer regenerates widget appearances and can flatten or
write an incremental update.

## Limits

- Multi-select fields export one `<value>` per selected option; import uses the
  first because `fill_choice_field` takes one export value.
- Empty values are skipped (the current writer rejects an empty assignment).
- The direct writer path opens the original file without a password, so XFDF
  import is currently limited to unencrypted forms.

Implementation: `crates/torcular-write/src/xfdf.rs`.

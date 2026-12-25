# pdf.js-compatible JS API verification

- oracle: pdfjs-dist 6.5.438 (tools/oracle)
- API: `crates/torcular-web/examples/pdfjs-compat.js`
- checks: 24 ok=23 skip=1 fail=0

| feature | case | status | mae | ratio>8 | max | detail |
|---|---|---|---:|---:|---:|---|
| multi-page | basicapi.pdf (3 pages) | ok |  |  |  |  |
| zoom | basicapi.pdf p1 scale=0.5 | ok | 0.00196 | 0.0115 | 240 |  |
| zoom | basicapi.pdf p1 scale=1 | ok | 0.00208 | 0.0073 | 255 |  |
| zoom | basicapi.pdf p1 scale=1.5 | ok | 0.00195 | 0.0070 | 255 |  |
| zoom | basicapi.pdf p1 scale=2 | ok | 0.00175 | 0.0054 | 255 |  |
| thumbnail | basicapi.pdf p1 scale=0.2 | ok | 0.00904 | 0.0294 | 191 |  |
| thumbnail | basicapi.pdf p2 scale=0.2 | ok | 0.00703 | 0.0135 | 191 |  |
| thumbnail | basicapi.pdf p3 scale=0.2 | ok | 0.00719 | 0.0143 | 191 |  |
| annotations | basicapi.pdf p1 | ok |  |  |  |  |
| annotations | basicapi.pdf p2 | ok |  |  |  |  |
| annotations | basicapi.pdf p3 | ok |  |  |  |  |
| annotations | annotation_highlight.pdf p1 | ok |  |  |  |  |
| annotations | annotation_highlight.pdf p1 canvas | ok | 0.00065 | 0.0018 | 255 |  |
| annotations | annotation_freetext.pdf p1 | ok |  |  |  |  |
| annotations | annotation_freetext.pdf p1 canvas | skip |  |  |  | pdf.js in Node reports FreeTextAnnotation: OffscreenCanvas is not supported; annotation canvas pixels are not comparable in this oracle |
| annotations | a11y_160f.pdf p1 widgets | ok |  |  |  |  |
| rotation | hello_world_rotated.pdf p1 scale=0.5 | ok | 0.00085 | 0.0039 | 166 |  |
| rotation | hello_world_rotated.pdf p1 scale=1 | ok | 0.00076 | 0.0023 | 255 |  |
| rotation | hello_world_rotated.pdf p1 scale=1.5 | ok | 0.00064 | 0.0017 | 255 |  |
| rotation | hello_world_rotated.pdf p1 viewport rotation=0 | ok | 0.00076 | 0.0023 | 255 |  |
| rotation | hello_world_rotated.pdf p1 viewport rotation=90 | ok | 0.00076 | 0.0023 | 255 |  |
| rotation | hello_world_rotated.pdf p1 viewport rotation=180 | ok | 0.00076 | 0.0023 | 255 |  |
| rotation | hello_world_rotated.pdf p1 viewport rotation=270 | ok | 0.00076 | 0.0023 | 255 |  |
| api | loading task, constants, invalid page and render cancellation | ok |  |  |  |  |

# 09 — The name

**Torcular** (Latin *torcular, -āris*, neuter noun) is a press: the beam, screw
or vat that presses grapes and olives.  In a printing context it is the press
that puts ink on paper, and the metaphor is exact for this project: the same
engine puts a page through the press to render it, and puts it back together to
write it.

## Use

| Thing | Name |
|---|---|
| Project | Torcular |
| Repository directory | `torcular/` |
| Binary | `torcular` |
| Crates | `torcular-syntax`, `torcular-content`, `torcular-layout`, `torcular-render`, `torcular-write`, `torcular-cli` |
| Display-list / IR names | `LayoutPage`, `DisplayList` (no project prefix; they are the vocabulary) |

## Why not the obvious alternatives

| Name | Latin | Why not |
|---|---|---|
| `Prelum` | press beam | Already the name of the TeX engine in `~/src.tex`; reusing it would collide. |
| `Folium` | leaf | A well-known Python mapping library already uses it. |
| `Pagina` | page | Used by an existing Markdown/HTML converter. |
| `Codex` | book/manuscript | Common in software and publishing; weak as a unique crate. |
| `Charta` | paper | Common; confusing with `charta`/`chart` packages. |
| `Membrana` | parchment | Accurate but long and awkward as a crate prefix. |
| `Officina` | workshop/print shop | Elegant, but less directly tied to rendering and writing. |

`Torcular` is short enough for a crate prefix, pronounceable, not a generic
PDF term, and its meaning covers both halves of the project.

## Naming rules

- The project name is a proper noun: **Torcular**, not `torcular` in prose.
- Crate names are lowercase with hyphens: `torcular-syntax`.
- The binary is lowercase: `torcular`.
- File formats and the PDF command stay lowercase: `PDF`, `pdf` when referring
  to the format.
- A future API-compatibility shim may expose a `pdfium`-like C surface; it is a
  separate crate, not a rename of this project.

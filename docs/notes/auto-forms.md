# Auto forms pass — 2026-11-09

Branch `auto/forms`.  Closes the forms rules below in `spec/forms.allium`.
`docs/notes/spec-extraction.md` and `docs/notes/TODO.md` are untouched (as
instructed); their matrices still show the pre-pass status and need a manual
regeneration (`tools/spec-status.py`).

Commits:

| Commit | Content |
|---|---|
| `259844f` | `forms: read choice indices, inherited attributes, DV/XFA fallback` — content reader (M1/M11/M14/M15, FormInfo for M10/M13) |
| `9648e7a` | `forms: bake NeedAppearances, run /CO order, flatten matrix` — writer, JS helpers, XFA model (M7/M9/M10/M12/M13/M14/M16) |
| `4f16dca` | `forms: a list box calculates only on its own selection change` — `/CO` trigger refinement |
| this commit | spec markers + this note |

## Rule status changes

| Rule (gap) | Old | New | Implementation | Regression tests |
|---|---|---|---|---|
| `NeedAppearancesDefersGeneration` (M13) | missing | implemented (writer scope, see decision D1) | `torcular-content::forms::document_needs_appearances` / `FormInfo`; `torcular-write::formfill::bake_form_appearances`, `set_need_appearances`, `defer_appearance`; `write_with_filled_form` bakes before flattening | `need_appearances_rebakes_stale_appearances_and_clears_the_flag`, `unencodable_value_defers_with_need_appearances`, `bake_keeps_need_appearances_when_a_font_cannot_be_resolved` |
| `CalculateRunsCoThenValidateThenFormat` (M10) | missing | implemented | `formfill::calculate_form_fields` (walks `/CO`, text/combo targets, list box only on selection change, calculate -> validate -> format, rejected validate restores `/V`), `write_calculated_value`, `calculation_entries` | `calculation_runs_co_then_validate_then_format`, `calculation_marks_a_list_box_as_a_target_on_selection_change` |
| `DefaultAppearanceResolvesWidgetThenFieldThenForm` (M7, partial before) | partial | implemented | `field_default_appearance` returns `None`; `generate_widget_appearance` defers to `/NeedAppearances` when `/DA` is absent or the alias cannot resolve in widget/field `/DR`, AcroForm `/DR`, page `/Resources /Font` | `unresolvable_da_font_defers_to_need_appearances`, existing `field_da_and_dr_override_acroform_defaults` |
| `ChoiceSelectionIndicesOutrankValue` (M1) | partial | implemented | `FormField::selected_indices` (number or array, in-range), value derived from `/I` when present; `fill_choice_field` writes `/V` and `/I` together | `choice_indices_outrank_value_and_keep_display_labels`, `choice_fill_writes_v_and_i_and_paints_the_display_label` |
| `FieldValueFallsBackToDvThenXfaDatasets` (M15) | partial | implemented | `walk_field` value fallback `/V` -> `/DV` -> `torcular-xfa` datasets path (exact, then shortest suffix); `FormField::default_value` | `field_value_falls_back_to_dv_then_xfa_datasets` |
| `ChoiceOptionsAreExportDisplayPairs` (M14) | partial | implemented | `ChoiceOption { export, display }`; `FormField::option_labels`, `top_index`; choice fills match exports and paint display labels; list-box appearance starts at `/TI` | `choice_indices_outrank_value_and_keep_display_labels`, `choice_fill_writes_v_and_i_and_paints_the_display_label`, `list_box_appearance_starts_at_ti` |
| `EveryFieldAttributeInheritsThroughParent` (M11) | partial | implemented | `Inherited` struct + `merge_inherited` for FT/Ff/DA/Q/MaxLen/Opt/V/DV; widget-kid `/MaxLen` fallback | `every_field_attribute_inherits_through_parent` |
| `AfHelpersCoercePerFieldType` (M12) | partial | implemented | `torcular_js::FieldKind` + `FieldEntry::with_kind`; generated helpers use `parseFloat` with comma decimal mark, comma+trim list splitting, push-button/list-box filtering, rounding, `AFMergeChange` | `af_helpers_emit_field_kinds_and_coercion`, `af_simple_calculate_accepts_comma_decimals_and_trims_names`, `af_simple_calculate_skips_push_buttons`, `af_merge_change_merges_inserted_text` (qjs) |
| `FlattenMapsAppearanceMatrixToRect` (M9) | partial | implemented | `composite_appearance` transforms `/BBox` by the form `/Matrix`, uses the AABB, normalizes a reversed `/Rect`, keeps `/Matrix` on the copied form, scale 1 for a degenerate box | `flatten_maps_the_matrix_transformed_bbox_to_a_normalized_rect`, `flatten_draws_a_degenerate_appearance_box_with_scale_one` |
| `XfaModelChosenByNeedsRenderingAndFields` (M16) | partial | implemented | `torcular_xfa::form_model` + `FormModel`; requires `/XFA`, Catalog `/NeedsRendering`, and no non-signature field (inherited `/FT`) | `xfa_model_requires_needs_rendering_and_no_value_fields` |
| `AnnotationAppearanceMapsBboxToRect` (M17) | partial | **partial (unchanged)** | annotation painting lives in `crates/torcular-content/src/interp.rs`, which this pass is not allowed to touch; the same placement math is now available in `formfill::transformed_aabb` for flattening only | none |

## Files

- `crates/torcular-content/src/forms.rs` — reader extensions.
- `crates/torcular-content/Cargo.toml` — internal `torcular-xfa` dependency for datasets (quick-xml already existed; no new external crate).
- `crates/torcular-write/src/formfill.rs` — bake, `/CO` driver, choice `/I` and display labels, list-box `/TI`, matrix flatten.
- `crates/torcular-write/Cargo.toml` — internal `torcular-js` dependency (no JS engine linked by default; `qjs` stays optional).
- `crates/torcular-js/src/lib.rs`, `crates/torcular-js/src/qjs.rs` — AF helper coercion.
- `crates/torcular-xfa/src/lib.rs` — `FormModel` / `form_model`.
- `spec/forms.allium` — markers for the rules above (M17 left `[partial]`).

## Verification

- `cargo test -p torcular-content -p torcular-write -p torcular-js -p torcular-xfa`
  — 115 + 67 + 8 + 8 tests pass.
- `cargo test -p torcular-js --features qjs` — 19 tests pass (AF helper behaviour).
- `cargo clippy -p torcular-content -p torcular-write -p torcular-js --all-targets -- -D warnings` — clean.
- `cargo clippy -p torcular-xfa --all-targets -- -D warnings` — clean.
- `cargo fmt --all`.
- `allium check spec/forms.allium` — `findings: []`.

## Decisions for a human

D1 — M13 reader path.  The pass implements flag reading, writer re-baking and
clearing, and deferral instead of wrong `/AP`.  Automatically regenerating
appearances on a **pure render/read** path would require `interp.rs` (outside
this pass's ownership) to call the writer-side generator, or the generator to
move into `torcular-content`.  `spec/forms.allium` marks the rule implemented
with that scope note; decide whether to keep that status or downgrade to
partial until the interpreter calls it.

D2 — M15 order.  The rule requires `/V` -> `/DV` -> XFA datasets; pdf.js
(`annotation.js:1975-2005`) checks datasets before `/DV`.  Torcular follows the
rule; recorded as a registered disagreement in the spec comment.

D3 — M17.  Reversed annotation `/Rect`, degenerate boxes and `/F NoRotate`
are still handled only by `interp.rs`; `formfill` now normalizes rects for
flattening.  Closing M17 needs ownership of the annotation paint path.

D4 — Status matrices.  `spec-extraction.md` and `TODO.md` still report the old
counts (M1/M9/M10/M11/M12/M13/M14/M15/M16 not yet flipped, M7 not yet closed).
Run `tools/spec-status.py` (and update the manual tables) in a pass that owns
those files.

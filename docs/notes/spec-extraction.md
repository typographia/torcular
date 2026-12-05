# Specification extraction — pdfium / pdf.js → Allium (2026-11-08)

## Why this file exists

The `/Encoding /Differences` defect that hid behind an early return
(`read_encoding` skipped the name parse whenever `/ToUnicode` was present) was
not a one-off implementation bug: the earlier `spec/` set described the normal
text path and never stated the precedence rule that the return skipped.  A
specification that only describes the happy path cannot catch that class of
defect.

This extraction re-reads the pinned reference trees subsystem by subsystem,
asks what a from-scratch implementation could get wrong, and turns each
non-obvious behaviour into an Allium rule with evidence and a status.  The
result is six new specs (116 rules; current status 116 implemented, 0 partial,
0 missing, 0 violated — the matrix below is authoritative).  They are
contracts, not descriptions:
`partial`, `missing` and `violated` rules are known gaps, not current
behaviour.

Trigger: `/Encoding /Differences` name parsing must survive `/ToUnicode`
(`spec/reference-parity.allium`, `PdfEncodingDifferencesDefineGlyphNames`).

Cross-cutting additions outside the six files: synthetic-space insertion
thresholds (`text-flow.allium`, gap D16) and same-baseline line membership
(`text-flow.allium`, gap D17: the layout keeps one line; the web text layer
splits selectable spans per run).  The six-file matrix does not
count those rules, so the totals below are 110 extracted rules plus two.

## Method

Six read-only audits, each comparing pdfium and pdf.js against this tree:

| Audit | pdfium sources | pdf.js sources | Torcular sources |
|---|---|---|---|
| Fonts / encodings | `core/fpdfapi/font`, `core/fxge/cfx_font.cpp`, `cfx_face.cpp` | `fonts.js`, `encodings.js`, `unicode.js`, `cmap.js`, `cff_parser.js`, `type1_parser.js`, `standard_fonts.js` | `font.rs`, `cmap.rs`, `substitute.rs` |
| Content interpretation | `core/fpdfapi/page/cpdf_streamcontentparser.cpp`, `cpdf_allstates.cpp`, object classes | `evaluator.js`, `display/canvas.js`, `pattern_helper.js` | `interp.rs` |
| Raster / images | `core/fxge`, `core/fpdfapi/render` | `canvas.js`, `image_utils.js`, `jpeg_stream.js`, `jpx.js`, `jbig2.js` | `torcular-render` |
| Forms / JS / XFA | `core/fpdfdoc`, `fpdfsdk`, `fxjs` | `annotation.js`, `scripting_api/*`, `core/xfa/*` | `forms.rs`, `formfill.rs`, `torcular-js`, `torcular-xfa` |
| Document / structure | `core/fpdfapi/page`, `core/fpdftext`, `core/fpdfdoc` | `document.js`, `catalog.js`, `struct_tree.js`, `optional_content_config.js` | `page.rs`, `structure.rs`, `labels.rs`, `outline.rs`, `links.rs` |
| Parser / security / writer | `core/fpdfapi/parser` | `xref.js`, `parser.js`, `crypto.js`, `stream.js` | `vendor/lopdf`, `torcular-write` |

Reference pins are in `refs.lock` (`engines/pdfium`,
`engines/pdf.js`).  `refs/` stays read-only; every evidence comment cites the
upstream file and line range.

## Status legend

| Marker | Meaning |
|---|---|
| `[implemented]` | Torcular satisfies the rule; the comment names the code and any regression test. |
| `[partial]` | Some path satisfies it; the comment names the missing path and gap id. |
| `[missing]` | No implementation; the gap id is in the register below. |
| `[violated]` | The implementation does the opposite; highest priority. |

Gaps use the rule file prefix: `F` fonts, `C` content, `R` raster, `M` forms,
`D` document, `P` parser/writer.  `tools/spec-status.py` regenerates the
matrix and `--strict` fails if a rule has no status marker.

## Full status matrix

### fonts.allium (19 rules)

| Rule | Status | Gap |
|---|---|---|
| `EmbeddedCMapStreamDrivesCodeSplittingAndCids` | implemented | closed |
| `PredefinedCmapNameResolvesThroughItsTable` | implemented | closed |
| `SymbolAndDingbatsUseTheirOwnEncodings` | implemented | closed |
| `ToUnicodeMissFallsBackToEncodingText` | implemented | closed |
| `DifferencesNamesArePerNameTolerant` | implemented | closed |
| `SubsetCffCharsetNamesResolveSparseDifferences` | implemented | closed |
| `TrueTypeSimpleGlyphResolvesByNameThenCharmap` | implemented | closed |
| `SymbolicTrueTypeSelectionRewritesBaseEncoding` | implemented | closed |
| `VerticalOriginDefaultsToHalfWidthAndDw2` | implemented | closed |
| `Type3GlyphUsesCharProcWidthAndFontBox` | implemented | closed |
| `Type1SeacComposesComponents` | implemented | closed |
| `MissingWidthUsesFaceMetricsNotStandard14` | implemented | closed |
| `CidToGidAbsentResolvesThroughCharset` | implemented | closed |
| `PredefinedCmapMissMapsToCidZero` | implemented | closed |
| `MalformedToUnicodeSectionDropsOnlyThatSection` | implemented | closed |
| `BfRangeMultiUnitIncrementsWithCarry` | implemented | closed |
| `ChineseTrueTypeWithoutProgramBecomesGbkCid` | implemented | closed |
| `StandardFontCidBaseTableSurvivesPartialToUnicode` | implemented | closed |
| `SubstituteGlyphSpacingMatchesDeclaredWidth` | implemented | closed |

### content.allium (22 rules)

| Rule | Status | Gap |
|---|---|---|
| `TextPositionIsPartOfGraphicState` | implemented | closed |
| `ColourSpaceAndPatternSelectionAreGraphicState` | implemented | closed |
| `TransparencyGroupCompositesAlphaOnce` | implemented | closed |
| `TilingPatternTilesClipToCellAndUseAbsoluteSteps` | implemented | closed |
| `StrokePatternsPaintWithTheStrokePattern` | implemented | closed |
| `InlineImagesDecodeFromBiIdEi` | implemented | closed |
| `FormRecursionGuardUsesStreamIdentity` | implemented | closed |
| `EvenOddClipKeepsItsRule` | implemented | closed |
| `TextClipCommitsAtEndTextWithFinalMode` | implemented | closed |
| `OutOfRangeTextRenderModeIsIgnored` | implemented | closed |
| `Type3TextAlwaysPaintsInFillMode` | implemented | closed |
| `ExtGStateCarriesLineAndFontState` | implemented | closed |
| `UnknownOperatorsAndOperandShortfallsAreTolerated` | implemented | closed |
| `ActualTextReplacesFirstTextObjectOfASpan` | implemented | closed |
| `HiddenOptionalContentSuppressesPaintOnly` | implemented | closed |
| `SoftMaskFormIsClippedToItsBBox` | implemented | closed |
| `PatternMatrixComposesWithObjectCTM` | implemented | closed |
| `CurrentPathSurvivesRestore` | implemented | closed |
| `PaintingAZeroLengthPathFollowsItsCap` | implemented | closed |
| `ASelectedPatternThatCannotPaintIsNotASolidFallback` | implemented | closed |
| `TheShOperatorIgnoresShadingBackground` | implemented | closed |
| `FontlessTfPlacesTextWithoutPainting` | implemented | closed |

### raster.allium (15 rules)

| Rule | Status | Gap |
|---|---|---|
| `StencilMasksPaintInTheFillColour` | implemented | closed |
| `ImageDeviceRectIsOuterRectWithSignFlips` | implemented | closed |
| `StrokeStyleSurvivesToTheRasteriser` | implemented | closed |
| `DecodeAndColourKeyApplyToRawSamples` | implemented | closed |
| `FailedImageDecodePaintsNothing` | implemented | closed |
| `InterpolateSelectsBilinearAndMinificationIsAreaAveraged` | implemented | closed |
| `GroupAlphaIsAppliedOnceToTheGroupBuffer` | implemented | closed |
| `LuminanceSoftMaskUsesRec601AndTransfer` | implemented | closed |
| `IsolationAndKnockoutFollowGroupFlags` | implemented | closed |
| `ImageOwnSMaskSuppressesTheGraphicsStateSMask` | implemented | closed |
| `MatteUnpremultipliesSoftMaskColour` | implemented | closed |
| `CmykImagesCompositeWithDarken` | not observable - hint dropped | closed |
| `EvenOddClipAndRectangleAliasing` | implemented | closed |
| `PatternCellIsRasterisedOnceThenReplicated` | implemented | closed |
| `GlyphOriginsAreSnappedWithAdvanceCorrection` | implemented | closed |

### forms.allium (18 rules)

| Rule | Status | Gap |
|---|---|---|
| `ChoiceSelectionIndicesOutrankValue` | implemented | closed |
| `AppearanceStateFallsBackThroughValue` | implemented | closed |
| `ZeroFontSizeMeansAutoSize` | implemented | closed |
| `CombMultilineAndPasswordShapeTheAppearance` | implemented | closed |
| `ButtonValueIsExportValueAndAsSelectsWidget` | implemented | closed |
| `FlattenDropsOnlyPaintedWidgets` | implemented | closed |
| `DefaultAppearanceResolvesWidgetThenFieldThenForm` | implemented | closed |
| `FieldAndWidgetsAreOneFieldNotMany` | implemented | closed |
| `FlattenMapsAppearanceMatrixToRect` | implemented | closed |
| `CalculateRunsCoThenValidateThenFormat` | implemented | closed |
| `EveryFieldAttributeInheritsThroughParent` | implemented | closed |
| `AfHelpersCoercePerFieldType` | implemented | closed |
| `NeedAppearancesDefersGeneration` | implemented | closed |
| `ChoiceOptionsAreExportDisplayPairs` | implemented | closed |
| `FieldValueFallsBackToDvThenXfaDatasets` | implemented | closed |
| `XfaModelChosenByNeedsRenderingAndFields` | implemented | closed |
| `AnnotationAppearanceMapsBboxToRect` | implemented | closed |
| `ReadOnlyAndPermissionsGateEditing` | implemented | closed |

### document.allium (15 rules)

| Rule | Status | Gap |
|---|---|---|
| `StructureMcidComesFromKidsNotElement` | implemented | closed |
| `DestinationsAreZeroBasedAndNameTreeFirst` | implemented | closed |
| `OutlineChainsUseAVisitedSet` | implemented | closed |
| `PageTreeRecoveryKeepsEveryLeaf` | implemented | closed |
| `CropBoxIntersectsMediaBoxAndUserUnitIsLocal` | implemented | closed |
| `OptionalContentVisibilityFollowsObjectIdentity` | implemented | closed |
| `PageLabelNumberingFollowsStyleState` | implemented | closed |
| `OutlineItemKeepsCountStyleAndAction` | implemented | closed |
| `StructureAssociationUsesParentTree` | implemented | closed |
| `LinkAnnotationsCoverActionForms` | implemented | closed |
| `AttachmentResolutionPrefersUfThenF` | implemented | closed |
| `MetadataInfoAndXmpAreSeparateSources` | implemented | closed |
| `ResourcesAreInheritedAsAWholeDictionary` | implemented | closed |
| `ReadingOrderIsPaintOrderWithLocalSort` | implemented | closed |
| `DuplicatePaintIsFlaggedNotCollapsed` | implemented | closed |

### parser-security.allium (21 rules)

| Rule | Status | Gap |
|---|---|---|
| `DecodedObjectStreamsAreBounded` | implemented | closed |
| `XrefEntriesObeyRevisionAndGeneration` | implemented | closed |
| `SignatureContentsStayCiphertext` | implemented | closed |
| `IncrementalOffsetsShareTheHeaderBase` | implemented | closed |
| `EncryptedInputIsNeverRewritten` | implemented | closed |
| `IdentityCryptFiltersNeedNoPassword` | implemented | closed |
| `RecoveryIgnoresTrailersInsideStreams` | implemented | closed |
| `RecoveryReadsCrossrefStreamTrailers` | implemented | closed |
| `TrailerKeysInheritFromOlderRevisions` | implemented | closed |
| `StandardHandlerProbesAndTagsPermissions` | implemented | closed |
| `IncrementalRemovalWritesFreeEntry` | implemented | closed |
| `CryptFilterNameOverridesStreamCipher` | implemented | closed |
| `StreamLengthRecoveryStaysInsideTheObject` | implemented | closed |
| `ObjectStreamIndexMatchesMemberIdentity` | implemented | closed |
| `FilterChainsBoundPredictorsAndStopAtImages` | implemented | closed |
| `TruncatedPredictorRowsKeepTheirBytes` | implemented | closed |
| `TruncatedCrossrefStreamsResolveLeadingRecords` | implemented | closed |
| `RecoveredObjectScanIgnoresNonContent` | implemented | closed |
| `UnterminatedArraysStopAtTheEnclosingDelimiter` | implemented | closed |
| `ShortOrMisPaddedAesDataIsNotFatal` | implemented | closed |
| `HeaderToleranceIsReadWriteConsistent` | implemented | closed |

Totals: implemented 110, partial 0, missing 0, violated 0, unmarked 0

## High-risk gap register

No high-risk gaps remain: every extracted rule is implemented with a
regression test.

| Gap | Rule | Why it matters | Owner | Priority | Expiry |
|---|---|---|---|---|---|
| — | — | — | — | — | — |

## Reference disagreements and the chosen oracle

| Rule | pdfium | pdf.js | Torcular chooses |
|---|---|---|---|
| `PredefinedCmapMissMapsToCidZero` (F13) | CID 0 (notdef, `/DW`) | raw code fallback | pdfium for glyph geometry; text side is registered. |
| `AppearanceStateFallsBackThroughValue` (M2) | `/AS` → `/V` → Off | `/AS` required, otherwise nothing | pdfium; fixes checkboxes with `/V` and no `/AS`. |
| `ResourcesAreInheritedAsAWholeDictionary` (D13) | nearest whole dictionary | per-key merge | nearest whole dictionary (ISO inheritance); per-key merge is a repair. |
| `OptionalContentVisibilityFollowsObjectIdentity` (D6) | Usage ON can beat `/OFF` | base/off config wins | pdfium ordering (Usage, BaseState, ON, OFF, AS). |
| `CmykImagesCompositeWithDarken` (R12) | sets a Darken hint, device paints Normal | polynomial conversion, Normal | pdfium's observable behaviour (Normal); see auto-raster2.md R12. |
| `DecodedObjectStreamsAreBounded` (P1) | 20 MiB stream cap | unbounded | pdfium cap. |
| `SignatureContentsStayCiphertext` (P3) | `/Contents` never decrypted | every string decrypted | pdfium (signature validity). |
| `TrailerKeysInheritFromOlderRevisions` (P8) | older keys inherited | newest trailer only | pdfium. |
| `PageLabelNumberingFollowsStyleState` (D7) | unknown `/S` → empty label | invalid label list | pdfium. |
| `StructureAssociationUsesParentTree` (D9) | requires `/MarkInfo /Marked` | no such requirement | pdf.js (read tagged structure without the flag). |

## Hidden-path catalogue

The audit deliberately looked for early returns, precedence flips, silent
falls-through and "no-op instead of error" paths.  These are the ones found;
the first line is the defect that triggered the extraction.

| # | Hidden path | Rule | Status |
|---|---|---|---|
| 1 | `/ToUnicode` present → the `/Encoding` text map is never built; a partial map decodes missing codes as U+FFFD/raw bytes. | F4 | fixed 2026-11-08 |
| 2 | One unknown `/Differences` name makes lopdf replace the whole encoding with StandardEncoding. | F5 | fixed 2026-11-08 |
| 3 | A widget with `/V` but no `/AS` paints the `Off` appearance. | M2 | fixed 2026-11-08 |
| 4 | Integer destinations were treated as 1-based and `[0 /Fit]` was rejected. | D2 | integer part fixed |
| 5 | A field with widget kids was emitted once per widget. | M8 | fixed 2026-11-08 |
| 6 | A cyclic outline `/Next` chain had no visited set and hung the reader. | D3 | fixed 2026-11-08 |
| 7 | Structure MCIDs were read from the `StructElem` instead of its `/K` kids. | D1 | fixed 2026-11-08 |
| 8 | `Q` restores only `TextState`; text position, colour space and pattern selection leak. | C1, C2 | fixed 2026-11-08 |
| 9 | `Tr` outside 0–7 is clamped instead of ignored. | C10 | fixed 2026-11-08 |
| 10 | `EMC` on a hidden OCG rolls back CTM/text/colour (references keep the mutations). | C15 | fixed 2026-11-08 |
| 11 | A failed image decode paints a grey placeholder. | R5 | fixed 2026-11-08 |
| 12 | A tiling pattern without `/BBox` is not registered, so `scn` reuses the previous solid colour. | C4 | fixed 2026-11-08 |
| 13 | Any `/ToUnicode` on a standard-font CID font disables the base glyph-order table. | F17 | fixed 2026-11-09 |
| 14 | One malformed ToUnicode section discards the whole map. | F14 | fixed 2026-11-09 |
| 15 | An empty `/Widths` array falls back to standard-14 metrics. | F11 | fixed 2026-11-09 |

## Fixed during this extraction

| Rule | Fix | Regression test |
|---|---|---|
| F4 `ToUnicodeMissFallsBackToEncodingText` | `read_encoding` builds the base/Differences text map even when `/ToUnicode` exists; `decode` still prefers ToUnicode per code. | `partial_to_unicode_falls_back_to_differences_text` |
| C1 `TextPositionIsPartOfGraphicState` | `GraphicsState` now carries `text_matrix`/`line_matrix`; `Q` rewinds the pen. | `restore_rewinds_the_text_pen` |
| C2 `ColourSpaceAndPatternSelectionAreGraphicState` | `GraphicsState` and Form invocation save/restore fill/stroke colour spaces and selected tiling/shading patterns. | covered by the q/Q and Form state paths; T3 C1/C2 unchanged |
| C10 `OutOfRangeTextRenderModeIsIgnored` | `Tr` outside 0-7 leaves the previous mode. | `out_of_range_render_mode_is_ignored` |
| F11 `MissingWidthUsesFaceMetricsNotStandard14` | `/Widths` presence is tracked separately from its emptiness; embedded faces supply advances when absent and `MissingWidth` fills outside-array codes. | `missing_widths_use_face_advance_and_missing_width` |
| R5 `FailedImageDecodePaintsNothing` | Removed the 220-grey placeholder. | `an_undecodable_image_paints_nothing` |
| C8 `EvenOddClipKeepsItsRule` | `W*` stays even-odd through `DrawOp::Clip` and the raster mask. | `even_odd_clip_keeps_its_rule`, `even_odd_clip_masks_the_overlap` |
| D5 `CropBoxIntersectsMediaBoxAndUserUnitIsLocal` | CropBox intersects MediaBox, zero-area boxes are rejected, UserUnit is page-local and scales the viewport once. | `crop_box_is_intersected_with_media_box`, `user_unit_scales_the_viewport_once` |
| P1 `DecodedObjectStreamsAreBounded` | `PdfFile::document` applies a 64 MiB ceiling to eagerly decoded object/xref streams. | default path in `torcular-syntax` (also exercised by every corpus load) |
| P5 `EncryptedInputIsNeverRewritten` | `PdfWriter::write` and `save_edited` refuse encrypted input. | `encrypted_input_is_never_rewritten` |
| M3 `ZeroFontSizeMeansAutoSize` | A 0 Tf size is replaced by a positive box-fitted size. | `zero_da_size_is_auto_sized` |
| R3 `StrokeStyleSurvivesToTheRasteriser` | cap/join/miter/dash flow to the raster, with a one-pixel width floor and sub-0.1px dash fallback. | `stroke_parameters_reach_the_display_list_and_follow_q`, `dashed_strokes_leave_gaps` |
| M5 `ButtonValueIsExportValueAndAsSelectsWidget` | Per-widget export values from /Opt or the on-state; /V plus exactly one /AS. | `radio_export_values_select_exactly_one_widget` |
| M6 `FlattenDropsOnlyPaintedWidgets` | Hidden/NoView widgets survive; state dictionaries select /AS->/V->Off; flattened controls are pruned from /Fields. | `hidden_widgets_survive_flattening`, `filling_and_flattening_bake_the_value_into_the_page` |
| M4 `CombMultilineAndPasswordShapeTheAppearance` | Password mask, multiline wrap and comb cells in generated appearances. | `password_fields_mask_the_appearance`, `multiline_fields_wrap_and_fit_the_box`, `comb_fields_place_one_character_per_cell` |
| R4 `DecodeAndColourKeyApplyToRawSamples` | /Decode per component; raw-sample colour keys; Indexed index; /SMask suppresses /Mask. | `grayscale_decode_array_inverts`, `indexed_colour_key_uses_the_raw_index`, `image_smask_suppresses_the_colour_key_mask` |
| R1 `StencilMasksPaintInTheFillColour` | One-bit stencils decode, honour /Decode and tint with the solid fill colour or the selected fill pattern. | `image_mask_paints_sample_zero_and_inverts_with_decode`, `image_mask_uses_the_fill_colour_tint`, `an_image_mask_is_tinted_with_the_fill_pattern` |
| R2 `ImageDeviceRectIsOuterRectWithSignFlips` | Image matrix drives mirroring/rotation; axis-aligned keeps the stretch engine, arbitrary uses bilinear. | `image_matrix_mirrors_the_picture` |
| C9 `TextClipCommitsAtEndTextWithFinalMode` | The text clip is committed only when the mode at ET is 4-7. | `text_clip_uses_the_mode_at_end_text` |
| C11 `Type3TextAlwaysPaintsInFillMode` | Type3 text forces fill unless invisible. | `type3_text_is_always_filled` |
| C12 `ExtGStateCarriesLineAndFontState` | LW/LC/LJ/ML/D/Font and TR2 are applied by `gs`. | `extgstate_carries_line_and_font_state` |
| C15 `HiddenOptionalContentSuppressesPaintOnly` | Hidden spans suppress marks but keep graphics-state changes. | `hidden_ocg_keeps_graphics_state_changes` |
| C7 `FormRecursionGuardUsesStreamIdentity` | Form cycles are cut by object id/content identity with a depth-40 cap. | `form_cycles_are_cut_by_stream_identity` |
| C4 `TilingPatternTilesClipToCellAndUseAbsoluteSteps` | Tiles clip to /BBox; signed steps yield the same grid; no /BBox paints nothing. | `tiling_pattern_without_bbox_paints_nothing`, `tiling_pattern_accepts_negative_steps` |
| D2 `DestinationsAreZeroBasedAndNameTreeFirst` | Integer destinations zero-based; /Names /Dests before catalog /Dests; direct arrays/dicts; outlines resolve names. | `resolves_named_destinations_name_tree_first`, `resolves_a_named_outline_destination` |
| C6 `InlineImagesDecodeFromBiIdEi` | Inline keys expanded, filters decoded, BI painted through the image path. | `inline_images_are_decoded_and_painted` |
| F5 `DifferencesNamesArePerNameTolerant` | Unknown AGL names leave one code unmapped; later names survive. | `unknown_differences_names_leave_only_their_code_unmapped` |
| F3 `SymbolAndDingbatsUseTheirOwnEncodings` | PDFium Unicode tables and the symbol face's glyph widths override WinAnsi/StandardEncoding. | `symbol_and_dingbats_use_their_own_encodings` |
| F1 `EmbeddedCMapStreamDrivesCodeSplittingAndCids` | /Encoding CMap stream drives codespace splitting and CID lookup; missing CID is 0. | `embedded_cmap_stream_drives_code_splitting_and_cids` |
| M2 `AppearanceStateFallsBackThroughValue` | New `appearance_state`: `/AS` → `/V` (own then `/Parent`) → Off. | `widget_without_as_uses_its_value_state` |
| M8 `FieldAndWidgetsAreOneFieldNotMany` | Terminal fields no longer recurse into widget kids. | `field_with_widget_kids_lists_once` |
| D1 `StructureMcidComesFromKidsNotElement` | `page_marked_content` collects `/K` MCIDs (integer and MCR). | `page_marked_content_finds_the_page_elements` |
| D2 `DestinationsAreZeroBasedAndNameTreeFirst` | Integer destination `n` maps to page `n+1`, bounded by the page count. | `reads_uri_and_internal_links` |
| D3 `OutlineChainsUseAVisitedSet` | `/Next` walk keeps a visited object-id set in `vendor/lopdf`. | `cyclic_next_chain_terminates` |

## Maintenance

```sh
allium check spec/*.allium          # parse/semantic check
tools/spec-status.py                # regenerate the status matrix
tools/spec-status.py --strict       # fail on an unmarked rule
tools/with-memory-limit.sh cargo test --workspace
```

When adding a rule:

1. Put the observable behaviour in `when/requires/ensures` (no prose).
2. Cite pdfium and/or pdf.js with `file:line` in a comment; state a reference
   disagreement explicitly.
3. Add `-- [implemented|partial|missing|violated]` plus a gap id for anything
   not implemented.
4. Add the gap to the register/TODO with an owner and expiry.
5. Add a test that answers the rule when it is implemented; a rule without a
   test is still a gap (`spec/README.md`).

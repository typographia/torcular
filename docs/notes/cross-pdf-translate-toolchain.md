# 保排版 PDF 翻译与 Rust PDF 工具链

> 第二批克隆清单（2026-10-18）：12 个 repo 的定位、关键代码路径，以及它们与「抽取 → 翻译 → 按原坐标回写」流水线的对应关系
>
> See also: [[cross-pdf-comparison]], [[cross-layout-algorithms]], [[cross-pdfium-api-adequacy]], [[docling-overview]], [[kreuzberg-overview]], [[mineru-overview]]

## 克隆信息

全部为 `git clone --depth 1 --single-branch` 浅克隆，位于 `/home/nzinfo/src.pdfium/<name>`，无历史提交，需要历史时执行 `git fetch --unshallow`。

| 目录 | 上游 | HEAD | 提交日期 | 许可 |
| --- | --- | --- | --- | --- |
| pdfcraft | storytold/pdfcraft | 0839c1e | 2026-11-05 | MIT OR Apache-2.0 |
| liteparse | run-llama/liteparse | 9f17a9d (v2.16.0) | 2026-10-12 | Apache-2.0 |
| anydoc | firecrawl/anydoc | 261fc25 | 2026-08-27 | MIT |
| pdf-inspector | firecrawl/pdf-inspector | bcf387d | 2026-10-07 | MIT |
| hayro | LaurenzV/hayro | 075469a | 2026-10-18 | Apache-2.0 OR MIT |
| krilla | LaurenzV/krilla | 50dcf83 | 2026-10-15 | MIT OR Apache-2.0 |
| pdf_oxide | yfedoseev/pdf_oxide | ad49c4c (v0.3.78) | 2026-09-08 | MIT OR Apache-2.0 |
| harumi | kent-tokyo/harumi | e6f7116 (v1.22.1) | 2026-09-07 | MIT OR Apache-2.0 |
| retain-pdf | wxyhgk/retain-pdf | 1c13f72 | 2026-10-17 | MIT |
| lopdf | J-F-Liu/lopdf | 15406c5 | 2026-10-18 | MIT |
| PDFMathTranslate-next | PDFMathTranslate-next/PDFMathTranslate-next | f8dffcf (v2.9.0) | 2026-05-15 | AGPL-3.0 |
| BabelDOC | funstory-ai/BabelDOC | 38d3896 (v0.6.4) | 2026-08-06 | AGPL-3.0 |

## A. 成品层：保排版翻译

### retain-pdf（Rust 后端 + Typst 重建）
唯一明确面向**扫描型/图片型 PDF** 的开源保排版翻译成品，桌面端 + Docker + API。
- `backend/` — Rust，含 `ai/ math/ api/ jobs/ contracts/`；`math/` 是行内公式处理
- `frontend/`、`ops/deployment/docker/`、`docs/`、`contracts/`（接口契约）
- 值得抄的是它的**流水线分层与 API 契约**，不是单点算法

### harumi + harumi-ai（纯 Rust 回写层 + 翻译编排）
「PDF 回写层」定位，只做追加，不改原对象图。harumi 1.22.1 / harumi-ai 约 0.9–0.10。
- `src/extract.rs` `src/replace.rs` `src/resubset.rs` — 抽取 / 替换 / 重新子集化
- `src/font/` `src/pdf_incremental.rs` — CID 字体与增量写回
- `src/ocr.rs` `src/extract_image.rs` `src/flow/` `src/draw/` `src/signature*.rs`
- `harumi-ai/src/pdf_translator.rs` — 总入口，`TranslationMode`（Overlay / InPlace / Auto / NewDocument / Bilingual）、`OverflowStrategy`
- `harumi-ai/src/{inplace.rs, overlay.rs, layout_repair.rs, quality.rs, font_sizing.rs, ocr_input.rs, batch.rs, providers/}`
- `harumi-mcp/`、`wasm-demo/` — MCP 与 WASM 集成参考

### PDFMathTranslate-next / BabelDOC（Python 参考实现）
- `PDFMathTranslate-next/pdf2zh_next/{high_level.py, gui.py, http_api.py, translator/, config/}`
- `BabelDOC/babeldoc/{pdfminer/, docvision/, format/, translator/, glossary.py, main.py}`
- 用途：**功能基准与提示词/术语表设计**参考，不参与 Rust 路线

## B. Rust 库层

### 编辑与对象模型
- **lopdf**（MIT）— 低层对象/流编辑主力：`src/{document.rs, writer.rs, content.rs, font.rs, xobject.rs, parser/, filters/, encryption/, incremental_document.rs}`。无文本抽取，需自己解 content stream。
- **pdf_oxide**（MIT OR Apache）— 高层全能：`src/{extractors, converters, elements, content, fonts, editor, decoders, crypto, ffi.rs}`；`src/fonts/font_subsetter.rs` 用 Typst `subsetter` + HarfRust shaping + ToUnicode 生成，自带 GID 重映射；有 cbindgen FFI 与 19 语言绑定。最省轮子的一条路。
- **pdfcraft**（MIT OR Apache）— clean-room 的纯 Rust「Acrobat」，30+ crates，是本文档集里**代码量最大、覆盖面最广的 Rust PDF 应用**：`cos`（对象模型）、`content`、`edit`、`engine`、`render`、`fonts`、`forms`、`xfa`/`xfdf`、`ocr`、`redact`、`compare`、`sign`、`preflight`、`optimize`、`annot`、`measure`、`ui-egui`。做编辑/回写遇到规范细节时的第一参考。

### 解析、抽取、渲染
- **pdf-inspector**（MIT）— 分类（文本型/扫描型）+ 带坐标文本抽取 + Markdown；`src/{detector.rs, extractor/, tounicode.rs, markdown/, tables/, structure_tree.rs, text_quality.rs, vision/, bidi.rs}`；`xform_bbox_repair.rs`、`xref_repair.rs` 这类修复逻辑值得读；绑定齐（PyO3 `python.rs`、napi、wasm）。也是 pdf2zh `--ultrafast` 依赖的那个 pdf-inspector。
- **liteparse**（Apache-2.0）— 基于 **PDFium** 的空间文本解析（2–5ms/页），OCR 三态（内置 Tesseract / HTTP OCR 服务 / 自定义，见 `OCR_API_SPEC.md`），带复杂度检测以便路由。`crates/liteparse/src/{layout.rs, extract.rs, projection.rs, stages.rs, ocr/, markdown_layout/}`，另有 `crates/pdfium` 与 `pdfium-sys` 绑定、npm/PyPI/WASM 三套包装。
- **anydoc**（MIT）— 多格式 → GFM Markdown：`src/formats/{pdf.rs, docx, pptx, sheet, odf, rtf, epub, csv}`、`src/render/`；有 Node/Python/WASM 绑定与 fuzz。
- **hayro**（Apache-2.0 OR MIT）— 纯 Rust PDF 解释/渲染，crate 拆分极干净：`hayro-syntax`（解析）、`hayro-interpret`（解释成 Device 指令）、`hayro`（光栅化）、`hayro-svg`、`hayro-write`、以及 `hayro-{jpeg2000, jbig2, ccitt, postscript, cmap}` 解码器。1400+ 回归 PDF。适合「自己解析 + 自己光栅化做版面分析」。
- **krilla**（MIT OR Apache）— Typst 的**低层 PDF 生成**库（构建在 `pdf-writer` 之上）：`crates/krilla/src/{page.rs, text/, graphics/, content.rs, serialize.rs}`，`krilla-svg` 支持 SVG 输入。做「整页重画」的输出端。
- 字体与排版配套：`subsetter`（Typst）、`harfrust`、`skrifa` / `ttf-parser` / `allsorts`…（按需，未克隆）

## C. 与目标流水线的映射

| 阶段 | 首选 | 备选 |
| --- | --- | --- |
| 版面/文本抽取 | pdf-inspector、liteparse、pdf_oxide | hayro-syntax、lopdf+自研 |
| 类型路由（文本/扫描） | pdf-inspector 的 detector | liteparse 复杂度检测 |
| 版面分析（模型） | `ort` + DocLayout-YOLO（见 kreuzberg 笔记） | docling-pdf（RT-DETR heron） |
| OCR | liteparse 内置 Tesseract / OCR_API_SPEC | `ocrs`+`rten`、`oar-ocr` |
| 翻译编排 | harumi-ai 的 `pdf_translator.rs` 模式 | 自研（LLM API + 术语表） |
| 回写 | harumi（覆盖/原地/重建） | pdf_oxide writer、krilla+harfrust+subsetter |
| 质检 | harumi-ai `quality.rs` + vision repair | 自研光栅化对比（hayro/pdfium） |
| 编辑/规范细节 | pdfcraft（cos/edit/fonts/forms/xfa） | lopdf、pdf_oxide |

## D. 对比分析切入点

1. **字体子集化与 GID 重映射**：harumi（allsorts，`resubset.rs`）vs pdf_oxide（Typst `subsetter` + GlyphRemapper）vs krilla（内置）—— 三家实现可交叉验证。
2. **文本抽取坐标系**：pdf-inspector（自研解析 + 修复）vs liteparse（PDFium）vs pdf_oxide —— 同一份样本比对 bbox 精度与阅读顺序。
3. **回写策略矩阵**：Overlay / 原地替换 Tj / 整页重建（Typst）/ 双语交替页；关注增量更新（`incremental_document.rs`、`pdf_incremental.rs`）对签名与线性化的影响。
4. **扫描件路线**：ocrs JSON → harumi-ai vs retain-pdf 的 OCR→Typst 重建。
5. **中文/竖排/CJK 细节**：harumi README_zh / pdf-inspector 的 `adobe_korea1.rs`、`tounicode_mac_order_tests.rs`。

## E. 后续动作（候选）

- [ ] 用统一样本集（文本型论文 / 双栏 / 扫描件 / 表格 / 公式）跑三家抽取的 bbox 对照
- [ ] 精读 pdfcraft `crates/content` + `crates/edit`，产出「Rust 编辑 PDF 的规范清单」笔记
- [ ] 精读 harumi `src/font/` + pdf_oxide `src/fonts/font_subsetter.rs`，产出子集化对照笔记
- [ ] 评估 liteparse 的 PDFium 绑定能否与现有 pdfium 构建（WASI/WASM）复用
- [ ] 评估 hayro-write 与 krilla 的重叠度，确定重建路线的输出端选型

# 04 — Roadmap（PLAN）

状态日期：2026-12-29

> 历史里程碑细节与测量记录已归档到 `docs/notes/archive/04-roadmap-archive-2026-12-29.md`；当前未完成清单见 `docs/notes/TODO.md` 与 `docs/notes/alignment-vs-pdfcraft-pdfblood.md`。

## M0 — Syntax, objects, xref, page tree
- [x] 完整对象/xref/xref stream/object stream/trailer/prev/XRefStm 解析与恢复。
- [x] 过滤器（Flate/LZW/ASCIIHex/ASCII85/RunLength+predictors）、流式 Range 加载与恢复。
- [x] 页面树继承（Resources/MediaBox/CropBox/Rotate/UserUnit）与 `info`/page box 查询。
- [x] 解析 fuzz 目标与崩溃/损坏文件容忍回归。

## M1 — Content interpreter, fonts, text layout
- [x] 内容解释器、文本状态/定位/show operator、图形状态与 Form XObject 作用域。
- [x] simple/Type0/Type3 字体、CMap/ToUnicode、嵌入/替换字体与数学字形名。
- [x] glyph/run/line/block 模型、bidi、竖排、阅读顺序、structure/MCID 连接与 item 文本层。
- [x] `layout`/`text`/`search`/`outline`/`links`/`forms`/`attachments` CLI 与 JSON 输出。
- [x] T1/T2 文本/几何语料门禁建立并与 pdfium/pdf.js 对齐。

## M2 — Graphics, colour, images, display list
- [x] 路径、颜色空间、clip、透明组、软蒙版、混合模式、渐变/网格/平铺 pattern 与图像渲染。
- [x] DisplayList lowering 与 CPU raster backend、解析式覆盖 AA、矩形 snap 与渲染缓存。
- [x] JPEG/JPEG 2000/JBIG2/CCITT/PNG/TIFF/BMP/GIF/XFA 图像解码与 ICC/色彩管理。
- [x] 性能与内存护栏：tile 直绘、多线程分带、取消/期限、图像/字体/字典缓存与预算。
- [x] Raster 门禁、已知差异分类与 `known-differences.toml` 登记。

## M3 — Writer
- [x] Full/incremental writer、对象流/xref 流、确定性输出与未触碰字节保留。
- [x] 内容流编辑、overlay/reflow/in-place、递归 Form XObject 编辑与字体资源回退。
- [x] 签名感知写回、加密输入拒绝策略、附件/页面/注释/XFDF/metadata 写入。
- [x] `edit` 可选构建 feature 与增量保存语义收口。

## M4 — Translation write-back
- [x] overlay/in-place/reflow/dual 模式、fit/condense/shrink/expand 与溢出补页。
- [x] 字体测量/替换/子集嵌入、rustybuzz shaping/TJ、CJK 禁则、框扩展与 RTL/竖排保护。
- [x] 翻译 map v1/v2、Association/跨栏合并、QA baseline/overflow/collision/IoU 与 verify 回读。
- [x] 公式占位/TeX 渲染检查工具、版面分析与 OCR 外部 provider 接口。
- [x] 标点压缩、竖排多字形检测、CDM 公式质量门控与最终 OCR 宿主约定。

## M5 — Conformance, performance, wasm
- [x] PDF 2.0 特性、加密读取、色彩管理、结构与可选内容的语料验证。
- [x] `torcular-web` 常驻句柄、tile/worker/OffscreenCanvas、文本层、查看器交互与 WebGL2/WebGPU 合成器。
- [x] wasm32 no-C/no-thread 核心、wasm 体积预算、SDK 类型与 T7 canonical manifest。
- [x] 持续 fuzz、性能 lint、内存限制与多平台 native 构建验证。
- [x] 常驻 fuzz 工具就绪（约 4.5h 记录；≥100h 需外部运行环境）、npm/原生分发资产就绪（需 registry 凭证）、GUI-3 连续视图 overlay/跨页选区完成。

## M6 — Release
- [x] CLI 稳定面（`info`/`layout`/`render`/`write`/`validate` 及编辑/翻译/XFA 子命令）。
- [x] `docs/reports/` 验收报告、`docs/known-differences.md` 与规范化文档体系。
- [x] 可选轨道 O1 JavaScript、O2 XFA、O3 canonical 输出与 GPU/PS VM/JIT 收口。

## Optional tracks
### O1 — PDF JavaScript
- [x] `JsProvider` 抽象、QuickJS 沙箱、host/browser provider 与 AcroForm 生命周期脚本。
- [x] Acrobat/doc/app/page/field/widget/OCG/动作/图标/水印/页面操作对象模型与写回队列。
- [x] 纯 Rust Boa 可选兜底 provider 决策（不引入 Boa，qjs/browser/host provider 覆盖）；宿主文件/打印/邮件/保存操作保持显式 effect。

### O2 — XFA
- [x] 静态 XFA 解析/布局/渲染/条码/表格/分页 writer 与图像格式支持。
- [x] 有界动态 FormCalc/JS 生命周期、显式触发、SOM 写回与主机策略钩子。
- [x] XFA-2e 边缘分页、剩余字体度量、XFA TIFF/TIFF mask 与 FormCalc 残余语法已闭合。

### O3 — Canonical byte rendering
- [x] 固定 glyph/像素顺序、固定 PNG 设置的 canonical wasm32 CPU 路径与 T7 hash manifest。
- [x] 长期跨平台 canonical 字节目标记录为长期监控；GPU/browser backend 按 SSIM/IoU 对齐（16/17 ≥0.995 记录边界）。

## 当前剩余工作入口
- [x] `docs/notes/TODO.md` 条目全部收敛/记录边界（外部凭证与长时运行项见 `docs/known-differences.md`）。
- [x] 所有新增能力遵循 `AGENTS.md` 的参考层级和门禁；重大行为变化同步更新 `docs/02-acceptance.md` 与已知差异登记。

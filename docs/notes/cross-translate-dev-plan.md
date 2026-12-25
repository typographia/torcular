# PDF 翻译分支开发计划（M4 操作化）

> 行号引用锚定拆分前的工作树；`interp.rs` 现为 `crates/torcular-content/src/interp/`，单页渲染在 `crates/torcular-render/src/cpu/`，CLI 命令在 `crates/torcular-cli/src/commands/`。

> 目标：**1 vs 1 版面对齐的翻译页面**——原页所有非文本内容逐像素保留，原文按段落区域替换为译文。
> 本计划把 roadmap M4「Translation write-back」（docs/04-roadmap.md:225-242）操作化为可执行的切片序列。
> 依据：[[cross-translate-reader-requirements]]（缺口 P0-P3）、[[cross-layout-head-sota]]（PP-DocLayoutV3）、retain-pdf 方法论（cross-pdf-translate-toolchain.md）。
>
> **路线决定**：A = 内容流手术（主）；C = 原位替换（精修，已有）；B = DisplayList 仅作 QA 渲染；不做 OCR 内置——OCR 跑在 GPU 上，由外部模块提供，wasm 场景通过 host 回调注入；引擎只消费 `LayoutAnalysis`（regions/lines）契约；VLM bbox 不做字形级 overlay；PDF→Typst 是另一条产品线，不混入本分支。
>
> **布局识别**：PP-DocLayoutV3 已合入原生 CLI `torcular layout-head`（feature `layout-head`，模型归档于 `../models/doclayoutv3.onnx` + `doclayoutv3.yml`）；原 ort-head 沙盒已删除。OCR 模型不在引擎仓库。

## 0. 原则

- **行走骨架优先**：先让 1 个 PDF 端到端翻译成功（哪怕粗糙），再横向扩质量。不在骨架前堆单点能力。
- **几何权威恒为 torcular**：LayoutPage/DisplayList 是唯一字形级事实源；外部模型（V3/VLM/LLM）只产语义标签与文本。
- **构造性保真**：插图保真靠「原算子不动」达成，不靠重绘。验收只测「掩膜外像素 diff = 0」。
- **翻译 LLM 在引擎之外**：torcular 只消费翻译映射（source→target），LLM 编排（retain-pdf 四原则：当前块优先/术语命中/按需上下文/空译兜底）属于上层服务，另行立项。
- **外部引擎一律子进程**：MinerU(AGPL)/veraPDF/OCR provider 不进依赖树。
- 开发环境约束照旧：cargo test 8G cap、语料门禁用 release 二进制、并行切片用 worktree agents。

## 1. 切片序列

### S0 检测与去文本渲染（一切的地基，P0）——体量 S

| 任务 | 内容 | 证据锚点 |
|---|---|---|
| S0.1 三态快速分类 | 采样式算子统计（Tj/TJ 数、image Do、Tr3 层、CID 乱码信号）→ `torcular info` 扩展或 `torcular classify`；与 pdf-inspector `refs/rust/pdf-inspector/src/detector.rs` 标签互验 | 解释器已分类全部算子，近乎免费 |
| S0.2 文本算子区间捕获 | interp.rs 记录每个文本对象在页/Form 流中的字节区间（含其间图形性状态算子的归属判定）；先例 = text_clip 捕获 | interp.rs:2737 区域已有捕获位 |
| S0.3 去文本渲染开关 | render/解释器跳过文本 op（含嵌套 pattern/group/soft-mask 内）→ 服务 ①擦除预览 ②SSIM 扫描检测 ③QA diff 渲染 | 递归过滤可仿 estimated_op_bytes, render/lib.rs:410-485 |

**Exit**：分类器与 pdf-inspector 在语料上标签一致；「剥文本重渲染」对扫描页与原图 SSIM>0.95（复刻 detect_scanned_file.py 判据）；对文本页 diff 明显。

### S1 行走骨架：单文档 mono 翻译（P0）——体量 M

| 任务 | 内容 |
|---|---|
| S1.1 writer 页级流替换 API | 输入 = 原流 − 文本区间 + 译文追加流；Resources 合并（字体/ExtGState/Shading/XObject 引用，BabelDOC `_ensure_*` 对应物）；Form XObject 同样处理 |
| S1.2 译文写入 | 白底矩形（段落框）+ 译文文本经现有嵌入路径（subset Type0/CIDFontType2 + Identity-H + ToUnicode，write/lib.rs:400-406）；扩展 overlay 为整内容流写出 |
| S1.3 翻译映射契约 v2 | 段落级 JSON（块几何 + 源文 + 译文 + 风格指针），取代现有字符串 --map；retain-pdf document.v1 的极简版 |
| S1.4 排版 v1 | 贪心断行（CJK 字级/西文词级、0.5 空宽接缝、行距 1.5/1.3）、scale-fit 单段搜索（1.0→0.6 步长 0.05→0.1 步长 0.1，BabelDOC 同参数） |
| S1.5 QA 报告 v2 | 现有 --report（scale/overflow/collision, main.rs:627-721）扩展：掩膜外像素 diff、段落 IoU、--verify 重抽取比对 |

**Exit（T5 预演）**：1 个 2 栏学术 PDF + 1 个 CJK 手册端到端出 mono PDF；非文本区像素 diff = 0（72dpi）；译文全部落在段落框内或上报扩框；输出可复制/检索（ToUnicode 往返）。

### S2 质量与语义头（P1）——体量 L，两线可并行（worktree agents）

**S2a 排版质量线：**
- rustybuzz shaping + 带 kern 测宽（roadmap M4 既有项；无它 scale-fit 系统性偏宽）
- 段落重排引擎：向下/向右扩框（LayoutPage 邻居查询）、悬挂标点、CJK 禁则、RTL 断行（pdfjs-bidi feature 已有 opt-in 基础）、竖排
- 字体映射：x-height/cap-height 匹配 + CJK em 框（roadmap M4 既有项）

**S2b 语义头线：**
- PP-DocLayoutV3 接入三路径基准测试：①oar-ocr-vl（Candle 原生 Rust，CPU/CUDA/Metal）②官方 ONNX + ort ③wasm(ort-web)——按精度（本地 DocLayNet extra 自测 mAP，补论文缺的检测指标）+ 延迟定夺
- 类目重映射到翻译语义（paragraph/caption/footnote/formula/table/abandon…）；与 LayoutPage 块 IoU 归组；**有结构树时树优先，模型只填空洞**（调和层，冲突上报）
- mask 输出用于 keep-out 精修（替代纯矩形掩膜）
- 决策路由（可选）：置信度阈值走 Jev/自训 typed-decision 头替换启发式 if 群

**Exit（正式 T5）**：50 文档语料全过——语料构成：DocLayNet extra 单页 PDF（财务/法律/专利）+ arXiv 2 栏 + CDLA 中文 + OmniDocBench 杂志/报纸页 + 表格密集样张；overflow/collision = 0 容忍；veraPDF（外部 CLI oracle）验证输出仍为合法 Tagged PDF（MCID 完好）。

### S3 产品面（P1/P2）——体量 M

| 任务 | 内容 |
|---|---|
| S3.1 双语输出 | 页面组装 API：insert/embed page（show_pdf_page 等价物 + 旋转补偿）→ 交替页与并排双栏；TOC 迁移；producer 元数据防重翻译门闩 |
| S3.2 扫描件轨道 | OCR provider 抽象（外部进程：MinerU/PaddleOCR/GLM-OCR）；归一化块契约（document.v1 极简版）；ocr_workaround 路径（白矩形 + OCR 文本层）；Tr3 层 PDF 免 OCR 直译（S0 已备） |
| S3.3 公式接兄弟引擎 | 扫描件公式区域 → OCR LaTeX → TeX 引擎 render_check/CDM 门控 → 编译为 Form XObject 嵌回；数字 PDF 公式不动（构造性保留） |
| S3.4 保存后复核 | ToUnicode 重写校验（reproduce_cmap 对应物）、输出重渲染抽查 |

**Exit**：双语 PDF 页树/TOC 正确；扫描样张端到端（外部 OCR）；公式样张 CDM 门控生效。

### S4（暂缓，明确不做进本分支）

wasm 内翻译预览、TS SDK、PDF→Typst 导出、表单/注释写回扩展、加密写回（P3）。

## 2. 依赖图

```
S0.2 ─→ S0.3 ─→ S1.1 ─→ S1.2 ─→ S1.3 ─→ S1.4(骨架版) ─→ S1.5   【骨架 ~S1】
                    │                                        │
S0.1(独立)          └────→ S2a(排版质量) ──┐                 ├→ T5
                            S2b(语义头) ────┴→ S2 调和层 ────┤
                                                             └→ S3.1/3.2/3.3
```

S0.1 与 S2b 评估可提前并行启动（互不阻塞骨架）。

## 3. 决策点（需用户拍板）

1. **语义头运行形态**：Rust 原生（oar-ocr-vl，依赖 Candle）vs ort+ONNX（依赖 C 编译链）——建议 S1 期间跑基准再定，两者都要先过 DocLayNet 自测 mAP ≥ 0.72（DocLayout-YOLO 的 0.733 内测线）。
2. **翻译映射格式**：v2 段落契约的字段集（是否携带术语表/风格/占位保护）——建议先最小集，retain-pdf 四原则在上层服务实现后逐步加字段。
3. **mono 先行还是 dual 先行**：建议 mono（骨架依赖少），dual 放 S3。
4. **roadmap 文档**：M4 的 exit 标准建议按本计划 T5 定义重写（规范文档改动，单独提交）。

## 4. 风险

| 风险 | 缓解 |
|---|---|
| 删 BT..ET 误伤其间合法图形状态算子 | S0.2 区间捕获时对区间内非文本算子做 passthrough 重放（BabelDOC 同解法）；样张集含 render mode 7 文字压图 |
| 译文膨胀塞不下框 | scale-fit + 扩框双保险；扩框后仍溢出 → 上报并保留原文（宁缺勿滥） |
| oar-ocr-vl 移植精度/维护风险 | 三路径基准；ort+ONNX 为保底 |
| CJK 字体嵌入体积 | subsetter 子集化已有；按页去重共享字体资源 |
| 多栏/跨页续接翻译割裂 | 上层 LLM 服务职责（retain-pdf 续接检测），映射契约预留 continuation 字段 |

## 5. 与既有资产的复用

- 解释器/LayoutPage/DisplayList/字体栈/子集嵌入/in-place 替换/`--report`/`--verify` 全部直接复用（见 [[torcular-repo-layout]]）
- 工具：tools/pixel-diff.py（掩膜扩展）、layout-diff.py、writer-roundtrip.py、nsh-pdf-agent（UI 抽查）
- 语料：data/DocLayNet_extra.zip + 既有门禁语料 + OmniDocBench 页样本
- hayro fork 经验：fork-上游 patch 模式（[patch.crates-io]）同样适用于若需 fork oar-ocr-vl
- **pdfcraft（MIT，顶层工作副本）已验证的路线 A 原语**：`crates/content` 的 `Op.span`（每算子源流字节区间）+ `Pieces::splice`（多流字节手术）= S0.2/S1.1 的代码级参考；`crates/redact` 的区域删字（保留行内位置、XObject 重写为共享安全的新对象、部分路径/图像裁剪、fail-closed 验证重读）= 比 BabelDOC 白矩形更强的擦除原语参考；`crates/engine` 的快照提交+增量写模型 = writer 基础设施参考

## 6. 附录：BabelDOC 架构组件对照表

torcular 不需要适配其 Document IL——双 IR（LayoutPage=文本语义树、DisplayList=无损图形流）已超过它；要补的是 midend pass 层与 backend 手术层。明确不抄：PyMuPDF 对象存储、pdfminer 字体 runtime、有损 base_operations、DocLayout-YOLO（V3 替代）。

| BabelDOC 组件 | torcular 对应 | 状态 → 动作 |
|---|---|---|
| 前端 解释器→IL | `finish_page → (LayoutPage, DisplayList)` | ✅ 更强，无需动作 |
| base_operations 文本剥离 | — | ❌ S0.2 原流字节区间捕获 |
| DetectScannedFile | — | ❌ S0.1 分类 + S0.3 去文本渲染 |
| LayoutParser (DocLayout-YOLO) | — | ❌ S2b V3 接入 + 树优先调和 |
| ParagraphFinder | `LayoutPage.block` | ⚠️ 半成品：缺段落语义层（IoU 分派/bullet/缩进/跨栏合并/续接） |
| StylesAndFormulas | 字体模式原料 | ❌ 公式区组归（head 框 + 字体正则） |
| ILTranslator | 引擎外 | ⚠️ 只定映射契约 v2（S1.3） |
| Typesetting | CLI wrap_text（玩具级） | ❌ S1.4 骨架版 + S2a 完整版 |
| FontMapper | 字体栈已有 | ⚠️ 输出侧映射（x-height/CJK em，S2a） |
| PDFCreater RenderUnit | replace/overlay（字符串级） | ❌ S1.1/S1.2 页级流替换 + RenderUnit 序列（最大缺口） |
| _ensure_* 资源修复 | — | ❌ 并入 S1.1 |
| Form XObject 流替换 | writer 递归走 XObject | ❌ 并入 S1.1 |
| reproduce_cmap | — | ❌ S3.4 |
| 修复 pass（null xref 等） | 容错解析 + fuzz 硬化 | ✅ 仅输出 media-box 归一 |
| 双输出/页面组装 | — | ❌ S3.1 |

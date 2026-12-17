# 翻译引擎参考：PaperForge-ocr（LLLin000）

> 本地参考副本：`W:\typographia\PaperForge-ocr`（`git clone --depth 1`，
> 提交 `0fc4118`，v0.1.5，Apache-2.0）。不进入 umbrella 依赖图，仅作设计参考。

## 它是什么

学术文档 OCR 结构化引擎：PDF 证据抽取（pypdfium2 C 绑定）→ 快速 XY-Cut++
版面排序 → 混合 ML 角色/对象仲裁（ONNX MobileNetV3 + GBDT/MLP，规则兜底）→
图表配对与归属账本 → GFM Markdown/结构树导出，带健康度门禁与结果哈希。
核心不依赖宿主（Zotero/Obsidian），OCR 提供方以契约接入。

## 对我们的翻译引擎有价值的点（按可落地程度排序）

1. **五层冻结 IR + 决策日志（L1 观测 → L2 证据 → L3 候选 → L4 决定 → L5 投影）**
   - 现状：`torcular-write/src/translate` 在一个 `translate_dual_core` 里同时做
     行提取、类型排版、放置与写入；报告只有聚合数字。
   - 借鉴：为每个 segment 记录 `{source span, 字体/bbox 证据, 候选放置(scale/overflow),
     最终决定, 角色, 跳过原因}`，输出 `translate_decisions.jsonl`，并以其哈希作为
     可复现门禁（与我们 `torcular manifest` 的字节哈希互补）。
   - 收益：QA 可定位“哪一行为什么被缩放/跳过”，重排策略可回放比较，增量翻译可复用。

2. **显式坐标空间（PROVIDER / PDF_USER / PAGE_NORMALIZED / RASTER）与 BBox 空间安全**
   - 现状：我们以 PDF 用户空间微点为主，显示空间在 web/阅读器里临时换算。
   - 借鉴：把“跨空间运算必须显式转换”固化成类型（我们的 `Rect` 是裸结构），
     可消除翻译路径上 Tm/CTM/旋转/裁剪混用导致的定位错位类 bug。

3. **Provider 契约（`ProviderCapabilities` + `normalize_to_raw_observation`）**
   - 现状：`torcular_layout::TranslationProvider` 已有，但缺少能力声明
     （是否保留公式/表格/图表标签、是否支持术语表、最大段落长度）。
   - 借鉴：给翻译 provider 加能力协商 + 统一的“观测归一化”，为后续
     接入多个 MT/LLM 后端（含本地模型）提供同一入口。

4. **XY-Cut++ 快速阅读序（多栏/跨栏）** — *已实现（v1）*
   - 现状：`doc_ir` 的段落/栏合并是启发式；双栏学术 PDF 的阅读序仍是弱项。
   - 借鉴：作为 `LayoutStrategy` 的一个新候选（`Native`/`Exact` 之外的
     `XyCut`），用同一批两栏 fixture 与现有顺序做 A/B，门禁=行序列一致率与
     段落边界 IoU。
- **当前实现**：`torcular_layout::xy_cut_order`（最近切分优先：先判列——垂直
  空隙两侧在 y 上重叠且无跨越框；否则取最上方带切分；叶子自上而下、自左而右）
  ；`LayoutStrategy::XyCut` 在 `translate_dual_core` 里按段落 region 重排，
  现有顺序已等于 XY 顺序时不动（单栏字节不变，`samples/xfa.pdf` 与 Native
  输出 sha256 相同；a11y/tricky 因存在并列区域会重排，属预期）。

5. **图表归属（OwnershipLedger + 配对求解 + Seam 4 回写）**
   - 现状：表格有单元格网格；图/表标题与周边文字的归属没有显式模型，翻译时
     容易把图内标签、坐标轴文字也当成正文。
   - 借鉴：用“归属账本”标记 `figure/table/caption/footnote` 角色，翻译只作用于
     `paragraph/caption`，图表标签默认保留；bilingual 输出时 caption 与图保持配对。

6. **HealthSummary + 降级上报（`hybrid → geom_only → rule_fallback`）**
   - 现状：翻译报告已有 scale/overflow/collision，但“字体降级、结构跳过、
     provider 失败”分散在各处。
   - 借鉴：统一 `TranslateHealth { unplaced, overflowed, skipped_roles,
     degraded_fonts, provider_errors }`，作为 `--report` 的稳定 schema。

7. **TeX 字号矩阵提示**：字号 = `/Fn size × hypot(mat.c, mat.d)`（TeX 用
   `/F1 1 Tf` + `Tm` 缩放）。可作为与我们 `content/font` 字号解析的对照用例，
   加入跨引擎字号一致性测试。

## 明确不照搬

- 不在 torcular 内核里托管 OCR：源码 span 由宿主/OCR 提供方提供（保持零宿主依赖）。
- 不引入 ONNX/GBDT 仲裁模型作为翻译必需依赖；角色判定先用确定性规则 +
  provider 能力协商，模型化留作可选后端。
- 三档 PDF 裁剪/渲染缓存是它的导出需求；我们直接渲染 PDF，不需要复刻。

## 验收建议（若启动）

- `translate_decisions.jsonl` 在固定 fixture 上逐字稳定（两次运行哈希一致）。
- `LayoutStrategy::XyCut` 在两栏语料上的行序一致率 ≥ 现有 Native，且不改变
  单栏文档输出字节。
- 图表保护：对含图注语料，图内标签 0 次被翻译，caption 与图保持相邻。

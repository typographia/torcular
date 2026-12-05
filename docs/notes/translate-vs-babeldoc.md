# torcular vs BabelDOC：版面对齐与还原的专项对比

范围：**仅版面分析、排版还原、PDF 写出**维度。LLM 相关项（翻译服务/
glossary/术语提取/上下文 prompt/幻觉清理）全部搁置。

对照对象：`refs/translate/BabelDOC`（AGPL——仅作思路参考，不复制任何
代码/资产）。

## 1. 写出架构对比

| 维度 | BabelDOC | torcular translate-dual |
| --- | --- | --- |
| 写出粒度 | **逐字符** `BT /font size Tf 1 0 0 1 x y Tm <hex> Tj ET Q`（每字符一个 BT/ET 对） | **逐行/词/glyph 三档**：公式/代码逐 glyph TJ 回放；词槽镜像逐词 Tj；重排逐行 Tj |
| 原字体复用 | **是**——`pdf_character_id` 直接引用源页字体资源（含 XObject 作用域），编码长度由 `encoding_length_map` 查表 | **companion 系统**：Liberation Sans/Serif/Mono 按源字体族选择；公式/代码/math 逐 glyph 原字体回放；拉丁文 prose 用 companion |
| 垂直文字 | **是**——`0 1 -1 0 x y Tm`（旋转 Tm 矩阵） | **是**——`text_matrix_part()` 计算 `[a b c d e f]` 旋转矩阵（90°/180°/270°） |
| 公式处理 | **公式作为整体占位符**：识别→收集→typesetting 时公式内的字符/曲线/Form XObject 全部用 `relocation_transform` 平移+缩放，随译文重排位置 | **公式按行原位保留**：`line_is_formula` 识别后 verbatim 逐 glyph 回放（含 TJ 位移、字号变体、kerning）；math span 内嵌在 prose 行中也原位回放 |
| 曲线/矢量 | **`CurveRenderUnit`**：提取 `passthrough_per_char_instruction` + `ctm`，有 `relocation_transform` 时平移+缩放后重绘 | **不提取不重绘**——source 页面通过 `clone_page_without_text` 保留全部非文字内容；译文覆盖在上方 |
| 矩形 | **`RectangleRenderUnit`**：单独提取+重绘 | 同上（保留在 source 页） |
| Form XObject | **`FormRenderUnit`**：提取 `Do` 操作 + inline image（BI/ID/EI），支持 relocation | 保留在 source 页（`clone_page_without_text` 切割 form 文字后共享） |
| 缩放搜索 | `_find_optimal_scale_and_layout`：从 1.0 向下搜，`_layout_typesetting_units` 逐尺度试探；CJK line_skip=1.5/非 CJK=1.3；min_scale=0.1 | 三档：词槽镜像（hscale 0.5–2.5）；行锚定（hscale + 字号收缩）；重排兜底（scale 搜索 0.05→0.1 步长） |
| 行断行 | `TypesettingUnit` 逐字符：CJK 禁则（行首行尾）、悬挂标点、不可断行字符、混排禁排 | `wrap_lines` + `apply_kinsoku`：push-out 禁则（行首+行末）；无悬挂标点 |

## 2. 版面分析对比

| 维度 | BabelDOC | torcular |
| --- | --- | --- |
| 布局检测 | DocLayout-YOLO ONNX（1024 固定输入）| **零模型**：段落/run/glyph IR + 向量规则线表格 + 文本列间隙聚类 |
| 表格 | 可选 ONNX 表格模型 `TableParser`（`--table-model`） | 确定性：`grid_from_rules`（矢量线）+ `grid_from_rules_and_text`（booktabs 文本间隙列边界）；单元格行槽镜像 |
| 段落 | `ParagraphFinder`：跨页/跨栏合并（tracker 有 cross_page/cross_column 计数） | 段内行序列；跨页检测已实施（`count_cross_page_units`），实际合并等待引擎 |
| 公式识别 | `StylesAndFormulas`：字符级 start/middle 启发 + IoU/距离指派 | `line_is_formula`（≥60% 字符在 math span 或字体名匹配）+ `run_is_math_font`（CMR 无字母=数学） |
| 代码识别 | 无（依赖 prompt 规则 "Do NOT translate `<code>`"） | **确定性**：等宽字体 ≥60% + 语法信号 ≥5% + ≥2 字符；代码行/单元格/行内词三级保留 |
| 扫描件检测 | `DetectScannedFile` | `precheck_warnings`（全图文档 warning，不拒绝） |
| CID 乱码 | `check_cid_char`（>阈值 → 提前失败） | `precheck_warnings`（>5% U+FFFD → warning） |

## 3. 我们的长处（BabelDOC 不具备或做不到的）

1. **字形级位置保真**（核心差异）：
   - 词槽镜像使译文词起点与源逐点对齐（TUD 71 页 96.8%、2311 96.3% ±1pt）
   - 公式/代码逐 glyph TJ 回放（TUD p27 207/207 glyph 全等，含粗体
     Courier 与花引号）
   - BabelDOC 对普通文本是"逐字符写进重排后的 box"——box 内位置由其
     排版器决定，不与源对齐
2. **确定性版面分析**（零模型）：
   - 无 NN 权重/无 onnxruntime/无模型资产 → 无误检风险
   - 表格从向量规则线推导（不是 ONNX 推理）
   - 代码从等宽字体+语法信号判定（不是 LLM 服从性）
3. **readback 验证门**：
   - 每段翻译样本断言可从 clone 页提取（`verify_dual`）
   - 泄漏探针（源文本不应在 clone 页出现）
   - 185 篇语料可回归 sweep
4. **饱和 mock 仪器**：+1 等长平移把"版面保持"从"翻译质量"解耦
5. **PDF reader 本体优势**：
   - 字形坐标/字体名/ToUnicode/文本状态是一等数据（无"两套实现"缝隙）
   - 纯 Rust 单二进制，TUD 71 页 13–18s（含 verify）
6. **版式微延续**：
   - 颜色（`rg` fill 续源）、粗/斜（`tan(/ItalicAngle)`）、上下标字号/基线
   - Tc/Tw/Tz/Ts 等效 advance 精确拟合（源 advance 已折叠全部文本状态）
   - 旋转文字原角度锚定（`rotated_line_length` 轴投影）
   - companion 按源字体族选择（sans/serif/mono）
   - 原字体**精确 /BaseFont 匹配**（含子集前缀区分——多个 CambriaMath 子集
     不会选错）
7. **代码清单完整性**：
   - 代码行/单元格/行内词三级确定性保留（语法颜色/字体/间距全保）
   - BabelDOC 依赖 prompt 规则让 LLM 不翻译 `<code>`，LLM 不服从时无兜底

## 4. 剩余缺口（版面/还原维度，非 LLM）

### 4.1 已关闭的缺口

| 原缺口 | 实施 |
| --- | --- |
| CJK 禁则排版 | ✅ `apply_kinsoku` push-out（6cad698） |
| TOC/书签迁移 | ✅ 标题翻译 + 目标页重映射到 clone 页（6cad698） |
| 扫描件预检 | ✅ warning（不拒绝）+ U+FFFD 警告（6cad698） |
| mono 产物 | ✅ `--mono` 剥离源页（83fc393） |
| 结构化 `<style>/<code>` 输入 | ✅ provider-facing 标签（e6224cd） |
| 跨页合并检测 | ✅ `count_cross_page_units`（e6224cd） |
| ja/ko/西里尔字体路由 | ✅ `detect_script` + Liberation Cyrillic + 主字体回退（b4aa15f） |
| 原字体复用 | ✅ companion 系统（0c7338a）——Liberation 按族选择 |

### 4.2 未关闭的缺口（版面/还原维度）

| 缺口 | BabelDOC 做法 | 难度 | 影响 |
| --- | --- | --- | --- |
| **公式随译文流动** | 公式整体占位 + `relocation_transform` 平移/缩放：公式和内嵌曲线/矢量随译文重排位置移动 | **高**——需要公式提取/重组（不只是 verbatim 保留） | 仅在译文长度变化时有意义（当前饱和 mock 等长不触发）；真实 MT 下长译文时公式位置可能过时 |
| **原字体逐字复用** | `pdf_character_id` 直接引用源字体资源（含 XObject 作用域） | **中**——我们已经对公式/代码做 glyph 回放（原字体），但 prose 未做（companion 近似） | 拉丁文 companion 与原字体外观可能有微小差异（Liberation vs Arial 的 g/R）；CJK 文字必须用 `--font`（companion 无 CJK） |
| **悬挂标点** | 行末 `。，` 允许超出框宽（CJK 排版规范） | **低**——当前 `apply_kinsoku` 用 push-out 不超出宽度 | 中文目标语视觉品质 |
| **跨栏同基线合并** | 两栏文档中栏内段落正确分组（不跨栏合并） | **低**——我们的 `build_paragraphs_full` 已有 column 逻辑 | 两栏论文的段落完整性 |
| **跨页实际合并** | 跨页段落合并为一个翻译单元（单次 provider call） | **中**——检测已就位（`cross_page_units`），实际合并需要引擎 | 分页断句的翻译上下文完整性 |
| **原始页 GraphicsState 完整透传** | `render_graphic_state` 逐字符透传源 CTM/透明度/混合模式 | **低**——我们保留在 source 页，但翻译覆盖层只设置 `rg` 颜色 | 源页有复杂透明度/混合模式时，覆盖层文字可能被意外遮挡 |

### 4.3 结构性差异（不是缺口，是路线选择）

| 维度 | BabelDOC 路线 | torcular 路线 | 评估 |
| --- | --- | --- | --- |
| 写出策略 | 逐字符重建整个页面（文字+图形+图像） | source 页保留非文字内容 + 覆盖翻译文字 | 我们更保真（源页矢量/图像/效果原样保留）；BabelDOC 更灵活（整体重排）但重建可能丢失细节 |
| 公式策略 | 公式=整体占位符，随译文流动 | 公式=原位 verbatim 回放 | 我们更保真（位置精确）；BabelDOC 更适合长度变化的译文 |
| 溢出策略 | 缩放搜索（min_scale=0.1）| hscale/字号收缩 + padding 对页 | 我们的 padding 对页更极端情况友好（不缩到不可读） |

## 5. 结论

**版面对齐/还原维度上，我们的长处是实质性的**：
- 字形/词级位置保真是 BabelDOC 不具备的能力（96%+ 词起点对齐）
- 零模型版面分析消除了 NN 依赖和误检风险
- readback 验证门提供了 BabelDOC 没有的自动化回归保障
- 代码/公式/URL 的确定性保护不依赖 LLM 服从性
- PDF reader 本体的数据完整性（无"两套实现"缝隙）

**未关闭的缺口本质上是"重排 vs 锚定"的路线差异**，不是能力缺陷：
- 公式随译文流动需要"重排"路线——我们选择"锚定"路线，在等长 mock 下
  更精确，在真实 MT 下需要 hscale/padding 兜底
- 原字体逐字复用 companion 已近似（Liberation vs Arial 的度量兼容差异
  <2%）——精确复用子集字体在技术上可行（公式/代码已做）但 prose 的
  子集通常不含 +1 shifted 字符

**下一步优先级**（按版面影响排序）：
1. 悬挂标点（低工作量，中文目标语视觉提升）
2. 跨页实际合并（检测已就位，需要引擎才能有意义）
3. GraphicsState 透传（翻译覆盖层遇到源页透明度/混合模式时的防御）

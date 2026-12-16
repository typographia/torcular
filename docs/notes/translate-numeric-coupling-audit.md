# 翻译版面保持提交审计：规则计算 vs 数值耦合

> 行号引用锚定拆分前的提交 `eb52cff`；模块拆分后的对应位置见 `crates/torcular-write/src/translate/`（clone/typeset/heuristics/anchor/report/dual/verify）与 `crates/torcular-cli/src/commands/`。

范围：`translate-m4` 上本阶段的 9 个提交（`2562c2f`..`95cfd0b`，
词槽镜像/每词样式、TJ 顺序、代码清单、跨行 URL、旋转锚定、文本状态拟合、
字体 companion、区间并集、探针基线化）。

## 1. 判定标准

- **规则计算**：结果由 PDF 原生数据确定性推导——字形坐标、run 的
  基线/字号/字体名、ToUnicode、文本状态（Tc/Tw/Tz/Ts）、向量规则几何、
  Unicode 区块。换语料不需要调数。
- **规则表（经验枚举）**：规则形式明确（"名字含 X ⇒ Y"），但表项由语料
  失败案例回填，需要维护。
- **数值耦合**：行为依赖硬编码常数。分三类：
  - *推导型*：常数替代了一个本可从 PDF 数据算出来的量（解耦后即规则）；
  - *统计型*：常数是语料统计的阈值（多数投票、噪声地板、判别下限）；
  - *策略型*：产品可接受边界（拉伸上限、可读性），不可推导，只需文档化。

## 2. 各提交机制分类

| 提交 | 机制 | 分类 |
| --- | --- | --- |
| 2562c2f | 词槽镜像、每词样式/字号、math 词回放、符号保护 | 规则计算 + 阈值（§5.1/§5.2/§5.4） |
| 946c341 | 原字体回放保留源填充色 | 纯规则 |
| eb52cff | 词槽 = 文本 token → glyph 切片映射 | 纯规则（**消除**了 0.2em 词界耦合） |
| 5a18bbd | 每词基线、segment 基线组 | 规则 + 基线容差（§5.2） |
| ddc739a | 代码清单判别、TJ 顺序、子集前缀名、NFKC | 规则/规范 + 代码判别阈值（§5.4） |
| 851a850 | 跨行 URL 逐字节保护 | 规则（token 语法）+ 长度下限 |
| 0c7338a | 旋转矩阵、轴投影长度、advance 精确拟合、字体 companion | 规则 + 拟合边界与回退（§5.1/§5.6） |
| 2f2434b | 区间并集、精确 /BaseFont 匹配、探针基线化 | 纯规则 + 容差（§5.2/§5.5） |
| 95cfd0b | 样本词边界、最长词探针 | 规则 + 上限/下限（§5.5） |

## 3. 纯规则计算（无耦合，列出规则本体）

| 位置 | 规则 |
| --- | --- |
| `translate.rs:eb52cff` 词槽构建 | 词边界 = 合并文本的空白 token；glyph 归属 = 去空白字符计数的前缀映射；两侧去空白文本必须逐字符相等，否则整行退回无词槽 |
| `translate.rs:2461..` math span 锚定 | 前缀翻译等长（字符数相等）⇒ `glyph_shift=0`（源 x 即精确锚点），否则随流式前缀 |
| `translate.rs:1254` 附近 TJ 顺序 | 字符串在前、位移在后（PDF 规范：TJ 数字作用于其后的字符串） |
| `translate.rs:1642` 子集前缀 | `ABCDEF+` = 6 个大写字母加 `+`（PDF 规范的 subset tag）；匹配顺序：精确名 → 精确 form 字体 → 前缀不敏感兜底（兜底按可编码性择优） |
| `translate.rs:text_matrix_part` | Tm 线性部 = 水平缩放 × 剪切 × 旋转（三角函数；θ=0 退化为旧矩阵） |
| `translate.rs:rotated_line_length` | 旋转行墨长 = 字形原点在文本轴上的投影跨度（90° 文本的 `advance.x≈0`，不能用 advance） |
| `translate.rs:4068` advance 拟合 | 比值 = 源 advance / 字体自然宽（源 advance 已折叠 Tz/Tc/Tw 与 /Widths 漂移） |
| `doc_ir.rs:protected_spans` 区间并集 | 收集 → 排序 → 区间并（代数运算，替代了会产出反转区间的 `last_mut` 写法） |
| verify 双侧 NFKC + 白名单 | 同一规范化应用于 placed 行与探针（U+1D456→i） |

## 4. 规则表（经验枚举，需维护）

每张表的表项、判定顺序、来源案例与维护规则**单独成文**：
[translate-rule-tables.md](translate-rule-tables.md)。

| 表 | 位置 | 内容来源 |
| --- | --- | --- |
| math 字体名片段 | `doc_ir.rs is_math_font`、`translate.rs font_name_is_math` | CM*/STIX/MSAM…；表项随语料回填 |
| 等宽/无衬线/衬线家族名 | `translate.rs font_name_is_monospace/_sans/_serif` | Courier/CMTT/Consolas…、Arial/Helvetica…、Times/NimbusRom…（`nimbusrom` 即语料回填项）；有单测钉住 |
| 符号保护区间 | `doc_ir.rs keep_symbol_char` | Unicode 区块（U+2190 箭头等），规范规则 |
| 探针符号集 | `translate.rs probe_has_notation` | 希腊/关系/大算子，规范区块 |
| URL 续行判别 | `translate.rs starts_url_continuation` | `//`、`www.`、token 含内部 `./%#&=~?` |
| 代码信号字符集 | `translate.rs looks_like_code` | `{}[]();=<>#&|+*/_"\$%^~`` |

## 5. 数值耦合清单（根因 → 对应计算规则）

### 5.1 宽度归一与缩放

1. **`HSCALE_MIN=0.5 / HSCALE_MAX=2.5`**（`translate.rs:889,1986`；词镜像
   `:2619`；advance 拟合 `:4071`；padding `:4382`）
   - 根因：译文宽/源墨宽比值偏离 1 时先水平缩放，越界才缩字号；0.5/2.5
     是"看起来还是同一行"的拉伸边界（<0.5 笔画交叠，>2.5 字距断裂）。
   - 对应计算规则：**比值本身是规则**（源墨宽来自 glyph 坐标，目标宽来自
     输出字体度量）；边界是**策略常数**，语料实测（shift+zh，185 篇）在
     界内的占绝对多数，越界走字号收缩兜底。保留并文档化。
2. **越界字号收缩 `size *= ratio/0.5`**（`:942,2083`）——策略：总宽必须
   等于源宽，溢出优先缩字号而非溢出单元格。
3. **重排兜底参数**（`translate.rs:606,973-995`；既有，cell 无源行时使用）
   - `line_skip=1.5`：根因 = 用 1.5 倍行距近似源行距。**对应规则：源行距
     可直接从 IR 取**（相邻源行基线差/字号）——P1 解耦项。
   - `scale_floor=0.3`、`usable_height=0.92`、搜索步长 0.05/0.1 与 0.6
     换挡：策略/搜索效率常数。
4. **TJ 位移输出阈值 `|adj|≥0.5`（1/1000 em 单位）**（`:1254`）
   - 根因：浮点噪声地板；0.0005 em 在 8pt 下 ≈0.004pt，与 TJ 数值常用
     整数精度一致。规则：任何非零位移都应写入；阈值即精度单位。保留。

### 5.2 基线与行归属（审计发现：**四处阈值不一致**）

5. **`0.5pt`**：segment 基线分组 `translate.rs:1951`；词混合 y 判定
   `doc_ir.rs:1351`；`size_pt>0.5` 有效性下限（多处）。
   - 根因：IR 基线是整数微点，同一视觉行的 run 基线在规范 PDF 中**严格
     相等**；0.5pt 吸收的是提取器把相邻 run 并入一行时的舍入/合成误差。
   - 对应计算规则：同一基线 = 差 < 坐标量化带（建议 `max(0.05pt,
     0.02×size)`）；上标/下标判定 = 位移 ≥0.15×字号（排版学上标 rise
     ≈0.3–0.45em，正文 run 差 <0.1em）。0.5pt 在 4pt 小字上 =0.125×size，
     与 0.15×size 交叠——**潜在误判点**。
6. **`0.7pt`**：verify placed-row 聚类 `translate.rs:3533`；探针基线组
   `:1338`。
   - 根因：per-run 基线保留后，同一行的多个 piece 基线可差零点几磅；
     0.7 依据语料测量（Jones1990 公式行差 ≤0.7）。
   - 对应规则：聚类容差 = 行内基线抖动上界，可推导为
     `min(相邻行距, 0.1×size)`。与 0.5pt 不一致——**建议统一为一处
     具名常量并按 size 缩放**（P2）。
7. **`max(size*0.15, 0.5)`**：run_shifted（`translate.rs:2156,2296,2426`）
   - 根因：上下标基线位移 ≈0.3em、非上下标 <0.1em，0.15em 是分界。
   - 规则：位移 >0.15×字号 ⇒ 用 run 自身基线。统计型（排版学+语料），
     建议与 5/6 统一。
8. **字号容差 `0.05pt`**：span 合并 `doc_ir.rs:398,428`；词混合
   `doc_ir.rs:1339`；run_sized `size*0.05`（`translate.rs:2165` 等）
   - 根因：IR 字号是整数微点，不同 Tf 值本可严格不等；0.05pt 是对
     四分之一点量化（`doc_ir.rs:945` 的 `size*4 round`，**既有规则**：
     PDF 字号常按 0.25pt 档书写）的对齐带。
   - 对应规则：字号不同 = 量化档不同（`round(size*4)` 不等）。0.05pt 与
     0.25pt 档兼容，属量化带常数。

### 5.3 词界与空格

9. **`space_em = size/5`（0.2em）**：styled_runs `doc_ir.rs:350`；
   segment 合并 `doc_ir.rs:1189`、`translate.rs:2175`；探针拼接同函数。
   - 根因：run 间隙要么是词空格（空格字形步进，拉丁字体典型 0.25em），
     要么是 kerning（<0.1em）；0.2em 取在两者之间。
   - **对应计算规则：间隙 ≥ 该字体空格字形的 advance ⇒ 词空格**
     （可从 /Widths code 32 或字体度量取）。建议 `Font` 暴露
     `space_advance`，阈值 = `0.8×space_advance`，无度量时回退 0.2em
     （P1 解耦项）。
   - 备注：`eb52cff` 已把**词槽切分**从该阈值解耦（token→glyph 映射），
     残余使用点只影响合成空格、segment 合并与探针拼接。
10. **`two_em = size*2`**（`doc_ir.rs:995,1188`）——row_like/单元格间隙
    判别。根因：单元格 padding ≥2em、正文词距 <1em；对应规则：有规则线
    时列边界由向量规则聚类决定（`grid_from_rules*` 已实现），2em 是无
    规则线时的兜底。统计型。
11. **旋转行长度**：最小正间隙 `>0.05pt`（`translate.rs:1420`）；尾字形
    advance 回退 `0.5em`（`:1425`）。
    - 根因：0.05pt 是重复坐标/重叠字形去重地板（量化带）；0.5em 是拉丁
      平均字宽近似。
    - 对应规则：尾字形 advance = 投影间隙的**中位数**（当前回退 0.5em，
      P1 解耦项）；0.05pt 与 §5.1-4 同为精度地板。

### 5.4 内容判别（代码 / 数学 / URL）

12. **代码判别**：mono 占比 ≥60%（`translate.rs:1831,1854`；行内
    `:2593`）、信号字符 ≥2 且密度 ≥5%（`signals*20>=total`，`:1800`）、
    `total≥4`（`:1854`）、分组上限 64（`:1952`）。
    - 根因：等宽字体是 PDF 原生信号（规则），但"以等宽为主"需要多数
      判定；60% = 多数投票（>50% 即可，60% 留混排余量）；5% 密度与 ≥2
      个信号字符排除只含个别括号/连字符的普通句子；total≥4 排除极短行；
      64 是病态输入保险丝。
    - 对应规则：多数投票的规范形式是 `>50% + 平局规则`。语料实测（TUD
      p27、ER2003、Vienna 代码行 mono ≥95%，散文 ≤20%），60% 两侧均有
      余量——**统计型，有测量依据**；建议具名常量并注释来源（P2）。
13. **数学行 ≥60%**（`translate.rs:1604` `math_chars*5>=chars*3`）——
    同 12 的多数投票；配合字体名片段表（规则表）。
14. **URL 续行首 token ≥4 字符**（`translate.rs:1474`）
    - 根因：排除 "The"/"And" 等短词被误判为域名；规则本体是"token 含
      URL 语法字符（内部点/斜杠/…）"，长度下限是噪声地板。统计型。
15. **DOI `10.` + ≥4 位数字**（`doc_ir.rs:1491-1497`）
    - 对应规则：DOI 注册号（10.xxxx）前缀最少 4 位——**规范规则**
      （DOI Handbook：registrant code ≥4 位），非经验数。

### 5.5 验证门（verify）

16. **`probe_tokens ≥8 / probe_letters ≥8`**（`translate.rs:3738-3739`；
    前缀 `:4828`）
    - 根因：泄漏探针需要足够判别力；<8 字母的探针要么在 placed 白名单
      中必命中（假阴性），要么短词全页都是（假阳性）。
    - 对应规则：判别下限 = 使探针 token 在单页 token 流中期望唯一的最短
      长度；语料观测：4 字符数字标签即歧义，≥8 字母未再观察到歧义命中。
      统计型（有依据）。
17. **样本 24 字符上限 / 最长词 ≥4**（`:3699,3705,4810`）
    - 24 = 报告可读性（策略）；词边界化消除字距排版截断（95cfd0b）；
      ≥4 = 单词判别下限（统计）。
18. placed-row 容差 0.7（见第 6 条）。

### 5.6 合成样式与单元格

19. **`SYNTHETIC_ITALIC_SHEAR=0.2126`**（`translate.rs:1277`）
    - 根因：拉丁斜体典型倾角 12°，`tan(12°)=0.2126`。
    - **对应计算规则：剪切 = tan(源字体 /FontDescriptor /ItalicAngle)**
      （PDF 原生数据，P1 解耦项），仅当无倾角数据时回退 tan(12°)。
20. **合成粗体描边 `0.03×size`（下限 0.08）**（`translate.rs:4161`）
    - 根因：Regular→Bold 的视觉干量增量 ≈30–40% stem，用 3% 字号描边
      近似半增量。
    - 对应规则：描边宽 = (bold_stem−regular_stem)/2，可由两字体的
      OS/2.usWeightClass 或 stem 表推导；companion 无粗体文件时 3% 为
      统计近似。策略+统计。
21. **单元格内边距 2pt/0.5pt**（`doc_ir.rs:2109-2110`）
    - 根因：避免译文压线；2pt ≈ 表格 padding 惯例。
    - 对应规则：可取 `min(2pt, (cell_width−text_width)/2)`；现为策略。

### 5.7 既有常数（参与本次路径，一并登记）

22. `guess_class`（`doc_ir.rs:600-615`）：页边带 = 页高/8（对应规则：
    版心外区域，可由正文块 bbox 推导）；单行 ≤120 字符；标题 ≥1.3×body
    （相邻字号档 ≥1.2×，排版学）；图内文字 <75% body（`size*4<mode*3`）。
23. 表格规则线（`interp.rs page_rules`，既有）：线宽 <1.5pt 且长 ≥3pt
    （规则线 0.5–1pt，下划线/图形 ≥2pt）；booktabs 列隙 ≥3pt；行同意
    `(rows*6+9)/10` = ceil(0.6·rows) 的整数实现；网格覆盖 ≥50%（多数）；
    近邻容差 `distance*5<=width*3`（60% 宽，多数）。
24. 字号聚类 `size*4 round`（`doc_ir.rs:945,1154`）：0.25pt 量化档，
    规则型量化。

## 6. 结论与解耦建议

**P1（可立即解耦为 PDF 规则）— 已实施**
- 0.2em 词空格 → **该行实际绘制的空白字形步进中位数 × 0.8**
  （`doc_ir::space_gap_threshold`、writer `space_gap_threshold_pt`）；
  无绘制空格时回退 0.2em = 0.8 × 0.25em 拉丁标准空格（回退值即原值，
  行为兼容）。单测 `space_gap_uses_the_painted_whitespace_advance`。
- 斜体剪切 0.2126 → **tan(/FontDescriptor /ItalicAngle)**，无角度回退
  tan(12°)。通路：`GlyphStyle.italic_angle_mdeg` → `TextRun` →
  `SourceRun/SourceLine.italic_angle_deg` → `TypesetLine.italic_shear`。
  单测 `synthetic_shear_follows_the_source_italic_angle`。
- 旋转尾字形 0.5em → **投影间隙中位数**（`rotated_line_length`），
  0.5em 仅作无间隙时的退化回退。
- 重排 `line_skip=1.5` → **源行距**（`source_line_pitch`：相邻基线差
  中位数 / 段落字号，1.0–3.0 带内才采用），用于 `typeset_paragraph`
  与 `typeset_cell` 兜底。单测 `reflow_pitch_comes_from_the_source_baselines`。

**P2（统一与具名，消除不一致）— 具名已完成，数值统一待语料复测**
- 已具名（值未变，行为兼容）：`PLACED_ROW_TOL_PT=0.7`（两处共用）、
  `BASELINE_GROUP_TOL_PT=0.5`、`RUN_SHIFT_RATIO=0.15`、
  `CODE_MONO_SHARE=0.6`、`CODE_MIN_SIGNALS=2`、`CODE_SIGNAL_DENOM=20`、
  `PROBE_MIN_TOKENS=8`、`ITALIC_FALLBACK_DEG=12°`。
- 尚未统一为 size 相对公式（`max(0.05pt, 0.02×size)`）：改值会改变
  行为，需先用 185 篇 sweep 复测基线后单独提交。

**P3（策略常数，保留并已文档化）**
- 0.5/2.5 拉伸界、0.3 floor、0.92 usable、2pt inset、0.03 描边、
  0.08 下限、64 cap、24 字符样本上限。

**规则表维护规则**：每个表项（字体名片段、家族名）必须可追溯到一个
语料失败案例（如 `nimbusrom` ← NimbusRomNo9L 衬线识别失败），并由单测
钉住（`source_faces_select_their_companion_family` 等）。

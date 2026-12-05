# 生产级 PDF Reader 差距评估：以替换浏览器内 pdf.js 为目标

> 2026-11-09。对象：Torcular（本仓库） vs pdf.js 内置阅读器。
> 结论先行：**核心解析/渲染引擎已接近可产品化；浏览器查看器层（加载、API、
> UI、字体、健壮性）仍是 demo 级，距离替换 pdf.js 主要差在“外壳”而不是
> “内核”。**

## 1. 已经达到生产可用水平的部分

- 解析/恢复：xref 表/流、对象流、增量更新、损坏文件重建，228 个 FRC 文件中
  仅 1 个 pdfium 也打不开的文件被拒绝；本轮的注释/字符串/拼接对象、截断
  predictor、缺失 `]`、Identity 加密等修复见 `docs/notes/auto-parser2.md`。
- 渲染覆盖：C2 836 文档 **821 pass / 10 fail / 5 skip（1.20%）**，剩余失败均为
  参考光栅化差异（字形 AA、199 段渐变采样相位），不是内容缺失；阴影 1–7、
  透明组/混合模式、图像解码（JBIG2/JPX）、软掩模、Type3、图案均通过语料。
- 文本语义：T2 **490–494 pass / 0 fail / 342–346 skip**（skip 中 308 个是无
  文本页面，5 个是 pdfium 也拒绝的加密文件）。
- 字体：TrueType/CFF/Type1/Type3、Differences、ToUnicode、seac、标准 14 字体；
  本轮又修复了「CFF 子集 + 稀疏 Differences + 纯 AGL charset 名」导致整页
  变成占位框的问题（BabelDOC 双语 PDF 的英文页）。
- 写入/表单：fill/flatten、外观生成、增量写；浏览器层尚未暴露。
- 内存安全：核心 `unsafe_code = "forbid"`，wasm 沙箱；解压有上限。

## 2. 量化现状（本轮实测）

| 指标 | 数值 | 说明 |
|---|---|---|
| wasm 体积 | **9.8 MB raw / 5.27 MB gzip** | 已接 `wasm-opt -Oz`；pdf.js 核心约 1.5 MB gzip + 按需资源 |
| 54 MB PDF 打开 | 146 ms，RSS **+212 MB** | 整文件复制进 wasm 线性内存 |
| 7 MB PDF 打开 | 68 ms，RSS +42 MB | 约 6 倍文件大小 |
| A4 300 dpi 渲染 | 663 ms，峰值 RSS **+472 MB**（54 MB 文档）；超过 48 MiB 栅格时走 tile 路径 | 混合：小页整页、大页按 tile |
| 54 MB PDF 惰性打开 | 41 ms，RSS **+99 MB** | shell + 按页闭包；eager 为 121 ms/+212 MB |
| 54 MB PDF 范围打开 | 打开取 **0.6%** 字节，第 1 页闭包 **1.3%** | HTTP/File Range；wasm 只保留窗口与 16 MB 块缓存 |
| 56 MB 论文（2 页已渲染） | wasm **36 MB**，取 3.1% 字节 | 缩略图绕过解码图像缓存；内存由页面图像决定 |
| 50 MB 稀疏 fixture | wasm 线性内存 **9.3 MB**，仅取 70 KB | 大块未引用对象从不进入 wasm |
| 长文档页工作集 | 渲染/位图缓存 **≤10 页**；缩略图 **≤64** | 视口外页面释放 canvas/文本/链接层；outline 单独保留 |
| A4 600 dpi tile 渲染 | **2.2 s**，峰值 RSS **+391 MB** | 546 个 tile；解码图像 LRU + op bbox 剔除（4.5x） |
| 真实论文文本抽取 | 41 篇中 27 通过 / 14 失败 | 失败主要是双栏同基线行被合并、连字/空格差异，不是文本丢失 |
| 真实论文像素 | 41 篇中 23 通过 / 18 失败 | 失败 MAE 多在 0.026–0.05，属字形 AA；阈值（>8 像素 ≤15%）偏严 |
| 模糊测试设施 | 无 `fuzz/`、无 cargo-fuzz/AFL | 与 pdf.js 多年 fuzz/CVE 积累差距大 |

## 3. P0：替换 pdf.js 之前必须补齐

### 3.1 加载与内存架构（最大风险）

- 流式**摄入**已提供：wasm `PdfLoader`（`set_length`、`append`、`append_at`、
  `missing_ranges`、`finish[_for_editing]`、`finish_lazy`）与浏览器侧
  `PdfStreamLoader`（`File` 分块读取、HTTP `HEAD`+`Range` 并发下载、进度/abort）。
- **惰性对象加载**已落地：`Reader` 改用 `Cow` 缓冲并新增 `read_shell`，只解析
  目录、页面树和页面字典；`open_lazy` 在渲染/文本/outline/links/forms 时按页面
  闭包调用 `get_object`（跳过 `/Kids` 与 `/P`，避免把整本文档拉进来）。
  54 MB PDF：打开 121 ms/+212 MB → **41 ms/+99 MB**；显示列表仍按页缓存。
- **真正的随机访问源已落地**（2026-11-09）：`Reader` 增加 `RangeSource`
  （`ensure`/`ensure_object`/`ensure_xref_at`），只取 header、xref 段（含
  `/Prev` 链）、页面树和真正解析到的对象区间；间接 `/Length` 会从对象字典
  字节里预取。浏览器侧 `PdfFileRangeReader`（`FileReaderSync`）和
  `PdfUrlRangeReader`（worker 同步 `XMLHttpRequest` + Range，200 时整份缓存）
  通过 `TorcularDocument.openRanged(length, read)` 接入；worker/viewer 默认
  走 ranged，加密或 xref 损坏时自动回退到整文件流式加载。
  实测 56 MB 论文：打开只取 **0.6%** 字节，解析第 1 页闭包后 **1.3%**；
  54 MB 文档滚动/缩略图也不再整份下载。
- `LazyReader::catalog_document` 只沿调用方请求的目录键走（outline/
  page-labels/metadata 不再因遍历 catalog 把全部页面拉进来）；缩略图
  IntersectionObserver 以滚动 `aside` 为 root。
- **查看器页工作集有界**（2026-11-09）：viewer 只保留视口附近最多 10 页的
  渲染状态；离开窗口的页面由 worker `release` 释放 display list、整页 raster
  并置空 OffscreenCanvas，主线程重建占位 canvas、清空文本/链接层，滚回时按需
  重渲染。缩略图另有 64 个的 LRU（只淘汰不可见的，观察器保持订阅），
  display list 缓存另加 **48 MB 字节预算**；离开窗口的 pending 渲染发送
  `cancel`，worker 在 tile 之间释放画布，快速跳页不会堆积队列。outline 数据
  单份保存。打开新文档会 `close` 旧文档，释放 worker 缓存。
  验证：506 页文档滚到第 250 页、1658 页加密文档滚到第 800 页，渲染页数均
  为 3–10；缩略图在侧栏长滚动后稳定在 64。加密文档无法 shell/range 打开，
  自动回退整文件 eager。
- **窗口化缓冲已落地**（2026-11-09）：`RangeSource` 模式不再分配文件长度的
  `Vec<u8>`；`SparseStore` 只保留最多 16 MB 已取块，解析时把当前对象/xref
  段拷入连续的 parse window。xref 合并后会抽样校验对象头，系统偏移错误
  的文件回退到整文件重建（此时才会临时占用文件大小）。50 MB 稀疏 fixture
  （一个 50 MB 未引用流）打开后 wasm 线性内存 **9.3 MB**，HTTP 只取 70 KB。
  真实 56 MB 论文打开并渲染 2 页后 wasm 约 **41 MB**，高水位由页面图像/
  display list 决定，不再由文件大小决定。缩略图走独立渲染路径，不写入页
  display list/raster 缓存，且通过 `with_image_cache_disabled` 绕过解码
  图像缓存（侧栏扫描不会用全分辨率位图冲刷页工作集）。渲染后 prune 已
  失效的解码图像。range 文档只读，`save` 会明确拒绝。
- 文本/搜索索引缓存（2026-11-09）：`TextCache`（8 页 LRU）缓存
  `page_text_lines_impl` 结果，`forgetPage`/`invalidate` 同步淘汰；
  `clearCache("text"|"display"|"raster"|"images"|"all")` 允许 JS 调用方
  （worker 或嵌入器）决定何时清除，`debugStats` 增加 `textPages`/`textBytes`。
  `setCacheLimits({displayPages,displayBytes,textPages,textBytes,imageBytes})`
  允许 JS 配置各缓存预算；`debugStats` 同时报告当前限制值。
- 搜索高亮按字形包围盒（2026-11-09）：`page_text_lines_impl` 为每个可映射
  行附带字符区间→glyph bbox，`search` 返回匹配区间的并集矩形；RTL/映射
  失败仍按行比例回退。短语搜索按 layout 行全文匹配，可跨 run（字体/样式
  变化）：浏览器实测 "Florence-2: Advancing" 跨粗体/常规精确高亮。
- 验证工具：`crates/torcular-syntax/examples/range-probe.rs FILE.pdf [page]`
  打印 shell/页闭包实际取字节；`tools/range-server.py --pdf FILE` 提供
  支持 Range 与 `/__stats` 的测试服务器。
- `render_tile` 已改为混合策略（2026-11-09）：整页 RGBA ≤48 MiB 时仍整页渲染
  再切片（A4 300 dpi 663 ms），超过预算时按 tile 直接渲染（`render_tile`，
  bleed 1px 消缝），不再分配超页大小的缓冲。剩余问题是大页 tile 路径要按
  tile 重走 display list（A4 300 dpi 约 2.3 s），需要 op bbox 剔除/解码图像
  缓存来收敛。
- 无渲染取消、无单页时间预算、无 worker 崩溃重启协议；一个病态页面可以长期
  占用 worker（wasm 内部无法中断）。
- 建议：Range/分块加载 + 惰性对象表 + tile-only 渲染 + 可取消任务 + 内存预算；
  这是“替换 pdf.js”的前置条件，而非优化项。

### 3.2 浏览器 API / 查看器外壳

`torcular-web` 现在暴露：`open`、`open_with_password`、`metadata`、`outline`、
`links`、`set_host_fonts`、`page_labels`、`attachments`、`form_fields`、
`page_count`、`page_size`、`tile_grid`、`page_version`、`invalidate`、
`render_tile`、`page_text_runs`、`open_for_editing`、`save_with_form_values`、
JS provider 与字段动作（2026-11-09 补齐了密码、元数据、outline、links、host
字体、page labels、attachments、表单读取/填写/保存）。
`structure()` 提供 Tagged PDF 结构树（角色/Alt/ActualText/页/MCID，供 a11y 或阅读
顺序 UI 使用）；`search(query, page?)` 提供大小写不敏感命中，按行内字符比例给出子矩形
（`matchStart`/`matchLength`），同一行可返回多个命中；
`page_thumbnail` 提供缩略图；`form_fields` 带 `page` 与 `displayRect`，可直接做
字段 overlay；`annotations` 暴露评论/高亮等注释数据（外观已由渲染器绘制）；
已在参考查看器中实现的（2026-11-09 更新）：

- 连续滚动查看器外壳：懒渲染、文本层（可选择/复制）、链接、缩略图、
  outline、搜索跳转（精确字形高亮 + 跨 run 短语）、缩放/适宽、旋转、
  打印、保存（含表单）、页工作集 ≤10 页、缩略图 64 LRU；
- 表单 overlay + 字段列表侧栏 + 聚焦播报（aria）+ 填写/保存/flatten；
- 稀疏 Range 加载（HTTP Range / FileReaderSync / 整文件流式回退）；
- JS 可管理缓存：`clearCache(kind)` + `setCacheLimits({...})` + `debugStats()`；
- worker 看门狗（自动重启）+ 可取消渲染队列；
- `openRanged(length, read)` 随机访问（worker 同步 XHR / FileReaderSync）。

仍缺少（与 pdf.js 对齐的差异）：

- 表单提交动作（POST URL + JS 验证/格式化——引擎有 JS provider 挂口，viewer 未接）；
- 注释创建 UI（渲染已有，写注释仍只有翻译 overlay 路径）；
- 页面内渲染取消（tile 之间可取消，单个 tile 内 34 s 的巨型图像不能中断）；
- 缩略图按目标尺寸降采样解码（当前全分辨率瞬时解码后缩小）；
- 稳定 TS SDK 与版本化 API（当前只有 wasm-bindgen 生成的 `.d.ts`）；
- 表单提交 JS（engine 侧 `buildSubmitFormRequest` 已有；viewer 提交按钮 + worker `submit-form` 消息 + POST/降级下载已接线 2026-11-13）；
- 长时间持续 fuzz（当前 120 s 冒烟 0 crash，需要小时级 campaign）。

工作量判断：剩余各项均为 **M 或 S**；不再有架构级阻塞项。

### 3.3 CJK / 字体供给

wasm 内默认只有 Liberation 字体。`TorcularDocument::set_host_fonts([{family,
data, bold, italic}])` 已提供 embedder 字体注入（host 面优先于同名 bundled
面，注册后清空页面缓存并递增版本）；浏览器可从 `queryLocalFonts()` 或随包
CJK 字体注入。默认包仍不带 CJK。仍需产品侧决定字体来源与许可。

### 3.4 健壮性与安全

- 没有持续 fuzz（解析器/内容解释器/字体/图像解码），没有 panic 收敛策略；
  wasm panic 会杀死 worker。pdf.js 的长期 CVE/fuzz 积累是实际护城河。
- 解压上限已有，但缺少 **CPU 预算**（病态路径/着色器/字体）与每文档内存上限；
  嵌入 JS 已有 qjs 截止时间，渲染没有。
- 建议：cargo-fuzz 目标（xref/对象流/内容/字体/CFF/图像）、语料回放、worker
  看门狗与自动重启、资源配额；上线前做一次威胁建模。

## 4. P1：阅读体验与语义

- **文本层分栏**：布局目前把同基线的左右栏合并为一行（真实论文
  `10228056.pdf` 88 行 vs pdf.js 110 行，22 行被合并）。选中/复制会交错两栏，
  搜索高亮横跨两栏。本轮尝试的“按行操作符断行”能对齐 pdf.js（114 vs 110），
  但在标准 T2 上引入回归，已回退；需要更完整的行矩阵/EOL 语义后再做（M）。
- **文本层覆盖**：`page_text_runs` 是“行”级；pdf.js 文本层是 item 级，
  旋转/竖排/跨页选择/缩放重排更成熟。当前 RTL 与竖排已有基础，混排页面在
  T2 中仍跳过。
- **表单交互**：引擎与 wasm 已可读取字段并把 `{name,value}` 写回
  （`open_for_editing` + `save_with_form_values`，生成外观，支持 flatten/
  incremental）；浏览器还缺字段 overlay、焦点/键盘和提交 UI。
- **链接/outline/缩略图/搜索 UI**：引擎有数据，web 未暴露。
- **无障碍**：结构树（Tagged PDF）已能读并暴露给 JS；查看器有基础 aria 与可选中
  文本层，但还没有把结构角色映射成完整的 a11y DOM/阅读顺序树（L）。
- **打印**：无打印管线；需要按打印 DPI 的 tile 渲染/矢量输出与分页。
- **XFA**：仅静态 packet 读取；动态 XFA 表单（部分政务/银行 PDF）不可用（L）。
- **PDF JavaScript**：仅字段 calculate/format/validate/keystroke；app/doc 对象、
  页面动作、提交动作等 Acrobat API 面仍缺（L，且多数浏览器阅读器也禁用）。

## 5. P2：非阅读器核心

注释创建/编辑（阅读显示已支持）、redaction、XFDF、签名验证、OCR（明确非
目标）、增量保存的浏览器端集成、WebGL2 合成器（CPU 已够用，优先级低）。

## 6. 建议的落地顺序（2026-11-09 更新）

1. ~~M1（基础）~~ **已完成**：稀疏 Range 加载（SparseStore 窗口）+ 可取消渲染
   队列 + 页工作集 ≤10 页 + display list 48 MB 预算 + 解码图像 64 MB 预算 +
   tile 渲染 + op 剔除 + 解码图像 LRU + `wasm-opt -Oz`（9.9 MB / 5.27 MB gzip）。
2. ~~M2（SDK/API）~~ **基本完成**：密码、元数据、outline/links、表单读写、
   保存/flatten、精确搜索几何、host 字体注入、JS 可管理缓存、结构树、注释
   数据、页标签、附件、表单提交请求（`buildSubmitFormRequest` + viewer
   提交按钮 2026-11-13）。**TS SDK 版本化打包完成**（2026-11-14）：
   `sdk/package.json`（版本随 workspace 同步）+
   `tools/sdk-consistency.py`（版本同步 + facade↔pkg 方法集对拍 +
   严格 tsc --strict 通过）。**剩余：缩略图 DCT 缩放解码**。
3. ~~M3（查看器）~~ **已完成**：连续滚动 + 文本层 + 链接 + 缩略图 + outline +
   搜索跳转（精确字形高亮 + 跨 run）+ 缩放/旋转 + 打印 + 保存 + 看门狗 +
   表单 overlay + 字段侧栏 + 聚焦播报 + 字段列表。
4. **M4（硬化）— 2026-11-11 更新**：
   - [x] 小时级持续 fuzz：`fuzz/campaign.sh` 18 轮 × 15 min load/render
     交替（transient service；构建不限帽预热、运行轮 1G 罩）。**首个真实
     parser 崩溃已修**：/Names 名树目的地的宽松 walk（畸形条目跳过 +
     /Names 解引用），crash 输入入 corpus + 回归测试。
   - [x] wasm 内单次渲染取消：`CancelHandle` + `with_cancel_handle`
     （watchdog 线程）+ `with_render_deadline`（单线程墙钟）+
     `renderTileWithDeadline`（wasm 面，max_ms 预算）。像素输出在未取消
     时不变（T3 抽样 45/0）。
   - [x] 表单提交动作载荷：`buildSubmitFormRequest(field?)` — 引擎编码
     FDF/HTML/XFDF（/Format 选择），JS 执行 POST。仅剩 Acrobat API 面
     （app/doc 对象、页面动作）。
   - [ ] 真实语料回归纳入 CI（`~/Downloads` 论文/扫描件子集）— 用户指示
     跳过。
   - [x] 缩略图按目标尺寸降采样解码：`with_image_decode_cap`（cap = 2×
     缩略图宽，钳 256..=1024），在 /SMask 与 /Matte 合成后整数 box 滤波；
     4000×3000 照片不再解码为 48 MB 位图。DCT 分级 IDCT 仍缺（瞬态峰值）。
   - [x] TS SDK 版本化 facade：`sdk/torcular.d.ts`（全 API 精确类型 +
     tsconfig paths 映射说明，tsc 验证）。

## 7. 风险与判断口径

- pdfium 回归语料偏向 pdfium 行为；真实论文的像素失败多数是 AA，不应按
  “内容错误”处理。替换 pdf.js 时，用户感知的对照对象是 pdf.js 的栅格，而
  pdf.js 与 pdfium 本身也不一致。
- 本轮 41 篇真实论文的 T2 通过率 66%（27/41），文本层分栏与空格/连字是主要
  差异；T3 通过率 56%（23/41），几乎全是 AA。真实语料应成为发布门槛，而不只
  是 pdfium 语料。
- 结论：**内核可以进入产品化；浏览器替换需要先完成 P0 的加载/内存、API/
  查看器、CJK 字体与 fuzz 四项。** 其中 tile 渲染、密码、元数据/outline/links
  已在本轮落地。 在完成前直接替换 pdf.js，风险集中在大文件
  内存、中文缺字、表单/打印/无障碍缺失，而不是渲染正确性。

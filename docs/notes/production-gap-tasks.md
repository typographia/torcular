# 生产化差距任务清单（2026-11-15 基线）

评估基线：T1 836 语料 0 fail；T3 扩展 822/9、resources 392/8（17 条
fail 全部机制命名登记）；fuzz 18×15min 全绿（548MB 语料）；wasm 10.0MB
（gzip ~5.3MB）；tracemonkey 144dpi 渲染 171ms（pdfium 58ms）。

结论：只读浏览器阅读器形态无架构级阻塞。剩余差距按生产影响排序如下；
性能并行化由专职 agent 在 main 上进行（本清单不重复计列，仅保留与之
协同的接口项）。

## P0 — 渲染吞吐（与性能 agent 协同）

- [x] **瓦片级/行带级并行**（2026-12-28 复核）：`torcular-render` 的
  `render_parallel` 按水平带在线程中调用同一 `render_tile`（取消/期限
  传播、失败互停），`torcular-engine` 的 `render_page_png` 在 ≥512² 像素
  页面默认选 `min(available_parallelism, 4)` 线程；wasm 单线程核心由
  worker/tile 协议保持，不引入 pthread 依赖。CPU 主路径仍需保持与 pdfium
  的单算子 parity。
- [x] **瓦片内取消**：`render_cancelled` 已贯穿图像解码/输出转换、掩码、
  拉伸、混色、着色、平铺与路径构建；vendored `jpeg-decoder` 增加
  `decode_with_bands`/取消回调，DCT 顺序基线按 64 行条带解码（峰值
  解码内存 O(width)），codec 内部按 MCU 行/块轮询；JPX/JBIG2/CCITT
  有前置/行级检查。渐进式 DCT 分量完成后转为 u8 样本面并释放 i16 系数面，
  EOI 从样本面按行带输出。
- [x] **WebGL2/WebGPU 瓦片合成器**（2026-12-28 复核）：worker.js 已有
  WebGL2（默认）与 WebGPU（opt-in）瓦片纹理合成/复用、池化和 Canvas2D
  回退；见 `crates/torcular-web/examples/worker.js` 与 viewer smoke。

## P1 — 注释：只读 → 可写

- [x] **注释创建/编辑 API**（writer 侧）：`add_*`/`edit_annotation` 覆盖
  Highlight/Underline/Strikeout/Squiggly/Ink/FreeText/Caret/TextStamp/
  Square/Circle，含 `/AP` 生成、Ink `/InkList` 几何、FreeText 边框/
  背景/对齐/透明度与 `/DA`、缩略图缓存失效。
- [x] **viewer 注释 UI**：侧栏与 draw 模式支持上述注释，本地文件默认
  可编辑，URL 打开保持只读按需/分段（`?edit=1` 可编辑）。
- [x] XFDF 导入/导出（2026-12-28 扩展至 `<annots>`）：字段与 15 种常见注释
  （Text/Link/Highlight/Underline/StrikeOut/Squiggly/Square/Circle/Line/
  Polygon/PolyLine/Ink/Caret/Stamp/FreeText）在同一事务中导入导出，按 `/NM`
  匹配已有注释更新否则创建，字段/注释共享增量前缀；未知字段/不支持的注释
  忽略；无 `/NM` 或无目标链接的注释按文档限制处理（见 `docs/notes/xfdf.md`）。

## P1 — 持续安全时长

- [~] **常驻 fuzz campaign**：仓库侧已就绪（`fuzz/campaign.sh`、
  `tools/fuzz-nightly.sh`、`tools/systemd/torcular-fuzz.{service,timer}`）；
  宿主需安装 timer 并累计 ≥100 小时运行记录（当前 4.5h），这是部署运行
  指标而非仓库代码缺口。
- [x] 语料回流管道（2026-12-28）：`tools/fuzz-intake.sh` 先 replay 校验，
  经 `tools/fuzz-scrub.py` 对 `/Info` 常见字段的字面量/十六进制字符串及
  未压缩 XMP 文本/属性值做等长脱敏（保持 xref 偏移/流长度/结构路径），
  再次 replay 脱敏副本，最后按 SHA-256 写入 `fuzz/corpus/<target>/` 与
  `fuzz/regressions/<target>/`；压缩流内 XMP 与附件载荷脱敏仍由宿主按需处理。

## P2 — 正确性残差（登记在案，均非阻塞）

- 已关闭（决策记录）：JPX level-1 HL/LH（三方共识在 torc 侧）、
  bug_867501 最后一 MQ 位（pdfium 损坏恢复语义）、glyph-AA 指纹
  （统计标准达标）、RTL 行分区（语义口径）。
- [x] **exceeds-oracle 4 条的出口**（2026-12-28 决策）：Brotli×3 + shading
  描边——我们比 pdfium 渲染得更多。采用「保持 spec-faithful 超集」策略，
  不新增 `compat: pdfium` 开关（避免在 reader 层引入第二套光栅语义）；
  4 条继续在 known-differences 中记为 deliberate superset。
- [x] 超限图像拒绝解码诊断（2026-12-28）：渲染器有 64M 像素 / 解码预算
  上限，解释器诊断在构建每页 display list 时缓存，wasm 新增
  `TorcularDocument.pageDiagnostics(page) -> string[]`（SDK 已声明），
  调用方可在渲染后读取超限/转换失败等诊断而非静默白块。

## P2 — 功能边缘

- [x] 动态 XFA 有界范围（静态包读取已有；pdf.js 同样不完整，2026-12-28
  按有界范围收口）：已加入纯 Rust JS 对象模型、`xfa.form`/字段覆盖层、
  initialize/formReady/calculate 生命周期、显式 validate/click/mouse/change
  触发、有界 FormCalc（含财务/日期时间/时钟、`Eval`/`Parse`/`Encode`/
  `Decode`/`Unit*`/`Uuid`、有界循环与 HTTP 主机策略钩子，默认拒绝且无网络
  I/O）、SOM 逐实例模板脚本与 `/XFA` datasets/XFDF/template 写回
  （web/CLI）；渲染时隐式脚本仍按设计保持显式 API；CLI 已支持 `--now`/
  `--timezone` 时钟与时区覆盖；`Parse` 日期/数值图案已扩展（名称重音/
  字面量/日历校验、本地小数分隔/括号负数/指数、es/it/pt/nl locale 月/周
  名称、大写 `K` 24→0）；时间 `Z`/`±HH:MM` 按 pdfium `ResolveZone` 用主机
  时区偏移换算，`YY` pivot `<=29` 对齐；完整 Acrobat API 与显式 effect
  宿主操作保留为后续可选/非目标边缘。
- [x] 签名读取与验签（2026-12-03，2026-12-28 复核）：CMS/PKCS#7、RSA/ECDSA、
  ByteRange、证书链、OCSP/CRL/RFC3161、FingerprintTrust/ChainTrust 与
  viewer 状态已完成；见 TODO 2026-12-03/12-25 条目。
- [~] 长尾 PDF 2.0 特性：靠常驻 fuzz + 线上回流兜底（见 P1；属持续运行项而非仓库代码缺口）。

## P3 — 分发与平台

- [~] npm 发布（结构就绪：sdk/package.json + 一致性检查器；本地已
  通过 `npm pack --dry-run`、`npm publish --dry-run`、`tsc 5.2.2 --strict`
  与 `tools/sdk-consistency.py`；`repository.url` 已规范化为 npm 的
  `git+https://...` 形式；实际 publish 仍需目标 registry 登录凭证）。
- [x] Windows native 构建验证（浏览器场景被 wasm 绕过；native 嵌入才需要）：
  Windows GNU 交叉 `cargo check` 与默认 `cargo build --release --target
  x86_64-pc-windows-gnu -p torcular-cli --bin torcular` 通过（设 mingw
  CC/CXX/AR；链接时用 dlltool 从 `libstdc++-6.dll` 生成的 5933 导出
  `libstdc++.a` 导入库，因 rustc 不传 LIBRARY_PATH，可放入 link 搜索目录
  或 `-L native=`；产出 21MB PE32+ exe）；CI `windows-latest` native job 执行
  release CLI 构建与 content/render 库测试。**macOS 明确不支持**：不提供
  native 构建、Apple SDK 配置或 CI job，native macOS 构建以明确 compile
  error 拒绝。iOS/Android 同理更后。
- [x] wasm 体积预算门禁（2026-12-28 决策）：`edit` feature 门控后默认
  wasm-opt (-Oz) 产物降至 15,176,304 bytes（约 15MB；此前 16,442,926 bytes；
  pdf.js 核心 ~2-4MB），按当前产品落点接受并令绑定声明的预算门禁；
  `tools/check-wasm.sh --bundle` 默认上限 17,000,000 bytes（可用
  `TORCULAR_WASM_MAX_BYTES` 显式调整，超出退出 1）；freetype-hinting/
  cjk-bundled-fonts 仍是默认关闭 feature。2026-12-28 进一步压缩内置资源：
  `torcular-content` 分组 Brotli 压缩字体/CMap、`torcular-js` 压缩运行时 JS、
  vendored `lopdf` 压缩 Adobe UCS2 bcmap 并紧凑化 glyph 名字表；2026-12-28
  再将 wasm 构建切到 `wasm-size`（`opt-level = "z"`）+ `wasm-opt -Oz --converge`、
  content 复用 lopdf 的 Adobe UCS2 表（去重 4 个 bcmap），并新增可选 `js-browser`
  feature 用浏览器全局 eval 运行 AcroForm/XFA 脚本；bundle 降至
  **8,357,326 bytes**（相对最初 -45.1%，未裁剪功能，按需惰性解压）。

## 协同约定（与性能 agent）

- 性能 agent 在 main 直接提交（当前 HEAD `0d214d6` 起 perf:* 系列；
  工作区尚有其未提交的 4 文件）。本清单的 P0 并行项**不动单算子代码**，
  只做调度层，避免冲突；实施前先与 main rebase。
- auto/* worktree 分支已全部合入 main（0 ahead），无遗留。

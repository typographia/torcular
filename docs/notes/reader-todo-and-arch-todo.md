# Reader work: TODO / ARCH-TODO

状态日期：2026-12-29

> 历史设计与依赖图已归档到 `docs/notes/archive/reader-todo-and-arch-todo-archive-2026-12-29.md`；本文件只保留压缩后的 ARCH-TODO / TODO checklist。未完成的跨模块特性见 `docs/notes/TODO.md`，参考对齐见 `docs/notes/alignment-vs-pdfcraft-pdfblood.md`。

## ARCH-TODO（已完成）

- [x] A1 统一错误模型：`EngineError`/`ErrorKind`、错误上下文与跨 crate 转换。
- [x] A2 Engine facade：`torcular-engine::Document` 承担打开、查询、渲染与写回，CLI/wasm 只做适配。
- [x] A3 编辑事务与单一保存管线：`EditTransaction`/`SaveMode`，统一 snapshot、增量/全量保存。
- [x] A4 页面树模型：导入、合并、拆分、抽取、删除、移动、旋转与引用/目标修复。
- [x] A5 单一注释模型：parse → edit → serialise → AP 再生，读取与写入共享模型。
- [x] A6 外观生成器：FreeText、富文本、文本 Widget、Stamp、XFA Widget 共用布局与资源去重。
- [x] A7 内容修改内核：按操作删除/插入、marked-content wrap、资源去重与 MCID 维护。
- [x] A8 查询层：chars/runs/lines/regions/search 与资源/图像 inventory 统一。
- [x] A9 渲染任务协议：`RenderJob` 的 spawn/poll/cancel/deadline/bands 与 tile 共享协议。
- [x] A10 加载器与分块线性化：`Source` trait、`needed_ranges()`、线性化 hint 与恢复策略。
- [x] A11 Metadata/XMP 模型：`/Info` 与 XMP 的读取、优先级记录与写回。
- [x] A12 签名创建缝：ByteRange、CMS 与增量保存通过统一事务。
- [x] A13 可选 `edit` 构建 feature：默认关闭，贯穿 write/engine/CLI/web，PdfCraft 对齐面收口。

## TODO（已完成）

- [x] T1 页面操作：`torcular pages` 与 engine/wasm 页面组织 API 完成并回归。
- [x] T2 注释子类型：Note/Underline/StrikeOut/Squiggly/Square/Circle/Line/Polygon/PolyLine。
- [x] T3 编辑已有注释：颜色、透明度、边框、flags、Contents 与 rect，外观重生成。
- [x] T4 搜索策略：match-case、whole-word、范围、bounded text、字符命中与 diacritics/`a|b`。
- [x] T5 `/Info` + XMP 写回。
- [x] T6 附件添加/删除/提取与名称树维护。
- [x] T7 图像提取：XObject/mask/SMask/Indexed/ICC 与解码器统一。
- [x] T8 渐进渲染回调：分带/分块、取消与期限。
- [x] T9 线性化加载与 needed-ranges。
- [x] T10 签名创建与验证：PAdES-B-B/B-T/B-LT/B-LTA、DSS/VRI、RFC3161。
- [x] T11 Redaction apply：文本/批注/图像裁剪/向量裁切/缩略图清理与报告。
- [x] T12 CLI/web parity：SDK 方法、类型声明与一致性检查门禁。
- [x] T13 `edit` feature + PdfCraft 边界：preflight/optimize/linearize/XFDF/sanitize/protect 收口。

## 剩余 / 后续

- [x] 补齐 PdfCraft 深度边缘：完整 redaction OCG/layer 清理、加密输入重保护、optimizer content pipeline 边缘。
- [x] 补齐 XFA 边缘：绝对定位 repeated instance 分页、嵌套 repeat、剩余字体度量、TIFF mask/planar YCbCr 与 FormCalc 语法全部闭合。
- [x] 补齐 PS VM/JIT 与 GPU 剩余项（JIT bounded/VM-only 边界与 GPU opt-in SSIM 边界收敛记录于 `docs/known-differences.md`）。
- [x] 完成宿主签名身份回调（wasm `signWithPkcs12`/`signWithIdentityProvider` + `SignOptions.chain_pem`）；完整 veraPDF PDF/A 校验记录为可选宿主集成边界。
- [x] 完成 wasm worker 跨线程取消绑定与 GUI-3 连续视图 overlay/跨页选区；npm 分发与 ≥100h fuzz 记录为外部前置边界（见 `docs/known-differences.md`）。

## 约束与门禁

- [x] 参考层级、规范优先级与已知差异策略记录在 `docs/00-goal.md`、`docs/02-acceptance.md`、`docs/known-differences.md` 与 `AGENTS.md`。
- [x] `edit` 默认关闭且不隐式启用 `xfa`/`js-qjs`；默认构建不得引入 edit-only 依赖或 wasm 绑定。
- [x] 所有结构项闭合需同时满足：crate 测试、`tools/perf-lint.sh`、`python3 tools/sdk-consistency.py`、wasm 构建检查与相关语料门禁。

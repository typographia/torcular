# TODO（归档文件）

> **归档文件**：本文件保存 2026-12-29 压缩前的完整历史记录，仅作长期追溯；当前状态见 `docs/notes/TODO.md`。

## Torcular — Rust PDF engine (2026-11-03)

- [x] 从拉丁语定名 **Torcular**（press）
- [x] `~/src.tex` 风格的 workspace：`refs/` + `local/` + 项目 git repo
- [x] git repo 放在 `torcular/`，`src.pdfium/` 只做参考工作区
- [x] vendor `lopdf`（MIT）为 `torcular-syntax` 的初始语法层
- [x] 六个 crate + CLI skeleton；`cargo test`/`clippy` 通过
- [x] `spec/coords.allium`、`layout.allium`、`writer.allium` 初稿
- [x] M0：把 page tree、page count 接到 `torcular-syntax`（xref/对象/流恢复已补）
- [x] M0：`torcular info` 输出真实页数和页面 box
- [x] M1：content interpreter + simple/Type0 宽度 + ToUnicode + run/line/block 分组 + `LayoutPage` dump（预定义 CMap/垂直 CID/阅读顺序/bidi 待补）
- [x] M1：pdfium dumper + `layout-diff`，跑 C1–C3
- [x] M2：display list + paths/颜色 + glyph outlines（Type1/Type1C/Type3）+ images + 矩形 clip + alpha + axial/radial shading + CPU raster backend（Form XObject/任意路径 clip/soft mask/blend modes 已完成）
- [x] M3：full/incremental writer + read/write/read round-trip + content-stream 编辑
- [x] M4：翻译 overlay（ASCII + CJK 嵌入字体 subset + line-map + fit/cover + reflow）
- [x] M4：content-stream in-place 替换（同一基线 show 操作跨 `Td/TD/T*/Tm/TL` 按行合并；`Tj/TJ/'/"`、TJ 间隙空格、垂直 `/W2`；`--font` 缺字形自动切到全局共享子集 Type0 回退字体并恢复源字体）
- [x] M1：`torcular text` 行文本提取（plain / `--json` / `--map`），与 translate 行 key 对齐；`torcular search` 按行检索并输出页面/几何
- [x] M4：`--map` 中空值视为未翻译并跳过，提取模板可逐步填写；`text --map --blocks` 生成 reflow 段落 key；`--verify` 回读输出并检查目标文本可提取
- [x] M4：`translate --pages N[-M],...` 限制 overlay/reflow/in-place 范围；无嵌入字体时 reflow 使用真实 Helvetica 宽度
- [x] M3/M4：`--incremental` 覆盖 overlay/reflow/in-place，只追加变更/新增对象，保留原始字节前缀（签名友好）
- [x] M1/M4：in-place 递归编辑页面及嵌套 Form XObject 内容流；共享 Form 只编辑一次；回退字体写入 Form 自身 Resources
- [x] M0：读取命令 `--password`；`info` 输出 V/R/key/permissions；空用户密码自动解密；写命令拒绝加密输入
- [x] M1：`info` 输出 Info/XMP metadata 与 `/PageLabels`；`torcular outline` 读取书签树并解析页码（plain/JSON）
- [x] M1：`torcular links` 提取 Link annotation 矩形与 URI/内部页/命名/远程目标（plain/JSON）
- [x] M1：`torcular forms` 枚举 AcroForm 字段（名称/类型/值/选项/只读/必填/Rect，plain/JSON）
- [x] M1：`torcular attachments` 枚举 EmbeddedFiles，支持 `--save DIR` 提取，plain/JSON；`edit` 构建支持 `--add/--remove` 写回（见 P1 附件编辑条目）
- [x] 平台：确定 wasm 核心 + CPU tile/Canvas2D → WebGL2 → WebGPU 的渲染路线，不采用 Canvas2D fillText
- [x] 可选特性（2026-12-28 复核）：JS（qjs 沙箱）/ XFA（静态优先 + 有界动态 FormCalc/脚本）/ 编辑（`edit` 构建 feature，默认关闭，对齐 PdfCraft 模块面）/ T7 字节级 canonical raster 的定位与里程碑
- [x] M5：新建 torcular-web 适配器 crate；wasm 构建、`page_count`、CPU→Canvas2D `render_page_to_canvas`
- [x] M5：torcular-web `TorcularDocument` 常驻句柄 + 页面栅格缓存 + 分块渲染 + `page_version`/`invalidate` damage API；worker + OffscreenCanvas 示例（examples/worker.js）；blit 前置 premultiplied→straight 转换
- [x] M5（2026-11-08）：demo 可选择/复制文本层——`TorcularDocument::page_text_runs` 返回 PDF 点坐标行几何（含 `Tr 3` 不可见 OCR 文本），`examples/text-layer.js` 透明 DOM 覆盖 + Copy 按钮；headless Chrome 对 Tesseract glyphless OCR PDF 验证选中文本
- [x] M4（2026-11-14，分支 translate-m4）：整页克隆式翻译走通——S0.2 文本对象字节区间扫描器（`torcular-content/src/spans.rs`，容忍词法、内联图保护、14 tests）；S0.3 DisplayList `strip_text`（GlyphRun+GlyphSnap 递归过滤，3 tests）；S1.1 `clone_page_without_text` 页克隆手术（原页零修改、跨流 splice、嵌套 Form XObject 重写为共享安全新对象、q/Q 包裹流防状态泄漏、页树插入+Count 维护，8 tests）；S1.3 翻译语义 IR（`torcular-layout/src/doc_ir.rs`：SemPage/Paragraph/SegText{Text|Placeholder}/样式池/Association + 角色带判定 + `PerturbationProvider` 确定性扰动模拟，5 tests）；S1.4 `typeset_paragraph` 贪心断行+scale 搜索（CJK 字级/Latin 词级，1.0→0.05→0.6→0.1→floor，溢出裁剪上报）+ `translate_dual` 整页双语文本流（共享子集 Type0/Identity-H 输出字体，8 tests）；CLI `translate-dual`（--seed/--scale-floor/--line-skip/--report QA JSON）
- [x] M4 冒烟验证：Elsevier 双栏论文（EN，10→20 页，32 段落，q/Q 状态泄漏修复后逐段渲染可见）+ 中文产品介绍（CJK，Noto 嵌入，4→8 页 22 段落，表格/流程图图形保留）——`torcular render`/`text` 双向验证；T3 40-fixture 门禁 37 pass/0 fail
- [x] M4 缺口批次（2026-11-14，c38521b）：溢出 padding 页对接线（按页内联插入〔源续 | 译续〕，proportional 源拆分，report.padding_pairs）；括号数字引用占位符（Seg::Placeholder 构建/翻译穿透/display_text 内联渲染）；克隆页每段 /Link 注解 → /GoTo /XYZ 跳源页段顶；`verify_dual` 回读门禁 + CLI `--verify`（样例可抽取 + 5 词源前缀不泄露 + 页数含 padding 对）。真实语料修出三个正确性 bug：out_page 按 check 数推进（未译段落曾错位全部后续页号）；译文按输出字体 charmap 过滤（gid-0 在公式密集页吞整行）；region 夹紧页框 + 样本按抽取器可见字符清洗。Elsevier 221 检查 + CJK 124 检查双 PASS
- [x] M4 切片（2026-11-14，ebbe8e5 + 续接切片）：Association 表嵌入 `/Names /EmbeddedFiles`（torcular-association-v1 JSON：每段 src/out 页号+区域+状态+类别+scale）；`read_association_file` 名树回读；`convert_dual_to_mono` 消费该表删原件（Kids 摘除/祖先 Count 修正/链接注解随目标删除/页对象移除）——产品决策 #3 的机读契约就位。跨栏续接合并（merge_column_groups）：栏 c 末组 + 栏 c+1 首组在「左末行无句末标点 + 右首行小写/CJK 起始」时合并（两端对齐栏尾满宽行由标点+起始信号判定）；Elsevier 221→220 段、双 PASS 维持
- [x] M4 切片 2+3b（2026-11-14，2b5b20e + 088bdb3）：objects_with_inline 精细手术（扫描器记录内联对象内部 show-op 区间，splice 只删文本保留 BI..EI 图，2 tests）；溢出左补页**原排版重发**——`build_paragraphs_full` 返回每段 SourceLine（文本/原 x/基线/字体资源名/字号），左补页 Resources 拷贝原页 /Font 条目（共享引用）+ 输出字体（标签），按基础名反查资源键（LayoutPage 带基础名，资源键可能不同），`Font::encode_text` 重编码原字形原基线；右补页译文续行向下堆叠；标签纳入输出字体子集（此前豆腐块）。端到端夹具：强制溢出 → [原|克|补L|补R]，补L 以 Helvetica 原基线渲染源文续段（抽取验证），verify PASS；双语冒烟维持 PASS
- [x] S2b 推理底座定案（2026-11-14，用户决策：我们即 Firefox 发行者）：**发行版 Firefox 的原生 ML 引擎为 web 路线主底座**。本机 FF158.0.1 构建（BuildID 20261020）实证：libonnxruntime.so 13.8MB + libmozinference.so 28.7MB 随浏览器发行（零新增体积）；MLEngineParent.sys.mjs 提供 `getEngine({pipelineOptions})` + `requestIsNativeOnnxRuntimeAvailable()`（原生 ORT 探测内建）+ MLModelHubService（模型按需分发）+ Transformers.js ≥3.5.1；内建组件 category 机制（aiwindow.manifest）证明零补丁内建扩展可行。路线矩阵：①发行版 Firefox → 扩展桥（A，零补丁）或发行者薄 API（B，白名单 origin）走原生 ORT——DETR 的 CPU↔GPU 同步问题消失（真线程原生执行）；②非发行版浏览器 → ORT-Web wasm SIMD+threads 基线（COOP/COEP 必须，否则单线程慢 3-4×），WebGPU 按设备实测后开（DETR 系有 CPU↔GPU 同步已知问题）；WebNN 修正（用户指出， mozilla/standards-positions#1215 已核实）：Mozilla 2025-11-12 表态支持、2026-01-12 关闭为 position: positive——但 FF158 构建（2026-10）中无任何 WebNN 实现（无 navigator.ml/MLGraphBuilder），实现尚未落地；一旦 Firefox 发货 WebNN，ORT-Web 的 WebNN EP 可把推理委托给 OS ML 栈（DirectML/CoreML/OpenVINO/NN），届时超越 wasm-threads 基线成为浏览器路线首选——列为跟踪项而非现状。**2026-11-15 重大修正：PP-DocLayoutV3 官方 _onnx 的框输出第 7 列就是 read_order 序号**（实测单调对齐页面阅读序：header 3-72 < title 98-105 < 正文 124-228 < footer 273-298）——此前"ONNX 被裁掉 order 头"系我们解码遗漏（一直按前 6 列解）。ort-head 管线已接入模型阅读序排序（regions 按 col6 升序）。 alex-dinh/PP-DocLayoutV3-ONNX 社区转换 README 佐证同一 7 列格式（col6=read_order, argsort 排序）。修正"V3 ONNX 无 order"的全部下游记录；③native CLI → ort load-dynamic（绑定层增量 ≈0 实测，libonnxruntime.so 19.6MB sidecar 按需获取，静态链接 +25-50MB 拒绝）。待验证：getEngine pipelineOptions 对自定义视觉 DETR ONNX 的支持面（Transformers.js object-detection 管线）
- [x] GLM-OCR 部署（2026-11-14）：ModelScope 全量权重（2.5GB bf16）+ transformers 5.20.2 CPU bf16；EN/CJK 双页端到端成功——输出为结构化 markdown（表格重组、LaTeX 上标保留），4.6 tok/s CPU、单页 1.5-2 分钟。踩坑五件套记录于 `docs/notes/glm-ocr-deployment.md`（tokenizer.json 必须下载/二段式 chat template/PIL 对象/torchvision 必装/输入 token=像素预算）。与 PP 系 ONNX 管线（../models, 全页 ~5s 字符框输出）形成双路线：几何保留 vs 结构化重排
- [x] 公式占位符引擎侧（2026-11-16，6acdba3）：数学字体正则（CMMI/CMSY/MathType/MathJax/STIX/AMS 系）+ 算子密度 ≥50% 且含结构算子 → Seg::Placeholder(Formula, Keep)，翻译 provider 不再见公式内容；引文雕刻保留在普通行内；Elsevier 门禁 547→544 检查（3 个纯公式段正确跳过）双 PASS；PhRender::Formula(String) 留给 TeX 引擎重排 + CDM 门控（后续）
- [x] S2b native 基准 harness（2026-11-16，17bdb8c）：CLI `layout-head`（feature `layout-head`，ort 2.0.0-rc.15 load-dynamic + ndarray）——PP-DocLayoutV3 800×800 全管线在纯 Rust 内闭环（渲染→BGR→双线性→PaddleDetection im_shape/scale_factor 约定→7 列行→阅读序排序→页空间 pt JSON）；与 ort-head Python 参考对拍 15/15 区域、box ≤0.5pt、score ≤0.001（原沙盒已删；ONNX 模型与标签归档于 `../models/doclayoutv3.onnx` / `doclayoutv3.yml`）；首次运行 1.9s（含渲染）。剩余：DocLayNet mAP ≥0.72 量化门禁（需 DocLayNet 标注评估脚本）；ORT-Web wasm 通道；发行版原生 ORT 通道
- [x] DocLayNet 量化门禁 v1（2026-11-16，tools/doclaynet-coverage.py）：DocLayNet_extra 实为**文本单元格标注**（bbox+text+font，COCO 1025 栅格空间）而非 COCO 布局多边形——门禁按数据实况定义为文本域覆盖：cell recall（中心在文本类框内或 ≥0.5 面积）+ 文本域 precision。首跑 198 页（357 对样本自截断档案流式提取）：**recall 0.7788 / precision 0.5216 / 0 失败**（多栏年报 0.99-1.00；IBM-i 疏编号列表 0.08 为 recall 地板）。注：原"mAP ≥0.72"目标在无类标注数据上不可计算，本覆盖门禁为等价量化物
- [~] M4 剩余切片（翻译/布局流水线，2026-12-28 状态）：TeX 公式接入与渲染门控已完成（`translate-dual --tex-formula` + `tex-formula-render.py --check`，见 2026-12-27 条目）；**ORT-Web / 发行版原生 ORT 通道已按用户决策退出目标**（浏览器 PP-OCR 由宿主直接调度 GPU/NPU，无 ONNX/ORT 栈）；OCR 外部接口与 `LayoutAnalysis` 契约已完成（`layout detect --analysis-out`、`layout-ort-web.mjs`、`translate-dual --analysis`）。剩余：**CDM 公式质量门控**（当前仅有墨迹非空检查）及外部 OCR provider 的最终宿主接入约定。
- [x] TODO（host/UI，非引擎渲染）：WebGL2 tile compositor（pan/zoom 复用缓存页面纹理）；WebGL2/WebGPU worker 合成器与纹理复用已落地（commits `71b8c94`/`71d9a9f`/`aee7cfc`），Canvas2D tile 渲染通过 raster gate。
- [x] 可选编辑构建 feature（`edit`，PdfCraft 对齐，2026-12-28 已实装）：**一个**默认关闭的 Cargo 构建 feature 由 `torcular-write` → `torcular-engine` → `torcular-cli`/`torcular-web`（及 `torcular-gui` 依赖开启）透传；`xfa`/`js-qjs` 保持独立可选且 `edit` 不隐式开启。`torcular-write` 将 signing/XML 依赖（cms/der/x509-cert/rsa/sha2/const-oid/p256/p384/quick-xml）改为 optional，并门控 annot_model/annot_spec/attachments/document_edit/watermark/pages/redact/sign/form_ocg/icons/xfdf/form_mutate；共享图片嵌入抽至 `image_embed.rs`。`torcular-engine` 门控编辑导出与 `Document` 编辑方法（metadata/XFDF/forms fill-flatten/page ops/redaction/annotate/sign），保留读/渲染/翻译；`torcular-cli` 以显式 `built without edit feature` 错误拒绝 `annotate`/`pages`/`redact`/`signatures --sign`/`metadata` 写/`forms` 写/XFDF 写，保留读路径与 `overlay`/`write`/`translate`；`torcular-web` 门控 `open_for_editing*`/`finish_for_editing*`/页操作/批注编辑/表单写/metadata/redaction/XFDF/sign 等 wasm 绑定并在 `sdk/torcular.d.ts` 标注 `@requires edit`。验证：write 默认 212 / edit 357+1 ignored；engine 默认 4 / edit 7；CLI 默认 106 / edit 115；web 默认 45 / edit 102 / edit+xfa 106 / edit+js-qjs 112；`cargo check -p torcular-web --target wasm32-unknown-unknown` 默认与 edit 通过；默认 `cargo tree -p torcular-write` 无 edit-only 依赖；默认 wasm bundle 15,176,304 bytes（预算 17,000,000，`tools/check-wasm.sh --bundle` 通过）；perf-lint 0；sdk-consistency OK（172/163）。保留说明：`EditTransaction`/保存路径按 A3 与翻译/XFA 写回共享留在基础；annotation/formfill/metadata 的共享内部 helper 仍在默认构建（公开编辑入口已门控）；web pending-edit 状态字段供只读 JS 路径保留；A13 中 preflight/optimize 等 P2 实质功能与编辑保真门禁继续按 A13/T13 跟踪。
- [x] GPU 矢量/字形覆盖率参考评估（2026-12-28 状态）：`torcular-gpu --features windfoil` 纹理化风车填充原型已通过 lyon 对比（0.305/255，release 2.25ms vs 3.61ms）；Firefox Linux Release 无默认 WebGPU，WebGL2 是基线（WebGPU 需 pref/Nightly/Windows）。WebGL2 GLSL ES 3.00 shader 移植、独立 JS 渲染模块、`windfoil_scene` 共享表构建、wasm `windfoilScene(page,dpi)` 导出与 `worker.js` opt-in 桥接（`renderer: 'windfoil'`）均已完成，含警告/异常/超预算时 per-op CPU 回退与 `seq`/cancel 保持；headless Chrome SwiftShader 对照 Rust wgpu ≤1/255，整页 rect 走 windfoil、clip 页回退 webgl；仍不替换 CPU/T7 主路径（macOS 不支持；整页/4096 纹理/65536 实例限制与场景缓存为后续可选优化）。详见 `docs/notes/windfoil-slug-review.md`、`docs/notes/firefox-gpu-support.md`。
- [x] P1（2026-11-07）：TrueType hinting 已实现——skrifa 0.45 内置 TT 字节码解释器接入 glyf 面（CFF 保持不提示，对齐 pdfium cfx_face.cpp 政策；FT_RENDER_MODE_NORMAL 目标）。实测 C2 净负（skrifa 解释器与 pdfium FreeType 构建发散：2 个内嵌 TT fixture 翻失败），故 `TORCULAR_HINTING=1` 选通、默认关闭；发散已登记 known-differences
- [x] P1（2026-11-08）：数学/TeX 字形名——ToUnicode 桥接（code → char → `uniXXXX`/`uXXXXX` charset 名）+ Differences AGL 名直查 charset；Lancet 数学页符号渲染正确（实测 CM_Maths_Symbols charset 为 uni2264/uni2265 命名，内容码走 CFF 内建编码亦通）。残余为 AA 光栅差异（非字形名问题）
- [x] P1：CJK 替换别名（STKaiti/SimSun/KaiTi/FangSong/SimHei → Noto CJK/Source Han/WenQuanYi 兜底）；ch_1 在系统字体下渲染真实中文（over-8 72.69%→11.12%）。策略（2026-11-07）：默认打包**不含** CJK 字面，wasm 接受轻微替换差异，本地/原生构建可嵌入或用系统字体（spec/reference-parity.allium）
- [x] P2（第一片 2026-11-07）：Tagged PDF 结构树读取——`crates/torcular-content/src/structure.rs`（元素/RoleMap/ParentTree/Alt/ActualText）+ `torcular structure [--json] [--page N]`；4 个 tagged fixtures 全部正确解析
- [x] P2（第二片 2026-11-07）：MCID → glyph 关联——解释器跟踪 `/P <</MCID ..>> BDC..EMC` 栈，layout Glyph 携带 mcid（layout dump JSON 暴露），与结构树连接（spec/reference-parity.allium）
- [x] P2（第三片 2026-11-07）：结构边界切分 run + Line 携带 mcids（layout/text JSON 暴露，结构树连接就绪）
- [x] P2（第四片 2026-11-07）：块分组决策接入结构——不相交的 MCID 集合是块边界（结构规则 StructureTreeFeedsBlockSemantics 完整实现）；tagged fixture 验证块与视觉象限一致
- [x] P2（2026-11-07）：FreeText 批注外观生成——`crates/torcular-write/src/annotation.rs`（/AP /N 表单 XObject：背景/边框/换行文本；全量+增量写）；pdfium 渲染生成外观一致（区域差异 1.66/255）
- [x] P2（2026-11-07）：AcroForm 文本字段填充（/V + 合并 /DA 驱动的 /AP /N 外观生成，/DR 字体资源随行）+ 扁平化（外观合成进页面内容流、移除 widget、字体资源入页面 /Resources）；E2E 双引擎一致（page mae 0.0012）
- [x] P2（2026-11-08）：Choice（/Ch，/Opt 校验 + 外观再生）与 Button（/Btn，/V+/AS 状态切换）字段填充
- [x] fix（2026-11-08）：**ToUnicode 存在时 `/Differences` 字形名解析被跳过**——TeX/PDFium 产出的论文中 `fi`/`fl` 连字渲染为 .notdef（arXiv "Unified" 标题 bug）；名称映射现在无条件解析，文本映射仍由 ToUnicode 主导
- [x] XFDF 导入/导出（2026-11-26）：`torcular forms --xfdf-out` 导出全部字段（文本/选择/按钮当前状态），`--xfdf-in FILE --out PDF` 复用 `write_with_filled_form` 填值并重生成 appearance；单测 + `formfield.pdf` 往返测试。
- [x] TODO（P2，编辑/UI，2026-12-25）：批注创建/编辑/删除与 a11y 报告已接入——`torcular-write` 支持 Highlight/Underline/Strikeout/Squiggly/Square/Circle/Line/Polygon/Polyline/Ink/FreeText/Caret/TextStamp，viewer 新增批注侧栏、页面绘制模式、XFDF 导入导出与 a11y 面板。
- [x] 批注跟进（2026-12-26）：Caret/Stamp 外观再生、Ink `/InkList` 几何/矩形编辑、FreeText 背景/边框/对齐/透明度与 `/DA`、缩略图缓存失效、旋转/无 id 批注都已完成；web 67/Node 93/write 295。
- [x] R6 第一片（2026-11-08）：`torcular-js` — `JsProvider` 抽象（host callback / qjs）；`torcular-content` 解析字段 `/AA`（C/F/K/V）；AcroForm 事件环境（event/this/getField/AFSimple_Calculate）；`js-qjs` 同时支持 native 与 wasm32-unknown-unknown（内存/栈/时限沙箱）；`torcular js [--field N --run ACTION]`
- [x] R6 wasm（2026-11-08）：`torcular-web::TorcularDocument::set_js_provider(callback)` 外部执行通道；headless Chrome 用 `merged_field_actions.pdf` 验证回调命中、返回值回传、无 provider 明确报错
- [x] R7 第一片（2026-11-08）：`torcular-xfa` — `/XFA` 数组/间接数组/单 XDP 流；XDP 顶层包拆分；`datasets`/XFDF 静态值；`dynamicRender` 分类；`torcular xfa [--json] [--packet NAME]`
- [x] TODO（R6+，2026-12-28 状态）：Acrobat/AcroForm JS 对象模型已覆盖 pdf.js scripting 的全部 doc/app/field 方法，并接入 validate/format/calculate 写回、richValue/图标/控件几何旋转、动作/脚本/页面转场/页面标签/页框/页序/批注增删改/OCG/Weblinks/主机文件表/文本与图片水印及其 OCG 可见/打印控制与 `bFixedPrint`、文档 named-icon 树（`/Names /TorcularIcons` 持久化、`doc.icons`/`importIcon`/`getIcon`/`addIcon`/`removeIcon`、主机文件/按钮图标复用）（js 93 qjs、web 118、write 357，1 ignored；content 924）。FixedPrint 渲染兼容已接入（annotation `/OC` 过滤、`/FixedPrint` matrix/H/V 百分比近似）；其余宿主操作（`saveAs`/`importXFDF`/`exportAsXFDF`/`mail`/`print`/`openDoc` 等）按设计保持显式 effect；纯 Rust Boa provider 可选兜底未做。
- [x] TODO（R7+，2026-12-03）：XFA 静态布局/渲染已完成（多 pageArea、重复实例、表格、条码、图像、字体继承、M3a 控件；13 页 strict exit 0、35 页 0.00524692）。
- [x] 动态 XFA 脚本切片（2026-12-26）：`torcular_xfa::script` 在沙箱中运行 JS 事件，提供 `xfa.form`/全局字段/`resolveNode`/`xfa.host`，按 initialize→formReady→calculate（最多 4 轮）产出 SOM 路径更新并覆盖 layout/painter 文本、条码、复选框、列表与日期；web `xfa_run_load_scripts` 可用。2026-12-26 增补有界 Rust FormCalc（聚合/字符串/日期时间、指数字面量、索引/通配引用、`resolveNode`、`if`/`choose`）、显式 validate/click/mouse/change 触发、`resetData` 恢复模板默认、重复字段逐实例 SOM 更新、`/XFA` datasets/XFDF/template 值写回与 web `xfa_write_updates`/`xfa_run_trigger_and_write`、CLI `xfa --run-load|--trigger|--update --out`；财务函数（Apr/Cterm/FV/Ipmt/NPV/Pmt/PPmt/PV/Rate/Term，周期/迭代/收敛限额）、`Date()`/`Time()` 主机时钟（wasm 固定纪元回退）、`Num2GMTime` 与日期时间解析防 panic 加固、`Get`/`Post`/`Put` 显式主机策略钩子（默认拒绝、无网络 I/O，8 次/256KiB 限额）、重复 subform/field 模板脚本逐 `[n]` 实例展开与定向触发已接入；写回/布局测试覆盖逐实例。渲染仍不隐式执行脚本（保留显式触发 API）；wave 8 新增 `Eval`/`Parse`/`Encode`/`Decode`（URL/HTML/XML 有界）、`UnitType`/`UnitValue`/`Uuid`，以及有界 `var`/`for`/`while`/`break`/`continue`/`elseif`；wave 9 新增主机时区偏移钩子 `XfaScriptHost::formcalc_timezone_offset_minutes()`（默认 UTC，-840..=840）、Date()/Time() 本地化与跨日、GMT±HH:MM 格式化、Num2GMTime/Time2Num/IsoTime2Num 显式时区，以及有界 `foreach`/`return`/`exit`；base64/hex Encode 已支持（xfa 180, web 98 xfa+js-qjs）。剩余限制为 `Parse` 数值/日期图案的完整子集；`Uuid` 已与时钟解耦（同一脚本/计数确定性输出）；时间图案解析支持字面量、12 小时制、小数秒与 `Z` 时区 token（按 pdfium ResolveZone 应用主机时区偏移），两位年 pivot `<=29` 对齐全 pdfium，CLI `torcular xfa` 新增 `--now ISO8601` 与 `--timezone MINUTES` 覆盖默认墙钟/时区（xfa 194）。
- [x] 规格重提取（2026-11-08）：按 pdfium/pdf.js 六个子系统补出 100 条 allium 规则（`spec/fonts|content|raster|forms|document|parser-security.allium`），每条带参考 file:line、状态标记与 gap id；报告 `docs/notes/spec-extraction.md`；`tools/spec-status.py --strict`
- [x] 规格重提取修复（2026-11-08）：ToUnicode 缺项回退、widget `/V`→`/AS` 回退、字段/控件去重、structure `/K` MCID、0 基目标页、书签 `/Next` 环（6 条隐蔽路径，均有回归测试）
- [x] P1（content，2026-11-08）：`Q`/Form 恢复文本位置、颜色空间与 pattern 选择（C1/C2，T3 C1/C2 无回归）
- [x] P1（content，2026-11-08）：inline image 键展开 + filter 解码 + BI 绘制（C6）
- [x] P1（content，2026-11-08）：tile `/BBox` clip、负步长、缺 BBox 不画（C4）
- [x] P1（content，2026-11-08）：Form 循环按对象/内容身份立即截断（C7）
- [x] P1（content，2026-11-08）：ET 时按最终 Tr 提交 text clip（C9）；Type3 强制 fill（C11）；ExtGState 线宽/线型/字体（C12）；隐藏 OCG 只抑制绘制（C15）
- [x] P1（fonts，2026-11-08）：Differences 未知名称逐项容错（F5）；简单 TrueType 按编码名→Unicode→cmap（F6 主路径）
- [x] P1（fonts，2026-11-08）：Symbol/ZapfDingbats 内建编码与字宽（F3）
- [x] P1（fonts，2026-11-08）：嵌入 CMap 流（codespace 混合码长 + cidchar/cidrange + usecmap）（F1）
- [x] P1（fonts，2026-11-08）：竖排 origin：DW2[0]/[1] 默认 880/-1000，无 `/W2` 时半字宽居中，轮廓同步平移（F8）
- [x] P1（fonts，2026-11-09）：Type3 宽度回退到 CharProc d0/d1；Differences 缺名走 base encoding；FontBBox 经 FontMatrix 变换（F9）
- [x] P1（fonts，2026-11-09）：Type1 `seac` 与 CFF 四参数 `endchar` 组合 base+accent，不可解析组件才不画（F10）
- [x] P1（fonts，2026-11-09）：symbolic TrueType 走 (3,0) 前缀 cmap / MacRoman (1,0)，无 cmap 时 code-FirstChar+3（F7）
- [x] P1（fonts，2026-11-09）：预定义 CMap 缺码回退到 CID 0（.notdef、/DW），不再回退为原始 code（F13）
- [x] P1（fonts，2026-11-09）：无 /Widths 时用内嵌 face advance；空 /Widths 用 MissingWidth；非嵌入缺字形用 space advance（F11）
- [x] P1（fonts，2026-11-09）：中文 TrueType 无 FontFile2 时按 GBK-EUC-H/Adobe-GB1 处理（F16）
- [x] P1（fonts，2026-11-09）：标准字体 CID 的 base glyph-order 表在部分 ToUnicode 下仍保留（F17）
- [x] P1（fonts，2026-11-09）：替代字体轮廓按 /Widths 缩放或平移以匹配声明宽度（F18）
- [x] P1（fonts，2026-11-09）：预定义 CMap 全量接入 pdf.js 的 168 张表（F2）
- [x] P1（fonts，2026-11-09）：sfnt 包裹的 CID-keyed CFF 按 charset 位置映射 GID（F12）
- [x] P1（fonts，2026-11-09）：简单 TrueType 的 (3,0) 前缀掩码与 post 名称回退（F6）
- [x] P1（fonts，2026-11-09）：bfrange 多单元目标按 UTF-16 大端进位，不再只回绕末位（F15）
- [x] P1（document，2026-11-09）：/Kids 内联 page/page-tree 字典在加载时物化为间接对象（D4）
- [x] P1（document，2026-11-09）：OCMD `/VE` 的 And/Or/Not 表达式求值（D6）
- [x] P2（document，2026-11-09）：页码字母标签按 26 块重复（27→aa），未知样式空数字（D7）
- [x] P2（document，2026-11-09）：大纲保留非 GoTo 动作和 /Count /F /C（D8）
- [x] P2（document，2026-11-09）：附件名/流按 UF→F→DOS→Mac→Unix 回退并去掉路径（D11）
- [x] P2（document，2026-11-09）：XMP 支持直接/间接流并校验 /Type /Metadata + /Subtype /XML（D12）
- [x] P2（document，2026-11-09）：/Resources 按最近字典整体替换，不再跨祖先按名合并（D13）
- [x] P1（write，2026-11-09）：继承的 /Ff ReadOnly 阻止填值，批量写入跳过只读字段（M18）
- [x] P1（parser，2026-11-09）：增量更新 trailer 从旧 revision 继承缺失的 /Root /Info /Encrypt /ID（P8）
- [x] P2（parser，2026-11-09）：短/错填充 AES 数据 fail-soft，不丢弃对象（P15）
- [x] P1（parser，2026-11-09）：新 revision 的 free entry 遮蔽旧 live entry；同对象更高 generation 胜出（P2）
- [x] P2（parser，2026-11-09）：recovery 读取 /Type /XRef 流字典作为 trailer（P7）
- [x] P2（parser，2026-11-09）：IncrementalDocument::delete_object 写 generation+1 的 free entry（P10）
- [x] P1（parser，2026-11-09）：签名字典 /Contents 在读/写两个方向都保持原密文（P3）
- [x] P1（render，2026-11-08）：stroke cap/join/miter/dash（R3）
- [x] P1（render，2026-11-08）：`/Decode` 与 Indexed/raw color key、SMask 优先（R4）
- [x] P1（render，2026-11-08）：镜像/旋转 image matrix（R2）
- [x] P1（render）：stencil `/ImageMask` solid + pattern tint 均已实现
- [x] P1（render，2026-11-08）：解码失败不画灰占位（R5）；`Tr` 越界保持前一模式（C10）
- [x] P1（forms，2026-11-08）：0 字号自动适配（M3）
- [x] P1（forms，2026-11-08）：按钮 export value / `/AS` 单选组（M5）
- [x] P1（forms，2026-11-08）：flatten 只合并可绘制 widget、隐藏 widget 保留、/Fields 递归清理（M6）
- [x] P1（forms，2026-11-08）：comb/multiline/password 外观（M4）
- [x] P1（forms，2026-12-03）：`/DA`→widget/field/AcroForm 与 `/DR`→page resources 已实现；不可解析/缺失 `/AP` 时 reader 按 `/NeedAppearances` 重新生成外观（`interp.rs` 的 `generated_annotation_appearance`，含 `/MK` 背景、`/BS` 边框、字段对齐），writer 在填表时同步清除该标志。
- [x] P1（document，2026-11-08）：Crop∩Media、零面积 box 拒绝、page-local UserUnit + viewport 单次缩放（D5）
- [x] P1（document）：页树 typeless leaf/无 Kids Pages/自引用/内联页字典全部修复（D4，2026-11-09）
- [x] P1（document，2026-11-08）：`/Names /Dests` 优先、直接数组、outline 命名目标（D2）
- [x] P1（document，2026-12-03）：OCG 对象身份/Configs/OCMD、`/VE` 的 And/Or/Not 求值（D6）与隐藏 span 只抑制绘制、保留图形状态（C15）均已实现并有测试 `hidden_ocg_keeps_graphics_state_changes`、`ocg_usage_view_state_overrides_the_configuration`。
- [x] P1（parser，2026-11-08）：`PdfFile::document` 对 eager ObjStm/xref 流应用 64 MiB 默认上限（P1）
- [x] P1（writer，2026-11-08）：加密输入拒绝写（P5）
- [x] P1（encryption，2026-12-25 复核）：bug_1124998 `/V 1 /R 3 /Length 40` 的密码是 `"test"`（pdfium 测试同样以该密码打开），不是空密码实现 bug；新增 `/O`/`/U`/`/P`/`/ID` 算法向量与可选 fixture 回归测试（`tests/encryption_r3.rs`）。
- [x] BrotliDecode 已支持且超过 pdfium（2026-11-09）：`brotli-decompressor` crate
  处理 `/BrotliDecode`（含 `/ASCII85Decode /BrotliDecode` 双层）；pdf.js 同样支持
  （`brotli_stream.js`）；pdfium 不支持。"pdfium text page empty" skip (5) 不是
  Brotli 问题，而是 minimal-text 页面（shading-only 3–10 字节），pdfium 计为 0 字符。
  allium `AllStandardFiltersAreDecoded` 登记。
- [x] P1（parser，2026-12-25）：bug_782596 NUL-in-reference + bug_828049 malformed nested dict 已修复——PDF 空白含 NUL 的间接引用解析、流字典嵌套在 `stream` 边界恢复、catalog/Pages 为流字典或内联字典时物化、`get_dictionary` 接受流字典；4 项 constructed-byte 回归测试在 `tests/parser_tolerance.rs`。
- [x] P1（parser/writer，2026-12-03 复核）：xref free/generation（P2）、签名 `/Contents` 保持密文（P3）、增量 header 基址（P4）、恢复跳过流内 trailer（P6）、xref stream trailer 恢复（P7）均已由后续切片关闭；保留 bug_782596/828049 两条 crash 容忍项见下。
- [x] P1（layout）：合成空格窗口 [0.102, 0.6]·fontSize（D16，2026-11-09）
- [x] P2（2026-12-03）：`tools/spec-status.py --strict` 为 implemented 121 / partial 0 / missing 0 / violated 0；无剩余 partial 规则。
- [x] TODO（2026-12-26）：T7 hash manifest——`tools/t7-manifest.sh`（canonical node-target wasm32 构建/复用）与 `tools/t7-manifest.mjs` 固定 tile 栅格顺序，记录 wasm 模块 SHA-256 与逐页尺寸/RGBA tile 字节 SHA-256，无时间戳/平台元数据；`--check` 校验 wasm、dpi/tile、页尺寸与像素哈希（失配退出 1）；已用 `hello_world_rotated.pdf` 验证生成/复验/篡改/设置不一致/多余文件路径。
- [x] M4：标准 Helvetica overlay 按 WinAnsi/CP1252 单字节编码，非覆盖字符明确报错
- [x] 参考集：pdfcraft 更新到 `0839c1e`（行为参考，几何/文本仍以 pdfium/pdf.js 为准）
- [x] M2：blend mode 按图形状态逐操作合成；`xfermodes*.pdf` 与 pdfium 一致


## 任务列表

### 项目分析
- [x] 设计 notes/ 文件命名规则 → `CLAUDE.md`
- [x] 分析 kreuzberg 项目结构与全部数据解析功能
- [x] 分析 opendataloader-pdf 项目结构与功能
- [x] 撰写 kreuzberg-overview.md
- [x] 撰写 kreuzberg-data-parsers.md
- [x] 撰写 kreuzberg-pdf-capabilities.md
- [x] 撰写 odl-overview.md
- [x] 撰写 odl-pdf-capabilities.md
- [x] 撰写 cross-pdf-comparison.md

### veraPDF 系列
- [x] 分析 veraPDF-library/parser/model 三个项目
- [x] 撰写 verapdf-ecosystem.md
- [x] 撰写 verapdf-parser.md
- [x] 撰写 verapdf-model.md
- [x] 撰写 verapdf-library.md

### 版面分析算法
- [x] 深度分析 ODL XY-Cut++ 算法 → `odl-xy-cut-plus-plus.md`
- [x] 深度分析 ODL TriageProcessor → `odl-triage-processor.md`
- [x] 深度分析 ODL 标题/列表/段落检测 → `odl-heading-list-paragraph.md`
- [x] 深度分析 ODL 表格检测（边框+聚类+归一化）→ `odl-table-detection.md`
- [x] 深度分析 ODL 内容过滤/页眉页脚/删除线 → `odl-content-filtering.md`
- [x] 深度分析 Kreuzberg RT-DETR → `kreuzberg-rtdetr-layout.md`
- [x] 深度分析 Kreuzberg TATR → `kreuzberg-tatr-table.md`
- [x] 深度分析 Kreuzberg SLANeXT/YOLO/模型管理 → `kreuzberg-slanext-table.md`
- [x] 深度分析 Kreuzberg 版面组装/层级重建 → `kreuzberg-layout-assembly.md`
- [x] 版面算法全面对比 → `cross-layout-algorithms.md`

### 补充分析（关键遗漏）
- [x] Kreuzberg OCR 三后端详解 → `kreuzberg-ocr-backends.md`
- [x] ODL MCP 服务器 → `odl-mcp-server.md`
- [x] veraPDF WCAG 验证规则 → `verapdf-wcag-rules.md`
- [x] ODL 输出格式与 CaptionProcessor → `odl-output-formats.md`
- [x] Kreuzberg 文本分块策略 → `kreuzberg-text-chunking.md`
- [x] Kreuzberg Tree-Sitter 代码智能集成 → `kreuzberg-tree-sitter.md`
- [x] Kreuzberg Tree-Sitter Rust 解析实例 → `kreuzberg-tree-sitter-rust.md`

### Tree-Sitter 语言分析 (30 文件)
- [x] 30 种主要编程语言的 CST/SCM 查询深度分析 → `notes/tsl/`

### 版面识别与迁移评估
- [x] ODL 版面识别算法深度分析 → `odl-layout-detection.md`
- [x] ODL → PDFium 迁移风险评估 → `odl-migration-to-pdfium.md`
- [x] ODL Java 处理流水线 → `odl-java-pipeline.md` + `odl-java-pipeline-page.md` + `odl-java-pipeline-cross.md`
- [x] 逐处理器迁移可行性与工作量评估 → `odl-pdfium-migration.md`
- [x] PDFium COS 级访问能力修正分析 → `odl-pdfium-cos-analysis.md`
- [x] veraPDF WCAG 4 大核心算法深度分析 → `verapdf-wcag-algorithms.md` + 4 个子页面

### 新项目分析
- [x] MinerU 生态分析 (MinerU + PDF-Extract-Kit + DocLayout-YOLO) → `mineru-overview.md`
- [x] Docling 生态分析 (docling + core + parse + ibm-models) → `docling-overview.md`
- [x] PP-DocLayoutV2 推理管线详解 → `mineru-pp-doclayoutv2.md`
- [x] QPDF vs PDFium 版面分析对比 → `cross-qpdf-vs-pdfium.md`
- [x] 类型驱动的管线切换机制对比 (ODL/MinerU/Docling) → `cross-type-based-switching.md`
- [x] PDFium 接口充分性评估：1246+ API 全面覆盖版面分析 → `cross-pdfium-api-adequacy.md`
- [x] 版面分析测试数据集与评估方法 (ODL 测试 + 公开数据集) → `cross-layout-testing-datasets.md`

## 产出文件清单

### 项目分析 (7 文件)
| 文件 | 内容 |
|------|------|
| `CLAUDE.md` | 文件命名与组织规则 |
| `kreuzberg-overview.md` | Kreuzberg 项目总览 |
| `kreuzberg-data-parsers.md` | 全部 91+ 格式解析功能 |
| `kreuzberg-pdf-capabilities.md` | PDF 提取/OCR/版面分析 |
| `odl-overview.md` | OpenDataLoader PDF 总览 |
| `odl-pdf-capabilities.md` | PDF 功能详解 |
| `cross-pdf-comparison.md` | PDF 能力对比 |

### veraPDF WCAG 核心算法 (6 文件)
- [x] veraPDF WCAG 核心算法总览 → `verapdf-wcag-algorithms.md`
- [x] TableBorder 表格边框检测 → `verapdf-wcag-table.md`
- [x] ListLabels 8种编号检测 → `verapdf-wcag-list.md`
- [x] ChunksMerge 9轮段落合并 → `verapdf-wcag-merge.md`
- [x] headingProbability 10系数模型 → `verapdf-wcag-heading.md`
| 文件 | 内容 |
|------|------|
| `verapdf-ecosystem.md` | 三组件生态总览 |
| `verapdf-parser.md` | 解析器详解 |
| `verapdf-model.md` | 6 层对象模型 |
| `verapdf-library.md` | 验证引擎详解 |

### 版面分析算法 (10 文件)
| 文件 | 内容 |
|------|------|
| `odl-xy-cut-plus-plus.md` | XY-Cut++ 阅读顺序算法 |
| `odl-triage-processor.md` | 页面分诊算法 |
| `odl-java-pipeline.md` | JAVA 路径完整处理流水线（主编排） |
| `odl-java-pipeline-page.md` | 页内处理器详解（Phase B） |
| `odl-java-pipeline-cross.md` | 跨页处理器详解（Phase D） |
| `odl-heading-list-paragraph.md` | 标题/列表/段落检测 |
| `odl-table-detection.md` | 多策略表格检测 |
| `odl-content-filtering.md` | 内容过滤/页眉页脚/删除线 |
| `kreuzberg-rtdetr-layout.md` | RT-DETR v2 版面检测 |
| `kreuzberg-tatr-table.md` | TATR 表格结构识别 |
| `kreuzberg-slanext-table.md` | SLANeXT/YOLO/模型管理 |
| `kreuzberg-layout-assembly.md` | 版面组装与层级重建 |
| `cross-layout-algorithms.md` | 两项目算法全面对比 |

### 补充分析 (6 文件)
| 文件 | 内容 |
|------|------|
| `kreuzberg-ocr-backends.md` | Tesseract/PaddleOCR/EasyOCR 三后端对比 |
| `odl-mcp-server.md` | MCP 服务器：LLM 工具调用集成 |
| `verapdf-wcag-rules.md` | WCAG 1100+ 条验证规则引擎 |
| `odl-output-formats.md` | JSON/Markdown 输出 + CaptionProcessor |
| `kreuzberg-text-chunking.md` | Fixed/Semantic/Token 三种分块策略 |
| `kreuzberg-tree-sitter.md` | Tree-Sitter 248 语言代码结构提取管线 |
| `kreuzberg-tree-sitter-rust.md` | Rust 语言 AST 解析实例 (CST/查询/嵌套结构) |

### Tree-Sitter 语言分析 (30 文件)
所有文件位于 `notes/tsl/` 子目录，每种语言一个文件：

| 文件 | 语言 |
|------|------|
| `tsl-c.md` | C |
| `tsl-cpp.md` | C++ |
| `tsl-csharp.md` | C# |
| `tsl-dart.md` | Dart |
| `tsl-elixir.md` | Elixir |
| `tsl-erlang.md` | Erlang |
| `tsl-go.md` | Go |
| `tsl-graphql.md` | GraphQL |
| `tsl-groovy.md` | Groovy |
| `tsl-haskell.md` | Haskell |
| `tsl-html.md` | HTML |
| `tsl-java.md` | Java |
| `tsl-javascript.md` | JavaScript |
| `tsl-julia.md` | Julia |
| `tsl-kotlin.md` | Kotlin |
| `tsl-lua.md` | Lua |
| `tsl-ocaml.md` | OCaml |
| `tsl-perl.md` | Perl |
| `tsl-php.md` | PHP |
| `tsl-powershell.md` | PowerShell |
| `tsl-python.md` | Python |
| `tsl-r.md` | R |
| `tsl-ruby.md` | Ruby |
| `tsl-rust.md` | Rust |
| `tsl-scala.md` | Scala |
| `tsl-solidity.md` | Solidity |
| `tsl-sql.md` | SQL |
| `tsl-swift.md` | Swift |
| `tsl-typescript.md` | TypeScript |
| `tsl-zig.md` | Zig |

## 2026-11-09 并行规格收敛

- [x] 六份提取规格 100/100 条规则 `implemented`，0 partial / 0 missing / 0 violated（`tools/spec-status.py --strict`）。
- [x] 本轮并行关闭：C3/C5/C13/C14/C16/C17；R1/R6/R7/R8/R9/R10/R11/R12/R13/R14/R15；M1/M7/M9/M10/M11/M12/M13/M14/M15/M16/M17；D9/D10/D14/D15；P4/P6/P9/P11/P12/P13/P14/P16；F14。
- [x] 产品级后续（非渲染，2026-12-28 状态）：批注类型与 a11y 报告已完成；XFA 静态布局/渲染与动态 FormCalc/JS 脚本主体已接入（xfa 195 tests；`Parse` 时间图案/时区换算/替代模式 `|`/两位年 pivot、es/it/pt/nl locale 月名/星期名已扩展）；Acrobat JS 模型主体已完成（含 named-icon 树、FixedPrint 与 annotation `/OC`），剩余边缘仅显式 effect 宿主操作与可选 Boa provider；编辑能力按上方 `edit` 可选构建 feature + PdfCraft 对齐面收口（Cargo 门控与读写分离已实装，默认构建不携带 edit-only 依赖/wasm 绑定，默认 wasm 缩减至 15,176,304 bytes；A13 preflight/optimize P2 与完整 Acrobat API、显式 effect 宿主操作、可选 Boa provider 保留为后续可选/非阻塞边缘）；编辑库之外的 UI/measure/compare/OCR/3D 仍为非目标。

## 2026-11-09 T3/T2 skip audit

- [x] T3 C2 (836): **737 pass / 14 fail / 85 skip → 821 pass / 10 fail / 5 skip** (1.20%).  The five skips are files pdfium also refuses (`Encrypt_is_damage`, two public-key handlers, `CF_Strf_stmf_DefaultCryptFilter`, `EncryptMetadata_T`).
- [x] T2 C2 (836): **418 pass / 0 fail / 418 skip → 494 pass / 0 fail / 342 skip** (0.00%).
- [x] T1 (400) unchanged: 155 pdfium pass, 6 pdf.js, 1 known, 0 fail, 238 skip.
- [x] Parser recovery closed: truncated PNG-predictor rows, short `/Index` bodies, comments/strings/concatenated objects in the rebuild scan, unterminated streams bounded at `/endobj`, commented `trailer` dictionaries, missing `]` in arrays, and Identity crypt filters that read without a password but still refuse writes.
- [x] P1 (parser, 2026-11-25): a stream with **no `/Length`** is recovered from the single EOL-framed `endstream`+`endobj` fence instead of returning an empty stream (bounded recovery; ISO 32000-1 7.3.8.2 makes `/Length` required). Closed the `FRC_4.5.3_DeviceGray_g.pdf` 0-glyph case; item corpus matched +25 (C2), raster gate and T2 unchanged. Test `stream_without_length_recovers_from_endstream_fence`; lopdf fork `0e69145`.
- [x] Content diagnostics: `Tf`/`i`/`ri` are standard operators; a painted lone moveto is a no-op and `m h S` with round caps paints the pdfium dot.
- [x] Specs: 106/106 implemented (0 partial / missing / violated), five new rules with evidence and regression tests.
- [x] Shading closes: unusable `/PatternType 2` paints nothing instead of the previous solid colour (four `bug_481_*` fixtures went from black pages to pdfium's blank page), `sh` no longer paints `/Background` (`2_shading_type4_h`), and a one-operand `Tf` no longer reinterprets its operand as a size.
- [x] Fork tiny-skia to coreseekdev/tiny-skia (2026-11-09): workspace patched.
  gradient_many_stops root cause is pattern transform composition, not sampling.
- [x] AA gamma correction tested and rejected (2026-11-09): edge pixels are 59% lighter + 41% darker (no systematic bias) — inherent to analytic vs FreeType rasterisation, not fixable with a global correction.
- [x] shading gradient rendering µpt→pt fix (2026-11-09): cpu.rs Axial/Radial gradient
  coords divide by 1M (matching rect_path), fixing stroke_pattern + shading_pattern tests
- [x] gradient_many_stops rendering（2026-12-03 关闭）：最终定性为 **golden 与本地 pdfium 的参考分歧**，不是渲染缺口。`tools/known-differences.toml` 记录：per-pixel shading 路径与本地 pdfium-dump 的 MAE 为 0.0000；语料 golden 由另一套 Skia 光栅器生成，和 pdfium 自身也不一致。保留 golden-only，不再追踪。
- [x] AA deep-dive complete (2026-11-09): tiny_skia uses SUPERSAMPLE_SHIFT=2
  (4x4=16 coverage levels/pixel), pdfium FreeType uses PIXEL_BITS=8 (256 levels).
  Increasing to shift=3 fails (i16 overflow: 8191<<3=65528>32767) and does NOT
  improve T3 scores (18.6% vs 18.4% for example_017) — the AA difference is
  algorithmic (analytic path AA vs FreeType scanline cell accumulation), not
  resolution-based.  A proper fix requires porting FreeType's cell-based
  rasteriser or using skia-safe (C++ Skia which delegates text to FreeType).
- [x] gradient_many_stops per-pixel debugger（2026-12-03 关闭）：调查结论同上，已由 `known-differences.toml` 的 reference-rasterisation 条目取代；本地 pdfium oracle 已经逐像素一致。
- [x] AA root cause CONFIRMED via skia-safe A/B test (2026-11-10):
  Rect at fractional position (10.3, 10.7)→(60.9, 70.1):
  left edge: skia=76 (analytic, exact 0.7 coverage), tiny=63 (4x4=3/4=0.75)
  top edge: skia=178 (exact 0.3), tiny=192 (4x4=1/4=0.25)
  bottom edge: skia=229 (exact 0.1), tiny=255 (4x4=0/4=0, MISS!)
  tiny_skia 4x4 supersampling quantises coverage to 16 discrete levels
  (4 per axis), causing ±32 grey level errors on AA edges.  Skia C++
  uses SkScan_AAAPath (analytic trapezoid intersection, "ground-truth
  coverages analytically").  Fix: port analytic AA to tiny-skia fork.
- [x] AA root cause CONFIRMED via skia-safe A/B test (2026-11-10):
  Rect at fractional position (10.3, 10.7) to (60.9, 70.1):
  left edge: skia=76 (analytic, exact 0.7 coverage), tiny=63 (4x4=3/4=0.75)
  top edge: skia=178 (exact 0.3), tiny=192 (4x4=1/4=0.25)
  bottom edge: skia=229 (exact 0.1), tiny=255 (4x4=0/4=0, MISS!)
  tiny_skia 4x4 supersampling quantises coverage to 16 discrete levels
  (4 per axis), causing plus/minus 32 grey level errors on AA edges.  Skia C++
  uses SkScan_AAAPath (analytic trapezoid intersection, "ground-truth
  coverages analytically").  Fix: port analytic AA to tiny-skia fork.
- [x] AA shift=3 tested: A/B diff pixels halved (218→109), but T3 scores unchanged.
  Text glyph rendering differences (FreeType vs path AA) dominate over supersampling
  resolution for real PDFs.  Analytic AA (SkScan_AAAPath port) remains the proper fix
  but requires a moderate rewrite of the scan converter.  Fork ready for this work.
- [x] AA optimisation attempts completed (2026-11-10):
  shift=3 (8x8=64 levels): A/B diff halved but T3 WORSE (811/20 vs 821/10),
  plus 19 tiny_skia reference tests break.
  blit_span exact f64 coverage: AlphaRuns accumulation model incompatible.
  CONCLUSION: AA differences are inherent to the rasteriser algorithm
  (4x4 supersampling vs FreeType cell accumulation vs Skia analytic AA).
  Proper fix requires porting SkScan_AAAPath analytic AA, which needs
  a redesigned coverage accumulation buffer (not run-length encoded).
  This is a major rewrite of the scan converter + blitter interface.
  For now, the 10 T3 AA failures remain as known differences.
- [x] T3/C2 剩余 10 个失败（2026-12-03 关闭）：全部登记为 reference-rasterisation（TCPDF 字形 FreeType hinted-grid AA 相位差），逐页在 `tools/known-differences.toml` 有机制与 A/B 证据；当前 raster gate 829 checked / 808 pass / 20 golden-only / 1 known / 0 fail，没有可归因到引擎规则的可修项。

## 2026-11-09 字体子集与生产差距评估

- [x] CFF 子集字体：charset 使用纯 AGL 名（`A`/`percent`）而 `/Differences` 只覆盖
  fi/ff/ffi 连字时，按解码字符回查 charset 名（BabelDOC 双语 PDF 英文页此前整页
  占位框）。`spec/fonts.allium` `SubsetCffCharsetNamesResolveSparseDifferences`，
  回归测试 `plain_agl_charset_names_resolve_without_differences`。
- [x] 表单 `/BBox` 反序（`[0 799 595 0]`）按 pdfium 归一化，避免整个 Form 被空裁剪。
- [x] 新增生产差距评估：`docs/notes/production-gap-vs-pdfjs.md`（P0：Range/分块加载、
  tile-only 渲染、可取消 worker、host 字体注入、fuzz；P1：文本层分栏、表单 UI、
  打印、a11y；P2：XFA/JS/注释编辑）。

## 2026-11-09 生产化第一步（浏览器）

- [x] `render_tile` 改为按 tile 直接渲染（`torcular-render::render_tile`，1px bleed），
  web 层整页 RGBA ≤48 MiB 走快速整页路径、超过则只分配 tile；
  `DisplayCache` 跨 dpi 复用 display list。
- [x] `TorcularDocument::open_with_password`、`metadata()`、`outline()`、`links(page?)`
  （display-space 矩形，含 /Rotate）、`set_host_fonts()`（wasm 无系统字体，host
  面优先于同名 bundled 面）。
- [x] 回归：tile 与整页渲染逐像素对照（AA 边缘容差）、大页绕过整页栅格、
  缓存/damage 语义更新。
- [x] 解码图像 LRU 缓存（64 MiB，按 ImageData 身份键）：大页 tile 渲染不再每 tile
  重新解码同一张图；600 dpi A4（54 MB 文档）10.1 s、峰值 +391 MB（受 tile 预算约束）。
- [x] tile 渲染按设备 bbox 剔除不相交的 op（glyph run 整组判断，64px 安全边距）；
  600 dpi A4（54 MB 文档）10.1 s → **2.2 s**，峰值仍 +391 MB。
- [x] 解析器级随机访问/惰性对象（2026-11-09，RangeSource）；
  仍缺：可取消渲染、持续 fuzz。
- [x] `fuzz/` cargo-fuzz 目标（`load` 解析/恢复，`render` 首页解释器+光栅）已加入并在
  150 个种子 PDF 上跑过 smoke run（353 exec，无 crash）；corpus/artifacts 不入库。
- [x] C2 在 tile/缓存改动后复跑：**821 pass / 10 fail / 5 skip（1.20%）**，与基线一致。
- [x] 只读阅读器 API 补齐：`page_labels()`、`attachments()`（元数据）、`form_fields()`
  （字段名/类型/值/选项/只读/必填/矩形/AA 脚本）。
- [x] 表单写回：`open_for_editing[_with_password]` + `save_with_form_values(assignments,
  flatten, incremental)`，wasm 接入 `torcular-write`；回归测试覆盖字段值往返。
- [x] `search(query, page?)` 行级大小写不敏感命中，返回 display-space 矩形。
- [x] 页面 display-list 缓存扩为 4 页 LRU（连续翻页不重复解释），整页栅格仍只保留一份。
- [x] `page_thumbnail(page, maxWidth)`（RGBA，保持纵横比/旋转）；`form_fields()` 增加
  `page` 与 `displayRect`（可做字段 overlay）。
- [x] `annotations(page?)`：subtype/rect(display)/quadPoints/contents/author/flags/color/uri；
  外观仍由 render 统一绘制。
- [x] 流式摄入：wasm `PdfLoader`（顺序/乱序 Range、缺失区间、finish[_for_editing]）
  + `examples/loader.js` 的 `PdfStreamLoader`（File 分块、HTTP Range 并发、进度/abort）；
  worker 支持 `open-file`/`open-url`，demo 走流式读取。
- [x] 持续滚动参考查看器 `examples/viewer.html`：页面虚拟渲染、文本层、链接、
  缩略图、outline、搜索跳转、缩放/适宽、流式读取进度；worker 按页持有
  OffscreenCanvas。
- [x] 惰性对象加载：`Reader` 使用 `Cow` 缓冲 + `read_shell`；`open_lazy`/`finish_lazy`
  只解析目录/页面树，页面内容按闭包 `get_object`；54 MB PDF 打开 +212 MB → +99 MB。
- [x] 查看器打印：Print 按钮先渲染全部页（页级等待队列），打印 CSS 隐藏侧栏/链接层。
- [x] `structure()` 暴露 Tagged PDF 结构树；查看器补充基础 aria（status live、页面
  role=document、缩略图可键盘访问、canvas aria-hidden）。
- [x] 查看器 worker 看门狗：渲染无进展超过 20s（`?watchdog=ms` 可调）时终止并重建
  worker、按原 source 重开文档；最多 2 次后报错。headless 以 1ms 超时验证了重启路径。
- [x] 查看器 90° 旋转（CSS transform，页面尺寸/滚动切换，文本层与控件随页旋转）。
- [x] 搜索命中按行/run 内字符比例返回子矩形与 matchStart/matchLength（同一行多个命中）。
- [x] 表单 overlay + 保存：文本/选择/复选/单选字段（FormWidget 暴露每个控件的
  rect/page/onState/currentState）；按 `page`/`displayRect` 覆盖在页面上，改动后
  Save 走 worker `save` → `save_with_form_values` 下载；lazy 文档保存时按需从
  reader 取字节，不需要常驻第二份文件。
- [x] `check-wasm.sh --bundle` 接入 `wasm-opt -Oz`：11.3 MB → 9.8 MB raw（gzip 5.34 → 5.27 MB）。
- [x] 真正的稀疏/range 数据源：`Reader` 增加 `RangeSource`，按需只取
  header/xref（含 `/Prev`）/页面树/解析到的对象区间（间接 `/Length` 预取）；
  浏览器 `PdfFileRangeReader`（FileReaderSync）与 `PdfUrlRangeReader`（worker
  同步 XHR Range）经 `TorcularDocument.openRanged(length, read)` 接入，worker/
  viewer 默认 ranged 并在加密/xref 损坏时回退整文件。56 MB PDF 打开取 0.6%、
  第 1 页闭包 1.3%；新的 T8 corpus gate：pdfium 362/362、pdf.js 864/864 对象
  与 eager 一致。range 文档只读（保存会明确拒绝）。
- [x] 窗口化稀疏缓冲（2026-11-09）：`SparseStore`（16 MB 块预算）+ 连续
  parse window，不再按文件长度分配 wasm 缓冲；50 MB 稀疏 fixture wasm
  9.3 MB / 取 70 KB。缩略图独立渲染，不填充页 display list/raster 缓存，
  56 MB 论文两页后 wasm 约 41 MB（由页面图像决定）。
- [x] 查看器页工作集上界：视口附近最多 10 页渲染状态，离窗 release 位图/
  display list/文本/链接层，滚回重渲染；缩略图 64 个独立 LRU；打开新文档
  关闭旧文档。506 页/1658 页实测渲染页 3–10、缩略图 ≤64；display list 有
  48 MB 字节预算，离开窗口的 pending 渲染可取消。
- [x] 搜索高亮按字符/glyph 精确包围盒（2026-11-09）：LTR 行用 glyph bbox
  并集，RTL/映射失败回退比例；`WWWW` in `iiii WWWW` 实测高亮 ~27%..100%。
- [x] 跨 run 短语搜索（2026-11-09）：按 layout 行全文匹配，run 偏移映射后
  跨字体/样式的短语仍精确高亮（"Florence-2: Advancing" 实测跨粗体/常规）。
- [x] 缩略图渲染绕过解码图像缓存（2026-11-09）：`with_image_cache_disabled`
  读不写，500 页侧栏扫描不再用全分辨率位图冲刷页面渲染工作集。
  56 MB 论文 16 个缩略图 wasm 36 MB（此前 41 MB）。
- [x] JS 可管理的缓存 API（2026-11-09）：`clearCache(kind)` 按 JS 调用方的
  策略清除 display/raster/images/text 缓存；TextCache（8 页 LRU）缓存
  搜索/文本层提取结果，避免 ranged 文档反复取对象。
  `setCacheLimits({displayPages,displayBytes,textPages,textBytes,imageBytes})`
  配置各缓存预算（worker `cache-limits` 消息）。
- [x] 持续 fuzz 战役（2026-11-11）：`fuzz/campaign.sh` 18 轮 × 15 min
  load/render 交替；每轮不限帽重建 + 1G 运行罩；malloc_limit 256MB 与
  rss_limit 768MB 的超限按 finding 记录并继续（artifact 留 fuzz/ 供分诊）。
  首批 findings：名树 /D 缺失 panic（已修 c368707）、JBIG2 解码瞬态峰值
  ~460MB（16.7Mpx 帽下合法；pdfium 同样分配——对抗输入预期行为，
  harness 每输入 clear_image_cache 镜像文档关闭生命周期）。
- [x] 有界内存硬化（2026-11-11）：解码预算 256MB + 像素面积帽 16.7Mpx
  （分配前维度 u64 拒绝，含 16-bit CMYK 内部峰值的面积语义）；
  display list 每页 1M op 预算（病态内容流不再无界分配）。
- [x] 持续 fuzz 冒烟（2026-11-09）：`load` 120 s / 2427 runs / 0 crash；
  `render` 118 s / 349 runs / 0 crash，但发现一个 slow-unit（4473×4473
  16-bit RGB FlateDecode 图像，解码 ~34 s）——这是已知的"无渲染取消/时间
  预算"缺口，不是新增回归。fuzz 已覆盖含 `SparseStore` 的 parser 路径。
- [x] 渲染取消与墙钟期限（2026-11-11）：`draw_ops_culled` 在每条
  display-list 操作间检查 TLS 取消标志，穿透全部递归入口（透明组/软掩码/
  图案），未取消时像素输出不变。`CancelHandle` + `with_cancel_handle`
  供 watchdog 线程；`with_render_deadline` 墙钟期限单线程即生效。
  wasm 面 `renderTileWithDeadline(page, dpi, tx, ty, tile, max_ms)` 让
  worker 封顶病理页面。fuzz render 目标 5 秒 watchdog 封顶此前 34 s 的
  4473×4473 病例。T3 C2 抽样 45/0 确认像素奇偶。
- [x] 小时级持续 fuzz（2026-11-11）：`fuzz/campaign.sh` 18 轮 × 15 min
  load/render 交替（transient service，构建不限帽预热、运行轮 1G 罩）。
- [x] 缩略图按目标尺寸降采样解码（2026-11-11）：`with_image_decode_cap`
  在解码后（/SMask 与 /Matte 合成之后）按整数 box 滤波降采样；
  `page_thumbnail` 以两倍缩略图宽（钳制 256..=1024）为帽，4000×3000 照片
  不再解码为 48 MB 位图后仅画进 100 px 侧栏块。降采样绕过解码图像缓存
  双向（不读全分辨率条目、不用小图覆盖）；页面渲染从不设帽，像素不变
  （T3 C2 抽样 45/0）。
- [x] 表单 overlay（2026-12-03）：viewer attachForms 已覆盖 text/button/choice 控件、焦点/aria、字段列表、save 与 submit；引擎侧 form fields / fill / save API 已接。
- [x] 跨线程渲染取消（2026-12-28）：`torcular-render` `with_cancel_probe` + web `renderRegionWithCancel`/`renderTileWithCancel`（`SharedArrayBuffer`/`Int32Array` + `Atomics`），viewer/worker 每页分配取消标志并按渲染序号忽略旧消息；支持跨源隔离时真实中断同步渲染，否则回退 deadline；render 137、web 109、perf-lint 0。
- [x] DCT 分级/条带 IDCT（2026-12-26）：vendored `jpeg-decoder` 新增 `DecodeScale`（1/1、1/2、1/4、1/8）与 `scale_to_fit`，接入 renderer 的 `decode_jpeg`/分条带 DCT 路径；4000×3000 4:2:0 cap=1024 的 RGBA 瞬态从 uncapped 48MB / 旧 12MB 降到 3MB（21.6ms vs 26.5ms；全分辨率像素不变）；progressive 系数面在分量完成后转为 u8 样本面并释放（2026-12-28），cap 小于 1/8 会回退到 1/8+box 滤波。测试：jpeg-decoder 9+8+2、render 133 lib（freetype 134）+17 dct_stage。

## 2026-11-14 性能首轮

- [x] 文本/版面路径：`Interpreter::for_text[_with_search]` 跳过图像解码、
  shader/pattern、glyph outline 与 display list（几何逐字节一致）。
- [x] `Font` 改为 `Arc<Font>`：`Tf`/`q`/`Q`/show 不再复制 `/Widths`、
  ToUnicode、Type3 char-proc 表。
- [x] `lopdf::Dictionary` 改用 FxHash；热路径字典探测不再走 SipHash。
- [x] form 资源按结构化指纹 interning（带上限 64），重复的巨型
  `/Resources` 只解析一份；`case10` 渲染 54.7 s → 2.8 s。
- [x] 加载期字典 interning + `Dictionary` 写时复制（`Arc<ObjectMap>`）：
  2,296 份重复的 2,296-entry `/ExtGState` 只保留一份；`case10`
  info 1.15 GB → 122 MB、render 1.15 GB → 195 MB，写回语义不变。
- [x] CLI 只读命令在加载完成后 `drop(file)`，不再让 93 MB 源缓冲活到
  文本/渲染阶段；`case10` render 峰值 195 MB → 121 MB。
- [x] 原生按需加载：复用 wasm 的 `read_shell`/`get_object`/页面闭包，
  提取为 `torcular-syntax::LazyDocument` + 文件 `RangeSource`。
  `info` 只取 shell + metadata/labels/outlines（case10 7 MB）；
  `text`/`layout`/`render` 默认取单页闭包，`--eager` 可回退全量加载。
- [x] 8-bit 原始图像快速路径 + ICC 256-entry 色调曲线 / 静态 sRGB 编码表；
  `fundamentals` render 0.38 s → 0.15–0.19 s，输出逐字节一致。
- [x] 文本重叠去重改为借用 key、两遍标记；`/ExtGState` 表改 FxHashMap，
  form 进入时父表为空则共享子表。布局/文本/像素输出不变。
- [x] 文本 glyph 文本/单字符 font name 直接 move 进 layout，去除每 glyph
  clone；ICC encode 用 `+0.5` 截断替代 roundf。
- [x] 8-bit 无 decode/mask 的 RGB/Gray/CMYK 分支快路径；ICC 改用
  18-bit encode 表 + bit-packed flat bucket，去掉三次邻表查询。
- [x] ICC 将 D50→sRGB 预乘进 profile 矩阵（32 份 ICC/color 文档 A/B
  逐字节一致）；`pdfium_stretch` 复用纵向累加缓冲。
- [x] `render --fast-png`/`TORCULAR_FAST_PNG=1` 可选 zlib fast 压缩：
  像素一致、文件更大；默认仍为 canonical PNG 设置。
- [x] PDF Flate 直接走 `zlib_rs::Inflate` 64 KiB 流式解压（保留 partial
  stream 容错与 raw-deflate 回退），不再经过 flate2 Read 适配器；
  `pdfium_stretch` 增加单 tap 最近邻直拷贝路径。
- [x] ICC `apply_rgba` 分块：先做 1024 像素的矩阵运算，再统一查 encode
  表，减少数据相关查表对算术流水线的影响；输出不变。
- [x] `ToUnicodeCMap` bfchar 单码改 FxHashMap，bfrange 仍用区间表；
  fundamentals text task-clock ~250 ms → ~175 ms，文本/layout 输出不变。
- [x] `/ExtGState` 改为 form 作用域栈：进入 form 只 push Arc，不再与父表
  合并；case10 text/layout/render 输出不变。
- [x] 文本分配收敛：`record_glyph` 不再为每 glyph 收集 chars Vec；PDF real
  短数字直接解析为尾数/十进制 scale（长尾数回退标准解析）；可选 key 用
  `Dictionary::get_opt`，miss 不再构造 DictKey(String)。
- [x] 字体名（`Font.base_name` / `Glyph.font` / `TextRun.font`）改为共享
  `Arc<str>`，单字符 glyph 文本按字符 intern；serde 输出仍为普通字符串，
  text/layout/PNG 逐字节一致。
- [x] `Font::decode_text` 对单字符映射直接返回 `char`，`/Differences` 表
  存 `Arc<str>`；只有连字/多码点/legacy 编码才分配 String。
- [x] 文档级 `FontCache`：按字体字典 object id 复用已解析的 `Arc<Font>`，
  `text`/`search`/`translate` 多页共享；fundamentals text 指令数 -32%，
  PDF32000 text -9.7%，输出逐字节一致。
- [x] micro 取整不再走 libm `round`：`round_to_i64` 用硬件截断 + 半值调整；
  重复 glyph 检测改用 `FxHashMap`。PDF32000 text 指令数再 -5.2%，
  fundamentals -2.3%，输出不变。
- [x] 布局分组/成行走 ASCII 快路径（不可见字符、空白、bidi、组合标记），
  重复 origin 内联存储，`sort_by_cached_key` 缓存排序键，行文本接管
  join 的 String；字体/替代字体的字符宽度表改用 `FxHashMap`。
  PDF32000 text 指令数再 -4.7%，fundamentals -3.3%，输出不变。
- [x] `show_string` 预计算 trm/text-to-user 并传入 `record_glyph`，glyph
  向量按字符码数预留；content 解析器按流长度预留 operation 向量；run
  text 预留小容量。PDF32000 text 再 -1.3%，fundamentals -0.8%，输出不变。
- [x] bbox/annotation/link/form/page-box 的 55 处 `(x*1e6).round()`
  改用 `to_micro`；无旋转文本用 `column_length(a, 0) = |a|` 跳过
  `hypot`。PDF32000 text 再 -0.7%，输出不变。
- [x] lopdf 的 name/integer/literal string/hex string 改为手写扫描：
  name 一次复制、integer 无 `from_str`、字符串直接处理转义/嵌套/CRLF；
  PDF32000 text 再 -7.5%，fundamentals -6.9%，输出不变。
- [x] `unsigned_int` 改为 u64 累加 + `UnsignedToken` 转换，object id/xref
  不再走 UTF-8 校验和 `FromStr`；PDF32000 text 再 -2.9%，输出不变。
- [x] `is_regular` 用 256 项常量表，空白/分隔符用直接匹配；`space` 改为
  字节循环跳过空白/注释。PDF32000 text 再 -4.5%，fundamentals -1.7%，
  输出不变。
- [x] object/operand 按首字节分派，去掉十路 `alt`；`number` 先判小数点
  再复用 real/integer。PDF32000 text 再 -6.5%，fundamentals -6.0%，
  输出不变。
- [x] 固定宽度简单字体直接迭代 `bytes.chunks`，不再为每次 show 收集
  `Vec<&[u8]>`；PDF32000 text 再 -0.9%，输出不变。
- [x] 重复 glyph 检测只做一次 `entry` 查找；`Operation.operator` 改为
  `Cow<'static, str>`，标准操作符借用静态字符串。PDF32000 text 再 -4.0%，
  fundamentals -4.6%，输出不变。
- [x] 纯 text/search/translate 跳过 `paint_duplicate` 标记（布局 dump 仍
  完整执行）；PDF32000 text 再 -9.3%，fundamentals -2.3%，输出不变。
- [x] `Object::Name` 改为内联/共享 `PdfName`（≤16 字节内联，长名 Arc），
  `Dictionary` key 也改为 `PdfName`；PDF32000 text RSS 254→228 MB，
  指令数再 -1.6%，输出不变。
- [x] `Object::String` 改为内联/共享 `PdfString`；PDF32000 text 指令数
  再 -2.0%，RSS 228→226 MB，输出不变。
- [x] 页面 content 改为流式解释：`next_into` 复用 operands Vec，不再先
  构建整页 `Vec<Operation>`；form 仍走 eager 路径。PDF32000 text 再 -2.6%，
  fundamentals -7.4%，输出不变。
- [x] operation 前缀注释改为 `%` 首字节快路径，不再每个 operator 跑 nom
  fold；PDF32000 text 再 -0.6%，fundamentals -1.2%，输出不变。
- [x] `round_to_i64` 去掉有限的 2^63/NaN 前置检查，改用饱和加减；PDF32000
  text 再 -4.1%，输出不变（property test 覆盖 NaN/Inf/极值）。
- [x] show 级别缓存 effective size/Tfs/trm 线性部分，每个 glyph 只算
  e/f；PDF32000 text 再 -0.6%，输出不变。
- [x] run 的 glyph 索引 Vec 初始容量改为 8，减少短 run 的多次 realloc；
  PDF32000 text 再 -0.6%，输出不变。
- [x] RC4 KSA 预展开 256 字节重复 key，去掉每轮取模；PDF32000 text 再
  -2.1%，输出不变。
- [x] 解析字典初始容量设为 4：减少 indexmap 前几次 rehash，同时避免
  容量 8 带来的 ~31 MB 峰值内存；PDF32000 text -1.0%，RSS 226→220 MB。
- [x] CLI 输出改为流式：plain text 按页写 BufWriter，line_text 单遍归空
  白；layout/map/json 用 to_writer_pretty。PDF32000 text 再 -1.0%，
  layout dump RSS 39.8→36.8 MB，输出不变。
- [x] run 文本/索引容量按实际 run 长度调整（128 字节文本、64 个 glyph
  索引）；PDF32000 text 再 -0.6%，输出不变。
- [x] text/search/translate 跳过 joined `Line::text`；CLI 复用
  `LayoutPage` 的 glyph/block 容量；axis_orientation 跳过水平/垂直的
  atan2。PDF32000 text 再 -2.1%，输出不变。
- [x] show 内增量推进 trm/text-to-user，不再每 glyph 重建矩阵；
  PDF32000 text 再 -0.4%，输出不变。
- [x] text 模式 run 不再保存 String，改用 glyph range + 128 位 synthetic
  space mask，输出时惰性展开；PDF32000 text 再 -0.4%，RSS -0.9 MB。
- [x] RC4 KSA 四路展开；PDF32000 text 再 -0.24%，输出不变。
- [x] search 复用 LayoutPage，并用 `eq_ignore_ascii_case` 做无分配行匹配；
  `search PDF` 指令数 -0.2%，RSS -0.2 MB，输出不变。
- [x] RC4 线程本地单条 key/state 缓存，同一对象的多个字符串复用 KSA；
  PDF32000 text 再 -0.37%，输出不变。
- [x] `Glyph` 的 text/font 改为页面表 ID（单字符 inline char），自定义
  LayoutPage serde 保持 JSON；Glyph 248→224 B，PDF32000 text -1.7%，
  RSS -0.7 MB，输出不变。
- [x] `Glyph` 拆出 `GlyphPaint` 并行数组（bbox_loose/render_mode）；text 路径
  跳过 loose box 变换与 paint 存储，layout dump 保留完整数据。Glyph
  224→192 B，PDF32000 text 再 -2.2%，输出不变。
- [x] `Glyph` 的 gid/trm 平移并入 `GlyphPaint`，MCID 紧凑编码，核心 trm
  只留 `[a b c d]`；`TextRun` 的 glyph Vec 改为连续 start/len 范围。
  Glyph 192→168 B，TextRun 160→144 B 且每 run 不再分配索引 Vec；
  PDF32000 text -1.0%，输出不变。
- [x] 零 origin_offset / 零 rise 快路径，advance/pen 只乘非零矩阵列；
  PDF32000 text 再 -0.9%，fundamentals -1.4%，输出不变。
- [x] `transform_bbox` 轴对齐（b=c=0）快路径，只变换两个角；
  PDF32000 text 再 -0.3%，输出不变。
- [x] T2 页级 `GlyphStyle` 样式表 + `GlyphCompact`（168→96 B）+ 页级
  advance、MCID/文本标志压缩；`TextRun` 扁平化到 `LayoutPage::runs`，
  消除每行 run Vec 分配。指令数基本持平，输出不变。
- [x] 已试 narrow 原型：GlyphCompact 52 B（i32 几何），但比 i64 版慢约
  0.4%，且无 wide 回退时 fundamentals 出现坐标溢出/阅读顺序变化；已回退。
  后续只在有明确内存压力时再做宽窄双路径。
- [x] `GlyphStyle` 预计算 size_h/size_v/axis，grouping 不再逐 glyph
  做 hypot/归一化；PDF32000 text 再 -1.0%，输出不变。
- [x] `bbox_tight` 移到并行列，`GlyphCompact` 96→64 B（单 cache line）；
  指令数基本持平，输出不变。`style` 只有 4 B，单独压缩无法让 struct 降级。
- [x] line run 排序改 `sort_by`，去掉每行 `sort_by_cached_key` 的临时 Vec；
  小 run 行分配为零，输出不变。
- [x] 已试 per-glyph decode 直接映射缓存：PDF32000 +0.5%，fundamentals
  -1%，简单字体本来只是表查找；已回退。
- [x] 已试 `operation_into` 无操作数操作符快路径：PDF32000 +0.4%，
  已回退；通用 operand 循环已经足够便宜。
- [x] `Line.mcids` 改为页面级 `LayoutPage::mcids` + range，消除每行
  小 Vec；PDF32000 text -0.2%，输出不变。
- [x] `show_code` / `record_glyph_prepared` 内联，消除 hot call 边界和
  `GlyphInput` 构造成本；PDF32000 text -1.0%，输出不变。
- [x] `Dictionary::new()` 共享静态空 map，去掉空字典的 Arc 分配；
  这是对象 arena 的第一步，输出不变。
- [x] `Document.objects` 改为密集 `ObjectStore`（按 object number 索引的
  flat Vec）；PDF32000 text -2.2%，RSS -7 MB，输出不变。
- [x] `Dictionary` 小字典改为 inline `Vec`（≤8 项），大字典仍用 IndexMap；
  PDF32000 text -5.8%，RSS -9.5 MB，输出不变。
- [x] show_code 跳过水平文本的 vertical_width 查询和 style 已持有的 MCID；
  PDF32000 text 再 -0.5%，输出不变。
- [x] 手写 dictionary key scanner，去掉 dictionary fold/name Vec 中间层；
  PDF32000 text -0.9%，fundamentals -1.7%，输出不变。
- [x] `number` 单遍解析整数，避免 dispatch 扫描后 `integer` 再扫一遍；
  PDF32000 text -0.7%，输出不变。
- [x] classic xref table 改手写 subsection/entry 扫描，去掉 fold/pair/
  separated_pair；PDF32000 text -0.9%，输出不变。
- [x] name 对象直接从借用 slice 构造 PdfName，去掉中间 Vec；
  PDF32000 text -1.0%，输出不变。
- [x] 普通 literal string 直接从借用 slice 构造 PdfString，去掉中间 Vec；
  PDF32000 text -1.5%，fundamentals -1.3%，输出不变。
- [x] content operand 循环直接处理 name/string/number，减少两层 dispatch；
  PDF32000 text -0.7%，fundamentals -0.8%，输出不变。
- [x] 手写 content-stream tokenizer（operand/operator/dict/array），BI 与
  异常输入回退 nom；PDF32000 text -1.3%，输出不变。
- [x] 手写 direct object parser（name/string/number/reference/dict/array）；
  PDF32000 text -1.4%，输出不变。nom 剩余 stream/xref-stream/CMap。
- [x] 手写 stream / indirect object header / endstream 边界；
  PDF32000 text -1.1%，输出不变。nom 剩余 object-stream/xref-stream/CMap/header。
- [x] 手写 CMap tokenizer/section parser（codespace/bfchar/bfrange/usecmap）；
  fundamentals ~-1%，输出不变。nom 仅剩 parser/mod.rs。
- [x] 移除 lopdf 的 nom 依赖：剩余 helper 本地化，Cargo.toml/Cargo.lock
  不再包含 nom；全部测试与输出门禁通过。
- [x] `Xref.entries` 改为密集 `XrefStore`；PDF32000 text -3.6%，输出不变。
- [x] 透明组按子 op bbox 分配缓冲区，不再为每个 glyph form 分配整页
  pixmap；三份 fixture 的 PNG 与优化前逐字节一致。
- [x] `tools/bench.sh` 与 `docs/notes/performance-hot-paths.md` 记录基线/复测。
- [x] 加密 PDF 按需加载：`read_shell` 先解析 `/Encrypt`（窗口感知）、
  认证后加载页面树；清理认证前的 range/object 缓存，sparse 普通对象在
  `get_object` 解密，object stream 成员随容器解密。`PDF32000`
  info/text/layout/render 从 222 MB 降到 25–32 MB，输出逐字节一致。
- [x] 加密多页 text 扫描按需版本（2026-12-26）：普通 password 路径按页 lazy；PubSec 目录新增 `LazyDocument::open_file_with_pubsec_key`，engine 临时读文件解锁 file key 后按页 lazy 解密，CLI `text` 不再对 `--pubsec-key`/`--pubsec-pem` 退回 eager（engine 6 tests、CLI pubsec 8 tests 通过）。PubSec 解锁本身仍需一次完整文件字节读取以解析 CMS/Encrypt。
- [x] Form 资源改为 scoped stack（`resource_scopes` push/pop，无进入 form 的整表 clone）；`Dictionary::get_opt`
  无分配查询已接入热路径（`Dictionary::get` 仍为错误路径保留 `DictKey` 分配）。
- [x] ICC 每变换缓存/LUT（2026-12-26）：`torcular-display` `icc_cache`（Gray 精确 256 表、
  Matrix/TRC 线性化与矩阵共享、RGB/CMYK 4096 槽无锁精确 memo、无分配 `eval_into`/`encode_pcs_into`）；
  1M 重复 RGB LUT 415→5.88ms、Matrix/TRC 112→27ms、Gray 73→1.48ms、CMYK 200k 112→17.4ms；
  8bit float 路径保留原实现，照片唯一色仍按 miss 计费。
- [x] 合成空格双机制校准（2026-11-11 发现，2026-11-16 完成 pdfium 侧）：
  `--order pdfium` 不再套用 pdf.js 的 chunk 合并与 fake-space 规则；runs 在
  每个 show operator 处断开，词空格按 `CPDF_TextPage::GenerateSpace`
  的 endpoint width / text-matrix 阈值计算；同一 show 内的负 TJ 调整按
  `CalculateSpaceThreshold` 生成空格。合成 12pt Helvetica 两对象间隙
  0.5–8pt 与 pdfium 逐点一致（1.4–2.0pt 不再误插空格），`[(A) -200 (A)] TJ`
  也与 pdfium 一致。
  布局文本输出仍走 `join_runs_with_spaces` 的 pdf.js chunk 规则；pdf.js
  evaluator 的 tracking-space / flow-space 两条 addFakeSpaces 路径在
  该输出上仍需分别校准（issue3205r、bug1815476、bug1771477）。

## 2026-11-25 item-level text layer

- [x] `TextItem` / `TextItemLine` / `torcular layout items`（schema `torcular.layout-items.v1`），完整 `[a b c d e f]` 矩阵、连续角度、vertical/dir/mcid/eol；工具 `tools/layout-items-diff.py`、`tools/layout-items-corpus.py`。
- [x] Item 分块改为 pdf.js text-chunk 语义：不在 show operator、bidi dir 处切分；RTL chunk 按 UAX#9 输出逻辑序，方向取首个强字符。
- [x] 单一位置规则 `text_line_break` 同时决定 run 切分与 `TextItem::eol`：书写模式变化、轴线转动 >5°、基线法向偏移 >0.5 em；不再用 operator-time EOL flag（identity Tm + 回原位不是换行）。
- [x] 无 `/Length` 的流按唯一 `endstream`+`endobj` 栅栏恢复（见 Parser recovery）。
- [x] Item 语料（页 1，tol 0.05，去加密）：C1 3275/3276 items、3271 matched、4/5 未匹配；C2 9874/9860、9778 matched、96/82 未匹配（原 1177/399）。
- [x] marked-content 边界：解释器在每次 BMC/BDC/EMC 递增 epoch，item 在该处置新块（无 MCID 的 `/OC` BDC 也切分，`octest.pdf` 的 `Hello` / `OC Test` 已分开）。C1 3276/3276 items、3273 matched、3/3 未匹配；C2 9875/9860、9780 matched、95/80 未匹配。
- [x] gap 窗口按 pdf.js 校准（2026-11-25）：`continues_chunk` 改为 points + f64，端口 `NOT_A_SPACE_FACTOR=0.03`、`TRACKING_SPACE_FACTOR=0.102`、`SPACE_IN_FLOW_MAX=0.6`、`NEGATIVE_SPACE_FACTOR=-0.2`、`VERTICAL_SHIFT_RATIO=0.25`；保留 f64 舍入（`0.6*12 == 7.199999999999999`，7.2pt gap 必须 flush）。C2 matched 9780→9810，未匹配 95/80→72/50；新增 3 个窗口测试。
- [x] 逐 glyph 逆投影（2026-11-25）：端口 pdf.js `compareWithLastPosition` / `applyInverseRotation`——按当前 glyph 的矩阵判定 0/90/180/270，其他矩阵（弧形、逐字 shear）投影回书写轴再比较；位置在微点里相减、最后才除 1e6，保住 0.6 em 边界。C2 matched 9810→9816，未匹配 72/50→71/44；`3bigpreview.pdf` 的弧形 `A` 已拆成 6 项。
- [x] 未定义 base-encoding 码不再输出原码（2026-11-25）：已知 base encoding（WinAnsi/Standard/MacRoman）里未定义的码按规范视为无字符（pdfium 同样丢弃、pdf.js 自造回退），`example_055.pdf` 的 0x00-0x1F 网格不再产生控制字符。C2 未匹配 71/44→48/44，items 9887→9864（pdf.js 9860）。
- [x] T2 gate 盲点关闭（2026-11-25）：`text-corpus.py` 现在对“我方 glyphs 为空、pdf.js 有文本”的页面计 **fail**（summary 增加 `lost text: N`，且此类 fail 使退出码为 1），不再当作 `empty-text` skip。
- [x] 该规则立即暴露并修好两页：`bug_601362.pdf`（/Length 比实际长 46 字节、endstream 前是空格）、`form_object_with_text.pdf`（/Length 缺失、`ETendstream` 无分隔符、且真实 endstream/endobj 之后还有一对多余的）。lopdf 的流恢复现在：接受任意空白或无分隔符的 `endstream` 栅栏，并取**第一个**有效栅栏（其后字节属于下一个对象）。C1 前 400 回到 **158 pass**。
- [x] 翻译保真 P0（2026-11-26）：未映射码改为 `DecodedText::Unmapped`，字形保留为“无字符但有 advance”的条目并置 `unicode_map_error`；`example_055` 378→410 glyph（32 个 advance-only），run 的 advance 累加覆盖它们（C2 items 9864→9867，matched 9816→9819，T2 不变）。
- [x] 翻译保真 P1（2026-11-26）：解释器在“空白 glyph 被尺寸闸门丢弃”时置 `pending_space`，下一个可见字形带 `FLAG_SYNTHETIC_SPACE_BEFORE`，`build_runs` 两种分组都插空格；`FRC_33/34/37` 输出 `>> endobj`，C2 matched 9819→9820、only 48/41→47/40。DocIr 的 `SourceGlyph` 本就允许空 text + advance，词宽取 run.advance，无需改动。
- [x] 翻译保真 P2（部分）：`layout-items-corpus.py` 增加 `lost_pages`（参考有 item、我方 0 item）并在非空时退出 1。
- [x] 翻译保真 P2（翻译 QA，2026-12-26 关闭）：`--qa-ink` 已实现有界光栅墨迹 bbox 与 item 盒覆盖率检查（每 item 框外扩 2pt 搜墨迹、容差 1pt、阈值 0.9、`INK_THRESHOLD=8`），并接入 translate QA 报告；`--qa` 同时支持旋转页面掩膜。
- [x] 加密语料口径（2026-11-26）：`tools/full-corpus-gate.sh` 是规范的全量 gate（T2 + item 语料 + 光栅），**不带 `--skip-encrypted`**；CI 里先 `tools/refresh-refs.sh engines/pdfium engines/pdf.js` 再跑它。语料脚本现在把 `no catalog`/`damaged` 归为 skip、pdf.js 载入失败归为 `reference-error` skip，只有真正的引擎失败才退出 1。
- [x] 加密缺口（非渲染；2026-12-25 复核）：对称加密与 Adobe.PubSec（RSA PKCS#1 v1.5、AES-128/256-CBC CMS、V1/V2 legacy RC4、CF `/Length`/`/EncryptMetadata`、PKCS#8/#1 PEM）继续通过；新增直接 PKCS#12/PFX 支持（`from_bundle`/`from_pkcs12`/`with_password`；SHA-1/2 MAC、PKCS#12 PBE 3DES/RC2/RC4、PBES2 PBKDF2+AES/3DES/RC2、PBES1 DES/RC2、各类 bag；`--pubsec-key` 按字节读取，`--pubsec-key-password`/`TORCULAR_PUBSEC_KEY_PASSWORD`），7 个测试 fixture 与 CLI 6 项测试覆盖。FRC 4 个异常 PubSec fixture 的 CMS 使用 3DES-CBC 并还原出 24 字节 key，而 PDF 要求 `/AESV2` 16 字节或 `/V2` 128-bit；无规范推导路径，保持精确拒绝并加回归测试。仍受限（2026-12-26 更新）：已支持加密 PEM 私钥（PKCS#8 PBES2/PBES1/PKCS#12、legacy Proc-Type/DEK-Info）、PFX signed/encryptedData/envelopedData authSafe 与 ECDSA RSA 签名者、CMS OAEP 与 P-256/P-384/P-521 ECDH、P-521 ECMQV、RSA-KEM/KDF2/KDF3、id-alg-CMSRC2wrap、one-pass ECMQV/MQV、KEKRecipientInfo/PasswordRecipientInfo、AES-GCM/CCM 与 AES/3DES/RC2/RC4 内容加密；`--pubsec-recipient-key`/`--pubsec-recipient-key-password`（或 `TORCULAR_PUBSEC_RECIPIENT_KEY_PASSWORD`）与 engine `OpenOptions` 传入外部接收者密钥；content 测试 916（pubsec 46）。仍不支持 P-192/P-224 与非 NIST 曲线、OtherRecipientInfo 及上述之外的 KARI 方案（Camellia-CBC 已支持；其余均有明确诊断）。
- [x] `pixel/direct_content_stream.pdf`（2026-12-02 复核，**不做**）：页面 `/Contents` 是直接流（`<< /Length 47>> stream ... endstream` 内联在页字典里），但 PDF 32000-1 7.3.8 规定 stream 必须是间接对象，pdfium 也已在 commit `41109a4bb`（pdfium:165/2119）明确不再解析这种越界写法，随附的 `_expected.pdf.0.png` 就是**全白**页，用来固定“渲染空白”的行为。实测本机 pdfium-dump 对该页 0 暗像素；torcular 现状同样 1 页、无文本、布局为空，已与 oracle 一致。因此不新增解析支持（曾试过容忍并渲染，反而偏离 oracle，已回退）。
- [x] `font_size_zero.pdf`：字号 0，pdfium 文本页同样提取 0 个 glyph；登记为 known-differences（verdict pdfium）。
- [x] 签名读取面（2026-12-03）：`document_signatures` / `torcular signatures [--json]` 输出签名字段（signed/unsigned）、`/SubFilter`、`/Filter`、`/ByteRange`、覆盖性、`/Name`/`/M`/`/Reason`/`/Location`/`/ContactInfo`、`/Contents` 长度；密码学验签见下。测试 `signed_field_reports_range_and_metadata`、`unsigned_signature_field_is_reported`、`byte_range_must_cover_contiguously`。
- [x] 签名验签（2026-12-03）：detached CMS/PKCS#7 解析（含 BER indefinite + 定长 padding）、/ByteRange digest、RSA PKCS#1 v1.5 与 ECDSA P-256/P-384（SHA-1/256/384/512）；torcular signatures --json 输出真实 verified 与 signer subject/issuer、digest、signedAttrs、certificate_trusted。signed_verified.pdf / issue16553.pdf 通过，篡改 ByteRange 内字节失败；ECDSA 用 openssl 生成的 CMS fixture 单测。
- [x] viewer 签名状态（2026-12-03）：TorcularDocument/PdfLoader 暴露 verify_signatures，worker 在 open/full load 或按需拉取完整字节后回传；viewer sidebar 的 Signatures 段显示 verified/failed/unsupported/unsigned、subject/issuer、reason、时间、SubFilter、覆盖范围。浏览器 e2e：signed_verified 显示绿色 verified；篡改 ByteRange 后显示红色 failed 与 digest 错误。
- [x] 证书信任 provider（2026-12-03）：引擎只做密码学验证，信任由外部 SignatureTrustProvider 决定；默认 NoTrust，内置 FingerprintTrust（signer SHA-256 pin）。Native CLI 用 --trust-sha256，wasm 用 verify_signatures_with_trust，viewer 支持 ?trust-sha256=；两端策略互不绑定。
- [x] 证书链信任（2026-12-03）：ChainTrust 从 CMS 证书集构建 signer→intermediate→root，校验证书签名（RSA/ECDSA）、有效期、intermediate BasicConstraints CA；Native 用 --trust-store PEM，默认 NoTrust，FingerprintTrust 仍可用；测试 root 信任通过、错误 root 拒绝。viewer 仍用浏览器 pin 策略，二者独立。
- [x] 撤销与时间戳（P2，2026-12-25 复核）：OCSP（BasicOCSPResponse 解析/响应者验签/有效期/证书匹配，`with_ocsp`）、RFC3161 文档时间戳验签、signer KeyUsage/EKU、CA name-constraints 已实现并由 `signature.rs`/`ocsp.rs` 测试覆盖；CRL 与 `require_crl` 继续保留。
- [x] item-level viewer/selection（2026-11-27）：`page_text_items` 增加 `line/column/eol/lineText`；worker 改送 items；`text-layer.js` 每 item 一个 span（RTL 右对齐、竖排旋转、按阅读顺序分组、换行保留），`?selftest=1` 输出选择结果；wasm-pack 构建通过。
- [x] RTL 行排序（2026-11-27）：`text_item_lines_from` 按基准方向降序，纯 RTL 行文本为逻辑序；混合竖排/横排仍按 angle bucket 分开；新增 `text_item_lines_order_rtl_items_right_to_left` 测试。
- [x] 跨 item 混合方向 span 重排（2026-12-03）：`TextItemLine` 增加 `spans`，按 bidi 边界切分 item（同一 item 可出现多次），`text` 由字形视觉序经 UAX#9 按行基准方向重排为逻辑序，`levels` 逐字符；`example_018.pdf` p1 y=516.70 由 `' Nicola ﺗﻢ ... Asuni ...'` 修正为 `' ﺗﻢ ﺍﻟﺤﻞ ﺑﻮﺍﺳﻄﺔﺻﺎﻟﺢ ﺍﻟﻤﻄﺮﻓﻲ ﻭ Nicola Asuni .'`，7 个 span 连续覆盖 44 字符；schema v4（span 带 origin/advance）。web `page_text_items` 为每个 item 附有序 `spans`，`text-layer.js` 按 `spanStart` 排序渲染，复制走 `lineText`，选择层已消费。竖排/横排混合行合并（关闭）：按书写模式分行是预期行为（`text_item_lines_keep_mixed_modes_separate`；`5.2.pdf` p1 13 横 + 3 竖独立），无参考要求跨模式合并。双栏行合并（关闭）：EOL-only 规则在 `10228056.pdf` p1 得 110 行，run 行 110、pdf.js 109，最宽 507.7pt 为页眉/页脚/作者行，未发现跨栏合并。默认 text 路径保持 run-based，避免改变 T2 基线。
- [x] 依赖一致性审计（2026-11-27，`docs/notes/dependency-parity.md`）：三方（us/golden/live pdfium）对比 + FreeType A/B；字体替代与 hinting 已不再是残差主体；FreeType 2.14.3 bundled 全面回退，故不 fork freetype-sys；>0.005 的页面全部有归属（参考分歧/已登记缺口），没有可归因到 tiny-skia 内核的残差；CalRGB 图像与平铺步进的复核见 `tools/known-differences.toml`。新增 `tools/raster-live-diff.py`。
- [x] R-AA-2 描边/裁剪解析覆盖率（2026-11-28）：tiny-skia `7df14f8` + torcular `7983735`，829 页 A/B 312 better/65 worse/452 same，example_063 0.004968→0.000473，gate 829/808/21/0；端到端 1.28x（细带纯光栅 2.3x 已记录）。
- [x] XFA-2a 富文本/缺字回退/日期字面量（2026-11-28）：`5c4e495`，strict 13 0.00186538→0.00178900、35 页 0.00552204→0.00544513；Test_PasswordField 0.00375→0.00246、Test_CheckBox 0.00223→0.00194，8 个 DateField locale 全部改善；XFA-2b（表格/flow/条码/多 pageArea）转为 P3 产品 backlog。
- [x] P3-TYPE-1 shaping 测量（2026-11-29）：`abb5005`，rustybuzz 0.20.1 接入 torcular-write `shaping` 模块；`--shaped-measure`（默认关）把 wrap_text/reflow_draw_box/plan_reflow/inline scale 切到 shaped 宽度（skrifa 逐字回退），默认关时 3bigpreview half/full map 输出与 29a526e 逐字节一致（shaped_measure=false）；开启时 full map outside 0、coverage 1.0、strict pass（13/14 draw box 变），长 kern 译文仍会越过 1pt 掩版（313px/6.5e-4）；AV 125.98 vs 133.40、السلام 243.1 vs 355.9；输出 GID/TJ 仍待 T-TYPE-1b2。
- [x] T-TYPE-1b2a Latin 连字 shaped GID（2026-11-30）：2a39531，shape_run/cluster_texts/ligature guard，create_subset_font_with_glyphs + 多 code-unit ToUnicode；fi 单 glyph、text 抽取 fi；To AV/flag-off 字节不变；阿拉伯回退；write 194/content 438/CLI 54，gate 829/808/21/0。
- [x] T-TYPE-1b2 shaped TJ 输出（2026-11-29）：`p3-tj`，`OverlayText::shaped`（默认 false）+ `--shaped-measure` 让 Type0/Identity-H 行输出 `[<gid> adj ...] TJ`，`adj=round(W - shaped*1000/upem)`（正数收紧，残差进位到下一字形）；仅一字一形的 LTR 行，连字/阿拉伯回退 Tj，无 kern 与关闭 flag 时输出与 `1c4af3f` 逐字节一致；30×To AV shaped 10 行、outside 0、strict pass（旧二进制 179px/3.69e-4 fail）；write 137/CLI 50 tests，gate 829/808/21/0。
- [x] XFA-1 M3a（2026-11-28）：`569f7c7`，check/radio mark、combo/listbox、password bullets、数字日期 picture；13 页 0.00189137→0.00186538，35 页 0.00553→0.00552，无回归；password fixture 受脚本门控，以单测验收。
- [x] XFA image 几何/对齐（2026-12-01）：039ffce，共享 image_placement，Fit/Height/Width/None/Actual + h/v align；writer/painter 共用；120x120 in 425x80 各矩形已验证；xfa 115/content 451/write 207/CLI 54，gate 829/808/21/0。
- [x] XFA image provider（2026-12-01）：47ccf6c，CallbackImageProvider + 可选 image-http-reqwest（默认无 reqwest）；href 安全 scheme 检查/10s/16MiB；write 207/208，gate 829/808/21/0。
- [x] XFA form 运行期图片（2026-12-01）：4d684aa，form packet 同名 image 覆盖模板占位；惰性解析、共用 base64/aspect/align；写出 4x4 蓝图替换 2x2 红图；xfa 119/content 453/write 208/CLI 54，gate 829/808/20/1/0。
- [x] XFA 图片 /XFAImages 命名图像（2026-12-02）：XfaForm 解析 PDF `/Names /XFAImages`（Names 数组 + Kids 递归，深度 8，上限 64 项/单流 32MiB/总 64MiB），href/usehref 非 http/ftp 时先查名称树（XFA_LoadImageData，cxfa_node.cpp:492-509）；命中转为 Inline 并嗅探 JPEG/PNG，未命中保留 Href 交给 provider；xfa 132/content 492/write 215(1 ignored)/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0；BMP/GIF/TIFF 命名图像记为 Unknown 并跳过。
- [x] XFA-2d EAN/UPC 补零与校验位（2026-12-02）：按 CBC_EANCode::Preprocess（cbc_eancode.cpp:47-72），非空全数字输入 ≤12/7/11 位左补 0 并追加 EANCalcChecksum，超过 family 长度则截前 13/8/12 位且不验证校验位；空/非数字仍整体拒绝；标签显示处理后的数字（123→0000000001236、123456789012→1234567890128）；xfa 129/content 492/write 215(1 ignored)/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0。
- [x] XFA-2d Codabar（2026-12-02）：xfa-codabar，`xfa_codabar` 7 元素/字符（宽窄比 2/3），默认 A/B 分隔符、startChar/endChar（T/N/*/E 别名）与 wideNarrowRatio；`123`、`-$./:+`、N/* 别名与 BC_OnedCodaBarWriter_unittest 模块串一致；空值按 CBC_Codabar::Encode 拒绝；xfa 122/content 481/write 211(1 ignored)/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0。
- [x] XFA-2d EAN/UPC（2026-12-02）：xfa-ean-family，`xfa_ean` 覆盖 EAN-13（95 模块，首位定 L/G 奇偶）、EAN-8（67 模块）、UPC-A（95 模块，隐式前导 0 全 L）；6 个 pdfium unittest 模块串逐字节一致，`check_digit` 复刻 EANCalcChecksum（7/11/12 位），只校验位数不校验校验位；1D 几何支持左右不对称静区，按 ISO 15420 取 11/7（pdfium 7/7）；xfa 121/content 472/write 210(1 ignored)/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0。
- [x] XFA-2d Code 39（2026-12-02）：xfa-code39，`xfa_code39` 按 pdfium 表与“反序写再整体反转”算法，`PDFIUM`/`123` 在 ratio 2/3 下与 BC_OnedCode39Writer_unittest 模块串逐字节一致；XFA 类型 `code3Of9`、wideNarrowRatio 2/3 默认 3、80 字符上限、无校验字符；painter 复用 Code128 的 OnedSymbol 几何；xfa 121/content 460/write 209(1 ignored)/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0；语料无 Code 39 页。
- [x] XFA-2d Code 49（2026-12-02）：`xfa_code49` 按 libzint `zint_code49`（BSD-3-Clause）移植：Table 7 ASCII 映射、≥5 位数字 numeric compaction、7 codeword/行、行校验 + 最后行 X/Y/Z 校验、70 模块/行（10 start + 4×16 + 1111 stop），行高填满字段、10X quiet zone、无 HRT；表与算法在 `xfa_code49_tables.rs` 保留完整 BSD 声明；测试 pin "A" 两行/grid/行校验、"12345" compaction、非法/超长、layout/painter；xfa 140/content 531 feature（513 默认）/write 215(1 ignored)/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0。\n- [x] XFA-2d extended Code 39（2026-12-02）：`code3Of9extended` 按 ZXing Code39Writer 的 ASCII→shift 对（NUL `%U`、@ `%V`、` ` `%W`、`$`/`%`/`/`/`+`+字母）转换，再走原 Code39 序列化与 mod-43 校验（80 字符限制作用于转换后字符串）；标签保留原值；测试 pin `abc`->`+A+B+C`、NUL/@/~、checksum 等价、非 ASCII、layout 与 painter；xfa 139/content 527 feature（509 默认）/write 215(1 ignored)/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0。\n- [x] XFA-2d Code 11（2026-12-02）：`xfa_code11` 五元素（宽 2 窄 1）、`*` start/stop、字符间窄分隔；C 校验权重 1..10、K 在数据 >10 位时追加（权重 1..9），余数 10 编成 `-`；标签显示原值；测试 pin "123"->"123-" 宽度 46、12 位->"123456789012-8"、非法字符/超长、layout 与 painter；xfa 138/content 525 feature（507 默认）/write 215(1 ignored)/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0。\n- [x] XFA-2d Code 128A（2026-12-02）：`encode_a` 覆盖 ASCII 0..95（控制符映射 64..95，可打印映射 0..63），start 103、mod-103 校验、stop；含控制符时不画标签（文本路径无法绘制控制符），符号完整；测试 pin "AB"=[103,33,34,101,106]、"\\tA"=[103,73,33,36,106] 与 layout 标签；xfa 137/content 521 feature（503 默认）/write 215(1 ignored)/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0。\n- [x] XFA-2d Code 93（2026-12-02）：`xfa_code93` 按 AIM BC5-1995 九模块字符表、`*` start/stop + termination bar、C/K 两个 mod-47 校验符（权重 20/15），扩展 ASCII 用 $/%///+ shift；表与算法对齐 ZXing Code93Reader/Writer（Apache-2.0）；测试 pin "A" 的 A/U 校验、46 模块宽度、`a`->`dA`、非 ASCII/超长拒绝、layout 标签与 painter 输出；xfa 136/content 519 feature（501 默认）/write 215(1 ignored)/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0。\n- [x] XFA-2d Interleaved 2 of 5（2026-12-02）：`xfa_itf` 按 ANSI/AIM BC2-1995，数字成对交织 5 bar/5 space、每字符恰两宽；start 4 窄、stop 宽-窄-窄，奇数位左补 0，wideNarrowRatio 2/3，quiet zone 10X；标签显示补零后的数字；xfa 135/content 515 feature（497 默认）/write 215(1 ignored)/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0。
- [x] XFA BMP/GIF/TIFF（2026-12-02）：vendor image 0.25.10（fork 掉 moxcms）/gif 0.14.2/tiff 0.11.3（补回 RGBPalette），新增 image-bmp/image-gif/image-tiff 三个默认关闭 feature（CLI 汇总为 image-formats 并同时转发 writer）；painter/writer 共用 `xfa_image_decode`，输出 8-bit RGB/Gray + DeviceGray /SMask，16-bit 取高字节、1-bit 灰度扩 0/255、palette 1/2/4/8/16-bit 经 ColorMap 展开，BMP ppm 与 TIFF Resolution/ResolutionUnit 提供 dpi；writer 复用 painter 解码结果写 FlateDecode XObject；补齐 gray 2/4-bit、CMYK/CMYKA（按 libtiff 向下取整、忽略 alpha 通道）、YCbCr（`TIFFYCbCrToRGBInit` 定点表，与 libtiff 逐像素一致；4:2:0/4:2:2 的 strip/tile（含 LZW/PackBits/Deflate）按 MCU 展开、色度复制）、CIELab 8/16（`TIFFCIELabToRGBInit` + WhitePoint，含 RATIONAL 标签读取）与 ICCLab 8/16（PCS 128/32768 偏移；pdfium 的 libtiff RGBA 不支持，此处按 Technote 4 主动补齐）、ITULAB 8/12（Decode 433，RFC 2301/T.42 默认值；12-bit 自行解包并支持 FillOrder）和 JPEG-in-TIFF（tiff 的 jpeg feature -> zune-jpeg）；content 531/write 218 feature 测试（含 inline BMP、GIF+SMask、palette TIFF、CMYKA、YCbCr、CIELab、JPEG TIFF），CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0；TIFF planar/predicted 子采样 YCbCr、TransparencyMask 与 >1GiB（wasm 256MiB）光栅按 warning skip；多页 TIFF 与动画 GIF 取第一帧（与 pdfium frame 0 一致）。
- [x] XFA PNG 归一化（2026-12-02）：xfa-png-indexed，painter/writer 改用 `normalize_to_color8`（EXPAND|STRIP_16），indexed 经 PLTE 展开为 RGB、tRNS 变 alpha、1/2/4-bit 灰度与 16-bit 取高字节；新增 `png_dpi` 读 pHYs（px/m, unit 1），`aspect="actual"` 4px@3937px/m=2.88pt；xfa 120/content 453 默认 455 feature/write 208 默认 214 feature/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0。
- [x] XFA PNG writer 验收（2026-12-01）：ba1482b，image-png 下 4x4 RGB PNG -> FlateDecode XFI0，48 字节解压一致；feature 关 warn skip；alpha/indexed skip；write 197/198，gate 829/808/21/0。
- [x] XFA PNG alpha / SMask（2026-12-02）：xfa-png-alpha，image-png 下 RGBA/GrayAlpha 拆成 RGB/Gray 基图 + 8bpc DeviceGray Flate /SMask（全不透明省略 mask，indexed 仍 skip）；painter 把 alpha 作为 Gray ImageData smask，2x2 alpha 0/128/255 像素断言通过；CLI 转发 image-png 且默认关；write 207 默认 / 211 feature、content 452、CLI 54，13/35 exit 0，gate 829/808/21/0 两种 feature 不变。
- [x] XFA image writer C+（2026-12-01）：f486d6e，template 内联 base64 JPEG + Fit，DCTDecode Image XObject XFI0；120x120/6167B，80x80 at (18,18)；PNG 由 image-png feature 门控，网络/图片源走 ImageProvider trait；xfa 105/content 449/write 196/CLI 54，gate 829/808/21/0；PNG alpha/href/form runtime/painter 仍 backlog。
- [x] XFA-2d DataMatrix（2026-11-30）：`f380001`，vendor datamatrix 0.3.3 @af18953（Apache/MIT），10×10/14×14/18×18，hello world 可编码，TCPDF example_050 18×18 bit-identical round-trip；content 431/xfa 60/CLI 53，gate 829/808/21/0。
- [x] XFA-2d Code 39 checksum / printCheckDigit（2026-12-02）：XFA checksum="auto" 启用 calc_checksum_（cxfa_ffbarcode.cpp:196），Code 39 强制 print_checksum_（:252），mod-43 校验字符同时进入条码与标签；`xfa_code39::check_character` 按 CalcCheckSum（BC_OnedCode39Writer.cpp:63-84）大写、去首尾 *、内部 * 不计和、43 字符表；`encode_with_options` 追加校验字符（ratio 3 时 +16 模块），`123`→`1236`、`ABC123`→`$`、`PDFIUM`→`.`；布局侧小表复刻并追加到标签，`printCheckDigit="false"` 不隐藏（XFA 强制 true）；xfa 128/content 490/write 214(1 ignored)/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0。
- [x] XFA-2d 条码人眼可读文本（2026-12-02）：textLocation 默认 below，支持 above/aboveEmbedded/belowEmbedded/none（大小写不敏感，未知值按 below）；仅 1D；白条高 font_size+1、下侧 baseline=widget.bottom+1、上侧=top-font_size、水平居中（embedded 白条宽=文本宽）；文本按编码器规则（Code128C 奇数补 0、Code39 去首尾 * 保留大小写、含空格或无效值不显示）；painter/writer 对 role=barcode 直接采用 run.baseline，writer 复用 emit_text 与字体子集；xfa 127/content 486/write 213(1 ignored)/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0。
- [x] XFA-2d Code 128 Code Set C（2026-12-02）：xfa-code128c，`xfa_code128::encode_c` 按两位十进制数编码（Start C 105 + mod 103 校验 + 13 模块 Stop），奇数位补 0（cbc_code128.cpp:40-43），非数字按规范拒绝而不是像 `Encode128C` 抄原始字符码；`123456`=[105,12,34,56,44,106]、68 模块；XFA 类型 `code128C`；xfa 123/content 486/write 212(1 ignored)/CLI 54，13 页 strict exit 0（35 页 0.00524692），gate 829/808/20/1/0。
- [x] XFA-2d Code 128（2026-12-01）：`3f8b827`，Code Set B（Start B 104/数据/mod 103 校验/13 模块 Stop），`123456`=[104,17..22,16,106]、101 模块、54 黑模块；10 模块 quiet zone、整模块居中、条高填满字段、80 字符上限；空/非 ASCII/超长/过窄/过矮只 warn；content 451/xfa 102/write 195(1 ignored)/CLI 54，strict 13 0.00161651、35 页 0.00524692、gate 829/808/21/0；语料无 Code 128 页。
- [x] XFA-2d QR 条码（2026-11-29）：`40caab9`，qrcodegen 1.8.0，QR 21x21/218 黑模块；barcode_test MAE 0.01398755→0.01397518，35 页 0.00537592，gate 829/808/21/0。PDF417 补丁（2026-11-30，pdf417-adapt）：vendor/pdf417 + 安全 wrapper，7 列×11 行/188×33 模块，barcode_test 0.01397518→0.01346559，35 页 0.00536136，gate 829/808/21/0。
- [x] XFA-2f fixed-h 换行 flag（2026-11-30）：`b8c38bd`，--xfa-wrap-fixed；静态 h 文本按宽换行、越过框底丢弃、兄弟不变；默认字节不变；Date_FormCale +0.00031 故保持 opt-in；xfa 74/content 432/write 151/CLI 53，gate 829/808/21/0。
- [x] XFA-2f Myriad/Minion 字面映射 + 换行默认开（2026-11-30）：Myriad/Minion→Liberation Serif（Times 度量；fgas_fontutils.cpp POSIX 表末位 FreeSerif），strict 13 0.00178900→0.00161651、35 页 0.00536136→0.00524692、Date_FormCale 0.00188083→0.00184782；首行永不丢弃（修 Test_RadioButton）故 wrap_fixed 默认 true、--xfa-no-wrap-fixed 退出；xfa 94/content 437/write 174/CLI 53，gate 829/808/21/0；write 字节有变（内嵌 face）。
- [x] XFA fixed-h 水平裁切（2026-12-01）：`2a44a0c`，仅显式 h 的静态文本叶子且越过框底（>0.2em 容差）的行设 `XfaTextRun.clip`；painter（q/W/n…Q）与 `write --xfa-pages` 共用 `xfa_marks::text_clip_ops`，逐行裁切、tab 段共用行框；auto-height/无溢出逐字节一致（35 篇 write+render 与 9f010a6 全同）；合成 100pt 框/36×W 不可断 token，painter/writer 墨迹 bbox 同为 (38,39)-(138,48)，框外 0 墨迹；strict 13 基线无回归、35 页 0.00524692、gate 829/808/21/0；xfa 100/content 437/write 182(1 ignored)/CLI 53+4。
- [x] XFA-2e repeat 单实例内部跨页（2026-11-30）：`40561c0`，实例按直接子项边界拆分，2 实例×5×30pt/100pt → 4 页 3+3+3+1；table 子项原子；显式 y 不拆；35 篇 write 字节不变；xfa 97/content 435/write 174/CLI 53，gate 829/808/21/0。
- [x] XFA-2e repeat 实例跨页（2026-11-30）：`a8ef1ec`，body 顶层 repeated subform 按实例分页，3×40pt/100pt → 2 页 2+1；单实例超高独占页；35 篇 --xfa-pages 字节一致；xfa 78/content 432/write 160/CLI 53，gate 829/808/21/0；嵌套 repeat/实例内拆分仍 backlog。
- [x] XFA-2e 表格跨页（2026-11-30）：`9494131`，静态 table 按行边界分片，10×20pt → 5+5 两页；单 row 超高独占页；列宽跨片保持一致；xfa 71/content 432/write 151/CLI 53，gate 829/808/21/0；repeat/nested/header repeat 仍 backlog。
- [x] XFA-2f tab stops（2026-11-30）：`e2ba14a`，\t 跳默认 36pt / 显式 tabStops/tabDefault；painter/writer 同几何；A\tB=36、双 tab=72；无 tab 字节不变；xfa 85/content 433/write 173/CLI 53，gate 829/808/21/0。
- [x] XFA-2f tab stops 对齐（2026-11-30）：`30c9dae`，tabStops 支持 left/right/center/decimal（l/r/c/d 及 36ptl 后缀）；right=stop−宽、center=stop−宽/2、decimal 小数点在 stop、无小数点按 right，超宽夹在当前笔位；painter/writer 与 layout 差 <0.5pt；无 tab/默认 tab 字节不变（35 篇 --xfa-pages 全同）；xfa 93/content 434/write 174/CLI 53，strict 13/35 与 gate 829/808/21/0 不变；implicit stop 不携带对齐、仅 ASCII '.' 仍 backlog。
- [x] XFA-2f 多列 body flow（2026-11-30）：`54412b3`，columnCount/columnWidths/columnGaps，先填满列再换列、列满换页；2 列 5+5、3 列 15+3；单列不变；xfa 68/content 432/write 151/CLI 53，gate 829/808/21/0；列内不拆 item/fixed-h 仍 backlog。
- [x] XFA-2f 两端对齐（2026-11-30）：`e8ba0cb`，XfaTextRun.word_spacing，非末行按空格拉伸，painter 切片推进、writer TJ；200pt 首行 span 200.0；xfa 65/content 432/write 151/CLI 53，gate 829/808/21/0；多列/fixed-h 仍 backlog。
- [x] XFA-2e 切片5 writer barcode/UI（2026-11-30）：`3437fa5`，xfa_marks 共享 QR/PDF417/checkMark/combo/round；writer fixture 1297 ops，DisplayList bbox/raster 与 painter 全等；content 416/write 150/CLI 53；image 仍 backlog。
- [x] XFA-2e 切片4 body 续排（2026-11-30）：`b62dd3e`，layout_pages 按 body 顶层 item 边界分页，模板页不足复用 rest/any/last；合成 10×20pt → 2 页 5+5，PagePosition 仍 5 页；write 输出可抽取；13/35/gate 不回归；table/row body 仍 p1。
- [x] XFA-2e 切片3 多页 PDF writer（2026-11-30）：`7e9197b`，write --xfa-pages 输出 5 页真实 PDF（text 可抽取、字体子集、border 复用 painter）；page 1 body+furniture，2..N pageArea；默认 write 字节不变；MAE 0.005555/0.003956×3/0.013986；gate 829/808/21/0；body 分页/barcode/image 仍 backlog。
- [x] XFA-2e 切片2 虚拟多页渲染（2026-11-30）：`b0a75e3`，render N=1..5 借用占位页，p2..p5 画 pageArea furniture；page1 逐字节不变；5 页 ink 3041/2244/2244/2244/6732，35 页 0.00536136，gate 829；PDF 页树/body 分页仍 backlog。
- [x] XFA-2e 切片1 pageArea 选择/多页布局（2026-11-30）：`e84eeaa`，page_count 由 breakBefore targetType=pageArea 推导（PagePosition 5 页）；first/only/last/rest/any 按 pdfium SimplexDuplex 顺序选择（中间页先出现的 any 先于 rest 胜出）；layout dump/text 的 --page N 映射到 XFA 页；pageArea 自身的 draw/field 子节点进入 layout/text（render 暂不绘制，页 1 像素不变）；PagePosition 1..5 = First/Any/Any/Any/Last；xfa 53/content 403/CLI 50，strict 13 不回归，35 页 0.00537592 不变，gate 829/808/21/0；多页 PDF 输出仍 backlog。
- [x] XFA-2c2 多行换行（2026-11-29）：`ed2bd3f`，自动高叶子按宽度换行、para lineHeight、叶高按行数；fixture 3 行 + After，短文本逐字节不变；strict/35/bug/gate 不回归；fixed-h/justification/分页仍 backlog。
- [x] XFA-2c 单行 flow/auto-height（2026-11-29）：`84df147`，无 h 叶子/容器按内容高推进，3 个 draw 20pt 堆叠；strict 13/35/bug 不回归，gate 829/808/21/0；多行换行/分页仍 backlog。
- [x] XFA-2b 重复子表单（2026-11-29）：`0dd1e7d`，occur 固定高重复 + dataset_tree 保序实例；fixture A/B/C；13 页/35 页/bug_434 不变，gate 829/808/21/0；flow/分页仍 backlog。
- [x] XFA-2c 单行 flow/auto-height（2026-11-29）：`84df147`，无 h 叶子按 font.size*1.2+上下 inset 计高、tb 子节点按实际内容高推进、无 h 容器不再吃满 area；显式 h/y 行为不变；fixture A/B/C 基线间距 20pt；13 页 0.00178900→0.00178823、35 页 0.00537627→0.00537576，gate 829/808/21/0；多行换行/分页仍 backlog。
- [x] XFA-2a 静态表格（2026-11-29）：`6fb3bdb`，layout table/row、列宽/行高/cell 排布；fixture 文本齐全；bug_434 0.07247→0.070065，35 页 0.00544513→0.00537627，gate 829/808/21/0；repeat/flow/分页/colspan 仍 backlog。
- [x] TRICKY-1 构造 fixture（2026-11-29）：`crates/torcular-cli/tests/fixtures/tricky.pdf` 双页同字形、页 1 family `cpop Test`、页 2 `Liberation Sans`；`tests/tricky.rs` 断言两页渲染不同（478 px），证明 TRICKY 走 FreeType hinted outline。
- [x] Tagged PDF slice 1（2026-11-30）：`ffa7550`，mono surgical 保留 /StructParents+MCID，译文 BDC/EMC 打标；dual→mono 删悬空结构树；text --order structure 读到 4 行译文；789 单测通过，gate 829/808/21/0。
- [x] P3-ANN-4 inline /Annots（2026-11-30）：`0afb52b`，AnnotationTarget::Inline，原位替换 /Annots[index]；FreeText/Text/markup/widget/choice 均支持；混合数组、id=annots[i]；write 181/content 435/CLI 53，gate 829/808/21/0。
- [x] P3-ANN-3b 选项级 /Opt（2026-11-30）：`4ea8731`，所有 /Opt 行按 display/export 匹配；未选中项也改 display，未命中字节不动；listbox 多行/共享 shadow；write 172/content 432/CLI 53，gate 829/808/21/0。
- [x] P3-ANN-3a choice /Opt display（2026-11-30）：`79034ec`，选中项 display 重写，string->[source,translation]，pair 只改 display，共享 /Opt 按字段 shadow；combo/listbox AP 显示译文；write 166/content 432/CLI 53，gate 829/808/21/0；仅选中项、/V 仍译文。
- [x] P3-ANN-3 choice/listbox/button（2026-11-30）：`6a128b4`，/FT /Ch 的 /Opt//V//I + AP 重建；/FT /Btn 的 /V+/AS；combo 788px、listbox 1645px、check 3845px 全在 widget 内；write 160/content 432/CLI 53，gate 829/808/21/0。
- [x] P3-FONT-1a2 文本字段 CJK AP（2026-11-28）：`04886d1`，--font 覆盖 /DA 时复用 /FAnn 嵌入，/V 日本 + AP GID；widget Rect 外 0px；write 127/CLI 42 tests；仅注释编辑也可写出。
- [x] P3-FONT-1a1 FreeText CJK AP（2026-11-28）：`9a42d1f`，--font 子集嵌入 /FAnn（Identity-H/ToUnicode），你好世界 Rect 外 0px；write 126/CLI 42 tests；文本字段 CJK 仍待 FONT-1a2。
- [x] P3-QA-1 旋转页 QA（2026-11-28）：`04eb953`+`0c09999`，Viewport 映射支持 0/90/180/270；example_060 旋转页 strict pass、outside 0；未旋转数字不变；CLI 42 tests。
- [x] P3-ANN-2 文本字段 /V 写回（2026-11-28）：`dd118b9`，继承 /FT//V//DA//Rect，/V + /AP 重建，font_coverage 跳过不改 V；text_field Rect 外 0px；write 120/CLI 39 tests。
- [x] P3-ANN-1 注释文本写回（2026-11-28）：`e9189e5`，FreeText `/Contents`+AP 重建、Text/Highlight 只改 Contents；FreeText Rect 外 diff 0、内 892px；无注释输出逐字节不变；write 115/CLI 36 tests。
- [x] P3 产品 backlog（2026-11-28）：`docs/notes/p3-gaps.md`；P3-ANN-1 注释写回已派发，P3-ANN-2/XFA/ shaping/CJK 留在表内。
- [x] T-TYPE-1b 断行/扩框/竖排（2026-11-28）：`b368cda`，CJK 禁则/数字单位不拆、growth-before-shrink、RTL/竖排 unsupported 保留原文；full map 54 行、8 shrink、outside 0、coverage 1.0，CLI 34 tests。
- [x] T-MAP-1 映射 v2（2026-11-28）：`311b70d`，v1 逐字节不变；v2 按 page+bbox(0.5)+source 匹配，重复 source 不同位置独立，unmatched 报告；CLI 26 tests。
- [x] T-TYPE-1a reflow 几何（2026-11-28）：`4834b0e`，源行自身 baseline/center 放置 + clamp，coverage<0.9 13→0、负 y 9→0，full map outside 0、mean IoU 0.5825，CLI 18 tests；窄列超宽词按字符断开使行数 196→206。
- [x] T-REGION-1 区域化与选择性 strip（2026-11-28）：`003cd26`，`page_regions` 共享给 `layout regions`/translate，surgical 只删被翻译的行；半量 map 保留 132 条未翻译行、0 丢失，1pt 蒙版外仅 20/81k AA 像素。
- [x] T-WB-1/T-WB-2 无损写回（2026-11-28）：`strip_text_in_place` + `translate --surgical`，3bigpreview/3_interpolate/10228056 的 mask-out diff 全 0，页面 id/Annots 保留；默认非 reflow 路径改用 `line_text`，不再空匹配。
- [x] 翻译写回登记（2026-11-28）：`docs/notes/translate-gaps.md`；T-WB-1 非破坏性 mono 写回已派发，T-REGION-1/T-QA-1 待 T-WB-1，T-TYPE-1/T-MAP-1 为 P2。
- [x] 渲染缺口登记（2026-11-28）：`docs/notes/render-gaps.md` 汇总剩余任务与验收（R-AA-2 描边/裁剪解析覆盖率、XFA-1 M3a、XFA-2 结构、FORM-1、TRICKY-1、CJK-1），作为后续派发依据；P0/P1 无未登记项。
- [x] 块级归因（2026-11-27）：`raster-live-diff.py` 默认按 32 px 网格输出每页最差块、全语料最差块和 `peak` 排名；`--blocks 0` 退回纯页面级报告。
- [x] 块类型归因（2026-11-27）：`torcular render --type-map` 输出 text/image/vector/tiling/shading 五类内容图（按 shading < vector < tiling < image < text 优先级绘制 bbox，跳过页面级底色）；`raster-live-diff.py --types` 只看差异像素投票，块行输出 `kind=`。全量 829 页 2m16s。
- [x] OCG 可见性（2026-11-27）：`octest.pdf` 的 "Design" 文本在渲染中缺失，根因是 OCG `/Intent [/Design]` 未处理——pdfium 的 `HasIntent(.., "View", "View")` 对非 View/All 的 Intent 返回 false，`LoadOCGState` 随即返回可见（`cpdf_occontext.cpp:139-142`）；我们按 BaseState OFF 把它隐藏了。已按 pdfium 规则改为非 View/All Intent 的 OCG 强制可见，加测试 `ocg_with_design_intent_is_visible_under_base_state_off`；`octest` us-live 0.00086→0.00000。
- [x] 区域化（2026-11-27）：`torcular layout regions` 输出 `torcular.layout-regions.v1`——text_lines（item 层字形 bbox）+ image/vector/tiling/shading 合并区域 + 每行的 `overlaps`（ratio/page_ratio/background）；文档 `docs/notes/layout-regions.md`。
- [x] 翻译层消费 `layout regions`（2026-12-26 关闭）：T-REGION-1 已用同一 `page_regions` 生成 text_lines/保留区并支持区域化 surgical strip；over-graphic 非背景行以 anchored `mode:"over_graphic"` 输出、不画白底、不参与普通重排。
- [x] 路径 paint-time CTM（2026-11-27）：`bug_cm_rotate.pdf` 的第一条路径在构造后 `cm` 再 `S`，pdfium/MuPDF/Ghostscript/pdf.js 都会旋转，我们按构造时 CTM 固定。改为在 emit 时用 `current ∘ begin⁻¹` 重映射（W/裁剪同步），us-live 0.00073→0.00018；测试 `a_path_built_before_a_cm_is_stroked_with_the_paint_time_ctm`。
- [x] OCG `/Usage /View /ViewState`（2026-11-27）：按 pdfium `LoadOCGState` 的顺序，ViewState 覆盖 BaseState/ON/OFF；测试 `ocg_usage_view_state_overrides_the_configuration`。
- [x] 无 `/AP` 的 `/Text` 注释默认图标（2026-11-27）：按 pdfium `GenerateTextAP`（cpdf_generateap.cpp:1234-1251）在 /Rect 左下生成 20x20 便签（黄底、1 pt 黑框、4 pt 尾巴、三条内线），并把放置/裁剪矩形扩到 20x20；测试 `text_annotation_without_ap_generates_the_note_icon`；`annotation_text` us-live 0.00039→0.00001。
- [x] OCG `/AS` usage-application dictionary（2026-11-27）：同时解析 legacy 成对形式与 pdfium 的读法（`/Event` + `/OCGs` + `/View << /ViewState >>`）；缺少 `/View` 时保持配置状态（octest 的 AS 条目没有 `/View`，初版错误地默认 ON 导致 0.012 回归，已修正）；测试 `ocg_as_view_state_overrides_base_state`。
- [x] 注释可见性模式（2026-11-27）：`AnnotationVisibility::{Screen,Print,All}` + `render/layout regions --annotations screen|print|all`；默认 Screen（规范），Print 显示 NoView、All 复现 pdfium/pdf.js 位图行为；测试 `annotation_visibility_modes_control_invisible_and_noview`。
- [x] Widget 主题边框（2026-11-27）：无 `/MK /BC` 且无 `/BS` 的控件默认 1 pt 0.749 灰边框，未勾选框/空字段可见；pdfium 是 bevel（上浅下深），我们为实色，`check_box_no_color` 0.00028→0.00025。
- [x] Widget 主题 bevel（2026-11-29）：无 `/MK /BC` 的控件边框由 1 pt 实色 0.749 改为 pdfium `DrawBorder` 的 bevel——1 pt 跨控件边，上/左半带 242、下/右半带与外圈 174；显式 `/MK /BC` 仍走实色，非 Solid `/BS` 仍走 `emit_free_text_border`。`check_box_no_color` us-live 0.00025→0.00012、golden 0.00135→0.00128，raster gate 829/808/21/0 不变；测试 `widget_theme_frame_is_a_bevel_without_a_border_colour`、`widget_explicit_border_colour_keeps_the_solid_frame`。
- [x] XFA 静态布局/渲染（2026-12-03 关闭）：XFA 布局/painter/writer 已覆盖多 pageArea、重复实例分页、表格、条码、图像（JPEG/PNG/BMP/GIF/TIFF）、字体继承与 M3a 控件；13 页 strict 0.001789，35 页均值 0.00524692。动态 XFA/FormCalc 脚本仍不执行（独立项，不再是静态渲染缺口）。nt `xfa-spike` 在隔离 worktree 调查可行性与最小切片（P3）。
- [x] TRICKY 字体的 hinted outline（2026-11-28）：`face_is_tricky` + 仅对 `FT_FACE_FLAG_TRICKY` 的 glyf 走 `glyph_outline_events(.., true)`；CLI 默认启用 `freetype-hinting`，`TORCULAR_HINTING=1` 仍可全量 A/B，CFF 替代分支改由该 env 控制。测试用 family 改名 `cpop Test` 的 Liberation（TRICKY 为真）与普通 Liberation（hinting 改变轮廓）；系统字体 653 个扫描 0 个 TRICKY，gate 829/808/21/0 不变。
- [x] 注释 Off 状态（2026-11-27）：块级归因首轮跑出 `check_box_no_color.pdf` 页面 MAE 仅 0.00295 但单块 0.746——`/AS /Off` 且 `/N` 只有 `/Yes` 时借用了 Yes 外观，画出了未勾选框里的勾。已改为“命名状态在 /N 中缺失就不画”，加回归测试 `widget_off_state_does_not_borrow_the_yes_appearance`；us-live 0.00295→0.00028。
- [x] tiny-skia 分支 torcular-aa（2026-12-03 关闭）：当前没有可归因的渲染残差；`3_interpolate_image` 是 CalRGB 样本策略（规范/pdf.js 而非 pdfium），`3bigpreview` 是 pdfium 平铺步进缺陷 + 替代字体，`1m_diff_lsjdf` 是损坏文件恢复分歧，均已登记 known-differences；`scan::exact_aa` A/B 判定不可启用，分支不推进。
- [x] 远距离空格 / viewer item 层（2026-12-03 关闭）：解释器把退化矩阵的空格记为下一 glyph 的 synthetic_space_before，新 run 也会补空格（测试 `synthetic_space_survives_a_run_split`），FRC_33/34/37 输出保留词分隔；web `text-layer.js`/`buildTextLayer`/`pageText` 已消费 item 层，`page_text_items` 提供 item/line/column/eol。CLI 默认 text 仍走 run-based 以保持 T2 基线，这是接口保留的选择，不再是缺口。
- [x] Wave 9（2026-12-26）：PubSec KEK/PWRI（AES wrap/wrap-pad/CMS3DES/CMSRC2、PBKDF2 SHA-1/224/256/384/512、RFC 3211 PWRI-KEK，engine/CLI 凭据与 OpenSSL 夹具）；XFA host timezone + 本地化 Date/Time + bounded foreach/return/exit；AcroForm JS 文档/页词/OCG/app/字段/widget API 扩展与 `/F` 注释标志写回；TeX 公式工具 kpathsea paranoid 模式加固。验证 content 910、engine 7、xfa 180、js 25/56 qjs、write 319(1 ignored)、web 90/100、CLI pubsec 11，perf-lint 0、sdk OK、tsc OK、wasm 16MiB 重建。
- [x] XFA FormCalc 用户函数（2026-12-26）：`func name(params) do ... endfunc` 定义、参数局部作用域、`return` 值、递归深度/步数/参数上限与字段写回；`formcalc` 20 单测，xfa 181。
- [x] AcroForm 每 widget 注释标志（2026-12-26）：`FormWidget.annotation_flags`、`WidgetMutation.annotation_flags`、JS `widget.display/hidden/print` 独立于字段级 `/F`、writer 逐 widget 写回、SDK `WidgetInfo.annotationFlags`；content 910、js 57 qjs、write 320（1 ignored）、web 100（`xfa,js-qjs`）、tsc OK、perf-lint 0。
- [x] XFA FormCalc 函数提升（2026-12-26）：顶层 `func` 预注册，支持定义前调用与互递归；xfa 181、perf-lint 0。
- [x] AcroForm sub-8-bit PNG 图标（2026-12-26）：`decode_png` 支持 1/2/4-bit 灰度与索引（含 tRNS 透明与行尾填充、灰度按位深缩放），write 321（1 ignored）、perf-lint 0。
- [x] AcroForm OCG 状态写回（2026-12-26）：JS `OCG.state` 可写并记录 `ActionResult.ocg_mutations`，web 队列合并后由 writer 更新 `/OCProperties` View/D 配置的 `/ON`/`/OFF` 并清理 `/AS` 覆盖；SDK `ActionRunResult.ocgMutations`；js 57 qjs、write 323、web 100（`xfa,js-qjs`）、tsc OK、perf-lint 0。
- [x] XFA FormCalc 跨事件函数共享（2026-12-26）：一次脚本运行内 `formReady` 定义的函数可供后续 `calculate` 使用；xfa 182、perf-lint 0。
- [x] XFA FormCalc `do ... end` 块（2026-12-26）：块内顺序执行并返回最后表达式值、控制流向外传播、可嵌套于条件/循环；xfa 182、perf-lint 0。
- [x] XFA FormCalc 跨运行函数预载（2026-12-26）：每次脚本运行前从模板 FormCalc 脚本收集顶层 `func`，独立触发 `calculate` 无需重跑 `formReady`；xfa 182、perf-lint 0。
- [x] OCG `/Usage /View /ViewState` 写回（2026-12-26）：`apply_ocg_states` 同步更新 OCG 的 Usage ViewState，避免脚本改状态被 Usage 覆盖；write 324（1 ignored）、perf-lint 0。
- [x] AcroForm `buttonImportIcon` 内联图标（2026-12-26）：对象或 data URI 经现有 icon artwork 管线导入并写回，路径字符串保留 unsupported effect；js 57 qjs、perf-lint 0。
- [x] AcroForm `doc.getPageLabel`（2026-12-26）：`DocumentMeta.page_labels` 注入 `/PageLabels` 有效标签（缺省数字），支持 0-based 数值与 `{nPage}` 参数，越界返回 null；js 25/58 qjs、web 100、perf-lint 0。
- [x] AcroForm `doc.getPageRotation`（2026-12-26）：`DocumentMeta.page_rotations` 注入每页 `/Rotate`（0/90/180/270），支持可省略页码、数值与 `{nPage}` 参数；js 25/58 qjs、web 100、perf-lint 0。
- [x] PubSec KEK 标识选择（2026-12-26）：content `unlock_pubsec_with_kek_id`、engine `OpenOptions.pubsec_recipient_kek_id`、CLI `--pubsec-recipient-kek-id HEX`；content PubSec 41、engine 7、CLI pubsec 12、perf-lint 0。
- [x] AcroForm `doc.getPageBox`（2026-12-26）：`DocumentMeta` 注入 MediaBox/CropBox（`[left, top, right, bottom]` 点），支持默认/数值页码/`{cBox,nPage}` 参数，Trim/Bleed/Art 回退 CropBox；js 25/58 qjs、web 100、perf-lint 0。
- [x] AcroForm `field.page`（2026-12-26）：JS 字段对象暴露只读 0-based 页索引（缺失按 0）；js 25/58 qjs、perf-lint 0。
- [x] AcroForm `field.rect`（2026-12-26）：`FieldEntry.rect` 注入 PDF 用户空间 `[left,bottom,right,top]`，JS 字段对象只读返回副本（未知为 null）；js 25/58 qjs、web 100、perf-lint 0。
- [x] AcroForm `radiosInUnison` / `commitOnSelChange`（2026-12-26）：JS 字段属性读写 `/Ff` 位 25/26 并写回 flags mutation；js 25/58 qjs、web 100、perf-lint 0。
- [x] 翻译 shaped 文本：加入阿拉伯连接形（2026-12-26）：`shape_ligature_run` 接受严格递减 cluster 的 RTL run（零 placement），writer 输出 shaped GID、cluster ToUnicode 与 TJ 调整；覆盖 lam-alef 连字；write 324（1 ignored）、perf-lint 0。
- [x] AcroForm `field.doc`（2026-12-26）：字段对象暴露所属 `doc` 引用；js 25/58 qjs、perf-lint 0。
- [x] AcroForm `userName` / `submitName`（2026-12-26）：读取继承 `/TU` `/TM`，字段对象读写并写回 mutation，writer 写/清 `/TU` `/TM`，SDK `formFields()` 返回 `userName`/`submitName`；content 910、js 58 qjs、write 325（1 ignored）、web 100、perf-lint 0。
- [x] AcroForm 字段类型谓词（2026-12-26）：JS 字段/控件对象暴露只读 `isText`/`isButton`/`isPushButton`/`isRadioButton`/`isCheckBox`/`isCombo`/`isListBox`/`isSignature`（按 kind 与 `/Ff` 位 15/16 计算）；js 59 qjs、perf-lint 0。
- [x] 注释边框数据（2026-12-26）：`Annotation` 提取 `/BS` `/Border` 的宽度、风格、dash 与圆角半径，web `annotations()`/SDK 暴露 `borderWidth`/`borderStyle`/`borderDash`/`borderRadii`，`pdfjs-compat.js` 映射到 pdf.js `borderStyle`；content 910、web 100、perf-lint 0。
- [x] AcroForm `lineWidth` / `borderStyle`（2026-12-26）：字段继承 `/BS`/`/Border` 宽度与风格，JS 读写并写回 mutation，writer 更新 `/BS /W`/`/S`/`/D` 并按宽度/虚线再生按钮/文本/选择外观，SDK `formFields()` 返回 `lineWidth`/`borderStyle`；content 910、js 59 qjs、write 326（1 ignored）、web 100、perf-lint 0。
- [x] AcroForm 字段初始颜色（2026-12-26）：提取继承 `/DA` 文字色（g/rg/k 归一 RGB）与 `/MK /BG`、`/MK /BC` 填充/边框色，JS `textColor`/`fgColor`/`fillColor`/`backgroundColor`/`borderColor`/`strokeColor` 读取初始值并写回 mutation，SDK `formFields()` 返回 `textColor`/`fillColor`/`borderColor`；content 911、js 60 qjs、write 326（1 ignored）、web 100、perf-lint 0。
- [x] AcroForm 控件初始颜色（2026-12-26）：`FormWidget` 提取 `/MK /C`、`/MK /BG`、`/MK /BC`，JS 控件对象 `color`/`textColor`/`fillColor`/`backgroundColor`/`borderColor`/`strokeColor` 读取初值并写回 widget mutation；content 911、js 61 qjs、write 326（1 ignored）、web 100、perf-lint 0。
- [x] AcroForm 控件 `lineWidth` / `borderStyle`（2026-12-26）：`FormWidget` 提取各控件 `/BS`，JS 控件对象读写独立 `lineWidth`/`borderStyle` 并写回 widget mutation，writer 按控件更新 `/BS /W`/`/S`/`/D` 并触发对应外观再生；content 911、js 61 qjs、write 327（1 ignored）、web 100、perf-lint 0。
- [x] AcroForm 控件初始旋转（2026-12-26）：`FormWidget` 从 `/MK /R` 提取并归一化 0/90/180/270，JS `widget.rotation` / `field.rotation` 与 SDK `formFields()` 控件 `rotation` 返回初值；content 911、js 61 qjs、write 327（1 ignored）、web 100、perf-lint 0。
- [x] SDK 控件样式字段（2026-12-26）：`formFields()` 的 `WidgetInfo` 暴露 `textColor`/`backgroundColor`/`borderColor`/`lineWidth`/`borderStyle`，反映初值与待写回 mutation；web 100、sdk-consistency OK、tsc OK、perf-lint 0。
- [x] AcroForm `doc.getPageBoxes`（2026-12-26）：支持 `doc.getPageBoxes(cBox, nStart, nEnd)` 与对象参数，按页返回盒子数组（越界页为 null、范围截断）；js 61 qjs、perf-lint 0。
- [x] AcroForm `doc.exportAsXFDFStr`（2026-12-26）：从当前字段对象生成字段级 XFDF（多选列表逐值、按钮 Off 省略、XML 转义），`doc.exportAsXFDF(path, bAnnotations)` 记录显式导出 effect 不做文件 I/O；js 62 qjs、perf-lint 0。
- [x] AcroForm `doc.exportAsFDFStr`（2026-12-26）：按 FDF 1.2 目录/字段/xref/trailer 结构生成字段级 FDF（PDF 字符串转义、多选值数组），`doc.exportAsFDF(path, bAnnotations)` 记录显式导出 effect；js 62 qjs、perf-lint 0。
- [x] XFA FormCalc JSON 编码（2026-12-26）：`Encode(value, "json")` / `Decode(value, "json")` 支持引号、反斜杠、控制字符转义与 `\uXXXX`（含代理对）解码，边界受长度上限约束；xfa 182、web 100、perf-lint 0。
- [x] XFA FormCalc `throw` 与日期星期模式（2026-12-26）：支持 `throw expression` 中止脚本并返回错误文本，`Parse` 日期模式支持 `E`/`EE`/`EEE`/`EEEE` 星期名跳过与校验；xfa 182、web 100、perf-lint 0。
- [x] XFA FormCalc 星期格式化（2026-12-26）：`Num2Date`/`Format` 的日期模式支持 `E`/`EE`/`EEE`（短星期）与 `EEEE`（全星期），提供英文/德语（en/de）星期名表；xfa 182、web 100、perf-lint 0。
- [x] XFA FormCalc `Parse` 日期时间模式（2026-12-26）：`YYYY-MM-DDTHH:MM:SS` 等带 `T` 的日期时间模式按日期+时间拆分解析并输出规范 ISO 本地时间；xfa 182、perf-lint 0。
- [x] XFA FormCalc 百分比格式/解析（2026-12-26）：`Format` 含 `%` 模式按百分比放大（0.5→50.00%），`Parse` 及 `num{...}` 百分比模式反向除以 100（50.00%→0.5）；xfa 182、web 100、perf-lint 0。
- [x] AcroForm JS `doc.info` 写回（2026-12-26）：`doc.info.title`/`author`/`subject`/`keywords`/`creator`/`producer`/`creationdate`/`moddate` setter 记录 info edits 并进入后续动作上下文，web 保存合并 `/Info` 与 XMP 同步，writer `write_with_document_state_and_info`；js 65 qjs、write 328（1 ignored）、web 100、perf-lint 0。
- [x] XFA FormCalc 括号负数解析（2026-12-26）：`Parse` 识别会计括号负数 `(123.45)` → `-123.45`；xfa 182、web 100、perf-lint 0。
- [x] XFA FormCalc 星期名校验（2026-12-26）：`Parse` 的 `E`/`EEE`/`EEEE` 星期名按 en/de 名称表解析并与日期实际星期比对，不一致或缺失返回空；xfa 182、web 100、perf-lint 0。
- [x] XFA FormCalc 法语区域名（2026-12-26）：`Num2Date`/`Format`/`Parse` 支持 `fr` 月份与星期全称/缩写（janvier…décembre、dimanche…samedi），按 `fr_FR`/`fr_CA` 图案输出；xfa 182、perf-lint 0（仅本轮 xfa/docs 文件）。
- [x] XFA FormCalc 负数格式段（2026-12-26）：`Format` 模式按 `;` 分段，负值使用第二段输出绝对值格式（如 `$#,##0.00;($#,##0.00)` → `($1,234.56)`），零值可选第三段；xfa 182、web 100、perf-lint 0。
- [x] PubSec AEAD / ECMQV 接收者（2026-12-26）：AES-GCM 128/192/256、AES-CCM 128/192/256 CMS 内容解密（非 96-bit nonce、CCM 7–13 字节 nonce、参数边界与常量时间 tag 校验）、P-521 ECMQV（MQVuserKeyingMaterial 共享密钥）、SEC1/PKCS#8 曲线提取与 Camellia-CBC/非支持曲线/ORI 明确诊断；新增 CMS fixture 与已知向量/篡改测试；content 916（pubsec 46）、engine 7、CLI pubsec 12、perf-lint 0。
- [x] PubSec Camellia-CBC 内容加密（2026-12-26）：Camellia-128/192/256-CBC CMS 内容解密（PKCS#7 校验）、PFX 加密 authSafe 复用同一路径，PKCS#12 PBES2 `1.2.392.200011.61.1.1.1.{2,3,4}` IV/密钥长度解析与解密，legacy PEM `Proc-Type` `CAMELLIA-{128,192,256}-CBC` DEK-Info 解密；更新合法 Camellia-256 CMS 夹具并新增 legacy PEM 夹具；content 916 / pubsec 46、perf-lint 0。
- [x] AcroForm `doc.deletePages` / `doc.movePage`（2026-12-26）：JS 记录结构化 page_edits，web 待写回队列合并且 dirty，writer `write_with_document_state_and_info` 在保存前调用 `pages::remove_pages`/`move_pages` 并重排页面树/目标/页面标签；js 67 qjs、write 330（1 ignored）、web 100、perf-lint 0。
- [x] XFA FormCalc `IsNull`（2026-12-26）：新增 `IsNull(value)` 仅对 Null 返回真（空串/0 为假）；xfa 182、web 100、perf-lint 0。
- [x] XFA FormCalc `Format` 时间模式（2026-12-26）：`Format("HH:MM:SS"/"h:MM A", ms)` 路由到时间格式化（24/12 小时、分钟、秒、毫秒、AM/PM）；xfa 182、web 100、perf-lint 0。
- [x] AcroForm `doc.newPage`（2026-12-26）：支持 `-1` 末尾或 0-based 指定位置插入空白页（默认 612×792，可指定宽高并校验），writer 新增 `pages::insert_blank_page` 重建页面树/目标/页面标签；js 67 qjs、write 330（1 ignored）、web 100、perf-lint 0。
- [x] AcroForm 剩余页面/文件 JS API effect 化（2026-12-26）：`doc.extractPages`/`insertPages`/`replacePages` 记录显式 effect（不执行隐式文件 I/O），`__doc_unsupported` 与 `__app_unsupported` 清空；js 67 qjs、perf-lint 0。
- [x] AcroForm 按钮初始标题（2026-12-26）：`FormWidget` 提取 `/MK /CA`、`/RC`、`/AC`，JS `field.buttonGetCaption(0..2)` 与 `widget.caption` 初始可见，widget mutation 的 caption/caption_face 覆盖对应面；content 916、js 68 qjs、write 330（1 ignored）、web 100、perf-lint 0。
- [x] AcroForm 按钮初始图标名（2026-12-26）：`FormWidget` 提取 `/MK /I`、`/RI`、`/IX`，JS `field.buttonGetIcon(0..2)` 与 `widget.icon` 初始可见，widget mutation 的 icon/icon_face 覆盖对应面；content 916、js 68 qjs、write 330（1 ignored）、web 100、perf-lint 0。
- [x] AcroForm `field.setAction` 写回（2026-12-26）：JS 记录 action mutation（Keystroke/Format/Validate/Calculate），writer 更新字段 `/AA` JavaScript action 字典（`/S`、`/JS`），web 结果 JSON 序列化 actions；js 69 qjs、write 331（1 ignored）、web 100、perf-lint 0。
- [x] AcroForm `field.getAction` / `deleteAction`（2026-12-26）：读取当前触发器最后脚本、删除触发器并记录 remove action mutation，writer 删除对应 `/AA` 项，web 待写回 overlay 同步字段动作；js 69 qjs、write 331（1 ignored）、web 100、perf-lint 0。
- [x] AcroForm 初始动作暴露与 `doc.closeDoc`（2026-12-26）：JS 上下文注入字段初始 `/AA` 脚本并按 Keystroke/Format/Validate/Calculate 归一化触发器；`doc.closeDoc()` 记录显式关闭效果；js 69 qjs、web 100、perf-lint 0。
- [x] AcroForm `doc.removeField` 删除（2026-12-26）：JS 删除字段/缓存/名称表并记录 `remove_field` mutation（含 `getField` 返回 null、`numFields` 更新），writer 从 `/Fields`/`/Kids` 摘除并清理页面 `/Annots`、删除字段与 widget 对象，web 待写回字段列表隐藏并清除待填值；js 70 qjs、write 332（1 ignored）、web 100、perf-lint 0。
- [x] AcroForm `doc.getAnnots` 注释上下文（2026-12-26）：`AnnotInfo` 注入 JS 事件（page/subtype/rect/contents/author/name/flags/颜色/边框/quadPoints），`doc.getAnnots()` 支持全部/页码/`{nPage}` 过滤并暴露 hidden/print/noView/readOnly 等标志；web 按脚本关键字注入注释数据；js 71 qjs、web 101、perf-lint 0。
- [x] AcroForm `doc.addField` 新建字段（2026-12-26）：JS 创建运行时字段（text/checkbox/radio/pushbutton/combobox/listbox/signature，页/矩形校验与坐标对象）、记录 `add_field` mutation；writer 生成 widget 字典、注册 AcroForm `/Fields`、页面 `/Annots` 与 `/DR /Helv` 字体资源并支持随后赋值；web 待写回字段列表合成新字段与保存；js 72 qjs、write 333（1 ignored）、web 102、perf-lint 0。
- [x] AcroForm 16-bit JPEG 图标（2026-12-26）：writer 检测 JPEG SOF 精度，16-bit/高精度 lossless 图标解码为 16-bit big-endian 原始样本并嵌入 `/BitsPerComponent 16` Flate 图像（Gray/RGB/CMYK）；write 334（1 ignored）、perf-lint 0。
- [x] 16-bit lossless JPEG 渲染（2026-12-26）：解析 JPEG SOF 精度，高精度 lossless（Gray/RGB/CMYK）走原生端序 16-bit 样本转换并右移缩放至 RGBA，绕过 8-bit band 路径并支持 decode cap 后置箱式下采样；新增 1×1 16-bit lossless 灰度/RGB/CMYK 解码回归；render dct_stage 20 项、perf-lint 0。
- [x] AcroForm Widget 辅助（2026-12-26）：`widget.buttonGetCaption`/`buttonSetCaption`/`buttonGetIcon`/`buttonImportIcon` 委托到字段实现，与字段按钮 API 一致；js 72 qjs、perf-lint 0。
- [x] AcroForm `field.signatureInfo()`（2026-12-26）：JS `SignatureInfo` 携带 signed/filter/subFilter/signer/date/reason/location/contactInfo/byteRange/contentsLength，web 从 `document_signatures` 注入签名字段，`signatureInfo()` 返回字段元数据与状态别名；js 73 qjs、web 102、perf-lint 0。
- [x] AcroForm 签名 JS 方法补全（2026-12-26）：`signatureGetModifications()` 返回 `[]`、`signatureGetSeedValue()` 返回 `null`，`signatureSetSeedValue`/`signatureSign`/`signatureValidate` 以显式效果记录（validate 返回 signed 状态），不再抛出 unsupported；js 73 qjs、perf-lint 0。
- [x] AcroForm Page/doc.pageNum 交互（2026-12-26）：`page.rotation`/`getAnnots`/`getPageBox`/`getPageBoxes`/`getPageLabel` 对齐 doc API；`doc.pageNum` 改为动态属性，赋值校验范围、更新当前页并记录 `pageNum` 效果；js 73 qjs、perf-lint 0。
- [x] AcroForm 注释 `setProps` 队列（2026-12-26）：`doc.getAnnots` 对象暴露 `id`、`getProps`/`setProps`（contents/author/name/subject/opacity/color/fillColor/flags/布尔标志/rect/borderWidth/borderStyle 校验与本地更新），ActionResult 新增 `annotation_edits` 并随 envelope 回传；web 待写回队列 overlay 到 `annotations()`，保存时以 `write_with_edit`+`update_annotation` 持久化（非 Widget 注释，支持外观再生的类型自动重建 AP）；js 73 qjs、web 103、perf-lint 0。
- [x] XFA host API 扩展（2026-12-26）：JS 运行时补充 `xfa.host.getLocale`/`setLocale`、`language`/`version`、`setFocus`/`getFocus`、`messageBox` 返回确认码、`beep`、`openList`/`closeList` 及 `exportData`/`importData`/`print`/`submitData` 显式返回值；xfa 182 tests 通过、perf-lint 0。
- [x] Acrobat 数据对象与 UI 效果（2026-12-26）：补 `app.createDataObject`、`doc.exportDataObject`/`deleteDataObject` 及 `doc.refresh`/`bringToFront`/`bringToBack`/`setTimeOuts`/`getLegalWarnings`，全部记录显式效果且无隐式 I/O；js 74 qjs、perf-lint 0。
- [x] 完整 Acrobat 脚本 API 缺口补齐（2026-12-27）：对照 pdf.js 脚本模型补 doc 46 个与 app 18 个缺失方法（数据对象、页面转场/旋转/标签/动作、链接/批注/3D、模板/脚本/安全/加密、菜单/工具栏/对话框/历史/集合/信任函数），全部记录显式 effect 或返回安全默认值，并加 qjs 覆盖测试；js 75 qjs、perf-lint 0。
- [x] AcroForm `doc.setPageRotations` 写回（2026-12-27）：JS 记录 `rotate` 页面编辑（支持对象参数、90 度倍数校验与 0/90/180/270 规范化并同步可见的 `getPageRotation`），writer 新增 `pages::set_page_rotation` 并应用页面范围旋转，web 待写回队列沿用；js 76 qjs、write 336（1 ignored）、web 104、perf-lint 0。
- [x] AcroForm 全局常量与作用域补齐（2026-12-27）：补 `border`/`cursor`/`highlight`/`position`/`scaleHow`/`scaleWhen`/`style`/`trans`/`zoomtype`/`ADBE`/`global`/`GlobalConstants` 全局常量，`ColorConvert`/`ColorEqual`/`color.convert`/`color.equal`/`color.dkGray`/`color.ltGray` 颜色辅助，`app.constants`/`fs`/`focusRect`/`monitors`/`toolbar`/`thermometer` 等属性，并把 `doc` 方法与属性按 pdf.js 语义暴露到全局作用域；js 77 qjs、web 104、perf-lint 0。
- [x] AcroForm `doc` 其余属性模型补齐（2026-12-27）：补 `docID`/`metadata`/`dynamicXFAForm`/`numTemplates`/`templates`/`selectedAnnots`/`sounds`/`securityHandler`/`permStatusReady`/`requiresFullSave`/`xfa`/`viewState`/`zoom`/`zoomType`/窗口矩形等 34 个 `doc` 属性默认值并同步全局作用域；js 77 qjs、perf-lint 0。
- [x] AcroForm `doc.getAnnot` 名称查询（2026-12-27）：按 pdfium 语义校验两个参数并按 `/NM` 注释名在指定页查找，返回可编辑注释对象；`setProps` 同步回注释源数据使改名后可再次查询，缺失/旧名继续抛错；js 77 qjs、web 104、perf-lint 0。
- [x] AcroForm `doc.getLinks` 链接查询（2026-12-27）：按页/全文档过滤 Link 注释并返回可编辑注释对象（含 `uri`/`rect`/`id`），无注释上下文时保持明确错误；js 77 qjs、web 104、perf-lint 0。
- [x] 平台与 npm 验证（2026-12-27）：本机 `x86_64-pc-windows-gnu` 交叉 `cargo check`（content/CLI）与 `cargo build --release -p torcular-cli --bin torcular` 通过（22MB PE32+，freetype-sys 用 g++ shim 通过探测）；`npm pack --dry-run`/`npm publish --dry-run` 通过（3 files、16.6kB）；**macOS 明确不支持**（2026-12-28）：移除 macOS CI job、macOS 专用字体目录/ORT dylib 分支，native macOS 构建以 compile error 拒绝。
- [x] XFA `layout="tb-rl"`（2026-12-27）：容器按子元素高度自上而下排布，列满后向左开新列，超宽/超高记录警告并返回实际内容高度；新增换行回归；xfa 190、perf-lint 0。
- [x] AcroForm `doc.addAnnot`/`doc.addLink` 新建注释（2026-12-27）：JS 解析对象/位置参数（rect、quadPoints、颜色/透明度/边框/flags/contents/author/name/subject、URL），记录 create 注释编辑并立即注入 `getAnnots/getAnnot/getLinks` 可见；writer 新增 Link 子类型并复用 `create_annotation` 生成注释（含 `/NM`、`/Subj` 持久化）；web 保存逐条创建 Text/Link 等注释；js 78 qjs、write 336（1 ignored）、web 105、perf-lint 0。
- [x] AcroForm `doc.removeLinks` 删除（2026-12-27）：按页/全文档匹配 Link 注释，记录 `remove` 注释编辑并从 `getAnnots/getLinks` 隐藏，同时取消尚未保存的同类 `create` 编辑；web 保存调用 `delete_annotation` 摘除页面 `/Annots` 与对象；js 79 qjs、web 106、perf-lint 0。
- [x] AcroForm `doc.addAnnot` 几何补全（2026-12-27）：支持 Line `/L`/`/LE`、Polygon/PolyLine `/Vertices` 与 Ink `/InkList`（对象或位置参数），writer 复用既有几何字段；js 79 qjs、web 106、perf-lint 0。
- [x] AcroForm 注释上下文注入修复（2026-12-27）：web 脚本检测从仅 `getAnnots` 扩展到 `getAnnot`/`getLinks`/`removeLinks`/`addAnnot`/`addLink`，避免这些 API 因注释数据未注入而抛错；web 106、perf-lint 0。
- [x] AcroForm `doc.setPageLabels` 写回（2026-12-27，按 Adobe 语义修正）：支持 `setPageLabels(nPage, [style,prefix,start])`（D/R/r/A/a、前缀、起始号；缺省 aLabel 清除该页起的编号），维护脚本内标签定义并更新 `getPageLabel`；writer 写显式 `/PageLabels /Nums`；js 82 qjs、write 339（1 ignored）、web 106、perf-lint 0。
- [x] AcroForm `doc.setPageTabOrder` 写回（2026-12-27）：支持 rows/columns/structure（`/Tabs` = R/C/S）并按页记录 `tab_order` 页面编辑；writer 新增 `pages::set_page_tab_order`；js 82 qjs、write 339（1 ignored）、perf-lint 0。
- [x] JPX codec 内部取消（2026-12-27）：vendored `hayro-jpeg2000` 新增线程本地取消回调，在 tile/分量/分辨率/code-block 循环轮询并返回 `Cancelled`；renderer 的 JPX 解码安装 `render_cancelled` 并在 Drop 清理，新增取消与清理回归；render 136、content 921、perf-lint 0。
- [x] AcroForm `doc.flattenPages` 写回（2026-12-27）：支持全文档或 0-based 页范围，记录 `flatten` 页面编辑；writer 新增 `flatten_fields_in_range` 与 `flatten_annotations_in_range`，按范围合成 widget/标记注释外观并移除注释，widget 同时清理字段；js 81 qjs、write 338（1 ignored）、web 106、perf-lint 0。
- [x] XFA `layout="position"`（2026-12-26）：容器按声明的绝对 x/y 放置子元素且不再回退 tb 警告，边界取子元素最大底部；新增位置布局回归；xfa 183 tests、perf-lint 0。
- [x] PS VM 高精度 DCT 样本（2026-12-26）：`decode_dct_raw_samples` 解析 SOF 精度并将 16-bit/高精度 lossless Gray/RGB/CMYK 样本右移缩放到 8-bit 原始分量（含 Adobe CMYK 反转），与 renderer 高精度路径一致；content 917 / pubsec 46、perf-lint 0。
- [x] AcroForm `doc.setPageBoxes`（2026-12-26）：支持 Media/Crop/Trim/Bleed/Art 页面框范围设置，JS 归一化矩形并记录 page_box_edits，web 待写回队列合并且 `document_meta` 反映后续动作，writer `write_with_document_state_and_info` 写页面 `/MediaBox` 等；js 66 qjs、write 329（1 ignored）、web 100、perf-lint 0。
- [x] AcroForm `doc.getPrintParams`（2026-12-26）：返回可修改的默认打印参数对象（printerName、页码范围、DPI、shrinkToFit 等）；js 63 qjs、perf-lint 0。
- [x] AcroForm 文件相关 JS API effect 化（2026-12-26）：`doc.saveAs`、`importAnFDF`/`importAnXFDF`/`importXFAData`/`importTextData`、`exportAsText`、`addWatermarkFromFile`、`importIcon` 改为记录显式 effect（不读写文件）而非抛异常；`addWatermarkFromText` 已于 2026-12-28 改为真实水印编辑；js 64 qjs、perf-lint 0。
- [x] AcroForm app/数据对象文件 API effect 化（2026-12-26）：`app.browseForDoc`/`openFDF`/`newFDF`/`mailGetAddrs`/`loadPolicyFile`/`openDataObject` 与 `doc.importDataObject`/`getDataObjectContents`/`openDataObject` 改为显式 effect（不读写文件/数据对象）；js 64 qjs、perf-lint 0。
- [x] 剩余文件/模板 JS API effect 化（2026-12-26）：`app.openDoc`/`newDoc` 与 `doc.getIcon`/`getSound`/`importSound`/`getTemplate`/`addWeblinks` 改为显式 effect 并返回空结果，unsupported 仅保留结构变更类方法；js 64 qjs、perf-lint 0。
- [x] XFA `layout="lr-tb"`（2026-12-26）：容器按子元素宽度从左到右排布并自动换行成行，记录行高与超宽警告，位置布局/流式布局高度返回实际内容高度；新增换行回归；xfa 184 tests、perf-lint 0。
- [x] CCITT Group 3 1D 解码（2026-12-26）：renderer 与 PS VM 支持 `/K 0` 的 T.4 一维行解码（自动识别 EOL 帧与无 EOL 宽度约束两种布局，支持 `/BlackIs1`、流末尾填充与逐行取消），`/K > 0` 的两维混合模式仍明确报不支持；新增 EOL/裸流与 Indexed 非设备色彩空间回归；render 134、content 918、perf-lint 0。
- [x] PubSec P-192/P-224 ECDH 接收者（2026-12-26）：新增 `p192`/`p224` 曲线依赖（共享 elliptic-curve 0.14.3），支持 PKCS#8/SEC1 私钥解析、证书公钥匹配、ECDH 共享密钥与 MQV 标量派生、`ecPrivateKey` 曲线参数校验及 originator 公钥解析；新增 OpenSSL 生成的 P-192/P-224 CMS 接收者夹具与解密回归；content 919 / pubsec 47、perf-lint 0（`pubsec.rs` 拆出 `parse_recipient_key_der` 至 `pubsec_cms.rs`）。
- [x] XFA 动态 repeat `instanceManager`（2026-12-26）：JS 节点暴露 `instanceManager.addInstance`/`removeInstance`/`setInstances` 与动态 `count`/`length`，脚本结果新增 `instanceUpdates` 并以 `TJSX1` `i=` 行回传；`XfaForm::with_instance_updates` 在布局 repeat 计数中优先生效并按 `occur` min/max 约束，新增 `paint/layout_xfa_page_with_updates_and_instances`，web/CLI 结果 JSON 同步输出；xfa 186、web 104（`xfa,js-qjs`）、content 920、perf-lint 0。
- [x] XFA 表格 `colSpan`/`rowSpan`（2026-12-26）：表格按网格占用排布单元格，跨列取列宽和、跨行占用后续行空列并累加行高补足跨行单元格；分页分段时跨行高度按当前页截断；移除未实现警告并新增跨列跨行回归；xfa 187、perf-lint 0。
- [x] 翻译 shaped 文本偏移量（2026-12-26）：`shape_ligature_run` 接受带 GPOS 偏移的替换 run，writer 对含 `x_offset`/`y_offset` 的 shaped run 改发逐 glyph `Tm`+`Tj` 绝对定位（其余路径保持 TJ/单 Tj 字节不变），ToUnicode/子集映射沿用 cluster 文本；write 335（1 ignored）、perf-lint 0。
- [x] XFA `layout="rl-tb"` 与嵌套表格/行单元格（2026-12-26）：容器从右向左按子元素宽度排布并换行，单元格内 `layout="table"`/`"row"` 子表单按各自布局而非 tb 回退；新增 RTL 换行回归；xfa 188、perf-lint 0。
- [x] CCITT Group 3 混合 2D（2026-12-26）：renderer 与 PS VM 支持 `/K > 0` 的 T.4 混合 1D/2D 行（每行 EOL+tag，1D 游程、2D Pass/Vertical/Horizontal 相对参考行解码，RTC/填充兼容，`BlackIs1` 与取消检查）；content CCITT 解码抽至 `pdf_resources/ccitt.rs` 避免模块循环；新增混合行与 Indexed 色彩空间回归；render 135、content 921、perf-lint 0。
- [x] ORT 原生 sidecar 发现（2026-12-27）：`layout detect` 在未显式 `--dylib` 时优先查找可执行文件同目录的 `onnxruntime.dll`/`libonnxruntime.so[.N]`，再回退系统 `ort::init`；新增临时目录发现回归；cargo test layout-head 通过、perf-lint 0。
- [x] XFA JS `xfa.event.target` 上下文（2026-12-27）：每次 XFA JS 事件执行前将 `xfa.event.target` 指向目标节点，并用目标当前 rawValue 填充 `fullText`/`prevText`，`xfa.host.getFocus` 与 `setFocus` 可观察；xfa 189、perf-lint 0。
- [x] Acrobat 页面转场读写（2026-12-27）：新增 content `/Trans`/`/Dur` 解析（Split/Blinds/Box/Wipe/Glitter/Dissolve/Random/Replace 与 `/Dm`/`/M`/`/Di` 方向映射），`DocumentMeta.page_transitions` 供 JS `getPageTransition` 返回 `[duration, transition, transDuration]`；实现 `setPageTransitions`（区间/单页/全文档、对象参数、清空、名称校验与待写回编辑），writer 写回 `/Trans` 与 `/Dur`；js 83 qjs、write 340（1 ignored）、web 106、content 921、perf-lint 0。
- [x] XFA FormCalc 数学函数与 Format 时区（2026-12-27）：补 `Sin`/`Cos`/`Tan`/`Asin`/`Acos`/`Atan`/`Exp`/`Log`/`Pi`（弧度、Null 传播、定义域错误），`Format` 时间模式按主机时区偏移输出 `GMT±HH:MM`；xfa 190、perf-lint 0。
- [x] AcroForm `doc.setPageAction` 写回（2026-12-27）：JS 支持 `Open`/`Close`（对象参数、页码与触发器校验、空脚本移除），记录 `page_action` 页面编辑；writer 新增 `pages::set_page_action` 写入页面 `/AA /O|/C` JavaScript 动作（ASCII literal 与非 ASCII UTF-16BE hex），清空时移除 `/AA`；js 84 qjs、write 341（1 ignored）、web 106、perf-lint 0。
- [x] PS JIT 非 2 次幂运行时模（2026-12-27）：`bounded_mod_alternatives` 允许任意 `|divisor|<=64` 的整数除数（不再限制为 2 的幂），运行时整数值可枚举 Type4 `rem_euclid` / PostScript 截断余数并烘焙图像宽度；fuzz 图像宽度模 2/3 组合回归通过；ps-jit 91+27、content 921、perf-lint 0。
- [x] Acrobat `doc.addWeblinks`/`removeWeblinks`（2026-12-27）：`addWeblinks` 扫描页面文本词中的 `http(s)://` URL（去尾部标点、按 quad 生成 Link 注释并去重），`removeWeblinks` 按页范围删除 URI Link 注释并取消待创建编辑；web 上下文自动注入文本/注释数据；js 85 qjs、web 106、perf-lint 0。
- [x] Acrobat `doc.setAction` 文档动作写回（2026-12-27）：`WillClose`/`WillSave`/`DidSave`/`WillPrint`/`DidPrint`（及 `WC/WS/DS/WP/DP` 简写）记录文档 action 编辑，空脚本移除；writer 新增 `document_edit` 写回 catalog `/AA` JavaScript 动作；文档动作读取补齐 `DP`；js 86 qjs、write 342（1 ignored）、web 106、content actions 4、perf-lint 0。
- [x] Acrobat 文档级脚本 `addScript`/`removeScript`（2026-12-27）：JS 按 `(cName,cScript)` 记录脚本编辑（同名覆盖、空名/空脚本处理、删除编辑）；writer 重建 catalog `/Names /JavaScript` 排序名称树叶并保留其他 `/Names` 类别；web 队列并保存文档脚本；js 87 qjs、write 343（1 ignored）、web 106、perf-lint 0。
- [x] M4 TeX 公式图片接入与渲染门控（2026-12-27）：`LayoutAnalysis` 区域新增 `latex`（JSON）与 `formula_png`（宿主填充）；`translate-dual --tex-formula` 调用外部 `tex-formula-render.py`（`--check` 墨水门控/尺寸时限，显式 `--tex-formula-script` 可覆盖），公式区域降为 `PlaceholderRender::Formula(latex)` 且不输出 OCR 文本；writer 新增 `formula::append_formula_png` 将 PNG 编码为页面 Image XObject 并按区域等比居中叠加；layout 129、write 345（1 ignored）、CLI analysis 2、perf-lint 0；真实 `pdflatex` + `mutool` 冒烟通过（`E=mc^2`）。
- [x] Acrobat `doc.getOCGOrder`/`setOCGOrder`（2026-12-27）：事件上下文注入 `/OCProperties /D /Order` 递归树（OCG 对象/标签/子数组，无 Order 回退 `/OCGs` 平铺）；`getOCGOrder` 解析为 OCG 对象与标签，`setOCGOrder` 校验并记录嵌套顺序编辑；writer 写回 `/OCProperties /D /Order`（名称映射 OCG 引用、字符串标签、嵌套数组）；web 队列与保存持久化；js 88 qjs、write 346（1 ignored）、web 106、perf-lint 0。
- [x] Acrobat 主机文件表与 `buttonImportIcon` 路径导入（2026-12-27）：JS 事件新增 `HostFile`/`with_host_files`，`buttonImportIcon` 按路径解析主机显式注入字节并走既有 icon artwork 写回，未注册路径保留显式 `unsupported` effect；web 新增 `registerJsFile(path, data, format?)`/`clearJsFiles()`（无文件系统访问、路径/体积/数量上限）并贯穿保存，SDK 声明同步；js 89 qjs、web 107、sdk-consistency OK、perf-lint 0。
- [x] 跨线程渲染取消（2026-12-27）：`torcular-render` 新增 `with_cancel_probe`，渲染/解码取消检查轮询宿主探针；web 新增 `renderRegionWithCancel`/`renderTileWithCancel`（`Int32Array`/`SharedArrayBuffer` + `Atomics`，无隔离时回退 deadline），viewer/worker 按页分配共享取消标志并携带渲染序号过滤旧 done/cancelled 消息；render 137、web 107、wasm bundle 16M、sdk-consistency OK；真实 240dpi 35 页 PDF 冒烟：完整 560ms，20ms 取消 20.66ms 返回 `render cancelled`，perf-lint 0。
- [x] 平台支持边界：明确不支持 macOS（2026-12-28）：`torcular-content` 对 `target_os = "macos"` 使用 `compile_error!` 拒绝本地构建；移除 macOS 系统字体目录、macOS ORT dylib 分支和 CI `macos-latest` native job（仅保留 Windows native）；README/README.project/docs/00-goal 明确 native 支持 Linux/Windows、浏览器 wasm，macOS 不在支持范围；content 921 单测、CLI layout-head check、perf-lint 0。
- [x] Acrobat `doc.addWatermarkFromText` 文本水印（2026-12-28）：JS 支持字符串/对象参数（字号、颜色含灰度/CMYK→RGB、页码范围、层级、旋转、透明度、缩放/-1 适配、对齐/偏移/百分比、多行与文本对齐），拒绝固定打印/仅屏幕/仅打印模式并记录 `ActionResult.watermarks`；writer 新增 `watermark::apply_text_watermarks`/`write_with_watermarks`（标准 Helvetica WinAnsi、私有页面资源拷贝、`/ExtGState` 透明度、旋转围绕水印中心、on_top 追加/置顶或 prepend 置底），web 队列并保存；js 90 qjs、write 349（1 ignored）、web 108、perf-lint 0。
- [x] Acrobat `doc.addWatermarkFromFile` 主机图片水印（2026-12-28）：`buttonImportIcon` 的主机文件表扩展至图片水印路径，JS 解析字符串/对象参数（`cDIPath`/`cPath`、`nSourcePage=0`、页码范围、对齐/偏移/百分比、旋转/透明度/缩放、`bOnTop`）并记录 `image_watermarks`；未注册路径保留显式 effect，PDF 源文件/固定打印/屏幕打印限制返回 false；writer 新增 `apply_image_watermark`（PNG/JPEG 解码嵌入、XObject 页面资源、透明度、中心旋转/等比缩放），web 保存时按主机文件表解析路径；js 91 qjs、write 350（1 ignored）、web 109、perf-lint 0。
- [x] Acrobat 水印 OCG 与屏幕/打印可见性（2026-12-28）：`TextWatermarkEdit`/`ImageWatermarkEdit` 新增 `on_screen`/`on_print`，JS 接受 `bOnScreen`/`bOnPrint`（仅拒绝 `bFixedPrint`）并随水印编辑传入；writer 为每个水印创建独立 OCG（`/Usage /View /ViewState`、`/Print /PrintState`）并注册进 catalog `/OCProperties /OCGs` 与 `/D /Order`/`ON`/`OFF`，页面私有资源 `/Properties` 增加映射，内容流以 `/OC /name BDC ... EMC` 包裹文本/图片水印；web 保存后的水印带 OCG 状态；js 91 qjs、write 351（1 ignored）、web 109、perf-lint 0。
- [x] Acrobat PDF 源页水印（2026-12-28）：`ImageWatermarkEdit` 增加 `source_page`，JS 支持注册为 `application/pdf` 的主机文件与 `nSourcePage`（图片源仍仅允许 0）并记录；writer `apply_image_watermark` 识别 `%PDF-` 字节，解析源文档并按页内 `CropBox`/`MediaBox` 将源页内容归一化到单位方框的 Form XObject（深拷贝资源到目标文档，未引用外部对象），沿用图片水印的缩放/旋转/透明度/OCG/对齐与 `Do` 资源注册；`pages` 暴露深拷贝辅助 `copy_imported_value`；js 91 qjs、write 352（1 ignored）、web 109、perf-lint 0。
- [x] 动态 XFA 时钟覆盖与 Parse 时间解析（2026-12-28）：`XfaFormCalcClock::from_iso8601` 解析 `YYYY-MM-DD[THH:MM[:SS[.mmm]][Z]]`（校验日期/时间/毫秒精度）；`Parse` 时间输入支持 `: . , - /` 与空格分隔、12 小时 AM/PM、小数秒，且 `-` 分隔不再被误判为时区偏移（显式 `±HH:MM`/`±HHMM`/空白分隔或 GMT/UTC 仍识别）；CLI `torcular xfa` 新增 `--now ISO8601`/`--timezone MINUTES` 注入 `formcalc_clock`/`formcalc_timezone_offset_minutes`；xfa 191、web 109、perf-lint 0。
- [x] FormCalc `Uuid` 去时钟依赖（2026-12-28）：`Uuid` 的 v4 形状输出改为仅由每次运行内计数与固定种子生成，不再读取墙钟，因此跨进程/平台输出确定，同一脚本内连续调用仍唯一；补充 variant 位校验；xfa 191、perf-lint 0。
- [x] 渐进式 JPEG 系数面内存（2026-12-28）：vendored `jpeg-decoder` 在渐进式分量所有频谱系数完成后立即 `render_component_samples` 生成 u8 样本面并清空 i16 系数面，EOI 通过 `render_bands_from_samples` 复用同一行带发射器输出字节一致条带；普通 progressive 解码在 worker 返回平面后释放对应系数面；异常回流扫描命中已释放分量返回 `Error::Format`；render dct_stage 20/20、render 137、perf-lint 0。
- [x] FormCalc `Parse` 时间图案驱动解析（2026-12-28）：新增按图案 token 解析 `HH/hh/K/kk`、`mm`、`ss`、`f`（小数秒）、`A`（AM/PM）、`Z`（`Z`/`GMT`/`UTC`/`±HH:MM`/`±HHMM` 校验）及单引号字面量，支持字母字面量（缺失即失败，不再回退宽松解析）；保留旧宽松解析作为无字面量图案回退；补充 12 小时/字面量/时区测试；xfa 191、perf-lint 0。
- [x] Acrobat 水印 `bFixedPrint`（2026-12-28）：`TextWatermarkEdit`/`ImageWatermarkEdit` 新增 `fixed_print`，JS 接受 `bFixedPrint` 并忽略 `bOnTop`；writer 将固定打印水印写成 `/Subtype /Watermark` 注释（全页 `/Rect`、`/AP /N` Form XObject 外观、`/OC` 复用可见性 OCG、`/F` 屏幕/打印标志、`/FixedPrint` 字典 `/Type /FixedPrint /Matrix [1 0 0 1 x0 y0] /H 0 /V 0`），非固定路径保持页内容流；js 91 qjs、write 354（1 ignored）、web 111、perf-lint 0。注意：内容渲染器通过 `/AP` 画生成外观，不解析第三方 `/FixedPrint` 矩阵/百分比，也不在注释路径读取 `/OC`。
- [x] FormCalc Parse 日期/数值图案扩展（2026-12-28）：日期支持带重音符号的 en/de/fr 月/星期名称、缩写点、严格引号字面量与完整输入消费、日历校验、`YY`；数值支持图案驱动小数逗号/分组、`$(...)`/`(...) EUR` 括号负数、前导 `+/-`、指数；`Date2Num` 空格式等同省略；含显式时间图案严格匹配（不再宽松回退）；xfa 194、perf-lint 0。
- [x] Windfoil WebGL2 shader 移植与独立渲染模块（2026-12-28）：新增 `crates/torcular-gpu/src/windfoil_glsl.rs`（GLSL ES 3.00 顶点/片元移植，纹理/实例/Uniform 布局与 WGSL 一致，GLSL 编译测试 + JS 同步测试）与 `crates/torcular-web/examples/windfoil-webgl2.js`（WebGL2 纹理/实例/VAO/FBO/离屏与画布渲染、预乘混合、自上而下 RGBA 读回）；headless Chrome SwiftShader 冒烟与 Rust wgpu 输出逐像素差 ≤1/255（矩形/圆/透明/even-odd/guard/分数 alpha）；gpu windfoil 测试 2+8、node --check、perf-lint 0。剩余：wasm 数据导出与 worker 接入。
- [x] FormCalc `Parse` 时区换算与两位年 pivot（2026-12-28）：`Parse` 时间/日期时间的 `Z`/`GMT`/`UTC`/`±HH:MM`/`±HHMM` 按 pdfium `ResolveZone` 使用主机 `formcalc_timezone_offset_minutes` 换算为本地墙钟（无时区 token 不偏移，日期部分不随跨日移动），`YY` 年份 pivot 改为 `<=29` 归 2000 年代；新增偏移/日期时间/pivot 测试；xfa 194、perf-lint 0。
- [x] Windfoil wasm 场景导出与 WebGL2 worker 集成（2026-12-28）：`torcular-gpu/src/windfoil_scene.rs` 抽出共享表构建器（curves/rows/instances/warnings，含单测），`torcular-web/src/document_windfoil.rs` 导出 `TorcularDocument.windfoilScene(page,dpi)`，`worker.js` 支持 opt-in `renderer:'windfoil'`/`windfoil:true` 并在警告、异常、缺少 WebGL2 或超预算时回退 CPU 路径且保留 `seq`/cancel；viewer 接受 `renderer=windfoil`；headless Chrome swiftshader 冒烟 rect 页走 windfoil、clip 页回退 webgl；gpu windfoil 7+8+1+2 等测试、web 118、node test 3、perf-lint 0。
- [x] Acrobat named-icon 树与 FixedPrint/annotation `/OC` 渲染兼容（2026-12-28）：`torcular-content/src/icons.rs` 读取 `/Names /TorcularIcons` 名称树（排序名、Form XObject `/TorcularIcon` 元数据），`torcular-write/src/icons.rs` 支持 add/import/remove/alias 编辑与增量写回，JS 实现 `doc.icons`/`getIcon`/`addIcon`/`importIcon`/`removeIcon`（主机文件表/按钮图标复用、显式结果码与 `ActionResult.icon_edits`），web 队列/保存/重开恢复；内容渲染器与 PS VM 注释路径过滤隐藏 `/OC` 并按 `/FixedPrint` matrix/H/V 百分比近似放置；content 924、js 93 qjs、write 357（1 ignored）、web 118、perf-lint 0。注意：Acrobat 私有 named-icon 存储未公开，Torcular 使用自有 `/Names /TorcularIcons` 树（非 Acrobat 互读）；图标源 PDF 页（nPage>0）仍拒绝。
- [x] FormCalc 替代图案 `|`（2026-12-28）：`Parse`/`Format` 支持以 `|` 分隔的备选日期/时间/数值模式（引号与 `{}` 内不切分），逐项尝试首个非空结果；补 `date{...|...}`、时间、数值与格式测试；xfa 194、perf-lint 0。
- [x] Web wasm 页面诊断 API（2026-12-28）：`TorcularDocument.pageDiagnostics(page)` 返回该页 display list 构建时收集的解释器诊断（图像解码上限/资源转换失败等），SDK 声明同步；web 119、sdk-consistency 172/163、perf-lint 0。
- [x] FormCalc 常见 locale 月/星期名称（2026-12-28）：新增 es/it/pt/nl 的完整/缩写月名与星期名，`Num2Date`/`Format`/`Parse` 双向可用并补测试（en/de/fr 基础之上）；xfa 195、perf-lint 0。
- [x] A13 P2 preflight 与 optimize（`edit` feature，2026-12-28）：`torcular-write/src/preflight.rs` 新增 `PreflightProfile`（`audit`/`pdfa-1`/`pdfa-2`/`pdfa-3`）与稳定 code 的 `PreflightFinding`/`PreflightReport`，检查 header/版本上限、加密、catalog/页树计数与环、MediaBox/CropBox/Rotate、字体内嵌与 CID ToUnicode、XMP `pdfaid` 标识、OutputIntent、Info、EmbeddedFiles（PDF/A-3 允许）、XFA、NeedAppearances、JavaScript/Launch 动作、LZW 滤镜；提供 `preflight_document` 供无源字节只读句柄复用；8 单测覆盖最小 PDF/A 合规、linter 错误/警告分级、动作/滤镜/嵌入文件/结构错误。`torcular-write/src/optimize.rs` 新增 `OptimizeOptions`/`OptimizeReport`：惰性对象 GC、相同间接 stream 去重、无 Filter stream Flate 压缩、object/xref streams 重写，默认 `keep_original_if_larger` 保证输出不增长；4 单测验证压缩/去重/GC、内容保真、禁用步骤与 no-growth。`torcular-engine` 暴露 `Document::preflight`/`optimize` 与类型（edit 8 tests）。CLI 新增 `torcular preflight <file> [--profile] [--json]`（错误数>0 退出 1）与 `torcular optimize <in> --out OUT [--no-gc|--no-dedupe|--no-compress|--no-object-streams|--allow-growth] [--json]`，无 `edit` 构建给出显式 feature 错误；6 个 CLI 集成测试覆盖 JSON/退出码、压缩报告、禁用 flags、以及 `tricky.pdf` 优化前后两页渲染 PNG 逐字节一致且体积不增。Web 新增 `TorcularDocument.preflight(profile?)`/`optimize(options?)`（`@requires edit`，SDK 类型 `PreflightReport`/`OptimizeOptions`/`OptimizeResult`，optimize 要求编辑态句柄），只读句柄通过 `source_size` 仍可预检；web edit 103 tests。验证：write 默认 212 / edit 369+1 ignored、engine 4/8、CLI 默认/edit 全绿（含 preflight_optimize 6）、web 45 / edit 103 / edit+xfa 107 / edit+js-qjs 113、perf-lint 0、sdk-consistency OK（174 facade / 163 default runtime）。保留边界：preflight 是 PDF/A-lite 检查而非完整 veraPDF（本机无 veraPDF，fixture oracle 为预期 code 集）；linearization 输出已由下方条目补齐。
- [x] 线性化 PDF 输出（`edit` optimize 扩展，2026-12-28）：新增 `torcular-write/src/linearize.rs`，按 Annex F 生成首个 linearization parameter dictionary、first-page xref/trailer（`/Prev` 主 xref）、未压缩 primary hint stream（page hint table + shared group table，含正确 bit-packed 布局与 `/S` 偏移）、全部对象、main xref/trailer 及定向 `startxref`；重排对象号并用固定宽度回填 `/L`/`/H`/`/O`/`/E`/`/N`/`/T` 与 xref 偏移，生成确定性 trailer `/ID`；`optimize` 新增 `linearize` 选项（默认关闭，报告 `linearizedOutput`，与 `keep_original_if_larger` 交互时保留原文件则标记 false），CLI 新增 `torcular optimize --linearize`，wasm/SDK 新增 `OptimizeOptions.linearize` 与 `OptimizeReport.linearizedOutput`。验证：`cargo test -p torcular-write --features edit` 372+1 ignored（新增 2 个 linearize 单测 + 1 个 optimize 线性化测试）；CLI `preflight_optimize` 7 tests（含 `--linearize --allow-growth` 解析 hints/内容校验）；`tricky.pdf` 线性化输出经 mutool info/pdfium-dump/poppler/torcular render 打开，pdfium 渲染与原文件逐像素一致（MAE 0.0）；web edit 103 tests 含 linearized 解析校验。保留：为正确性所有对象放在 first-page section（hint 覆盖完整对象集，读取一次线性范围）；第三方完整 linearization 优化器级对象分组仍属可选优化。
- [x] 编辑验收门禁脚本（T13，2026-12-28）：新增 `tools/edit-gates.sh`，一次运行 `torcular-write/engine/web --features edit` 与 CLI 指定集成测试（`preflight_optimize`/`annotate`/`pages`/`signatures`），验证默认构建对 `annotate`/`pages`/`redact`/`preflight`/`optimize`/`signatures --sign` 返回 exit 2 与显式 `built without edit feature` 错误；当 `tools/oracle/pdfium-dump` 可用时生成带 writer AP 的批注文档，torcular/pdfium 双渲染 MAE 门禁 <=0.001（实测 0.000014 = 0.004/255）；`docs/02-acceptance.md` 增加 Edit gate 说明。
- [x] Outline / 书签编辑（`edit` feature，2026-12-28）：新增 `torcular-write/src/outline.rs`：`outline_entries` 返回带对象 id 的书签树（标题/页码/展开状态/样式/颜色/动作/URI/子项），`apply_outline_edits` 支持批量 `add`/`update`/`remove`/`move`（JSON camelCase，page `/Dest [page /Fit]`、URI `/A /S /URI`），保留未触及条目的原始字典键，清除目标时移除 `Dest`/`A`，重排后重建 `Parent`/`Prev`/`Next`/`First`/`Last` 与按展开/关闭语义计算 `/Count`，空树移除 catalog `/Outlines`；校验非法页码、未知 id、移动进自身子树与互斥参数。engine 暴露 `outline_entries`/`edit_outline`；CLI `torcular outline <file> --entries` 输出带 id JSON、`--edit SPEC.json --out OUT.pdf [--incremental] [--json]`（无 `edit` 构建显式 feature 错误）；web 新增 `outlineEntries()`/`editOutline(spec, incremental)` 与 SDK 类型 `OutlineEntry`/`OutlineEdit`/`OutlineEditReport`/`OutlineEditResult`（`@requires edit`）。验证：write 376+1 ignored、engine 9、CLI outline 集成 2 tests（含增量前缀保持与错误路径）、web edit 104、wasm edit check、perf-lint 0、sdk-consistency 176 facade / 163 default runtime。
- [x] P1 附件编辑全链路（`edit` feature，2026-12-28）：`torcular-write/src/attachments.rs` 新增可选 `Attachment::af_relationship`（校验 PDF 2.0 `/AFRelationship` 标准值并写入 filespec）与批量 `apply_attachment_edits`（先删后加/替换，返回 `AttachmentEditReport { added, removed, total, names }`，camelCase JSON）；engine 暴露 `AttachmentEdit`/`AttachmentEditReport` 与 `Document::edit_attachments(remove, add, incremental)`（支持增量保存）；CLI `torcular attachments <in> --add NAME --file PATH --out OUT.pdf [--description] [--mime] [--af-relationship] [--created] [--modified] [--incremental] [--json]` 与 `--remove NAME... --out`，默认构建显式 `built without edit feature` 错误；web 新增 `addAttachment(name, data, options?, incremental?)`/`removeAttachment(name, incremental?)` 与 SDK 类型 `AttachmentEditOptions`/`AttachmentEditReport`/`AttachmentEditResult`（`@requires edit`，数组/Uint8Array 输入、只读句柄拒绝）。验证：write edit 378+1 ignored（新增 AFRelationship/批量报告测试）、engine 10、CLI `tests/attachments.rs` 2 tests（增删/替换/保存载荷/增量前缀/错误路径）、web edit 105、edit-gates 通过、perf-lint 0、sdk-consistency 178 facade / 163 runtime、wasm bundle 15,176,329 bytes。
- [x] P1 页面结构与属性编辑全链路（`edit` feature，2026-12-28）：engine 新增 `insert_blank_page`（前后位置/尺寸+新页号）、`import_pages`（自另一 `Document` 追加，返回新页号）、`set_page_labels`、`set_page_tab_order`、`set_page_action`（`open`/`close` JS，按 1-based 页号转换）、`set_page_transitions`（闭区间 `/Trans`+`/Dur` 设置/移除），均支持全量/增量保存并导出 `PageSelection`；CLI `torcular pages` 新增 `--insert-blank [--before N --width --height]`（打印新页号）、`--import FILE [--pages 1-2]`（连续范围校验、打印导入页号）、`--set-labels FILE.json`（字符串数组，空数组移除）、`--tab-order R|C|S --page N`、`--page-action open|close --page N --script JS|--clear-action`、`--transition TYPE|none [--duration --trans-duration --pages]`；web/SDK 新增 `insertBlankPage`/`importPages`/`setPageLabels`/`setPageTabOrder`/`setPageAction`/`setPageTransitions`（直接返回编辑后字节，句柄不变，`@requires edit`）。验证：engine 11 tests；CLI `tests/pages_edit.rs` 2 tests（插入/导入增量前缀/标签/选项卡/动作/过渡与参数错误 exit 2）；web edit 106 tests；edit-gates 通过、perf-lint 0、sdk-consistency 184 facade / 163 runtime、wasm edit target check 通过、wasm bundle 15,176,329 bytes。
- [x] P1 表单字段编辑 spec 全链路（`edit` feature，2026-12-28）：`torcular-js` 公开 `parse_mutation` 供宿主共用 QuickJS 字段 mutation schema；`torcular-write/src/field_spec.rs` 新增 `FormEditReport`/`parse_form_spec`/`write_with_form_spec`，支持顶层数组或 `{fields, values}`（`fields` 覆盖 add/remove/flags/`/TU`/`/TM`/边框/标注 flags/`MaxLen`/`Q`/`DV`/`DA`/字体/颜色/富文本/选项/导出值/captions/icons/icon_artworks/actions/widgets，`add_field.page` 0-based；`values` 支持对象或 `{name,value}` 数组），经 `form_mutate::write_with_form_state` 同一事务应用 mutation+values+bake appearance，`flatten` 可烘焙页面内容并保持增量前缀；engine 暴露 `FormEditReport` 与 `Document::edit_form_spec(spec, flatten, incremental)`；CLI `torcular forms <in> --edit SPEC.json --out OUT.pdf [--flatten] [--incremental] [--json]`（默认构建显式 `built without \`edit\` feature` 错误）；web/SDK 新增 `editFormSpec(spec, flatten?, incremental?)` 返回 `{bytes, report}` 与 `FormEditReport`/`FormEditResult`（`@requires edit`，只读句柄拒绝）。验证：write edit 380+1 ignored（field_spec 2 tests 含 malformed spec/remove field）、engine 12 tests、CLI `tests/forms_edit.rs` 2 tests（增量/添加/值/删除/flatten/错误）、web edit 107 tests、edit-gates 通过、perf-lint 0、sdk-consistency 185 facade / 163 runtime、wasm edit target check 与 bundle 15,176,329 bytes 通过。
- [x] P1 批注 spec 补全（FreeText/Link/样式编辑，`edit` feature，2026-12-28）：`torcular-write/src/annot_spec.rs` 新增 `freetext`/`free_text` 创建（文本、字号、文字/背景/边框色、边框宽度/样式、不透明度、对齐、flags/author/name/subject 元数据，走 `create_free_text_annotation` 完整外观）；新增 `link` 创建（`uri` 生成 URI 动作，或 `destPage` 生成 `/Dest [page /Fit]`，两者互斥且可拒绝缺目标/0 页码）；`NewAnnotation` 增加 `dest_page`。`edits` 支持 `fillColor`/`fill_color`，FreeText 走 `FreeTextStyleEdit` + `update_free_text_annotation_with_style`（支持 `background`/`borderColor` 置空清除、`fontSize`/`align` 校验并重建 `/AP /N`），markup 的 `rect` 编辑同步更新 `/QuadPoints`，其余受支持类型在样式/几何变化时自动重建外观（`regenerateAppearance` 仍强制）。web `annotate_spec`/CLI `annotate` 共用此 spec（SDK 文档同步）。验证：CLI `tests/annotate_ext.rs` 2 tests（FreeText/Link URI/Dest 创建、FreeText 样式增量编辑、Highlight 自动 AP、互斥/缺目标/非法 align 报错）、web edit 108 tests（新增 FreeText/Link 创建与链接目标读取）；edit-gates 通过。
- [x] P1 页码框（Media/Crop/Trim/Bleed/Art Box）直接编辑全链路（`edit` feature，2026-12-28）：`torcular-write/src/pages.rs` 新增 `set_page_box`（大小写不敏感短名/`*Box` 长名、有限矩形与正宽高校验、零基闭区间越界报错）；engine 暴露 `Document::set_page_box(box, start, end, rect, mode)`（支持增量）；CLI `torcular pages <in> --set-box media|crop|trim|bleed|art --rect L,B,R,T [--pages SPEC] --out OUT.pdf [--incremental]`（连续范围/矩形校验、缺参/非法参数 exit 2）；web/SDK 新增 `setPageBox(box, spec, rect)` 返回编辑后字节（连续 1-based 范围，省略/空为全页，`@requires edit`；`document_box.rs` 独立模块）。验证：engine 13 tests（新增 `page_box_edits_round_trip_through_the_facade`：增量前缀/CropBox/非法 box 与矩形）；CLI `tests/pages_edit.rs` 3 tests（trim 范围、增量 crop 全页、非法矩形/未知 box/非连续范围）；web edit 109 tests（新增 `page_box_edit_round_trips`）；edit-gates 通过、perf-lint 0、sdk-consistency 186 facade / 163 runtime、wasm edit target check 与 bundle 15,176,329 bytes 通过。
- [x] P2 可见签名与签名字段选项暴露（`edit` feature，2026-12-28）：CLI `torcular signatures --sign` 新增 `--contact`、`--name`（新建签名字段名）与 `--rect L,B,R,T`（可见 widget，矩形校验和非法值 exit 2），透传 engine `SignRequest` 既有 `contact`/`rect`/`name`；wasm `TorcularDocument.sign` 新增可选末尾 `options` 对象（`contact`/`name`/`rect`，保持旧 5 参数调用兼容），SDK 新增 `SignFieldOptions` 与文档；可见 widget 仍走既有 PAdES-Baseline 增量签名路径（原文件字节前缀不变）。验证：CLI `tests/signatures.rs` 2 tests（新增可见签名 `Approval`：widget Rect/T、reason/location/contact 回读、签名自验、增量前缀、原测试保留）；web edit 109 tests；wasm edit target check 通过。
- [x] P1 文档级 JavaScript 动作/脚本直接编辑全链路（`edit` feature，2026-12-28）：`torcular-write/src/document_edit.rs` 公开 re-export `DocumentActionEdit`/`DocumentScriptEdit`；engine 暴露同名类型与 `Document::edit_document_actions`/`edit_document_scripts`（分别写 catalog `/AA` 与 `/Names /JavaScript`，支持增量保存）；CLI `torcular js` 新增 `--set-action TRIGGER --script JS` / `--remove-action TRIGGER` / `--set-script NAME --script JS` / `--remove-script NAME` 与 `--out OUT.pdf [--incremental]`（单操作校验、缺失脚本/输出 exit 2；默认构建显式 `built without \`edit\` feature` 错误）；web/SDK 新增 `editDocumentJavaScript(spec, incremental?)`（JSON `{actions:[{trigger,script,remove?}], scripts:[{name,script,remove?}]}`，同一事务应用两类编辑，`@requires edit`，只读句柄拒绝）。验证：engine 14 tests（新增动作/脚本往返与移除）、CLI `tests/js_edit.rs` 2 tests（动作/脚本增量新增/移除、参数错误 exit 2）、web edit 110 tests（新增动作/脚本写入与移除）；edit-gates 通过、perf-lint 0、sdk-consistency 187 facade / 163 runtime、wasm edit target check 通过、bundle 15,176,329 bytes。
- [x] wasm 体积压缩优化（参考 pdfblood 的数据表思路，2026-12-28）：`torcular-content/build.rs` 用 Brotli（release q11 / debug q9）分组压缩 28 个内置字体（Foxit 16 个、Liberation Sans/Serif/Mono 各 4 个）和全部 `data/cmaps/*.bcmap`，`src/bundled.rs` 按需解压后按偏移切片，公共 API/字体/CMap 行为不变；`torcular-js` 将 193,918 字节运行时 JS 移到 `src/runtime.js` 并由 `build.rs` 压缩（约 33 KB），`runtime_js()` 用 `OnceLock` 首次解压；vendored `lopdf` 将 532 KB 的 `Glyph::from_name` 巨型 match 改为紧凑排序字节表二分查找（4,495 个别名，`u16` 累积偏移/码点）并把 4 个内嵌 Adobe UCS2 bcmap 用 `build.rs` Brotli 压缩；`torcular-content` 的 4,327 条 AGL 表同样改为紧凑排序字节表。wasm bundle 15,176,329 → **10,817,862 bytes**（-4,358,467，-28.7%），未裁剪任何功能；验证：content 924 tests、js 25 tests、lopdf check、edit-gates OK（write edit 380+1 ignored、engine 14、web edit 110、CLI suites）、perf-lint 0、sdk-consistency 187/163、wasm edit target check 与 bundle 均通过。
- [x] wasm 进一步压缩与浏览器 JS 运行时编译选项（2026-12-28）：`[profile.wasm-size]` 改为 `opt-level = "z"`（继承 release 的 LTO/单 CGU/strip/panic=abort），`tools/check-wasm.sh --bundle` 改用 `--profile wasm-size` 与 `wasm-opt -Oz --converge`，`README.project.md` 同步；资源构建脚本按 `OPT_LEVEL != 0` 选 Brotli q11/q9。`torcular-content` 不再重复内嵌 4 个 Adobe UCS2 bcmap：vendored `lopdf` 新增 `encodings::cmap::adobe_ucs2_table(name)`，content 的 `adobe_*_ucs2` 从其表转换（保持代理对归一化与既有语义，新增全量等价测试），`content/build.rs` 从 cmap 组排除 4 个文件（约省 100 KB）。`torcular-web` 新增 `js-browser` 可选 feature（wasm32）：无 host callback 时用浏览器全局 `eval`（经 `js_sys::Reflect` 取得函数间接调用）执行自包含 AcroForm/XFA 程序，优先级 host callback > js-browser > js-qjs；`has_js_provider` 反映编译期可用运行时，SDK/文档同步；Node wasm 冒烟验证 `has_js_provider()=true` 且 validate 返回 `beta!`（优化后仅增约 1.5 KB）。验证：content 925 tests（含 lopdf/binary CMap 全量等价）、web 默认 45、js 25、`cargo check` wasm js-browser/default/js-qjs 通过、edit-gates 通过、perf-lint 0、sdk-consistency 187/163；wasm bundle 从 10,817,862 降至 **8,327,038 bytes**（相对最初 15,176,329 为 -45.1%），未裁剪任何功能。
- [x] XFDF 注释导入导出（`edit` feature，2026-12-28）：`torcular-write/src/xfdf/` 保留字段级 `export`/`parse` 兼容 API，新增 `export_document`/`parse_document`/`write_with_xfdf`，`<annots>` 支持 Text/Link/Highlight/Underline/StrikeOut/Squiggly/Square/Circle/Line/Polygon/PolyLine/Ink/Caret/Stamp/FreeText（PDF 点坐标、0-based `page`、颜色/透明度/边框/FreeText DA 与对齐/InkList/线端点/URI，文本与子元素/属性容错解析），按 `/NM` 匹配已有间接注释更新局部键并重建 AP，否则创建；字段与注释在同一 `EditTransaction` 保存（保留增量前缀，`form_mutate::write_with_document_state_info_and_annotations`）。engine/CLI/web `export_xfdf`/`import_xfdf` 默认包含注释，SDK 与 `docs/notes/xfdf.md` 同步，web 旧 fields-only 回归替换为注释往返；content 读取模型补充 line/vertices/strokes/icon/DA/alignment/border-colour。验证：write edit 385+1 ignored、engine 15、web edit 110、CLI `forms_edit` 3、edit-gates 通过。
- [x] XFA 非交错 2 of 5 条码（2026-12-28）：新增 `torcular-content/src/xfa_code2of5.rs` 实现 Standard / Industrial / Matrix 2 of 5（`Code2Of5Variant`，默认 3:1、可 2:1 比，10X quiet zone，纯数字/非空/8192 上限，无自动校验位），按 Acrobat XFA 名称 `code2Of5Standard`/`code2Of5Industrial`/`code2Of5Matrix` 接入 `torcular-xfa` 布局与 `xfa_marks` 绘制/标签，writer-vs-painter 对齐测试；补齐 XFA-2d 全部 1D 条码 backlog。验证：content 933、xfa 196、write edit 385、perf-lint 0；约定与 Zint/BWIPP guard 差异记录于模块与 `p3-gaps`。
- [x] 搜索扩展与 pdfblood 对齐（2026-12-28）：`torcular-layout::SearchPolicy` 新增 `diacritics`（NFD 去组合音标，保留 match_case/whole_word 交互）与 `alternatives`（`a|b` 字面量或，按最长优先、顺序推进），CLI `search` 新增 `--ignore-diacritics` 与 `--any` 并更新 usage；新增 uni 音标/替代项测试。验证：layout 102 tests（其余 128 基线之外新增 2 个）、perf-lint 0。正则仍保持不引入（避免 wasm 体积/语义变化）。
- [x] 参考对齐审计（pdfcraft / pdfblood / xournalpp，2026-12-28）：新增 `docs/notes/alignment-vs-pdfcraft-pdfblood.md`，区分已完成对齐（XFDF 注释、XFA 1D 条码、搜索扩展、既有 edit/preflight/optimize/linearize/annotations/signatures verify/create 等）与剩余缺口（PAdES C/LT/LTA、PDF/A 完整校验/转换、加密写、depth sanitize、a11y 检查器、optimizer 图像管线、XFA-2e/2f/image 边缘、Boa/显式宿主 JS effect、GPU/PSVM/性能残差、pdfblood Markdown/表格/OCR 分诊/批处理、xournalpp UI/笔记格式层）。

- [x] 写时 AES-256 加密（`protect`，`edit` feature，参考 paperbat protect.rs，2026-12-28）：新增 `torcular-write/src/protect.rs`，实现 PDF 2.0 Standard V5/R6（AES-256、随机 256-bit file key、缺失时生成 trailer `/ID`、`ProtectPermissions` 七项权限映射并强制保留 PDF 2.0 可访问位、`encrypt_metadata`、空 user password 仅配 owner password 时允许、加密后立即清零 key 栈缓冲），拒绝已加密输入并返回 `ProtectOptions`/`ProtectReport`；engine 暴露 `Document::protect`；CLI `torcular protect <in> --out OUT.pdf [--user-password|--owner-password] [--no-print|--no-high-quality-print|--no-copy|--no-modify|--no-annotate|--no-form-fill|--no-assemble] [--no-encrypt-metadata] [--json]`；wasm `TorcularDocument.protect({userPassword, ownerPassword, encryptMetadata, permissions})` 返回 `{bytes, report}`，SDK 类型同步；默认（无 `edit`）构建不包含 protect 命令/绑定且 wasm bundle 维持 8,357,326 bytes。签名身份/字段选择保持宿主驱动：CLI 显式参数、wasm 由调用方传入 key/cert/field（后续 PKCS#12 选择将通过 JS 回调，不引入 GUI/MCP）。验证：write edit 399+1 ignored、engine 17、web edit 112、CLI `protect` 3 tests（AES-256 往返/权限/加密输入/非法图像参数）、edit-gates 通过、perf-lint 0、sdk-consistency 189/163、wasm 默认/edit/js-browser check 通过。保留：仅加密未加密输入；解密后重加密需分两步。
- [x] 优化器图像压缩管线（`edit` optimize 扩展，参考 paperbat compress.rs，2026-12-28）：新增 `torcular-write/src/optimize_images.rs`，仅处理 8-bit 普通 Image XObject（跳过 ImageMask、SMask/Mask、自定义 `/Decode`、非 8-bit、小于 64px、非 DeviceRGB 的 Flate/裸流与非 RGB/非灰度 DCT、CMYK JPEG），支持 Flate/裸 RGB 解码、DCT 重编码、可选 `maxImageDimension` 等比 Triangle 下采样（`image` crate jpeg 依赖仅在 `edit` 下启用），仅在新 JPEG 严格更小时替换并更新 Width/Height/ColorSpace/Filter/BPC/Length（清除 DecodeParms）；`OptimizeOptions` 新增 `compress_images`/`image_quality`（默认 75，25..=95）/`max_image_dimension`，`OptimizeReport` 新增 `imagesRecompressed`；CLI `optimize --images [--image-quality N] [--max-image-dim N]`，wasm `optimize` 选项/SDK 类型同步。验证：write 399+1 ignored（含 4 个图像守卫/降采样/默认关闭单测）、CLI `preflight_optimize` 8 tests（新增图像优化 JSON/流字典/尺寸检查与非法参数 exit 2）、edit-gates 通过、perf-lint 0。
- [x] 元数据/隐藏数据清理（`sanitize`，`edit` feature，参考 paperbat sanitize_metadata，2026-12-28）：新增 `torcular-write/src/sanitize.rs`，默认清理 `/Info`、catalog/page XMP `/Metadata`、`/PieceInfo`、`/Names /EmbeddedFiles`、catalog `/AF`、FileAttachment 注释、XFA、catalog/page/对象级 JavaScript（`/AA`、JS `/A`、`/OpenAction`、`/Names /JavaScript`）并可选移除全部注释与 AcroForm（`--remove-annotations`），完整重写后按不可达裁剪对象（排除 xref/object stream 结构对象计数）；`SanitizeOptions`/`SanitizeReport` 经 engine `Document::sanitize`、CLI `torcular sanitize <in> --out OUT.pdf [--keep-metadata|--keep-embedded-files|--keep-xfa|--keep-javascript|--remove-annotations] [--json]`、wasm `sanitize(options?)` 与 SDK 暴露。验证：write 399+1 ignored（新增 3 个 sanitize 单测）、engine 17、web edit 112、CLI `sanitize` 2 tests、edit-gates 通过、perf-lint 0、sdk-consistency 189/163、wasm 检查通过。保留：不处理页面内容/图像/向量与 OCG 复用残留。
- [x] 批注扁平化公开 API（engine/CLI/web/SDK，参考 Xournal++ PDF 导出，2026-12-28）：`torcular-write/src/formfill.rs` 新增 `flatten_annotations`/`flatten_annotations_in_pages`（复用 `flatten_filtered`/`flatten_bounded`，避免构造超大页范围集合）；engine `Document::flatten_annotations(pages: PageSelection, mode: SaveMode)` 返回 `(bytes, flattened)`，1-based 页码越界返回 `InvalidInput` 错误 `page {page} is out of range (1..={page_count})`；CLI `torcular flatten <in> --out OUT.pdf [--pages SPEC] [--incremental] [--json]`（缺 `--out` exit 2，默认构建显式 `built without \`edit\` feature` 错误）；wasm `TorcularDocument.flattenAnnotations(spec?, incremental?)` 返回 `{bytes, flattened}`，SDK 新增 `FlattenResult` 并标注 `@requires edit`；只读句柄拒绝。验证：CLI `tests/flatten.rs` 2 tests（增量前缀、页码范围/越界/缺参）、engine 17、web edit 114、edit-gates 通过、perf-lint 0、sdk-consistency 190/163、wasm 目标检查与 bundle 8,364,818 bytes 通过。
- [x] 无障碍静态检查扩展与 `--strict`（2026-12-28）：`torcular-content/src/a11y.rs` 新增 `A11ySeverity`、`A11yIssue {code, severity, message, page, role}`，`A11yReport` 增加 `title`、`score`（100 − 5·warn − 20·error − info）与 `issue_count()`；7 条稳定 `a11y.*` 规则（language-missing、title-missing、figure-no-alt、heading-skip、table-no-headers、form-field-tooltip、link-no-description），按 (page, code) 排序去重、固定角色/页码；CLI `a11y --json` 输出 title/score/issues，新增 `--strict`（存在 issue 时 exit 1）；wasm/SDK 暴露 title/score/issues 与 `A11yIssue`/`A11ySeverity`。验证：content a11y 3 tests、CLI `a11y` 2 tests（含 strict fixture）、web edit 114、perf-lint 0。保留：自动打标/Alt 文本编辑与完整 32 条规则/HTML 报告未实现（报告型检查）。
- [x] 重绘/清理缩略图（2026-12-28）：`torcular-write/src/redact.rs` 重绘页面时移除 `/Thumb` 流防止缓存预览泄露原始内容，`RedactionReport` 新增 `thumbnails_removed`（wasm/SDK `thumbnailsRemoved`）；`sanitize` 默认移除全部页面 `/Thumb`（`SanitizeOptions.thumbnails`/CLI `--keep-thumbnails` 可保留），`SanitizeReport.removed_thumbnails`（wasm/SDK `removedThumbnails`）与 CLI 摘要同步。验证：write edit 400+1 ignored（新增缩略图重绘测试与 sanitize fixture 断言）、CLI `sanitize` 2、web edit 114、perf-lint 0、sdk-consistency 190/163。
- [x] Type-4 shading 期限与指令预算保护（2026-12-28）：`torcular-content` 新增 `with_content_deadline`（`web-time` 线程局部墙钟期限）与 `Type4StepBudget`（每次 shading 解析累计 100M PostScript VM 指令预算，嵌套作用域取较小值），`ps_vm::run_limited_counted` 统计实际执行步数并扣减预算；`parse_shading` 统一进入预算作用域，type 1 sampled 网格（含宿主 batch executor 按 256 样本分块、VM batch 逐样本与逐样本循环）、type 2/3 stops 循环及 mesh 函数求值在预算耗尽或墙钟超期时中止并返回 `None`（该 shading 不绘制，不再阻塞 display-list 构建）；web 的 `renderRegionWithDeadline`/`renderTileWithDeadline`/`renderRegionWithCancel`/`renderTileWithCancel` 将同一 deadline 同时传入 content。验证：content 937 tests（含墙钟期限病理 Type-4 shading 中止与累计指令预算单测）、web edit 114、perf-lint 0、wasm 目标检查通过。
- [x] 伪重绘审计（faux-redaction audit，参考 PdfCraft audit，2026-12-28）：新增 `torcular-content/src/audit.rs`（`audit_redactions`/`RedactionFinding`/`RedactionFindingKind`/`AuditError`）：基于 display list 绘制顺序与 layout 字形，识别绘制在可提取文本之后的不透明轴对齐填充矩形（WCAG 对比度 <3.0）、未应用的 `/Redact` 注释与可见不透明 `/Square` 注释（隐藏/NoView 跳过），按行/词框覆盖比例判定并报告被覆盖文本；不可解码内容流 fail closed（严格 FlateDecode 校验）。engine 暴露 `Document::audit_redactions`；CLI 新增 `torcular audit <file> [--password PW]`（JSON `{file, findings:[{page,kind,rect,covered_text}], count}`，均有发现时 exit 1，路径错误 exit 2）；wasm 新增 `auditRedactions()`（只读）与 SDK `RedactionFinding`/`RedactionFindingKind`。验证：content 943（audit 6 tests，含伪重绘/浅色/背景/半透明/注释/擦边/已重绘空隙/损坏流）、CLI `audit` 2 tests、web edit 114、edit-gates OK、perf-lint 0、sdk-consistency 191/163、wasm 默认/edit 检查通过。
- [x] PAdES B-T 签名时间戳（2026-12-28）：`torcular-write/src/sign.rs` 新增 `sign_with_timestamp`（通用 CMS 组装 `signer_parts`/`assemble_cms`），以宿主提供的本地 TSA PKCS#8 key + PEM cert 生成 RFC 3161 `TSTInfo`（SHA-256 messageImprint 覆盖签名值、policy `1.2.3.4.1`、固定 serial 1 与签名时间）并作为 `id-aa-signatureTimeStampToken` CMS unsigned attribute 嵌入 SignerInfo；engine `SignRequest` 新增 `tsa_key_pkcs8_pem`/`tsa_cert_pem`（缺一报 InvalidInput），CLI `signatures --sign ... --tsa-key KEY --tsa-cert CERT`（缺一 exit 2），wasm `sign` 选项 `tsaKey`/`tsaCert` 与 SDK `SignFieldOptions` 同步。验证：write sign 7 tests（新增 token 嵌入、用既有 RFC3161 验证器验证签名值 imprint 与篡改失败）、CLI `signatures` 3 tests（新增 TSA 签名与缺参校验）、web edit 114、engine 编译通过。
- [x] PAdES B-LT 验证数据 `/DSS`+`/VRI`（2026-12-28）：`torcular-write/src/sign.rs` 新增 `ValidationData` 与 `embed_validation_data`，把宿主提供的证书（PEM/DER）、OCSP、CRL 作为流写入 catalog `/DSS`（`/Certs`/`/OCSPs`/`/CRLs`），按最后一个签名值的 SHA-1 大写十六进制生成 `/VRI` 条目，合并既有 `/DSS` 内容并以增量更新保存（签名覆盖字节不变，原签名仍验签通过）；engine 暴露 `Document::embed_validation_data` 与 `ValidationData`，CLI `signatures --sign ... [--dss-cert FILE]... [--dss-ocsp FILE]... [--dss-crl FILE]...`（PEM 证书/CRL 自动转 DER）。验证：write sign 8 tests（新增 DSS/VRI 布局、SHA-1 key、增量前缀与签名保持、PEM 证书归一化）、CLI `signatures` 3 tests（TSA + `--dss-cert` 生成并被解析检查 `/DSS`）。保留：B-LTA 文档/归档时间戳与验证端消费 `/DSS` 做离线 LTV 校验。
- [x] PAdES B-LTA 文档时间戳（2026-12-28）：`torcular-write/src/sign.rs` 新增 `add_document_timestamp`，以宿主本地 TSA key/cert 生成覆盖当前完整文件 ByteRange 的 RFC 3161 token，增量追加 `DocumentTimestampN` 隐藏签名字段（`/V /Type /DocTimeStamp`、`/SubFilter /ETSI.RFC3161`），可叠加在签名与 `/DSS` 之后；engine 暴露 `Document::add_document_timestamp`；CLI `signatures <file> --document-timestamp --tsa-key KEY --tsa-cert CERT --out PDF`（也可与 `--sign`/`--dss-*` 组合，顺序为签名→DSS→时间戳；缺 TSA 参数 exit 2）；wasm `addDocumentTimestamp(tsaKey, tsaCert)` 与 SDK 同步。验证：write sign 9 tests（新增时间戳字段创建/验证/篡改、签名叠加文档时间戳双验签）、CLI `signatures` 4 tests（新增文档时间戳及缺参）、web 默认/edit 编译通过。
- [x] 重绘移除区域内矢量路径（2026-12-28）：`torcular-write/src/redact.rs` 新增 `scrub_vector_paths_in_place`，按 CTM/q/Q/路径构造与填充/描边运算符跟踪路径包围盒，将完全位于重绘区域内的已绘制路径（`m/l/c/v/y/re/h` + `S/s/f/F/f*/B/B*/b/b*/n`，非裁剪 `W/W*`）从页面内容流移除；与重绘框重合的路径保留作为幂等保护，裁剪路径与部分重叠路径保持；有改动时重编码内容流并替换 `/Contents`（旧流由可达性清理删除）；`RedactionReport` 新增 `vector_paths_removed`（CLI JSON/文本摘要、web `vectorPathsRemoved`、SDK `EditReport` 同步）。验证：write redact 8 tests（新增区域内路径移除/区域外路径保留与重复重绘幂等）、CLI/redact 报告测试、perf-lint 0。
- [x] 离线 LTV：验证端消费 `/DSS`（2026-12-28）：新增 `torcular-content/src/dss.rs`（`DssData`/`document_dss`）读取 catalog `/DSS` 的 `/Certs`/`/OCSPs`/`/CRLs` 及 VRI 内 `Cert`/`OCSP`/`CRL` 流并去重；`ChainTrust` 新增 `intermediates`/`with_intermediates`/`with_dss`，把 DSS 证书作为中间证书、解析 OCSP/CRL 并接入 `verify_with_trust` 离线吊销校验；engine 新增 `Document::dss_validation_data`；CLI `signatures --trust-store` 自动把文档 `/DSS` 附加到链信任策略，JSON 报告新增 `dss` 计数。验证：content 946（新增 DSS 全局/VRI 去重读取、空 DSS、`with_dss` CRL 吊销测试）、CLI `signatures` 4、perf-lint 0、sdk-consistency 192/163。
- [x] 签名时间戳验证结果（2026-12-28）：`torcular-content/src/signature.rs` 的 `verify_with_trust` 解析 CMS unsigned attributes 中的 `id-aa-signatureTimeStampToken`，以既有 RFC3161 验证逻辑核验 token 对签名值的 messageImprint 与 CMS 签名，并在 `SignatureVerification` 新增 `signature_timestamp_verified`/`signature_timestamp_error`/`signature_timestamp_signer_sha256`；CLI `signatures --json` 与 wasm `SignatureInfo`/SDK 同步暴露。验证：write sign 9 tests（B-T 签名报告 `Some(true)`、普通签名 `None`）、CLI `signatures` 4（JSON 时间戳验证为 true）、content 签名/链测试、web edit 114。
- [x] XFA CMYK/YCCK JPEG 图像（2026-12-28）：XFA painter `paint_image` 将 4 分量 JPEG SOF 识别为 `ImageColorSpace::Cmyk` + DCT（渲染端已支持 Adobe CMYK/YCCK 反转与 CMYK→RGB）；writer `embed_jpeg` 对 `PixelFormat::CMYK32` 写入 `/ColorSpace /DeviceCMYK` 的 DCTDecode XObject 而非跳过；新增 `tests/fixtures/xfa_image/cmyk.jpg`（2x2 Adobe CMYK JPEG）；content 测试验证 painter 直接传入原始 JPEG 并渲染为红/绿/蓝/白四色块，write 测试验证写入 DeviceCMYK DCT 且字节保真。验证：content 947、write edit 测试、perf-lint 0。
- [x] 归档时间戳链与 LTV 状态（2026-12-28）：`torcular-content/src/signature.rs` 新增 `ArchiveTimestamp`/`ArchiveTimestampChain`/`archive_timestamp_chain` 与 `SignatureVerification.timestamp_time`，逐个校验 `ETSI.RFC3161` 文档时间戳、ByteRange 覆盖严格递增及 TSTInfo 时间非递减；engine 暴露 `Document::archive_timestamp_chain`；CLI `signatures --json` 增加顶层 `archive_timestamps` 与每个签名 `ltv { level, ready, dss_present, archive_chain_valid }`（level 按 B-B/B-T/B-LT/B-LTA/invalid 推导）。验证：write sign 9 tests（双文档时间戳链覆盖递增/时间有效）、CLI `signatures` 4 tests（文档时间戳 LTV level B-LTA 与链有效）、perf-lint 0。

- [x] 重绘矢量路径边界裁剪（2026-12-28）：`torcular-write/src/redact.rs` 在移除完全落入重绘区域的矢量路径之外，对与重绘区域部分相交的已绘制路径生成 even-odd 补集裁剪（外框多边形减去每个相交区域，经逆 CTM 变换到路径用户空间），用 `TorcularRedactionClip` marked-content 包裹原路径与绘制算子并在绘制后 `EMC Q` 收尾，重复重绘检测到标记后不再嵌套裁剪以保持幂等；与重绘框重合的路径继续保留；`RedactionReport` 新增 `vector_paths_clipped`（CLI JSON/文本 `clipped`、web `vectorPathsClipped`、SDK `EditReport` 同步）。验证：write redact 9 tests（新增跨界路径裁剪/区域外红色保留/区域内白色覆盖/二次重绘不新增裁剪与像素不变）、edit-gates 通过、perf-lint 0、sdk-consistency 192/163、wasm 默认/edit 检查与 bundle 8,387,396 bytes 通过。

- [x] 结构树 Alt 文本编辑（2026-12-28）：新增 `torcular-write/src/tagging.rs`（`AltTextEdit { page, mcid, alt }`、`AltTextReport { updated }`、`apply_alt_text_edits`/`write_with_alt_texts`），通过页面 `/StructParents` 与 `/StructTreeRoot /ParentTree /Nums` 解析 MCID 对应的 `/StructElem` 对象并设置或移除 `/Alt`（非 ASCII 用 UTF-16BE 十六进制文本串），支持增量保存与原文件前缀保留；engine 暴露 `Document::set_alt_texts` 与 `AltTextEdit`/`AltTextReport`；CLI `torcular structure <in> --set-alt PAGE:MCID=TEXT`（可重复）/`--remove-alt PAGE:MCID` `--out OUT.pdf [--incremental] [--json]`，缺 `--out`/非法目标/未知页码 MCID 返回 exit 2，默认构建调用显式 `built without \`edit\` feature`；wasm 新增 `setStructureAltText(spec, incremental?)`（JSON `[{page,mcid,alt}]`，`alt:null` 删除）与 SDK 声明。验证：write tagging 3 tests（设置/删除/增量前缀/越界报错）、CLI `tests/tagging.rs` 1 test（设置/移除/缺参/非法规格与 tree 回读）、edit-gates 覆盖、perf-lint 0、sdk-consistency 193/163、wasm 默认/edit 检查通过。

- [x] 部分覆盖图像像素重绘（2026-12-28）：`torcular-write/src/redact.rs` 新增 `redact_partial_image_pixels`/`redact_image_stream`，在原有完全覆盖图像移除之外，对与重绘区域部分相交的轴对齐 8-bit `DeviceGray`/`DeviceRGB`/`DeviceCMYK` 且无 `/Decode`/`/DecodeParms`、`FlateDecode` 或裸流的 Image XObject，按 CTM 逆映射区域到像素行列并将覆盖像素清零（Flate 流重压缩、更新 `/Length`）；新增 `RedactionReport.image_pixels_redacted`（CLI JSON `image_pixels_redacted`/文本 `image_pixels`、web `imagePixelsRedacted`、SDK `EditReport` 同步）。验证：write redact 10 tests（新增 4x4 图像部分覆盖仅左列清零、其余列保留红色、二次重绘不新增清除）、perf-lint 0、sdk-consistency 193/163、wasm edit 检查通过。

- [x] 表格网格提取与 CSV/Markdown 输出（2026-12-28）：`torcular-content` 根重新导出 `page_rules`；CLI `torcular tables` 改用 `finish_page()` 获取 display list 并提取矢量规则，调用 `grid_from_rules_and_text` 生成 `TableGrid`，无规则时以行基线聚类与段/字形 x 间距聚类回退列；按单元格收集 `SourceRun`/字形文本，`--json` 记录新增 `grid {rows, columns, cells}`，新增 `--csv` 与 `--markdown`（与 `--json` 互斥，冲突 exit 2）。验证：CLI `tests/tables.rs` 1 test（JSON 单元格、CSV、Markdown 表头与分隔行、参数冲突）、perf-lint 0。

- [x] 无障碍 HTML 报告输出（2026-12-28）：CLI `torcular a11y <file> --html OUT.html` 生成自包含 HTML 报告（语言/标题/评分/无 Alt 图形计数/问题表含严重度、1-based 页码、规则码、角色与消息/结构树嵌套列表，全字段 HTML 转义）；`--html` 可与 `--strict` 组合（有 issue 时 exit 1），缺路径/写文件错误 exit 1；usage 同步。验证：CLI `tests/a11y.rs` 新增 HTML 报告测试（doctype、评分表、问题码、结构树、strict 退出码），`cargo test -p torcular-cli --test a11y` 3 tests 通过。

- [x] 文本文档 Markdown 输出（2026-12-28）：CLI `torcular text <file> --markdown` 新增独立 Markdown 文档模式（与 `--json/--map/--blocks/--chunks` 互斥，冲突 exit 2），按页面解析 layout、`build_paragraphs_full` 与 `page_rules`：标题按正文众数尺寸映射 `#/##/###`，列表/代码/题注/公式段落用 Markdown 语法，表格用规则/无规则回退网格渲染为 Markdown 表格，页间 `---` 分隔，跳过 Header/Footer/Abandon 段落；`--pages`/位置页码过滤沿用。验证：CLI `tests/tables.rs` 新增 `text_markdown_outputs_tables_and_rejects_mode_conflicts`，`cargo test -p torcular-cli --test tables` 2 tests 通过。

- [x] 自动打标基线（2026-12-28）：`torcular-write/src/tagging.rs` 新增 `apply_auto_tag`/`write_with_auto_tag`（`AutoTagReport { pages_tagged, elements_created }`），为未打标文档建立 `/StructTreeRoot`（`/Document` 元素 + 每页 `/P` 元素，`/ParentTree /Nums` 按 `/StructParents` 映射，每页内容以新增前缀/后缀内容流包裹 `/Document <</MCID 0>> BDC ... EMC`，原内容流保持不变），设置 catalog `/MarkInfo /Marked true`，已打标文档幂等返回 0；engine 暴露 `Document::auto_tag` 与 `AutoTagReport`；CLI `torcular structure <in> --autotag --out OUT.pdf [--incremental] [--json]`（缺 `--out` exit 2，默认构建显式 `built without \`edit\` feature`）；wasm `autoTag(incremental?)` 与 SDK 同步。验证：write tagging 4 tests（增量前缀、`/StructParents`、内容流包裹、幂等）、CLI `tests/tagging.rs` 2 tests（自动打标可生成 structure/a11y 报告、重复打标 0、缺参）、perf-lint 0、sdk-consistency 194/163、wasm edit 与默认 CLI 检查通过。

- [x] 文本批量目录与 JSONL 输出（2026-12-28）：CLI `torcular text` 支持目录输入（排序遍历目录内文件逐个提取，遇到首个失败返回对应退出码）与 `--jsonl` 输出（与 `--json` 互斥，冲突 exit 2；每条行记录一行紧凑 JSON 并附加 `file` 字段，单页/多页懒加载与 eager 路径统一）；usage 同步。验证：CLI `tests/tables.rs` 新增 `text_jsonl_and_directory_batch_emit_one_record_per_line`（单文件 JSONL 字段、目录双文件批次、`--json --jsonl` 冲突），`cargo test -p torcular-cli --test tables` 3 tests 通过。

- [x] 文本标准输入批处理（2026-12-28）：CLI `torcular text -` 从 stdin 读取 PDF 字节，经 `Document::open_with` 直接解析并按既有单页/多页输出路径处理（`--json`/`--jsonl`/纯文本/`--map` 等；`--markdown` 对 stdin 显式 exit 2），JSONL 记录 `file` 字段为 `<stdin>`；usage 更新为 `<file|->`。验证：CLI `tests/tables.rs` 新增 `text_reads_pdf_bytes_from_stdin`（管道写入 PDF、JSONL 字段与文本断言、`--markdown` 拒绝 exit 2），`cargo test -p torcular-cli --test tables` 4 tests 通过。

- [x] PS VM PostScript 域错误可捕获（2026-12-28）：`torcular-content/src/ps_vm.rs` 在非 Type4（PostScript）模式下对 `div`/`idiv`/`mod` 除零、`sqrt` 负数、`ln`/`log` 非正数、`atan(0,0)` 以及 `repeat` 负计数返回 `VmError::RangeError`，由 `stopped` 捕获并压入 true；Type4 shading 模式保持原有宽松钳制/回退语义不变。验证：`cargo test -p torcular-content --lib ps_vm::tests` 65 tests 通过（新增 `postscript_domain_errors_raise_and_are_catchable_by_stopped` 覆盖 7 类错误）。

- [x] 目录 JSONL 并行 `--jobs`（2026-12-28）：`torcular text <dir> --jsonl --jobs N` 使用 `thread::scope` 分块并行提取各文件记录（每线程独立解析文档与字体缓存，结果汇总后按排序文件顺序输出，错误按文件顺序报告），`--jobs` 非正整数 exit 2，`--jobs` 在非目录/非 jsonl 模式忽略；usage 更新。验证：CLI `tests/tables.rs` 新增 `text_directory_jsonl_supports_parallel_jobs`（两文件并行输出覆盖与排序、`--jobs 0` exit 2），`cargo test -p torcular-cli --test tables` 5 tests 通过。

- [x] 表格标准输入提取（2026-12-28）：CLI `torcular tables -` 从 stdin 读取 PDF 字节，经 `Document::open_with` 解析并复用既有表格网格/CSV/Markdown 输出路径；解析失败 exit 1；usage 更新 `<file|->`。验证：CLI `tests/tables.rs` 新增 `tables_reads_pdf_bytes_from_stdin`（stdin 输出 JSON 含 grid 与 code postal、损坏输入 exit 1），`cargo test -p torcular-cli --test tables` 6 tests 通过。

- [x] 快速分诊命令 `inspect`/`--look`（2026-12-28）：CLI 新增 `torcular inspect <file> [--look] [--json]`，输出版本/大小/页数/标题/加密标记（原始字节 `/Encrypt` 检测）/是否打标/是否 XFA；`--look` 逐页统计文本字符数、非空行数、图像数量并给出 `scanLikely`（有图像且有效文本字符 <20）与 `scannedPages` 汇总，支持 JSON 与纯文本输出，缺文件参数 exit 2、文件/解析错误 exit 1。验证：CLI `tests/inspect.rs` 1 test（basicapi 逐页统计与纯文本输出、a11y fixture tagged=true、无文件 exit 2、不存在文件 exit 1）、perf-lint 0。

- [x] 表格目录批处理与 JSONL 输出（2026-12-28）：`torcular tables <dir>` 按排序遍历目录内文件并逐个提取，新增 `--jsonl` 每张表输出一行编译紧凑 JSON `{file, page, table}`（含 `file` 字段，stdin 为 `<stdin>`），与 `--json/--csv/--markdown` 互斥（冲突 exit 2）；usage 更新。验证：CLI `tests/tables.rs` 新增 `tables_directory_jsonl_batches_files_and_rejects_conflicts`（双文件目录输出、`file` 集合、grid 内容、`--jsonl --csv` exit 2），`cargo test -p torcular-cli --test tables` 7 tests 通过。

- [x] 无障碍静态规则扩展（2026-12-28）：`torcular-content/src/a11y.rs` 新增 6 条规则：`a11y.marked-missing`（catalog `/MarkInfo /Marked true` 缺失，warning）、`a11y.bookmarks-missing`（无 `/Outlines /First`，info）、`a11y.tabs-missing`（页无 `/Tabs /S`，info 按页）、`a11y.table-no-rows`（Table 无 TR，warning）、`a11y.table-row-no-cells`（TR 无 TD/TH，warning）、`a11y.list-no-items`（L 无 LI，warning）；支持间接引用解引用，规则仍按 (page, code) 排序去重并计入 score。验证：content a11y 3 tests（更新期望规则码与 score=57 断言）、CLI `a11y` 3 tests（含 HTML 报告与 strict）通过。

- [x] 无障碍规则继续扩展（2026-12-28）：`a11y.rs` 新增 `a11y.script`（catalog/page JavaScript 动作存在，warning，role Script）与 `a11y.timed-response`（页面存在 `/Dur` 或 `/Trans` 计时切换，info 按页）两条规则，共 15 条静态规则；验证：content a11y 4 tests（新增脚本/计时切换单测，旧断言不变）、CLI `a11y` 3 tests 通过。

- [x] 无障碍规则再扩展（2026-12-28）：`a11y.rs` 新增 `a11y.annotation-untagged`（注释对象未被结构树 `/OBJR` 引用，warning，按页/子类型）与 `a11y.table-irregular`（表格多行 TR 的 TD/TH 数量不一致，warning），共 17 条静态规则；验证：content a11y 4 tests（更新期望规则码与 score=52 断言）、CLI `a11y` 3 tests 通过。

- [x] 无障碍规则再扩展 3 条（2026-12-28）：`a11y.rs` 新增 `a11y.nested-alt`（Figure 嵌套于 Figure，warning）、`a11y.heading-first`（首个标题不是 H1，info）、`a11y.list-item-body`（LI 缺少 LBody，warning），共 20 条静态规则；验证：content a11y 4 tests 通过、CLI `a11y` 3 tests 通过。

- [x] 无障碍规则扩展至 22 条（2026-12-28）：新增 `a11y.permission-flag`（加密文档权限未授予 accessibility extraction 标志，warning）与 `a11y.navigation-links`（Link 注释无 `/A` 与 `/Dest`，warning，按页）；验证：content a11y 4 tests（更新规则码与 score=47 断言）、CLI `a11y` 3 tests 通过。

- [x] 无障碍规则扩展至 25 条（2026-12-28）：新增 `a11y.tagged-content`（结构树无任何 MCID 内容引用，warning）并按注释类型细分未打标警告为 `a11y.tagged-form-fields`（Widget，role Form）、`a11y.tagged-multimedia`（Movie/Sound/Screen/RichMedia）与 `a11y.annotation-untagged`（其余）；验证：content a11y 4 tests（更新规则码与 score=42 断言）、CLI `a11y` 3 tests 通过。

- [x] 无障碍规则扩展至 28 条（2026-12-28）：`structure.rs` 解析 `/A /Summary` 到 `StructureElement.summary`/`A11yNode.summary`；`a11y.rs` 新增 `a11y.table-summary`（Table 缺少 `/Summary`，warning）、`a11y.formula-no-alt`（Formula 无 Alt/ActualText，warning）、`a11y.image-only`（所有页面无文本操作符且有图像操作符，warning）；验证：content a11y 4 tests（score=37 断言更新）、CLI `a11y` 3 tests、`cargo check -p torcular-web --features edit` 通过。

- [x] 无障碍静态规则补齐 32 条（2026-12-28）：`a11y.rs` 新增 `a11y.alt-text-associated`（有 Alt 但元素子树无页面内容）、`a11y.alt-text-hides-annotation`（有 Alt 且子树包含注释对象引用）、`a11y.table-row-placement`（TR 父节点非 Table/THead/TBody/TFoot）、`a11y.table-cell-placement`（TD/TH 父节点非 TR），共 32 条规则；验证：content a11y 4 tests、CLI `a11y` 3 tests 通过。

- [x] 逐页失败退出码（2026-12-28）：`torcular text`（`emit_text_pages` 单页/多页路径）与 `torcular tables` 记录选中页成功/失败数：失败页仍打印 warning 并继续，但当所有选中页均失败时打印 `all N selected page(s) failed` 并 exit 1；全部成功或部分成功维持 exit 0。验证：CLI `cargo check -p torcular-cli`、现有 `tests/tables.rs` 7 tests 与 `tests/tagging.rs` 等通过。

- [x] SVG 旋转/斜切图像导出（2026-12-28）：`torcular-display-svg` 的 `Ctx::image` 不再跳过旋转或斜切图像（`b`/`c` 非零），而是把图像单位方形与页面矩阵组合为 SVG `transform="matrix(a b c d e f)"` 并输出 `<image x=0 y=0 width=1 height=1>`，保留 opacity/blend 属性；普通轴对齐图像沿用原绝对定位输出。验证：`cargo check -p torcular-display-svg` 与 CLI `--test svg` 通过。

- [x] XFA TIFF 预测标记子采样 YCbCr 兼容（2026-12-28）：`xfa_image_decode.rs` 对 `Subsampling != (1,1)` 的 YCbCr 不再因 Predictor!=1 报错，而是与 libtiff 行为一致地忽略 Predictor 标记继续按 MCU 原始字节解码；新增 fixture `tests/fixtures/xfa_image/ycbcr420_predictor.tif`（ycbcr420.tif 增加 Predictor=2 tag）与单测 `tiff_predictor_tag_on_subsampled_ycbcr_is_ignored_like_libtiff` 断言解码结果与基线一致。验证：`cargo test -p torcular-content --features image-tiff --lib xfa_image_decode::tests::tiff_predictor_tag` 通过。

- [x] 自动打标图像页语义化（2026-12-28）：`tagging.rs` 新增 `page_text_and_image` 扫描页面内容流与 `/Resources /XObject`，对无文本操作符且有图像 `Do`/BI 的页面生成 `/S /Figure` 结构元素（其余仍为 `/P`），保持 `/Document` 根、每页 marked-content 包裹与幂等语义；新增单测 `auto_tag_uses_figure_for_image_only_pages` 验证图像页输出 Figure。验证：write tagging 5 tests 通过。

- [x] 加密输入重保护（2026-12-28）：`torcular-write/src/protect.rs` 新增 `protect_document(Document, input_bytes, options)` 拆分加密逻辑；engine `Document::protect` 对用密码/密钥打开的加密文档直接取已解密图重保护（新密码/权限，一步完成），未加密输入仍走原 `protect`；CLI `protect` 复用 `--password` 输入口令并更新 usage。验证：write protect 6 tests（新增 `decrypt_then_protect_changes_the_password`）、CLI protect 4 tests（新增 `protect_can_decrypt_and_reprotect_an_encrypted_input`，旧空密码重保护断言更新）、perf-lint 0。

- [x] XFA TIFF FillOrder=2 支持（2026-12-28）：`xfa_image_decode.rs` 新增 `decode_tiff_fill_order2`，对 FillOrder=2 的 8-bit Gray/RGB/Palette 与 1/2/4-bit Gray 读条带/解码压缩后逐字节位反转再展开（条带偏移/字节数/压缩复用 `tiff_chunk`）；新增 fixture `rgb_fillorder2.tif`（rgb.tif 数据位反转 + FillOrder=2 tag）与单测 `tiff_fill_order_two_rgb_decodes_like_lsb_first` 验证与基线一致。验证：`cargo test -p torcular-content --features image-tiff --lib xfa_image_decode::tests::tiff_fill_order_two` 通过。

- [x] XFA TIFF PlanarConfiguration=2 支持（2026-12-28）：`xfa_image_decode.rs` 新增 `decode_tiff_planar`，对 PlanarConfiguration=2 的 8-bit Gray/RGB/Palette 按条带逐平面解码（支持 Predictor=2 行差分与 FillOrder=2 位反转），再交错为 RGB/Gray；新增 fixture `planar_rgb.tif`（LZW+Predictor=2 平面 RGB）与单测 `tiff_planar_rgb_decodes_like_rgb_fixture`。验证：`cargo test -p torcular-content --features image-tiff --lib xfa_image_decode::tests::tiff_planar_rgb` 通过。

- [x] XFA ICCBased 图像转换（2026-12-28）：XFA painter `PaintedImage` 增加 `icc`，JPEG 经 `embedded_icc(Dct)`、PNG 经 `png::Info.icc_profile` 解析后写入 `ImageData.icc`；XFA writer `embed_jpeg` 对带 ICC profile 的 JPEG 新增 `/ICCBased` profile stream（`/N` 按 Gray/RGB/CMYK）并输出 `ColorSpace [/ICCBased ref]`。验证：content `paints_inline_jpeg_with_embedded_icc_profile` 通过；`cargo check -p torcular-write --features edit`、write `cmyk_jpeg_is_embedded_as_device_cmyk_dct`、perf-lint 0 通过。

- [x] XFA PNG ICCBased 写入（2026-12-28）：`xfa_pages.rs` 的 `embed_png` 读取 `png::Info.icc_profile` 并传给 `embed_raw_image`，有效 profile 生成 `/ICCBased` profile stream（Gray `/N 1`、RGB `/N 3`）并写 `ColorSpace [/ICCBased ref]`；raster 路径传 `None` 保持 DeviceGray/DeviceRGB。验证：`cargo check -p torcular-write --features edit,image-png` 通过。

- [x] XFA-2f 字体别名补充（2026-12-28）：`xfa_page.rs::xfa_typeface_alias` 增加 `MyriadPro-Light`/`MyriadPro-Semibold`/`MyriadPro-LightIt`/`MyriadPro-SemiboldIt`/`MinionProSmBd`（归一化键）→ `Liberation Serif`，与 pdfium POSIX XFA 字体表一致；验证：`cargo check -p torcular-content` 通过。

- [x] XFA TIFF FillOrder=2 扩展与模块拆分（2026-12-28）：`xfa_image_decode/tiff_edges.rs` 抽出 `decode_tiff_planar`/`decode_tiff_fill_order2`（主文件降至 1762 行满足 ARCH006），FillOrder=2 新增 Gray16、RGB16（按字节序取高字节）、CMYK8、GrayA8、RGBA8 支持（拆 alpha 通道）；新增 fixture `gray16_fillorder2.tif` 与单测 `tiff_fill_order_two_gray16_matches_lsb_first`。验证：content edge_tests 4 tests 通过、perf-lint 0。

- [x] XFA TIFF 内嵌 ICC profile（2026-12-28）：`DecodedImage` 增加 `icc: Option<Vec<u8>>`，TIFF 解码读取 tag 34675（≥20 字节）并在 planar/fillorder2 路径继续传递；painter 经 `IccProfile::parse` 挂到 `ImageData.icc`，writer `embed_raster` 传给 `embed_raw_image` 写 `/ColorSpace [/ICCBased ref]`；新增 `gray8_icc.tif` / `gray.icc` fixture 与 3 个测试（解码器、painter、writer）。验证：content edge_tests 5 tests、painter TIFF ICC 测试、write TIFF ICC 测试通过；perf-lint 0。

- [x] PS VM 域错误 Ghostscript 对拍启用（2026-12-28）：PS VM 域错误（div/mod/idiv 除零、sqrt 负数、ln 负数、atan(0,0)、负 repeat 次数）已匹配 Ghostscript，`gs_diff.rs` 将 `known_gap_domain_errors_match_ghostscript` 改为 `domain_errors_match_ghostscript` 并移除 ignore；`stopped` 保留栈上先前操作数（与 Ghostscript 一致），比较改为只比对栈顶结果；剩余 1 个忽略项为字符串 save/restore 参考差异。验证：`cargo test -p torcular-content --test gs_diff` 11 passed / 1 ignored、perf-lint 0。

- [x] PS VM 域/类型错误与位移边界对齐（2026-12-28）：PostScript 模式新增 `idiv`/`mod`/`bitshift` 非整数操作数 TypeMismatch、`exp` 非有限结果（0^-1、负底数小数指数、溢出）RangeError，并将 `bitshift` 改为 i64 语义（shift ≥64 返回 0，负右移算术扩展）；扩展 `gs_diff.rs` 域错误用例与 `large_bitshift_counts_match_ghostscript`。验证：content ps_vm 283 tests、gs_diff 12 passed / 1 ignored、perf-lint 0。

- [x] 自动打标注释结构元素（2026-12-28）：`apply_auto_tag` 为页面 `/Annots` 中的注释生成 `/StructElem`（Widget→Form、Link→Link、其余→Annot），`/K` 写入 `/OBJR`（`/Obj`+`/Pg`）并设置注释 `/StructParent` 与 `/ParentTree` 条目、`ParentTreeNextKey`，页面元素 `/K` 合并 MCR 与注释元素引用；新增 write 测试覆盖 Link/Widget 的 StructParent、OBJR、a11y 未打标注释告警消除。验证：write tagging 6 tests（含 edit feature）、perf-lint 0。

- [x] LTV 等级按签名时间戳与归档覆盖修正（2026-12-28）：CLI `signatures --json` 的每签名 `ltv` 由固定优先级改为：仅当存在签名时间戳（或字段本身为 `ETSI.RFC3161` 文档时间戳）才进入 B-T；B-LT 要求签名时间戳 + `/DSS`；B-LTA 还要求归档时间戳链有效且存在已验证归档时间戳覆盖该签名/时间戳的 ByteRange 末端，新增 `ltv.archive_covers_signature` 字段，`ltv.ready` 要求 `/DSS` 存在且归档覆盖。新增 CLI 测试覆盖 B-B→B-T→B-LT→B-LTA 全链路。验证：CLI signatures 5 tests、perf-lint 0。

- [x] XFA TIFF Planar 扩展（2026-12-28）：`decode_tiff_planar` 新增 RGB16（按文件字节序取高字节）、CMYK8、GrayA8、RGBA8（拆分 alpha）、Gray16 支持，并按位深处理 16-bit Predictor=2 水平差分；新增 fixture `planar_rgba.tif`、`planar_rgb16.tif`、`planar_cmyk.tif` 与单测 `planar_rgba_cmyk_and_rgb16_decode`。验证：content edge_tests 6 tests、perf-lint 0。

- [x] PS VM 字符串区间/搜索操作符（2026-12-28）：`execute_name` 新增 PostScript 模式 `getinterval`、`putinterval`（字符串/数组，越界 RangeError）、`search`、`anchorsearch`（成功 post/match/pre/true 或 post/match/true，失败原串/false），与 Ghostscript 行为对齐；新增 `string_interval_and_search_operators_match_ghostscript` 与错误用例。验证：`cargo test -p torcular-content --test gs_diff` 13 passed / 1 ignored、perf-lint 0。

- [x] PS VM 字符串构造与 cvi/cvr 字符串解析（2026-12-28）：PostScript 模式新增 `string`（分配零字节字符串，越界 RangeError），`cvi`/`cvr` 接受字符串去空白后解析数值（非法/空/布尔类型抛 TypeMismatch），保留 Type4 宽松路径；新增 `string_constructor_and_conversions_match_ghostscript` 对拍。验证：gs_diff 14 passed / 1 ignored、ps_vm 65 tests、perf-lint 0。

- [x] wasm/SDK 签名验证暴露完整 LTV 状态（2026-12-28）：`verify_signatures*` 每个 `SignatureInfo` 新增 `timestampTime`、`ltvLevel`（B-B/B-T/B-LT/B-LTA/invalid）、`ltvReady`、`dssPresent`、`archiveChainValid`、`archiveCoversSignature`，与 CLI LTV 判定一致；SDK `torcular.d.ts` 同步。验证：`cargo check -p torcular-web --target wasm32-unknown-unknown`、`sdk-consistency` OK（194/163）。

- [x] 自动打标语义标题/段落（2026-12-28）：`tagging.rs` 对页面内容流按 `BT…ET` 文本块重写为带 `/H1`/`/H2`/`/H3`/`/P` 标记内容（按相对正文主字号比例判定，正文主字号按 show 操作计数取众数），页面元素作为容器持有子结构元素并映射 `/ParentTree` 各 MCID；无文本页仍保持前缀/后缀包裹，原始流语义不变；新增 `auto_tag_marks_headings_and_paragraphs_as_semantic_elements` 测试验证 H1/P 角色、MCID 标记与 a11y。验证：write tagging 7 tests、CLI tagging 2 tests、perf-lint 0。

- [x] 自动打标列表语义（2026-12-28）：`rewrite_text_blocks` 提取文本块内 `Tj`/`TJ`/`'`/`"` 字符串，识别项目符号与数字编号列表项，将连续列表项重写为 `/LBody` 标记内容并在结构树生成 `/L → /LI → /LBody` 嵌套（`/ParentTree` 各 MCID 指向 LBody），与标题/段落同级；新增 `auto_tag_groups_list_items_under_list_and_lbody` 测试。验证：write tagging 8 tests、CLI tagging 2 tests、perf-lint 0。

- [x] 自动打标混合页图像 Figure（2026-12-28）：`rewrite_text_blocks` 识别页面 `/Resources /XObject` 中 `/Subtype /Image` 的 `Do` 与内联 `BI` 操作，在文本页为每个图像操作包裹 `/Figure <</MCID n>> BDC … EMC` 并生成 Figure 结构元素（纯图像页仍保持整页 Figure 粗粒度路径）；新增 `auto_tag_marks_image_xobjects_as_figures_on_text_pages` 测试。验证：write tagging 9 tests、perf-lint 0。

- [x] 自动打标表格语义（2026-12-28）：`rewrite_text_blocks` 跟踪文本行位置（`Tm`/`Td`/`TD`/`T*`/`TL`），按相同 baseline 分组行、列 x 对齐（±8pt）检测至少 2 行 × 2 列的对齐文本网格，生成 Table→TR→TH（首行）/TD 结构元素、`/A <</O /Table /Summary (Auto-tagged table)>>` 与 `/TH`/`/TD` 标记内容；新增 `auto_tag_marks_aligned_cells_as_table_structure` 测试验证角色与 a11y 表格规则全通过。验证：write tagging 10 tests、CLI tagging 2 tests、perf-lint 0。

- [x] PS VM 集合索引严格校验（2026-12-28）：PostScript 模式 `get`/`put` 对字符串/数组索引要求有限、整数、非负，负索引/越界/小数索引抛 RangeError（Type4 保持克隆/忽略宽松路径）；新增 `collection_index_errors_match_ghostscript` 差分测试。验证：gs_diff 15 passed / 1 ignored、ps_vm 65 tests、perf-lint 0。

- [x] PS VM `cvi` 64 位范围对齐（2026-12-28）：PostScript 模式 `cvi` 改为 `value.trunc()` 保留大整数（不再截断到 i32），与 Ghostscript 64 位整型行为一致；补充 `1e10 cvi`、`(2147483648) cvi`、`(-2147483649) cvi`、`1e15 cvi` 对拍。验证：gs_diff 15 passed / 1 ignored、ps_vm 65 tests、perf-lint 0。

- [x] PS VM `cvn` 字符串转名（2026-12-28）：PostScript 模式新增 `cvn`（字符串→Name，非字符串 TypeMismatch），与 `load` 等名字操作衔接；补充 `(x) cvn load` 对拍及类型错误用例。验证：gs_diff 15 passed / 1 ignored、ps_vm 65 tests、perf-lint 0。

- [x] PS VM `concatstrings` 二元拼接（2026-12-28）：按 Ghostscript 实际签名实现 `string1 string2 concatstrings → string`（非字符串 TypeMismatch），补充长度/字符读取与错误对拍。验证：gs_diff 15 passed / 1 ignored、ps_vm 65 tests、perf-lint 0。

- [x] PS VM 比较运算与 null 字面量对齐（2026-12-28）：PostScript 模式 `eq`/`ne`/`gt`/`ge`/`lt`/`le` 扩展支持字符串（字节字典序比较与相等）、Name/Bool 的相等性、Null 相等性、混合类型 eq/ne 返回 false/true（有序比较混合类型 TypeMismatch）；新增 `null` 字面量；Type4 保持数值路径；新增 `comparison_operators_match_ghostscript` 差分测试。验证：gs_diff 16 tests 通过（15 passed / 1 ignored）、ps_vm 65 tests、perf-lint 0。

- [x] PS VM 构造器计数校验（2026-12-28）：PostScript 模式 `dict`/`array` 计数要求有限、整数、非负，负值/小数抛 RangeError；`string` 复用 count 校验；补充对拍错误用例。验证：gs_diff 16 passed / 1 ignored、ps_vm 65 tests、perf-lint 0。

- [x] PS VM 栈操作数校验（2026-12-28）：PostScript 模式 `copy`/`index`/`roll` 计数与 shift 要求有限整数（负值/小数抛 RangeError），`index` 越界抛 RangeError，`0 n roll` 改为 no-op；新增对拍错误与零 count 用例。验证：gs_diff 16 passed / 1 ignored、ps_vm 65 tests、perf-lint 0。

- [x] PS VM `repeat` 计数校验（2026-12-28）：PostScript 模式 `repeat` 计数要求有限整数，非整数/负值抛 RangeError（Type4 保持截断）；补充 `1.5 repeat` / `-1 repeat` 对拍。验证：gs_diff 16 passed / 1 ignored、ps_vm 65 tests、perf-lint 0。

- [x] PS VM `aload`/`astore`（2026-12-28）：PostScript 模式新增 `aload`（数组展开后再压回数组）与 `astore`（从栈顶取 n 个元素按序写入 n 长数组并压回数组），非数组/不足栈元素抛 TypeMismatch/StackUnderflow；新增长度/读取/错误对拍。验证：gs_diff 16 passed / 1 ignored、ps_vm 65 tests、perf-lint 0。

- [x] GPU 填充矩形像素对齐修复（2026-12-28）：`torcular-gpu` 移植 CPU/pdfium `snapped_fill_rect` 规则，对非描边、非 `rect_aa`、无 glyph 的轴对齐填充矩形按设备像素取整并直接提交设备空间矩形，解决亚像素细线/表格边框被 4x MSAA 丢失（Path ops 墨迹比 0.528→1.000）；全语料 SSIM：a11y_160f 0.8760→0.9913、alphatrans 0.9937→0.9965、cmykjpeg 0.9965→0.9959、模板页 12/17 达标，min 0.9473（blendmode）；新增 `gpu_snaps_unstroked_subpixel_fill_rectangles_like_cpu` 回归测试。验证：gpu render tests、ssim 全语料、perf-lint 0。

- [x] GPU 混合模式与图片栅格对齐全（2026-12-28）：(1) `render` 改为透明页面底再按 CPU `flatten_over_white` 合成白底，符合 PDF 页组透明背景语义；(2) 所有非 Normal 混合模式统一走 backdrop shader（修正 Overlay 分支应按 backdrop 判定；修复混合在透明底上错误）；(3) 独立 resample 图片 base 与 /SMask 并移植 pdfium 16.16 定点两遍 stretch（`stretch_weights`/`stretch_rgba`），在设备分辨率合成 alpha；(4) 图片整数外框按 CPU 的 snap+floor/ceil 定位并修正 1px 偏移。全语料 SSIM：13/17 ≥0.995（blendmode 0.9950、cmykjpeg 0.9992、freeculture 0.9840、a11y 0.9914；剩余非达标 nonisolated_blend_smask 0.9669、perf_transparency_alpha 0.9679）。验证：GPU render 3 tests、全语料 SSIM、perf-lint 0。

- [x] GPU 软蒙版混合、发丝线与凸多边形解析覆盖对齐（2026-12-29）：(1) `Cmd::SoftMask` 携带 blend，非 Normal 软蒙版先在独立透明缓冲应用遮罩再走 backdrop 混合 shader（nonisolated_blend_smask 0.9669→0.9975，全非 Normal 路径均已对齐）；(2) 发丝线描边改为在片段着色器按 tiny-skia FreeType 定点算法逐列/逐行复算覆盖（26.6 端点、主/次轴斜率 16.16、首列/行起始值 clamp 递推、越界裁剪到 outset(-1px) 矩形与子 clip 过滤、Unix/Windows 端点等边界细节），笔宽/变换长度 ≤1px 的描边与 CPU 逐像素一致；(3) 凸多边形填充通过 storage buffer 传半平面方程，片段着色器做像素方形 Sutherland-Hodgman 解析面积覆盖（含 bbox 外扩 1.5px 与序列化参数），非凸/曲线/超 20 边回退常规 tessellation。全语料 SSIM：15/17 ≥0.995（perf_transparency_alpha 0.9679→0.9953、blendmode 0.9950、nonisolated 0.9975、alphatrans 0.9965；剩余 a11y 0.9914、freeculture 0.9840）；新增 `gpu_matches_cpu_on_exact_hairlines_and_convex_fills` 回归测试。验证：GPU render 4 tests、全语料 SSIM、perf-lint 0。

- [x] PS VM/JIT `repeat` 运行时校验与模运算有界展开扩展（2026-12-29）：(1) `ps_jit` 的静态栈运行时 repeat 与动态栈 repeat 路径统一在 PostScript 模式校验计数（有限、整数、非负，否则返回 EVAL_ERROR_RANGE 并弹出操作数，Type4 保持 0/小数截断 clamp）；修复此前动态 image 循环测试因 PostScript 负 repeat 校验缺失/测试输入失败的问题；(2) `bounded_mod_alternatives` 按 256 choice 上限扩展为 PostScript 除数 ≤128（2n-1 值）、Type4 ≤255（n+1 值），新增除数 100/128 运行时 image 字段 VM/JIT 对拍用例。验证：ps-jit 91 eval + 27 fuzz 全通过、perf-lint 0。

- [x] PS JIT 运行时算术域错误与栈操作校验对齐（2026-12-29）：`ps_jit` 运行时 PostScript 模式补齐：`div`/`idiv`/`mod` 除零返回 `EVAL_ERROR_RANGE`；`idiv`/`mod` 非整数操作数返回 `EVAL_ERROR_TYPE`；`exp` 非有限结果、`sqrt` 负数、`ln`/`log` 非正数、`atan(0,0)` 返回 `EVAL_ERROR_RANGE`；运行时 `copy`/`index`/`roll` 的计数/位移要求有限整数（`index` 越界、`roll` 计数越界与 `copy` 栈不足返回 `EVAL_ERROR_RANGE`），Type4 保持 clamp/no-op；新增 PostScript/Type4 对拍断言。验证：ps-jit 91 eval + 27 fuzz 全通过、perf-lint 0。

- [x] GPU 图像 ICCBased 解码对齐（2026-12-29）：`torcular-gpu` 新增 `apply_image_icc`，在 Raw/DCT/JPX 解码后按 `IccProfile::Rgb`/Gray/CalRgb（默认 intent 0、Bpc::Default）执行与 CPU `decode_image_rgba` 相同的 profile 转换，并在独立 SMask/普通 decode 路径统一应用；freeculture.pdf SSIM 0.9840→1.0000（逐像素与 CPU 一致）。全语料 SSIM：16/17 ≥0.995，仅剩 a11y tiny-glyph AA 0.9914。验证：GPU render tests、全语料 SSIM、perf-lint 0。

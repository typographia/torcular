# Reference alignment: PdfCraft / pdfblood / Xournal++

状态日期：2026-12-29

> 2026-12-28 的完整证据表已归档到 `docs/notes/archive/alignment-vs-pdfcraft-pdfblood-archive-2026-12-29.md`；本文件保留压缩后的已完成/未完成 checklist，并与 `docs/notes/TODO.md` 同步。

## 参考范围
- [x] 行为参考：PdfCraft（Rust Acrobat/edit stack）、pdfblood（read-only extraction CLI）、Xournal++（annotation/note 参考）。
- [x] 明确排除：3D/PRC、OCR、measure/compare/Bates、完整 PDF/A authoring、print imposition、编辑器 UI、宿主凭据库。

## 已完成对齐（压缩）
### 写入、编辑、注释与表单
- [x] Table extraction grids、ruleless fallback、JSON/CSV/Markdown 输出。
- [x] XFDF 字段与 15 类注释 import/export、`/NM` 更新或创建与增量保存。
- [x] XFA 1D 条码全家族（含 Standard/Industrial/Matrix 2 of 5）与 XFA CMYK JPEG。
- [x] Search 扩展：diacritic-insensitive、`a|b` 与几何命中。
- [x] 写时 AES-256 protection（Standard V5/R6）与权限/ID/EncryptMetadata 支持。
- [x] Optimizer 图像管线（JPEG recompression/downsampling）与 preflight/linearization。
- [x] Sanitize metadata/XMP/PieceInfo/附件/XFA/JavaScript/批注/AcroForm/缩略图。
- [x] Public flatten API（CLI/web/SDK）与 OCG/annotation `/OC` 兼容。
- [x] Redaction：文本/批注/覆盖向量路径/部分图像像素/缩略图清理、faux-redaction audit 与报告。
- [x] Page 操作、编辑事务、注释模型/AP 再生、字段编辑与 tagged writeback。

### Accessibility 与结构
- [x] A11y 32 条规则、score/issues、CLI `a11y --html` 与结构 `/Alt` 编辑。
- [x] Coarse/heuristic auto-tagging（标题、列表、表格、Figure、注释引用）。
- [x] Structure tree parse、MCID/glyph 关联、block 语义与 tagged writeback。

### 签名、LTV 与加密
- [x] PAdES B-B/B-T/B-LT/B-LTA、RFC3161 签名/文档时间戳与 archive timestamp chain。
- [x] `/DSS` + `/VRI` 离线验证、ChainTrust、OCSP/CRL、LTV 状态在 CLI/wasm 暴露。
- [x] 加密读取：Standard RC4/AES-128/256、PubSec RSA/OAEP/ECDH/ECMQV/KEK/PWRI/AES-GCM/CCM/Camellia。
- [x] 缺失公钥/PubSec 特殊 CMS 约束的诊断与拒绝路径。

### XFA 静态/动态与 AcroForm JS
- [x] XFA 静态 layout/painter/writer 多页、pageArea、重复实例、表格、barcode 与图像嵌入。
- [x] XFA 图像 ICC/CMYK/YCCK、TIFF 多数格式与 FillOrder/planar/predictor 边缘。
- [x] 动态 XFA JS/FormCalc 有界运行时、字段覆盖、日期/财务/时区函数与 SOM 写回。
- [x] AcroForm JS 对象模型（doc/app/page/field/widget/OCG/动作/图标/水印）与 qjs/browser/host provider。
- [x] Overprint/渲染安全、固定打印与注释 OCG/打印控制边缘。

### pdfblood 与 Xournal++
- [x] Markdown/read/`--look` triage、目录/批量（目录/stdin/JSONL/CSV）与表格提取。
- [x] Xournal++ 注释模型/AP/XFDF/OCG 读取与 flatten 对齐；应用层 UI/历史/笔记格式按非目标处理。

### 引擎、GPU、PS VM/JIT 与性能
- [x] GPU SoftMask blend modes、透明 page backdrop、基础/SMask pdfium 固定点拉伸。
- [x] GPU analytic hairline strokes（tiny-skia/FreeType 固定点算术）与 convex polygon analytic fill。
- [x] GPU image `/ICCBased` 解码（freeculture 1.0000），GPU 语料 SSIM 16/17 ≥ 0.995。
- [x] PS VM/JIT 错误语义：repeat/modulo/算术域错误/stack 操作校验与 PostScript/Type4 区分。
- [x] PostScript strings/intervals/search/anchorsearch/concatstrings/aload/astore/cvi/cvr 等收口。
- [x] Ghostscript 差分、fuzz、bounded runtime modulo 变体与 64-bit bitshift 语义。
- [x] Type-4 shading deadline/budget、bounded memory、渲染取消与 cache 优化。
- [x] 按用户决策退出 ORT-Web / 发行版原生 ORT 通道目标，OCR 与版面模型由宿主按需直连。
- [x] PP-DocLayoutV4 纯 wasm 独立推理模块：仅 int8 `.tlm`（q4 已废弃）、SIMD/relaxed-SIMD、F(4,3)/F(2,3) Winograd、分块 1x1/stride-2 GEMM、relaxed-SIMD int8·uint7 点积（deform head FP32）与向量化 attention/Linear/量化；WebGL2 自动加速后端（1x1/3x3/general f32 卷积含 relu/silu 融合与空间分块、bottleneck 融合 sum+silu、链式 1x1 双卷积、CspBlock 整块 GPU 流水线+分段输入直传、GPU 常驻 backbone 流水线含 depthwise 5x5 与跨 stage pinned 纹理直连（stems→stage0→stage1→stage2→stage3）、stage2 depthwise block 串联、stage0 block 尾接 stage1 depthwise downsample、stage1 block+stage2 downsample 与 stage2 dw chain+stage3 downsample 双输出融合、encoder_input_proj[0..2] 并入 stage1 双输出/stage2 dw chain 双输出/stage3 dw block、decoder_input_proj[0..2] 并入 fpn/pan CspBlock 输出投影（csp_block params 37，省 2 次调用/800，320 精度优于旧路径）、s2r 闭包 A+0.5A²+0.25A³ GPU 两 pass（`tl_webgl2_s2r_closure`，替代 CPU 两次 300³ matmul，省 ~13ms Chrome / ~10ms FF）、query_pos_head 双层融合为单次 GPU MLP（非 4 倍数输入列零填充，省每层 CPU qp0+传输）、preprocess f32 lerp 与 encoder_states 分块转置优化、fpn raw 输出 hold 为 pinned 矩阵纹理直供 downsample conv3x3（matrixToAtlas 转 atlas，免 20.5MB 往返）、pan raw 输出 hold+读回供第二个 downsample conv3x3、lateral conv1x1 hold+GPU upsample2x+CspBlock 输入分区 handle（COPY_ROWS 拷贝，fpn_blocks[0] 输出 hold-only 直供 lateral[1]）、lateral 输出 hold-only handle 直供 pan_blocks fpn_data 分区 B（handleB 输入）、encoder_head 整段 GPU 流水线（token-major 上传+mask、GEMM+LayerNorm+score head+token max，target 由 GPU gather 取回，encoder_states 纹理直接 pin 给 cross-attn 复用）、整条 stems GPU 流水线（含 maxpool+concat 分块 atlas；输出可 hold 为 pinned 纹理直供 stage0 block 输入免读回重传）、GPU 自注意力流水线、GPU MLP 流水线（含 bbox head 复用）、直接 token-major Linear（含 rows%4≠0 填充输出）、双 Linear 共享输入融合、deformable value 采样+output_proj 融合、独立 depthwise GPU 路径、Linear GEMM、uniform/FBO/权重缓存、wasm 侧 atlas/权重重排、激活纹理默认 RGBA16F（decoder/attention/Linear/MLP/encoder pin 保 FP32）、纹理池、CPU 回退；Firefox 因 GL 传输路径较慢使用 64M Linear 阈值、Chrome 32M），Linux Chrome 800≈0.53–0.54s（480≈0.21–0.23s、320≈0.15–0.22s）、Firefox 800≈0.90–1.04s（480≈0.38–0.42s、320≈0.26–0.35s），同 engine warm 重复推理 Chrome≈0.29s / Firefox≈0.49–0.52s；单 JSON 请求响应，warp roll 已对齐。

## 剩余缺口（未完成）
### 渲染、GPU 与 DisplayList
- [x] 记录 GPU 路径为 opt-in 非门禁（16/17 ≥0.995；`a11y_160f` 0.9914 保留，CPU 为规范后端，见 `known-differences.md`）。
- [x] 为 SVG 导出器补齐旋转/斜切 image、mask、pattern、shading 的 warning 输出。
- [x] 记录 progressive/multi-scan DCT 内存边界（分量扫描完成后立即转 u8 并释放 i16 系数面；未完成分量保留系数面）。
- [x] 记录 1/8 以下 JPEG 缩放边界（1/8 以下走 cap 后处理 box downsample，非无损）。
- [x] 优化 ICC LUT 未命中（unique photo colours）及 float/CMYK-group links 的 8-bit memo 缓存。
- [x] 记录 linearization grouping 决策（Annex F 单组第一页段覆盖全部对象，多组分组可选未实现）。
- [x] 确认分数步长平铺为 accepted reference difference（按 spec `/XStep` 的 `tile_origin`）。
- [x] 确认 DisplayList 1-bit stencil 边界（CPU slice 5 已实现；GPU stencil 残余为 opt-in 测量项）。
- [x] 保持 shading raster cap 513×513（当前无扩大需求）。

### PS VM / JIT 与文本层
- [x] 保持 JIT bounded image dictionary 边界（无界字段/opaque `Unknown` 走 host-decoder fallback 或 VM）。
- [x] 将 bounded stack-shape 分析扩展到 16 shapes / 512 depth 以上（32 shapes / 2048 depth）。
- [x] 实现非 2 的幂 PostScript modulo 与任意运行时算术的 JIT 路径。
- [x] 确认运行时 `define_font` 保持 VM-only。
- [x] 记录 Form/Type3 帧缓存边界（单次调用有界 LRU 64/256，不跨页/文档共享）。
- [x] 记录 CTM-anchored pattern/shading/soft-mask 缓存决策（按调用独立 key，无跨调用变体缓存）。
- [x] 扩大 Ghostscript 差分与 fuzz 覆盖，并收敛唯一 ignored 的 `string save/restore` 参考差异（显式双端断言并记录于 known-differences）。
- [x] 收敛 PubSec 剩余项为显式诊断边界（非 NIST 曲线/其他 KARI/PBKDF2 非 `specified` salt 明确报错）。
- [x] 实现 AcroForm `buttonImportIcon` 的文件路径图标导入/替换。
- [x] 将 AcroForm `page-word quads` 从 word 级轴对齐框补成字级几何。
- [x] 移植全局 `saveLastChar` 语义，修复远距离空白 glyph 导致 `>>` 与 `endobj` 丢空格的问题。

### 写作、编辑、优化与安全
- [x] 清理脱敏后残留的 layer/OCG 复用对象。
- [x] 为已加密输入提供解密→脱敏/清理→重加密的一步闭环。
- [x] 在 optimizer 中实现 content stream fragment merging。
- [x] 在 optimizer 中实现 thumbnail 与 alternate-image 丢弃。
- [x] 在 optimizer 中实现 per-object space accounting。
- [x] 让 optimizer 支持重新加密并优化已保护输入。
- [x] 记录 tagged writeback 剩余边界（multi-MCID/部分翻译 MCID 回退 untagged；dual clone 保持 untagged）。

### PDF/A 与签名
- [x] 记录 veraPDF 完整 PDF/A 校验环境边界（仅 lite audit；完整校验为可选宿主集成）。
- [x] 为 wasm 签名路径增加 PKCS#12 身份/证书链与宿主 JS callback（`signWithPkcs12`/`signWithIdentityProvider`/`SignOptions.chain_pem`）。

### XFA 与动态表单
- [x] 实现 XFA-2e 绝对定位 repeated instance 内部跨页分页。
- [x] 补齐 XFA-2e 嵌套 repeat、实例内拆分及跨页表格表头重复。
- [x] 补齐剩余 XFA typeface（Myriad/Minion 之外）的度量别名。
- [x] 支持 XFA-2f 多列布局列内 item/fixed-h 拆分。
- [x] 支持 XFA-2f decimal tab stop 识别非 ASCII 小数点。
- [x] 实现 XFA TIFF planar/predicted chroma-subsampled YCbCr 解码。
- [x] 决定并实现 XFA TIFF `TransparencyMask` 的显示支持（1=透明、0=不透明，显示为黑色 + alpha）。
- [x] 将 XFA 图像的 CMYK/YCCK JPEG 与 ICCBased 转换从 PDF image path 扩展到 XFA decoder。
- [x] 补齐动态 XFA FormCalc 剩余语法：`do` 块、跨脚本函数定义、暂不支持的编码（复核已具备）。
- [x] 处理 XFA 多页 TIFF/动画 GIF 仅首帧的既有边界（明确记录为限制，与 pdfium frame-0 一致）。

### 翻译、排版与 pdfblood
- [x] 实现 0.5 em 标点压缩（punctuation compression）。
- [x] 扩展竖排检测以支持未带 `vertical` 标志的多字形竖排行。
- [x] 将 `tools/tex-formula-render.py` 接入 `PlaceholderRender::Formula` 并完成公式渲染门控。
- [x] 记录 pdfplumber 兼容开关决策（不移植 pdfblood quirk 集，按 ISO/pdfium 与 `--order` 模式）。
- [x] 完成外部 OCR provider 的最终宿主接入约定与 CDM 公式质量门控（见 `analysis-import.md`）。

### 查看器、平台与运维
- [x] 记录 GUI-3 边界（GPUI shell 为 opt-in 开发工具，项目未实现该交互层；浏览器 viewer 以 DOM overlay 覆盖）。
- [x] 记录 PERF-8 决策（可选；cap 路径已用 1/8 IDCT，更深缩放保留 1/8+box downsample）。
- [x] 记录 Boa provider 决策（不引入 Boa 依赖；qjs/browser/host provider 覆盖）。
- [x] 完成 wasm worker 跨线程取消的宿主机/UI 绑定（`SharedArrayBuffer`/`Atomics` cancel + deadline 回退）。
- [x] 记录 npm 发布与原生打包前置条件（打包资产就绪；registry 凭证缺失 ENEEDAUTH）。
- [x] 记录 ≥100h fuzz campaign 边界（工具就绪、约 4.5h 记录；长时运行需外部持续环境）。

### 待验证/调研项（非引擎特性）
- [x] 记录 `FPDF_NewXObjectFromPage`/`ImportNPagesToOne` 为外部验证项（需完整 pdfium 构建）。
- [x] 记录 `EPDFLayer_SaveDelta` 为外部验证项（需完整 pdfium 与 Chrome/Acrobat/pdftoppm 对照环境）。
- [x] 记录 pdfium `GenerateContent` 保真验证为外部验证项（需完整 pdfium 构建）。
- [x] 记录 `FPDFFont_RegisterMemFont`/`FPDFText_SetPositions` 为外部验证项（需完整 pdfium 与 harumi 对照环境）。

# TODO

状态日期：2026-12-29

> 历史明细已归档到 `docs/notes/archive/TODO-archive-2026-12-29.md`；本文件只保留压缩后的 nested checklist（已完成 `[x]` / 未完成 `[ ]`）。相关清单见 `docs/notes/alignment-vs-pdfcraft-pdfblood.md`、`docs/notes/reader-todo-and-arch-todo.md`、`docs/04-roadmap.md`。

## 已完成（压缩）

### 基础、规格与工程
- [x] 建立 workspace、核心 crate、CLI、Allium 规格与参考集工作流（`refs/` + `local/` + `tools/refresh-refs.sh`）。
- [x] 建立解析/渲染 fuzz 目标、持续 fuzz campaign 脚本、语料回流与常驻 timer 配置。
- [x] 建立性能门禁 `tools/perf-lint.sh`、SDK 一致性 `tools/sdk-consistency.py`、wasm 体积门禁与 T7 canonical raster manifest。
- [x] 建立已知差异登记 `tools/known-differences.toml`、raster/text/XFA/translate 门禁与截图回归资产。
- [x] 完成参考对齐审计（PdfCraft / pdfblood / Xournal++）并补充大量调研笔记（layout、table、OCR、veraPDF、PDFium 等）。

### 语法、解析与文档模型
- [x] 支持 PDF 1.7/2.0 对象、xref 表/流、对象流、过滤器、增量更新与损坏恢复。
- [x] 支持页面树继承、页框（Crop/Media/UserUnit）、旋转、页面标签、命名目标和 outline。
- [x] 支持 `/Info`、XMP metadata、附件、书签、链接、可选内容（OCG/OCMD）与文档级结构树。
- [x] 支持 RC4、AES-128、AES-256 与 Adobe.PubSec 读取（含 PKCS#8/PKCS#12、OAEP、ECDH/ECMQV、KEK/PWRI、Camellia、AES-GCM/CCM）。
- [x] 支持加密写时保护（PDF 2.0 Standard V5/R6 AES-256）且默认拒绝加密输入的编辑写回。
- [x] 支持流式/Range 数据源、惰性对象读取、线性化 hint 与 needed-ranges。
- [x] 支持 Tagged PDF 结构树、MCID 关联、结构边界切块与 `structure` 查询。

### 字体、文本与布局
- [x] 支持 simple/Type0/Type3 字体、Type1/Type1C/CFF/TrueType、预定义 CMap、ToUnicode 与回退解析。
- [x] 支持字形轮廓、glyph bitmap、Type1 `seac`、CFF 组合字符、W2 竖排与标准字体 CID 映射。
- [x] 支持 FreeType 替换字体、CJK 别名、系统/打包字体、数学/TeX 字形名与可选 TrueType hinting。
- [x] 支持文本 run/line/block 分组、阅读顺序、bidi、竖排、合成空格与行/字符 item 模型。
- [x] 支持文本搜索策略（大小写、整词、范围、变音符、`a|b`）、命中几何与跨 run 短语搜索。
- [x] 支持行级/块级/字符级 layout JSON、source spans 与翻译 map（v1/v2）。

### 内容解释、CPU 渲染与图像
- [x] 完成内容流解释器、图形状态、路径、clip、颜色空间、渐变/网格 shading、Form XObject 与 pattern。
- [x] 完成透明组/软蒙版/混合模式、溢出与状态恢复语义、OCG 可见性与标注 appearance 渲染。
- [x] 实现解析式覆盖 AA、矩形 snap、精确路径/图像/字形渲染并登记参考差异。
- [x] 支持 JPEG/JPEG 2000/JBIG2/CCITT/Brotli/Flate/LZW/ASCII 等过滤器与内联图像。
- [x] 支持 PNG/JPEG/JPEG 2000/JBIG2/CCITT/TIFF/BMP/GIF 多格式解码、mask/SMask、ICC 与色彩转换。
- [x] 完成 XFA 图像解码（TIFF FillOrder/planar/predictor/YCbCr/CIELab/ITULAB/palette/ICC-embedded 等边缘）。
- [x] 实现图像面积/像素上限、解码预算、缓存与取消/期限传播。
- [x] 完成 CPU 性能优化：tile 直绘、图像 LRU、页面 display-list 缓存、流式解释、字典 interning、8-bit 快路径等。
- [x] 完成多线程分带渲染、瓦片取消、DCT 分级/条带解码与 ICC/字体缓存优化。

### 写作、编辑、注释与安全
- [x] 完成 full/incremental writer、对象流/xref 流、线性化输出、内容流编辑与签名保留。
- [x] 完成 `edit` 可选构建 feature，默认构建不携带编辑依赖/绑定并同步 SDK 声明。
- [x] 完成页面操作（导入/合并/拆分/提取/删除/旋转/重排）、编辑事务与增量保存。
- [x] 完成注释模型与 AP 生成：Highlight/Underline/Strikeout/Squiggly/Square/Circle/Line/Polygon/PolyLine/Ink/FreeText/Caret/TextStamp。
- [x] 完成 AcroForm 填充/扁平化/字段编辑与 XFDF 字段+注释双向导入导出。
- [x] 完成批注创建/编辑/删除、外观再生、`/InkList`、FreeText 样式与缩略图失效。
- [x] 完成 redaction：文本/批注/覆盖图形删除、部分向量路径裁切、部分图像像素擦除、缩略图清理、未引用 layer/OCG 清理与假 redaction 审计。
- [x] 完成 sanitize：metadata/XMP/PieceInfo、附件、XFA、JavaScript、批注、AcroForm、缩略图清理。
- [x] 完成 optimize/preflight：GC、流去重、压缩、图像 JPEG 重压缩/下采样、页 `/Contents` 片段合并、页缩略图与图像 `/Alternate` 丢弃、per-object 空间统计报告、无增长回退与 PDF/A lite audit。
- [x] 完成签名创建/验证：PAdES-B-B/B-T/B-LT/B-LTA、RFC3161 时间戳、DSS/VRI、链校验、OCSP/CRL、LTV 状态与 archive timestamp chain。
- [x] 完成 faux-redaction 审计、Type4 shading deadline/instruction budget 与多媒体/注释安全边界。

### 无障碍、标签与 JS/XFA
- [x] 完成 32 条 `a11y.*` 静态规则、报告/评分、CLI `a11y --html` 与 `/Alt` 编辑。
- [x] 完成 heuristic auto-tagging（标题/列表/表格/Figure/注释引用）与 tagged writeback。
- [x] 完成 AcroForm JavaScript 对象模型（doc/app/page/field/widget/OCG/动作/页框/图标/水印等）与 qjs/browser/host provider 路径。
- [x] 完成动态 XFA 有界 FormCalc/JS：生命周期、字段写回、条码/图像/布局、时区/日期/财务函数、SOM 路径与显式触发 API。
- [x] 完成 XFA 静态布局/渲染：pageArea、重复实例、表格、条码、字体继承、M3a 控件与分页 writer。
- [x] 完成 `xfa-write` 多页 PDF writer、XFA 图像嵌入（JPEG/PNG/BMP/GIF/TIFF）与 ICC 传递。
- [x] 完成 JS 沙箱限制、无网络/文件默认边界与显式 effect 宿主接口约定。

### 翻译、版面分析与 OCR 接口
- [x] 完成 overlay/in-place/reflow/dual 翻译模式、reflow 断行、字体测量/替换、fit/collision QA 与 verify 回读。
- [x] 完成翻译语义 IR、Association 表、跨栏合并、溢出补页、克隆页链接与 bimap/map v2。
- [x] 完成 CJK 禁则、数字/单位绑定、框扩展策略、RTL/竖排 unsupported_layout 与翻译 QA。
- [x] 完成 rustybuzz shaping/TJ 输出（opt-in shaped measure）、TeX 公式占位与渲染检查工具链。
- [x] 完成 PP-DocLayoutV3/native layout-head、DocLayNet 覆盖门禁与 `LayoutAnalysis` 契约。
- [x] 完成 OCR 外部 provider 接口、GLM-OCR 部署记录与版面/表格/文档结构抽取能力。
- [x] 按用户决策退出 ORT-Web / 发行版原生 ORT 通道目标，并保留外部 OCR provider 的宿主直连边界。
- [x] 完成 PP-DocLayoutV4 纯 wasm 推理 crate `torcular-layout-wasm`：仅 int8 `.tlm`（q4 已废弃）与导出器、SIMD128/relaxed-SIMD/scalar 后端、F(4,3)/F(2,3) Winograd 与分块 1x1/stride-2 GEMM、relaxed-SIMD `i8x16·u7x16` 点积（1x1/stride-2/value_proj，4×2 寄存器分块，逐位置激活量化，deform head 保持 FP32）、向量化注意力/Linear/量化、单 JSON/协议帧请求与 JS 客户端/`detectPage`；warp roll 已对齐；800×800 约 6.7–7.4s、320×320 约 1.6s（relaxed-SIMD），simd128 回退约 10.9s，native AVX2 约 7.0s；800 精度较 f32 最大分数差 ~0.007。
- [x] 新增 WebGL2 后端（默认自动启用，`webgl2:false` 可关闭），按浏览器传输特性分路径优化：1x1/3x3/general f32 卷积着色器（int8 权重着色器内反量化、relu/silu 融合、通用 kernel/stride/pad/dilation、通道 padding 与大空间分块、纹理/FBO 池与权重缓存）、bottleneck 融合 sum+silu、链式 1x1 双卷积、CspBlock 整块 GPU 流水线（conv1→3 bottleneck→conv2+残差，仅 1 次 upload/readback）、GPU 常驻 backbone 流水线（stage0/1 3x3 层直接写 concat atlas、agg0/agg1 留 GPU；stage2/3 增加 depthwise 5x5 着色器、1x1+depthwise 链与残差 add 均在 GPU 内完成，`tl_webgl2_backbone_block` / `tl_webgl2_backbone_dw_block`；整链跨 stage 纹理常驻：stems→stage0→stage1(dual)→stage2 dw chain(dual)→stage3 每步输出 hold 为 pinned 矩阵纹理直接作为下一步输入 handle（P[40]/P[55]/extra[8] + hold 参数），省 5.1+5.1+2.56MB 往返，任一步校验/调用失败由 `backbone_chained` 整体回退原路径；A/B msH 约降 12–20ms Chrome / 35–50ms Firefox，msD2 亦降）、GPU 自注意力流水线（q/k/v 投影、QK^T score、softmax 统计、value 加权与 out 投影全部在 GPU 内，单次调用覆盖 AIFI seq625 与 6 层 decoder self-attn seq300，`tl_webgl2_self_attention`）、独立 depthwise GPU 路径（`tl_webgl2_depthwise`，覆盖 backbone 的 3×3 stride2 downsample，阈值 4M MAC）、Linear GEMM（阈值 Chrome 32M / Firefox 64M MAC，小 Linear 留 CPU）；GPU 融合 deformable value 采样+投影（`pinEncoderMatrix` 固定 encoder_states 纹理一次，12 点×4 邻域采样后直接投影输出 300×256 context，替代 6 次全序列 value GEMM 与 192MB 读写）。Firefox 的 WebGL readPixels/texSubImage2D 传输路径比 Chrome 慢 3–5 倍（GPU 计算同速），因此保留 64M Linear 阈值；backbone 流水线在 32M 阈值下对 Chrome 同样净省约 200ms（此前被 64M 阈值掩盖），现对所有浏览器启用。1x1 对齐权重直接上传（getWeightsGen fast path 免 JS 重排）、FBO 完整性检查全局缓存只做一次、统一缓存 `getUniformLocation`（249 处）；新增 GPU MLP 流水线（fc1→relu/gelu→fc2 融合，`tl_webgl2_mlp`，ATT_PROJ 着色器复用支持激活）、直接 token-major Linear 路径（`tl_webgl2_linear_direct`，支持 rows%4≠0 的填充输出与小 token Linear，如 enc_score_head/decoder 投影/bbox_embed）、双 Linear 共享输入融合（`tl_webgl2_linear_pair`，覆盖 cross-attn offsets/weights 与 order head）、bbox head 两层复用 MLP 流水线（enc/decoder）、cross-attn `output_proj` 并入 deformable 采样投影流水线；整条 stems GPU 流水线（`tl_webgl2_stems`：stem1/2a/2b/3/4+maxpool+concat 在 GPU 内分块串联并直接写 atlas，仅 1 次 upload/readback；stems 输出可 hold 为 pinned 矩阵纹理，由 `tl_webgl2_backbone_block` P[40] 直接作为 stage0 输入（免 7.7MB 读回+重传，stage0 GPU 失败时回退重算 CPU stems）；pack 跨 cg 用单 viewport 一次绘制，片元按 uRowsThis discard 跳过非本 tile 行）；backbone stage2 三个 depthwise block 串联（`tl_webgl2_backbone_dw_chain`，仅首尾 roundtrip）；stage0 backbone block 尾接 stage1 depthwise downsample（省 20MB×2 传输）、stage1 block 双输出（full 特征图+stage2 downsample 同一次调用）、stage2 dw chain 双输出（full+stage3 downsample）、encoder_input_proj[0..2] 分别并入 stage1 双输出、stage2 dw chain 双输出与 stage3 dw block 输出投影（`tl_webgl2_backbone_block` 扩到 40、`tl_webgl2_backbone_dw_block` 55、`tl_webgl2_backbone_dw_chain` 尾部扩到 8）；encoder_head 整段 GPU 流水线（`tl_webgl2_encoder_head`：encoder_states 直接 token-major 上传（GEMM_TM，免 atlas pack 与 memory 复制清零，无效 token 由 mask 纹理在 shader 内归零）→enc_output GEMM→PACK_LINEAR→LayerNorm 统计/归一化两 pass→enc_score_head token-major GEMM→逐 token 大类最大分数单次读回，归一化特征 pin 留 GPU，再由 `tl_webgl2_gather_rows` 按 top-300 索引取回 target；同一 encoder_states 纹理直接 pin 给 decoder cross-attn 复用，免 13.4MB 重复上传，合计免 13.4MB 读回与 27MB 上传；权重行数非 4 倍数时零填充上传）；decoder_input_proj[0..2] 并入 fpn/pan CspBlock 输出投影（`tl_webgl2_csp_block` 扩到 37：P[32]=rawOutPtr、P[33..36]=projW/projS/projB/projOutC；`csp_block_proj_gpu` 一次调用产出投影特征并可选读回 raw 输出，fpn/pan 后续复用预投影 source_maps，800 省 2 次 GPU 调用、结果与旧路径逐位一致，320 相对 baseline_320 分数差均值 0.0037/最大 0.0175、框差均值 0.27/最大 0.49px，优于旧路径 0.0055/0.029/0.65px）；s2r order head 闭包计算 `closure = A + 0.5A² + 0.25A³` 全段 GPU 化（`tl_webgl2_s2r_closure`：300×300 f32 矩阵纹理两 pass，第一 pass 算 A² 留 GPU、第二 pass 一次写回 A+0.5A²+0.25A³，仅 upload A/readback closure 各 360KB，替代 CPU 两次 300³ f32 matmul；Chrome 约 1.3–1.5ms 对比 CPU 15.4ms，FF 约 3.5ms，800/320 结果与旧路径标签/顺序一致，分数差 ≤0.0001、框差 ≤0.1px；stats 新增 msR/okR）；query_pos_head[0..1] 合并为单次 GPU MLP（`tl_webgl2_mlp` 支持输入列数非 4 倍数：JS 侧把 10 列输入与 fc1 权重零填充到 12 列并缓存 `mpad:` 权重纹理，替代每层 CPU qp0 + GPU linear_direct qp1 两次往返，省 6 次事件/层与 300KB 上传；Chrome CPU 侧空隙 64→45ms、FF 总时长 585→507ms 左右）；预处理 `resize_to_planar` 改 f32 lerp + 指针访问（18.2→11.3ms Chrome，精度与旧结果一致），encoder_states 转置改 16×8 分块指针写回（5→4.4ms）；fpn_blocks[1] 融合投影的 raw 输出（pan[0]，100×100×256）可 hold 为 pinned 矩阵纹理（csp params [39]：P[37]=rawHold、P[38]=handleOutPtr），直接作为 downsample_convs[0] 的 conv3x3 输入（`tl_webgl2_conv3x3` 新增 inputHandle 参数：用 matrixToAtlas 着色器在 GPU 内把矩阵纹理转 atlas，替代 CPU 10.24MB 读回 + `tl_pack_atlas_nchw` + 10.24MB 上传；失败时重算 raw 回退）；FF 实测 ms3 约 27→18ms、输出与旧路径逐位一致；pan_blocks[0] 融合投影的 raw 输出（pan[1]，50×50×256）同时 pin 矩阵纹理并读回（csp rawHold + rawOutPtr 并存，`csp_block_proj_hold_raw_gpu`），供 downsample_convs[1] 的 conv3x3 直接以 handle 输入（免 2.56MB 上传与 atlas pack；deform_input 仍用读回 raw）；fpn/neck 进一步 GPU 常驻链：lateral_convs 1x1+silu 输出 hold 为 pinned 矩阵纹理（`tl_webgl2_conv1x1` 尾部新增 inputHandle/holdOut/handleOutPtr，输入可直接用 pinned 矩阵纹理免上传；`forward_conv1x1_hold`），经新增 GPU nearest2x 上采样（`tl_webgl2_upsample2x` + UPSAMPLE2X_SRC，矩阵纹理→2×矩阵纹理）直接作为 fpn_blocks 输入分区 A 的 pinned handle（`tl_webgl2_csp_block` params [40]：P[39]=handleA；新增 COPY_ROWS_SRC 着色器在 GPU 内把 handle 行拷入输入矩阵，CPU 只上传分区 B；无投影时 hold raw 亦支持跳过最终读回）；fpn_blocks[0] 输出改为 hold-only 供 lateral_convs[1] 以 handle 输入（失败用 `tl_webgl2_read_pinned` 恢复或重算）；FF 800 结果逐位一致，Chrome msC 63→48ms，cpu gap FF 74→60ms，320 精度相对 baseline_320 改善至 0.0013/0.0044（lateral0 GPU）；CspBlock 输入分区 B 亦支持 pinned handle（params [41]：P[40]=handleB；COPY_ROWS 按行偏移拷贝到输入矩阵 rowsA..inC），lateral conv1x1 改为 hold-only 无读回（`forward_conv1x1_hold_only`），lateral1/lateral0 handle 跨到 pan_blocks[0]/[1] 作为 fpn_data 分区 B 直接使用（`csp_block_proj_hold_raw_b_gpu` / `csp_block_proj_b_gpu`），失败用 `read_pinned` 恢复 CPU 数据回退；省 lateral 读回 3.2MB + pan 分区 B 上传 3.2MB 及 CPU 存储；800 输出差 ≤1e-4，320 逐位一致，Chrome warm 800 A/B 302–310→286–292ms；wasm 侧 `tl_pack_atlas_nchw/tokens`、`tl_pack_w3/wgen/wdw` 接管激活/权重重排（替代 JS 循环）；激活纹理默认 RGBA16F（卷积/backbone/CspBlock 流水线），decoder/attention/Linear/MLP/encoder pin 纹理保持 FP32 以保精度；CspBlock 输入支持分段 `texSubImage2D` 直传（免 fpn/pan concat 拷贝）；stems CPU 回退同样取消 pad 拷贝并融合 maxpool+concat；LayerNorm 向量化、预处理融合 crop+bilinear+planar 输出、热路径免清零分配。无 WebGL2 时自动回退 CPU/wasm。CPU 侧仍有向量化 matmul/sample_add/OrderHead、SIMD 快速 exp、4-query 分块 attention、无克隆 backbone segments、向量化 relu/add/maxpool 与预计算 bilinear resize；anchors 仅对 top-k 按需计算（generate_valid 单独判有效性）、topk 用 `select_nth_unstable_by` 选择、encoder_states 直接填充免中间转置拷贝；实测 Linux 硬件 GL（受宿主负载影响）：Chrome 800×800 0.53–0.54s（480 0.21–0.23s、320 0.15–0.22s），Firefox 800×800 0.90–1.04s（480 0.38–0.42s、320 0.26–0.35s）；同一 engine 重复推理（warm 第二次）Chrome 800 约 0.29s、Firefox 800 约 0.49–0.52s；GPU 调用全部成功 0 fallback（单次 800 约 64 次：含 stems/linear_pair/backbone_dw_chain/双输出/encoder 投影/encoder_head+gather 融合，okT/okH/okD2/okS/okV/okC/okM/okL 全 ok）；800 与 CPU 基线标签/顺序一致，最大分数差 0.004、框差 0.29px，warp shear 差 ~0.006（320 最大 0.029/0.65px）；simd128 CPU 回退 800 约 9.6–13.9s（受负载影响）、320 约 1.9–2.0s，同检测结果。

### 浏览器、wasm、查看器与 GPU
- [x] 完成 `torcular-web` 常驻句柄、wasm 绑定、SDK 类型、tile 渲染、缓存/damage API 与 release bundle 门禁。
- [x] 完成 worker/OffscreenCanvas、文本层、链接/表单 overlay、打印、旋转、缩略图、搜索/目录与连续滚动查看器。
- [x] 完成 WebGL2/WebGPU tile 合成器、纹理复用、跨线程取消与 `PdfLoader` 流式摄入。
- [x] 完成 GPU renderer：软蒙版混合模式、精确 hairline、convex polygon analytic fill、图像 ICC 解码与 CPU 对齐回归测试。
- [x] 完成 GPU 语料 SSIM 16/17 ≥ 0.995（剩余仅 `a11y_160f` 0.9914）。
- [x] 完成 windfoil 纹理化填充原型、WebGL2 shader 移植、opt-in worker 桥接与 fallback 机制。
- [x] 完成 canonical T7 固定 tile 顺序/字节哈希 manifest 与验证工具。

### PS VM/JIT、图像与平台
- [x] 完成 Pure Rust PS VM 解释器、PostScript/Type4 operator/error 语义、PDF 内容 lowering 与 VM/JIT parity 测试。
- [x] 完成 JIT 运行时错误检查（repeat/modulo/div/idiv/mod/sqrt/ln/log/atan/exp 等）与 PostScript/Type4 语义区分。
- [x] 完成 Ghostscript 差分套件、随机 fuzz、栈形状/静态计数分析与 bounded runtime modulo 变体。
- [x] 完成可配置 Cargo features（`edit`/`xfa`/`js-qjs`/`js-browser`/codec/图像格式）与 wasm size 预算控制。
- [x] 完成 Linux/Windows native 路径、macOS 明确拒绝策略、CLI/API 文档与发布资产准备。

### 文档与验证
- [x] 建立 `docs/00`–`docs/09` 规范、acceptance/known-differences、rendering/PS/translate/reader/note 文档体系。
- [x] 完成 raster/text/XFA/translate/fuzz/perf-lint/sdk-consistency/wasm 等自动门禁并保持基线。
- [x] 完成多轮参考对齐、GPU/VM/JIT 性能与语义收口、浏览器与编辑功能回归验证。

## 未完成 / 待办

### 渲染、GPU 与 DisplayList
- [x] 记录 GPU 路径为 opt-in 非门禁（CPU 为规范后端；语料 16/17 ≥0.995，`a11y_160f` 0.9914 微小字形 AA 差异保留；`tests/ssim.rs` 以 0.70 回归下限守护，边界见 `docs/known-differences.md`）。
- [x] 为 SVG 导出器补齐旋转/斜切 image、mask、pattern、shading 的 warning 输出（旋转/斜切图像走 transform 精确输出，旋转/斜切 stencil mask、tiling pattern、shading 矩阵与 soft mask transfer/backdrop 输出 warning；image smask/mask 保持静默）。
- [x] 确认 progressive/multi-scan DCT 的内存边界（vendor/jpeg-decoder staged 路径在分量谱扫描完成后立即转 u8 样本面并释放 i16 系数面；未完成分量仍需全分辨率系数面，见 `CHANGELOG.torcular.md` 与 `known-differences.md`）。
- [x] 记录 1/8 以下 JPEG 缩放边界（1/8 以下走 cap 后处理 box downsample，非无损；`scale_to_fit` 覆盖 1/1..1/8，见 `known-differences.md`）。
- [x] 优化 ICC LUT 未命中（unique photo colours）及 float/CMYK-group links 的 8-bit memo 缓存（Rgb LUT 批量 RGBA 路径一次性解析 forward LUT 并保留精确 8-bit memo；CalRGB float shaper 增加 8-bit gamma/sRGB 表与 memo；CMYK 链接增加有界线程本地 8-bit memo）。
- [x] 记录 linearization grouping 决策（当前 Annex F 单组第一页段覆盖全部对象，多组 optimizer-grade 分组为可选未实现，见 `known-differences.md`）。
- [x] 确认分数步长平铺为 accepted reference difference（按 ISO 32000-1 `/XStep` 的 `tile_origin`，不回退到 pdfium 取整步长，见 `docs/notes/render-gaps.md` / `known-differences.md`）。
- [x] 确认 DisplayList 1-bit stencil 边界（CPU DisplayList slice 5 已实现 `/Decode`-aware stencil masks；GPU stencil 残余为 opt-in 测量项，见 `display-ir-plan.md` / `known-differences.md`）。
- [x] 保持 shading raster cap 513×513（当前无扩大需求，`SHADING_SOURCE_PIXEL_LIMIT` 为未来尺寸预留，见 `known-differences.md`）。

### PS VM / JIT 与文本层
- [x] 保持 JIT bounded image dictionary 边界（无界运行时字段/opaque `Unknown` 走 host-decoder fallback 或 VM；见 `ps-wasm-jit.md` / `known-differences.md`）。
- [x] 将 bounded stack-shape 分析扩展到 16 shapes / 512 depth 以上（上限提升到 32 shapes / 2048 depth，仍保持有界；`jit_stack_shape_scan_accepts_deep_operand_stacks` 断言语义：600 层操作数栈可扫描）。
- [x] 实现非 2 的幂 PostScript modulo 与任意运行时算术的 JIT 路径（`mod` 运行时编译器按 trunc 余数/负值修正生成 F32 序列，`bounded_mod_alternatives` 覆盖非 2 幂整数除数；`jit_compiles_runtime_non_power_of_two_mod_and_arithmetic` 覆盖 PostScript/Type4 运行时算术）。
- [x] 确认运行时 `define_font` 保持 VM-only（JIT 对运行时字体变更维持 VM/拒绝边界，见 `ps-wasm-jit.md`）。
- [x] 记录 Form/Type3 帧缓存边界（单次调用有界 LRU 64/256，不跨页/文档共享；正确性不受影响，见 `known-differences.md`）。
- [x] 记录 CTM-anchored pattern/shading/soft-mask 缓存决策（按调用独立 key，无独立跨调用缓存变体；正确性优先，见 `known-differences.md`）。
- [x] 扩大 Ghostscript 差分与 fuzz 覆盖，并收敛唯一 ignored 的 `string save/restore` 参考差异（原 ignored 用例改为显式双端断言：Torcular 按规范还原字符串内容为 97，Ghostscript 10.06 保留 90；差异记入 `docs/known-differences.md`，`gs_diff.rs` 17 项全部启用）。
- [x] 收敛 PubSec 剩余项为显式诊断边界（非 NIST 曲线/其他 `OtherRecipientInfo` KARI/PBKDF2 非 `specified` salt 均明确报错并有测试/文档证据）。
- [x] 实现 AcroForm `buttonImportIcon` 的文件路径图标导入/替换（主机文件表路径解析、`registerJsFile` 与未注册路径 unsupported effect）。
- [x] 将 AcroForm `page-word quads` 从 word 级轴对齐框补成字级几何（每字符一个 quad，weblink 合并跨 quad 包围盒）。
- [x] 移植全局 `saveLastChar` 语义，修复远距离空白 glyph 导致 `>>` 与 `endobj` 丢空格的问题（页面级 pending_space）。

### 写作、编辑、优化与安全
- [x] 为已加密输入提供解密→脱敏/清理→重加密的一步闭环（redact/sanitize/optimize 支持 `--password` 解密与 AES-256 重加密选项）。
- [x] 让 optimizer 支持重新加密并优化已保护输入（`inputPassword`/`protect` 选项与 `--user-password`/`--owner-password` 等 CLI 标志）。
- [x] 记录 tagged writeback 剩余边界（multi-MCID/部分翻译 MCID 回退为 untagged 并计入 `untagged_fallback_lines`；dual clone 页面保持 untagged；通用结构树写入器与按 MCID 拆行超出现有范围）。

### PDF/A 与签名
- [x] 记录 veraPDF 完整 PDF/A 校验环境边界（仓库仅有 lite audit；veraPDF 源码在 `refs/verify`、无预构建 CLI，完整校验作为可选宿主集成保留，见 `known-differences.md`）。
- [x] 为 wasm 签名路径增加 PKCS#12 身份/证书链与宿主 JS callback（`signWithPkcs12`、`signWithIdentityProvider`、`SignOptions.chain_pem`；content/write 测试覆盖身份 PEM 导出、链嵌入与签名验证）。

### XFA 与动态表单
- [x] 实现 XFA-2e 绝对定位 repeated instance 内部跨页分页（显式 `y` 的 repeated subform 按实例跨页，续页保持同一 `y` 偏移；`absolute_repeated_instances_paginate_and_keep_their_offset`）。
- [x] 补齐 XFA-2e 嵌套 repeat、实例内拆分及跨页表格表头重复（嵌套 repeat 按父实例数据作用域绑定；实例按直接子项边界拆分；`<overflow leader="...">` 跨页/列重复表头行；测试 `nested_repeats_bind_each_parent_instance`、`repeated_instance_splits_at_direct_child_boundaries`、`table_repeats_its_overflow_leader_row_on_each_page`）。
- [x] 补齐剩余 XFA typeface（Myriad/Minion 之外）的度量别名（Times New Roman 粗体/PS-Bold 键 → Liberation Serif，XFA page gate 35 页均值 0.00524692→0.00524245，基线零回归）。
- [x] 支持 XFA-2f 多列布局列内 item/fixed-h 拆分（body 多列流中表格按行、重复实例按直接子项边界跨列拆分，续排保留相对起始列的 x 偏移；`table_splits_between_columns_at_row_boundaries`、`repeated_instance_splits_between_columns_at_child_boundaries`、`repeated_instances_continue_in_the_next_column`）。
- [x] 支持 XFA-2f decimal tab stop 识别非 ASCII 小数点（ASCII `.` 与全角 `．`/小全角 `﹒`/阿拉伯小数分隔符 `٫` 一样锚定停止位；`decimal_tab_stop_accepts_non_ascii_decimal_separators`）。
- [x] 实现 XFA TIFF planar/predicted chroma-subsampled YCbCr 解码（PlanarConfiguration=2 三平面 Y/Cb/Cr，支持 MCU 填充/全分辨率色度与 Predictor=2 逐行还原，`ycbcr420_planar*.tif` 与交错基线逐像素一致）。
- [x] 决定并实现 XFA TIFF `TransparencyMask` 的显示支持（photometric 4 单样本 1-bit mask 经 vendor/tiff 以 `Gray(1)` 读出；按 TIFF 语义 1=透明、0=不透明，显示为黑色 + alpha 平面；多采样 mask 仍拒绝；`tiff_transparency_mask_shows_as_black_with_alpha`）。
- [x] 将 XFA 图像的 CMYK/YCCK JPEG 与 ICCBased 转换从 PDF image path 扩展到 XFA decoder（painter 识别 4 分量 DCT/ICC，writer 输出 DeviceCMYK / ICCBased DCT）。
- [x] 补齐动态 XFA FormCalc 剩余语法：`do` 块、跨脚本函数定义、暂不支持的编码（复核已具备：`formcalc.rs` 用户函数测试含 `do ... end` 与递归/函数表，`script.rs::formcalc_functions_are_shared_across_event_scripts` 覆盖跨脚本函数，`eval_parse_and_encoding_builtins_are_bounded` 覆盖 `Encode`/`Decode` 的 url/html/xml/base64/hex/json）。
- [x] 处理 XFA 多页 TIFF/动画 GIF 仅首帧的既有边界（明确记录为限制：多页 TIFF 与动画 GIF 保持取首帧，与 pdfium frame-0 一致，见 `p3-gaps.md`、`xfa-image-writer-design.md`）。

### 翻译、排版与抽取
- [x] 实现 0.5 em 标点压缩（punctuation compression；`torcular translate --punctuation-compression` 在测量中按收尾标点扣 0.5 em，write `OverlayText.punctuation_compression` 用 TJ 调整把 CJK 标点步进减 500/1000 em；测试 `punctuation_compression_halves_closing_punctuation_advance` 与 `punctuation_compression_emits_a_half_em_tj_adjustment`）。
- [x] 扩展竖排检测以支持未带 `vertical` 标志的多字形竖排行（同一 x 列中按 origin 竖直堆叠的多字形 CJK 行按字形数累计，≥3 个 CJK 字形即判竖排；`vertical_cjk_detection_handles_multi_glyph_stacked_lines`）。
- [x] 将 `tools/tex-formula-render.py` 接入 `PlaceholderRender::Formula` 并完成公式渲染门控（`translate-dual --tex-formula` 调用 `--check` ink/空白门控并把 PNG 嵌入 region bbox；公式段以 `PlaceholderRender::Formula(latex)` 保留；`translate_analysis` 正反例覆盖，失败不产出 PDF）。
- [x] 记录 pdfplumber 兼容开关决策（不移植 pdfblood 的 `--compat pdfplumber` quirk 集；Torcular 以 ISO/pdfium 与自己的 `--order` 模式为准）。
- [x] 完成外部 OCR provider 的最终宿主接入约定与 CDM 公式质量门控（约定见 `docs/notes/analysis-import.md`「外部 OCR / 公式 provider 的最终宿主约定」：OCR 结果写 `LayoutAnalysis` regions/lines/latex/formula_png，公式经 TeX 渲染 ink 门控或宿主 PNG 校验后嵌入，失败闭合）。

### 查看器、平台与运维
- [x] 完成 GUI-3（连续滚动视图为所有可见页保留 ink/highlight/caret/selection overlay，跨页选区按页缓存文本并保持文档阅读顺序，焦点页切换不丢失交互层；`cross_page_selection_collects_both_pages_in_reading_order`）。
- [x] 记录 PERF-8 决策（DCT 缩放可选；cap 路径已用 1/8 IDCT，更深缩放保留 1/8+box downsample，不追求逐字节一致）。
- [x] 记录 Boa provider 决策（不引入 Boa 依赖；qjs/browser/host provider 已覆盖，符合轻量工具链偏好）。
- [x] 完成 wasm worker 跨线程取消的宿主机/UI 绑定（viewer/worker `SharedArrayBuffer`+`Atomics` cancel 标志与 `renderTileWithCancel`/`renderRegionWithCancel`、无隔离回退 deadline；见 web README 与 archive 记录）。
- [x] 记录 npm 发布与原生打包前置条件（发布脚本/资产就绪；`npm whoami` 返回 ENEEDAUTH，发布需外部 registry 凭证）。
- [x] 记录 ≥100h fuzz campaign 边界（`tools/fuzz-nightly.sh` 基础设施就绪，约 4.5h 记录；长时 campaign 需外部持续运行环境）。

### 待验证/调研项（非引擎特性）
- [x] 记录 `FPDF_NewXObjectFromPage`/`ImportNPagesToOne` 为外部验证项（当前环境仅有 raster/text 版 `tools/oracle/pdfium-dump`，需完整 pdfium 构建后执行；结论以本清单归档）。
- [x] 记录 `EPDFLayer_SaveDelta` 为外部验证项（需完整 pdfium 构建与 Chrome/Acrobat/pdftoppm 对照环境，见 `known-differences.md`）。
- [x] 记录 pdfium `GenerateContent` 保真验证为外部验证项（需完整 pdfium 构建；当前 oracle 仅覆盖 raster/text，见 `known-differences.md`）。
- [x] 记录 `FPDFFont_RegisterMemFont`/`FPDFText_SetPositions` 为外部验证项（需完整 pdfium 构建与 harumi 对照环境，见 `known-differences.md`）。

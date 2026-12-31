# Reader gap plan

状态日期：2026-12-29

> 历史完整差距记录已归档到 `docs/notes/archive/reader-gap-plan-archive-2026-12-29.md`；跨模块任务见 `docs/notes/TODO.md`，架构项见 `docs/notes/reader-todo-and-arch-todo.md`。

## Done（已闭合，不在默认计划中重新打开）

- [x] 渲染规则层：路径、clip、alpha、软蒙版、透明组、shading、图像、Form、注释、OCG 与 XFA 静态渲染。
- [x] 文本层：UAX#9 bidi、有序 bidi span、混合方向切分与 DOM 选区/复制文本。
- [x] 字符/词/行几何、合成空格、文本搜索策略、item 文本层与阅读顺序。
- [x] 签名：CMS/PKCS#7、ByteRange、RSA/ECDSA、链与 OCSP/CRL/RFC3161、PAdES B-T/B-LT/B-LTA 与 LTV 状态。
- [x] 浏览器签名信任、撤销、时间戳、KeyUsage/EKU 与名称约束校验。
- [x] Reader surface：表单处理、注释、outline、links、page labels、attachments、结构树、缩略图、打印、缩放/旋转、搜索与选区。
- [x] 表单资源作用域与 interning、ICC 缓存、PubSec 接收器与 PKCS#8/PKCS#12 支持。
- [x] JS 脚本表面、XFA 动态有界脚本、文档/页面动作与宿主显式执行边界。
- [x] 解析恢复、流式/稀疏加载、惰性对象、渲染取消/期限、图像/字体/ICC 缓存优化。
- [x] wasm/web 查看器、包装器、tile 缓存、WebGL2/WebGPU 合成、文本层与表单/注释 UI。
- [x] 安全硬化：解码预算、像素/内存上限、持续 fuzz 基础设施与超限诊断。

## 剩余 / 非阻塞项（已收敛为决策边界）

- [x] GUI-3：GPUI shell 为 opt-in 开发工具，非焦点页 overlay/跨页选区保持未实现；浏览器 viewer DOM overlay 覆盖。
- [x] PERF-8：DCT 缩放可选；cap 路径已使用 1/8 IDCT，更深缩放保留 1/8+box downsample。
- [x] DIST-1：npm/原生打包资产就绪，发布需外部 registry 凭证（`npm whoami` ENEEDAUTH）。
- [x] CJK 等价字体/替换字重/字体回退差异仍作为参考差异记录，不在本阶段重实现。
- [x] 长期渲染参考差异仅作监控（TCPDF glyph AA 相位、pdf.js 行分组等）。
- [x] veraPDF 完整 PDF/A 校验记录为可选宿主集成边界（当前 lite audit）。
- [x] 其余跨模块项均已在 `docs/notes/TODO.md` 收敛或记录于 `docs/known-differences.md`。

## Accepted reference differences（保持）

- [x] 分数步长平铺按 spec/Skew 语义与 pdfium goldens 的记录差异。
- [x] `gradient_many_stops` 的 golden 与 live pdfium 分歧按 worst-case 记录。
- [x] CalRGB/JPEG ICC/彩色空间处理按规范优先于 pdfium 的差异登记。
- [x] 损坏文件恢复、CJK 替换字体、FreeType hinting 相位等归入 `docs/known-differences.md`。

## Non-goals

- [x] OCR、3D/PRC、rich media、measure/compare/Bates、动态 XFA form runtime 的未承诺部分与完整编辑器 UI 仍为非目标。
- [x] reader 默认不执行任意 JavaScript/XFA 脚本；XFA/JS 仅在显式可选 feature 或宿主提供回调时运行。

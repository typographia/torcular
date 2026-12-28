# Torcular 作为浏览器默认 PDF 阅读器：对比 pdf.js / pdfium 的特性差距

> 2026-11-11。参照：pdf.js（`refs/engines/pdf.js`，Firefox 内置阅读器的
> 引擎）、pdfium（`refs/engines/pdfium`，Chrome/Edge 内置阅读器的引擎）。
> 口径：**浏览器默认阅读器**所需的完整能力面——不只是渲染正确性，还包括
> 加载、交互、无障碍、表单、安全。 Torcular 的定位是布局保持翻译 + 忠实
> 阅读器/渲染器；纯应用层功能按 mission 列为非目标。
>
> 结论先行：**渲染/文本/表单读写的核心已达到产品级**（T1 C3 全语料
0 fail / 18 已登记裁决分裂、T3 C2 0 未解释 fail、T2 494/0）；与两个参照
引擎的差距集中在
> **查看器外围**（打印、注释编辑、签名、XFA 动态、AcroForm JS API 面），
> 而非解析/渲染正确性。 行分组是唯一仍有架构级分歧的内核领域
> （pdf.js 内容流 EOL 语义 vs pdfium 字形宽度几何带，见
> spec/text-flow.allium `LineBoundariesFollowReferenceDivergence`）。

## 1. 内核（解析 / 渲染 / 文本）

| 能力 | pdfium | pdf.js | Torcular | 差距 |
|---|---|---|---|---|
| 解析：xref 流/对象流/损坏恢复 | ✅ | ✅ | ✅（恢复根 + 损坏容忍，fuzz 持续战役） | — |
| 加密读取（RC4 / AES-128/256） | ✅ | ✅ | ✅（写时 AES-256 `protect` 在 `edit` feature） | — |
| 字体：TrueType/CFF/Type1/Type3 轮廓 | ✅ FreeType | ✅ | ✅（skrifa/stet） | — |
| 文本提取与 ToUnicode 语义 | ✅ | ✅（含 Cdd 十六进制翻转、多字节 UCS2） | ✅（本轮对齐：标准 AGL、Cxx 十六进制、代理对、计数提示、currendict、空壳 CMap） | — |
| 无 /Encoding 默认编码阶梯 | ✅ | ✅（Standard/WinAnsi/MacRoman 阶梯） | ✅（2026-11-11 对齐，descriptor 先读） | — |
| 内置编码表（Symbol/ZapfDingbats/MacRoman…） | ✅ 精确名 | ✅ | ✅（精确名 + 阶梯集成） | — |
| 行分组模型 | ✅ 字形宽度几何带（链式） | ✅ 内容流 EOL（2pt 窗口） | ✅ pdf.js chunk 语义（TextRun ≡ textContent item：Tfs 样式、pen 锚、后跳/薄进给/0.25×字高分裂、>0.6×size 窗外分裂）+ 裁剪/旋转分组容差 | —（T1 C3 全语料 0 fail；与 pdf.js 的 item 级分区逐行一致） |
| 双栏/多栏行拆分 | ✅ | ✅（EOL 驱动） | ✅ 页级 gutter 直方图（2026-11-11） | — |
| RTL / 竖排文本 | ✅ | ✅ | ⚠️ 竖排轴 + RTL 双条件反转；阿/希伯来行的三方分序已登记 | 深度 bidi 重排待定 |
| 渲染：路径/填充/裁剪/混合/透明组 | ✅ | ✅ | ✅（tiny-skia fork，xfermodes 家族通过） | — |
| 渲染取消 / 时间预算 | ✅ 内部 | ⚠️ worker 端 | ✅ CancelHandle + 墙钟 deadline + wasm `renderTileWithDeadline`（2026-11-11） | — |
| AA 质量 | ✅ FreeType | ✅ | ⚠️ tiny-skia AA，TCPDF 家族 ~16% 边缘差（已登记） | hinting 默认关（skrifa 分歧实测负收益） |
| 渐变 1–7 | ✅ | ✅ | ✅（PadX1 fork 补丁） | — |
| 大页面/高 DPI 内存界 | ✅ | ⚠️ | ✅ tile 渲染 + display list 48MB/图像 64MB 预算 + 取消 | — |

## 2. 浏览器阅读器层（加载 / API / 交互）

| 能力 | pdf.js（Firefox） | Chrome/pdfium（宿主实现） | Torcular | 差距 |
|---|---|---|---|---|
| 渐进加载（Range/流式） | ✅ | ✅（宿主网络栈） | ✅ SparseStore 窗口 + openRanged + PdfLoader（56MB 打开 0.6%） | — |
| 搜索（跨 run + 精确高亮） | ✅ | ✅ | ✅ 字形盒精确高亮 + 跨 run 短语 | — |
| 可选中文本层（含 OCR Tr 3） | ✅ | ✅ | ✅ DOM 文本层，item→span 映射 | — |
| 缩略图 / outline / 链接 / 页标签 / 附件 | ✅ | ✅ | ✅ | — |
| 缩放 / 旋转 / 连续滚动 | ✅ | ✅ | ✅ | — |
| 表单：读取 / 填写 / 保存 / flatten | ✅ | ✅（viewer 编辑 + 宿主保存） | ✅（open_for_editing + save_with_form_values，增量写） | — |
| 表单提交（FDF/HTML/XFDF 载荷生成） | ✅ | ✅ | ✅（2026-11-11 `buildSubmitFormRequest`，JS 执行 POST） | Acrobat API 面（app/doc 对象、页面动作） |
| 注释：显示（外观流） | ✅ | ✅ | ✅ | — |
| 注释：创建/编辑/回复 | ✅（freetext/highlight/ink） | ✅ | ⚠️ FreeText 创建 + 字段侧栏 | 注释编辑器族（P2） |
| 注释外观**生成**（含外观流写出） | ✅ | ✅ | ⚠️ 文本/choice/button | stamp/ink/caret 族（P2） |
| 打印 | ✅（渲染→打印管线） | ✅（宿主） | ⚠️ 按 DPI tile 渲染 + 分页（无专用管线） | 打印 DPI/分页策略（P2） |
| 签名验证 | ❌（Firefox 宿主） | ✅ | ❌ 拒绝打开时标注 | 非目标（M5）；验证可后续 |
| XFA | ✅ 完整 | ❌ Chrome 已移除 | ⚠️ 静态 packet 读取 | 动态 XFA（政务/银行）低频（L） |
| PDF JavaScript | ✅ 沙箱 | ✅（禁用为主） | ⚠️ 字段 calculate/format/validate/keystroke + JS provider | app/doc 对象、页面动作（L；浏览器默认也多禁用） |
| 无障碍 / 结构树 | ✅ | ✅（标签 PDF） | ✅ 结构树 + 角色 → 块；a11y 播报在 viewer | 阅读顺序 UI 可选 |
| OCG（可选内容） | ✅ | ✅ | ✅ 可见性 | — |
| 安全面 | ✅ 沙箱内 | ✅ 沙箱内 | ✅ parser-security allium 套件 + 持续 fuzz 战役（名树 panic 已修） | 持续 fuzz 是常态任务 |
| 资源界（大文件内存） | ⚠️（pdf.js 大文件弱项） | ✅ | ✅ 有界工作集（页 ≤10、缩略图 ≤64、display list 48MB）+ 取消 + 解码帽 | — |

## 3. 与两个参照引擎的**行为架构分歧**（已用 allium 规格化）

这些不是缺失，而是参照引擎互不相让的领域——torcular 按证据选择一侧并登记：

1. **行分组**（spec/text-flow.allium `LineBoundariesFollowReferenceDivergence`）：
   已解决——torcular 采用 pdf.js 的 chunk 语义（2026-11-12，T1 C3 全语料
   0 fail）；pdfium 的几何带行为仍按裁决分裂登记。
2. **©c kern 对顺序**：pdf.js paint order、pdfium 位置序——15 个 fixture
   已按 pdfium 登记注册。
3. **真 RTL 行序**：pdf.js paint order（逻辑序），pdfium 视觉序——
   issue5874 三方分裂已登记。
4. **未知操作符容忍**：pdf.js 宽松（`1e2`、`ETBT`）vs pdfium 严格——
   sci-notation 按 pdfium 登记注册。

## 4. 缺口清单（浏览器默认阅读器口径，按优先级）

**P1（默认阅读器体验缺口）**
- （已完成 2026-11-12：行分组 pdf.js chunk 语义对齐——T1 C3 0 fail）
- 打印管线（按打印 DPI 的 tile 渲染/矢量输出 + 分页）
- DCT 分级解码（jpeg-decoder 0.3 不支持缩放 IDCT；缩略图瞬态峰值）

**P2（进阶阅读器）**
- 注释外观生成 + 注释编辑器族（stamp/ink/caret/freetext 编辑）
- AcroForm Acrobat API 面（app/doc 对象、页面动作；多数浏览器默认禁用，
  低危）
- XFDF 导入/导出（已完成 2026-11-26：torcular forms --xfdf-out/--xfdf-in）
- WebGL2 合成器（CPU 够用，低优先）

**P3 / 非目标**
- 签名（M5 口径）、OCR（外部 MT 管线）、3D/测量/对比/Bates（非目标）、
  动态 XFA 渲染（L）
- 真实语料回归 CI：用户指示跳过

## 5. 数据支撑（本会话实测）

- T1 C3 文本门（1077 文件，pdf.js 行级对齐）：fail 86 → 21（−76%），
  25 个 fixture 修复，13 个 commit；每步全量 v-diff 零新增未解释失败。
- T3 C2 像素门：0 未解释 fail（渲染奇偶维持）。
- 持续 fuzz：名树目的地 panic 修复（crash 输入入 corpus + 回归测试）。
- M4 四项硬化全部落地（取消/持续 fuzz/表单提交/TS SDK + 解码帽）。

# Windfoil / Slug 评估（GPU 矢量与字形覆盖率参考）

> 参考：`../windfoil-algorithm`（Apache-2.0，归档仓库；后续为 `windfoil-paper`）。
> 结论：**不作为 CPU/T7 主光栅器的替换；作为可选 GPU（wgpu/WebGPU）后端的字形与矢量填充参考，值得原型验证。**

## 算法定位

- **Slug**（Eric Lengyel，JCGT 2017）：GPU 字形渲染，双射线（水平 + 垂直）解析覆盖率，
  每条射线按像素中心采样后加权合并（`CalcCoverage`）。每像素成本稳定、缩小场景更快，
  但需要两套带（水平/垂直）且复杂场景存储更大（tiger 基准约 1.54 MB 带数据）。
- **windfoil**：单射线 per-pixel 绕数积分（对二次 Bézier 做 xy 单调拆分，闭式 box-filter
  覆盖）+ 行带 gather。tiger 带数据约 0.84 MB（约 Slug 一半）。对 box filter 近似更精确
  （公共形状 mean |Δcoverage|：windfoil 0.00012 / Slug 0.00106 / Skia 0.00163），
  `MINIFICATION_GUARD`（ink box ≤3.7px 时用预先积分的密度剖面）使极小字形快 ~5×（2px）。
- 速度区间（Apple GPU 基准）：小字 8–64px Slug 更快（~1.2–3.4×）；放大 ≥128px windfoil 更快
  （最多 ~1.5×）；密集大形状 windfoil 占优；缩小密集图形 Slug 占优（除非走 guard）。

## 对 Torcular 的适用性

- **CPU / wasm 主路径暂不替换**：T7/parity 以 pdfium 为准，tiny-skia/AGG 的 AA 与
  windfoil 的精确 box filter 不是同一覆盖模型；替换会破坏渲染 parity（文字 gamma/边缘差异），
  且当前 wasm CPU 光栅性能目标已通过缓存/分带/紧凑结构优化推进。
- **torcular-gpu（wgpu）是自然落点**：当前 GPU 后端用 lyon 三角化 + 实心/纹理管线；
  windfoil/Slug 可直接提供 atlas-free 的任意缩放字形/矢量填充（无需每 dpi 重生成 glyph mask），
  适合未来 WebGPU tile compositor / 高缩放阅读。需保留 `GpuFrame::warnings` 并把 CPU 作为
  canonical 回退。
- **可单独借鉴的点**：
  1. xy 单调拆分的闭式绕数积分（含 q-form 稳定求根 + grazing 保护）；
  2. 单轴行带结构（内存约为双射线方案一半）；
  3. 小字形/缩小图形的 banded-ink density guard（GPU 或缩略图低 dpi 路径可先做）；
  4. 行带 x 排序 + early break、footprint 用 `fwidth`、AA pad 1px 等工程细节。
- **限制/风险**：
  - windfoil 只处理二次 Bézier 填充；PDF 的 CFF/Type1/路径含三次 Bézier（需转换或扩展），
    且不覆盖 stroke、clip、soft mask、blend、pattern、图像等 Torcular display IR 其余特性；
  - WebGL2 没有 WGSL storage buffer/compute（当前 windfoil 依赖 WebGPU 能力），WebGL2 回退仍用 CPU；
  - 许可：windfoil 为 Apache-2.0；Slug 是商业库，参考实现（`bench/slug.wgsl`）仅用于基准，
    商用集成前须核实许可；建议以 windfoil 为主要代码参考。
  - windfoil 仓库已归档，工程化需基于 `windfoil-paper` 或复制其 WGSL/band builder 自维护。

## 建议任务

- [x] GPU 原型第一片（2026-12-22，`torcular-gpu --features windfoil`）：fill-only 风车管线
  （`src/windfoil.rs`，曲线/行带放 RGBA32F/RGBA32Uint 纹理、实例走顶点属性，不用
  storage buffer/compute）。测试覆盖矩形/三次圆/半透明/even-odd 环/缩放平移并与 lyon 对比
  （256×256 64 圆均值差 0.305/255）；release 含读回帧时间 2.25 ms vs lyon 3.61 ms。
  仅支持普通混合的顶层填充路径/GlyphPath，其余 op 列入 `warnings`；CPU 主路径不变。
  Firefox 约束见 `docs/notes/firefox-gpu-support.md`：Linux Release 的 WebGPU 默认关闭
  （`dom.webgpu.enabled=@IS_EARLY_BETA_OR_EARLIER@`），WebGL2 默认开启；原型数据走
 纹理/顶点属性而非 storage buffer，兼容双方（Firefox WebGPU 的 2D 纹理上限 8192）。
- [x] WebGL2 shader 移植与独立渲染模块（2026-12-28）：`torcular-gpu/src/windfoil_glsl.rs` 提供 GLSL ES 3.00 顶点/片元源码（与 WGSL 同布局同覆盖数学，测试包含 GLSL 编译与 JS 源码同步），`torcular-web/examples/windfoil-webgl2.js` 实现 WebGL2 纹理/实例上传、FBO/画布渲染与预乘读回；headless Chrome SwiftShader 冒烟对照 Rust wgpu 输出最大通道差 ≤1/255（矩形/圆/半透明/even-odd/guard/分数 alpha）。
- [x] Windfoil wasm 导出与 worker 集成（2026-12-28）：`windfoil_scene.rs` 共享表构建器；wasm `windfoilScene(page,dpi)` 返回 curves/rows/instances/warnings/supported；`worker.js` opt-in `renderer:'windfoil'` 使用 WebGL2 渲染并在警告/异常/缺失上下文/预算超限时回退 CPU tile，保持 `seq`/cancel；viewer 支持 `renderer=windfoil`。剩余可选优化：整页场景缓存、大页分块、更多非填充 op GPU 化；主路径仍 CPU/T7。
- [ ] 若浏览器主路线启用 WebGPU（而非 WebGL2），再评估把 glyph mask cache 替换为
  outline gather + banded-ink guard；保留 CPU/WebGL2 回退。

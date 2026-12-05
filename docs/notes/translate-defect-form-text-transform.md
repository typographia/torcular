# 缺陷登记：form 内文本变换丢失（渲染 + 提取共用路径）

2026-11-17，语料 sweep（translate-m4）发现。**状态：已修复（657a45e，2026-11-17）**——根因见文末"修复"。

## 现象
Elsevier Procedia 论文（2305.14627 同源，~/Downloads/d-elsevier）第 4 页 Figure 2
（两个界面 mockup 图，Form XObject 内嵌大量文字）：pdfium 渲染完整文字；
torcular 渲染同一区域为**空框**（文字整体缺失），layout 捕获 66 行的基线在
页面外（6042pt / x=1032pt，页高 792）。克隆页因此丢 ~1600 字符（verify 的
missing checks 正确报警）。

## 结构
页内容流：`q 1 0 0 1 77.414 524.028 cm q .20808 0 0 .20808 0 0 cm q 1 0 0 1
0 0 cm /Im2 Do Q Q`（缩放 0.208 放置 986×1187 的 form）。
form 内容：每个文字块包在 `q 1 0 0 -1 1085 1273 cm BT 30 0 0 -30 <x> 121.739
Tm /TT<n> 1 Tf [...] TJ ET Q`（镜像 cm + 负 f Tm）；其间散布徽章图片
`q 228 0 0 23 116 1147 cm /Im2 Do Q Q`（**同名** /Im2 指向内层资源里的
IMAGE 235，外层页资源的 /Im2 指向 form 自身 182——名字自引用）；
另有多处 `/AAPL:Style /Pl1 BDC ... EMC` 标记内容对。

## 复现
- `/tmp/vqa/repro-B.pdf`：原文件增量更新，新页 /Contents 只保留 Im2 调用块
  （106 字节）+ 页真实 /Resources。layout dump：1994 字形，**1016 离页**
  （首次跳变在 index 25：Regular 'call' 正确 → Bold '[' 突然 (2017, 2309)）。
- 同一 form 流 + 字体全部映射到 Helvetica（repro-real）或仅 Bold→Helvetica
  （repro-noBold）：**976 字形，0 离页**——字体相关。
- 极简结构（缩放放置 + 内部镜像 cm + 负 f Tm，手写 906B PDF）：**不复现**。

## 关键观测
- 离页字形 trm_a = 312.12 = 正确值 6.242 × **50.0 整**；trm_d ≈ 正确值 × 22
  （徽章 cm `228 0 0 23` 的 23 差 1）——矩阵组合在特定序列后被污染，倍数
  与徽章图片 cm 同量级。
- 出错字形跨字体（Bold 与 Regular 均有）；同行相邻 Regular 字形正确、Bold
  字形飞出——按 run 粒度跳变，非整块偏移。
- 渲染与 layout 共用字形记录，二者一致地错（不是提取单侧 bug）。
- 名字自引用 /Im2（form 运行中同名解析到内层 IMAGE）与 BDC/EMC 是结构上
  与最小复现的差异点。

## 修复方向
1. 解释器 `run_form_with_ctm` / `Do` 路径：在 repro-B 上加 ctm 快照断言
   （每个 BT 的 ctm 与 push 时对比），定位第一个被污染的算子。
2. 重点怀疑：BDC/EMC 与 q/Q 的状态交互、同名 XObject 在 images/forms
   两个 map 的解析顺序、镜像 d<0 时文本矩阵的累积。
3. 修复后回归：repro-B（离页=0）+ T1 494 / T2 / T3 822+392 全量门禁。

## 语义
这是"版面信息的获取"缺陷（用户核心关切）：paint 与 capture 同时错。
修复收益：提取、翻译克隆、渲染三路同时恢复该类图注文字。


## 修复（657a45e，2026-11-17）

根因不在文本矩阵，而在**资源收集**：text-only 模式跳过 `extend_images`，
form 自己的 12 个徽章图片（/Im1../Im12，间接对象）不进 images map。
徽章 `/Im2 Do` 时 images 查表 miss → **落到 forms map** → 页级 /Im2 恰好
映射到**正在运行的 form 182 自身**（名字自引用）→ 递归运行；递归内的
/Im3 又命中页级 /Im3 → **form 211（另一张图！）**→ 211 的全部文字经
182 徽章 cm（50×0.208、-22×0.208）变换 → 离页（trm_a = 正确值 × 50 的
来源即徽章/嵌套 cm 的组合）。渲染路径（!text_only）图片正常收集，故
渲染端当时表现为另一症状（徽章 image 236 正常绘制、figure 2b 的矢量
文字缺失=211 未运行）。

修复：ResourceMaps 与解释器各携带 `image_names`（所有 /XObject 中
/Subtype=Image 的名字，**任何模式都收集**、只存名字不解码），进 form 时
按 forms 同样的方式合并；Do 的 form 回退前先查 image_names——名字属于
图片时直接跳过（text 模式本就不需要像素），永不落入 forms。

验证：repro-B 与增量复现 1016 离页字形 → **0**；源 p4 渲染与 pdfium
并排一致（figure 2 文字完整）；d-elsevier translate verify PASS
235/0/0；workspace 481/0。附带收获：form 内图片在 text 模式下不再
错误触发跨图 form 递归（此前任何含同名徽章的文档都会中招）。

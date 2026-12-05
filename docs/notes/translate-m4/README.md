# translate-m4 archive

归档日期：2026-12-04。原分支 `translate-m4`（head `59893ea`）基于 651 个提交
之前的主线，已整体重写文本抽取（`crates/torcular-layout/src/textpage.rs`
+1252/−329），与当前主线只剩 5 个同名函数，无法机械 rebase。本目录保留它的
设计、补丁与验证方法，作为新实现的参考。

## 补丁（按提交顺序，基于旧基线，仅作参考，不保证可 apply）

```
patches/0001 translate: Native 模式 line_skip=1.8 下限
patches/0002 layout+content: pdfium 对齐文本抽取（order gate 72.5% → 29.0%）
patches/0003 content: 空格阈值宽度解析 + oracle 探针
patches/0004 probes: 去除误生成中间态，固定期望集
patches/0005 probes: 固化两处认可的 deficit 作用域偏差
patches/0006 layout: 行模型矩形改用 per-character show band（29.0% → 25.2%）
```

## 设计要点（来自 docs/notes/text-extraction-parity.md）

1. 连字符行合并改写 `\x02`（kHyphen），软连字符同样处理；
2. 连字 U+FB00–FB06 展开为 ff/fi/…，advance 记在末 piece；
3. 页级流向（1pt 占据掩膜）+ 对象写入模式（5° 斜率阈），旋转/竖排走
   EndVerticalLine；
4. 两阶段行模型：收集期按显示 y 跳变（端点字宽/4 的 2 倍）分批 + 批内 x 插入
   排序；处理期对「上一个已处理对象」做顺序决策；
5. 前一对象文本系坐标（LocalGeometry），旋转文本沿旋转轴测偏移；
6. 同行抑制（containment）：对象位置落在前行 y 带内且前行左到右 → 不换行，
   上标留在行内；
7. 字形级重叠去重（回看 7 字形，Δ<0.07em）；
8. 行内 bidi 分段、反转、括号镜像；
9. GenerateSpace / CalculateBaseSpace 阈值表（含 1.4881 / 1.39001 魔数）；
10. 窄对象（<0.01pt 无墨）丢弃，纯空格对象保留在批中段。

## 验证资产

- `tools/oracle/probes/`：合成最小 PDF 探针（gen_probes.py 生成，
  check_probes.py 对 oracle + 期望双重校验），覆盖抬升对象 6/8/8.4/8.5/10pt 的
  换行边界、TJ kern×Tc 网格；
- `tools/oracle/probes/analysis/`：失败分类脚本；
- 指标：185 文档语料、131 可检页，text-diff 比率 72.5% → 25.2%，
  几何门 131 pass。

## 已知残余（新实现需要保留的清单）

空格生成阈值（Zonghan Wu ,ShiruiPan）、TJ 对象内 base deficit 作用域
（10228056 作者行）、行数 ±1-4、ToUnicode 缺失回退链、私用区字符、
/Rotate 页 display matrix、ViewerPreferences /Direction R2L。

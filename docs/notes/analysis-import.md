# 外部版面分析导入（PP-OCR / PP-Structure）

翻译 pass 不再依赖单一启发式：任何检测器（PP-StructureV3、PP-OCR 版面分析、
SLANet、人工标注）都可以把结果写成一个小而中性的 JSON，交给 `--analysis`。

## 中性格式

坐标统一为 **PDF 点**，原点在页面左下角（PDF user space），与 layout/write
内部使用的 micro-point 只差 1e6 缩放。

```json
{
  "producer": "ppocr",
  "pages": [
    {
      "page": 1,
      "regions": [
        {"label": "title", "bbox": [0, 700, 612, 740], "order": 0},
        {"label": "text",  "bbox": [0, 600, 612, 690], "order": 1},
        {"label": "figure","bbox": [0, 400, 300, 580], "order": 2}
      ],
      "tables": [
        {
          "bbox": [10, 100, 310, 160],
          "cells": [
            {"bbox": [10, 100, 160, 160], "header": true},
            {"bbox": [160, 100, 310, 160]}
          ]
        }
      ]
    }
  ]
}
```

- `page` 可省略：缺省时按数组位置（1 起）匹配 PDF 页码。
- `order` 可省略：缺省表示该区域不参与阅读顺序重排；只要页内有一个区域带
  `order`，该页会按区域覆盖度 >0.5 的最小 order 稳定排序段落（行随之移动）。
- `cells[].row/column` 可省略：任一 cell 缺省时整张表按几何推导行列；
  `row_span/col_span` 默认 1，`header` 默认 false。

## 分析结果的合并规则

启发式与检测器**共用同一接口**：write 每页先用 `analysis::heuristic::analyze_page`
生成一份启发式结果（段落标签、阅读顺序、矢量规则表格），外部 `--analysis` 的页
若存在则替换其 regions；若外部页没有 tables，则沿用启发式的规则表格。最终
`AnalyzedPage::apply` 统一执行分类覆盖与顺序重排，`table_grids()` 统一转换成
`TableGrid`。

1. **分类覆盖**：段落中心落在区域框内（或覆盖率最高）时，`label` 经映射覆盖
   段落 class；`TableCell` 不被覆盖，`table` 标签不映射（表格由 cell 分割处理）。
2. **阅读顺序**：页内有任意区域带 `order` 时，按覆盖率 >0.5 的最小 order 稳定
   排序段落（行随段落移动）。若分析只覆盖部分段落（存在段落匹配不到带 order 的
   区域），则整页保持构建器顺序，避免把未覆盖段落挤到页尾；分类仍会应用。
   启发式结果给出 `order = 段落序号`（幂等，覆盖全部段落）。
3. **表格优先级**：显式 `--cell-grid`（SLANet）> 外部分析 tables > 启发式规则表格。
   分析出的表格转成 `TableGrid` 后走同一条 cell 分割路径，每个 cell 变一个 Trans
   单元。
4. `producer` 只是来源标记（`ppocr` / `slanet` / `torcular-heuristic`），
   `confidence` 可选保留，不参与排序。QA 报告里的 `auto_grids` 记录由分析
   seam（启发式或外部）推导出的表格数量，便于确认规则表格是否被识别。


## 启发式分析（同一接口）

`torcular_docmodel::analysis::heuristic::analyze_page(page, rules)` 把引擎自身的
启发式判断表达成同一份 `AnalyzedPage`：

- regions：每个段落一个区域，`label = label_for_class(段落 class)`（canonical 反向
  映射，保证经过 `apply` 后 class 不变），`order = 段落序号`；
- tables：对多行、非页眉/页脚/公式/装饰的段落调用 `grid_from_rules_and_text`，
  得到矢量规则表格，按 `AnalyzedTable` 输出（row/column/span/header 全带）。

因此 write 不再维护两条流程：检测器缺省时启发式就是兜底分析；外部结果与启发式
共用 `apply`/`table_grids`。`heuristic::PRODUCER`（`torcular-heuristic`）可作为
`producer` 标记。


## 扫描页与 OCR 文本

扫描件没有可提取文字，reader 提取为空。分析结果可以在 region 里带 `lines`：

```json
{"label": "text", "bbox": [70, 600, 520, 680], "order": 0,
 "lines": [
   {"bbox": [72, 640, 480, 660], "text": "Hello OCR world"},
   {"bbox": [72, 610, 300, 630], "text": "second line"}]}
```

合并规则：

- 段落文本为空且没有行几何 → 用区域 lines 填充文本与行（字号由行框高度估算，
  基线落在行框下部）；已有 reader 文本永不覆盖；
- 页面上没有任何段落重叠该区域 → 合成一个 `SourceParagraph`（class 来自 label），
  整页因此可翻译，`scanned document` 警告不再触发；
- 合成的行按普通 reflow 排版（`line_anchored=false`）。

转换器会把检测框里的 `text`（单行，整框）或 `lines: [{bbox,text}]` 一并带入。

## 标签映射（`torcular_docmodel::analysis::class_for_label`）

覆盖 PP-Structure、PubLayNet、DocLayNet、MinerU 常见拼写：

| detector label | SemClass |
| --- | --- |
| text / paragraph / abstract / content / text_block | Body |
| title / doc_title / paragraph_title / heading / section_title / section_header | Heading |
| caption / figure_title / table_title / figure_caption / table_caption / image_caption / table_footnote | Caption |
| header / page_header | Header |
| footer / page_footer / number / page_number / aside_text | Footer |
| footnote / page_footnote | Footnote |
| reference / ref_text | Reference |
| equation / formula / formula_number / interline_equation | Formula |
| list / list_item / list_item_body | ListItem |
| code / algorithm | Code |
| figure / picture / image / chart / seal / header_image / footer_image | Abandon |
| table | 不覆盖（表格由 cells 处理） |

未知标签忽略。标签会做小写化并把 `-`/空格归一成 `_`。

## 从 PP-OCR / PP-Structure 转换

PP-StructureV3 的 `layout_det_res.boxes[]` 每项带 `label` 与 `coordinate`
（图像像素，左上原点）；PP-Structure 旧版是 `layout: [{type, bbox}]`。两者都
需要换算到 PDF 点并翻转 y：

```python
# page_w/page_h 为 PDF 页面尺寸（点），img_w/img_h 为检测图片尺寸（像素）
def to_pdf_bbox(b, page_w, page_h, img_w, img_h):
    x0, y0, x1, y1 = b
    sx, sy = page_w / img_w, page_h / img_h
    return [x0 * sx, page_h - y1 * sy, x1 * sx, page_h - y0 * sy]
```

仓库自带转换器（处理上述两种 PP-OCR/PP-Structure 输出）：

```
tools/ppocr-layout.py det.json --out layout.json --page-size 612x792 --image-size 2480x3508
torcular translate-dual in.pdf out.pdf --font F.ttf --analysis layout.json
```

`--page-size` 为 PDF 点，`--image-size` 为检测图像像素；缺省时两者相同（无需缩放）。

表格的 cell 坐标同样换算；若模型直接给出 row/column（PP-Structure 表格识别
结果），带上它们即可，否则省略让 torcular 按几何推导。

## 调用面

- 库：`torcular_docmodel::analysis::{LayoutAnalysis, AnalyzedPage, ...}`；
  `AnalyzedPage::table_grids()` / `AnalyzedPage::apply(&mut SourcePage)`。
- write：`translate_dual_with_layout(input, font, bold, grids, analysis, options,
  seed, mock)`；原有 `translate_dual_with_grid` / `translate_dual_with_bold`
  保持不变。
- CLI：`torcular translate-dual in.pdf out.pdf --font F.ttf --analysis layout.json`；
  可与 `--cell-grid` 同时使用（显式网格优先）。
- 分阶段：`translate-dual ... --stage pages|pairs --analysis layout.json` 会让
  pages/pairs 阶段导出的 unit 清单带上分析标签、顺序与表格单元（库入口
  `translate_dual_staged_with_analysis`）。

## 外部 OCR / 公式 provider 的最终宿主约定

OCR 推理本身不进引擎：宿主（GPU 进程、服务或宿主 JS）只负责把检测/识别结果
写成上面的 `LayoutAnalysis` JSON，或直接在进程中构造 `LayoutAnalysis`：

- `regions[].lines[]` 提供 OCR 文本与行框，`regions[].label` 必须是映射表中的
  标签（`text`/`title`/`formula`/...）；`page` 1 起、坐标 PDF 点左下原点。
- 公式 provider 有两种接入：
  1. 只给 `latex`，由 CLI `--tex-formula` 调用
     `tools/tex-formula-render.py --check`（子进程 `pdflatex -no-shell-escape`，
     超时/20 MiB 上限，渲染后 `--min-ink` 检查空白公式并拒绝）；
  2. 宿主自己渲染 PNG，写入进程内 `AnalyzedRegion::formula_png`（JSON 不可承载
     二进制）；write 侧通过 `append_formula_png` 按 region bbox 嵌入并验证
     PNG 可解码。
- 公式质量门控在嵌入前执行：TeX 失败、空白/ink 不足或 PNG 不可解码都会让
  `translate-dual` 返回错误而不产生半成品；公式段以
  `PlaceholderRender::Formula(latex)` 进入 IR，不再交给机器翻译。
- 宿主负责 `confidence`/`order`/表格行列；引擎负责合并、阅读顺序、表格网格
  和 `--analysis` 与 `--tex-formula` 的失败闭合。

## 未来的扩展点

- 行级框：在 region 里增加可选 `lines: [{bbox, text}]`，整段替换 reader 提取；
- 字符级 OCR：把识别文本作为 unit 的 `source.plain` 覆盖（扫描件没有可提取文本时）；
- 多栏/跨页：分析结果的 `order` 与 `page` 已能表达，后续可让 `continuation`
  链接读取分析给出的跨页段落。
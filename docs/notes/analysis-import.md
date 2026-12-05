# 外部版面分析导入（PP-OCR / PP-Structure）

翻译 pass 不再依赖单一启发式：任何检测器（PP-StructureV3、PP-OCR 版面分析、
SLANet、人工标注）都可以把结果写成一个小而中性的 JSON，交给 `--analysis`。

## 中性格式

坐标统一为 **PDF 点**，原点在页面左下角（PDF user space），与 layout/write
内部使用的 micro-point 只差 1e6 缩放。

```json
{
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

1. **分类覆盖**：段落中心落在区域框内（或覆盖率最高）时，`label` 经映射
   覆盖段落 class；`TableCell` 不被覆盖，`table` 标签本身不映射（表格由 cell
   分割处理）。
2. **阅读顺序**：见上。
3. **表格优先级**：显式 `--cell-grid`（SLANet）> 分析结果 tables > 页面矢量规则。
   分析出的表格转成 `TableGrid` 后走同一条 cell 分割路径，每个 cell 变一个
   Trans 单元。

## 标签映射（`torcular_docmodel::analysis::class_for_label`）

| detector label | SemClass |
| --- | --- |
| text / paragraph / abstract / content / text_block | Body |
| title / doc_title / paragraph_title / heading / section_title | Heading |
| caption / figure_title / table_title / figure_caption / table_caption | Caption |
| header / page_header | Header |
| footer / page_footer / number / page_number / footnote | Footer |
| reference | Reference |
| equation / formula / formula_number | Formula |
| list / list_item | ListItem |
| code | Code |
| figure / image / chart / seal / header_image / footer_image | Abandon |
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

## 未来的扩展点

- 行级框：在 region 里增加可选 `lines: [{bbox, text}]`，整段替换 reader 提取；
- 字符级 OCR：把识别文本作为 unit 的 `source.plain` 覆盖（扫描件没有可提取文本时）；
- 多栏/跨页：分析结果的 `order` 与 `page` 已能表达，后续可让 `continuation`
  链接读取分析给出的跨页段落。
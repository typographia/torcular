# v2 map 与字体/字号

## v2 map（已实现）

`torcular text <pdf> --map --blocks` 现在输出：

```json
{
  "schema": "torcular.translate-map.v2",
  "pages": [{ "page": 41, "segments": [
    { "bbox": [l, b, r, t], "source": "...", "target": "",
      "style": { "size": 18.0, "font": "MMPHFK+ACaslon-Regular" } }
  ] }]
}
```

- 每个 segment 带页码、页面坐标（pt，左下原点）、源文本、目标文本占位；
- `style.size` 取自 item 序的行字号，写入端已消费（`translate --map v2` 保留源字号：实测标题 18.0、正文 10.5）；
- `style.font` 目前只记录，不切换字面（见下）。

## 字体映射（待实现）

`font-map.json` 给出英文字体族 → 中文替换字体的经验表：

| 源字体族 | 目标 | 字号系数 |
| --- | --- | --- |
| Arial/Helvetica/Verdana/sans | Noto Sans CJK SC | 1.00 |
| Times/Caslon/Georgia/Serif | Noto Serif CJK SC | 1.00 |
| Courier/Consolas/Mono | Noto Sans Mono CJK SC | 0.95 |

规则理由：汉字为方块字，源字号可直接沿用；等宽字体略缩 0.95 以保持行宽。

**已接入**：`translate --font-map docs/notes/translate-m4/font-map.json` 在未给
`--font` 时按表的 `default.target` 选系统 CJK 面；系统只有 `.ttc` 集合，
`first_ttc_face()` 先抽出第一个 sfnt 再交给写入端。实测第 41 页：

```
中文译文：4TH PASS PAGES   CJKOverlay  11.02
中文译文：begged: Would ...  CJKOverlay   7.63
```

字号随 `style.size` 保留；中文比拉丁宽时写入端按 `scale_floor` 收缩（本例
22197 行收缩）。

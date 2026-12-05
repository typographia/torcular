# 版面检测/解析 SOTA 调研：RT-DocLayout 与 VLM 系（2026-11）

> 为翻译流水线选 layout head 的深度调研。结论先行：**主路径换 PP-DocLayoutV3（即 RT-DocLayout）**，扫描件 fallback 用 PaddleOCR-VL 0.9B；VLM 的 bbox 对字形级覆盖太粗，几何事实仍归 torcular。
> See also: [[cross-translate-reader-requirements]], [[cross-layout-testing-datasets]], [[mineru-pp-doclayoutv2]], [[typesafe-jev-system-one]]

## 一、RT-DocLayout（= PP-DocLayoutV3，ECCV 2026）

arXiv:2606.23344，PaddleOCR 团队（Cheng Cui 等），产品名 **PP-DocLayoutV3**。

### 架构（33M，RT-DETR 基座，从 PP-DocLayout_plus-L 初始化）

单个 query-based decoder 同时输出四件事：
- 类别 + 框（L1+GIoU）；
- **per-query 实例 mask**（MaskDINO 式，点采样 12,544 点/掩膜，75% 采样偏置到不确定区）；
- **阅读序**：非自回归的 query 两两优先级（antisymmetric logit，Eq.1），推理按投票和 V_j=Σσ(S_i,j) 排序（Eq.2）；序监督只在最后一层 decoder，损失 GCE(q=0.7)+局部窗口权重，**λ_order=50**（防 O(N²) 梯度稀释）。
- 数据增强「Physical Spatial Aware DA」：正弦网格曲面形变→投影变换两级，是 in-the-wild 鲁棒性的主要来源（Skew +14.11、Warp +4.57 消融）。

**耦合是命门**：阅读序与检测分开训则 RO edit 0.189——比 XYCut(0.074) 还差；联合训练 0.041（Table 3）。这是「掩膜+序+检测必须一个模型」的直接证据。

### 训练与评测

- 训练数据：**纯自建 38k 图、25 类带阅读序标注**（DocLayNet/DocGenome/OmniDocBench-train 均未用）；150 epochs, bs32。输入分辨率/backbone/query 数未公开——**从论文无法复训**，只能消费权重。
- **OmniDocBench v1.5**（表 1，换 layout 头、固定下游 PaddleOCR-VL-1.5-0.9B）：
  | 模型 | 参数 | FPS | Overall | RO Edit↓ |
  |---|---|---|---|---|
  | DocLayout-YOLO | 20M | 107.4 | 87.29 | 0.169 |
  | PP-DocLayoutV2 | 53M | 110.9 | 93.56 | 0.042 |
  | MinerU2.5 (VLM 1.2B) | — | 2.4 | 91.31 | 0.051 |
  | **RT-DocLayout** | 33M | **132.1** | **94.50** | 0.042 |
- 干净文档上阅读序与 V2 打平（0.042/0.042）；**真正增益是畸变鲁棒性**（Real5: RT 92.05 vs V2 85.83 vs DocLayout-YOLO 74.07；Skew 子集 77.55→91.66）。132.1 FPS 是 A100 bs32 口径。
- 未发布检测 mAP（无 COCODet/DocLayNet AP）、无 mask 质量指标、无 limitations 章节——架构层面与 DocLayout-YOLO 不可直接比。

### 可得性（torcular 关键项）

- **Apache-2.0**；HF：`PaddlePaddle/PP-DocLayoutV3` + `_safetensors` + **官方 `PP-DocLayoutV3_onnx`**；社区 ONNX 运行器（含 Node/web 包 @snowfluke/ppu-doclayout）；仅 33M 一档，无 S/M 变体。HF 卡亮点：多点 bbox（非两点框）+ 级联错误显著减少；是 PaddleOCR-VL-1.5/1.6 与 GLM-OCR、Xiaomi-OCR 的统一 layout 模块。
- 运行入口：`PaddleOCR: LayoutDetection(model_name="PP-DocLayoutV3")`。

### 对 torcular 的评估

33M、Apache-2.0、官方 ONNX、框+mask+阅读序一次出——**几乎就是 torcular layout head 的规格书**。风险：25 类是 PaddleOCR 专用类目需重映射；无检测 mAP 需自测（DocLayNet extra 本地就有）；阅读序增益仅在畸变文档上，干净 PDF 上与 V2 持平。落地路径：ONNX → torcular 侧推理（wasm/CPU 可行性需实测），输出接 `LayoutPage.block` IoU 归组 + mask 用于 keep-out 精修（替代/增强前述 SAM 提案）。

## 二、VLM 文档解析系（OmniDocBench v1.6_full 榜）

| 模型 | 规格 | Overall | TextEdit↓ | CDM | TEDS | RO Edit↓ | 许可 |
|---|---|---|---|---|---|---|---|
| **PaddleOCR-VL-1.6** | **0.9B** | **96.34** | 0.033 | 97.53 | 94.76 | 0.128 | Apache-2.0 |
| MinerU2.5-Pro-2605 | 1.2B | 95.75 | 0.036 | 97.45 | 93.42 | 0.120 | 代码 AGPLv3 |
| PaddleOCR-VL-1.5/1.0 | 0.9B | 94.93/94.18 | 0.038/0.040 | 96.89/95.91 | 91.67/90.65 | 0.130 | Apache-2.0 |
| MinerU2.5-2509 | 1.2B | 93.04 | 0.045 | 95.77 | 87.88 | 0.130 | 同上 |
| dots.ocr | ~3B | 90.77 | 0.048 | 89.95 | 87.18 | 0.138 | **MIT** |
| DeepSeek-OCR-2 | 3B(570M 激活) | 90.25 | 0.050 | 91.84 | 83.89 | 0.144 | MIT |
| HunyuanOCR | 1B | 89.95 | 0.088 | 87.68 | 91.01 | 0.171 | 腾讯社区许可（排除欧盟/英国/韩国商用） |
| MonkeyOCR-pro-3B | 3B | 88.57 | 0.074 | 88.74 | 84.35 | 0.189 | 商用需另行书面许可 |
| olmOCR-2 | 7B/3B | 不在主表 | olmOCR-Bench 82.4（自家榜第一） | — | — | — | Apache-2.0 |

**核心事实：≤1B 专项模型反超 3B/7B 通用模型**；bbox 故事最好的单 pass VLM 是 dots.ocr（单 JSON：bbox+11 类 DocLayout 类目+阅读序排序+Markdown/HTML/LaTeX；自测 layout F1@0.5:0.95 0.845 vs DocLayout-YOLO 0.733）。

### 逐模型要点

- **PaddleOCR-VL**（0.9B=NaViT ~0.3B + ERNIE-4.5-0.3B）：两阶段——PP-DocLayoutV2 出版面+阅读序 → 原生分辨率裁剪区域识别（109 语言）；NaRT 嵌套阅读序树；输出 bbox 版面 JSON + markdown（表格 HTML、公式 LaTeX）。峰值 VRAM <8GB，A100 ~1.22 页/s（质量档）。官方 vLLM recipe。缺口：跨页表格结构还原。
- **MinerU2.5**（1.2B，Qwen2-VL 系）：解耦两步（全页 grounding → 原生分辨率 crop 识别）；middle_json 每段带 bbox+阅读序 index；官方最低 8GB VRAM，vLLM 2.12 fps/A100；CPU 仅支持 pipeline 后端。**refs/layout/mineru 本地实证**（v3.0.8）：HF `opendatalab/MinerU2.5-2509-1.2B` 硬编码（`mineru/utils/enum_class.py:99`），引擎 transformers/vllm(-async)/lmdeploy/mlx/http（`mineru/backend/vlm/vlm_analyze.py`），`batch_two_step_extract`（:457），`vlm_magic_model.py:323-445` 按 index 重关联 caption/footnote；**v3.0 pipeline 已从 AGPL DocLayout-YOLO 换成 PP-DocLayoutV2**（README.md:101）——opendatalab 自己采纳了百度头，佐证路线判断。
- **dots.ocr**（AIMv2+1.7B LLM，MIT，vLLM≥0.11 官方集成）：prompt 切换 layout-only/OCR-only/grounding 任务；8GB 可跑 16GB 舒适；中文 RO Edit 0.067 全表最佳。坑：字符像素密度过高解析失败（200 DPI 渲染、<11.3MP 最优）、连续特殊符号（`...`/`___`）无限重复、图片不解析、批量吞吐未优化。
- **DeepSeek-OCR-2**（SAM-base+CLIP-large→3B MoE）：光学上下文压缩路线，v1 的 `<|grounding|>` 可出 bbox；v2 主打 markdown；A100-40G ~20 万页/天；SGLang 有未决精度 bug。
- **olmOCR-2**（Qwen2.5-VL-7B，RLVR 训练）：**纯线性 markdown，无 bbox**——对 torcular 的 overlay 需求基本无用；但 finetune 数据/管线全开放（olmOCR-mix ~270k 页）。
- **HunyuanOCR**：1B、任务 prompt 制、100+ 语言；密集文本 ED 0.088 全组最弱；许可有地域排除。
- **Chandra 2**（4B）：块级 bbox JSON + 图表结构化，但**权重非商用**（收入 <$2M 才免费）——本地优先路线实质出局。

### VLM 对翻译管线的真实增量（vs 10-30M 检测器）

1. 阅读序原生输出（好模型 0.12-0.17）；2. **语义关联**（caption↔图/表、footnote↔正文、页眉页脚→abandon）——检测器不会；3. 表格 HTML/公式 LaTeX 结构（翻译单元格、公式保真必需）；4. 扫描件 det+rec 一体。
**但 bbox 是块级、token 量化的，做不了字形级 overlay**——数字 PDF 场景 torcular 的 glyph 坐标仍是最准的几何源。结论维持：**数字 PDF 主路径用检测器头（~20ms/页、可 CPU），VLM 只做扫描/无文本层 fallback + 表格/公式结构来源**。

### 已知失效面（选型与测试集设计直接相关）

高字符密度（渲染 DPI 策略）、重复循环、多栏文本伪表格化、**水印被转写进正文**（单 pass VLM 不去水印；MinerU 旧 pipeline 有专门水印模型，VLM 模式没有）、手写/模糊扫描崩溃（MinerU 在 Notes 页 text ED 0.98）、DeepSeek-OCR-2 SGLang 精度 bug、PaddleOCR-VL 跨页表格断链。

## 三、最终架构建议

1. **数字 PDF 主 head：PP-DocLayoutV3/RT-DocLayout**（33M、Apache-2.0、ONNX、框+mask+阅读序）——比 DocLayout-YOLO 多 mask 与序、比 V2 小 20M 且更快；DocLayout-YOLO 作已知量备胎。
2. **扫描/无文本层 fallback：PaddleOCR-VL 0.9B**（Apache-2.0、<8GB、官方 vLLM；内部就是 PP-DocLayoutV2——同族栈）。
3. **表格/公式结构**：由 VLM fallback 顺带产出；数字 PDF 的表格优先用 torcular 几何 + 专用表模型（RapidTable TEDS 82.5 榜首）。
4. **几何权威恒为 torcular**：VLM bbox 仅做块级路由与语义标签，字形 overlay、擦除框、QA 掩膜全部来自 `LayoutPage`/`DisplayList`。
5. **许可红线**：MinerU 代码 AGPLv3（只可外部进程调用，不可链接）；MonkeyOCR/Chandra 商用受限；排除后干净可嵌入的是 PaddleOCR 系（Apache-2.0）与 dots.ocr（MIT）。

## 来源

[arXiv 2606.23344](https://arxiv.org/abs/2606.23344) · [PP-DocLayoutV3 HF](https://huggingface.co/PaddlePaddle/PP-DocLayoutV3) · [PP-DocLayoutV3_onnx](https://huggingface.co/PaddlePaddle/PP-DocLayoutV3_onnx) · [PP_DocLayout_ONNX 社区](https://github.com/xulihang/PP_DocLayout_ONNX) · [OmniDocBench](https://github.com/opendatalab/OmniDocBench) · [MinerU2.5 HF](https://huggingface.co/opendatalab/MinerU2.5-2509-1.2B) · [MinerU paper](https://arxiv.org/abs/2509.22186) · [dots.ocr](https://github.com/rednote-hilab/dots.ocr) · [dots.ocr paper](https://arxiv.org/abs/2512.02498) · [PaddleOCR-VL report](https://ernie.baidu.com/blog/publication/PaddleOCR-VL_Technical_Report.pdf) · [vLLM PaddleOCR-VL recipe](https://docs.vllm.ai/projects/recipes/en/stable/PaddlePaddle/PaddleOCR-VL.html) · [DeepSeek-OCR](https://github.com/deepseek-ai/DeepSeek-OCR) · [olmOCR-2](https://allenai.org/blog/olmocr-2) · [HunyuanOCR](https://github.com/Tencent-Hunyuan/HunyuanOCR) · [MonkeyOCR](https://github.com/Yuliang-Liu/MonkeyOCR) · [Chandra 2](https://www.datalab.to/blog/chandra-2)

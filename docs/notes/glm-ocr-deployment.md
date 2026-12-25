# glm-ocr — 智谱 GLM-OCR 0.9B 部署记录（CPU bf16，已归档）

> 原 `ort-head/glm-ocr/` 沙盒已删除；这里保留部署踩坑记录供外部 OCR provider
> 参考。OCR 不在引擎内执行，由外部模块（GPU，或 wasm 的 host 增强）提供。
> 与 PP 系 ONNX 管线（版面模型归档于 `../models/`，OCR 模型已移除）并行。
> GLM-OCR = CogViT 0.4B 视觉编码器 + GLM-0.5B 解码器，MIT 许可，
> OmniDocBench v1.5 94.62。管线配合 PP-DocLayoutV3（版面）+ VLM（识别）。

## 内容

| 文件 | 说明 |
|---|---|
| `model/` | ModelScope `ZhipuAI/GLM-OCR` 全量（model.safetensors 2.5GB bf16 + tokenizer.json 6.5MB + 配置） |
| `run_glm_ocr.py` | transformers 5.x 推理脚本（CPU bf16，chat template 二段式） |
| `render_*.png` / `*_ocr.md` | 输入页与识别输出 |

## 环境

```sh
uv venv --python 3.10 .venv
uv pip install --python .venv/bin/python \
    torch torchvision --index-url https://download.pytorch.org/whl/cpu
uv pip install --python .venv/bin/python "transformers>=4.57" accelerate \
    pillow numpy einops tokenizers sentencepiece tiktoken
# 模型: modelscope.cn/models/ZhipuAI/GLM-OCR（国内快; HF 走 hf-mirror.com）
```

## 运行

```sh
../scripts/torcular render paper.pdf 1 --out render_zh_96.png --dpi 96
systemd-run --user --scope -q -p MemoryMax=5G -p MemorySwapMax=0 \
    .venv/bin/python run_glm_ocr.py render_zh_96.png --max-new 768
```

Prompt 三选一（模型硬约束）：`Text Recognition:` / `Formula Recognition:` /
`Table Recognition:`；信息抽取按 README 的 JSON schema 直接中文提问。

## 实测（本机 CPU bf16，MemoryMax 5G）

| 页面 | 加载 | 输入 token | 输出 | 速度 |
|---|---|---|---|---|
| CJK 产品介绍 96dpi | 1.7s | 1114 | 484 tok | **4.6 tok/s**（106s） |
| Elsevier 论文页 96dpi | 0.8s | 922 | 394 tok | **4.6 tok/s**（86s） |

输出为**结构化 markdown**：中文全文准确、表格重组为 md 表、英文论文保留
LaTeX 上标（`Souvik Sengupta$^a*$`）——与 PP-OCR 管线的字符级输出形成质变差。

## 集成踩坑记录（transformers 5.20.2）

1. `tokenizer_config.json` 的 `backend` 引用 `tokenizer.json`——**必须下载**，
   否则 TokenizersBackend 初始化失败（装 sentencepiece/tiktoken 也救不了）
2. processor 的 `apply_chat_template` 在 5.x **只渲染文本**（返回 str），
   张量化要二段式：`processor(text=[prompt], images=[image], return_tensors="pt")`
3. 消息里的 image 必须是 **PIL 对象**（路径字符串会 string-indices 崩溃）
4. 视频处理链要求 **torchvision**（Glm46VVideoProcessor import），CPU 轮子即可
5. 输入 token 数 = 像素预算驱动（96dpi 页 ≈ 922-1114 token）；CPU bf16
   4.6 tok/s → 单页 1.5-2 分钟，批量/生产走 vLLM/SGLang（官方 recipe 有）

## 路线对比结论

| | PP 系 ONNX 管线（../models） | GLM-OCR VLM |
|---|---|---|
| 速度（CPU） | **全页 ~5s** | 全页 ~106s |
| 输出 | 字符框 + 文本（几何保留） | 结构化 markdown（表格/公式/上标） |
| 可选性 | 逐行框精确，供 1:1 回写 | 版面语义与阅读序自然，供重排 |
| 定位 | 数字 PDF 1:1 翻译主线的扫描件兜底 | 高质量重排/摘要场景、复杂表格 |

# MinerU 推理服务启动机制

> MinerU 如何启动百度技术栈模型的推理：全部模型已迁移至 PyTorch，不再使用 Paddle Inference
> See also: [[mineru-overview]], [[cross-layout-algorithms]]

## 关键发现：MinerU 已脱离 PaddlePaddle 原生推理

MinerU 虽然使用百度开发的模型 (PP-DocLayoutV2, PP-OCRv4 等)，但**推理引擎全部基于 PyTorch**，不依赖 `paddle.inference.Predictor`。

---

## 一、推理后端架构

### 模型注册与初始化链

```
用户调用 MinerU
  → MineruPipelineModel / MineruHybridModel (model_init.py)
  → AtomModelSingleton.get_atom_model()  ← 单例，全局共享
  → atom_model_init(model_name, **kwargs)
  → 按类型分发:
      Layout → pp_doclayout_v2_model_init()  → PyTorch + HuggingFace Transformers
      OCR    → ocr_model_init()              → PyTorch (PaddleOCR 架构 PyTorch 重写)
      MFR    → UniMERNet / PPFormulaNet      → PyTorch + HuggingFace Transformers
      Table  → SLANet+ (ONNX) / UNet (ONNX)  → ONNX Runtime
```

### 各模型推理后端

| 模型 | 原始框架 | MinerU 实际推理 | 模型格式 |
|------|---------|---------------|---------|
| PP-DocLayoutV2 | PaddlePaddle | **PyTorch + Transformers** | HuggingFace (config.json + model.safetensors) |
| PP-OCRv4 (det/rec/cls) | PaddlePaddle | **PyTorch 重写** | .pt (state_dict) |
| UniMERNet (公式) | — | PyTorch + Transformers | HuggingFace |
| SLANet+ (表格) | PaddlePaddle | **ONNX Runtime** | .onnx |
| UNet (有线表格) | — | ONNX Runtime | .onnx |

---

## 二、PP-DocLayoutV2 推理启动

### 初始化

```python
# model_init.py:86
def pp_doclayout_v2_model_init(weight, device='cpu'):
    model = PPDocLayoutV2LayoutModel(weight, device)
    return model

# pp_doclayoutv2.py:907-908
self.config = PPDocLayoutV2Config.from_pretrained(self.model_dir)     # ← HuggingFace
self.model = PPDocLayoutV2ForObjectDetection.from_pretrained(         # ← HuggingFace
    self.model_dir, config=self.config
)
self.model.to(self.device)
self.model.eval()
```

**关键**: `from_pretrained()` 是 HuggingFace Transformers 的标准加载方式，模型权重格式为 `model.safetensors`，不是 Paddle 的 `.pdmodel/.pdiparams`。

### 推理调用

```python
# hybrid_analyze.py
images_layout_res = hybrid_pipeline_model.layout_model.batch_predict(
    np_images, batch_size=min(8, batch_ratio * LAYOUT_BASE_BATCH_SIZE)
)
```

---

## 三、OCR 推理启动 (PytorchPaddleOCR)

### 架构重写

MinerU 将 PaddleOCR 的 C++ 推理代码**用纯 PyTorch 重写**：

```
PaddleOCR 原版:
  paddle.inference.Config → paddle.inference.Predictor → .pdmodel + .pdiparams

MinerU PytorchPaddleOCR:
  arch_config.yaml → BaseModel(nn.Module) → .pt state_dict → torch.no_grad()
```

### 网络动态构建

```python
# base_ocr_v20.py — 核心基类
class BaseOCRV20:
    def build_net(self, **kwargs):
        self.net = BaseModel(self.config, **kwargs)  # ← nn.Module

    def load_pytorch_weights(self, weights_path):
        self.net.load_state_dict(torch.load(weights_path, weights_only=True))

    def inference(self, inputs):
        with torch.no_grad():
            return self.net(inputs)

# base_model.py — 动态网络构建
class BaseModel(nn.Module):
    def __init__(self, config):
        self.backbone = build_backbone(config["Backbone"])  # MobileNetV3, PPLCNetV3, etc.
        self.neck = build_neck(config["Neck"])               # RSEFPN, LKPAN, etc.
        self.head = build_head(config["Head"])               # DBHead, CTCHead, ClsHead
```

### 模型选择流程

```python
# pytorch_paddle.py:184-191
models_config = yaml.safe_load("models_config.yml")  # 语言→模型映射
det, rec, dict_file = get_model_params(lang, config)
det_model_path = auto_download_and_get_model_root_path(f"models/OCR/paddleocr_torch/{det}")
rec_model_path = auto_download_and_get_model_root_path(f"models/OCR/paddleocr_torch/{rec}")
```

### arch_config.yaml 示例

```yaml
# 模型文件名作为 key，动态构建对应网络
Multilingual_PP-OCRv3_det_infer:
  model_type: det
  algorithm: DB
  Backbone: {name: MobileNetV3, scale: 0.5}
  Neck: {name: RSEFPN, out_channels: 96}
  Head: {name: DBHead, k: 50}

seal_PP-OCRv4_det_infer:
  model_type: det
  Backbone: {name: PPLCNetV3, scale: 0.75}
  Neck: {name: RSEFPN, out_channels: 96}
  Head: {name: DBHead, k: 50}
```

模型权重文件名 (如 `seal_PP-OCRv4_det_infer.pt`) 与 YAML key 匹配，`get_arch_config()` 据此查找网络结构定义。

---

## 四、设备管理

```python
# config_reader.py — 自动选择推理设备
def get_device():
    1. MINERU_DEVICE_MODE 环境变量
    2. torch.cuda → "cuda"
    3. torch.backends.mps → "mps"      # Apple Silicon
    4. torch_npu.npu → "npu"            # 华为昇腾
    5. torch.gcu → "gcu"                # 国产 GPU
    6. torch.musa → "musa"              # 摩尔线程
    7. torch.mlu → "mlu"                # 寒武纪
    8. torch.sdaa → "sdaa"              # 算能
    9. 默认 → "cpu"
```

---

## 五、模型下载

```python
# models_download_utils.py
def auto_download_and_get_model_root_path(relative_path):
    model_source = os.getenv('MINERU_MODEL_SOURCE', "huggingface")
    # huggingface → hf_snapshot_download
    # modelscope   → ms_snapshot_download
```

| 模型 | HuggingFace 仓库路径 |
|------|---------------------|
| PP-DocLayoutV2 | `opendatalab/PDF-Extract-Kit-1.0/models/Layout/PP-DocLayoutV2` |
| OCR | `opendatalab/PDF-Extract-Kit-1.0/models/OCR/paddleocr_torch/` |
| SLANet+ | `opendatalab/PDF-Extract-Kit-1.0/models/TabRec/SlanetPlus/slanet-plus.onnx` |

---

## 六、完整推理链路

```
用户: magic-pdf -p document.pdf
  │
  ├─ model_init.py: AtomModelSingleton 初始化
  │   ├─ Layout: PPDocLayoutV2LayoutModel
  │   │   └─ HuggingFace from_pretrained → PyTorch model.eval()
  │   ├─ OCR: PytorchPaddleOCR
  │   │   ├─ TextDetector: arch_config.yaml → BaseModel → .pt state_dict
  │   │   ├─ TextRecognizer: 同上
  │   │   └─ TextClassifier: 同上
  │   └─ Table: ONNX Runtime (.onnx)
  │
  ├─ hybrid_analyze.py / pipeline_analyze.py
  │   ├─ PDF → pypdfium2 渲染图像
  │   ├─ layout_model.batch_predict(images) → bbox 检测
  │   ├─ ocr_model.ocr(crops) → 文字识别
  │   └─ table_model(crops) → 表格结构
  │
  └─ 结果组装 → DoclingDocument / JSON / Markdown
```

---

## 七、对迁移的启示

1. **MinerU 模型全部已转 PyTorch/ONNX** — 不依赖 PaddlePaddle 运行时，可直接复用
2. **OCR 模型的 PyTorch 重写方案值得参考** — arch_config.yaml → 动态网络构建 是一种轻量的模型迁移方式
3. **模型与 PDF 库解耦** — 推理只处理图像/裁剪区域，与 PDFium 无关
4. **如需在 PDFium 项目中集成 AI 版面检测**: 直接引入 PP-DocLayoutV2 的 PyTorch 权重和 Transformers 模型定义即可

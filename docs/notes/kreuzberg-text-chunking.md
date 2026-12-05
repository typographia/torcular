# Kreuzberg 文本分块策略

> Fixed / Semantic / Token 三种分块算法 + YAML/Markdown 特殊处理
> See also: [[kreuzberg-overview]], [[kreuzberg-layout-assembly]]

## 概述

Kreuzberg 提供三种文本分块策略，用于将提取的文档内容切分为适合 embedding 和检索的片段。

- **来源**: `crates/kreuzberg/src/chunking/`
- **位置**: 后处理管线中的 ChunkingProcessor

---

## ChunkingConfig

```rust
pub struct ChunkingConfig {
    pub max_characters: usize,           // 每块最大字符数
    pub overlap: usize,                  // 块间重叠
    pub trim: bool,                      // 修剪边界空白
    pub chunker_type: ChunkerType,       // 分块器类型
    pub sizing: ChunkSizing,             // 按字符 or 按 Token
    pub prepend_heading_context: bool,   // 追加标题层级上下文
    pub embedding: Option<EmbeddingConfig>,
    pub preset: Option<String>,
}
```

### ChunkerType

| 类型 | 说明 |
|------|------|
| `Text` | 通用分块器，按空白/标点分割 |
| `Markdown` | 保留 Markdown 结构 |
| `Yaml` | 按 YAML/JSON 键分割（每叶节点一块）|

### ChunkSizing

| 类型 | 说明 |
|------|------|
| `Characters` | Unicode 字符计数（默认）|
| `Tokenizer` | Token 计数（需 HuggingFace tokenizer）|

---

## 1. Fixed-Size 分块（字符）

### 默认参数

| 参数 | 默认值 |
|------|--------|
| `max_characters` | 1000 |
| `overlap` | 200 |
| `trim` | true |

### 特点

- 按词边界分割（不切断单词）
- Unicode 字符计数
- 可配置重叠保持上下文
- 快速且内存高效

### 示例

```
原文: 2500 字符
max_characters: 1000
overlap: 200

Chunk 0: chars[0..1000]
Chunk 1: chars[800..1800]    ← 重叠 200 字符
Chunk 2: chars[1600..2500]
```

---

## 2. Semantic 分块

基于启发式规则检测语义边界，在结构变化处切分。

### 检测的语义边界

| 信号 | 检测方式 | 优先级 |
|------|----------|--------|
| ATX 标题 | `#` 开头 | 高 |
| Setext 标题 | `===` / `---` 下划线 | 高 |
| 代码块 | ``` 围栏 / ≥4 空格缩进 | 高 |
| 表格 | `\|` 管道 + `---` 分隔行 | 高 |
| 数学公式 | Unicode 数学符号 / LaTeX 模式 | 高 |
| 法律定义 | `" means "`, `" shall mean "` | 中 |
| 操作条款 | "shall", "agree", "transfer" | 中 |
| 签名块 | "signature", "signed by", "date:" | 中 |
| 附件/附录 | "schedule", "annex", "appendix" | 中 |

### 优先级规则

```
高精度结构信号（标题/代码/表格）
  → 先检测
关键词模式（法律/签名）
  → 后检测
避免在结构中间切分
```

### 输出

每个分块获得 `ChunkType` 语义分类标签。

---

## 3. Token-Based 分块

- **需启用**: `chunking-tokenizers` feature flag
- **Tokenizer**: HuggingFace tokenizers

### 支持的模型

| 模型 | 说明 |
|------|------|
| `Xenova/gpt-4o` | GPT-4o Token 计数 |
| `Xenova/cl100k_base` | Claude/Tiktoken 兼容 |
| `bert-base-uncased` | BERT Tokenizer |

### 缓存

- 内存: `tokenizers::Tokenizer` 对象缓存
- 磁盘: `~/.cache/huggingface/` 默认路径
- 首次使用自动下载

### 工作方式

```
1. 加载 HuggingFace Tokenizer
2. 计算 max_characters 对应的 token 数
3. 按 token 边界分割（非字符边界）
4. overlap 按 token 数计算
```

---

## 4. YAML/JSON 特殊分块

- **类型**: `ChunkerType::Yaml`
- **策略**: BFS 遍历，每个叶节点一个分块

### 处理逻辑

```
1. 解析 YAML/JSON
2. BFS 遍历所有键
3. 叶节点（标量值）→ 独立分块
4. 包含完整键路径前缀: "# database > primary > host"
5. 解析失败 → 回退到 Text 分块
```

---

## 5. Markdown 特殊分块

- **类型**: `ChunkerType::Markdown`
- **策略**: 保留 Markdown 结构完整性

### 特性

- 保留标题层级
- `prepend_heading_context` = true 时追加标题路径
- 保持代码块和表格结构完整
- 不在结构中间切分

### 标题上下文

```markdown
## Methods
### Neural Network Architecture
内容...

# 分块时追加:
## Methods > Neural Network Architecture
内容...
```

---

## 输出格式

```rust
pub struct Chunk {
    pub content: String,
    pub chunk_type: ChunkType,
    pub embedding: Option<Vec<f32>>,
    pub metadata: ChunkMetadata,
}

pub struct ChunkMetadata {
    pub byte_start: usize,
    pub byte_end: usize,
    pub token_count: Option<usize>,
    pub chunk_index: usize,
    pub total_chunks: usize,
    pub first_page: Option<usize>,
    pub last_page: Option<usize>,
    pub heading_context: Option<HeadingContext>,
}
```

### 元数据字段

| 字段 | 说明 |
|------|------|
| `byte_start/end` | 原文中的字节偏移 |
| `token_count` | Token 数（启用时）|
| `chunk_index` | 零基索引 |
| `total_chunks` | 总分块数 |
| `first_page/last_page` | 对应原文页码范围 |
| `heading_context` | Markdown 标题路径 |

---

## 策略选择建议

| 场景 | 推荐策略 |
|------|----------|
| RAG / Embedding | Semantic（语义边界保留上下文）|
| LLM Token 限制 | Token-Based（精确控制 token 数）|
| 通用文档 | Fixed（简单高效）|
| 配置文件/结构化数据 | YAML（保留键结构）|
| Markdown 文档 | Markdown（保留标题层级）|
| 法律文档 | Semantic（法律术语边界检测）|

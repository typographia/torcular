# Kreuzberg Tree-Sitter 代码智能集成

> 通过 tree-sitter-language-pack 为 248 种语言提供结构化代码解析
> See also: [[kreuzberg-overview]], [[kreuzberg-text-chunking]]

## 概述

Kreuzberg 通过 `tree-sitter-language-pack` crate (v1.4.1) 集成 tree-sitter，
为 248 种编程语言提供代码结构提取：函数、类、导入、符号、文档注释等。

- **Feature flag**: `tree-sitter`
- **核心 crate**: `tree-sitter-language-pack` (TSLP)
- **按需加载**: 语法首次使用时下载并缓存

---

## 架构

```
源代码文件
  → MIME 检测 ("text/x-source-code")
  → 语言检测 (扩展名 / shebang)
  → TreeSitterConfig → ProcessConfig
  → tslp::process(source, config)
  → ProcessResult
  → ExtractionResult.code_intelligence
```

---

## 配置

### TreeSitterConfig

```rust
pub struct TreeSitterConfig {
    pub enabled: bool,                    // 默认: true
    pub cache_dir: Option<PathBuf>,       // 语法缓存目录
    pub languages: Option<Vec<String>>,   // 预下载语言列表
    pub groups: Option<Vec<String>>,      // 预下载语言组
    pub process: TreeSitterProcessConfig, // 处理选项
}
```

### TreeSitterProcessConfig

```rust
pub struct TreeSitterProcessConfig {
    pub structure: bool,               // 提取结构项 (函数/类等) 默认: true
    pub imports: bool,                 // 提取 import 语句    默认: true
    pub exports: bool,                 // 提取 export 语句    默认: true
    pub comments: bool,                // 提取注释            默认: false
    pub docstrings: bool,              // 提取文档注释        默认: false
    pub symbols: bool,                 // 提取符号定义        默认: false
    pub diagnostics: bool,             // 包含解析诊断        默认: false
    pub chunk_max_size: Option<usize>, // 最大分块字节数      默认: None
    pub content_mode: CodeContentMode, // 内容渲染模式        默认: Chunks
}
```

### CodeContentMode

| 模式 | 说明 |
|------|------|
| `Chunks` | TSLP 语义分块作为内容（默认）|
| `Raw` | 原始源代码作为内容 |
| `Structure` | 仅输出函数/类标题 + 文档注释（无代码体）|

---

## 语言检测

### 两级检测策略

```
Level 1: 扩展名检测（快速，无 I/O）
  tslp::detect_language_from_path("main.py") → "python"
  │
  ├─ 成功 → 直接使用
  └─ 失败 → Level 2

Level 2: Shebang 检测（需读文件）
  读取文件首行
  tslp::detect_language_from_content(source)
  #!/usr/bin/env python → "python"
  │
  ├─ 成功 → 使用
  └─ 失败 → UnsupportedFormat 错误
```

### 248 语言支持

通过 `tree-sitter-language-pack` 的预编译语法覆盖:

| 语言组 | 示例语言 |
|--------|----------|
| Web | JavaScript, TypeScript, HTML, CSS, Vue, Svelte |
| Systems | Rust, C, C++, Go, Zig, Odin |
| JVM | Java, Kotlin, Scala, Groovy |
| Scripting | Python, Ruby, PHP, Perl, Lua |
| .NET | C#, F#, Visual Basic |
| Functional | Haskell, OCaml, Erlang, Elixir, Clojure |
| Shell | Bash, Fish, PowerShell, Zsh |
| Data | SQL, GraphQL, protobuf, TOML, YAML |
| ... | 共 248 种 |

语法按需下载，缓存在 `~/.cache/tree-sitter-language-pack/v{version}/libs/`。

---

## 解析管线

### Step 1: CodeExtractor 注册

```rust
// extractors/mod.rs
#[cfg(feature = "tree-sitter")]
registry.register(Arc::new(CodeExtractor::new()))?;
```

`CodeExtractor` 实现 `Plugin` + `DocumentExtractor` trait，
处理 MIME 为 `text/x-source-code` 的文件。

### Step 2: ProcessConfig 构建

```rust
fn build_process_config(language: &str, config: &ExtractionConfig) -> tslp::ProcessConfig {
    if let Some(ref ts_config) = config.tree_sitter {
        let pc: tslp::ProcessConfig = (&ts_config.process).into();
        return tslp::ProcessConfig {
            language: Cow::Owned(language.to_string()),
            ..pc
        };
    }
    tslp::ProcessConfig::new(language)  // 使用默认配置
}
```

### Step 3: TSLP 处理

```rust
let result: tslp::ProcessResult = tslp::process(&source, &process_config)?;
```

### Step 4: 结果转换

```rust
// ProcessResult → FormatMetadata::Code → ExtractionResult
ExtractionResult {
    content: rendered_content,      // 按模式渲染的文本
    code_intelligence: ProcessResult, // 完整结构信息
    ...
}
```

---

## 提取的结构信息

### ProcessResult

```rust
pub struct ProcessResult {
    pub chunks: Vec<CodeChunk>,          // 语义代码块
    pub metrics: FileMetrics,            // 文件统计
    pub structure: Vec<StructureItem>,   // 结构元素
    pub imports: Vec<ImportInfo>,        // 导入语句
    pub exports: Vec<ExportInfo>,        // 导出语句
    pub comments: Vec<CommentInfo>,      // 注释
    pub docstrings: Vec<DocstringInfo>,  // 文档注释
    pub symbols: Vec<SymbolInfo>,        // 符号定义
    pub diagnostics: Vec<Diagnostic>,   // 解析诊断
}
```

### 结构项 (StructureItem)

| 类型 | 说明 |
|------|------|
| 函数 | 具名/匿名/异步/生成器函数 |
| 类 | 类定义 |
| 接口 | 接口定义 |
| 结构体 | Rust struct 等 |
| 枚举 | 枚举类型 |
| 方法 | 类/结构体方法 |
| 属性 | 类属性/字段 |
| 构造函数 | 构造函数 |
| 模块 | 模块/命名空间 |
| 类型别名 | type alias |

### 导入/导出

```rust
pub struct ImportInfo {
    pub path: String,        // 导入路径
    pub items: Vec<String>,  // 导入的项
    pub alias: Option<String>, // 别名
}

pub struct ExportInfo {
    pub name: String,        // 导出名
    pub is_default: bool,    // 是否默认导出
}
```

### 文档注释

支持多种格式的自动检测:

| 格式 | 语言 | 标记 |
|------|------|------|
| JSDoc | JavaScript/TypeScript | `/** ... */` |
| Python Docstring | Python | `"""..."""` 或 `'''...'''` |
| Google Style | Python | Args/Returns/Raises 段 |
| NumPy Style | Python | Parameters/Returns 节 |
| Sphinx | Python | `:param:` / `:returns:` |
| RustDoc | Rust | `///` / `//!` |
| JavaDoc | Java | `/** ... */` |

### 符号信息

```rust
pub struct SymbolInfo {
    pub name: String,          // 符号名
    pub kind: SymbolKind,      // 函数/类/变量等
    pub span: Span,            // 位置范围
    pub metadata: HashMap<...>, // 额外元数据
}
```

### 诊断信息

```rust
pub struct Diagnostic {
    pub severity: Severity,    // Error / Warning / Info / Hint
    pub span: Span,            // 位置
    pub message: String,       // 错误消息
}
```

---

## 语义分块

### 代码专用分块

tree-sitter 的分块在 Kreuzberg 分块管线中有**优先权**:

```rust
// 若有 tree-sitter 分块结果，直接使用
if let Some(code_chunks) = try_code_chunks(result) {
    result.chunks = Some(code_chunks);
    // 可选: 计算 embeddings
}
```

### 分块策略

TSLP 的语义分块:
- 基于 AST 节点边界切分
- 保持函数/类完整
- `chunk_max_size` 控制上限
- 超限时在最近的 AST 边界切分

### 内容渲染

三种模式下的渲染逻辑:

| 模式 | 渲染方式 |
|------|----------|
| `Chunks` | 每块带上下文标题 (## 类, ### 其他) |
| `Raw` | 完整源代码，围栏代码块 |
| `Structure` | 仅标题列表 + 文档注释 |

---

## 错误处理

| 错误类型 | 场景 |
|----------|------|
| `UnsupportedFormat` | 语言检测失败 |
| `Parsing` | tree-sitter 处理失败 |
| 缓存错误 | 语法下载/缓存问题 |

---

## 与分块管线的集成

```
代码文件 → CodeExtractor → ProcessResult
  │
  ├─ 有 chunks → 直接使用 TSLP 语义分块
  │     每个 chunk 带位置、符号上下文
  │
  └─ 无 chunks → 回退到 Kreuzberg 通用分块
        Fixed / Semantic / Token 策略
```

代码文件**优先**使用 tree-sitter 的 AST 感知分块，
跳过通用文本分块管线，保留代码结构完整性。

---

## CLI 命令

```bash
# 预下载所有语法
kreuzberg tree-sitter download --all

# 下载特定语言
kreuzberg tree-sitter download --languages python,rust,go

# 下载语言组
kreuzberg tree-sitter download --groups web,systems
```

---

## 关键设计特点

1. **懒加载** — 语法首次使用时下载，不阻塞启动
2. **Feature gate** — `tree-sitter` 可选，不增加基础构建体积
3. **无自定义查询** — 完全依赖 TSLP 预构建查询，无 .scm 文件
4. **优先分块** — 代码文件跳过通用分块，使用 AST 感知分块
5. **统一元素** — 输出统一 `OcrElement` 风格的结构化数据
6. **可配置粒度** — 从仅结构到完整代码，4 级控制

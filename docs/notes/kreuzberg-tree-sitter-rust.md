# Tree-Sitter Rust 语言解析实例

> 以 Rust 为例详解 tree-sitter 如何从源代码提取结构化信息
> See also: [[kreuzberg-tree-sitter]]

## 概述

以 Rust 为具体语言，展示 tree-sitter 如何将源代码解析为 AST，
再通过查询提取函数、结构体、impl 块等结构信息。

关键组件链路:
```
tree-sitter-rust grammar (grammar.js)
  → 编译为 Rust parser (动态库 .so/.dylib)
  → 解析源码为 CST (Concrete Syntax Tree)
  → TSLP 内置查询 (.scm patterns) 匹配 CST 节点
  → 输出 ProcessResult (structure/imports/exports/...)
```

---

## Rust AST 节点类型

tree-sitter-rust grammar 定义了以下关键节点类型（来自 `node-types.json`）:

### 声明节点 (`_declaration_statement`)

| 节点类型 | Rust 语法 | 说明 |
|----------|-----------|------|
| `function_item` | `fn foo() {}` | 函数定义（含函数体）|
| `function_signature_item` | `fn foo();` | 函数签名（trait 中无体）|
| `struct_item` | `struct Foo {}` | 结构体 |
| `enum_item` | `enum Foo {}` | 枚举 |
| `impl_item` | `impl Foo {}` | impl 块 |
| `trait_item` | `trait Foo {}` | trait 定义 |
| `type_item` | `type Foo = Bar;` | 类型别名 |
| `const_item` | `const X: i32 = 0;` | 常量 |
| `static_item` | `static X: i32 = 0;` | 静态变量 |
| `mod_item` | `mod foo;` | 模块声明 |
| `use_declaration` | `use foo::bar;` | use 导入 |
| `extern_crate_declaration` | `extern crate foo;` | 外部 crate |
| `foreign_mod_item` | `extern "C" {}` | FFI 块 |
| `union_item` | `union Foo {}` | 联合体 |
| `associated_type` | `type T;` in trait | 关联类型 |
| `macro_definition` | `macro_rules! ...` | 宏定义 |
| `macro_invocation` | `foo!()` | 宏调用 |
| `attribute_item` | `#[derive(...)]` | 属性 |
| `inner_attribute_item` | `#![feature(...)]` | 内部属性 |
| `let_declaration` | `let x = 1;` | 局部变量绑定 |
| `empty_statement` | `;` | 空语句 |

### 注释节点

| 节点类型 | 语法 | 字段 |
|----------|------|------|
| `line_comment` | `// ...` | — |
| `block_comment` | `/* ... */` | `doc`, `inner`, `outer` |
| `doc_comment` (field) | `/// ...` 或 `//! ...` | 嵌入在 line/block_comment 中 |
| `outer_doc_comment_marker` | `///` | 外部文档注释标记 |
| `inner_doc_comment_marker` | `//!` | 内部文档注释标记 |

### 类型节点 (`_type`)

| 节点类型 | Rust 语法 |
|----------|-----------|
| `generic_type` | `Vec<T>` |
| `array_type` | `[T; N]` |
| `reference_type` | `&T`, `&mut T` |
| `pointer_type` | `*const T`, `*mut T` |
| `tuple_type` | `(T1, T2)` |
| `function_type` | `fn(T) -> R` |
| `abstract_type` | `impl Trait` |
| `dynamic_type` | `dyn Trait` |
| `never_type` | `!` |
| `bounded_type` | `T: Trait + Send` |
| `removed_trait_bound` | `T: ~const Trait` |
| `primitive_type` | `i32`, `u8`, `bool`, ... |
| `type_identifier` | 自定义类型名 |
| `scoped_type_identifier` | `std::io::Result` |

---

## 实际解析示例

### Rust 源代码

```rust
use std::collections::HashMap;

/// A document extractor.
pub struct Extractor {
    name: String,
    config: Config,
}

impl Extractor {
    /// Create a new extractor.
    pub fn new(name: String) -> Self {
        Self { name, config: Config::default() }
    }

    async fn process(&self, input: &str) -> Result<String> {
        Ok(input.to_string())
    }
}
```

### 解析为 CST (简化)

```
source_file
├── use_declaration              ← imports 提取
│   ├── argument: scoped_identifier ["std", "collections", "HashMap"]
├── attribute_item               ← (注释标记)
│   └── line_comment → doc_comment  ← docstrings 提取
├── struct_item                  ← structure 提取 (StructureKind::Struct)
│   ├── name: "Extractor"
│   ├── visibility_modifier: "pub"
│   └── field_list
│       ├── field_identifier: "name" → type_identifier: "String"
│       └── field_identifier: "config" → type_identifier: "Config"
├── impl_item                    ← structure 提取 (StructureKind::Impl)
│   ├── type_identifier: "Extractor"
│   └── body:
│       ├── function_item        ← structure 提取 (StructureKind::Method)
│       │   ├── name: "new"
│       │   ├── visibility_modifier: "pub"
│       │   ├── parameters
│       │   └── block (函数体)
│       └── function_item        ← structure 提取 (StructureKind::Method)
│           ├── name: "process"
│           │   ├── async: true
│           │   ├── self_parameter: "&self"
│           │   ├── parameters: "input: &str"
│           │   ├── return_type: "Result<String>"
│           │   └── block (函数体)
```

### ProcessResult 输出

```json
{
  "structure": [
    {
      "kind": "Struct",
      "name": "Extractor",
      "visibility": "pub",
      "signature": "pub struct Extractor { name: String, config: Config }",
      "doc_comment": "A document extractor.",
      "children": []
    },
    {
      "kind": "Impl",
      "name": "Extractor",
      "children": [
        {
          "kind": "Method",
          "name": "new",
          "visibility": "pub",
          "signature": "pub fn new(name: String) -> Self",
          "doc_comment": "Create a new extractor."
        },
        {
          "kind": "Method",
          "name": "process",
          "signature": "async fn process(&self, input: &str) -> Result<String>"
        }
      ]
    }
  ],
  "imports": [
    { "path": "std::collections::HashMap", "items": ["HashMap"] }
  ],
  "docstrings": [
    { "text": "A document extractor.", "format": "RustDoc" },
    { "text": "Create a new extractor.", "format": "RustDoc" }
  ],
  "symbols": [
    { "name": "Extractor", "kind": "Struct" },
    { "name": "new", "kind": "Method" },
    { "name": "process", "kind": "Method" }
  ],
  "diagnostics": [],
  "chunks": [...]
}
```

---

## TSLP 查询机制

### highlights.scm 中的关键模式

tree-sitter-rust 提供的查询文件定义了如何识别各类节点:

```scheme
;; 函数定义
(function_item (identifier) @function)
(function_signature_item (identifier) @function)

;; 文档注释
(line_comment (doc_comment)) @comment.documentation
(block_comment (doc_comment)) @comment.documentation

;; 宏调用
(macro_invocation
  macro: (identifier) @function.macro
  "!" @function.macro)

;; 方法调用
(call_expression
  function: (field_expression
    field: (field_identifier) @function.method))

;; 关键字
"fn" @keyword
"struct" @keyword
"impl" @keyword
"trait" @keyword
"pub" @keyword
"async" @keyword
"use" @keyword
"mod" @keyword
```

### TSLP 如何使用这些查询

TSLP 的 `process()` 函数内部:

```
1. 加载 Rust 语法 (动态库)
2. 解析源码 → CST
3. 执行内置查询匹配:
   - 匹配 function_item → StructureKind::Function
   - 匹配 impl_item 内的 function_item → StructureKind::Method
   - 匹配 struct_item → StructureKind::Struct
   - 匹配 use_declaration → ImportInfo
   - 匹配 doc_comment 字段 → DocstringInfo
4. 提取每个节点的:
   - name (identifier 子节点文本)
   - signature (完整声明文本)
   - visibility (pub 修饰符)
   - doc_comment (相邻 doc_comment 节点)
   - span (字节范围)
5. 构建 ProcessResult
```

---

## Rust 特有细节

### 函数修饰符提取

| 修饰符 | 对应 AST | 提取为 |
|--------|----------|--------|
| `pub` | `visibility_modifier` | `visibility: "pub"` |
| `pub(crate)` | `visibility_modifier` | `visibility: "pub(crate)"` |
| `async` | `function_item` 的 `async` 字段 | `is_async: true` |
| `const` | `function_item` 的 `const` 字段 | `is_const: true` |
| `unsafe` | `function_item` 的 `unsafe` 字段 | `is_unsafe: true` |
| `extern` | `extern_modifier` | `is_extern: true` |

### 泛型与生命周期

```
fn foo<'a, T: Clone + 'a>(x: &'a T) -> T

CST 节点:
  type_parameters → [lifetime("a"), type_identifier("T")]
  trait_bounds → [type_identifier("Clone"), lifetime("a")]
  parameters → [parameter: reference_type(lifetime("a"), type_identifier("T"))]
  return_type → type_identifier("T")

提取: signature 字段包含完整泛型签名
```

### where 子句

```rust
fn foo<T>(x: T) where T: Clone + Send

CST: impl_item/function_item
  └── where_clause
       └── where_predicate
            ├── bounded_type → type_identifier("T")
            └── trait_bounds → [Clone, Send]
```

### 文档注释区分

| 类型 | 语法 | AST 标记 |
|------|------|----------|
| 普通 | `// comment` | `line_comment` (无 doc 字段) |
| 外部文档 | `/// doc` | `line_comment(doc_comment, outer)` |
| 内部文档 | `//! doc` | `line_comment(doc_comment, inner)` |
| 块文档 | `/** doc */` | `block_comment(doc_comment, outer)` |

TSLP 通过 `doc_comment` 子节点的存在判断是否为文档注释。

---

## 嵌套结构处理

```
impl Item                        ← StructureKind::Impl
  ├── 关联函数 new()             ← StructureKind::Method (children)
  ├── 方法 process(&self)        ← StructureKind::Method (children)
  └── 关联类型                   ← StructureKind::Other

trait Service                    ← StructureKind::Trait
  ├── required fn start()        ← children
  ├── provided fn stop() {}      ← children
  └── associated type Output     ← children

mod network                     ← StructureKind::Module
  ├── struct Connection         ← children (if inline)
  └── fn connect()              ← children
```

TSLP 将嵌套结构展平为 `children: Vec<StructureItem>`，保留层级关系。

---

## 语法缓存

Rust 语法动态库的缓存路径:

```
~/.cache/tree-sitter-language-pack/v{version}/libs/
  └── rust.{so,dylib,dll}    ← 编译后的 Rust parser

首次使用时下载，后续直接加载动态库。
```

---

## 关键源码参考

| 组件 | 来源 |
|------|------|
| Rust grammar | [tree-sitter/tree-sitter-rust](https://github.com/tree-sitter/tree-sitter-rust) |
| node-types.json | 定义所有 AST 节点类型和字段 |
| highlights.scm | 节点匹配查询模式 |
| TSLP process() | [kreuzberg-dev/tree-sitter-language-pack](https://github.com/kreuzberg-dev/tree-sitter-language-pack) |
| CodeExtractor | `kreuzberg/crates/kreuzberg/src/extractors/code.rs` |

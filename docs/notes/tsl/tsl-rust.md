# Rust Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Rust
- **文件扩展名**: `.rs`
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-rust
- **TSLP 版本**: 0.24.2

## AST 节点类型 (node-types.json)

### 抽象类型层级 (Supertypes)

| 抽象类型 | 子类型 |
|----------|--------|
| `_declaration_statement` | `associated_type`, `attribute_item`, `const_item`, `empty_statement`, `enum_item`, `extern_crate_declaration`, `foreign_mod_item`, `function_item`, `function_signature_item`, `impl_item`, `inner_attribute_item`, `let_declaration`, `macro_definition`, `macro_invocation`, `mod_item`, `static_item`, `struct_item`, `trait_item`, `type_item`, `union_item`, `use_declaration` |
| `_expression` | `_literal`, `array_expression`, `assignment_expression`, `async_block`, `await_expression`, `binary_expression`, `block`, `break_expression`, `call_expression`, `closure_expression`, `compound_assignment_expr`, `const_block`, `continue_expression`, `field_expression`, `for_expression`, `gen_block`, `generic_function`, `identifier`, `if_expression`, `index_expression`, `loop_expression`, `macro_invocation`, `metavariable`, `match_expression`, `parenthesized_expression`, `range_expression`, `reference_expression`, `return_expression`, `scoped_identifier`, `self`, `struct_expression`, `try_block`, `try_expression`, `tuple_expression`, `type_cast_expression`, `unary_expression`, `unit_expression`, `unsafe_block`, `while_expression`, `yield_expression` |
| `_literal` | `boolean_literal`, `char_literal`, `float_literal`, `integer_literal`, `raw_string_literal`, `string_literal` |
| `_literal_pattern` | `boolean_literal`, `char_literal`, `float_literal`, `integer_literal`, `negative_literal`, `raw_string_literal`, `string_literal` |
| `_pattern` | `_`, `_literal_pattern`, `captured_pattern`, `const_block`, `generic_pattern`, `identifier`, `macro_invocation`, `mut_pattern`, `or_pattern`, `range_pattern`, `ref_pattern`, `reference_pattern`, `remaining_field_pattern`, `scoped_identifier`, `slice_pattern`, `struct_pattern`, `tuple_pattern`, `tuple_struct_pattern` |
| `_type` | `abstract_type`, `array_type`, `bounded_type`, `dynamic_type`, `function_type`, `generic_type`, `macro_invocation`, `metavariable`, `never_type`, `pointer_type`, `primitive_type`, `reference_type`, `removed_trait_bound`, `scoped_type_identifier`, `tuple_type`, `type_identifier`, `unit_type` |

### 核心结构节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `source_file` | children: `_declaration_statement`* (root) | 根节点，Rust 源文件 |
| `block` | children: `_declaration_statement`*, `_expression`*, `expression_statement`*, `label`* | 代码块 `{...}` |
| `expression_statement` | children: `_expression` | 表达式后加分号 |
| `declaration_list` | children: `_declaration_statement`* | 声明列表 (impl body) |
| `field_declaration_list` | children: `field_declaration`* | 结构体字段列表 |
| `enumeration_field_list` | children: `field_declaration`*, `enum_variant`* | 枚举体字段列表 |

### 函数节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `function_item` | name(`identifier`), parameters(`parameters`), return_type?(`_type`), body(`block`), type_parameters?(`type_parameters`) | 函数定义 `fn name<T>(params) -> Ret { body }` |
| `function_signature_item` | name(`identifier`), parameters(`parameters`), return_type?(`_type`), type_parameters?(`type_parameters`) | 函数签名 (trait 中无函数体) |
| `closure_expression` | parameters(`closure_parameters`), return_type?(`_type`), body(`_expression`/`block`) | 闭包 `\|params\| { body }` |
| `function_type` | parameters, return_type?, trait? | 函数类型指针 `fn(T) -> U` |
| `parameters` | children: `parameter`*, `self_parameter`?, `variadic_parameter`? | 函数参数列表 |
| `parameter` | children: `identifier`?, pattern? | 具名参数 |
| `self_parameter` | -- | `self`, `&self`, `mut self`, `&mut self` |
| `variadic_parameter` | pattern | 可变参数 |

### 结构体/枚举/联合体节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `struct_item` | name(`type_identifier`), type_parameters?, body?(`field_declaration_list`/`ordered_field_declaration_list`) | 结构体定义 `struct Name<T> { fields }` |
| `enum_item` | name(`type_identifier`), type_parameters?, body?(`enumeration_variant_list`) | 枚举定义 `enum Name<T> { variants }` |
| `union_item` | name(`type_identifier`), type_parameters?, body?(`field_declaration_list`) | 联合体定义 `union Name { fields }` |
| `enum_variant` | name(`identifier`), body?, value? | 枚举变体 `Name(fields)` / `Name = value` |
| `field_declaration` | name(`field_identifier`), type(`_type`) | 结构体字段 `name: Type` |
| `struct_expression` | name(`type_identifier`/`scoped_type_identifier`), body | 结构体实例化 `Name { field: val }` |

### Trait/Impl 节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `trait_item` | name(`type_identifier`), type_parameters?, bounds?(`trait_bounds`), body(`declaration_list`) | trait 定义 `trait Name<T> { ... }` |
| `impl_item` | type(`_type`), trait?(`_type`), type_parameters?, body(`declaration_list`) | impl 块 `impl<T> Trait for Type { ... }` |
| `associated_type` | name(`type_identifier`), type_parameters?, bounds?(`trait_bounds`) | 关联类型 `type Name: Bounds` |
| `trait_bounds` | children: `_type`+, `lifetime`+ | trait 约束 `T: Trait + 'a` |
| `abstract_type` | trait(`_type`), children: `type_parameters`? | 抽象类型 `impl Trait` |

### 类型节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `type_identifier` | -- | 自定义类型标识符 |
| `primitive_type` | -- | 原始类型 (i32, u8, f64, bool, char, str 等) |
| `array_type` | element(`_type`), length?(`_expression`) | 数组类型 `[T; N]` |
| `reference_type` | type(`_type`) | 引用类型 `&T`, `&mut T` |
| `pointer_type` | children: `_type` | 原始指针 `*const T`, `*mut T` |
| `slice_type` | children: `_type` | 切片类型 `[T]` (无 size) |
| `tuple_type` | children: `_type`* | 元组类型 `(A, B, C)` |
| `generic_type` | type(`_type`), type_arguments(`type_arguments`) | 泛型类型 `Vec<T>` |
| `bounded_type` | children: `_type`+, `lifetime`+, `use_bounds`+ | trait 约束类型 `T: Trait + 'a` |
| `function_type` | parameters, return_type?, trait? | 函数指针类型 `fn(T) -> U` |
| `dynamic_type` | trait(`_type`) | 动态类型 `dyn Trait` |
| `never_type` | -- | 永不返回类型 `!` |
| `unit_type` | -- | 单元类型 `()` |
| `scoped_type_identifier` | path, name(`type_identifier`) | 路径限定的类型 `std::collections::HashMap` |
| `removed_trait_bound` | -- | 移除的 trait bound `T: !Send` |

### 类型参数与泛型

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `type_parameters` | children: `type_parameter`*, `lifetime_parameter`*, `const_parameter`* | 类型参数列表 `<T, 'a, const N: usize>` |
| `type_parameter` | name(`type_identifier`), bounds?, default_type? | 类型参数 `T: Trait = Default` |
| `lifetime_parameter` | name(`lifetime`), bounds? | 生命周期参数 `'a: 'b` |
| `const_parameter` | name(`identifier`), type(`_type`), value? | const 参数 `const N: usize` |
| `type_arguments` | children: `_type`+, `type_binding`*, `lifetime`*, `const_argument`* | 类型实参 `<T, 'a, N>` |
| `type_binding` | name(`type_identifier`), type_arguments?, type(`_type`) | 关联类型绑定 `Iterator<Item = T>` |
| `generic_function` | function(`_expression`), type_arguments(`type_arguments`) | 泛型函数调用 `foo::<T>()` |
| `generic_type_with_turbofish` | type, type_arguments | turbofish 语法 `Type::<T>` |

### 模块/导入节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `mod_item` | name(`identifier`) | 模块声明 `mod name;` 或 `mod name { ... }` |
| `use_declaration` | argument(`use_list`/`scoped_use_list`/`use_as_clause`/`use_wildcard`/`identifier`/`scoped_identifier`/`self`/`super`/`crate`) | use 声明 `use std::collections::HashMap;` |
| `use_list` | children: 各 use 项 | use 列表 `{a, b, c}` |
| `scoped_use_list` | path, list | 路径限定的 use 列表 `path::{a, b}` |
| `use_as_clause` | path, alias(`identifier`) | use 重命名 `path as alias` |
| `extern_crate_declaration` | name, alias? | `extern crate name;` |
| `foreign_mod_item` | body | `extern "C" { ... }` |

### 变量声明

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `let_declaration` | pattern(`_pattern`), type?(`_type`), value?(`_expression`), alternative?(`else_block`) | `let pat: Type = value else { ... }` |
| `const_item` | name(`identifier`), type?(`_type`), value?(`_expression`) | `const NAME: Type = value;` |
| `static_item` | name(`identifier`), type?(`_type`), value?(`_expression`) | `static NAME: Type = value;` |

### 表达式节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `call_expression` | function(`_expression`), arguments(`arguments`) | 函数调用 `fn(args)` |
| `field_expression` | value(`_expression`), field(`field_identifier`) | 字段访问 `expr.field` |
| `index_expression` | -- | 索引 `expr[index]` |
| `method_call_expression` | -- | 方法调用 (由 call_expression + field_expression 组合) |
| `binary_expression` | left, operator, right | 二元运算 |
| `unary_expression` | operand, operator (`-`, `!`, `*`, `&`) | 一元运算 |
| `assignment_expression` | left, right | 赋值 `expr = expr` |
| `compound_assignment_expr` | left, operator (`+=` 等), right | 复合赋值 `expr += expr` |
| `type_cast_expression` | value(`_expression`), type(`_type`) | 类型转换 `expr as Type` |
| `reference_expression` | children: `_expression` | 引用 `&expr`, `&mut expr` |
| `try_expression` | children: `_expression` | try 表达式 `expr?` |
| `await_expression` | children: `_expression` | await `expr.await` |
| `range_expression` | -- | 范围 `start..end`, `start..=end` |
| `return_expression` | children: `_expression`? | return 语句 |
| `break_expression` | -- | break 语句 |
| `continue_expression` | -- | continue 语句 |
| `if_expression` | condition, consequence, alternative? | if 表达式 |
| `match_expression` | -- | match 表达式 |
| `for_expression` | pattern(`_pattern`), value(`_expression`), body(`block`) | for 循环 `for pat in expr { body }` |
| `while_expression` | condition, body(`block`) | while 循环 |
| `loop_expression` | body(`block`) | loop 循环 `loop { body }` |
| `struct_expression` | name, body | 结构体实例化 |
| `async_block` | children: `block` | async 块 `async { ... }` |
| `unsafe_block` | children: `block` | unsafe 块 `unsafe { ... }` |
| `try_block` | children: `block` | try 块 `try { ... }` |
| `const_block` | body | const 块 `const { ... }` |
| `gen_block` | -- | gen 块 `gen { ... }` |

### 模式节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `identifier` | -- | 标识符模式 (绑定) |
| `captured_pattern` | -- | `pat @ pattern` |
| `or_pattern` | -- | `pat1 \| pat2` |
| `struct_pattern` | type | 结构体模式 `Name { field, .. }` |
| `tuple_pattern` | -- | 元组模式 `(a, b, c)` |
| `tuple_struct_pattern` | type | 元组结构体模式 `Variant(a, b)` |
| `slice_pattern` | -- | 切片模式 `[first, .., last]` |
| `ref_pattern` | -- | `ref pat` |
| `reference_pattern` | -- | `&pat` / `&mut pat` |
| `mut_pattern` | -- | `mut pat` |
| `range_pattern` | -- | `1..=10` |
| `remaining_field_pattern` | -- | `..` |
| `generic_pattern` | type_arguments | 泛型模式 `Variant::<T>(...)` |

### 属性与宏

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `attribute_item` | children: `attribute` | 外部属性 `#[attr]` |
| `inner_attribute_item` | children: `attribute` | 内部属性 `#![attr]` |
| `attribute` | value?(`_expression`), arguments?(`token_tree`) | 属性内容 |
| `macro_invocation` | macro(`identifier`/`scoped_identifier`/`metavariable`), children: `token_tree` | 宏调用 `name!{...}` |
| `macro_definition` | name(`identifier`) | 宏定义 `macro_rules! name { ... }` |
| `macro_rule` | children: `token_tree` | 单条宏规则 |

### 注释

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `line_comment` | doc?(`doc_comment`), inner?(`inner_doc_comment_marker`), outer?(`outer_doc_comment_marker`) | 行注释 `//` / `///` / `//!` |
| `block_comment` | doc?(`doc_comment`), inner?(`inner_doc_comment_marker`), outer?(`outer_doc_comment_marker`) | 块注释 `/* */` / `/** */` / `/*! */` |

Rust 注释有三种变体:
- 普通注释: `// comment`, `/* comment */`
- 外部文档注释: `/// doc`, `/** doc */` (outer doc)
- 内部文档注释: `//! doc`, `/*! doc */` (inner doc)

`doc_comment` 子节点表示文档内容，`outer_doc_comment_marker` / `inner_doc_comment_marker` 标记注释类型。

### Where 子句

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `where_clause` | children: `where_predicate`* | `where T: Trait, 'a: 'b` |
| `where_predicate` | left(`_type`/`lifetime`), bounds(`trait_bounds`) | 单个 where 约束 |

### Lifetime

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `lifetime` | -- | 生命周期 `'a` |

### 标识符类型

| 节点类型 | 说明 |
|----------|------|
| `identifier` | 普通标识符 |
| `field_identifier` | 字段名标识符 |
| `type_identifier` | 类型名标识符 |
| `scoped_identifier` | 路径限定标识符 `std::io::Result` |
| `scoped_type_identifier` | 路径限定类型标识符 |
| `self` | `self` 关键字 |
| `crate` | `crate` 关键字 (路径) |
| `super` | `super` 关键字 (路径) |
| `metavariable` | 宏元变量 `$var` |

## SCM 查询模式

### highlights.scm

**标识符:**

| 模式 | @capture | 说明 |
|------|----------|------|
| `(type_identifier)` | `@type` | 类型标识符 |
| `(primitive_type)` | `@type.builtin` | 原始类型 (i32, u8 等) |
| `(field_identifier)` | `@property` | 字段标识符 |

**标识符约定:**

| 模式 | @capture | 说明 |
|------|----------|------|
| `((identifier) @constant (#match? @constant "^[A-Z][A-Z\\d_]+$'"))` | `@constant` | 全大写标识符 (常量) |
| `((identifier) @constructor (#match? @constructor "^[A-Z]"))` | `@constructor` | 大写开头的标识符 (枚举构造函数) |
| `((scoped_identifier path: (identifier) @type) (#match? @type "^[A-Z]"))` | `@type` | 路径中大写开头的标识符视为类型 |
| `((scoped_identifier path: (scoped_identifier name: (identifier) @type)) (#match? @type "^[A-Z]"))` | `@type` | 嵌套路径中大写开头的标识符 |
| `((scoped_type_identifier path: (identifier) @type) (#match? @type "^[A-Z]"))` | `@type` | 路径限定的类型中大写开头的路径 |
| `((scoped_type_identifier path: (scoped_identifier name: (identifier) @type)) (#match? @type "^[A-Z]"))` | `@type` | 嵌套路径限定的类型 |
| `(struct_pattern type: (scoped_type_identifier name: (type_identifier) @constructor))` | `@constructor` | 结构体模式中的限定类型名 |

**函数调用:**

| 模式 | @capture | 说明 |
|------|----------|------|
| `(call_expression function: (identifier) @function)` | `@function` | 函数调用 |
| `(call_expression function: (field_expression field: (field_identifier) @function.method))` | `@function.method` | 方法调用 |
| `(call_expression function: (scoped_identifier "::" name: (identifier) @function))` | `@function` | 路径限定的函数调用 `std::mem::swap` |
| `(generic_function function: (identifier) @function)` | `@function` | 泛型函数调用 `foo::<T>()` |
| `(generic_function function: (scoped_identifier name: (identifier) @function))` | `@function` | 路径限定的泛型函数调用 |
| `(generic_function function: (field_expression field: (field_identifier) @function.method))` | `@function.method` | 泛型方法调用 |

**宏:**

| 模式 | @capture | 说明 |
|------|----------|------|
| `(macro_invocation macro: (identifier) @function.macro "!" @function.macro)` | `@function.macro` | 宏调用名和 `!` 标记 |

**函数定义:**

| 模式 | @capture | 说明 |
|------|----------|------|
| `(function_item (identifier) @function)` | `@function` | 函数定义名 |
| `(function_signature_item (identifier) @function)` | `@function` | 函数签名名 |

**注释:**

| 模式 | @capture | 说明 |
|------|----------|------|
| `(line_comment)` | `@comment` | 行注释 |
| `(block_comment)` | `@comment` | 块注释 |
| `(line_comment (doc_comment))` | `@comment.documentation` | 行文档注释 |
| `(block_comment (doc_comment))` | `@comment.documentation` | 块文档注释 |

**括号/分隔符:**

| 模式 | @capture | 说明 |
|------|----------|------|
| `"(" / ")" / "[" / "]" / "{" / "}"` | `@punctuation.bracket` | 各种括号 |
| `(type_arguments "<" @punctuation.bracket ">" @punctuation.bracket)` | `@punctuation.bracket` | 类型参数 `<>` |
| `(type_parameters "<" @punctuation.bracket ">" @punctuation.bracket)` | `@punctuation.bracket` | 类型参数定义 `<>` |
| `"::" / ":" / "." / "," / ";"` | `@punctuation.delimiter` | 分隔符 |

**参数:**

| 模式 | @capture | 说明 |
|------|----------|------|
| `(parameter (identifier) @variable.parameter)` | `@variable.parameter` | 函数参数 |

**Lifetime:**

| 模式 | @capture | 说明 |
|------|----------|------|
| `(lifetime (identifier) @label)` | `@label` | 生命周期标签 |

**关键字 (完整列表):**

`"as"`, `"async"`, `"await"`, `"break"`, `"const"`, `"continue"`, `"default"`, `"dyn"`, `"else"`, `"enum"`, `"extern"`, `"fn"`, `"for"`, `"gen"`, `"if"`, `"impl"`, `"in"`, `"let"`, `"loop"`, `"macro_rules!"`, `"match"`, `"mod"`, `"move"`, `"pub"`, `"raw"`, `"ref"`, `"return"`, `"static"`, `"struct"`, `"trait"`, `"type"`, `"union"`, `"unsafe"`, `"use"`, `"where"`, `"while"`, `"yield"`, `(crate)`, `(mutable_specifier)`, `(use_list (self))`, `(scoped_use_list (self))`, `(scoped_identifier (self))`, `(super)` -- 全部标记为 `@keyword`

**特殊标识符:**

| 模式 | @capture | 说明 |
|------|----------|------|
| `(self)` | `@variable.builtin` | `self` 关键字作为内置变量 |

**字面量:**

| 模式 | @capture | 说明 |
|------|----------|------|
| `(char_literal)` / `(string_literal)` / `(raw_string_literal)` | `@string` | 字符串/字符字面量 |
| `(boolean_literal)` / `(integer_literal)` / `(float_literal)` | `@constant.builtin` | 布尔/整数/浮点字面量 |
| `(escape_sequence)` | `@escape` | 转义序列 |

**属性:**

| 模式 | @capture | 说明 |
|------|----------|------|
| `(attribute_item)` / `(inner_attribute_item)` | `@attribute` | 属性标注 |

**运算符:**

`"*"`, `"&"`, `"'"` -- 标记为 `@operator`

### injections.scm

| 模式 | @capture | 说明 |
|------|----------|------|
| `((macro_invocation (token_tree) @injection.content) (#set! injection.language "rust") (#set! injection.include-children))` | `@injection.content` | 宏调用的 token_tree 注入 Rust 语言 |
| `((macro_rule (token_tree) @injection.content) (#set! injection.language "rust") (#set! injection.include-children))` | `@injection.content` | 宏规则的 token_tree 注入 Rust 语言 |

Rust 的注入规则很简单: 所有宏调用和宏规则的 token_tree 内容都作为 Rust 语言解析。`injection.include-children` 确保子节点也参与解析。

### tags.scm

**ADT 定义 (结构体/枚举/联合体):**

```
(struct_item name: (type_identifier) @name) @definition.class
(enum_item name: (type_identifier) @name) @definition.class
(union_item name: (type_identifier) @name) @definition.class
```

- 三种 ADT 都标记为 `@definition.class`

**类型别名:**

```
(type_item name: (type_identifier) @name) @definition.class
```

- `type Name = ...` 也标记为 `@definition.class`

**方法定义:**

```
(declaration_list
  (function_item
    name: (identifier) @name) @definition.method)
```

- 只提取 impl 块内的函数 (通过 `declaration_list` 限定)

**函数定义:**

```
(function_item name: (identifier) @name) @definition.function
```

- 顶层函数定义 (包括 impl 内的，但 tags.scm 中作为 @definition.function)

**Trait 定义:**

```
(trait_item name: (type_identifier) @name) @definition.interface
```

- trait 标记为 `@definition.interface`

**模块定义:**

```
(mod_item name: (identifier) @name) @definition.module
```

**宏定义:**

```
(macro_definition name: (identifier) @name) @definition.macro
```

**函数调用引用:**

```
(call_expression function: (identifier) @name) @reference.call
(call_expression function: (field_expression field: (field_identifier) @name)) @reference.call
(macro_invocation macro: (identifier) @name) @reference.call
```

- 函数调用、方法调用、宏调用都标记为 `@reference.call`

**Impl 引用:**

```
(impl_item trait: (type_identifier) @name) @reference.implementation
(impl_item type: (type_identifier) @name !trait) @reference.implementation
```

- trait impl: 标记 trait 名
- inherent impl (无 trait): 标记类型名
- `!trait` 谓词排除 trait impl

## 结构化提取要点

### 函数/方法提取

- **函数**: `function_item` 节点，fields: `name`, `parameters`, `return_type`, `body`, `type_parameters`
- **函数签名**: `function_signature_item` (trait 中无 body 的函数)
- **闭包**: `closure_expression` 节点，parameters 为 `closure_parameters`，body 可以是表达式或 block
- **方法**: 在 `impl_item` 的 `declaration_list` 内的 `function_item`，通过 `self_parameter` 区分方法与关联函数
- **self 参数**: `self_parameter` 节点 (`self`, `&self`, `mut self`, `&mut self`)
- **泛型函数**: 通过 `generic_function` 节点表示 turbofish 语法调用

### 类/接口/结构体提取

- **结构体**: `struct_item` 节点
  - 有 body: `field_declaration_list` (具名字段) 或 `ordered_field_declaration_list` (元组结构体)
  - 无 body: unit 结构体
- **枚举**: `enum_item` 节点 -> `enumeration_variant_list` -> `enum_variant`
  - 每个变体可以有 body (元组/结构体形式) 或 value (判别值)
- **联合体**: `union_item` 节点 -> `field_declaration_list`
- **Trait**: `trait_item` 节点，body 为 `declaration_list`
  - 可包含 `function_signature_item`, `associated_type`, `const_item` 等
- **Impl**: `impl_item` 节点
  - inherent impl: `type` 字段 (无 `trait`)
  - trait impl: `trait` 字段 + `type` 字段

### 导入/模块提取

- **use 声明**: `use_declaration` 节点，`argument` 字段可以是:
  - `use_list` — `{a, b, c}`
  - `scoped_use_list` — `path::{a, b}`
  - `use_as_clause` — `path as alias`
  - `identifier` — 简单引入
  - `scoped_identifier` — 路径引入
  - `self` / `super` / `crate` — 特殊路径
- **mod**: `mod_item` 节点
- **extern crate**: `extern_crate_declaration` 节点

### 注释/文档提取

Rust 注释系统比其他语言更结构化:
- `line_comment` 和 `block_comment` 都有 `doc`、`inner`、`outer` 字段
- `doc_comment` 子节点标记文档内容
- `outer_doc_comment_marker` — `///` 或 `/**`
- `inner_doc_comment_marker` — `//!` 或 `/*!`
- 通过 `highlights.scm` 区分普通注释 (`@comment`) 和文档注释 (`@comment.documentation`)
- 注意: `tags.scm` 中没有文档注释关联模式 (与 JS/Go 不同)

### 特殊构造

- **Attribute**: `attribute_item` (外部 `#[...]`) 和 `inner_attribute_item` (内部 `#![...]`)
  - `attribute` 节点包含 value 和 arguments (token_tree)
- **宏系统**:
  - `macro_definition` — `macro_rules!` 定义
  - `macro_invocation` — 宏调用，包含 `token_tree` 子节点
  - `metavariable` — 宏元变量 `$var`
- **Lifetime**: `lifetime` 节点 (`'a`)
- **Where 子句**: `where_clause` -> `where_predicate` (left + bounds)
- **Never Type**: `never_type` (`!`)
- **Async/Await**: `async_block` 和 `await_expression`
- **Unsafe**: `unsafe_block`
- **Try**: `try_expression` (`expr?`) 和 `try_block`
- **Gen Block**: `gen_block` (generator 块)
- **Const Block**: `const_block` (`const { ... }`)
- **Let-else**: `let_declaration` 的 `alternative` 字段 (`let x = expr else { ... }`)
- **Pattern 类型**: 丰富的模式匹配节点 (struct_pattern, tuple_pattern, slice_pattern, or_pattern 等)
- **范围模式**: `range_pattern` (`1..=10`)
- **引用模式**: `reference_pattern` (`&pat`), `ref_pattern` (`ref pat`)

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构
- [kreuzberg-tree-sitter-rust.md](../kreuzberg-tree-sitter-rust.md) -- Rust 示例 (旧版)

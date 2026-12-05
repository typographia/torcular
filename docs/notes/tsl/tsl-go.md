# Go Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Go
- **文件扩展名**: `.go`
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-go
- **TSLP 版本**: 0.25.0

## AST 节点类型 (node-types.json)

### 抽象类型层级 (Supertypes)

| 抽象类型 | 子类型 |
|----------|--------|
| `_expression` | `binary_expression`, `call_expression`, `composite_literal`, `false`, `float_literal`, `func_literal`, `identifier`, `imaginary_literal`, `index_expression`, `int_literal`, `interpreted_string_literal`, `iota`, `nil`, `parenthesized_expression`, `raw_string_literal`, `rune_literal`, `selector_expression`, `slice_expression`, `true`, `type_assertion_expression`, `type_conversion_expression`, `type_instantiation_expression`, `unary_expression` |
| `_simple_statement` | `assignment_statement`, `dec_statement`, `expression_statement`, `inc_statement`, `send_statement`, `short_var_declaration` |
| `_simple_type` | `array_type`, `channel_type`, `function_type`, `generic_type`, `interface_type`, `map_type`, `negated_type`, `pointer_type`, `qualified_type`, `slice_type`, `struct_type`, `type_identifier` |
| `_statement` | `_simple_statement`, `block`, `break_statement`, `const_declaration`, `continue_statement`, `defer_statement`, `empty_statement`, `expression_switch_statement`, `fallthrough_statement`, `for_statement`, `go_statement`, `goto_statement`, `if_statement`, `labeled_statement`, `return_statement`, `select_statement`, `type_declaration`, `type_switch_statement`, `var_declaration` |
| `_type` | `_simple_type`, `parenthesized_type` |

### 核心结构节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `source_file` | children: `_statement`*, `function_declaration`*, `import_declaration`*, `method_declaration`*, `package_clause` | 根节点，Go 源文件 |
| `package_clause` | children: `package_identifier` | `package main` 声明 |
| `block` | children: `statement_list`? | 语句块 `{...}` |
| `statement_list` | children: `_statement`+ | 语句列表 |

### 函数/方法节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `function_declaration` | name(`identifier`), parameters(`parameter_list`), result?(`_simple_type`/`parameter_list`), body?(`block`), type_parameters?(`type_parameter_list`) | 函数声明 `func Name(params) (results) { body }` |
| `method_declaration` | name(`field_identifier`), receiver(`parameter_list`), parameters(`parameter_list`), result?(`_simple_type`/`parameter_list`), body?(`block`) | 方法声明 `func (r Type) Name(params) (results) { body }` |
| `func_literal` | parameters(`parameter_list`), result?(`_simple_type`/`parameter_list`), body(`block`) | 匿名函数 `func(params) { body }` |
| `function_type` | parameters(`parameter_list`), result?(`_simple_type`/`parameter_list`) | 函数类型 `func(params) results` |

**关键差异**: Go 的方法有 `receiver` 字段，函数的返回值通过 `result` 字段表示 (可以是单个 `_simple_type` 或 `parameter_list` 用于多返回值)。

### 参数与参数列表

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `parameter_list` | children: `parameter_declaration`*, `variadic_parameter_declaration`* | 参数列表 |
| `parameter_declaration` | name?(`identifier`*), type(`_type`) | 具名参数 `name type` |
| `variadic_parameter_declaration` | name?(`identifier`), type(`_type`) | 可变参数 `name ...type` |

### 类型节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `type_identifier` | -- | 自定义类型标识符 |
| `array_type` | element(`_type`), length(`_expression`) | 数组类型 `[N]T` |
| `slice_type` | element(`_type`) | 切片类型 `[]T` |
| `map_type` | key(`_type`), value(`_type`) | 映射类型 `map[K]V` |
| `pointer_type` | children: `_type` | 指针类型 `*T` |
| `channel_type` | value(`_type`) | 通道类型 `chan T`, `<-chan T`, `chan<- T` |
| `function_type` | parameters, result? | 函数类型 `func(T) U` |
| `interface_type` | children: `method_elem`*, `type_elem`* | 接口类型 `interface{...}` |
| `struct_type` | children: `field_declaration_list` | 结构体类型 `struct{...}` |
| `generic_type` | type(`type_identifier`/`qualified_type`/`negated_type`), type_arguments(`type_arguments`) | 泛型类型 `Type[T]` |
| `qualified_type` | package(`package_identifier`), name(`type_identifier`) | 包限定类型 `pkg.Type` |
| `negated_type` | children: `_type` | 否定类型 `~T` (Go 1.18+ 接口约束) |
| `type_parameter_list` | children: `type_parameter_declaration`+ | 类型参数列表 |
| `type_parameter_declaration` | name(`identifier`*), type(`type_constraint`) | 类型参数声明 |
| `type_constraint` | children: `_type`+ | 类型约束 `interface{...}` |
| `type_arguments` | children: `type_elem`+ | 类型实参 `[T1, T2]` |

### 结构体/接口成员

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `field_declaration_list` | children: `field_declaration`* | 结构体字段列表 |
| `field_declaration` | name?(`field_identifier`*), type(`_type`/`type_identifier`/`generic_type`/`qualified_type`), tag?(`interpreted_string_literal`/`raw_string_literal`) | 结构体字段，含 JSON tag 等 |
| `method_elem` | name(`field_identifier`), parameters(`parameter_list`), result? | 接口中的方法元素 |
| `type_elem` | children: `_type`+ | 接口中的类型嵌入元素 |

### 导入节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `import_declaration` | children: `import_spec` / `import_spec_list` | import 声明 |
| `import_spec` | name?(`blank_identifier`/`dot`/`package_identifier`), path(`interpreted_string_literal`/`raw_string_literal`) | 单个 import 说明 |
| `import_spec_list` | children: `import_spec`* | 多行 import 列表 |

import 的 `name` 字段:
- 空白: 正常导入
- `blank_identifier` (`_`): 侧效导入
- `dot` (`.`): 点导入
- `package_identifier`: 别名导入

### 表达式节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `call_expression` | function(`_expression`), arguments(`argument_list`), type_arguments?(`type_arguments`) | 函数调用 |
| `selector_expression` | operand(`_expression`), field(`field_identifier`) | 字段选择 `x.field` |
| `index_expression` | operand(`_expression`), index(`_expression`) | 索引访问 `a[i]` |
| `slice_expression` | operand(`_expression`), start?, end?, capacity? | 切片 `a[start:end:cap]` |
| `type_assertion_expression` | operand(`_expression`), type(`_type`) | 类型断言 `x.(Type)` |
| `type_conversion_expression` | type(`_type`), operand(`_expression`) | 类型转换 `Type(x)` |
| `type_instantiation_expression` | type(`_type`), children: `_type`+ | 泛型实例化 `Type[T]` |
| `composite_literal` | type, body(`literal_value`) | 复合字面量 `Type{...}` |
| `binary_expression` | left, operator, right | 二元运算 |
| `unary_expression` | operand, operator (`!`, `&`, `*`, `+`, `-`, `<-`, `^`) | 一元运算 |
| `send_statement` | channel(`_expression`), value(`_expression`) | 发送语句 `ch <- val` |

### 变量/常量声明

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `var_declaration` | children: `var_spec` / `var_spec_list` | `var` 声明 |
| `var_spec` | name(`identifier`*), type?(`_type`), value?(`expression_list`) | 单条 var 说明 |
| `short_var_declaration` | left(`expression_list`), right(`expression_list`) | 短变量声明 `x := expr` |
| `const_declaration` | children: `const_spec`* | `const` 声明 |
| `const_spec` | name(`identifier`*), type?(`_type`), value?(`expression_list`) | 单条 const 说明 |

### 控制流节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `for_statement` | body(`block`), children: `_expression`?/`for_clause`?/`range_clause`? | for 循环 |
| `for_clause` | initializer?(`_simple_statement`), condition?(`_expression`), update?(`_simple_statement`) | for 三段式 `for init; cond; update` |
| `range_clause` | left?(`expression_list`), right(`_expression`) | `for ... range x` |
| `if_statement` | initializer?(`_simple_statement`), condition(`_expression`), consequence(`block`), alternative?(`block`/`if_statement`) | if 语句 |
| `expression_switch_statement` | initializer?(`_simple_statement`), value?(`_expression`), children: `expression_case`*, `default_case`* | 表达式 switch |
| `type_switch_statement` | alias?(`expression_list`), initializer?(`_simple_statement`), value(`_expression`), children: `type_case`*, `default_case`* | 类型 switch `switch x.(type)` |
| `select_statement` | children: `communication_case`*, `default_case`* | select 语句 |
| `defer_statement` | children: `_expression` | `defer expr` |
| `go_statement` | children: `_expression` | `go expr` |

### 特殊标识符类型

| 节点类型 | 说明 |
|----------|------|
| `identifier` | 普通标识符 |
| `field_identifier` | 字段/方法名标识符 |
| `package_identifier` | 包名标识符 |
| `type_identifier` | 类型名标识符 |
| `label_name` | 标签标识符 |
| `blank_identifier` | 空白标识符 `_` |

### 注释

| 节点类型 | 说明 |
|----------|------|
| `comment` | 行注释 `//` 或块注释 `/* */` (extra node) |

## SCM 查询模式

### highlights.scm

| 模式 | @capture | 说明 |
|------|----------|------|
| `(call_expression function: (identifier) @function)` | `@function` | 函数调用中的标识符 |
| `(call_expression function: (identifier) @function.builtin (#match? @function.builtin "^(append\|cap\|close\|complex\|copy\|delete\|imag\|len\|make\|new\|panic\|print\|println\|real\|recover)$"))` | `@function.builtin` | Go 内置函数调用 |
| `(call_expression function: (selector_expression field: (field_identifier) @function.method))` | `@function.method` | 方法调用中的字段名 |
| `(function_declaration name: (identifier) @function)` | `@function` | 函数声明中的名称 |
| `(method_declaration name: (field_identifier) @function.method)` | `@function.method` | 方法声明中的名称 |
| `(type_identifier) @type` | `@type` | 类型标识符 |
| `(field_identifier) @property` | `@property` | 字段标识符 |
| `(identifier) @variable` | `@variable` | 普通标识符 |
| `["--" "-" "-=" ":=" "!" "!=" "..." "*" "*" "*=" "/" "/=" "&" "&&" "&=" "%" "%=" "^" "^=" "+" "++" "+=" "<-" "<" "<<" "<<=" "<=" "=" "==" ">" ">=" ">>" ">>=" "\|" "\|=" "\|\|" "~"]` | `@operator` | 运算符 |
| `["break" "case" "chan" "const" "continue" "default" "defer" "else" "fallthrough" "for" "func" "go" "goto" "if" "import" "interface" "map" "package" "range" "return" "select" "struct" "switch" "type" "var"]` | `@keyword` | 关键字 |
| `[(interpreted_string_literal) (raw_string_literal) (rune_literal)]` | `@string` | 字符串字面量 |
| `(escape_sequence) @escape` | `@escape` | 转义序列 |
| `[(int_literal) (float_literal) (imaginary_literal)]` | `@number` | 数字字面量 |
| `[(true) (false) (nil) (iota)]` | `@constant.builtin` | 内置常量 |
| `(comment)` | `@comment` | 注释 |

### tags.scm

**函数定义提取:**

```
(
  (comment)* @doc
  .
  (function_declaration
    name: (identifier) @name) @definition.function
  (#strip! @doc "^//\\s*")
  (#set-adjacent! @doc @definition.function)
)
```

- 提取函数声明，关联前面的注释为文档
- `#strip!` 清理 `//` 前缀

**方法定义提取:**

```
(
  (comment)* @doc
  .
  (method_declaration
    name: (field_identifier) @name) @definition.method
  (#strip! @doc "^//\\s*")
  (#set-adjacent! @doc @definition.method)
)
```

- 提取方法声明，关联前面的注释为文档

**函数调用引用:**

```
(call_expression
  function: [
    (identifier) @name
    (parenthesized_expression (identifier) @name)
    (selector_expression field: (field_identifier) @name)
    (parenthesized_expression (selector_expression field: (field_identifier) @name))
  ]) @reference.call
```

- 提取函数/方法调用引用，支持直接调用和括号包裹的表达式

**类型定义:**

```
(type_spec name: (type_identifier) @name) @definition.type
```

- 类型说明 `type Name underlying`

**类型引用:**

```
(type_identifier) @name @reference.type
```

- 所有类型标识符作为类型引用

**包声明:**

```
(package_clause "package" (package_identifier) @name)
```

**接口和结构体类型声明:**

```
(type_declaration (type_spec name: (type_identifier) @name type: (interface_type)))
(type_declaration (type_spec name: (type_identifier) @name type: (struct_type)))
```

**导入声明:**

```
(import_declaration (import_spec) @name)
```

**变量和常量声明:**

```
(var_declaration (var_spec name: (identifier) @name))
(const_declaration (const_spec name: (identifier) @name))
```

## 结构化提取要点

### 函数/方法提取

- **函数声明**: `function_declaration` 节点，fields: `name`, `parameters`, `result`, `body`, `type_parameters`
- **方法声明**: `method_declaration` 节点，额外有 `receiver` 字段 (类型为 `parameter_list`)
- **匿名函数**: `func_literal` 节点，无 `name` 字段
- **返回值**: `result` 字段可以是 `_simple_type` (单返回值) 或 `parameter_list` (多返回值)
- **泛型**: `type_parameters` 字段在 `function_declaration` 上

### 类/接口/结构体提取

- **结构体**: `struct_type` -> `field_declaration_list` -> `field_declaration`
  - 每个字段有 `name` (field_identifier)、`type`、可选的 `tag`
  - 支持嵌入字段 (name 为空，只有 type)
- **接口**: `interface_type` 包含 `method_elem` (方法) 和 `type_elem` (类型嵌入)
- **类型声明**: `type_declaration` -> `type_spec` (name + type) 或 `type_alias` (name + type)
- **类型别名**: `type_alias` 节点，有 `name` 和 `type` 字段

### 导入/模块提取

- **包声明**: `package_clause` -> `package_identifier`
- **import**: `import_declaration` -> `import_spec` (单导入) 或 `import_spec_list` (多导入)
  - `import_spec.name`: 正常/`_`/`.`/别名
  - `import_spec.path`: 字符串路径
- Go 没有 JavaScript 的具名导入/命名导出机制，所有导入都是包级别

### 注释/文档提取

- `comment` 是 extra node，出现在任意位置
- `tags.scm` 使用 `(comment)* @doc .` 收集紧邻定义前的注释
- `#strip! @doc "^//\\s*"` 清理行注释前缀
- `#set-adjacent!` 关联文档与定义 (注意这里用的是 `#set-adjacent!` 而不是 JS 的 `#select-adjacent!`)

### 特殊构造

- **Goroutine**: `go_statement` 包含一个表达式子节点
- **Defer**: `defer_statement` 包含一个表达式子节点
- **Channel**: `channel_type` (chan/chan<-/<-chan), `send_statement` (ch <- val), `receive_statement` (val <- ch)
- **Select**: `select_statement` -> `communication_case` (send/receive) / `default_case`
- **Iota**: `iota` 作为常量生成器表达式
- **Composite Literal**: `composite_literal` = type + `literal_value` (keyed_element/literal_element)
- **Type Switch**: `type_switch_statement` 使用 `type_case` 子节点
- **Blank Identifier**: `blank_identifier` (`_`) 作为特殊标识符
- **泛型 (Go 1.18+)**: `type_parameter_list`, `type_parameter_declaration`, `type_constraint`, `type_arguments`, `generic_type`, `type_instantiation_expression`
- **Negated Type**: `negated_type` (`~T`) 用于接口类型约束
- **Qualified Type**: `qualified_type` (`pkg.Type`) 用于跨包类型引用

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构

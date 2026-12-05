# GraphQL Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: GraphQL
- **文件扩展名**: .graphql, .gql
- **上游仓库**: https://github.com/bkegley/tree-sitter-graphql
- **查询文件**: highlights.scm

## AST 节点类型 (node-types.json)

### 文档结构

| 节点类型 | 子节点 | 说明 |
|---------|--------|------|
| `source_file` | document | 根节点 |
| `document` | definition* | 顶层文档，包含多个定义 |
| `definition` | executable_definition \| type_system_definition \| type_system_extension | 定义（三选一） |

### 可执行定义 (Executable Definitions)

| 节点类型 | 子节点 | 说明 |
|---------|--------|------|
| `executable_definition` | operation_definition \| fragment_definition | 可执行定义（二选一） |
| `operation_definition` | operation_type, name?, variable_definitions?, directives?, selection_set | 操作定义（query/mutation/subscription） |
| `operation_type` | — | 操作类型：query/mutation/subscription |
| `fragment_definition` | fragment_name, type_condition, directives?, selection_set | Fragment 定义 |
| `fragment_name` | name | Fragment 名称 |
| `fragment_spread` | fragment_name, directives? | Fragment 引用 `...MyFragment` |
| `inline_fragment` | type_condition?, directives?, selection_set | 内联 Fragment `... on Type { }` |

### 选择集 (Selection Set)

| 节点类型 | 子节点 | 说明 |
|---------|--------|------|
| `selection_set` | selection* | `{ field1 field2 ... }` |
| `selection` | field \| fragment_spread \| inline_fragment | 单个选择项（三选一） |
| `field` | alias?, name, arguments?, directives?, selection_set? | 字段查询 |
| `alias` | name | 字段别名 `foo: bar` |

### 类型系统定义 (Type System Definitions)

| 节点类型 | 子节点 | 说明 |
|---------|--------|------|
| `schema_definition` | description?, directives?, root_operation_type_definition+ | Schema 定义 |
| `schema_extension` | directives?, root_operation_type_definition+ | Schema 扩展 `extend schema` |
| `root_operation_type_definition` | operation_type, named_type | 根操作类型映射 `query: MyQuery` |
| `type_definition` | scalar/object/interface/union/enum/input_object_type_definition | 类型定义（六选一） |
| `type_extension` | scalar/object/interface/union/enum/input_object_type_extension | 类型扩展（六选一） |
| `object_type_definition` | description?, name, implements_interfaces?, directives?, fields_definition? | `type Query { ... }` |
| `interface_type_definition` | description?, name, implements_interfaces?, directives?, fields_definition? | `interface Node { ... }` |
| `union_type_definition` | description?, name, directives?, union_member_types? | `union SearchResult = User | Post` |
| `enum_type_definition` | description?, name, directives?, enum_values_definition? | `enum Status { ACTIVE INACTIVE }` |
| `scalar_type_definition` | description?, name, directives? | `scalar DateTime` |
| `input_object_type_definition` | description?, name, directives?, input_fields_definition? | `input CreateUserInput { ... }` |

### 字段与参数

| 节点类型 | 子节点 | 说明 |
|---------|--------|------|
| `field_definition` | description?, name, arguments_definition?, directives?, type | Schema 字段定义 |
| `fields_definition` | field_definition+ | 字段定义集合 |
| `arguments_definition` | input_value_definition+ | 参数定义集合 |
| `input_fields_definition` | input_value_definition+ | Input 字段定义集合 |
| `input_value_definition` | description?, name, type, default_value?, directives? | 输入值定义 |
| `argument` | name, value | 实际参数 `limit: 10` |
| `arguments` | argument+ | 参数集合 |
| `default_value` | value | 默认值 `= "default"` |

### 类型系统

| 节点类型 | 子节点 | 说明 |
|---------|--------|------|
| `type` | named_type \| list_type \| non_null_type | 类型引用（三选一） |
| `named_type` | name | 具名类型 `String` |
| `list_type` | type | 列表类型 `[String]` |
| `non_null_type` | named_type \| list_type | 非空类型 `String!` |
| `implements_interfaces` | named_type+, implements_interfaces? | implements 列表 |
| `type_condition` | named_type | `on Type` 条件 |
| `union_member_types` | named_type+, union_member_types? | Union 成员类型 |

### 值 (Values)

| 节点类型 | 说明 |
|---------|------|
| `value` | boolean_value \| enum_value \| float_value \| int_value \| list_value \| null_value \| object_value \| string_value \| variable |
| `variable` | `$` + name |
| `variable_definition` | variable, type, default_value?, directives? |
| `variable_definitions` | variable_definition+ |
| `string_value` | 字符串字面量 |
| `int_value` | 整数字面量 |
| `float_value` | 浮点数字面量 |
| `boolean_value` | true/false |
| `null_value` | null |
| `enum_value` | 枚举值（name 子节点） |
| `list_value` | 列表值 `[1, 2, 3]` |
| `object_value` | 对象值 `{ key: val }` |
| `object_field` | name, value, comma? | 对象字段 |

### 描述与指令

| 节点类型 | 子节点 | 说明 |
|---------|--------|------|
| `description` | string_value | 描述文档（三引号字符串） |
| `directive` | name, arguments? | 指令 `@deprecated(reason: "...")` |
| `directives` | directive+ | 指令集合 |
| `directive_definition` | description?, name, arguments_definition?, directive_locations | 指令定义 |
| `directive_locations` | directive_location+ | 指令位置 |
| `directive_location` | executable_directive_location \| type_system_directive_location | 单个指令位置 |

### 叶子/匿名节点

`name`, `comma`, `comment`（命名叶子）; `!`, `"`, `"""`, `$`, `&`, `(`, `)`, `...`, `:`, `=`, `@`, `[`, `]`, `{`, `|`, `}`, 及所有关键字（query, mutation, subscription, fragment, scalar, type, interface, union, enum, input, extend, directive, schema, on, repeatable, implements, true, false, null）

## SCM 查询模式

### highlights.scm

#### 类型定义高亮

| 模式 | @capture | 说明 |
|------|----------|------|
| `(scalar_type_definition (name) @type)` | `@type` | 标量类型名 |
| `(object_type_definition (name) @type)` | `@type` | 对象类型名 |
| `(interface_type_definition (name) @type)` | `@type` | 接口类型名 |
| `(union_type_definition (name) @type)` | `@type` | 联合类型名 |
| `(enum_type_definition (name) @type)` | `@type` | 枚举类型名 |
| `(input_object_type_definition (name) @type)` | `@type` | 输入对象类型名 |
| `(directive_definition (name) @type)` | `@type` | 指令定义名称 |
| `(directive_definition "@" @type)` | `@type` | 指令定义的 @ 符号 |
| `(scalar_type_extension (name) @type)` | `@type` | 标量扩展名 |
| `(object_type_extension (name) @type)` | `@type` | 对象扩展名 |
| `(interface_type_extension (name) @type)` | `@type` | 接口扩展名 |
| `(union_type_extension (name) @type)` | `@type` | 联合扩展名 |
| `(enum_type_extension (name) @type)` | `@type` | 枚举扩展名 |
| `(input_object_type_extension (name) @type)` | `@type` | 输入对象扩展名 |
| `(named_type (name) @type)` | `@type` | 类型引用名 |
| `(directive) @type` | `@type` | 指令使用 `@deprecated` |

#### 属性/字段高亮

| 模式 | @capture | 说明 |
|------|----------|------|
| `(field (name) @property)` | `@property` | 查询字段名 |
| `(field (alias (name) @property))` | `@property` | 别名字段名 |
| `(field_definition (name) @property)` | `@property` | Schema 字段定义名 |
| `(object_value (object_field (name) @property))` | `@property` | 对象值字段名 |
| `(enum_value (name) @property)` | `@property` | 枚举值名 |

#### 变量与参数

| 模式 | @capture | 说明 |
|------|----------|------|
| `(operation_definition (name) @variable)` | `@variable` | 操作名称 |
| `(fragment_name (name) @variable)` | `@variable` | Fragment 名称 |
| `(input_fields_definition (input_value_definition (name) @parameter))` | `@parameter` | Input 字段参数名 |
| `(argument (name) @parameter)` | `@parameter` | 参数名 |
| `(arguments_definition (input_value_definition (name) @parameter))` | `@parameter` | Schema 参数名 |
| `(variable_definition (variable) @parameter)` | `@parameter` | 变量定义 `$var` |
| `(argument (value (variable) @variable))` | `@variable` | 参数中的变量引用 |

#### 常量与字面量

| 模式 | @capture | 说明 |
|------|----------|------|
| `(string_value) @string` | `@string` | 字符串值 |
| `(int_value) @number` | `@number` | 整数值 |
| `(float_value) @float` | `@float` | 浮点数值 |
| `(boolean_value) @boolean` | `@boolean` | 布尔值 |
| `(description) @comment` | `@comment` | 描述文档（视为注释） |
| `(comment) @comment` | `@comment` | 行注释 `#` |

#### 内置类型

| 模式 | @capture | 说明 |
|------|----------|------|
| `(directive_location (executable_directive_location) @type.builtin)` | `@type.builtin` | 可执行指令位置关键字 |
| `(directive_location (type_system_directive_location) @type.builtin)` | `@type.builtin` | 类型系统指令位置关键字 |

#### 关键字

```scheme
[
  "query" "mutation" "subscription" "fragment"
  "scalar" "type" "interface" "union" "enum" "input"
  "extend" "directive" "schema" "on" "repeatable" "implements"
] @keyword
```

#### 标点符号

| 模式 | @capture | 说明 |
|------|----------|------|
| `["(" ")" "[" "]" "{" "}"]` | `@punctuation.bracket` | 括号 |
| `"="` | `@operator` | 赋值运算符 |
| `["\|" "&" ":"]` | `@punctuation.delimiter` | 分隔符 |
| `["..." "!"]` | `@punctuation.special` | 特殊标点 |

## 结构化提取要点

### 操作定义提取
- **operation_definition**: 提取 operation_type (query/mutation/subscription)、name、变量定义、选择集
- **fragment_definition**: 提取 fragment_name、type_condition、selection_set

### 类型定义提取
- 六种类型定义：scalar, object, interface, union, enum, input_object
- 每种都有对应的 extension 节点
- **field_definition**: 从 fields_definition 中提取字段名、参数、返回类型
- **implements_interfaces**: 提取接口实现列表

### 指令提取
- **directive_definition**: 名称 + 参数 + 位置
- **directive** 使用: `@name(arguments)`

### Schema 提取
- **schema_definition**: 根操作类型映射
- **root_operation_type_definition**: query/mutation/subscription → 具名类型

### 文档字符串
- **description** 节点包含 string_value，用于 GraphQL 文档注释
- 三引号语法 `""" ... """`

### 注释
- `(comment)` 匹配 `#` 开头的行注释

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) — 通用 TSLP 集成架构

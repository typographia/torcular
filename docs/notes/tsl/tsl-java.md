# Java Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Java
- **文件扩展名**: `.java`
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-java
- **版本**: 0.23.5

## AST 节点类型 (node-types.json)

### 根节点与声明

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `source_file` | children (multiple) | 根节点 (program)，包含顶层声明 |
| `declaration` | (抽象) | 子类型: annotation_type_declaration, class_declaration, enum_declaration, import_declaration, interface_declaration, module_declaration, package_declaration, record_declaration |
| `class_declaration` | `body` (class_body), `interfaces` (super_interfaces), `name` (identifier), `permits` (permits), `superclass` (superclass), `type_parameters` + child: `modifiers` | 类定义 (Java 17+ sealed class 支持 `permits` 字段) |
| `interface_declaration` | `body` (interface_body), `name` (identifier), `permits` (permits), `type_parameters` + children: `extends_interfaces`, `modifiers` | 接口定义 |
| `enum_declaration` | `body` (enum_body), `interfaces` (super_interfaces), `name` (identifier) + child: `modifiers` | 枚举定义 |
| `record_declaration` | `body` (class_body), `interfaces` (super_interfaces), `name` (identifier), `parameters` (formal_parameters), `type_parameters` + child: `modifiers` | record 定义 (Java 16+) |
| `annotation_type_declaration` | `body` (annotation_type_body), `name` (identifier) + child: `modifiers` | 注解类型定义 |
| `module_declaration` | `body` (module_body), `name` (identifier/scoped_identifier) + children: `annotation`, `marker_annotation` | JPMS 模块声明 (Java 9+) |

### 方法和构造器

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `method_declaration` | `body` (block), `name` (identifier), `parameters` (formal_parameters), `type` (_unannotated_type), `type_parameters` + children: `annotation`, `marker_annotation`, `modifiers`, `throws` | 方法定义 |
| `constructor_declaration` | `body` (constructor_body), `name` (identifier), `parameters` (formal_parameters), `type_parameters` + children: `modifiers`, `throws` | 构造器定义 |
| `compact_constructor_declaration` | `body` (block), `name` (identifier), `parameters` (formal_parameters) + children: `modifiers`, `throws` | record 紧凑构造器 |
| `annotation_type_element_declaration` | `name` (identifier), `type` (_unannotated_type), `dimensions`, `value` + child: `modifiers` | 注解元素声明 |

### 表达式节点

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `expression` | (抽象) | 子类型: assignment_expression, binary_expression, cast_expression, instanceof_expression, lambda_expression, primary_expression, switch_expression, ternary_expression, unary_expression, update_expression |
| `primary_expression` | (抽象) | 子类型: _literal, array_access, array_creation_expression, class_literal, field_access, identifier, method_invocation, method_reference, object_creation_expression, parenthesized_expression, template_expression, this |
| `method_invocation` | `arguments` (argument_list), `name` (identifier), `object` (primary_expression/super), `type_arguments` + child: `super` | 方法调用 |
| `field_access` | `field` (identifier/this), `object` (primary_expression/super) + child: `super` | 字段访问 |
| `object_creation_expression` | `arguments` (argument_list), `type` (_type), `type_arguments`, `dimensions`, `initializer` + children: `annotation`, `marker_annotation` | new 对象创建 |
| `lambda_expression` | `body` (block/expression), `parameters` (formal_parameters/inferred_parameters) | lambda 表达式 |
| `method_reference` | `method` (identifier) + children | 方法引用 (`::`) |
| `assignment_expression` | `left`, `right` | 赋值表达式 |
| `binary_expression` | `left`, `right` | 二元运算表达式 |
| `ternary_expression` | `condition`, `consequence`, `alternative` | 三元条件表达式 |
| `cast_expression` | `type`, `value` | 类型转换 |
| `instanceof_expression` | `left`, `right` (_type), `name` (identifier), `pattern` (record_pattern) | instanceof 表达式 (支持 pattern matching) |

### 类型系统

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `_type` | (抽象) | 子类型: _unannotated_type, annotated_type |
| `_unannotated_type` | (抽象) | 子类型: _simple_type, array_type |
| `_simple_type` | (抽象) | 子类型: boolean_type, floating_point_type, generic_type, integral_type, scoped_type_identifier, type_identifier, void_type |
| `annotated_type` | children: _unannotated_type, annotation/marker_annotation | 带注解的类型 |
| `generic_type` | `type` (scoped_type_identifier/type_identifier), `type_arguments` | 泛型类型 |
| `scoped_type_identifier` | `name` (identifier), `scope` (scoped_type_identifier/type_identifier) + children: `type_arguments` | 限定类型标识符 (如 `Map.Entry`) |
| `type_identifier` | - | 类型标识符 |
| `array_type` | `element` (_unannotated_type), `dimensions` (dimensions) | 数组类型 |

### 模式匹配 (Java 17+)

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `pattern` | child: record_pattern / type_pattern | 模式 (用于 switch/instanceof) |
| `record_pattern` | children: generic_type, identifier, record_pattern, type_pattern | record 解构模式 |
| `type_pattern` | `name` (identifier), `type` (_type) | 类型模式 |
| `guard` | children | switch case 守卫条件 |

### 注解

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `annotation` | `name` (identifier/scoped_identifier), `arguments` (annotation_argument_list) | 带参数注解 (`@Name(...)`) |
| `marker_annotation` | `name` (identifier/scoped_identifier) | 无参数注解 (`@Name`) |

### 包与导入

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `package_declaration` | children: annotation, identifier, marker_annotation, scoped_identifier | 包声明 |
| `import_declaration` | children: asterisk, identifier, scoped_identifier | 导入声明 |

### 模块指令

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `module_directive` | (抽象) | 子类型: exports_module_directive, opens_module_directive, provides_module_directive, requires_module_directive, uses_module_directive |

### 字面量

| 节点类型 | 说明 |
|---|---|
| `_literal` | 子类型: binary_integer_literal, character_literal, decimal_floating_point_literal, decimal_integer_literal, false, hex_floating_point_literal, hex_integer_literal, null_literal, octal_integer_literal, string_literal, true |
| `string_literal` | 含 `string_content` 和 `escape_sequence` |

## SCM 查询模式

### highlights.scm

#### 变量

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(identifier)` | `@variable` | 所有标识符高亮为变量 |

#### 方法

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(method_declaration name: (identifier) @function.method)` | `@function.method` | 方法定义名称 |
| `(method_invocation name: (identifier) @function.method)` | `@function.method` | 方法调用名称 |
| `(super)` | `@function.builtin` | super 关键字 |

#### 注解

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(annotation name: (identifier) @attribute)` | `@attribute` | 带参数注解名称 |
| `(marker_annotation name: (identifier) @attribute)` | `@attribute` | 无参数注解名称 |
| `"@"` | `@operator` | @ 符号 |

#### 类型

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(type_identifier)` | `@type` | 类型标识符 |
| `(interface_declaration name: (identifier) @type)` | `@type` | 接口名 |
| `(class_declaration name: (identifier) @type)` | `@type` | 类名 |
| `(enum_declaration name: (identifier) @type)` | `@type` | 枚举名 |
| `(constructor_declaration name: (identifier) @type)` | `@type` | 构造器名 |
| `((field_access object: (identifier) @type) (#match? @type "^[A-Z]"))` | `@type` | 静态字段访问中大写开头的对象标识符 |
| `((scoped_identifier scope: (identifier) @type) (#match? @type "^[A-Z]"))` | `@type` | 限定标识符中大写 scope |
| `((method_invocation object: (identifier) @type) (#match? @type "^[A-Z]"))` | `@type` | 大写对象上的方法调用 |
| `((method_reference . (identifier) @type) (#match? @type "^[A-Z]"))` | `@type` | 方法引用中大写引用目标 |
| `[(boolean_type) (integral_type) (floating_point_type) (void_type)]` | `@type.builtin` | 内置基本类型 |

#### 常量与内建

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `((identifier) @constant (#match? @constant "^_*[A-Z][A-Z\\d_]+$"))` | `@constant` | 全大写标识符 |
| `(this)` | `@variable.builtin` | this 关键字 |

#### 字面量

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `[(hex_integer_literal) (decimal_integer_literal) (octal_integer_literal) (decimal_floating_point_literal) (hex_floating_point_literal)]` | `@number` | 数字字面量 |
| `[(character_literal) (string_literal)]` | `@string` | 字符和字符串字面量 |
| `(escape_sequence)` | `@string.escape` | 转义序列 |
| `[(true) (false) (null_literal)]` | `@constant.builtin` | true/false/null |

#### 注释

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `[(line_comment) (block_comment)]` | `@comment` | 行注释和块注释 |

#### 关键字

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `"abstract"` ... `"yield"` (共 48 个) | `@keyword` | 所有 Java 关键字 (含 module system, sealed/permits, record, yield 等 Java 17+ 关键字) |

### injections.scm

Java 语言无 injections.scm 文件。

### tags.scm

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(class_declaration name: (identifier) @name) @definition.class` | `@name` / `@definition.class` | 提取类定义名称，用于代码导航定位 class |
| `(method_declaration name: (identifier) @name) @definition.method` | `@name` / `@definition.method` | 提取方法定义名称 |
| `(method_invocation name: (identifier) @name arguments: (argument_list) @reference.call)` | `@name` / `@reference.call` | 提取方法调用引用 |
| `(interface_declaration name: (identifier) @name) @definition.interface` | `@name` / `@definition.interface` | 提取接口定义名称 |
| `(type_list (type_identifier) @name) @reference.implementation` | `@name` / `@reference.implementation` | 提取 implements/extends 列表中的类型引用 |
| `(object_creation_expression type: (type_identifier) @name) @reference.class` | `@name` / `@reference.class` | 提取 new 表达式中的类引用 |
| `(superclass (type_identifier) @name) @reference.class` | `@name` / `@reference.class` | 提取 extends 超类引用 |

## 结构化提取要点

### 类提取

Java `class_declaration` 节点：

- **`name`** 字段：类名 (identifier)
- **`body`** 字段：类体 (class_body)，内含 field_declaration, method_declaration, constructor_declaration, class_declaration, interface_declaration, enum_declaration, record_declaration 等
- **`superclass`** 字段：超类 (superclass 节点含 type_identifier)
- **`interfaces`** 字段：实现接口列表 (super_interfaces -> type_list)
- **`type_parameters`** 字段：泛型参数 (type_parameters)
- **`permits`** 字段：sealed class 允许的子类列表 (Java 17+)
- child **`modifiers`**：修饰符列表 (public, abstract, final, sealed, non-sealed, static 等)

### 方法提取

`method_declaration` 节点：

- **`type`** 字段：返回类型 (_unannotated_type)
- **`name`** 字段：方法名 (identifier)
- **`parameters`** 字段：参数列表 (formal_parameters -> formal_parameter 含 type 和 name)
- **`body`** 字段：方法体 (block)，可选 (abstract/native 方法无 body)
- **`type_parameters`** 字段：泛型参数
- children: **`throws`** (异常声明), **`modifiers`**, **`annotation`**/**`marker_annotation`**

### 导入提取

`import_declaration` 节点的 children 包含：

- `scoped_identifier`：限定导入路径 (如 `java.util.List`)
- `asterisk`：通配符导入
- `identifier`：简单标识符

Java 无独立的 static import 节点类型，static 导入通过 `import_declaration` 子节点的特定结构表示。

### 注解提取

两种注解形式：

- `annotation`：带参数注解，`name` 字段含 identifier 或 scoped_identifier，`arguments` 字段含 annotation_argument_list
- `marker_annotation`：无参数注解，`name` 字段含 identifier 或 scoped_identifier

`annotation_argument_list` 可包含 element_value_pair (键值对)、element_value_array_initializer、expression 等。

### 特殊构造

- **sealed class / permits**：`class_declaration` 和 `interface_declaration` 的 `permits` 字段
- **record**：`record_declaration` 含 `parameters` (formal_parameters)，支持紧凑构造器 `compact_constructor_declaration`
- **pattern matching**：`instanceof_expression` 的 `pattern` 字段 (record_pattern)，`guard` 节点用于 switch case 守卫
- **text blocks**：通过 `string_literal` 表示
- **module system**：`module_declaration` 及其子指令 (exports, opens, provides, requires, uses)
- **lambda**：`lambda_expression` 支持 `formal_parameters` 和 `inferred_parameters` 两种参数形式

## See also

- [tsl-kotlin.md](tsl-kotlin.md) -- Kotlin TSLP 分析
- [tsl-scala.md](tsl-scala.md) -- Scala TSLP 分析
- [tsl-groovy.md](tsl-groovy.md) -- Groovy TSLP 分析

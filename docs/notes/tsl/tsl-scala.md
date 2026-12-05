# Scala Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Scala
- **文件扩展名**: `.scala`, `.sc`
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-scala
- **版本**: 0.25.0

## AST 节点类型 (node-types.json)

### 根节点与顶层定义

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `compilation_unit` | children (multiple) | 根节点，含 _definition 子类型 |
| `_definition` | (抽象) | 子类型: class_definition, enum_definition, export_declaration, extension_definition, function_declaration, function_definition, given_definition, import_declaration, object_definition, package_clause, package_object, trait_definition, type_definition, val_declaration, val_definition, var_declaration, var_definition |

### 类型/类定义

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `class_definition` | `name` (identifier/operator_identifier), `body` (template_body), `class_parameters` (class_parameters), `derive` (derives_clause), `extend` (extends_clause), `type_parameters` + children: access_modifier, annotation, modifiers | class 定义 |
| `object_definition` | `name` (identifier/operator_identifier), `body` (template_body), `derive` (derives_clause), `extend` (extends_clause) + children: annotation, modifiers | object 定义 |
| `trait_definition` | `name` (identifier/operator_identifier), `body` (template_body), `class_parameters` (class_parameters), `derive` (derives_clause), `extend` (extends_clause), `type_parameters` + children: access_modifier, annotation, modifiers | trait 定义 (可含 class_parameters, Scala 3) |
| `enum_definition` | `name` (identifier/operator_identifier), `body` (enum_body), `class_parameters`, `derive` (derives_clause), `extend` (extends_clause), `type_parameters` + children: access_modifier, annotation, modifiers | enum 定义 (Scala 3) |
| `type_definition` | `name` (type_identifier) + children 含 type 等 | type 别名定义 |
| `package_clause` | `name` (package_identifier) | 包声明 |
| `package_object` | children 含 identifier, template_body 等 | package object |

### 函数与值定义

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `function_definition` | `name` (identifier/operator_identifier), `body` (expression/indented_block/indented_cases), `parameters` (parameters + type_parameters), `return_type` + children: access_modifier, annotation, modifiers, inline_modifier | 函数定义 (def) |
| `function_declaration` | `name`, `parameters`, `return_type`, `type_parameters` + children | 函数声明 (def 无 body，抽象方法) |
| `val_definition` | `pattern` (identifier 等) + children 含 expression, type 等 | val 定义 |
| `val_declaration` | `name` (identifier) + children | val 声明 (抽象) |
| `var_definition` | `pattern` + children | var 定义 |
| `var_declaration` | `name` + children | var 声明 (抽象) |
| `given_definition` | `name` (identifier/operator_identifier), `arguments`, `body`, `parameters`, `return_type` + children | given 定义 (Scala 3) |
| `extension_definition` | children 含 parameters, function_definition 等 | extension 定义 (Scala 3) |

### 枚举成员

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `enum_body` | children: simple_enum_case, full_enum_case | enum 体 |
| `simple_enum_case` | `name` (identifier) | 简单枚举 case |
| `full_enum_case` | `name` (identifier), `body`, `class_parameters`, `extend` | 完整枚举 case (带参数) |

### 模式系统 (_pattern)

| 节点类型 | 说明 |
|---|---|
| `alternative_pattern` | 替代模式 (\|) |
| `capture_pattern` | 捕获模式 (pattern @ name) |
| `case_class_pattern` | case class 解构模式 |
| `given_pattern` | given 模式 (Scala 3) |
| `infix_pattern` | 中缀模式 |
| `named_tuple_pattern` | 命名元组模式 (Scala 3) |
| `repeat_pattern` | 重复模式 (pattern*) |
| `tuple_pattern` | 元组模式 |
| `typed_pattern` | 类型模式 (x: T) |
| `wildcard` | 通配符 (_) |

### 表达式

| 节点类型 | 说明 |
|---|---|
| `call_expression` | 函数调用 (含 identifier, field_expression, operator_identifier) |
| `field_expression` | 成员访问 (value.field) |
| `infix_expression` | 中缀表达式 (含 operator identifier/operator_identifier) |
| `instance_expression` | 类型检查 (is/asInstanceOf) |
| `match_expression` | match 表达式 |
| `if_expression` | if/else 表达式 |
| `for_expression` | for 推导式 |
| `while_expression` | while 循环 |
| `try_expression` | try/catch/finally |
| `lambda_expression` | lambda 表达式 |
| `block` | 代码块 |
| `interpolated_string_expression` | 字符串插值 (s"...", f"...", raw"...") |
| `tuple_expression` | 元组表达式 |
| `case_expression` | case 块 |
| `assignment_expression` | 赋值 |
| `return_expression` | return |
| `throw_expression` | throw |
| `new_expression` | new 表达式 |
| `parenthesized_expression` | 括号表达式 |

### 类型系统

| 节点类型 | 说明 |
|---|---|
| `type_identifier` | 类型标识符 |
| `stable_type_identifier` | 稳定类型标识符 (path-dependent type) |
| `generic_type` | 泛型类型 (Type[Arg]) |
| `compound_type` | 复合类型 (with) |
| `function_type` | 函数类型 (A => B) |
| `infix_type` | 中缀类型 |
| `annotated_type` | 带注解类型 |
| `literal_type` | 字面量类型 (Scala 3) |
| `match_type` | match 类型 (Scala 3) |
| `named_tuple_type` | 命名元组类型 (Scala 3) |
| `projected_type` | 类型投影 (T#U) |
| `singleton_type` | 单例类型 |
| `structural_type` | 结构类型 ({ def foo: Int }) |
| `tuple_type` | 元组类型 |
| `type_lambda` | 类型 lambda ([X] =>> F[X]) (Scala 3) |

### 参数与绑定

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `class_parameter` | `name` (identifier/operator_identifier), `type`, `default_value` | 类参数 |
| `parameter` | `name` (identifier), `type`, `default_value` | 函数参数 |
| `binding` | `name` (identifier), `type` | 绑定 (for 推导式/lambda 中) |
| `parameters` | children: parameter | 参数列表 |
| `class_parameters` | children: class_parameter | 类参数列表 |

### 注解

| 节点类型 | 说明 |
|---|---|
| `annotation` | 注解 (@...) |

### 导入与导出

| 节点类型 | 说明 |
|---|---|
| `import_declaration` | import 语句 (含 path: identifier, stable_identifier) |
| `export_declaration` | export 语句 (Scala 3) |
| `stable_identifier` | 稳定标识符路径 |

### 修饰符

| 节点类型 | 说明 |
|---|---|
| `modifiers` | 修饰符容器 |
| `access_modifier` | 访问修饰符 (private, protected，可选 scope) |
| `inline_modifier` | inline 修饰符 |
| `opaque_modifier` | opaque 修饰符 (Scala 3) |
| `transparent_modifier` | transparent 修饰符 (Scala 3) |
| `open_modifier` | open 修饰符 (Scala 3) |
| `infix_modifier` | infix 修饰符 (Scala 3) |

### 字面量

| 节点类型 | 说明 |
|---|---|
| `integer_literal` | 整数 |
| `floating_point_literal` | 浮点 |
| `boolean_literal` | 布尔 |
| `character_literal` | 字符 |
| `string` | 字符串 |
| `null_literal` | null |
| `interpolated_string_expression` | 插值字符串 |
| `operator_identifier` | 运算符标识符 (如 `++`, `>>=`) |

## SCM 查询模式

### highlights.scm

#### 属性与字段

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(field_expression field: (identifier) @property)` | `@property` | 字段访问 |
| `(field_expression value: (identifier) @type (#match? @type "^[A-Z]"))` | `@type` | 大写 value 的字段表达式 (类型限定) |

#### 类型

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(type_identifier)` | `@type` | 类型标识符 |
| `(class_definition name: (identifier) @type)` | `@type` | class 名 |
| `(enum_definition name: (identifier) @type)` | `@type` | enum 名 |
| `(object_definition name: (identifier) @type)` | `@type` | object 名 |
| `(trait_definition name: (identifier) @type)` | `@type` | trait 名 |
| `(full_enum_case name: (identifier) @type)` | `@type` | 完整 enum case 名 |
| `(simple_enum_case name: (identifier) @type)` | `@type` | 简单 enum case 名 |
| `(type_definition name: (type_identifier) @type.definition)` | `@type.definition` | type 别名定义 |

#### 变量 (val/var)

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(class_parameter name: (identifier) @parameter)` | `@parameter` | 类参数 |
| `(self_type (identifier) @parameter)` | `@parameter` | self 类型 |
| `(val_definition pattern: (identifier) @variable)` | `@variable` | val 定义 |
| `(var_definition pattern: (identifier) @variable)` | `@variable` | var 定义 |
| `(val_declaration name: (identifier) @variable)` | `@variable` | val 声明 |
| `(var_declaration name: (identifier) @variable)` | `@variable` | var 声明 |

#### 导入/导出

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(import_declaration path: (identifier) @namespace)` | `@namespace` | 导入路径 |
| `((stable_identifier (identifier) @namespace))` | `@namespace` | 稳定标识符路径 |
| `((import_declaration path: (identifier) @type) (#match? @type "^[A-Z]"))` | `@type` | 大写导入路径 (类型导入) |
| `((stable_identifier (identifier) @type) (#match? @type "^[A-Z]"))` | `@type` | 大写稳定标识符 |
| `(export_declaration path: (identifier) @namespace)` | `@namespace` | 导出路径 |
| `((namespace_selectors (identifier) @type) (#match? @type "^[A-Z]"))` | `@type` | 导入选择器中的类型 |

#### 函数调用与定义

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(call_expression function: (identifier) @function.call)` | `@function.call` | 直接函数调用 |
| `(call_expression function: (operator_identifier) @function.call)` | `@function.call` | 运算符函数调用 |
| `(call_expression function: (field_expression field: (identifier) @method.call))` | `@method.call` | 方法调用 |
| `((call_expression function: (identifier) @constructor) (#match? @constructor "^[A-Z]"))` | `@constructor` | 大写函数名构造器调用 |
| `(generic_function function: (identifier) @function.call)` | `@function.call` | 泛型函数调用 |
| `(interpolated_string_expression interpolator: (identifier) @function.call)` | `@function.call` | 字符串插值器 (s/f/raw) |

#### 函数/方法定义

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(function_definition name: (identifier) @function)` | `@function` | 函数定义名 |
| `(parameter name: (identifier) @parameter)` | `@parameter` | 函数参数 |
| `(binding name: (identifier) @parameter)` | `@parameter` | 绑定参数 |
| `(function_declaration name: (identifier) @method)` | `@method` | 函数声明 (抽象方法) |
| `(function_definition name: (identifier) @method)` | `@method` | 函数定义 (方法视角) |

#### 中缀运算符

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(infix_expression operator: (identifier) @operator)` | `@operator` | 中缀标识符运算符 |
| `(infix_expression operator: (operator_identifier) @operator)` | `@operator` | 中缀符号运算符 |
| `(infix_type operator: (operator_identifier) @operator)` | `@operator` | 中缀类型运算符 |

#### 字面量

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(boolean_literal)` | `@boolean` | 布尔 |
| `(integer_literal)` | `@number` | 整数 |
| `(floating_point_literal)` | `@float` | 浮点 |
| `[(string) (character_literal) (interpolated_string_expression)]` | `@string` | 字符串/字符/插值 |
| `(interpolation "$" @punctuation.special)` | `@punctuation.special` | 字符串插值 $ |
| `(null_literal)` | `@constant.builtin` | null |
| `(wildcard)` | `@parameter` | 通配符 _ |
| `(annotation)` | `@attribute` | 注解 |

#### Scala 3 修饰符

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(opaque_modifier)` | `@type.qualifier` | opaque |
| `(infix_modifier)` | `@keyword` | infix |
| `(transparent_modifier)` | `@type.qualifier` | transparent |
| `(open_modifier)` | `@type.qualifier` | open |
| `(inline_modifier)` | `@storageclass` | inline |

#### 关键字

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `["case" "class" "enum" "extends" "derives" "finally" "object" "override" "package" "trait" "type" "val" "var" "with" "given" "using" "end" "implicit" "extension"]` | `@keyword` | 声明与上下文关键字 |
| `["abstract" "final" "lazy" "sealed" "private" "protected"]` | `@type.qualifier` | 访问/修饰关键字 |
| `"new"` | `@keyword.operator` | new |
| `"def"` | `@keyword.function` | def |
| `["else" "if" "match" "then"]` | `@conditional` | 条件关键字 |
| `["do" "for" "while" "yield"]` | `@repeat` | 循环关键字 |
| `["try" "catch" "throw"]` | `@exception` | 异常关键字 |
| `"return"` | `@keyword.return` | return |
| `["import" "export"]` | `@include` | 导入/导出 |

#### 特殊上下文

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(case_block (case_clause ("case") @conditional))` | `@conditional` | case 块中的 case 关键字 |
| `(indented_cases (case_clause ("case") @conditional))` | `@conditional` | 缩进 case 中的 case |
| `(operator_identifier)` | `@operator` | 运算符标识符 |
| `((identifier) @type (#match? @type "^[A-Z]"))` | `@type` | 大写标识符匹配为类型 |
| `((identifier) @variable.builtin (#match? @variable.builtin "^this$"))` | `@variable.builtin` | this |
| `((identifier) @function.builtin (#match? @function.builtin "^super$"))` | `@function.builtin` | super |
| `(comment)` | `@comment` / `@spell` | 注释 |
| `(block_comment)` | `@comment` / `@spell` | 块注释 |

#### 标点

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `["(" ")" "[" "]" "{" "}"]` | `@punctuation.bracket` | 括号 |
| `["." ","]` | `@punctuation.delimiter` | 分隔符 |
| `["=>" "<-" "@"]` | `@operator` | 特殊运算符 |

#### Scala CLI using 指令

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(using_directive_key)` | `@parameter` | using 指令键 |
| `(using_directive_value)` | `@string` | using 指令值 |

### locals.scm

#### 作用域

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(template_body)` | `@local.scope` | 模板体作用域 |
| `(lambda_expression)` | `@local.scope` | lambda 作用域 |
| `(function_declaration name: (identifier) @local.definition)` | `@local.scope` / `@local.definition` | 函数声明作用域 (同时定义函数名) |

#### 定义

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(function_definition name: (identifier) @local.definition)` | `@local.definition` | 函数名定义 |
| `(parameter name: (identifier) @local.definition)` | `@local.definition` | 参数定义 |
| `(binding name: (identifier) @local.definition)` | `@local.definition` | 绑定定义 |
| `(val_definition pattern: (identifier) @local.definition)` | `@local.definition` | val 定义 |
| `(var_definition pattern: (identifier) @local.definition)` | `@local.definition` | var 定义 |
| `(val_declaration name: (identifier) @local.definition)` | `@local.definition` | val 声明 |
| `(var_declaration name: (identifier) @local.definition)` | `@local.definition` | var 声明 |

#### 引用

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(identifier)` | `@local.reference` | 所有标识符作为本地引用 |

### tags.scm

#### 定义

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(package_clause name: (package_identifier) @name) @definition.module` | `@name` / `@definition.module` | 包定义 |
| `(trait_definition name: (identifier) @name) @definition.interface` | `@name` / `@definition.interface` | trait 定义 |
| `(enum_definition name: (identifier) @name) @definition.enum` | `@name` / `@definition.enum` | enum 定义 |
| `(simple_enum_case name: (identifier) @name) @definition.class` | `@name` / `@definition.class` | 简单 enum case |
| `(full_enum_case name: (identifier) @name) @definition.class` | `@name` / `@definition.class` | 完整 enum case |
| `(class_definition name: (identifier) @name) @definition.class` | `@name` / `@definition.class` | class 定义 |
| `(object_definition name: (identifier) @name) @definition.object` | `@name` / `@definition.object` | object 定义 |
| `(function_definition name: (identifier) @name) @definition.function` | `@name` / `@definition.function` | 函数定义 |
| `(val_definition pattern: (identifier) @name) @definition.variable` | `@name` / `@definition.variable` | val 定义 |
| `(given_definition name: (identifier) @name) @definition.variable` | `@name` / `@definition.variable` | given 定义 |
| `(var_definition pattern: (identifier) @name) @definition.variable` | `@name` / `@definition.variable` | var 定义 |
| `(val_declaration name: (identifier) @name) @definition.variable` | `@name` / `@definition.variable` | val 声明 |
| `(var_declaration name: (identifier) @name) @definition.variable` | `@name` / `@definition.variable` | var 声明 |
| `(type_definition name: (type_identifier) @name) @definition.type` | `@name` / `@definition.type` | type 别名定义 |
| `(class_parameter name: (identifier) @name) @definition.property` | `@name` / `@definition.property` | 类参数 (属性) |

#### 引用

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(call_expression (identifier) @name) @reference.call` | `@name` / `@reference.call` | 函数调用引用 |
| `(instance_expression (type_identifier) @name) @reference.interface` | `@name` / `@reference.interface` | 类型实例引用 (interface) |
| `(instance_expression (generic_type (type_identifier) @name)) @reference.interface` | `@name` / `@reference.interface` | 泛型类型实例引用 |
| `(extends_clause (type_identifier) @name) @reference.class` | `@name` / `@reference.class` | extends 中类型引用 |
| `(extends_clause (generic_type (type_identifier) @name)) @reference.class` | `@name` / `@reference.class` | extends 中泛型类型引用 |

## 结构化提取要点

### 类/trait/object 提取

Scala 三者共享相似结构：

- **`name`** 字段：identifier 或 operator_identifier
- **`extend`** 字段：extends_clause (可含多个父类型)
- **`body`** 字段：template_body (类/trait/object 体)
- **`class_parameters`** 字段：class_parameters (class 和 trait)
- **`derive`** 字段：derives_clause (Scala 3 deriving)
- **`type_parameters`** 字段：type_parameters
- children: **`modifiers`**, **`access_modifier`**, **`annotation`**

### 函数提取

`function_definition` 节点：

- **`name`** 字段：identifier 或 operator_identifier
- **`parameters`** 字段：parameters 列表和可选 type_parameters
- **`return_type`** 字段：多种类型 (annotated_type, compound_type, function_type 等)
- **`body`** 字段：expression, indented_block, 或 indented_cases
- children: **`inline_modifier`**, **`access_modifier`**, **`modifiers`**, **`annotation`**

### 模式匹配提取

Scala 的 `_pattern` 抽象类型包含丰富的模式子类型：

- `case_class_pattern`：case class 解构
- `typed_pattern`：类型绑定 (x: T)
- `capture_pattern`：命名捕获 (x @ pattern)
- `alternative_pattern`：替代模式 (|)
- `tuple_pattern` / `named_tuple_pattern`：元组解构
- `repeat_pattern`：可变参数模式
- `given_pattern`：given 匹配 (Scala 3)
- `wildcard`：通配符 (_)

### for 推导式

`for_expression` 可含 `enumerators`，其中包含 generator (val 定义) 和 guard (if 表达式)。`yield` 关键字将 for 转为 comprehension。

### 导入提取

`import_declaration` 使用 path (identifier) 和 stable_identifier 表示完整路径。可通过 `namespace_selectors` 选择导入特定成员。Scala 3 还支持 `export_declaration`。

### Scala 3 特殊构造

- **given/using**：`given_definition` 定义 given 实例，`using` 作为参数修饰符
- **extension**：`extension_definition` 含 parameters 和 function_definition
- **enum**：`enum_definition` 含 enum_body，内含 simple_enum_case 和 full_enum_case
- **opaque/transparent/open/infix** 修饰符
- **type lambda**：`type_lambda` ([X] =>> F[X])
- **match type**：`match_type`
- **derives clause**：`derives_clause`
- **named tuples**：`named_tuple_type`, `named_tuple_pattern`
- **Scala CLI using directives**：using_directive_key/value

### 特殊构造

- **self type**：`self_type` 节点 (this: T =>)
- **字符串插值**：`interpolated_string_expression` 含 interpolator (s/f/raw) 和 interpolation
- **中缀表达式/类型**：`infix_expression` 和 `infix_type` 使用 identifier 或 operator_identifier 作为运算符
- **structural type**：`structural_type` ({ ... })
- **singleton type**：`singleton_type` (x.type)

## See also

- [tsl-java.md](tsl-java.md) -- Java TSLP 分析
- [tsl-kotlin.md](tsl-kotlin.md) -- Kotlin TSLP 分析
- [tsl-groovy.md](tsl-groovy.md) -- Groovy TSLP 分析

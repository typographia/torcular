# Kotlin Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Kotlin
- **文件扩展名**: `.kt`, `.kts`
- **上游仓库**: https://github.com/fwcd/tree-sitter-kotlin
- **版本**: 0.4.0

## AST 节点类型 (node-types.json)

### 根节点与顶层声明

| 节点类型 | 字段/children | 说明 |
|---|---|---|
| `source_file` | children (multiple) | 根节点，含 import_list, package_header, class_declaration, function_declaration, property_declaration 等 |
| `class_declaration` | children: class_body, delegation_specifier, enum_class_body, modifiers, primary_constructor, type_constraints, type_identifier, type_parameters | 类声明 (含 data class, sealed class, enum class, inner class 等) |
| `object_declaration` | children: class_body, delegation_specifier, modifiers, type_identifier | object 单例声明 |
| `companion_object` | children: class_body, modifiers, type_identifier | companion object |
| `function_declaration` | field: `receiver` (receiver_type); children: function_body, function_type, function_value_parameters, modifiers, not_nullable_type, nullable_type, parenthesized_type, simple_identifier, type_constraints, type_modifiers, type_parameters, user_type | 函数声明 (含扩展函数 receiver 字段) |
| `property_declaration` | field: `receiver` (receiver_type); children 含各类表达式 | 属性声明 (含扩展属性 receiver 字段) |
| `type_alias` | children 含 type_identifier, type_parameters, user_type 等 | 类型别名 |
| `enum_entry` | children 含 simple_identifier, class_body, modifiers 等 | 枚举条目 |

### 包与导入

| 节点类型 | 字段/children | 说明 |
|---|---|---|
| `package_header` | child: identifier | 包声明 |
| `import_list` | children: import_header | 导入列表 |
| `import_header` | children: identifier, import_alias 等 | 导入声明 |

### 类成员

| 节点类型 | 字段/children | 说明 |
|---|---|---|
| `class_body` | children 含 property_declaration, function_declaration, class_declaration, companion_object, object_declaration, enum_entry, secondary_constructor, anonymous_initializer 等 | 类体 |
| `enum_class_body` | children 含 enum_entry, function_declaration, property_declaration 等 | 枚举类体 |
| `primary_constructor` | children 含 class_parameter, modifiers 等 | 主构造器 |
| `secondary_constructor` | children 含 function_value_parameters, function_body, modifiers, delegation_specifier 等 | 次构造器 |
| `class_parameter` | children 含 simple_identifier, 简单/用户类型, 修饰符, 表达式 (默认值) 等 | 构造器参数 (含 val/var) |

### 表达式体系

Kotlin 的表达式层次丰富，采用分层嵌套结构：

| 节点类型 | 说明 |
|---|---|
| `additive_expression` | 加减表达式 (顶层二元) |
| `multiplicative_expression` | 乘除表达式 |
| `as_expression` | 类型转换 (as / as?) |
| `comparison_expression` | 比较表达式 |
| `equality_expression` | 等值表达式 |
| `conjunction_expression` | 逻辑与 (&&) |
| `disjunction_expression` | 逻辑或 (\|\|) |
| `elvis_expression` | Elvis 运算符 (?:) |
| `infix_expression` | 中缀函数调用 |
| `indexing_expression` | 下标访问 |
| `call_expression` | 函数调用 |
| `navigation_expression` | 成员访问 (.) + navigation_suffix |
| `check_expression` | is/!is 检查 |
| `if_expression` | if 表达式 |
| `when_expression` / `when_entry` / `when_condition` | when 表达式 |
| `lambda_literal` | lambda 表达式 (含 lambda_parameters) |
| `anonymous_function` | 匿名函数 (fun 表达式) |
| `object_literal` | object 表达式 |
| `range_expression` | 区间表达式 |
| `spread_expression` | 展开运算符 (*) |
| `callable_reference` | 可调用引用 (::) |
| `collection_literal` | 集合字面量 ([...]) |

### 类型系统

| 节点类型 | 说明 |
|---|---|
| `type_identifier` | 类型标识符 |
| `user_type` | 用户类型 (含 simple_identifier 和 type_arguments) |
| `nullable_type` | 可空类型 (T?) |
| `not_nullable_type` | 非空断言类型 |
| `function_type` | 函数类型 ((A, B) -> R)，含 `receiver` 字段 |
| `parenthesized_type` | 括号类型 |
| `type_parameters` | 泛型参数列表 |
| `type_arguments` | 泛型实参列表 |
| `receiver_type` | 扩展接收者类型 |

### 修饰符

| 节点类型 | 说明 |
|---|---|
| `modifiers` | 修饰符容器，含多个修饰符子节点 |
| `class_modifier` | 类修饰符 (data, sealed, inner, enum, annotation, inner) |
| `member_modifier` | 成员修饰符 (override, lateinit) |
| `function_modifier` | 函数修饰符 (tailrec, operator, infix, inline, suspend 等) |
| `property_modifier` | 属性修饰符 (const) |
| `visibility_modifier` | 可见性 (public, private, protected, internal) |
| `variance_modifier` | 型变 (in, out) |
| `parameter_modifier` | 参数修饰符 (vararg, noinline, crossinline) |
| `reification_modifier` | 具化修饰符 (reified) |
| `inheritance_modifier` | 继承修饰符 (abstract, final, open) |
| `platform_modifier` | 平台修饰符 (expect, actual) |

### 字面量与基本节点

| 节点类型 | 说明 |
|---|---|
| `simple_identifier` | 简单标识符 (Kotlin 基本名称单元) |
| `identifier` | 限定标识符 (可含多个 simple_identifier 通过 . 连接) |
| `integer_literal` | 整数字面量 |
| `hex_literal` | 十六进制字面量 |
| `bin_literal` | 二进制字面量 |
| `long_literal` | Long 字面量 |
| `unsigned_literal` | 无符号字面量 |
| `real_literal` | 浮点字面量 |
| `boolean_literal` | 布尔字面量 (true/false) |
| `character_literal` | 字符字面量 |
| `string_literal` | 字符串字面量 (含字符串模板和插值) |
| `null_literal` | null 字面量 |
| `this_expression` | this 表达式 |
| `super_expression` | super 表达式 |
| `label` | 标签 (label@) |
| `jump_expression` | 跳转表达式 (return, throw, continue, break, return@label) |

## SCM 查询模式

### highlights.scm

#### 标识符

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(simple_identifier)` | `@variable` | 所有简单标识符 |
| `((simple_identifier) @variable.builtin (#eq? @variable.builtin "it"))` | `@variable.builtin` | lambda 隐式参数 it |
| `((simple_identifier) @variable.builtin (#eq? @variable.builtin "field"))` | `@variable.builtin` | 属性 getter/setter 的 field 关键字 |
| `(this_expression)` | `@variable.builtin` | this 关键字 |
| `(super_expression)` | `@variable.builtin` | super 关键字 |

#### 属性

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(class_parameter (simple_identifier) @property)` | `@property` | 构造器参数中的属性 |
| `(class_body (property_declaration (variable_declaration (simple_identifier) @property)))` | `@property` | 类体内属性声明 |
| `(_ (navigation_suffix (simple_identifier) @property))` | `@property` | 导航后缀中的属性 |

#### 类型和枚举

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(type_identifier)` | `@type` | 类型标识符 |
| `((type_identifier) @type.builtin (#any-of? @type.builtin "Byte"..."MutableList"))` | `@type.builtin` | 内置类型 (Byte, Short, Int, Long, UByte...ULong, Float, Double, Boolean, Char, String, Array, *Array, Map, Set, List, Empty*, Mutable*) |
| `(enum_entry (simple_identifier) @constant)` | `@constant` | 枚举条目 |
| `(package_header . (identifier))` | `@namespace` | 包名 |

#### 函数定义与调用

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(function_declaration . (simple_identifier) @function)` | `@function` | 函数定义名称 |
| `(getter ("get") @function.builtin)` | `@function.builtin` | getter |
| `(setter ("set") @function.builtin)` | `@function.builtin` | setter |
| `(primary_constructor)` | `@constructor` | 主构造器 |
| `(secondary_constructor ("constructor") @constructor)` | `@constructor` | 次构造器 |
| `(constructor_invocation (user_type (type_identifier) @constructor))` | `@constructor` | 构造器调用 |
| `(anonymous_initializer ("init") @constructor)` | `@constructor` | init 块 |
| `(call_expression . (simple_identifier) @function)` | `@function` | 直接函数调用 |
| `(call_expression (navigation_expression (navigation_suffix (simple_identifier) @function) .))` | `@function` | 链式函数调用 |
| `((call_expression . (simple_identifier) @function.builtin) (#any-of? @function.builtin "arrayOf"..."synchronized"))` | `@function.builtin` | 内置函数 (arrayOf, mapOf, setOf, listOf, print, println, error, TODO, run, repeat, lazy, assert, check, require, with, synchronized 等) |

#### 参数

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(parameter (simple_identifier) @parameter)` | `@parameter` | 函数参数 |
| `(parameter_with_optional_type (simple_identifier) @parameter)` | `@parameter` | 可选类型参数 |
| `(lambda_literal (lambda_parameters (variable_declaration (simple_identifier) @parameter)))` | `@parameter` | lambda 参数 |

#### 正则表达式

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(call_expression (navigation_expression ((string_literal) @string.regex) (navigation_suffix ((simple_identifier) @_function) (#eq? @_function "toRegex"))))` | `@string.regex` | ".toRegex()" 形式 |
| `(call_expression ((simple_identifier) @_function (#eq? @_function "Regex")) (call_suffix (value_arguments (value_argument (string_literal) @string.regex)))))` | `@string.regex` | "Regex(\"...\")" 形式 |
| `(call_expression (navigation_expression ...) "fromLiteral")` | `@string.regex` | "Regex.fromLiteral(\"...\")" 形式 |

#### 字面量

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(real_literal)` | `@float` | 浮点字面量 |
| `[(integer_literal) (long_literal) (hex_literal) (bin_literal) (unsigned_literal)]` | `@number` | 整数字面量 |
| `[(null_literal) (boolean_literal)]` | `@boolean` | null 和布尔 |
| `(character_literal)` | `@character` | 字符字面量 |
| `(string_literal)` | `@string` | 字符串 |
| `(character_escape_seq)` | `@string.escape` | 转义序列 |

#### 注释

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `[(line_comment) (multiline_comment) (shebang_line)]` | `@comment` | 行注释、多行注释、shebang |

#### 关键字与修饰符

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `[(class_modifier) (member_modifier) (function_modifier) (property_modifier) (platform_modifier) (variance_modifier) (parameter_modifier) (visibility_modifier) (reification_modifier) (inheritance_modifier)]` | `@keyword` | 所有修饰符类型 |
| `["val" "var" "enum" "class" "object" "interface"]` | `@keyword` | 声明关键字 |
| `("fun")` | `@keyword.function` | fun 关键字 |
| `(jump_expression)` | `@keyword.return` | 跳转表达式 (return, throw, break, continue) |
| `["if" "else" "when"]` | `@conditional` | 条件关键字 |
| `["for" "do" "while"]` | `@repeat` | 循环关键字 |
| `["try" "catch" "throw" "finally"]` | `@exception` | 异常关键字 |

#### 注解

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(annotation "@" @attribute (use_site_target)? @attribute)` | `@attribute` | 注解 @ 符号和目标 |
| `(annotation (user_type (type_identifier) @attribute))` | `@attribute` | 注解类型名 |
| `(file_annotation "@" @attribute "file" @attribute ":" @attribute)` | `@attribute` | 文件注解 |

#### 运算符与标点

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `["!" "!=" "!==" "=" "==" "===" ">" ">=" "<" "<=" "||" "&&" "+" "++" "+=" "-" "--" "-=" "*" "*=" "/" "/=" "%" "%=" "?." "?:" "!!" "is" "in" "as" "as?" ".." "..<" "->"]` | `@operator` | 运算符 |
| `["(" ")" "[" "]" "{" "}"]` | `@punctuation.bracket` | 括号 |
| `["." "," ";" ":" "::"]` | `@punctuation.delimiter` | 分隔符 |
| `(string_literal "$" @punctuation.special (interpolated_identifier) @none)` | `@punctuation.special` / `@none` | 字符串模板 $ 插值 |
| `(string_literal "${" @punctuation.special (interpolated_expression) @none "}" @punctuation.special)` | `@punctuation.special` / `@none` | 字符串模板 ${} 插值 |

### injections.scm

Kotlin 语言无 injections.scm 文件。

### locals.scm

Kotlin 语言无 locals.scm 文件。

### tags.scm

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(class_declaration (type_identifier) @name) @definition.class` | `@name` / `@definition.class` | 类定义 |
| `(object_declaration (type_identifier) @name) @definition.class` | `@name` / `@definition.class` | object 定义 (标记为 class) |
| `(function_declaration (simple_identifier) @name) @definition.function` | `@name` / `@definition.function` | 函数定义 |
| `(property_declaration (variable_declaration (simple_identifier) @name)) @definition.constant` | `@name` / `@definition.constant` | 属性定义 (标记为 constant) |
| `(enum_entry (simple_identifier) @name) @definition.constant` | `@name` / `@definition.constant` | 枚举条目 |
| `(type_alias (type_identifier) @name) @definition.type` | `@name` / `@definition.type` | 类型别名定义 |
| `(companion_object (type_identifier) @name) @definition.class` | `@name` / `@definition.class` | companion object |
| `(call_expression (simple_identifier) @name) @reference.call` | `@name` / `@reference.call` | 直接函数调用引用 |
| `(call_expression (navigation_expression (navigation_suffix (simple_identifier) @name))) @reference.call` | `@name` / `@reference.call` | 链式方法调用引用 |
| `(constructor_invocation (user_type (type_identifier) @name)) @reference.class` | `@name` / `@reference.class` | 构造器调用中的类引用 |

## 结构化提取要点

### 类提取

Kotlin `class_declaration` 的 children 包含：

- **`type_identifier`**：类名
- **`type_parameters`**：泛型参数
- **`primary_constructor`**：主构造器，含 class_parameter 列表
- **`class_body`**：类体，含成员声明
- **`modifiers`**：修饰符 (data, sealed, inner, abstract, open 等)
- **`delegation_specifier`**：继承/实现 (by delegation)

Kotlin 类没有像 Java 那样的 fields 字段，属性统一通过 `property_declaration` 表示。

### 函数提取

`function_declaration` children 含：

- **`simple_identifier`**：函数名
- **`function_value_parameters`**：参数列表
- **`function_body`**：函数体
- **`user_type` / `nullable_type`** 等：返回类型
- **`type_parameters`**：泛型参数
- **`receiver_type`** (field)：扩展函数接收者

Kotlin 支持扩展函数和扩展属性，通过 `receiver` 字段区分。

### 属性提取

`property_declaration` children 含 `variable_declaration` (含 simple_identifier 和类型)，可选 `getter`/`setter`。`receiver` 字段标识扩展属性。

### when 表达式

`when_expression` 含 `when_entry`，每个 entry 有 `when_condition`。条件可以是 `boolean_literal`, `check_expression`, `range_expression`, `type_test` 等。

### 字符串模板

`string_literal` 可含 `$simple_identifier` (interpolated_identifier) 或 `${expression}` (interpolated_expression) 两种插值。

### 特殊构造

- **companion object**：独立节点 `companion_object`，可选 type_identifier
- **data class**：class_modifier 为 data 的 class_declaration
- **sealed class**：class_modifier 为 sealed 的 class_declaration
- **delegation**：`delegation_specifier` 处理 by 委托
- **coroutine**：`function_modifier` 含 suspend
- **type alias**：`type_alias` 节点
- **lambda**：`lambda_literal` 含 `lambda_parameters` -> `variable_declaration`
- **infix function**：`infix_expression` 处理自定义中缀调用
- **elvis operator**：`elvis_expression` (?:)
- **safe call**：navigation_expression 中的 `?.`
- **non-null assertion**：`!!` 在表达式中

## See also

- [tsl-java.md](tsl-java.md) -- Java TSLP 分析
- [tsl-scala.md](tsl-scala.md) -- Scala TSLP 分析
- [tsl-groovy.md](tsl-groovy.md) -- Groovy TSLP 分析

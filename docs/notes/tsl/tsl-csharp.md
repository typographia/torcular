# C# Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: C#
- **文件扩展名**: `.cs`
- **上游仓库**: tree-sitter-language-pack (内含 tree-sitter-csharp)
- **Named 节点总数**: 220

## AST 节点类型 (node-types.json)

### 根节点与编译单元

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `compilation_unit` | root, children: extern_alias_directive, file_scoped_namespace_declaration, global_attribute, global_statement, namespace_declaration, preproc_if, shebang_directive, type_declaration, using_directive | 根节点，代表整个 .cs 文件 |
| `declaration` | (抽象) | 子类型: class_declaration, constructor_declaration, conversion_operator_declaration, delegate_declaration, destructor_declaration, enum_declaration, event_declaration, event_field_declaration, field_declaration, indexer_declaration, interface_declaration, method_declaration, namespace_declaration, operator_declaration, preproc_if, property_declaration, record_declaration, struct_declaration, using_directive |

### 类型声明 (type_declaration)

`type_declaration` 是抽象节点，子类型: class_declaration, delegate_declaration, enum_declaration, interface_declaration, record_declaration, struct_declaration

### 核心声明

| 节点类型 | 字段 | children | 说明 |
|---|---|---|---|
| `class_declaration` | `name`(identifier), `body`(declaration_list) | attribute_list, base_list, modifier, parameter_list, type_parameter_constraints_clause, type_parameter_list | 类声明 |
| `struct_declaration` | `name`(identifier), `body`(declaration_list) | attribute_list, base_list, modifier, parameter_list, type_parameter_constraints_clause, type_parameter_list | 结构体声明 |
| `interface_declaration` | `name`(identifier), `body`(declaration_list), `type_parameters`(type_parameter_list) | attribute_list, base_list, modifier, type_parameter_constraints_clause | 接口声明 |
| `enum_declaration` | `name`(identifier), `body`(enum_member_declaration_list) | attribute_list, base_list, modifier | 枚举声明 |
| `delegate_declaration` | `name`(identifier), `parameters`(parameter_list), `type`(type), `type_parameters`(type_parameter_list) | attribute_list, modifier, type_parameter_constraints_clause | 委托声明 |
| `record_declaration` | `name`(identifier), `body`(declaration_list) | attribute_list, base_list, modifier, parameter_list, type_parameter_constraints_clause, type_parameter_list | record 声明 (C# 9+) |
| `namespace_declaration` | `name`(identifier/qualified_name/alias_qualified_name/generic_name), `body`(declaration_list) | (无额外 children) | 命名空间声明 |
| `file_scoped_namespace_declaration` | `name`(identifier/qualified_name/alias_qualified_name/generic_name) | (无 children) | 文件级命名空间 (C# 10+, `namespace Foo;`) |
| `using_directive` | `name`(identifier) | type | using 指令 |
| `base_list` | (无 fields) | argument_list, primary_constructor_base_type, type | 基类/接口列表 |

### 方法与构造器

| 节点类型 | 字段 | children | 说明 |
|---|---|---|---|
| `method_declaration` | `name`(identifier), `parameters`(parameter_list), `returns`(type), `body`(block/arrow_expression_clause), `type_parameters`(type_parameter_list) | attribute_list, explicit_interface_specifier, modifier, type_parameter_constraints_clause | 方法定义 |
| `constructor_declaration` | `name`(identifier), `parameters`(parameter_list), `body`(block/arrow_expression_clause) | attribute_list, constructor_initializer, modifier | 构造器 |
| `destructor_declaration` | `name`(identifier), `parameters`(parameter_list), `body`(block/arrow_expression_clause) | attribute_list | 析构器 (`~ClassName()`) |
| `operator_declaration` | `operator`(`+`/`-`/`==`/...), `parameters`(parameter_list), `type`(type), `body`(block/arrow_expression_clause) | attribute_list, explicit_interface_specifier, modifier | 运算符重载 |
| `conversion_operator_declaration` | `type`(type), `parameters`(parameter_list), `body`(block/arrow_expression_clause) | attribute_list, explicit_interface_specifier, modifier | 隐式/显式转换运算符 |
| `indexer_declaration` | `parameters`(bracketed_parameter_list), `type`(type), `accessors`(accessor_list), `value`(arrow_expression_clause) | attribute_list, explicit_interface_specifier, modifier | 索引器 (`this[...]`) |
| `local_function_statement` | `name`(identifier), `parameters`(parameter_list), `type`(type), `body`(block/arrow_expression_clause), `type_parameters`(type_parameter_list) | attribute_list, modifier, type_parameter_constraints_clause | 局部函数 |

### 属性、事件与访问器

| 节点类型 | 字段 | children | 说明 |
|---|---|---|---|
| `property_declaration` | `name`(identifier), `type`(type), `accessors`(accessor_list), `value`(arrow_expression_clause/expression) | attribute_list, explicit_interface_specifier, modifier | 属性声明 |
| `accessor_declaration` | `name`(get/set/init/add/remove/identifier), `body`(block/arrow_expression_clause) | attribute_list, modifier | 单个访问器 (get/set/init) |
| `accessor_list` | (无 fields) | accessor_declaration | 访问器列表 `{ get; set; }` |
| `event_declaration` | `name`(identifier), `type`(type), `accessors`(accessor_list) | attribute_list, explicit_interface_specifier, modifier | 事件声明 (带 add/remove) |
| `event_field_declaration` | (无 fields) | attribute_list, modifier, variable_declaration | 事件字段声明 (`event EventHandler E;`) |

### 类型系统

`type` 是抽象节点，子类型: alias_qualified_name, array_type, function_pointer_type, generic_name, identifier, implicit_type, nullable_type, pointer_type, predefined_type, qualified_name, ref_type, scoped_type, tuple_type

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `predefined_type` | (无) | 内置类型 (`int`, `string`, `bool`, `void` 等) |
| `generic_name` | children: identifier, type_argument_list | 泛型名称 (`List<T>`) |
| `array_type` | `type`(type), `rank`(array_rank_specifier) | 数组类型 (`int[]`) |
| `nullable_type` | `type`(type) | 可空类型 (`int?`) |
| `tuple_type` | children: tuple_element | 元组类型 (`(int, string)`) |
| `pointer_type` | `type`(type) | 指针类型 (`int*`) |
| `function_pointer_type` | `returns`(type) + children: calling_convention, function_pointer_parameter | 函数指针 (`delegate*<int, void>`) |
| `qualified_name` | `qualifier`(identifier/generic_name/...), `name`(identifier/generic_name) | 限定名 (`A.B`) |
| `alias_qualified_name` | `alias`(identifier), `name`(identifier/generic_name) | 别名限定名 (`global::Foo`) |
| `ref_type` | `type`(type) | ref 类型 (`ref int`) |
| `scoped_type` | `type`(type) | scoped 类型 (`scoped ref`) |
| `implicit_type` | (无) | 隐式类型 (`var`) |

### 类型参数

| 节点类型 | 字段 | children | 说明 |
|---|---|---|---|
| `type_parameter_list` | (无) | type_parameter | `<T, U>` |
| `type_parameter` | `name`(identifier) | attribute_list | 单个类型参数 |
| `type_argument_list` | (无) | type | `<int, string>` |
| `type_parameter_constraints_clause` | (无) | identifier, type_parameter_constraint | `where T : class` |
| `type_parameter_constraint` | `type`(type) | constructor_constraint | 单个约束 (类型约束 或 `new()`) |
| `constructor_constraint` | (无) | (无) | `new()` 约束 |

### 特性 (Attributes)

| 节点类型 | 字段 | children | 说明 |
|---|---|---|---|
| `attribute_list` | (无) | attribute, attribute_target_specifier | `[...]` 特性列表 |
| `attribute` | `name`(identifier/generic_name/qualified_name/alias_qualified_name) | attribute_argument_list | 单个特性 |
| `attribute_argument_list` | (无) | attribute_argument | 特性参数列表 |
| `attribute_argument` | `name`(identifier) | expression | 单个特性参数 |
| `attribute_target_specifier` | (无) | (无) | 特性目标 (`[assembly: ...]`) |
| `global_attribute` | (无) | attribute | 全局特性 (`[assembly: ...]`) |

### 表达式

`expression` 是抽象节点，子类型: lvalue_expression, non_lvalue_expression

`lvalue_expression` 子类型: element_access_expression, element_binding_expression, generic_name, identifier, member_access_expression, parenthesized_expression, prefix_unary_expression, this, tuple_expression

`non_lvalue_expression` 子类型: anonymous_method_expression, anonymous_object_creation_expression, array_creation_expression, as_expression, assignment_expression, await_expression, base, binary_expression, cast_expression, checked_expression, conditional_access_expression, conditional_expression, default_expression, implicit_array_creation_expression, implicit_object_creation_expression, implicit_stackalloc_expression, initializer_expression, interpolated_string_expression, invocation_expression, is_expression, is_pattern_expression, lambda_expression, literal, makeref_expression, object_creation_expression, parenthesized_expression, postfix_unary_expression, prefix_unary_expression, preproc_if, query_expression, range_expression, ref_expression, reftype_expression, refvalue_expression, sizeof_expression, stackalloc_expression, switch_expression, throw_expression, typeof_expression, with_expression

### Lambda 与匿名函数

| 节点类型 | 字段 | children | 说明 |
|---|---|---|---|
| `lambda_expression` | `parameters`(implicit_parameter/parameter_list), `body`(block/expression), `type`(type) | attribute_list, modifier | Lambda 表达式 (`x => x + 1`) |
| `anonymous_method_expression` | `parameters`(parameter_list) | block, modifier | 匿名方法 (`delegate { ... }`) |
| `query_expression` | (无) | from_clause, group_clause, identifier, join_clause, let_clause, order_by_clause, select_clause, where_clause | LINQ 查询表达式 |

### 模式匹配 (C# 7+)

`pattern` 是抽象节点，子类型: and_pattern, constant_pattern, declaration_pattern, discard, list_pattern, negated_pattern, or_pattern, parenthesized_pattern, recursive_pattern, relational_pattern, type_pattern, var_pattern

| 节点类型 | 字段 | children | 说明 |
|---|---|---|---|
| `is_pattern_expression` | `expression`(expression), `pattern`(pattern) | (无) | `x is pattern` |
| `switch_expression` | (无) | expression, switch_expression_arm | switch 表达式 (C# 8+) |
| `switch_expression_arm` | (无) | expression, pattern, when_clause | switch 表达式分支 |
| `and_pattern` | `left`(pattern), `right`(pattern) | (无) | `and` 模式 |
| `or_pattern` | `left`(pattern), `right`(pattern) | (无) | `or` 模式 |
| `negated_pattern` | (无) | pattern | `not` 模式 |
| `declaration_pattern` | `type`(type), `name`(identifier) | discard, parenthesized_variable_designation | 类型声明模式 (`int x`) |
| `recursive_pattern` | `type`(type), `name`(identifier) | parenthesized_variable_designation, pattern, positional_pattern_clause, property_pattern_clause | 递归/解构模式 |
| `relational_pattern` | (无) | expression | 关系模式 (`> 0`) |
| `constant_pattern` | (无) | literal/expression/identifier/... | 常量模式 |
| `type_pattern` | `type`(type) | (无) | 纯类型模式 |
| `var_pattern` | `name`(identifier) | discard, parenthesized_variable_designation | `var` 模式 |
| `list_pattern` | `name`(identifier) | parenthesized_variable_designation, pattern | 列表模式 (`[1, 2, ..]`) |

### Async 与 Record

| 节点类型 | 字段 | children | 说明 |
|---|---|---|---|
| `await_expression` | (无) | expression | `await` 表达式 |
| `with_expression` | (无) | expression, with_initializer | `with` 表达式 (record 非破坏性修改) |
| `with_initializer` | (无) | expression, identifier | with 初始化器 `{ Prop = val }` |

### 语句

`statement` 是抽象节点，子类型: block, break_statement, checked_statement, continue_statement, do_statement, empty_statement, expression_statement, fixed_statement, for_statement, foreach_statement, goto_statement, if_statement, labeled_statement, local_declaration_statement, local_function_statement, lock_statement, preproc_if, return_statement, switch_statement, throw_statement, try_statement, unsafe_statement, using_statement, while_statement, yield_statement

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `switch_statement` | `value`(expression/tuple_expression), `body`(switch_body) | switch 语句 |
| `switch_body` | children: switch_section | switch 体 |
| `switch_section` | children: pattern, expression, statement, when_clause | switch 分支 (含 case/when) |
| `try_statement` | `body`(block) + children: catch_clause, finally_clause | try/catch/finally |
| `catch_clause` | `body`(block) + children: catch_declaration, catch_filter_clause | catch 子句 |
| `catch_declaration` | `type`(type), `name`(identifier) | catch 类型与变量 |
| `catch_filter_clause` | children: expression | `when` 过滤条件 |
| `for_statement` | `initializer`, `condition`(expression), `update`, `body`(statement) | for 循环 |
| `foreach_statement` | `left`, `right`(expression), `body`(statement), `type`(type) | foreach 循环 |
| `using_statement` | `body`(statement) + children: expression, variable_declaration | using 语句 |
| `yield_statement` | children: expression | yield return/break |
| `fixed_statement` | children: variable_declaration, statement | fixed 语句 (unsafe) |
| `unsafe_statement` | children: block | unsafe 块 |
| `lock_statement` | children: expression, statement | lock 语句 |

### 字段与变量

| 节点类型 | 字段 | children | 说明 |
|---|---|---|---|
| `field_declaration` | (无) | attribute_list, modifier, variable_declaration | 字段声明 |
| `variable_declaration` | `type`(type) | variable_declarator | 变量声明 `int x = 1, y = 2` |
| `variable_declarator` | `name`(identifier) | bracketed_argument_list, expression, tuple_pattern | 单个变量声明 |
| `local_declaration_statement` | (无) | modifier, variable_declaration | 局部变量声明 |
| `declaration_expression` | `name`(identifier), `type`(type) | (无) | 声明表达式 (如 out 参数) |
| `parameter` | `name`(identifier), `type`(type) | attribute_list, expression, modifier | 方法参数 |
| `parameter_list` | `name`, `type` | attribute_list, parameter | 参数列表 `(...)` |
| `bracketed_parameter_list` | `name`, `type` | attribute_list, parameter | 方括号参数列表 `[...]` (索引器) |

### 预处理指令

| 节点类型 | 说明 |
|---|---|
| `preproc_if` | `#if` 条件编译 |
| `preproc_elif` | `#elif` |
| `preproc_else` | `#else` |
| `preproc_define` | `#define` (extra) |
| `preproc_undef` | `#undef` (extra) |
| `preproc_region` | `#region` (extra) |
| `preproc_endregion` | `#endregion` (extra) |
| `preproc_line` | `#line` (extra) |
| `preproc_error` | `#error` (extra) |
| `preproc_warning` | `#warning` (extra) |
| `preproc_pragma` | `#pragma` (extra) |
| `preproc_nullable` | `#nullable` (extra) |
| `preproc_if_in_attribute_list` | 属性列表中的 `#if` |
| `preproc_arg` | 预处理指令参数 |

## highlights.scm 全部模式

### 变量

```
(identifier) @variable
```

### 方法

```
(method_declaration name: (identifier) @function)
(local_function_statement name: (identifier) @function)
```

### 类型

```
(interface_declaration name: (identifier) @type)
(class_declaration name: (identifier) @type)
(enum_declaration name: (identifier) @type)
(struct_declaration (identifier) @type)
(record_declaration (identifier) @type)
(namespace_declaration name: (identifier) @module)
(generic_name (identifier) @type)
(type_parameter (identifier) @property.definition)
(parameter type: (identifier) @type)
(type_argument_list (identifier) @type)
(as_expression right: (identifier) @type)
(is_expression right: (identifier) @type)
(_ type: (identifier) @type)
(base_list (identifier) @type)
(predefined_type) @type.builtin
```

### 构造器与析构器

```
(constructor_declaration name: (identifier) @constructor)
(destructor_declaration name: (identifier) @constructor)
```

### 枚举成员

```
(enum_member_declaration (identifier) @property.definition)
```

### 字面量

```
[
  (real_literal)
  (integer_literal)
] @number

[
  (character_literal)
  (string_literal)
  (raw_string_literal)
  (verbatim_string_literal)
  (interpolated_string_expression)
  (interpolation_start)
  (interpolation_quote)
] @string

(escape_sequence) @string.escape

[
  (boolean_literal)
  (null_literal)
] @constant.builtin
```

### 注释

```
(comment) @comment
```

### 标点与运算符

```
[
  ";"
  "."
  ","
] @punctuation.delimiter

[
  "--" "-" "-=" "&" "&=" "&&" "+" "++" "+="
  "<" "<=" "<<" "<<=" "=" "==" "!" "!=" "=>"
  ">" ">=" ">>" ">>=" ">>>" ">>>="
  "|" "|=" "||" "?" "??" "??="
  "^" "^=" "~" "*" "*=" "/" "/=" "%" "%=" ":"
] @operator

[
  "(" ")" "[" "]" "{" "}"
  (interpolation_brace)
] @punctuation.bracket
```

### 关键字 (modifier/implicit_type)

```
[
  (modifier)
  "this"
  (implicit_type)
] @keyword
```

### 关键字 (控制流/声明)

```
[
  "add" "alias" "as" "base" "break" "case" "catch" "checked"
  "class" "continue" "default" "delegate" "do" "else" "enum"
  "event" "explicit" "extern" "finally" "for" "foreach" "global"
  "goto" "if" "implicit" "interface" "is" "lock" "namespace"
  "notnull" "operator" "params" "return" "remove" "sizeof"
  "stackalloc" "static" "struct" "switch" "throw" "try" "typeof"
  "unchecked" "using" "while" "new" "await" "in" "yield"
  "get" "set" "when" "out" "ref" "from" "where" "select"
  "record" "init" "with" "let"
] @keyword
```

### 特性

```
(attribute name: (identifier) @attribute)
```

### 参数

```
(parameter name: (identifier) @variable.parameter)
```

### 类型约束

```
(type_parameter_constraints_clause (identifier) @property.definition)
```

### 方法调用

```
(invocation_expression (member_access_expression name: (identifier) @function))
```

## tags.scm 全部模式

### 定义

```
(class_declaration name: (identifier) @name) @definition.class
(interface_declaration name: (identifier) @name) @definition.interface
(method_declaration name: (identifier) @name) @definition.method
(namespace_declaration name: (identifier) @name) @definition.module
```

### 引用

```
(class_declaration (base_list (_) @name)) @reference.class
(interface_declaration (base_list (_) @name)) @reference.interface
(object_creation_expression type: (identifier) @name) @reference.class
(type_parameter_constraints_clause (identifier) @name) @reference.class
(type_parameter_constraint (type type: (identifier) @name)) @reference.class
(variable_declaration type: (identifier) @name) @reference.class
(invocation_expression function: (member_access_expression name: (identifier) @name)) @reference.send
(namespace_declaration name: (identifier) @name) @module
```

## 关键结构摘要

| 类别 | 节点类型 | highlights 捕获 | tags 捕获 |
|---|---|---|---|
| 类 | class_declaration | @type | @definition.class, @reference.class |
| 接口 | interface_declaration | @type | @definition.interface, @reference.interface |
| 结构体 | struct_declaration | @type | - |
| 枚举 | enum_declaration | @type | - |
| Record | record_declaration | @type | - |
| 委托 | delegate_declaration | - | - |
| 方法 | method_declaration | @function | @definition.method |
| 局部函数 | local_function_statement | @function | - |
| 构造器 | constructor_declaration | @constructor | - |
| 析构器 | destructor_declaration | @constructor | - |
| 属性 | property_declaration | - | - |
| 事件 | event_declaration | - | - |
| 命名空间 | namespace_declaration | @module | @definition.module, @module |
| Using | using_directive | - | - |
| 特性 | attribute | @attribute | - |
| 方法调用 | invocation_expression | @function | @reference.send |
| 参数 | parameter | @variable.parameter | - |
| 类型参数 | type_parameter | @property.definition | - |
| 内置类型 | predefined_type | @type.builtin | - |

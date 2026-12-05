# PHP Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: PHP
- **文件扩展名**: `.php`, `.phtml`
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-php
- **命名节点数**: 162

## AST 节点类型 (node-types.json)

### 核心声明节点

| 节点类型 | 字段 (Fields) | 子节点 (Children) | 说明 |
|---------|--------------|-------------------|------|
| `program` | - | 各类 statement | 根节点，表示整个 PHP 文件 |
| `class_declaration` | `name`: name, `body`: declaration_list, `attributes`: attribute_list | abstract_modifier, final_modifier, readonly_modifier, static_modifier, visibility_modifier, var_modifier, base_clause, class_interface_clause | 类定义 |
| `interface_declaration` | `name`: name, `body`: declaration_list, `attributes`: attribute_list | base_clause | 接口定义 |
| `trait_declaration` | `name`: name, `body`: declaration_list, `attributes`: attribute_list | - | Trait 定义 |
| `enum_declaration` | `name`: name, `body`: enum_declaration_list, `attributes`: attribute_list | primitive_type, class_interface_clause | Enum 定义 (PHP 8.1+) |
| `anonymous_class` | `attributes`, `body`: declaration_list | base_clause, class_interface_clause, arguments | 匿名类 (`new class { ... }`) |
| `namespace_definition` | `name`: namespace_name, `body`: compound_statement | - | 命名空间定义 |
| `namespace_use_declaration` | `type`: "function" / "const", `body`: namespace_use_group | namespace_name, namespace_use_clause | 命名空间 use 声明 |

### 函数/方法节点

| 节点类型 | 字段 (Fields) | 子节点 (Children) | 说明 |
|---------|--------------|-------------------|------|
| `function_definition` | `name`: name, `parameters`: formal_parameters, `body`: compound_statement, `return_type`: type / bottom_type, `attributes`: attribute_list | reference_modifier | 全局函数定义 |
| `method_declaration` | `name`: name, `parameters`: formal_parameters, `body`: compound_statement, `return_type`: type / bottom_type, `attributes`: attribute_list | abstract_modifier, final_modifier, readonly_modifier, reference_modifier, static_modifier, var_modifier, visibility_modifier | 类方法定义 |
| `anonymous_function` | `parameters`: formal_parameters, `body`: compound_statement, `return_type`: type / bottom_type, `attributes`: attribute_list, `static_modifier`, `reference_modifier` | anonymous_function_use_clause | 闭包 (`function() use() { ... }`) |
| `arrow_function` | `parameters`: formal_parameters, `body`: expression, `return_type`: type / bottom_type, `attributes`: attribute_list, `static_modifier`, `reference_modifier` | - | 箭头函数 (`fn() => ...`, PHP 7.4+) |
| `function_call_expression` | - | 各类表达式节点 | 函数调用 |
| `scoped_call_expression` | - | - | 静态方法调用 (`Class::method()`) |
| `member_call_expression` | - | - | 实例方法调用 (`$obj->method()`) |

### 属性/常量声明节点

| 节点类型 | 字段 (Fields) | 子节点 (Children) | 说明 |
|---------|--------------|-------------------|------|
| `property_declaration` | `type`: type, `attributes`: attribute_list | abstract_modifier, final_modifier, property_element, property_hook_list, readonly_modifier, static_modifier, var_modifier, visibility_modifier | 类属性声明 |
| `property_element` | - | variable_name, expression (默认值) | 属性元素 |
| `property_hook` | - | - | 属性钩子 (PHP 8.4+, get/set) |
| `property_hook_list` | - | property_hook | 属性钩子列表 |
| `property_promotion_parameter` | - | - | 构造器属性提升 (PHP 8.0+) |
| `class_constant_declaration` | - | - | 类常量声明 (`const X = ...`) |
| `const_declaration` | `type`: type, `attributes`: attribute_list | const_element | 全局常量声明 |
| `const_element` | - | name, expression | 常量元素 |

### Attribute 系统 (PHP 8.0+)

| 节点类型 | 字段 | 子节点 | 说明 |
|---------|------|--------|------|
| `attribute_list` | - | attribute_group | 属性列表容器 (`#[...]`) |
| `attribute_group` | - | attribute | 属性分组 |
| `attribute` | `parameters`: arguments | name / qualified_name / relative_name | 单个属性 (`#[Route('/api')]`) |

### 类型系统节点

| 节点类型 | 子节点 | 说明 |
|---------|--------|------|
| `named_type` | name / qualified_name / relative_name | 具名类型 (类名、接口名等) |
| `primitive_type` | - | 原始类型 (int, string, bool, float, array, callable, iterable, void, never, mixed, object) |
| `union_type` | named_type, optional_type, primitive_type | 联合类型 (`int\|string`) |
| `intersection_type` | named_type, optional_type, primitive_type | 交集类型 (`A&B`) |
| `disjunctive_normal_form_type` | - | 析取范式类型 (`A&B\|C&D`) |
| `nullable_type` | - | 可空类型 (`?int`) |
| `optional_type` | - | 可选类型 |
| `bottom_type` | - | 底类型 (never) |
| `cast_type` | - | 类型转换关键字 (int, string 等) |

### 控制流语句节点

| 节点类型 | 字段 (Fields) | 说明 |
|---------|--------------|------|
| `if_statement` | - | 子节点: condition, then, else_if_clause, else_clause |
| `else_if_clause` | `condition`, `body` | elseif 分支 |
| `else_clause` | `body` | else 分支 |
| `for_statement` | - | for 循环 |
| `foreach_statement` | - | foreach 循环 |
| `while_statement` | - | while 循环 |
| `do_statement` | `body`, `condition` | do-while 循环 |
| `switch_statement` | - | 子节点: switch_block |
| `switch_block` | - | 子节点: case_statement, default_statement |
| `case_statement` | `value` | switch case 分支 |
| `match_expression` | - | match 表达式 (PHP 8.0+) |
| `match_block` | - | match 块 |
| `match_conditional_expression` | - | match 条件表达式 |
| `match_default_expression` | - | match 默认表达式 |
| `try_statement` | - | 子节点: compound_statement, catch_clause, finally_clause |
| `catch_clause` | `name`, `type`, `body` | catch 子句 |
| `finally_clause` | - | finally 子句 |
| `break_statement` | - | break |
| `continue_statement` | - | continue |
| `return_statement` | - | 子节点: expression |
| `throw_expression` | - | throw 表达式 (PHP 8.0+, 可作为表达式) |

### 表达式节点

| 节点类型 | 字段 (Fields) | 说明 |
|---------|--------------|------|
| `assignment_expression` | `left`, `right` | 赋值表达式 |
| `augmented_assignment_expression` | `left`, `operator`, `right` | 复合赋值 (`+=`, `.=`, 等) |
| `reference_assignment_expression` | - | 引用赋值 (`$a = &$b`) |
| `binary_expression` | `left`, `operator`, `right` | 二元运算 |
| `unary_op_expression` | - | 一元运算 |
| `conditional_expression` | `condition`, `body`, `alternative` | 三元表达式 (`? :`) |
| `cast_expression` | `type`, `value` | 类型转换 |
| `member_access_expression` | - | 成员访问 (`$obj->prop`) |
| `nullsafe_member_access_expression` | - | 空安全成员访问 (`$obj?->prop`, PHP 8.0+) |
| `nullsafe_member_call_expression` | - | 空安全方法调用 (`$obj?->method()`) |
| `scoped_property_access_expression` | - | 静态属性访问 (`Class::$prop`) |
| `class_constant_access_expression` | - | 类常量访问 (`Class::CONST`) |
| `subscript_expression` | - | 数组下标访问 (`$arr[0]`) |
| `object_creation_expression` | - | 对象创建 (`new Class()`) |
| `clone_expression` | - | clone 表达式 |
| `array_creation_expression` | - | 数组创建 (`[]` 或 `array()`) |
| `list_literal` | - | list 解构 |
| `include_expression` | - | include |
| `include_once_expression` | - | include_once |
| `require_expression` | - | require |
| `require_once_expression` | - | require_once |
| `echo_statement` | - | echo 语句 |
| `print_intrinsic` | - | print |
| `exit_statement` | - | exit/die |
| `shell_command_expression` | - | 反引号 shell 命令 |
| `error_suppression_expression` | - | 错误抑制运算符 (`@expr`) |
| `yield_expression` | - | yield / yield from |
| `variadic_unpacking` | - | 变参解包 (`...$args`) |

### 名称/标识符节点

| 节点类型 | 说明 |
|---------|------|
| `name` | 简单标识符 (`Foo`) |
| `qualified_name` | 限定名 (`Namespace\Foo`) |
| `relative_name` | 相对名 (`namespace\Foo`) |
| `namespace_name` | 命名空间名 (`A\B\C`) |
| `variable_name` | 变量名 (`$var`) |
| `dynamic_variable_name` | 动态变量名 (`$$var`) |
| `relative_scope` | 解析运算符范围 (`self`, `static`, `parent`) |

### 参数节点

| 节点类型 | 字段 | 说明 |
|---------|------|------|
| `formal_parameters` | - | 函数参数列表容器 |
| `simple_parameter` | - | 普通参数 |
| `variadic_parameter` | - | 可变参数 (`...$args`) |
| `argument` | `name`, `reference_modifier` | 调用实参 |
| `argument_placeholder` | - | 参数占位符 |
| `arguments` | - | 实参列表 |

### 修饰符节点

| 节点类型 | 说明 |
|---------|------|
| `visibility_modifier` | public / protected / private |
| `abstract_modifier` | abstract |
| `final_modifier` | final |
| `static_modifier` | static |
| `readonly_modifier` | readonly (PHP 8.2+) |
| `reference_modifier` | & (引用) |
| `by_ref` | 按引用传递 |
| `var_modifier` | var (旧式属性声明) |

### 字符串/Heredoc 节点

| 节点类型 | 说明 |
|---------|------|
| `string` | 普通字符串 |
| `string_content` | 字符串内容 |
| `encapsed_string` | 双引号插值字符串 |
| `text_interpolation` | 字符串插值片段 |
| `escape_sequence` | 转义序列 |
| `heredoc` | Heredoc 结构 |
| `heredoc_start` | Heredoc 开始标记 |
| `heredoc_body` | Heredoc 内容 |
| `heredoc_end` | Heredoc 结束标记 |
| `nowdoc` | Nowdoc 结构 |
| `nowdoc_body` | Nowdoc 内容 |
| `nowdoc_string` | Nowdoc 字符串 |

### 杂项节点

| 节点类型 | 说明 |
|---------|------|
| `comment` | 注释 (// 和 /* */) |
| `boolean` | true / false |
| `null` | null |
| `integer` | 整数 |
| `float` | 浮点数 |
| `php_tag` | PHP 开始标签 (`<?php`) |
| `php_end_tag` | PHP 结束标签 (`?>`) |
| `text` | PHP 标签外的纯文本 |
| `declaration_list` | 声明列表 (类体/接口体等) |
| `compound_statement` | 复合语句 (代码块 `{...}`) |
| `colon_block` | 冒号风格代码块 |
| `base_clause` | extends 子句 (父类名) |
| `class_interface_clause` | implements 子句 (接口名列表) |
| `enum_case` | 枚举成员 |
| `enum_declaration_list` | 枚举成员列表 |
| `use_list` | use 列表 |
| `use_declaration` | use 声明 (trait) |
| `use_as_clause` | use as 子句 |
| `use_instead_of_clause` | use insteadof 子句 |
| `global_declaration` | global 声明 |
| `function_static_declaration` | 函数内 static 变量声明 |
| `static_variable_declaration` | 静态变量声明 |
| `declare_statement` | declare 语句 |
| `declare_directive` | declare 指令 |
| `goto_statement` | goto 语句 |
| `named_label_statement` | 命名标签 |
| `unset_statement` | unset 语句 |
| `update_expression` | 自增/自减 (`++`/`--`) |
| `pair` | 键值对 (`key => value`) |
| `sequence_expression` | 逗号表达式 |
| `empty_statement` | 空语句 (`;`) |
| `expression_statement` | 表达式语句 |

## SCM 查询模式

### highlights.scm

1. `[(php_tag) (php_end_tag)] @tag`
   - `@tag` -- PHP 开始/结束标签 (`<?php`, `?>`)

2. 关键字列表 `["and" "as" "break" "case" "catch" "class" "clone" "const" "continue" "declare" "default" "do" "echo" "else" "elseif" "enddeclare" "endfor" "endforeach" "endif" "endswitch" "endwhile" "enum" "exit" "extends" "finally" "fn" "for" "foreach" "function" "global" "goto" "if" "implements" "include" "include_once" "instanceof" "insteadof" "interface" "match" "namespace" "new" "or" "print" "require" "require_once" "return" "switch" "throw" "trait" "try" "use" "while" "xor" "yield" "yield from" (abstract_modifier) (final_modifier) (readonly_modifier) (static_modifier) (visibility_modifier)] @keyword`
   - `@keyword` -- 所有 PHP 关键字及修饰符

3. `(function_static_declaration "static" @keyword)`
   - `@keyword` -- 函数内 static 变量声明中的 static 关键字

4. `(namespace_definition name: (namespace_name (name) @module))`
   - `@module` -- 命名空间定义中的命名空间名称段

5. `(namespace_name (name) @module)`
   - `@module` -- 所有命名空间名称段

6. `(namespace_use_clause [(name) @type (qualified_name (name) @type) alias: (name) @type])`
   - `@type` -- use 导入的类/命名空间名

7. `(namespace_use_clause type: "function" [(name) @function (qualified_name (name) @function) alias: (name) @function])`
   - `@function` -- use function 导入的函数名

8. `(namespace_use_clause type: "const" [(name) @constant (qualified_name (name) @constant) alias: (name) @constant])`
   - `@constant` -- use const 导入的常量名

9. `(relative_name "namespace" @module.builtin)`
   - `@module.builtin` -- 相对名称中的 namespace 关键字

10. `(relative_scope) @variable.builtin`
    - `@variable.builtin` -- self/static/parent

11. `(variable_name) @variable`
    - `@variable` -- 所有变量名 (`$var`)

12. `(method_declaration name: (name) @constructor (#eq? @constructor "__construct"))`
    - `@constructor` -- 构造方法 `__construct`

13. `(object_creation_expression [(name) @constructor (qualified_name (name) @constructor) (relative_name (name) @constructor)])`
    - `@constructor` -- new 表达式中的类名

14. `((name) @constant (#match? @constant "^_?[A-Z][A-Z\\d_]+$"))`
    - `@constant` -- 全大写标识符作为常量

15. `((name) @constant.builtin (#match? @constant.builtin "^__[A-Z][A-Z\\d_]+__$"))`
    - `@constant.builtin` -- 魔术常量 (`__CLASS__`, `__METHOD__` 等)

16. `(const_declaration (const_element (name) @constant))`
    - `@constant` -- const 声明中的常量名

17. `(primitive_type) @type.builtin`
    - `@type.builtin` -- 原始类型 (int, string, bool 等)

18. `(cast_type) @type.builtin`
    - `@type.builtin` -- 类型转换关键字

19. `(named_type [(name) @type (qualified_name (name) @type) (relative_name (name) @type)]) @type`
    - `@type` -- 具名类型

20. `(named_type (name) @type.builtin (#any-of? @type.builtin "static" "self"))`
    - `@type.builtin` -- static/self 作为类型使用

21. `(scoped_call_expression scope: [(name) @type (qualified_name (name) @type) (relative_name (name) @type)])`
    - `@type` -- 静态调用中的作用域名 (`Class::method()`)

22. `(array_creation_expression "array" @function.builtin)`
    - `@function.builtin` -- array() 结构

23. `(list_literal "list" @function.builtin)`
    - `@function.builtin` -- list() 结构

24. `(exit_statement "exit" @function.builtin "(")`
    - `@function.builtin` -- exit() 结构

25. `(method_declaration name: (name) @function.method)`
    - `@function.method` -- 方法名

26. `(function_call_expression function: [(qualified_name (name)) (relative_name (name)) (name)] @function)`
    - `@function` -- 函数调用中的函数名

27. `(scoped_call_expression name: (name) @function)`
    - `@function` -- 静态方法调用中的方法名

28. `(member_call_expression name: (name) @function.method)`
    - `@function.method` -- 实例方法调用中的方法名

29. `(function_definition name: (name) @function)`
    - `@function` -- 函数定义中的函数名

30. `(property_element (variable_name) @property)`
    - `@property` -- 属性声明中的属性名

31. `(member_access_expression name: (variable_name (name)) @property)`
    - `@property` -- 成员访问中的属性名 (`$obj->$prop`)

32. `(member_access_expression name: (name) @property)`
    - `@property` -- 成员访问中的属性名 (`$obj->prop`)

33. `[(string) (string_content) (encapsed_string) (heredoc) (heredoc_body) (nowdoc_body)] @string`
    - `@string` -- 所有字符串类型

34. `(boolean) @constant.builtin`
    - `@constant.builtin` -- true/false

35. `(null) @constant.builtin`
    - `@constant.builtin` -- null

36. `[(integer) (float)] @number`
    - `@number` -- 数值字面量

37. `(comment) @comment`
    - `@comment` -- 注释

38. `((name) @variable.builtin (#eq? @variable.builtin "this"))`
    - `@variable.builtin` -- `$this` 中的 this

39. `"$" @operator`
    - `@operator` -- 美元符号作为运算符

### injections.scm

1. `((comment) @injection.content (#set! injection.language "phpdoc"))`
   - 注释内容注入为 phpdoc 语言，实现 PHPDoc 注释中的类型标注高亮

2. `(heredoc (heredoc_body) @injection.content (heredoc_end) @injection.language)`
   - Heredoc 内容根据结束标记动态注入对应语言（如 `$html = <<<HTML ... HTML;` 注入为 HTML）

3. `(nowdoc (nowdoc_body) @injection.content (heredoc_end) @injection.language)`
   - Nowdoc 内容根据结束标记动态注入对应语言（与 Heredoc 类似，但不解析变量）

### tags.scm

1. `(namespace_definition name: (namespace_name) @name) @definition.module`
   - `@definition.module` / `@name` -- 命名空间定义，提取命名空间名用于代码导航

2. `(interface_declaration name: (name) @name) @definition.interface`
   - `@definition.interface` / `@name` -- 接口定义，提取接口名

3. `(trait_declaration name: (name) @name) @definition.interface`
   - `@definition.interface` / `@name` -- Trait 定义，提取 trait 名（归类为 interface）

4. `(class_declaration name: (name) @name) @definition.class`
   - `@definition.class` / `@name` -- 类定义，提取类名用于代码导航

5. `(class_interface_clause [(name) (qualified_name)] @name) @reference.implementation`
   - `@reference.implementation` / `@name` -- implements 子句中的接口引用

6. `(property_declaration (property_element (variable_name (name) @name)))) @definition.field`
   - `@definition.field` / `@name` -- 类属性定义，提取属性名

7. `(function_definition name: (name) @name) @definition.function`
   - `@definition.function` / `@name` -- 函数定义，提取函数名用于代码导航

8. `(method_declaration name: (name) @name) @definition.function`
   - `@definition.function` / `@name` -- 方法定义，提取方法名

9. `(object_creation_expression [(qualified_name (name) @name) (variable_name (name) @name)]) @reference.class`
   - `@reference.class` / `@name` -- new 表达式中的类引用

10. `(function_call_expression function: [(qualified_name (name) @name) (variable_name (name)) @name]) @reference.call`
    - `@reference.call` / `@name` -- 函数调用引用，提取被调用函数名

11. `(scoped_call_expression name: (name) @name) @reference.call`
    - `@reference.call` / `@name` -- 静态方法调用引用

12. `(member_call_expression name: (name) @name) @reference.call`
    - `@reference.call` / `@name` -- 实例方法调用引用

## 结构化提取要点

### 函数/方法提取

- **函数定义**: `function_definition` 节点，字段 `name` 获取函数名，`parameters` 获取参数列表，`body` 获取函数体，`return_type` 获取返回类型
- **方法定义**: `method_declaration` 节点，字段同上，额外子节点包含修饰符（visibility, static, abstract, final）
- **闭包**: `anonymous_function` 节点，含 `anonymous_function_use_clause` 子节点捕获 `use` 变量
- **箭头函数**: `arrow_function` 节点，`body` 字段为单个 expression 而非 compound_statement
- **函数调用**: `function_call_expression` 匹配全局函数调用
- **方法调用**: `member_call_expression` 匹配实例方法，`scoped_call_expression` 匹配静态方法

### 类/接口/Trait/Enum 提取

- **类定义**: `class_declaration`，字段 `name`（类名）、`body`（declaration_list）、`attributes`
- **继承**: `base_clause` 子节点包含父类名（name / qualified_name / relative_name）
- **接口实现**: `class_interface_clause` 子节点包含接口名列表
- **接口定义**: `interface_declaration`，字段 `name`、`body`，可选 `base_clause`（接口继承）
- **Trait**: `trait_declaration`，结构类似类但无继承子句
- **Enum**: `enum_declaration`，`body` 为 `enum_declaration_list`，含 `enum_case` 成员；可选 `primitive_type` 子节点（Backed Enum）
- **匿名类**: `anonymous_class`，用于 `new class { ... }` 表达式

### Attribute 提取 (PHP 8.0+)

- **结构层次**: `attribute_list` > `attribute_group` > `attribute`
- **Attribute**: `attribute` 节点，子节点为名称（name / qualified_name / relative_name），可选 `parameters` 字段（arguments）
- **挂载位置**: `class_declaration`、`method_declaration`、`function_definition`、`property_declaration`、`anonymous_function`、`arrow_function` 均有 `attributes` 字段

### 命名空间/Use 提取

- **命名空间**: `namespace_definition`，字段 `name` 为 `namespace_name`（含多个 `name` 段），可选 `body`（带花括号的命名空间）
- **命名空间名**: `namespace_name` 由多个 `name` 节点组成（如 `App\Models\User` 产生三个 name 段）
- **Use 声明**: `namespace_use_declaration`，可选 `type` 字段区分 class/function/const 导入
- **Use 子句**: `namespace_use_clause` 包含实际导入名和可选别名
- **Use 分组**: `namespace_use_group` 用于 `use Namespace\{A, B, C}` 语法

### 类型系统提取

- **联合类型**: `union_type`，子节点含多个类型成分（named_type / primitive_type / optional_type），用 `|` 分隔
- **交集类型**: `intersection_type`，子节点含多个 named_type，用 `&` 分隔
- **DNF 类型**: `disjunctive_normal_form_type`，析取范式（`A&B | C&D`）
- **可空类型**: `nullable_type`，`?` 前缀
- **具名类型**: `named_type`，子节点为 name / qualified_name / relative_name
- **返回类型**: function_definition / method_declaration 的 `return_type` 字段可为 `type` 或 `bottom_type`（never）

### 注释/文档提取

- **注释**: `comment` 节点，支持 `//` 单行和 `/* */` 多行
- **PHPDoc**: 通过 injections.scm 自动将 comment 内容注入为 phpdoc 语言处理
- **Heredoc/Nowdoc**: 通过 `heredoc_end` 标记动态识别嵌入语言（如 HTML, SQL, JSON）

### 特殊构造

- **构造器属性提升 (PHP 8.0+)**: `property_promotion_parameter` 节点出现在构造函数参数中
- **属性钩子 (PHP 8.4+)**: `property_hook` / `property_hook_list` 节点
- **空安全运算符 (PHP 8.0+)**: `nullsafe_member_access_expression` 和 `nullsafe_member_call_expression`
- **Match 表达式 (PHP 8.0+)**: `match_expression` 包含 `match_block`、`match_conditional_expression`、`match_default_expression`
- **First-class 可调用语法**: `variadic_placeholder` 节点（`strlen(...)`）
- **Trait 使用冲突解决**: `use_instead_of_clause` 和 `use_as_clause` 节点
- **Foreach 解构**: `array_element_initializer` 和 `pair` 节点支持 `[$a, $b] as [$x, $y]`
- **Generators**: `yield_expression` 支持 `yield` 和 `yield from`
- **Declare 严格类型**: `declare_statement` 含 `declare_directive`（如 `declare(strict_types=1)`）

## See also

- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构

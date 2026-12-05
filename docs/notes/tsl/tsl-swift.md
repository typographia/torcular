# Swift Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Swift
- **文件扩展名**: `.swift`
- **上游仓库**: https://github.com/alex-pinkus/tree-sitter-swift
- **TSLP 修订**: 0.7.1

## AST 节点类型 (node-types.json)

### 核心结构节点

| 节点类型 | 字段/子节点 | 说明 |
|---------|------------|------|
| `source_file` | children: `class_declaration`, `protocol_declaration`, `import_declaration`, `function_declaration`, `typealias_declaration`, `operator_declaration`, `precedence_group_declaration`, `property_declaration`, `enum_entry` 等 | 顶层文件节点 |
| `class_declaration` | fields: `body`(class_body/enum_class_body), `declaration_kind`(actor/class/enum/extension/struct), `name`(type_identifier 等); children: `attribute`, `inheritance_specifier`, `modifiers`, `type_parameters`, `type_constraints` | 统一的类/结构体/枚举/actor/extension 声明 |
| `protocol_declaration` | fields: `body`(protocol_body), `declaration_kind`("protocol"), `name`(type_identifier); children: `attribute`, `inheritance_specifier`, `modifiers`, `type_parameters`, `type_constraints` | 协议声明 |
| `protocol_body` | children: `associatedtype_declaration`, `deinit_declaration`, `init_declaration`, `protocol_function_declaration`, `protocol_property_declaration`, `subscript_declaration`, `typealias_declaration` | 协议体内容 |
| `import_declaration` | children: `identifier`, `modifiers` | 导入声明 |

### 表达式/语句节点

| 节点类型 | 说明 |
|---------|------|
| `function_declaration` | fields: `body`(function_body), `name`(simple_identifier) |
| `init_declaration` | 构造器声明 |
| `deinit_declaration` | 析构器声明 |
| `property_declaration` | fields: `name`(pattern), `value`, `computed_value`(computed_property) |
| `computed_property` | 计算属性 |
| `subscript_declaration` | 下标声明 |
| `protocol_function_declaration` | 协议中的函数声明 |
| `protocol_property_declaration` | 协议中的属性声明 |
| `operator_declaration` | 运算符声明 |
| `precedence_group_declaration` | 优先级组声明 |
| `typealias_declaration` | 类型别名 |
| `call_expression` | 函数调用 |
| `navigation_expression` | 成员访问 (`.` 语法) |
| `lambda_literal` | 闭包字面量 |
| `ternary_expression` | 三元表达式 |
| `try_expression` | try 表达式 |
| `await_expression` | await 表达式 |
| `regex_literal` | 正则字面量 |

### 类型/协议节点

| 节点类型 | 说明 |
|---------|------|
| `type_identifier` | 类型标识符 |
| `user_type` | 用户定义类型 |
| `array_type` | 数组类型 |
| `dictionary_type` | 字典类型 |
| `function_type` | 函数类型 |
| `optional_type` | 可选类型 |
| `tuple_type` | 元组类型 |
| `opaque_type` | 不透明类型 (`some`) |
| `existential_type` | 存在类型 (`any`) |
| `protocol_composition_type` | 协议组合类型 (`&`) |
| `metatype` | 元类型 (`.Type`) |
| `type_parameter_pack` | 类型参数包 |
| `type_pack_expansion` | 类型包展开 |
| `parameter` | 参数节点 (fields: `external_name`, `name`) |
| `type_constraints` | 类型约束 (`where` 子句) |
| `inheritance_specifier` | 继承/遵循说明符 |
| `suppressed_constraint` | 抑制约束 |

## SCM 查询模式

### highlights.scm

| S-expression 模式 | @capture 名称 | 匹配说明 |
|---|---|---|
| `["." ";" ":" ","]` | `@punctuation.delimiter` | 标点分隔符 |
| `["(" ")" "[" "]" "{" "}"]` | `@punctuation.bracket` | 括号 |
| `(type_identifier)` | `@type` | 类型标识符 |
| `[(self_expression) (super_expression)]` | `@variable.builtin` | self/super 内置变量 |
| `["func" "deinit"]` | `@keyword.function` | 函数声明关键字 |
| `[(visibility_modifier) (member_modifier) (function_modifier) (property_modifier) (parameter_modifier) (inheritance_modifier) (mutation_modifier)]` | `@keyword.modifier` | 修饰符关键字 |
| `(simple_identifier)` | `@variable` | 普通标识符/变量 |
| `(function_declaration (simple_identifier))` | `@function.method` | 函数声明中的方法名 |
| `(protocol_function_declaration name: (simple_identifier))` | `@function.method` | 协议中的函数方法名 |
| `(init_declaration "init")` | `@constructor` | init 构造器 |
| `(parameter external_name: (simple_identifier))` | `@variable.parameter` | 参数外部名 |
| `(parameter name: (simple_identifier))` | `@variable.parameter` | 参数内部名 |
| `(type_parameter (type_identifier))` | `@variable.parameter` | 类型参数 |
| `(inheritance_constraint (identifier (simple_identifier)))` | `@variable.parameter` | where 子句继承约束中的参数 |
| `(equality_constraint (identifier (simple_identifier)))` | `@variable.parameter` | where 子句等式约束中的参数 |
| `["protocol" "extension" "indirect" "nonisolated" "override" "convenience" "required" "some" "any" "weak" "unowned" "didSet" "willSet" "subscript" "let" "var" (throws) (where_keyword) (getter_specifier) (setter_specifier) (modify_specifier) (else) (as_operator)]` | `@keyword` | 通用关键字 |
| `["enum" "struct" "class" "typealias"]` | `@keyword.type` | 类型声明关键字 |
| `["async" "await"]` | `@keyword.coroutine` | 协程关键字 |
| `(shebang_line)` | `@keyword.directive` | shebang 行 |
| `(class_body (property_declaration (pattern (simple_identifier))))` | `@variable.member` | 类体中的属性成员 |
| `(protocol_property_declaration (pattern (simple_identifier)))` | `@variable.member` | 协议中的属性成员 |
| `(navigation_expression (navigation_suffix (simple_identifier)))` | `@variable.member` | 导航表达式中的成员 |
| `(value_argument name: (value_argument_label (simple_identifier)))` | `@variable.member` | 函数参数标签 |
| `(import_declaration "import")` | `@keyword.import` | 导入关键字 |
| `(enum_entry "case")` | `@keyword` | 枚举 case 关键字 |
| `(modifiers (attribute "@" @attribute (user_type (type_identifier) @attribute)))` | `@attribute` | 属性修饰符 (@) |
| `(call_expression (simple_identifier))` | `@function.call` | 直接函数调用 |
| `(call_expression (navigation_expression (navigation_suffix (simple_identifier))))` | `@function.call` | 成员函数调用 |
| `(call_expression (prefix_expression (simple_identifier)))` | `@function.call` | 前缀表达式中的函数调用 |
| `((navigation_expression (simple_identifier) @type) (#match? @type "^[A-Z]"))` | `@type` | 大写开头的导航表达式目标识别为类型 |
| `(directive)` | `@keyword.directive` | 编译器指令 |
| `[(diagnostic) (availability_condition) (playground_literal) (key_path_string_expression) (selector_expression) (external_macro_definition)]` | `@function.macro` | 宏/诊断等特殊构造 |
| `(special_literal)` | `@constant.macro` | 特殊字面量 (#file, #line 等) |
| `(for_statement "for")` | `@keyword.repeat` | for 循环关键字 |
| `(for_statement "in")` | `@keyword.repeat` | for-in 关键字 |
| `["while" "repeat" "continue" "break"]` | `@keyword.repeat` | 循环关键字 |
| `(guard_statement "guard")` | `@keyword.conditional` | guard 条件关键字 |
| `(if_statement "if")` | `@keyword.conditional` | if 条件关键字 |
| `(switch_statement "switch")` | `@keyword.conditional` | switch 条件关键字 |
| `(switch_entry "case")` | `@keyword` | switch case |
| `(switch_entry "fallthrough")` | `@keyword` | fallthrough |
| `(switch_entry (default_keyword))` | `@keyword` | default |
| `"return"` | `@keyword.return` | return 关键字 |
| `(ternary_expression ["?" ":"])` | `@keyword.conditional.ternary` | 三元运算符 |
| `[(try_operator) "do" (throw_keyword) (catch_keyword)]` | `@keyword.exception` | 异常处理关键字 |
| `(statement_label)` | `@label` | 语句标签 |
| `[(comment) (multiline_comment)]` | `@comment @spell` | 注释 |
| `((comment) (#match? @comment.documentation "^///[^/]"))` | `@comment.documentation` | 单行文档注释 (`///`) |
| `((comment) (#match? @comment.documentation "^///$"))` | `@comment.documentation` | 空文档注释行 |
| `((multiline_comment) (#match? @comment.documentation "^/[*][*][^*].*[*]/$"))` | `@comment.documentation` | 多行文档注释 (`/** */`) |
| `(line_str_text)` | `@string` | 单行字符串文本 |
| `(str_escaped_char)` | `@string.escape` | 字符串转义 |
| `(multi_line_str_text)` | `@string` | 多行字符串文本 |
| `(raw_str_part)` | `@string` | 原始字符串 |
| `(raw_str_end_part)` | `@string` | 原始字符串结尾 |
| `(line_string_literal ["\\(" ")"])` | `@punctuation.special` | 字符串插值分隔符 |
| `(multi_line_string_literal ["\\(" ")"])` | `@punctuation.special` | 多行字符串插值分隔符 |
| `(raw_str_interpolation [(raw_str_interpolation_start) ")"])` | `@punctuation.special` | 原始字符串插值分隔符 |
| `["\"" "\"\"\""]` | `@string` | 字符串引号 |
| `(lambda_literal "in")` | `@keyword.operator` | 闭包中的 in 关键字 |
| `[(integer_literal) (hex_literal) (oct_literal) (bin_literal)]` | `@number` | 整数字面量 |
| `(real_literal)` | `@number.float` | 浮点数字面量 |
| `(boolean_literal)` | `@boolean` | 布尔字面量 |
| `"nil"` | `@constant.builtin` | nil 常量 |
| `(wildcard_pattern)` | `@character.special` | 通配符模式 (`_`) |
| `(regex_literal)` | `@string.regexp` | 正则表达式字面量 |
| `(custom_operator)` | `@operator` | 自定义运算符 |
| `["+" "-" "*" "/" "%" "=" "+=" "-=" "*=" "/=" "<" ">" "<<" ">>" "<=" ">=" "++" "--" "^" "&" "&&" "\|" "\|\|" "~" "%=" "!=" "!==" "==" "===" "?" "??" "->" "..<" "..." (bang)]` | `@operator` | 运算符 |
| `(type_arguments ["<" ">"])` | `@punctuation.bracket` | 泛型参数括号 |

### injections.scm

| S-expression 模式 | 设置 | 说明 |
|---|---|---|
| `((regex_literal) @injection.content (#set! injection.language "regex"))` | language=regex | 将 `regex_literal` 节点注入为 regex 语言解析 |
| `([(comment) (multiline_comment)] @injection.content (#set! injection.language "comment"))` | language=comment | 将注释节点注入为 comment 语言解析 |

### locals.scm

| S-expression 模式 | @capture 名称 | 说明 |
|---|---|---|
| `(import_declaration (identifier) @local.definition.import)` | `@local.definition.import` | 导入定义为 local import 定义 |
| `(function_declaration name: (simple_identifier) @local.definition.function)` | `@local.definition.function` | 函数定义名为 local function 定义 |
| `[(statements) (for_statement) (while_statement) (repeat_while_statement) (do_statement) (if_statement) (guard_statement) (switch_statement) (property_declaration) (function_declaration) (class_declaration) (protocol_declaration)]` | `@local.scope` | 局部作用域边界 |

### tags.scm

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(class_declaration name: (type_identifier) @name)` | `@definition.class` | 类定义 tag |
| `(protocol_declaration name: (type_identifier) @name)` | `@definition.interface` | 协议定义 tag (映射为 interface) |
| `(class_declaration (class_body [(function_declaration name: (simple_identifier) @name) (subscript_declaration (parameter (simple_identifier) @name)) (init_declaration "init" @name) (deinit_declaration "deinit" @name)]))` | `@definition.method` | 类体中的方法定义 tag |
| `(protocol_declaration (protocol_body [(protocol_function_declaration name: (simple_identifier) @name) (subscript_declaration (parameter (simple_identifier) @name)) (init_declaration "init" @name)]))` | `@definition.method` | 协议体中的方法定义 tag |
| `(class_declaration (class_body [(property_declaration (pattern (simple_identifier) @name))]))` | `@definition.property` | 类体中的属性定义 tag |
| `(property_declaration (pattern (simple_identifier) @name))` | `@definition.property` | 顶层属性定义 tag |
| `(function_declaration name: (simple_identifier) @name)` | `@definition.function` | 顶层函数定义 tag |

**代码导航提取要点**:
- `class_declaration` 和 `protocol_declaration` 被识别为顶层 `definition.class` 和 `definition.interface`
- 类体内的 `function_declaration`、`init_declaration`、`deinit_declaration`、`subscript_declaration` 被识别为 `definition.method`
- `property_declaration` 在类体内被识别为 `definition.property`
- 顶层 `function_declaration` 被识别为 `definition.function`
- 注意：`struct`、`actor`、`enum`、`extension` 声明均通过 `class_declaration` 节点表示（通过 `declaration_kind` 字段区分），在 tags 中统一归为 class

## 结构化提取要点

### 函数/方法提取

Swift 的 `function_declaration` 节点结构：
- **field `name`**: `simple_identifier` -- 函数名
- **field `body`**: `function_body` -- 函数体
- **field `default_value`**: 参数默认值表达式
- 子节点包含: `modifiers`, `parameter`, `type_parameters`, `type_constraints`

协议中的函数使用 `protocol_function_declaration`，结构类似但无 body。

构造器 `init_declaration` 和析构器 `deinit_declaration` 是独立节点类型。

### 类/结构体/协议提取

Swift 的 `class_declaration` 是统一节点，通过 `declaration_kind` 字段区分:
- `actor` -- Swift 并发 actor
- `class` -- 类
- `enum` -- 枚举
- `extension` -- 扩展
- `struct` -- 结构体

字段:
- `name`: `type_identifier` 等类型表达式
- `body`: `class_body` 或 `enum_class_body`
- `declaration_kind`: 具体声明类型字面量

`protocol_declaration` 是独立节点:
- `name`: `type_identifier`
- `body`: `protocol_body`
- 子节点含 `inheritance_specifier`, `type_parameters`, `type_constraints`

### 导入提取

`import_declaration` 节点较简单:
- 子节点包含 `identifier` (模块路径) 和 `modifiers`
- 没有结构化的字段区分 `import UIKit` 中的各部分

### 注释/文档提取

- `comment` -- 单行注释 (`//`)
- `multiline_comment` -- 多行注释 (`/* */`)
- 文档注释通过 regex 谓词区分:
  - `///` 开头: `@comment.documentation`
  - `/** ... */` 格式: `@comment.documentation`

### 特殊构造

- **Swift Concurrency**: `async`/`await` 关键字 (`@keyword.coroutine`), `actor` 通过 `class_declaration` 的 `declaration_kind` 区分
- **Regex**: `regex_literal` 有独立的 injection，注入 regex 语言进行高亮
- **宏**: `diagnostic`, `availability_condition`, `external_macro_definition` 等被标记为 `@function.macro`
- **泛型约束**: `type_constraints` (where 子句), `inheritance_constraint`, `equality_constraint`
- **Pattern Matching**: `enum_entry` 包含 `data_contents`(enum_type_parameters) 和 `raw_value`
- **属性包装器**: `attribute` 节点 (如 `@PropertyWrapper`)
- **Swift Package Manager**: `directive` 节点用于 `#if`/`#endif` 等编译指令
- **闭包**: `lambda_literal` 以 `in` 关键字分隔参数和体

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构

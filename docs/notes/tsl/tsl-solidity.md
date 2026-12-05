# Solidity Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Solidity
- **文件扩展名**: `.sol`
- **上游仓库**: https://github.com/JoranHonig/tree-sitter-solidity (推断自 author 字段)
- **TSLP 修订**: 1.2.13

## AST 节点类型 (node-types.json)

### 核心结构节点

| 节点类型 | 字段 | 说明 |
|---------|------|------|
| `source_file` | children: `constant_variable_declaration`, `contract_declaration`, `enum_declaration`, `error_declaration`, `event_definition`, `function_definition`, `import_directive`, `interface_declaration`, `library_declaration`, `pragma_directive`, `struct_declaration`, `user_defined_type_definition`, `using_directive` | 顶层文件节点 |
| `contract_declaration` | fields: `name`(identifier), `body`(contract_body); children: `inheritance_specifier`, `layout_specifier` | 合约声明 |
| `contract_body` | children: `constructor_definition`, `enum_declaration`, `error_declaration`, `event_definition`, `fallback_receive_definition`, `function_definition`, `modifier_definition`, `state_variable_declaration`, `struct_declaration`, `user_defined_type_definition`, `using_directive` | 合约体 |
| `interface_declaration` | fields: `name`(identifier), `body`(contract_body); children: `inheritance_specifier` | 接口声明 |
| `library_declaration` | fields: `name`(identifier), `body`(contract_body) | 库声明 |
| `struct_declaration` | fields: `name`(identifier), `body`(struct_body) | 结构体声明 |
| `struct_body` | children: `struct_member` | 结构体体 |
| `struct_member` | fields: `name`(identifier), `type`(type_name) | 结构体成员 |
| `enum_declaration` | fields: `name`(identifier), `body`(enum_body) | 枚举声明 |
| `enum_body` | children: `enum_value` | 枚举体 |
| `import_directive` | fields: `source`(string), `import_name`(identifier), `alias`(identifier) | 导入声明 |
| `pragma_directive` | children: `any_pragma_token`, `solidity_pragma_token` | pragma 指令 |
| `using_directive` | field: `source`(any_source_type/type_name); children: `type_alias`, `using_alias` | using 声明 |

### 表达式/语句节点

| 节点类型 | 字段 | 说明 |
|---------|------|------|
| `function_definition` | fields: `name`(identifier), `body`(function_body), `return_type`(return_type_definition); children: `modifier_invocation`, `override_specifier`, `parameter`, `state_mutability`, `virtual`, `visibility` | 函数定义 |
| `constructor_definition` | field `body`(function_body); children: `modifier_invocation`, `parameter` | 构造器定义 |
| `modifier_definition` | fields: `name`(identifier), `body`(function_body); children: `override_specifier`, `parameter`, `virtual` | modifier 定义 |
| `fallback_receive_definition` | field `body`(function_body); children: `modifier_invocation`, `override_specifier`, `parameter`, `state_mutability`, `virtual`, `visibility` | fallback/receive 函数 |
| `parameter` | fields: `type`(type_name), `name`(identifier), `location`(calldata/memory/storage) | 参数 |
| `return_parameter` | fields: `type`(type_name), `location`(calldata/memory/storage) | 返回参数 |
| `return_type_definition` | children: `parameter` | 返回类型定义 |
| `event_definition` | field `name`(identifier); children: `event_parameter` | 事件定义 |
| `event_parameter` | fields: `type`(type_name), `name`(identifier); children: "indexed" | 事件参数 |
| `emit_statement` | field `name`(expression); children: `call_argument` | emit 语句 |
| `error_declaration` | field `name`(identifier); children: `error_parameter` | 自定义错误声明 |
| `revert_statement` | field `error`(expression); children: `revert_arguments` | revert 语句 |
| `call_expression` | field `function`(expression); children: `call_argument` | 函数调用 |
| `call_struct_argument` | fields: `name`(identifier), `value`(expression) | 命名结构体参数 |
| `state_variable_declaration` | fields: `type`(type_name), `name`(identifier), `value`(expression), `visibility`, `location`(state_location); children: `immutable`, `override_specifier` | 状态变量声明 |
| `constant_variable_declaration` | fields: `name`(identifier), `type`(type_name), `value`(expression) | 常量声明 |
| `modifier_invocation` | children: `call_argument`, `identifier` | modifier 调用 |
| `block_statement` | children: `statement`, `unchecked` | 块语句 |
| `variable_declaration_statement` | field `value`(expression); children: `variable_declaration`, `variable_declaration_tuple` | 变量声明语句 |
| `expression` | children: `call_expression`, `member_expression`, `binary_expression`, `unary_expression`, `ternary_expression`, `type_cast_expression`, `new_expression`, `struct_expression` 等 | 表达式 (联合节点) |
| `member_expression` | fields: `object`(expression/identifier), `property`(identifier) | 成员访问 |

### 类型节点

| 节点类型 | 字段 | 说明 |
|---------|------|------|
| `type_name` | fields: `key_identifier`, `key_type`, `value_identifier`, `value_type`, `parameters`; children: `primitive_type`, `user_defined_type`, `type_name`, `expression`, `return_parameter`, `state_mutability`, `visibility` | 类型名 (包含 mapping) |
| `primitive_type` | 原始类型 (uint256, address, bool, bytes 等) |
| `user_defined_type` | children: `identifier` | 用户定义类型 |
| `state_mutability` | 状态可变性 (pure/view/payable) |
| `visibility` | 可见性 (public/private/internal/external) |
| `inheritance_specifier` | fields: `ancestor`(user_defined_type), `ancestor_arguments` | 继承说明符 |
| `override_specifier` | children: `user_defined_type` | override 说明符 |

### Yul/Assembly 节点

| 节点类型 | 说明 |
|---------|------|
| `assembly_statement` | 内联汇编语句 |
| `yul_block` | Yul 代码块 |
| `yul_function_definition` | Yul 函数定义 |
| `yul_function_call` | field `function`: `yul_identifier`/`yul_evm_builtin` |
| `yul_evm_builtin` | EVM 内置操作 |
| `yul_variable_declaration` | fields: `left`(yul_identifier), `right` |
| `yul_assignment` | Yul 赋值 |
| `yul_for_statement` | Yul for 循环 |
| `yul_switch_statement` | Yul switch |
| `yul_if_statement` | Yul if |
| `yul_identifier` | children: `identifier` |
| `yul_label` | children: `identifier` |

## SCM 查询模式

### highlights.scm

| S-expression 模式 | @capture 名称 | 匹配说明 |
|---|---|---|
| `(identifier)` | `@variable` | 普通标识符 |
| `(yul_identifier)` | `@variable` | Yul 标识符 |
| `(pragma_directive)` | `@tag` | pragma 指令整体 |
| `(solidity_version_comparison_operator _ @tag)` | `@tag` | 版本比较运算符 |
| `[(string) (hex_string_literal) (unicode_string_literal) (yul_string_literal)]` | `@string` | 字符串字面量 |
| `[(number_literal) (yul_decimal_number) (yul_hex_number)]` | `@number` | 数值 |
| `[(true) (false)]` | `@constant.builtin` | 布尔常量 |
| `(comment)` | `@comment` | 注释 |
| `(type_name)` | `@type` | 类型名 |
| `(primitive_type)` | `@type` | 原始类型 |
| `(user_defined_type (identifier) @type)` | `@type` | 用户定义类型中的标识符 |
| `(payable_conversion_expression "payable" @type)` | `@type` | payable 转换中的 payable 关键字 |
| `(type_name "(" @punctuation.bracket "=>" @punctuation.delimiter ")" @punctuation.bracket)` | 括号/分隔符 | mapping 类型中的分隔符 |
| `(struct_declaration name: (identifier) @type)` | `@type` | struct 名 |
| `(enum_declaration name: (identifier) @type)` | `@type` | enum 名 |
| `(contract_declaration name: (identifier) @type)` | `@type` | contract 名 |
| `(library_declaration name: (identifier) @type)` | `@type` | library 名 |
| `(interface_declaration name: (identifier) @type)` | `@type` | interface 名 |
| `(event_definition name: (identifier) @type)` | `@type` | event 名 |
| `(function_definition name: (identifier) @function)` | `@function` | 函数名 |
| `(modifier_definition name: (identifier) @function)` | `@function` | modifier 名 |
| `(yul_evm_builtin)` | `@function.builtin` | EVM 内置函数 |
| `(constructor_definition "constructor" @constructor)` | `@constructor` | constructor 关键字 |
| `(fallback_receive_definition "receive" @constructor)` | `@constructor` | receive 函数 |
| `(fallback_receive_definition "fallback" @constructor)` | `@constructor` | fallback 函数 |
| `(struct_member name: (identifier) @property)` | `@property` | struct 成员 |
| `(enum_value)` | `@constant` | 枚举值 |
| `(emit_statement . (_) @type)` | `@type` | emit 语句中的事件名识别为类型 |
| `(modifier_invocation (identifier) @function)` | `@function` | modifier 调用 |
| `(call_expression . (_(member_expression property: (_) @function.method)))` | `@function.method` | 成员函数调用 |
| `(call_expression . (expression(identifier)) @function)` | `@function` | 直接函数调用 |
| `(call_struct_argument name: (_) @field)` | `@field` | 结构体调用参数名 |
| `(event_parameter name: (identifier) @parameter)` | `@parameter` | 事件参数 |
| `(parameter name: (identifier) @variable.parameter)` | `@variable.parameter` | 函数参数 |
| `(yul_function_call function: (yul_identifier) @function)` | `@function` | Yul 函数调用 |
| `(yul_function_definition . (yul_identifier) @function (yul_identifier) @parameter)` | `@function` + `@parameter` | Yul 函数定义 (函数名 + 参数) |
| `(member_expression property: (identifier) @property)` | `@property` | 成员访问的属性名 |
| `(struct_expression type: ((expression(identifier)) @type .))` | `@type` | 结构体实例化的类型 |
| `(struct_field_assignment name: (identifier) @property)` | `@property` | 结构体字段赋值 |
| `(meta_type_expression "type" @keyword)` | `@keyword` | type(T) 中的 type 关键字 |
| `["layout" "pragma" "contract" "abstract" "interface" "library" "is" "struct" "enum" "event" "using" "assembly" "emit" "public" "internal" "private" "external" "pure" "view" "payable" "modifier" "memory" "storage" "calldata" "var" "constant" (virtual) (override_specifier) (yul_leave)]` | `@keyword` | 关键字 |
| `["for" "while" "do"]` | `@repeat` | 循环关键字 |
| `["break" "continue" "if" "else" "switch" "case" "default"]` | `@conditional` | 条件关键字 |
| `["try" "catch"]` | `@exception` | 异常处理关键字 |
| `["return" "returns"]` | `@keyword.return` | return 关键字 |
| `"function"` | `@keyword.function` | function 关键字 |
| `"import"` | `@include` | import 关键字 |
| `(import_directive "as" @include)` | `@include` | import as |
| `(import_directive "from" @include)` | `@include` | import from |
| `(event_parameter "indexed" @keyword)` | `@keyword` | indexed 关键字 |
| `["(" ")" "[" "]" "{" "}"]` | `@punctuation.bracket` | 括号 |
| `["." ","]` | `@punctuation.delimiter` | 分隔符 |
| `["&&" "\|\|" ">>" "<<" "&" "^" "\|" "+" "-" "*" "/" "%" "**" "<" "<=" "==" "!=" ">=" ">" "!" "~" "++" "--"]` | `@operator` | 运算符 |
| `["delete" "new"]` | `@keyword.operator` | delete/new 关键字运算符 |

### injections.scm

Solidity 语法未提供 injections.scm 文件。

### locals.scm

| S-expression 模式 | @capture 名称 | 说明 |
|---|---|---|
| `(function_definition)` | `@local.scope` | 函数定义为局部作用域 |
| `(block_statement)` | `@local.scope` | 块语句为局部作用域 |
| `(function_definition (parameter name: (_) @local.definition))` | `@local.definition` | 函数参数定义为局部定义 |
| `(assignment_expression left: (_) @local.definition)` | `@local.definition` | 赋值表达式的左侧为局部定义 |
| `(identifier)` | `@local.reference` | 所有标识符为局部引用 |

**locals.scm 提取要点**:
- 作用域边界: `function_definition` 和 `block_statement`
- 定义: 函数参数名, 赋值表达式左侧
- 引用: 所有 `identifier` 节点
- 局部变量解析需结合作用域和定义/引用链

### tags.scm

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(contract_declaration (_ (function_definition name: (identifier) @name)) @definition.method)` | `@definition.method` | 合约体内的函数定义为方法 tag |
| `(source_file (function_definition name: (identifier) @name))` | `@definition.function` | 顶层函数定义 tag |
| `(contract_declaration name: (identifier) @name)` | `@definition.class` | 合约定义 tag |
| `(interface_declaration name: (identifier) @name)` | `@definition.interface` | 接口定义 tag |
| `(library_declaration name: (identifier) @name)` | `@definition.interface` | 库定义 tag (映射为 interface) |
| `(struct_declaration name: (identifier) @name)` | `@definition.class` | 结构体定义 tag (映射为 class) |
| `(enum_declaration name: (identifier) @name)` | `@definition.class` | 枚举定义 tag (映射为 class) |
| `(event_definition name: (identifier) @name)` | `@definition.class` | 事件定义 tag (映射为 class) |
| `(call_expression (expression (identifier)) @name)` | `@reference.call` | 直接函数调用引用 |
| `(call_expression (expression (member_expression property: (_) @name)))` | `@reference.call` | 成员函数调用引用 |
| `(emit_statement name: (_) @name)` | `@reference.class` | emit 语句中的事件名引用 |
| `(inheritance_specifier ancestor: (user_defined_type (_) @name .))` | `@reference.class` | 继承说明符中的父合约引用 |
| `(import_directive import_name: (_) @name)` | `@reference.unknown` | 导入引用 |

**代码导航提取要点**:
- `contract_declaration` 被识别为 `definition.class`
- `interface_declaration` 和 `library_declaration` 被识别为 `definition.interface`
- `struct_declaration`、`enum_declaration`、`event_definition` 也被识别为 `definition.class`
- 合约体内的 `function_definition` 被识别为 `definition.method`
- 顶层的 `function_definition` 被识别为 `definition.function`
- 函数调用通过 `call_expression` 识别为 `reference.call`
- 继承关系通过 `inheritance_specifier` 识别为 `reference.class`
- emit 语句中的事件引用识别为 `reference.class`

## 结构化提取要点

### 函数/方法提取

Solidity 函数通过 `function_definition` 表示:
- **field `name`**: `identifier` -- 函数名
- **field `body`**: `function_body` -- 函数体
- **field `return_type`**: `return_type_definition` -- 返回类型
- **children**: `parameter`, `modifier_invocation`, `state_mutability`, `visibility`, `virtual`, `override_specifier`

特殊函数:
- `constructor_definition` -- 构造器
- `fallback_receive_definition` -- fallback/receive 函数
- `modifier_definition` -- modifier 定义 (field `name`, `body`)

### 类/结构体/协议提取

- **`contract_declaration`**: field `name`(identifier), field `body`(contract_body); 可含 `inheritance_specifier`, `layout_specifier`
- **`interface_declaration`**: 同 contract_declaration 结构，但无函数体
- **`library_declaration`**: field `name`(identifier), field `body`(contract_body)
- **`struct_declaration`**: field `name`(identifier), field `body`(struct_body); `struct_member` 含 `name`, `type`
- **`enum_declaration`**: field `name`(identifier), field `body`(enum_body); `enum_value` 子节点

### 导入提取

`import_directive` 节点:
- **field `source`**: `string` -- 导入路径
- **field `import_name`**: `identifier` -- 导入的符号名
- **field `alias`**: `identifier` -- 别名

支持多种导入形式:
- `import "path";`
- `import {Symbol} from "path";`
- `import {Symbol as Alias} from "path";`
- `import * as Alias from "path";`

### 注释/文档提取

Solidity 仅有一个 `comment` 节点类型:
- 作为 extra node 可出现在任意位置
- 无专门的文档注释子类型（与 Swift/Dart 不同）
- highlights.scm 中统一标记为 `@comment`

### 特殊构造

- **State Mutability**: `state_mutability` 节点 (pure/view/payable) -- 函数修饰符
- **Visibility**: `visibility` 节点 (public/private/internal/external)
- **Modifiers**: `modifier_definition` 和 `modifier_invocation` -- 函数修饰器
- **Events**: `event_definition` + `event_parameter` (含 "indexed") + `emit_statement`
- **Custom Errors**: `error_declaration` + `error_parameter` + `revert_statement`
- **Data Location**: `parameter` 和 `variable_declaration` 的 `location` field (storage/memory/calldata)
- **State Variables**: `state_variable_declaration` fields: `type`, `name`, `value`, `visibility`, `location`; children: `immutable`
- **Constant Variables**: `constant_variable_declaration` fields: `name`, `type`, `value`
- **Inheritance**: `inheritance_specifier` field `ancestor`(user_defined_type), `ancestor_arguments`
- **Override**: `override_specifier` children: `user_defined_type`
- **Layout Specifier**: `layout_specifier` -- Solidity 存储 layout 指定
- **User Defined Types**: `user_defined_type_definition` field `name`, children: `primitive_type`
- **Using Directive**: `using_directive` field `source`, children: `type_alias`, `using_alias`
- **Unchecked Block**: `unchecked` 节点 -- Solidity 0.8+ 的 unchecked 算术块
- **Yul/Assembly**: 完整的 Yul 语言子树: `assembly_statement` -> `yul_block` -> `yul_function_definition`, `yul_function_call`, `yul_evm_builtin`, `yul_variable_declaration` 等
- **Mapping Type**: `type_name` 的 `key_type`/`value_type` fields 表示 `mapping(KeyType => ValueType)`
- **Number Units**: `number_unit` 节点 (wei/gwei/ether/seconds/minutes/hours/days/weeks)
- **Ternary Expression**: `ternary_expression` -- 三元表达式
- **Tuple**: `tuple_expression`, `variable_declaration_tuple`

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构

# Lua Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Lua
- **文件扩展名**: `.lua`
- **上游仓库**: https://github.com/tree-sitter-grammars/tree-sitter-lua
- **TSLP 修订**: v0.3.1-dev.0

## AST 节点类型 (node-types.json)

### 核心结构节点

| 节点类型 | 说明 | 字段 / 子节点 |
|---|---|---|
| `chunk` | 根节点 (root) | children: `hash_bang_line`, `return_statement`, `statement` |
| `block` | 语句块 | children: `return_statement`, `statement` |
| `comment` | 注释 | fields: `content` (comment_content), `start` (-- / [[), `end` (]]) |
| `hash_bang_line` | Shebang 行 | -- |

### 控制流节点

| 节点类型 | 说明 | 字段 |
|---|---|---|
| `if_statement` | if 语句 | fields: `condition`, `consequence` (block), `alternative` (else_statement / elseif_statement) |
| `elseif_statement` | elseif 分支 | fields: `condition`, `consequence` (block) |
| `else_statement` | else 分支 | fields: `body` (block) |
| `while_statement` | while 循环 | fields: `condition`, `body` |
| `repeat_statement` | repeat-until 循环 | fields: `condition`, `body` |
| `for_statement` | for 循环 | fields: `clause` (for_generic_clause / for_numeric_clause), `body` |
| `for_numeric_clause` | 数值 for 子句 | fields: `name` (identifier), `start`, `end`, `step` |
| `for_generic_clause` | 泛型 for 子句 | children: `variable_list`, `expression_list` |
| `do_statement` | do 块 | fields: `body` |

### 函数相关节点

| 节点类型 | 说明 | 字段 |
|---|---|---|
| `function_declaration` | 函数声明 | fields: `name` (identifier / dot_index_expression / method_index_expression), `parameters`, `body` |
| `function_definition` | 匿名函数定义 | fields: `parameters`, `body` |
| `parameters` | 参数列表 | fields: `name` (identifier), children: `vararg_expression` |

### 表达式/语句节点

| 节点类型 | 说明 | 字段 |
|---|---|---|
| `assignment_statement` | 赋值语句 | children: `variable_list`, `expression_list` |
| `variable_declaration` | local 声明 | children: `assignment_statement` / `variable_list` |
| `function_call` | 函数调用 | fields: `name`, `arguments` |
| `binary_expression` | 二元表达式 | fields: `left`, `right` |
| `unary_expression` | 一元表达式 | fields: `operand` |
| `table_constructor` | 表构造器 `{}` | children: `field` |
| `field` | 表字段 | fields: `name` (identifier / expression), `value` |
| `dot_index_expression` | 点索引 `a.b` | fields: `table`, `field` (identifier) |
| `bracket_index_expression` | 方括号索引 `a[b]` | fields: `table`, `field` |
| `method_index_expression` | 冒号索引 `a:b` | fields: `table`, `method` (identifier) |
| `variable_list` | 变量列表 | fields: `name` (variable), `attribute` |
| `expression_list` | 表达式列表 | fields: `value` (expression) |
| `string` | 字符串 | fields: `content`, `start`, `end` |
| `return_statement` | return 语句 | children: `expression_list` |

### 抽象类型 (supertypes)

| 抽象类型 | 子类型 |
|---|---|
| `declaration` | `function_declaration`, `variable_declaration` |
| `expression` | `binary_expression`, `false`, `function_call`, `function_definition`, `nil`, `number`, `parenthesized_expression`, `string`, `table_constructor`, `true`, `unary_expression`, `vararg_expression`, `variable` |
| `statement` | `assignment_statement`, `break_statement`, `declaration`, `do_statement`, `empty_statement`, `for_statement`, `function_call`, `goto_statement`, `if_statement`, `label_statement`, `repeat_statement`, `while_statement` |
| `variable` | `bracket_index_expression`, `dot_index_expression`, `identifier` |

## SCM 查询模式

### highlights.scm

| 模式 | @capture | 说明 |
|---|---|---|
| `"return"` | `@keyword.return` | return 关键字 |
| `["goto" "in" "local"]` | `@keyword` | goto/in/local 关键字 |
| `(label_statement)` | `@label` | 标签语句 `::name::` |
| `(break_statement)` | `@keyword` | break 关键字 |
| `(do_statement ["do" "end"])` | `@keyword` | do/end 关键字 |
| `(while_statement ["while" "do" "end"])` | `@repeat` | while 循环关键字 |
| `(repeat_statement ["repeat" "until"])` | `@repeat` | repeat/until 关键字 |
| `(if_statement ["if" "elseif" "else" "then" "end"])` | `@conditional` | if 条件关键字 |
| `(elseif_statement ["elseif" "then" "end"])` | `@conditional` | elseif 条件关键字 |
| `(else_statement ["else" "end"])` | `@conditional` | else 条件关键字 |
| `(for_statement ["for" "do" "end"])` | `@repeat` | for 循环关键字 |
| `(function_declaration ["function" "end"])` | `@keyword.function` | 函数声明关键字 |
| `(function_definition ["function" "end"])` | `@keyword.function` | 匿名函数关键字 |
| `["and" "not" "or"]` | `@keyword.operator` | 逻辑运算关键字 |
| `[+ - * / % ^ # == ~= <= >= < > = & ~ \| << >> // ..]` | `@operator` | 运算符 |
| `[; : , .]` | `@punctuation.delimiter` | 分隔符 |
| `[( ) [ ] { }]` | `@punctuation.bracket` | 括号 |
| `(identifier)` | `@variable` | 变量标识符 |
| `((identifier) (#eq? "self"))` | `@variable.builtin` | self 内置变量 |
| `(variable_list (attribute "<" (identifier) @attribute ">"))` | `@attribute` | 属性 `<const>` |
| `((identifier) (#match? "^[A-Z][A-Z_0-9]*$"))` | `@constant` | 全大写常量 |
| `(vararg_expression)` | `@constant` | 可变参数 `...` |
| `(nil)` | `@constant.builtin` | nil |
| `[(false) (true)]` | `@boolean` | 布尔值 |
| `(field name: (identifier))` | `@field` | 表字段名 |
| `(dot_index_expression field: (identifier))` | `@field` | 点索引字段名 |
| `(table_constructor ["{", "}"])` | `@constructor` | 表构造器括号 |
| `(parameters (identifier))` | `@parameter` | 函数参数 |
| `(function_declaration name: [(identifier) / (dot_index_expression field:)])` | `@function` | 函数声明名 |
| `(function_declaration name: (method_index_expression method:))` | `@method` | 方法声明名 |
| `(assignment_statement (variable_list . name:) (expression_list . value: (function_definition)))` | `@function` | 赋值函数名 |
| `(table_constructor (field name: (identifier) value: (function_definition)))` | `@function` | 表中函数 |
| `(function_call name: [(identifier) / (dot_index_expression field:) / (method_index_expression method:)])` | `@function.call` / `@method.call` | 函数/方法调用 |
| `(function_call (identifier) (#any-of? builtin-list))` | `@function.builtin` | Lua 5.1 内置函数 |
| `(comment)` | `@comment` | 注释 |
| `(hash_bang_line)` | `@preproc` | Shebang |
| `(number)` | `@number` | 数字 |
| `(string)` | `@string` | 字符串 |
| `(escape_sequence)` | `@string.escape` | 转义序列 |

内置函数列表: assert, collectgarbage, dofile, error, getfenv, getmetatable, ipairs, load, loadfile, loadstring, module, next, pairs, pcall, print, rawequal, rawget, rawset, require, select, setfenv, setmetatable, tonumber, tostring, type, unpack, xpcall

### injections.scm

| 模式 | @capture | 说明 |
|---|---|---|
| `(function_call name: (identifier) @_cdef_identifier arguments: (arguments (string content: _ @injection.content))) (#eq? @_cdef_identifier "cdef") (#set! injection.language "c")` | `@injection.content` | 当调用 `cdef` 函数时,将字符串参数内容注入为 C 语言 |

### locals.scm

| 模式 | @capture | 说明 |
|---|---|---|
| `[(chunk) (do_statement) (while_statement) (repeat_statement) (if_statement) (for_statement) (function_declaration) (function_definition)]` | `@local.scope` | 作用域范围节点 |
| `(assignment_statement (variable_list (identifier)))` | `@local.definition` | 赋值定义 |
| `(function_declaration name: (identifier))` | `@local.definition` | 函数名定义 |
| `(for_generic_clause (variable_list (identifier)))` | `@local.definition` | 泛型 for 变量定义 |
| `(for_numeric_clause name: (identifier))` | `@local.definition` | 数值 for 变量定义 |
| `(parameters (identifier))` | `@local.definition` | 参数定义 |
| `(identifier)` | `@local.reference` | 变量引用 |

### tags.scm

| 模式 | @capture | 说明 |
|---|---|---|
| `(function_declaration name: [(identifier) / (dot_index_expression field:)] @name)` | `@definition.function` | 函数定义标签 |
| `(function_declaration name: (method_index_expression method: @name))` | `@definition.method` | 方法定义标签 |
| `(assignment_statement (variable_list . name:) (expression_list . value: (function_definition)))` | `@definition.function` | 赋值函数定义标签 |
| `(table_constructor (field name: @name value: (function_definition)))` | `@definition.function` | 表函数定义标签 |
| `(function_call name: [(identifier) / (dot_index_expression field:) / (method_index_expression method:)] @name)` | `@reference.call` | 函数/方法调用引用标签 |

## 结构化提取要点

### 函数/方法提取

- **命名函数声明**: `function_declaration` 节点, `name` 字段含函数名(identifier / dot_index_expression / method_index_expression)
- **匿名函数**: `function_definition` 节点, 通常出现在赋值语句右侧或表字段值中
- **方法声明**: `method_index_expression` 的 `method` 字段
- **函数调用**: `function_call` 节点, `name` 字段标识被调用函数, `arguments` 字段含参数

### 表/数据结构提取

- **表构造器**: `table_constructor` 节点, 包含 `field` 子节点
- **表字段**: `field` 节点, `name` 字段 (identifier / expression), `value` 字段
- **索引访问**: `dot_index_expression` (点索引), `bracket_index_expression` (方括号索引)

### 导入提取

- Lua 没有显式 import 语句, 使用 `require` 函数调用实现模块导入
- 可通过匹配 `(function_call name: (identifier) (#eq? "require"))` 提取

### 注释提取

- 单行注释: `comment` 节点, `start` 为 `--`
- 多行注释: `comment` 节点, `start` 为 `[[`, `end` 为 `]]`

### 特殊构造

- **变量属性 (Lua 5.4)**: `attribute` 节点, 如 `<const>`, `<close>`
- **可变参数**: `vararg_expression` 节点
- **标签/goto**: `label_statement`, `goto_statement` 节点
- **Shebang**: `hash_bang_line` 节点

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构

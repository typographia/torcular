# Julia Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Julia
- **文件扩展名**: `.jl`
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-julia

## AST 节点类型 (node-types.json)

共 89 个命名节点（named nodes），按类别分组如下。

### 抽象类型层（Abstract Supertypes）

| 节点类型 | 说明 |
|---|---|
| `_definition` | 抽象超类型，包含所有定义类节点 |
| `_expression` | 抽象超类型，包含所有表达式节点 |
| `_statement` | 抽象超类型，包含所有语句节点 |

### 定义与声明（Definitions）

| 节点类型 | 子节点 / 字段 | 说明 |
|---|---|---|
| `function_definition` | `signature`, `block` | 函数定义，如 `function f(x) ... end` |
| `macro_definition` | `signature`, `block` | 宏定义，如 `macro name(ex) ... end` |
| `module_definition` | `name`: identifier/interpolation_expression, `block` | 模块定义，支持 `module` / `baremodule` |
| `abstract_definition` | `type_head` | 抽象类型定义，如 `abstract type AbstractT end` |
| `struct_definition` | `type_head`, `block` | 结构体定义（含 mutable struct） |
| `primitive_definition` | `type_head`, `integer_literal` | 原始类型定义，如 `primitive type Bool 8 end` |
| `const_statement` | expression / assignment / open_tuple | 常量声明 |
| `type_head` | 任意表达式 | 类型头部，用于 struct/abstract/primitive 定义 |

### 语句（Statements）

| 节点类型 | 子节点 / 字段 | 说明 |
|---|---|---|
| `if_statement` | `condition`: expression, `alternative`: else_clause/elseif_clause, `block` | 条件语句 |
| `elseif_clause` | `condition`: expression, `block` | elseif 分支 |
| `else_clause` | `block` | else 分支 |
| `for_statement` | `for_binding`, `block` | for 循环 |
| `while_statement` | `condition`: expression, `block` | while 循环 |
| `try_statement` | `block`, `catch_clause`, `else_clause`, `finally_clause` | 异常处理 |
| `catch_clause` | identifier, `block` | catch 子句 |
| `finally_clause` | `block` | finally 子句 |
| `let_statement` | assignment, expression, `block` | let 绑定语句 |
| `return_statement` | expression / assignment / open_tuple | 返回语句 |
| `break_statement` | (无子节点) | 循环中断 |
| `continue_statement` | (无子节点) | 继续下一次迭代 |
| `compound_statement` | `block` | begin ... end 复合语句 |
| `quote_statement` | `block` | quote ... end 引用语句 |
| `global_statement` | expression / assignment / open_tuple | 全局变量声明 |
| `local_statement` | expression / assignment / open_tuple | 局部变量声明 |
| `export_statement` | identifier, interpolation_expression, macro_identifier, operator | 导出符号 |
| `public_statement` | identifier, interpolation_expression, macro_identifier, operator | 公开符号声明 (Julia 1.11+) |
| `import_statement` | identifier, import_path, import_alias, selected_import, macro_identifier, operator, interpolation_expression | 导入模块 |
| `using_statement` | identifier, import_path, import_alias, selected_import, macro_identifier, operator, interpolation_expression | using 导入 |

### 表达式（Expressions）

| 节点类型 | 子节点 / 字段 | 说明 |
|---|---|---|
| `call_expression` | 可调用对象, `argument_list`, `do_clause` | 函数调用 |
| `broadcast_call_expression` | 可调用对象, `argument_list`, `do_clause` | 广播调用（点语法 `f.(x)`） |
| `do_clause` | expression, assignment, `block` | do 块语法，如 `map(arr) do x ... end` |
| `comprehension_expression` | expression, assignment, `for_clause`, `if_clause` | 推导式，如 `[x^2 for x in 1:10]` |
| `adjoint_expression` | 任意表达式 | 共轭转置运算符 `'` |
| `binary_expression` | 多个 `_expression` | 二元运算表达式 |
| `unary_expression` | 多个 `_expression` | 一元运算表达式 |
| `ternary_expression` | 多个 `_expression` / assignment | 三元条件表达式 `a ? b : c` |
| `arrow_function_expression` | `argument_list`, `_expression`, assignment | 箭头函数 `args -> body` |
| `where_expression` | 多个 `_expression` | where 子句，如 `Vector{T} where T` |
| `range_expression` | 多个 `_expression` | 范围表达式 `a:b` |
| `curly_expression` | `_expression`, assignment | 大括号类型参数 `Type{Int}` |
| `field_expression` | `value`: expression, member: identifier/macro_identifier | 字段访问 `a.b` |
| `index_expression` | 被索引对象, 索引表达式 | 索引访问 `a[i]` |
| `splat_expression` | `_expression` | 展开运算符 `xs...` |
| `interpolation_expression` | identifier, literal, collection 表达式 | 字符串插值 `$x` |
| `juxtaposition_expression` | 多个表达式 | 数值字面量乘法 `2x` |
| `parenthesized_expression` | `_expression`, assignment, `generator` | 括号表达式 |
| `typed_expression` | 多个 `_expression` | 类型标注 `x::T` |
| `unary_typed_expression` | 任意表达式 | 一元类型标注 `::T` |
| `parametrized_type_expression` | 任意表达式 | 参数化类型 `Vector{Int}` |
| `compound_assignment_expression` | 多个 `_expression` | 复合赋值 `x += 1` |
| `macrocall_expression` | `macro_identifier`, `argument_list`/`macro_argument_list`, `do_clause`, `curly_expression`, `comprehension_expression`, `matrix_expression`, `vector_expression` | 宏调用 `@macro args` |
| `matrix_expression` | `matrix_row` | 矩阵字面量 `[1 2; 3 4]` |
| `vector_expression` | `_expression`, assignment | 向量字面量 `[1, 2, 3]` |
| `tuple_expression` | `_expression`, assignment, `generator` | 元组 `(1, 2, 3)` |

### 辅助与字面量节点（Helpers & Literals）

| 节点类型 | 说明 |
|---|---|
| `argument_list` | 参数列表 |
| `assignment` | 赋值表达式 |
| `open_tuple` | 开放元组（逗号分隔，无括号） |
| `block` | 语句块 |
| `signature` | 函数/宏签名（含 `call_expression`, `argument_list`, `identifier`, `typed_expression`, `where_expression`） |
| `for_binding` | for 循环绑定变量 |
| `for_clause` | 推导式中的 for 子句 |
| `if_clause` | 推导式中的 if 过滤子句 |
| `generator` | 生成器表达式 |
| `import_path` | 导入路径（点分隔标识符） |
| `import_alias` | 导入别名 `import A as B` |
| `selected_import` | 选择性导入 `using A: x, y` |
| `macro_identifier` | 宏名称 `@name` |
| `macro_argument_list` | 宏参数列表 |
| `matrix_row` | 矩阵行 |
| `identifier` | 标识符 |
| `operator` | 运算符 |
| `boolean_literal` | 布尔字面量 `true` / `false` |
| `integer_literal` | 整数字面量 |
| `float_literal` | 浮点数字面量 |
| `character_literal` | 字符字面量 |
| `string_literal` | 字符串字面量（含 `content`, `escape_sequence`, `string_interpolation`） |
| `command_literal` | 反引号命令字面量 `` `cmd` `` |
| `prefixed_string_literal` | 带前缀字符串 `r"regex"`, `raw"..."` （含 `prefix`, `suffix`, `content`, `escape_sequence`） |
| `prefixed_command_literal` | 带前缀命令字面量 |
| `quote_expression` | 符号引用 `:x` |
| `content` | 字符串内容 |
| `escape_sequence` | 转义序列 |
| `string_interpolation` | 字符串插值片段 |
| `source_file` | 根节点（含 `_expression`, `assignment`, `open_tuple`） |
| `line_comment` | 行注释 `# ...`（extra 节点） |
| `block_comment` | 块注释 `#= ... =#`（extra 节点） |

## SCM 查询模式

### highlights.scm

共 375 行，涵盖语法高亮的完整定义。

#### 标识符与变量

| S-expression | @capture | 中文解释 |
|---|---|---|
| `(identifier)` | `@variable` | 通用变量标识符 |
| `(field_expression (identifier) @variable.member .)` | `@variable.member` | 字段访问的成员名（如 `obj.field` 中的 `field`） |
| `((identifier) @variable.builtin (#any-of? @variable.builtin "begin" "end") (#has-ancestor? @variable.builtin index_expression))` | `@variable.builtin` | 索引表达式中的内建变量 `begin`/`end`（表示数组首尾） |

#### 符号（Symbols）

| S-expression | @capture | 中文解释 |
|---|---|---|
| `(quote_expression ":" @string.special.symbol [(identifier) (operator)] @string.special.symbol)` | `@string.special.symbol` | 符号字面量，如 `:name` 或 `:+` |

#### 函数调用

| S-expression | @capture | 中文解释 |
|---|---|---|
| `(call_expression (identifier) @function.call)` | `@function.call` | 普通函数调用中的函数名 |
| `(call_expression (field_expression (identifier) @function.call .))` | `@function.call` | 模块方法调用（如 `Mod.func()` 中的 `func`） |
| `(broadcast_call_expression (identifier) @function.call)` | `@function.call` | 广播函数调用（如 `f.(x)` 中的 `f`） |
| `(broadcast_call_expression (field_expression (identifier) @function.call .))` | `@function.call` | 广播模块方法调用 |
| `(binary_expression (_) (operator) @_pipe (identifier) @function.call (#any-of? @_pipe "\|>" ".\|>"))` | `@function.call` | 管道运算符右侧的函数名 |

#### 宏

| S-expression | @capture | 中文解释 |
|---|---|---|
| `(macro_identifier "@" @function.macro (identifier) @function.macro)` | `@function.macro` | 宏名称，如 `@show` |
| `(macro_definition (signature (call_expression . (identifier) @function.macro)))` | `@function.macro` | 宏定义中的宏名称 |

#### 内建函数

| S-expression | @capture | 中文解释 |
|---|---|---|
| `((identifier) @function.builtin (#any-of? @function.builtin "applicable" "fieldtype" ...))` | `@function.builtin` | Julia Core 内建函数，包括 `applicable`, `fieldtype`, `getfield`, `getglobal`, `invoke`, `isa`, `isdefined`, `throw`, `tuple`, `typeof` 等 |

#### 类型

| S-expression | @capture | 中文解释 |
|---|---|---|
| `(type_head (_) @type.definition)` | `@type.definition` | 类型定义头部 |
| `(parametrized_type_expression [(identifier) @type (field_expression (identifier) @type .)] (curly_expression (_) @type))` | `@type` | 参数化类型中的类型名和类型参数 |
| `(typed_expression (identifier) @type .)` | `@type` | 类型标注中的类型名 |
| `(unary_typed_expression (identifier) @type .)` | `@type` | 一元类型标注中的类型名 |
| `(where_expression [(curly_expression (_) @type) (_) @type] .)` | `@type` | where 子句中的类型 |
| `(unary_expression (operator) @operator (_) @type (#any-of? @operator "<:" ">:"))` | `@type` | 子类型判断运算符上下文中的类型 |
| `(binary_expression (_) @type (operator) @operator (_) @type (#any-of? @operator "<:" ">:"))` | `@type` | 二元子类型判断中的类型 |

#### 内建类型

| S-expression | @capture | 中文解释 |
|---|---|---|
| `((identifier) @type.builtin (#any-of? @type.builtin "AbstractArray" ...))` | `@type.builtin` | Julia Core 内建类型，涵盖 `Any`, `Bool`, `Int`, `Float64`, `String`, `Array`, `Dict`, `Tuple`, `Nothing`, `Union`, `Type` 等约 80 个类型 |

#### 关键字

| S-expression | @capture | 中文解释 |
|---|---|---|
| `["global" "local"]` | `@keyword` | 作用域关键字 |
| `(compound_statement ["begin" "end"] @keyword)` | `@keyword` | begin/end 复合语句关键字 |
| `(quote_statement ["quote" "end"] @keyword)` | `@keyword` | quote 语句关键字 |
| `(let_statement ["let" "end"] @keyword)` | `@keyword` | let 语句关键字 |
| `(if_statement ["if" "end"] @keyword.conditional)` | `@keyword.conditional` | 条件语句关键字 |
| `(elseif_clause "elseif" @keyword.conditional)` | `@keyword.conditional` | elseif 关键字 |
| `(else_clause "else" @keyword.conditional)` | `@keyword.conditional` | else 关键字 |
| `(ternary_expression ["?" ":"] @keyword.conditional.ternary)` | `@keyword.conditional.ternary` | 三元运算符 |
| `(try_statement ["try" "end"] @keyword.exception)` | `@keyword.exception` | 异常处理关键字 |
| `(catch_clause "catch" @keyword.exception)` | `@keyword.exception` | catch 关键字 |
| `(finally_clause "finally" @keyword.exception)` | `@keyword.exception` | finally 关键字 |
| `(for_statement ["for" "end"] @keyword.repeat)` | `@keyword.repeat` | for 循环关键字 |
| `(for_binding "outer" @keyword.repeat)` | `@keyword.repeat` | outer 关键字（嵌套循环） |
| `(for_clause "for" @keyword.repeat)` | `@keyword.repeat` | 推导式中 for 关键字 |
| `(if_clause "if" @keyword.conditional)` | `@keyword.conditional` | 推导式中 if 关键字 |
| `(while_statement ["while" "end"] @keyword.repeat)` | `@keyword.repeat` | while 循环关键字 |
| `[(break_statement) (continue_statement)]` | `@keyword.repeat` | break/continue 语句 |
| `["const" "mutable"]` | `@keyword.modifier` | 修饰符关键字 |
| `(function_definition ["function" "end"] @keyword.function)` | `@keyword.function` | 函数定义关键字 |
| `(do_clause ["do" "end"] @keyword.function)` | `@keyword.function` | do 块关键字 |
| `(macro_definition ["macro" "end"] @keyword)` | `@keyword` | 宏定义关键字 |
| `(return_statement "return" @keyword.return)` | `@keyword.return` | 返回关键字 |
| `(module_definition ["module" "baremodule" "end"] @keyword.import)` | `@keyword.import` | 模块定义关键字 |
| `(export_statement "export" @keyword.import)` | `@keyword.import` | 导出关键字 |
| `(public_statement "public" @keyword.import)` | `@keyword.import` | public 关键字 |
| `(import_statement "import" @keyword.import)` | `@keyword.import` | import 关键字 |
| `(using_statement "using" @keyword.import)` | `@keyword.import` | using 关键字 |
| `(import_alias "as" @keyword.import)` | `@keyword.import` | 导入别名 as 关键字 |
| `(selected_import ":" @punctuation.delimiter)` | `@punctuation.delimiter` | 选择性导入的冒号分隔符 |
| `(struct_definition ["mutable" "struct" "end"] @keyword.type)` | `@keyword.type` | 结构体关键字 |
| `(abstract_definition ["abstract" "type" "end"] @keyword.type)` | `@keyword.type` | 抽象类型关键字 |
| `(primitive_definition ["primitive" "type" "end"] @keyword.type)` | `@keyword.type` | 原始类型关键字 |

#### 运算符与标点

| S-expression | @capture | 中文解释 |
|---|---|---|
| `(operator)` | `@operator` | 通用运算符 |
| `(adjoint_expression "'" @operator)` | `@operator` | 共轭转置运算符 `'` |
| `(range_expression ":" @operator)` | `@operator` | 范围运算符 |
| `(arrow_function_expression "->" @operator)` | `@operator` | 箭头运算符 |
| `["." "..."]` | `@punctuation.special` | 点号和展开运算符 |
| `["," ";" "::"]` | `@punctuation.delimiter` | 分隔符（类型标注 `::` 默认作为分隔符） |
| `(typed_expression "::" @operator)` | `@operator` | 类型上下文中 `::` 作为运算符 |
| `(unary_typed_expression "::" @operator)` | `@operator` | 一元类型标注中 `::` 作为运算符 |
| `["(" ")" "[" "]" "{" "}"]` | `@punctuation.bracket` | 括号 |

#### 字符串插值

| S-expression | @capture | 中文解释 |
|---|---|---|
| `(string_interpolation . "$" @punctuation.special)` | `@punctuation.special` | 字符串中的 `$` 插值标记 |
| `(interpolation_expression . "$" @punctuation.special)` | `@punctuation.special` | 表达式插值 `$` 标记 |

#### 关键字运算符

| S-expression | @capture | 中文解释 |
|---|---|---|
| `((operator) @keyword.operator (#any-of? @keyword.operator "in" "isa"))` | `@keyword.operator` | 关键字形式的运算符 `in`, `isa` |
| `(where_expression "where" @keyword.operator)` | `@keyword.operator` | where 关键字运算符 |

#### 内建常量

| S-expression | @capture | 中文解释 |
|---|---|---|
| `((identifier) @constant.builtin (#any-of? @constant.builtin "nothing" "missing"))` | `@constant.builtin` | 内建常量 `nothing`, `missing` |

#### 字面量

| S-expression | @capture | 中文解释 |
|---|---|---|
| `(boolean_literal)` | `@boolean` | 布尔字面量 |
| `(integer_literal)` | `@number` | 整数字面量 |
| `(float_literal)` | `@number.float` | 浮点数字面量 |
| `((identifier) @number.float (#any-of? @number.float "NaN" "NaN16" "NaN32" "Inf" "Inf16" "Inf32"))` | `@number.float` | 特殊浮点值 `NaN`, `Inf` 等 |
| `(character_literal)` | `@character` | 字符字面量 |
| `(escape_sequence)` | `@string.escape` | 转义序列 |
| `(string_literal)` | `@string` | 普通字符串 |
| `(prefixed_string_literal prefix: (identifier) @function.macro)` | `@string` | 带前缀字符串，前缀标注为宏 |
| `(command_literal)` | `@string.special` | 反引号命令字符串 |
| `(prefixed_command_literal prefix: (identifier) @function.macro)` | `@string.special` | 带前缀命令字符串 |

#### 文档字符串

| S-expression | @capture | 中文解释 |
|---|---|---|
| `((string_literal) @string.documentation . [(abstract_definition) (assignment) (const_statement) (function_definition) (macro_definition) (module_definition) (struct_definition)])` | `@string.documentation` | 紧邻定义之前的字符串（文档字符串） |
| `(source_file (string_literal) @string.documentation . [(identifier) (call_expression)])` | `@string.documentation` | 文件顶部的字符串 |

#### 注释

| S-expression | @capture | 中文解释 |
|---|---|---|
| `[(line_comment) (block_comment)]` | `@comment` | 行注释 `#` 和块注释 `#= =#` |

### injections.scm

定义语言注入规则，支持在 Julia 源码中嵌入其他语言。

| S-expression | @capture | 注入语言 | 中文解释 |
|---|---|---|---|
| `((string_literal (content) @injection.content) . [(module_definition) (abstract_definition) (struct_definition) (function_definition) (macro_definition) (assignment) (const_statement) (call_expression) (identifier)] (#set! injection.language "markdown"))` | `@injection.content` | markdown | 文档字符串（紧邻定义之前的字符串内容）注入 Markdown |
| `([(line_comment) (block_comment)] @injection.content (#set! injection.language "comment"))` | `@injection.content` | comment | 行注释和块注释注入 comment 语言 |
| `(prefixed_string_literal prefix: (identifier) @_prefix (content) @injection.content (#eq? @_prefix "r") (#set! injection.language "regex"))` | `@injection.content` | regex | `r"..."` 前缀字符串注入正则表达式 |
| `(prefixed_string_literal prefix: (identifier) @_prefix (content) @injection.content (#eq? @_prefix "md") (#set! injection.language "markdown"))` | `@injection.content` | markdown | `md"..."` 前缀字符串注入 Markdown |
| `(command_literal (content) @injection.content (#set! injection.language "bash"))` | `@injection.content` | bash | 反引号命令 `` `cmd` `` 注入 Bash |

### locals.scm

定义局部作用域与定义/引用追踪规则。

#### 引用（References）

| S-expression | @capture | 中文解释 |
|---|---|---|
| `(identifier)` | `@local.reference` | 所有标识符作为局部引用 |

#### 定义（Definitions）

| S-expression | @capture | 中文解释 |
|---|---|---|
| `(assignment . (identifier) @local.definition)` | `@local.definition` | 赋值语句左值的标识符定义 |
| `(assignment . (tuple_expression (identifier) @local.definition))` | `@local.definition` | 元组解构赋值中的标识符定义 |
| `(assignment . (open_tuple (identifier) @local.definition))` | `@local.definition` | 开放元组解构赋值中的标识符定义 |
| `(for_binding . (identifier) @local.definition)` | `@local.definition` | for 循环绑定变量定义 |
| `(for_binding . (tuple_expression (identifier) @local.definition))` | `@local.definition` | for 循环元组解构绑定定义 |
| `(import_statement (identifier) @local.definition)` | `@local.definition` | import 语句中的标识符定义 |
| `(using_statement (identifier) @local.definition)` | `@local.definition` | using 语句中的标识符定义 |
| `(selected_import (identifier) @local.definition)` | `@local.definition` | 选择性导入中的标识符定义 |
| `(module_definition . (identifier) @local.definition)` | `@local.definition` | 模块名称定义 |
| `(type_head (identifier) @local.definition)` | `@local.definition` | 类型头部标识符定义 |
| `(type_head (binary_expression . (identifier) @local.definition))` | `@local.definition` | 类型头部二元表达式中的标识符定义 |
| `(function_definition (signature (call_expression . (identifier) @local.definition.function)))` | `@local.definition.function` | 函数名称定义 |
| `(macro_definition (signature (call_expression . (identifier) @local.definition.function)))` | `@local.definition.function` | 宏名称定义 |

#### 作用域（Scopes）

| S-expression | @capture | 中文解释 |
|---|---|---|
| `(function_definition ...)` | `@local.scope` | 函数体作用域 |
| `(macro_definition ...)` | `@local.scope` | 宏定义作用域 |
| `(quote_statement)` | `@local.scope` | quote 语句作用域 |
| `(let_statement)` | `@local.scope` | let 语句作用域 |
| `(for_statement)` | `@local.scope` | for 循环作用域 |
| `(while_statement)` | `@local.scope` | while 循环作用域 |
| `(try_statement)` | `@local.scope` | try 语句作用域 |
| `(catch_clause)` | `@local.scope` | catch 子句作用域 |
| `(finally_clause)` | `@local.scope` | finally 子句作用域 |
| `(do_clause)` | `@local.scope` | do 块作用域 |

## 结构化提取要点

### 函数提取

- **函数定义**: 查询 `(function_definition (signature (call_expression . (identifier) @name)))` 获取函数名
- **简短函数**: `f(x) = x^2` 通过 `(assignment)` 节点中的 `(call_expression)` 表达
- **do 块**: `do_clause` 作为 `call_expression` / `broadcast_call_expression` 的子节点，用于提取回调结构
- **箭头函数**: `arrow_function_expression` 节点，子节点含 `argument_list` 和函数体
- **广播函数**: `broadcast_call_expression` 表示点语法调用 `f.(args)`

### 类型提取

- **struct**: `(struct_definition (type_head (identifier) @name))` 获取结构体名称；struct 内部的 `block` 包含字段定义
- **mutable struct**: 同样通过 `struct_definition` 节点表示，`mutable` 作为关键字子节点
- **abstract type**: `(abstract_definition (type_head ...))` 提取抽象类型名及其继承关系
- **primitive type**: `(primitive_definition (type_head ...) (integer_literal))` 含类型名和位宽
- **类型参数**: `parametrized_type_expression` 中的 `curly_expression` 包含类型参数

### 导入与模块

- **module**: `(module_definition name: (identifier) @name)` 获取模块名
- **import**: `(import_statement (import_path (identifier)*))` 获取导入路径
- **using**: `(using_statement ...)` 同 import 结构
- **export**: `(export_statement (identifier) @name)` 获取导出符号
- **selected import**: `(selected_import ...)` 用于 `using Mod: x, y` 形式
- **import alias**: `(import_alias ...)` 用于 `import A as B` 形式

### 注释

- **行注释**: `line_comment` 节点（extra 节点，可出现在任意位置），`#` 开头
- **块注释**: `block_comment` 节点（extra 节点），`#= ... =#` 包围
- **文档字符串**: 紧邻定义之前的 `string_literal` 节点，在 highlights.scm 中标注为 `@string.documentation`

### Julia 特有构造

- **宏系统**: `macro_definition` 定义宏，`macrocall_expression` 调用宏，`macro_identifier` 表示 `@name`
- **推导式**: `comprehension_expression` 含 `for_clause` 和可选 `if_clause`，如 `[x^2 for x in 1:10 if x > 5]`
- **矩阵字面量**: `matrix_expression` 包含 `matrix_row`，使用空格/分号分隔 `[1 2; 3 4]`
- **向量字面量**: `vector_expression` 使用逗号分隔 `[1, 2, 3]`
- **命令字面量**: `command_literal` 反引号字符串 `` `ls -la` ``，在 injections.scm 中注入 bash
- **前缀字符串**: `prefixed_string_literal` 支持 `r"regex"`, `raw"..."`, `md"markdown"` 等；`r` 前缀注入 regex，`md` 前缀注入 markdown
- **共轭转置**: `adjoint_expression` 表示矩阵的 `'` 运算符
- **广播调用**: `broadcast_call_expression` 表示向量化操作 `f.(x)`
- **juxtaposition**: `juxtaposition_expression` 表示隐式乘法 `2x`
- **where 子句**: `where_expression` 用于类型约束 `Array{T} where T<:Real`

## See also

- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md)

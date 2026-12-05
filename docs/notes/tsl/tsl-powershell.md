# PowerShell Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: PowerShell
- **文件扩展名**: `.ps1`, `.psm1`, `.psd1`
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-powershell

## AST 节点类型 (node-types.json)

共 152 个命名节点（named nodes），按类别分组如下。

### 根节点

| 节点类型 | 子节点 | 说明 |
|---|---|---|
| `program` | `param_block`, `statement_list` | 脚本根节点，包含可选 param 块和语句列表 |

### 函数与脚本块（Functions & Script Blocks）

| 节点类型 | 子节点 / 字段 | 说明 |
|---|---|---|
| `function_statement` | `function_name`, `function_parameter_declaration`, `script_block` | 函数定义 |
| `function_name` | (叶子节点) | 函数名称 |
| `function_parameter_declaration` | `parameter_list` | 函数参数声明 |
| `script_block` | `param_block`, `script_block_body` | 脚本块 `{ ... }` |
| `script_block_body` | `statement_list`, `named_block_list` | 脚本块体 |
| `script_block_expression` | `param_block`, `script_block` | 脚本块表达式（匿名块） |
| `param_block` | `attribute_list`, `parameter_list` | param 参数块 |
| `parameter_list` | `script_parameter` | 参数列表 |
| `script_parameter` | `attribute_list`, `variable`, `script_parameter_default` | 脚本参数定义 |
| `script_parameter_default` | `logical_expression` | 参数默认值 |

### 类与面向对象（Classes）

| 节点类型 | 子节点 / 字段 | 说明 |
|---|---|---|
| `class_statement` | `simple_name`, `class_method_definition`, `class_property_definition` | 类定义（PowerShell 5.0+） |
| `class_method_definition` | `simple_name`, `class_method_parameter_list`, `script_block`, `attribute`, `class_attribute`, `type_literal` | 类方法定义 |
| `class_method_parameter_list` | `class_method_parameter` | 类方法参数列表 |
| `class_method_parameter` | `variable`, `type_literal` | 类方法参数 |
| `class_property_definition` | `variable`, `type_literal`, `attribute`, `class_attribute`, `logical_expression` | 类属性定义 |
| `class_attribute` | (叶子节点) | 类属性修饰符（如 `hidden`, `static`） |

### 枚举（Enums）

| 节点类型 | 子节点 / 字段 | 说明 |
|---|---|---|
| `enum_statement` | `simple_name`, `enum_member` | 枚举定义（PowerShell 5.0+） |
| `enum_member` | `simple_name`, `integer_literal` | 枚举成员（含可选整数值） |

### 命令与管道（Commands & Pipeline）

| 节点类型 | 子节点 / 字段 | 说明 |
|---|---|---|
| `command` | `command_name`/`command_name_expr`, `command_elements`, `command_invokation_operator` | 命令调用 |
| `command_name` | `variable`, `sub_expression` | 命令名称 |
| `command_name_expr` | 多种表达式（见子节点列表） | 动态命令名表达式 |
| `command_elements` | `argument_list`, `array_literal_expression`, `command_parameter`, `generic_token`, `parenthesized_expression`, `redirection`, `script_block_expression`, `stop_parsing` | 命令元素列表 |
| `command_invokation_operator` | (叶子节点) | 命令调用运算符 `&` 或 `.` |
| `command_parameter` | (叶子节点) | 命令参数（如 `-Name`） |
| `command_argument_sep` | (叶子节点) | 命令参数分隔符 |
| `pipeline` | `assignment_expression`, `pipeline_chain`, `pipeline_chain_tail` | 管道表达式 |
| `pipeline_chain` | `command`, `logical_expression`, `redirections`, `verbatim_command_argument` | 管道链中的一个阶段 |
| `pipeline_chain_tail` | (叶子节点) | 管道链尾部（`&&` / `||`） |

### 控制流（Control Flow）

| 节点类型 | 子节点 / 字段 | 说明 |
|---|---|---|
| `if_statement` | `condition`: pipeline, `statement_block`, `elseif_clauses`, `else_clause` | if 条件语句 |
| `elseif_clauses` | `elseif_clause` | elseif 子句集合 |
| `elseif_clause` | `condition`: pipeline, `statement_block` | elseif 分支 |
| `else_clause` | `statement_block` | else 分支 |
| `for_statement` | `for_initializer`, `for_condition`, `for_iterator`, `statement_block` | for 循环（C 风格） |
| `for_initializer` | `pipeline` | for 初始化 |
| `for_condition` | `pipeline` | for 条件 |
| `for_iterator` | `pipeline` | for 迭代 |
| `foreach_statement` | `foreach_parameter`, `variable`, `pipeline`, `statement_block` | foreach 循环 |
| `foreach_parameter` | (叶子节点) | foreach 参数（如 `-Parallel`） |
| `while_statement` | `condition`: while_condition, `statement_block` | while 循环 |
| `while_condition` | `pipeline` | while 条件 |
| `do_statement` | `condition`: while_condition, `statement_block` | do-while / do-until 循环 |
| `switch_statement` | `switch_condition`, `switch_parameters`, `switch_body` | switch 语句 |
| `switch_condition` | `pipeline`, `switch_filename` | switch 条件 |
| `switch_parameters` | `switch_parameter` | switch 参数（如 `-regex`, `-wildcard`） |
| `switch_parameter` | (叶子节点) | 单个 switch 参数 |
| `switch_body` | `switch_clauses` | switch 体 |
| `switch_clauses` | `switch_clause` | switch 子句集合 |
| `switch_clause` | `switch_clause_condition`, `statement_block` | 单个 switch 分支 |
| `switch_clause_condition` | 多种表达式 | switch 分支条件 |
| `switch_filename` | 多种表达式 | switch 文件名（`-file` 参数） |
| `flow_control_statement` | `pipeline`, `label_expression` | 流控制（break, continue, return, throw, exit） |
| `label_expression` | `label`, `unary_expression` | 标签表达式 |
| `label` | (叶子节点) | 循环标签 |

### 异常处理（Error Handling）

| 节点类型 | 子节点 / 字段 | 说明 |
|---|---|---|
| `try_statement` | `statement_block`, `catch_clauses`, `finally_clause` | try 语句 |
| `catch_clauses` | `catch_clause` | catch 子句集合 |
| `catch_clause` | `catch_type_list`, `statement_block` | 单个 catch 分支 |
| `catch_type_list` | `type_literal` | catch 捕获的异常类型列表 |
| `finally_clause` | `statement_block` | finally 子句 |
| `trap_statement` | `type_literal`, `statement_block` | trap 异常处理语句 |

### 属性（Attributes）

| 节点类型 | 子节点 / 字段 | 说明 |
|---|---|---|
| `attribute_list` | `attribute` | 属性列表 `[...]` |
| `attribute` | `attribute_name`, `attribute_arguments`, `type_literal` | 单个属性 |
| `attribute_name` | `type_spec` | 属性名称 |
| `attribute_arguments` | `attribute_argument` | 属性参数 |
| `attribute_argument` | `simple_name`, `logical_expression` | 属性参数（命名参数或表达式） |

### 赋值与表达式（Assignment & Expressions）

| 节点类型 | 子节点 / 字段 | 说明 |
|---|---|---|
| `assignment_expression` | `left_assignment_expression`, `assignement_operator`, `value`: 多种语句/pipeline | 赋值表达式 |
| `left_assignment_expression` | `logical_expression` | 赋值左值 |
| `assignement_operator` | (叶子节点) | 赋值运算符（`=`, `+=`, `-=` 等） |
| `logical_expression` | `bitwise_expression`, `logical_expression` | 逻辑表达式（含 `-and`, `-or`, `-xor`） |
| `bitwise_expression` | `comparison_expression`, `bitwise_expression` | 位运算表达式（含 `-band`, `-bor`, `-bxor`） |
| `comparison_expression` | `additive_expression`, `comparison_operator`, `comparison_expression` | 比较表达式（含 `-eq`, `-like`, `-match` 等） |
| `comparison_operator` | (叶子节点) | 比较运算符 |
| `additive_expression` | `additive_expression`, `multiplicative_expression` | 加减表达式 |
| `multiplicative_expression` | `multiplicative_expression`, `format_expression` | 乘除表达式 |
| `format_expression` | `format_expression`, `format_operator`, `range_expression` | 格式化表达式（`-f` 运算符） |
| `format_operator` | (叶子节点) | 格式化运算符 |
| `range_expression` | `range_expression`, `array_literal_expression` | 范围表达式 `1..10` |
| `unary_expression` | 多种原子表达式（含 `expression_with_unary_operator`） | 一元表达式（原子表达式入口） |
| `expression_with_unary_operator` | `cast_expression`, `pre_decrement_expression`, `pre_increment_expression`, `unary_expression` | 带前缀运算符的表达式 |
| `cast_expression` | `type_literal`, `unary_expression` | 类型转换 `[type]value` |
| `pre_decrement_expression` | `unary_expression` | 前缀递减 `--$x` |
| `pre_increment_expression` | `unary_expression` | 前缀递增 `++$x` |
| `post_decrement_expression` | 多种表达式 | 后缀递减 `$x--` |
| `post_increment_expression` | 多种表达式 | 后缀递增 `$x++` |
| `parenthesized_expression` | `pipeline` | 括号表达式 |
| `member_access` | 多种表达式, `member_name` | 成员访问 `obj.Property` 或 `obj.Method()` |
| `member_name` | `simple_name` 等多种表达式 | 成员名称 |
| `element_access` | 多种表达式 | 数组/哈希索引访问 `$arr[0]` |
| `invokation_expression` | 多种表达式, `argument_list`, `member_name` | 方法调用表达式 |
| `invokation_foreach_expression` | 多种表达式 | 方法调用 foreach 简写 |

### 参数模式表达式（Argument Mode Expressions）

PowerShell 在命令参数上下文中使用独立的表达式语法层级：

| 节点类型 | 子节点 | 说明 |
|---|---|---|
| `argument_expression` | `logical_argument_expression` | 参数表达式（顶层入口） |
| `logical_argument_expression` | `bitwise_argument_expression`, `logical_argument_expression` | 参数模式逻辑表达式 |
| `bitwise_argument_expression` | `comparison_argument_expression`, `bitwise_argument_expression` | 参数模式位运算表达式 |
| `comparison_argument_expression` | `additive_argument_expression`, `comparison_operator`, `comparison_argument_expression` | 参数模式比较表达式 |
| `additive_argument_expression` | `additive_argument_expression`, `multiplicative_argument_expression` | 参数模式加减表达式 |
| `multiplicative_argument_expression` | `format_argument_expression`, `multiplicative_argument_expression` | 参数模式乘除表达式 |
| `format_argument_expression` | `format_operator`, `range_argument_expression`, `format_argument_expression` | 参数模式格式化表达式 |
| `range_argument_expression` | `unary_expression`, `range_argument_expression` | 参数模式范围表达式 |
| `argument_expression_list` | `argument_expression` | 参数表达式列表 |
| `argument_list` | `argument_expression_list` | 参数列表（括号形式） |

### 字面量与数据结构（Literals & Data Structures）

| 节点类型 | 子节点 | 说明 |
|---|---|---|
| `integer_literal` | `decimal_integer_literal` / `hexadecimal_integer_literal` | 整数字面量 |
| `real_literal` | (叶子节点) | 浮点数/实数字面量 |
| `string_literal` | `expandable_string_literal` / `verbatim_string_characters` / `expandable_here_string_literal` / `verbatim_here_string_characters` | 字符串字面量（可展开、原义、here-string） |
| `expandable_string_literal` | `variable`, `sub_expression` | 可展开字符串 `"...$var..."` |
| `expandable_here_string_literal` | `variable`, `sub_expression` | 可展开 here-string `@"..."@` |
| `verbatim_string_characters` | (叶子节点) | 原义字符串字符 `'...'` |
| `verbatim_here_string_characters` | (叶子节点) | 原义 here-string 字符 `@'...'@` |
| `array_literal_expression` | `unary_expression` | 数组字面量 `@(1, 2, 3)` 或 `1, 2, 3` |
| `hash_literal_expression` | `hash_literal_body` | 哈希表字面量 `@{ Key = Value }` |
| `hash_literal_body` | `hash_entry` | 哈希表体 |
| `hash_entry` | `key_expression`, 多种语句/pipeline | 哈希表条目 |
| `key_expression` | `simple_name`, `unary_expression` | 哈希键 |
| `array_expression` | `statement_list` | 数组子表达式 `@(...)` |
| `sub_expression` | `statement_list` | 子表达式 `$(...)` |
| `variable` | `braced_variable` | 变量 `$name` |
| `braced_variable` | (叶子节点) | 大括号变量 `${name}` |
| `simple_name` | (叶子节点) | 简单名称标识符 |

### 类型系统（Type System）

| 节点类型 | 子节点 | 说明 |
|---|---|---|
| `type_literal` | `type_spec` | 类型字面量 `[TypeName]` |
| `type_spec` | `type_name`, `generic_type_name`, `array_type_name`, `dimension`, `generic_type_arguments` | 类型规格（含泛型、数组） |
| `type_name` | `type_identifier`, `type_name` | 类型名（带命名空间路径） |
| `type_identifier` | (叶子节点) | 类型标识符 |
| `generic_type_name` | `type_name` | 泛型类型名 `[List[int]]` |
| `generic_type_arguments` | `type_spec` | 泛型类型参数 |
| `array_type_name` | `type_name` | 数组类型名 `[int[]]` |
| `dimension` | (叶子节点) | 数组维度 `[]` |

### 重定向（Redirection）

| 节点类型 | 子节点 | 说明 |
|---|---|---|
| `redirection` | `file_redirection_operator`, `merging_redirection_operator`, `redirected_file_name` | 重定向操作 |
| `redirections` | `redirection` | 重定向集合 |
| `file_redirection_operator` | (叶子节点) | 文件重定向运算符 `>`, `>>`, `2>` 等 |
| `merging_redirection_operator` | (叶子节点) | 合并重定向运算符 `*>&1`, `2>&1` 等 |
| `redirected_file_name` | 多种表达式 | 重定向目标文件名 |

### 命名块与其他（Named Blocks & Others）

| 节点类型 | 子节点 | 说明 |
|---|---|---|
| `named_block` | `block_name`, `statement_block` | 命名块（`begin`, `process`, `end`, `dynamicparam`） |
| `named_block_list` | `named_block` | 命名块列表 |
| `block_name` | (叶子节点) | 块名称 |
| `statement_block` | `statement_list` | 语句块 `{ ... }` |
| `statement_list` | 多种语句和 pipeline | 语句列表 |
| `data_statement` | `data_name`, `data_commands_allowed`, `statement_block` | data 语句 |
| `data_name` | `simple_name` | data 块名称 |
| `data_commands_allowed` | `data_commands_list` | data 允许的命令 |
| `data_commands_list` | `data_command` | data 命令列表 |
| `data_command` | `command_name_expr` | data 命令 |
| `parallel_statement` | `statement_block` | parallel 语句（Workflow） |
| `sequence_statement` | `statement_block` | sequence 语句（Workflow） |
| `inlinescript_statement` | `statement_block` | InlineScript 语句（Workflow） |
| `empty_statement` | (无子节点) | 空语句 |
| `stop_parsing` | (叶子节点) | `--%` 停止解析符号 |
| `verbatim_command_argument` | (叶子节点) | 原义命令参数 |
| `generic_token` | (叶子节点) | 通用 token |
| `path_command_name` | `path_command_name_token`, `variable` | 路径命令名 |
| `path_command_name_token` | (叶子节点) | 路径命令名 token |
| `comment` | (extra 节点) | 注释 |
| `decimal_integer_literal` | (叶子节点) | 十进制整数字面量 |
| `hexadecimal_integer_literal` | (叶子节点) | 十六进制整数字面量 |

## SCM 查询模式

### highlights.scm

共 128 行，定义语法高亮规则。

#### 关键字

| 模式 | @capture | 中文解释 |
|---|---|---|
| `"param"` | `@keyword` | param 参数声明关键字 |
| `"dynamicparam"` | `@keyword` | dynamicparam 块关键字 |
| `"begin"` | `@keyword` | begin 命名块关键字 |
| `"process"` | `@keyword` | process 命名块关键字 |
| `"end"` | `@keyword` | end 命名块关键字 |
| `"if"` | `@keyword` | if 条件关键字 |
| `"elseif"` | `@keyword` | elseif 分支关键字 |
| `"else"` | `@keyword` | else 分支关键字 |
| `"switch"` | `@keyword` | switch 语句关键字 |
| `"foreach"` | `@keyword` | foreach 循环关键字 |
| `"for"` | `@keyword` | for 循环关键字 |
| `"while"` | `@keyword` | while 循环关键字 |
| `"do"` | `@keyword` | do 循环关键字 |
| `"until"` | `@keyword` | until 关键字（do-until） |
| `"function"` | `@keyword` | function 定义关键字 |
| `"filter"` | `@keyword` | filter 定义关键字 |
| `"workflow"` | `@keyword` | workflow 定义关键字 |
| `"break"` | `@keyword` | break 流控制关键字 |
| `"continue"` | `@keyword` | continue 流控制关键字 |
| `"throw"` | `@keyword` | throw 异常关键字 |
| `"return"` | `@keyword` | return 返回关键字 |
| `"exit"` | `@keyword` | exit 退出关键字 |
| `"trap"` | `@keyword` | trap 异常处理关键字 |
| `"try"` | `@keyword` | try 异常关键字 |
| `"catch"` | `@keyword` | catch 关键字 |
| `"finally"` | `@keyword` | finally 关键字 |
| `"data"` | `@keyword` | data 语句关键字 |
| `"inlinescript"` | `@keyword` | InlineScript 关键字（Workflow） |
| `"parallel"` | `@keyword` | parallel 关键字（Workflow） |
| `"sequence"` | `@keyword` | sequence 关键字（Workflow） |

#### 运算符

PowerShell 运算符以 `-` 前缀为特征，具有大小写敏感变体（`-c` 前缀区分大小写，`-i` 前缀不区分大小写）。

| 模式 | @capture | 中文解释 |
|---|---|---|
| `"-as"` | `@operator` | 类型转换运算符 |
| `"-ccontains"`, `"-ceq"`, `"-cge"`, `"-cgt"`, `"-cle"`, `"-clike"`, `"-clt"`, `"-cmatch"`, `"-cne"`, `"-cnotcontains"`, `"-cnotlike"`, `"-cnotmatch"`, `"-creplace"`, `"-csplit"` | `@operator` | 区分大小写的比较/字符串运算符 |
| `"-contains"`, `"-eq"`, `"-ge"`, `"-gt"`, `"-le"`, `"-like"`, `"-lt"`, `"-match"`, `"-ne"`, `"-notcontains"`, `"-notlike"`, `"-notmatch"`, `"-replace"`, `"-split"` | `@operator` | 不区分大小写的比较/字符串运算符 |
| `"-icontains"`, `"-ieq"`, `"-ige"`, `"-igt"`, `"-ile"`, `"-ilike"`, `"-ilt"`, `"-imatch"`, `"-ine"`, `"-inotcontains"`, `"-inotlike"`, `"-inotmatch"`, `"-ireplace"`, `"-isplit"` | `@operator` | 显式不区分大小写的比较/字符串运算符 |
| `"-in"`, `"-notin"` | `@operator` | 包含运算符 |
| `"-is"`, `"-isnot"` | `@operator` | 类型检查运算符 |
| `"-join"` | `@operator` | 字符串连接运算符 |
| `"-shl"`, `"-shr"` | `@operator` | 位移运算符 |
| `"-and"`, `"-or"`, `"-xor"` | `@operator` | 逻辑运算符 |
| `"-band"`, `"-bor"`, `"-bxor"` | `@operator` | 位运算符 |
| `"+"`, `"-"`, `"/"`, `"\\"`, `"%"`, `"*"` | `@operator` | 算术运算符 |
| `".."` | `@operator` | 范围运算符 |
| `"-not"` | `@operator` | 逻辑取反运算符 |

#### 标点

| 模式 | @capture | 中文解释 |
|---|---|---|
| `";"` | `@delimiter` | 语句分隔符 |

#### 字面量

| 模式 | @capture | 中文解释 |
|---|---|---|
| `(string_literal)` | `@string` | 字符串字面量 |
| `(integer_literal)` | `@number` | 整数字面量 |
| `(real_literal)` | `@number` | 实数/浮点数字面量 |

#### 标识符与函数

| S-expression | @capture | 中文解释 |
|---|---|---|
| `(command command_name: (command_name) @function)` | `@function` | 命令名称 |
| `(function_statement (function_name) @function)` | `@function` | 函数定义名称 |
| `(invokation_expression (member_name) @function)` | `@function` | 方法调用名称 |
| `(member_access (member_name) @property)` | `@property` | 属性访问名称 |
| `(command_invokation_operator)` | `@operator` | 命令调用运算符 `&` / `.` |
| `(type_spec)` | `@type` | 类型规格 |
| `(variable)` | `@variable` | 变量 |
| `(comment)` | `@comment` | 注释 |
| `(array_expression)` | `@array` | 数组子表达式 `@(...)` |

#### 赋值值提取

| S-expression | @capture | 中文解释 |
|---|---|---|
| `(assignment_expression value: (pipeline) @assignvalue)` | `@assignvalue` | 赋值表达式右侧的管道值 |

### injections.scm

PowerShell 无 injections.scm 文件。

### locals.scm

PowerShell 无 locals.scm 文件。

## 结构化提取要点

### 函数提取

- **function_statement**: 查询 `(function_statement (function_name) @name)` 获取函数名
- **script_block**: 函数体封装在 `script_block` 中，其内部包含 `script_block_body`
- **命名块**: `named_block` 包含 `begin`/`process`/`end`/`dynamicparam` 块，通过 `block_name` 区分
- **filter**: 使用 `filter` 关键字定义，语法结构与 function 类似
- **workflow**: 使用 `workflow` 关键字定义（PowerShell Workflow 特性）

### 类与类型提取

- **class_statement**: 包含 `simple_name`（类名）、`class_method_definition`（方法）、`class_property_definition`（属性）
- **class_method_definition**: 包含 `simple_name`（方法名）、`class_method_parameter_list`（参数）、`script_block`（方法体）
- **class_property_definition**: 包含 `variable`（属性名）、`type_literal`（类型标注）、`class_attribute`（修饰符）
- **enum_statement**: 包含 `simple_name`（枚举名）和 `enum_member`（成员列表）
- **type_literal**: 类型标注通过 `[TypeName]` 表示，子节点为 `type_spec`
- **泛型类型**: `generic_type_name` 和 `generic_type_arguments` 支持如 `[System.Collections.Generic.List[int]]` 的泛型
- **数组类型**: `array_type_name` 加 `dimension` 支持 `[int[]]`、`[string[,]` 等

### 命令与管道提取

- **command**: 核心节点类型，包含 `command_name`（命令名）和 `command_elements`（参数元素）
- **command_elements**: 包含 `command_parameter`（命名参数 `-Name`）、`argument_list`、`generic_token`（位置参数）等
- **pipeline**: 管道 `cmd1 | cmd2` 通过 `pipeline_chain` 和 `pipeline_chain_tail` 构成链式结构
- **命令调用运算符**: `command_invokation_operator` 用于 `&`（调用）和 `.`（dot-source）
- **动态命令**: `command_name_expr` 支持通过表达式动态获取命令名

### 属性与参数

- **attribute_list**: `[Parameter(Mandatory=$true)]` 等属性，通过 `attribute` 节点表示
- **attribute**: 包含 `attribute_name`（属性类型）、`attribute_arguments`（命名/位置参数）
- **script_parameter**: 脚本参数定义，含 `variable`（变量名）、`attribute_list`（参数属性）、`script_parameter_default`（默认值）
- **param_block**: 顶层参数块 `param(...)` ，是 `program` 和 `script_block` 的直接子节点

### 注释

- **comment**: 作为 extra 节点，可出现在源码任意位置
- PowerShell 注释语法：`#` 行注释、`<# ... #>` 块注释

### PowerShell 特有构造

- **双模式表达式解析**: PowerShell 在命令上下文（argument mode）和表达式上下文（expression mode）使用不同的表达式语法层级。`argument_expression` 及其子节点链（`logical_argument_expression` -> `bitwise_argument_expression` -> `comparison_argument_expression` -> ...）专门处理命令参数中的表达式
- **比较运算符丰富**: 支持 `-eq`, `-ne`, `-gt`, `-lt`, `-ge`, `-le`, `-like`, `-notlike`, `-match`, `-notmatch`, `-contains`, `-notcontains`, `-in`, `-notin`, `-replace`, `-split`, `-is`, `-isnot` 等，每种运算符有 `-c`（区分大小写）和 `-i`（不区分大小写）变体
- **哈希表字面量**: `hash_literal_expression` 通过 `hash_literal_body` 包含多个 `hash_entry`，每个条目含 `key_expression` 和值
- **数组子表达式**: `array_expression` 使用 `@(...)` 语法保证结果为数组
- **子表达式**: `sub_expression` 使用 `$(...)` 在字符串中嵌入表达式
- **here-string**: 支持 `@"..."@`（可展开）和 `@'...'@`（原义）多行字符串
- **重定向**: 完整的流重定向支持，`file_redirection_operator`（`>`, `>>`, `2>`, `3>` 等）、`merging_redirection_operator`（`*>&1`, `2>&1` 等）
- **stop_parsing**: `--%` 符号阻止 PowerShell 解析后续参数，直接传递给原生命令
- **trap**: `trap_statement` 提供全局异常处理机制（不同于 try/catch 的作用域方式）
- **data 语句**: `data_statement` 用于创建受限的数据操作区域
- **Workflow**: `parallel_statement`, `sequence_statement`, `inlinescript_statement` 用于 PowerShell Workflow

## See also

- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md)

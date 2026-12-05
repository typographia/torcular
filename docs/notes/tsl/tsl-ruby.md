# Ruby Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Ruby
- **文件扩展名**: `.rb`
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-ruby
- **TSLP 修订**: v0.23.1

## AST 节点类型 (node-types.json)

### 核心结构节点

| 节点类型 | 字段 (Fields) | 子节点 (Children) | 说明 |
|---------|--------------|-------------------|------|
| `program` | - | `_statement`, `empty_statement`, `uninterpreted` | 根节点，表示整个 Ruby 文件 |
| `class` | `name`: constant / scope_resolution, `superclass`: superclass, `body`: body_statement | 类定义 |
| `module` | `name`: constant / scope_resolution, `body`: body_statement | 模块定义 |
| `singleton_class` | `value`: _arg, `body`: body_statement | 单例类 (class << obj) |
| `method` | `name`: _method_name, `parameters`: method_parameters, `body`: _arg / body_statement / rescue_modifier | 方法定义 |
| `singleton_method` | `object`: _arg / _variable, `name`: _method_name, `parameters`: method_parameters, `body`: _arg / body_statement / rescue_modifier | 单例方法定义 (def obj.method) |
| `body_statement` | - | `_statement`, `else`, `empty_statement`, `ensure`, `rescue` | 含异常处理的语句体 |

### 控制流节点

| 节点类型 | 字段 (Fields) | 说明 |
|---------|--------------|------|
| `if` | `condition`, `consequence`: then, `alternative`: else / elsif | if 条件语句 |
| `elsif` | `condition`, `consequence`: then, `alternative`: else / elsif | elsif 子句 |
| `unless` | `condition`, `consequence`: then, `alternative`: else / elsif | unless 语句 |
| `case` | `value`: _statement | 子节点: when, else |
| `case_match` | `value`: _statement, `clauses`: in_clause, `else`: else | case-in 模式匹配 |
| `when` | `pattern`: pattern, `body`: then | when 子句 |
| `in_clause` | `pattern`: _pattern_top_expr_body, `guard`: if_guard / unless_guard, `body`: then | in 子句 (模式匹配) |
| `for` | `pattern`: _lhs / left_assignment_list, `value`: in, `body`: do | for 循环 |
| `while` | `condition`, `body`: do | while 循环 |
| `until` | `condition`, `body`: do | until 循环 |
| `begin` | - | 子节点: _statement, rescue, else, ensure | begin 异常块 |
| `rescue` | `exceptions`: exceptions, `variable`: exception_variable, `body`: then | rescue 子句 |
| `ensure` | - | 子节点: _statement, empty_statement | ensure 子句 |
| `do_block` | `parameters`: block_parameters, `body`: body_statement | do...end 块 |
| `block` | `parameters`: block_parameters, `body`: block_body | {} 块 |

### 修饰符语句

| 节点类型 | 字段 | 说明 |
|---------|------|------|
| `if_modifier` | `body`, `condition` | 表达式 if 条件 |
| `unless_modifier` | `body`, `condition` | 表达式 unless 条件 |
| `while_modifier` | `body`, `condition` | 表达式 while 条件 |
| `until_modifier` | `body`, `condition` | 表达式 until 条件 |
| `rescue_modifier` | `body`, `handler` | 表达式 rescue 异常 |

### 表达式节点

| 节点类型 | 字段 | 说明 |
|---------|------|------|
| `call` | `receiver`: _primary, `operator`: _call_operator, `method`: _variable / operator, `arguments`: argument_list, `block`: block / do_block | 方法调用 |
| `assignment` | `left`: _lhs / left_assignment_list, `right`: _expression / rescue_modifier / right_assignment_list / splat_argument | 赋值 |
| `operator_assignment` | `left`: _lhs, `operator` (+=, -=, etc.), `right`: _expression / rescue_modifier | 运算赋值 |
| `binary` | `left`, `operator`, `right` | 二元运算 |
| `conditional` | `condition`, `consequence`, `alternative` | 三元运算 (a ? b : c) |
| `unary` | `operator` (!/+/ -/defined?/not/~), `operand` | 一元运算 |
| `range` | `begin`, `end`, `operator` (.. / ...) | 范围表达式 |
| `lambda` | `parameters`: lambda_parameters, `body`: block / do_block | lambda 表达式 (-> {} 或 lambda {}) |
| `element_reference` | `object`: _primary, `block`: block / do_block | 子节点: _expression | 数组/Hash 下标访问 |
| `alias` | `name`: _method_name, `alias`: _method_name | 方法别名 |
| `undef` | - | 子节点: _method_name | 取消方法定义 |
| `yield` | - | 子节点: argument_list |
| `return` | - | 子节点: argument_list |
| `break` | - | 子节点: argument_list |
| `next` | - | 子节点: argument_list |

### 参数/参数列表节点

| 节点类型 | 字段/子节点 | 说明 |
|---------|-----------|------|
| `method_parameters` | 子节点: identifier, block_parameter, destructured_parameter, forward_parameter, hash_splat_nil, hash_splat_parameter, keyword_parameter, optional_parameter, splat_parameter | 方法定义参数列表 |
| `block_parameters` | `locals`: identifier (多值), 子节点同上 | 块参数列表 |
| `lambda_parameters` | 子节点同 method_parameters | lambda 参数列表 |
| `optional_parameter` | `name`: identifier, `value`: _arg | 可选参数 (有默认值) |
| `keyword_parameter` | `name`: identifier, `value`: _arg | 关键字参数 |
| `splat_parameter` | `name`: identifier | *args 剩余参数 |
| `hash_splat_parameter` | `name`: identifier | **kwargs 剩余关键字参数 |
| `hash_splat_nil` | - | ** (无名的剩余关键字参数) |
| `block_parameter` | `name`: identifier | &block 块参数 |
| `destructured_parameter` | 子节点: 各类参数 | 解构参数 |
| `forward_parameter` | - | ... 前向参数 (Ruby 3.0+) |

### 数据结构节点

| 节点类型 | 说明 |
|---------|------|
| `array` | 数组字面量 |
| `hash` | Hash 字面量 |
| `pair` | Hash 键值对，字段: key, value |
| `string` | 字符串 |
| `bare_string` | %w / %W 中的裸字符串 |
| `string_array` | %w 数组 |
| `symbol_array` | %i 数组 |
| `subshell` | 反引号命令执行 |
| `regex` | 正则表达式 |
| `heredoc_beginning` | Heredoc 起始标记 |
| `heredoc_body` | Heredoc 主体 |

### 模式匹配节点 (Ruby 3.0+)

| 节点类型 | 字段 | 说明 |
|---------|------|------|
| `array_pattern` | `class`: _pattern_constant | 子节点: _pattern_expr, splat_parameter | 数组模式 |
| `hash_pattern` | `class`: _pattern_constant | 子节点: keyword_pattern, hash_splat_parameter, hash_splat_nil | Hash 模式 |
| `find_pattern` | `class`: _pattern_constant | 子节点: _pattern_expr, splat_parameter | 查找模式 |
| `as_pattern` | `name`: identifier, `value`: _pattern_expr | as 模式 (x => var) |
| `alternative_pattern` | `alternatives`: _pattern_expr_basic | 替代模式 |
| `keyword_pattern` | `key`: hash_key_symbol / string, `value`: _pattern_expr | 关键字模式 |
| `expression_reference_pattern` | `value`: _expression | 表达式引用模式 |
| `variable_reference_pattern` | `name`: _nonlocal_variable / identifier | 变量引用模式 |
| `if_guard` / `unless_guard` | `condition`: _expression | guard 条件 |

### 特殊节点

| 节点类型 | 说明 |
|---------|------|
| `scope_resolution` | `scope`, `name`: constant | 作用域解析 (:: 运算符) |
| `constant` | 常量名 (大写开头) |
| `identifier` | 普通标识符/变量名 |
| `class_variable` | 类变量 (@@var) |
| `instance_variable` | 实例变量 (@var) |
| `global_variable` | 全局变量 ($var) |
| `self` / `super` | 特殊变量 |
| `interpolation` | 子节点: _nonlocal_variable, _statement, empty_statement | 字符串插值 |
| `comment` | 注释 (extra 节点) |
| `begin_block` | BEGIN {} 块 |
| `end_block` | END {} 块 |
| `chained_string` | 连续字符串 |
| `setter` | `name`: identifier | setter 方法名 |

## SCM 查询模式

### highlights.scm

1. `(identifier) @variable`
   - `@variable` -- 匹配所有标识符作为变量

2. `((identifier) @function.method (#is-not? local))`
   - `@function.method` -- 匹配非局部变量的标识符，推断为方法调用

3. 关键字列表 `["alias" "and" "begin" "break" "case" "class" "def" "do" "else" "elsif" "end" "ensure" "for" "if" "in" "module" "next" "or" "rescue" "retry" "return" "then" "unless" "until" "when" "while" "yield"] @keyword`
   - `@keyword` -- 匹配所有 Ruby 关键字

4. `((identifier) @keyword (#match? @keyword "^(private|protected|public)$"))`
   - `@keyword` -- 匹配可见性修饰关键字 private/protected/public

5. `(constant) @constructor`
   - `@constructor` -- 匹配常量名（大写开头）作为构造器/类名

6. `"defined?" @function.method.builtin`
   - `@function.method.builtin` -- 匹配 defined? 内置方法

7. `(call method: [(identifier) (constant)] @function.method)`
   - `@function.method` -- 匹配方法调用中的方法名

8. `((identifier) @function.method.builtin (#eq? @function.method.builtin "require"))`
   - `@function.method.builtin` -- 匹配 require 内置方法

9. `(alias (identifier) @function.method)`
   - `@function.method` -- 匹配 alias 中的方法名

10. `(setter (identifier) @function.method)`
    - `@function.method` -- 匹配 setter 方法名

11. `(method name: [(identifier) (constant)] @function.method)`
    - `@function.method` -- 匹配方法定义中的方法名

12. `(singleton_method name: [(identifier) (constant)] @function.method)`
    - `@function.method` -- 匹配单例方法定义中的方法名

13. `[(class_variable) (instance_variable)] @property`
    - `@property` -- 匹配类变量 (@@var) 和实例变量 (@var) 作为属性

14. `((identifier) @constant.builtin (#match? @constant.builtin "^__(FILE|LINE|ENCODING)__$"))`
    - `@constant.builtin` -- 匹配 __FILE__, __LINE__, __ENCODING__ 内置常量

15. `(file) @constant.builtin`
    - `@constant.builtin` -- 匹配 __FILE__

16. `(line) @constant.builtin`
    - `@constant.builtin` -- 匹配 __LINE__

17. `(encoding) @constant.builtin`
    - `@constant.builtin` -- 匹配 __ENCODING__

18. `(hash_splat_nil "**" @operator) @constant.builtin`
    - `@operator` / `@constant.builtin` -- 匹配 ** (无参剩余关键字)

19. `((constant) @constant (#match? @constant "^[A-Z\\d_]+$"))`
    - `@constant` -- 匹配全大写常量

20. `[(self) (super)] @variable.builtin`
    - `@variable.builtin` -- 匹配 self 和 super 内置变量

21. `(block_parameter (identifier) @variable.parameter)`
    - `@variable.parameter` -- 匹配块参数

22. `(block_parameters (identifier) @variable.parameter)`
    - `@variable.parameter` -- 匹配块参数列表中的参数

23. `(destructured_parameter (identifier) @variable.parameter)`
    - `@variable.parameter` -- 匹配解构参数

24. `(hash_splat_parameter (identifier) @variable.parameter)`
    - `@variable.parameter` -- 匹配剩余关键字参数

25. `(lambda_parameters (identifier) @variable.parameter)`
    - `@variable.parameter` -- 匹配 lambda 参数

26. `(method_parameters (identifier) @variable.parameter)`
    - `@variable.parameter` -- 匹配方法参数

27. `(splat_parameter (identifier) @variable.parameter)`
    - `@variable.parameter` -- 匹配剩余参数

28. `(keyword_parameter name: (identifier) @variable.parameter)`
    - `@variable.parameter` -- 匹配关键字参数名

29. `(optional_parameter name: (identifier) @variable.parameter)`
    - `@variable.parameter` -- 匹配可选参数名

30. `[(string) (bare_string) (subshell) (heredoc_body) (heredoc_beginning)] @string`
    - `@string` -- 匹配各类字符串

31. `[(simple_symbol) (delimited_symbol) (hash_key_symbol) (bare_symbol)] @string.special.symbol`
    - `@string.special.symbol` -- 匹配各类符号 (Symbol)

32. `(regex) @string.special.regex`
    - `@string.special.regex` -- 匹配正则表达式

33. `(escape_sequence) @escape`
    - `@escape` -- 匹配转义序列

34. `[(integer) (float)] @number`
    - `@number` -- 匹配数值

35. `[(nil) (true) (false)] @constant.builtin`
    - `@constant.builtin` -- 匹配 nil, true, false

36. `(interpolation "#{" @punctuation.special "}" @punctuation.special) @embedded`
    - `@punctuation.special` / `@embedded` -- 匹配字符串插值中的 #{ }

37. `(comment) @comment`
    - `@comment` -- 匹配注释

38. `["=" "=>" "->"] @operator`
    - `@operator` -- 匹配赋值、hash 箭头、lambda 箭头运算符

39. `[","  ";" "."] @punctuation.delimiter`
    - `@punctuation.delimiter` -- 匹配分隔符

40. `["(" ")" "[" "]" "{" "}" "%w(" "%i("] @punctuation.bracket`
    - `@punctuation.bracket` -- 匹配括号

### injections.scm

Ruby 无 injections.scm 文件。

### locals.scm

locals.scm 定义了作用域和变量追踪规则：

**作用域 (Scopes)**:

1. `((method) @local.scope (#set! local.scope-inherits false))`
   - 方法定义创建新作用域，不继承父作用域 (`scope-inherits false`)

2. `[(lambda) (block) (do_block)] @local.scope`
   - lambda、block、do_block 创建新作用域（默认继承父作用域）

**变量定义 (Definitions)**:

3. `(block_parameter (identifier) @local.definition)` -- 块参数定义
4. `(block_parameters (identifier) @local.definition)` -- 块参数列表中的变量
5. `(destructured_parameter (identifier) @local.definition)` -- 解构参数定义
6. `(hash_splat_parameter (identifier) @local.definition)` -- 剩余关键字参数定义
7. `(lambda_parameters (identifier) @local.definition)` -- lambda 参数定义
8. `(method_parameters (identifier) @local.definition)` -- 方法参数定义
9. `(splat_parameter (identifier) @local.definition)` -- 剩余参数定义
10. `(keyword_parameter name: (identifier) @local.definition)` -- 关键字参数定义
11. `(optional_parameter name: (identifier) @local.definition)` -- 可选参数定义
12. `(assignment left: (identifier) @local.definition)` -- 普通赋值定义变量
13. `(operator_assignment left: (identifier) @local.definition)` -- 运算赋值定义变量
14. `(left_assignment_list (identifier) @local.definition)` -- 多重赋值左侧定义
15. `(rest_assignment (identifier) @local.definition)` -- 剩余赋值 (*a = ...) 定义
16. `(destructured_left_assignment (identifier) @local.definition)` -- 解构赋值定义

**变量引用 (References)**:

17. `(identifier) @local.reference`
   - 所有标识符作为局部变量引用

### tags.scm

tags.scm 定义了代码导航标签提取规则：

**方法定义标签**:

1. 方法/单例方法定义 (带文档注释):
   ```
   (comment)* @doc . [
     (method name: (_) @name) @definition.method
     (singleton_method name: (_) @name) @definition.method
   ]
   ```
   - `@definition.method` / `@name` -- 匹配方法定义和单例方法定义，提取方法名
   - `@doc` -- 关联前导注释作为文档，使用 `#strip!` 去除 `#\s*` 前缀

2. 别名:
   ```
   (alias name: (_) @name) @definition.method
   ```
   - `@definition.method` / `@name` -- 匹配 alias 创建的方法别名

3. setter 忽略:
   ```
   (setter (identifier) @ignore)
   ```
   - setter 方法名被忽略，不生成标签

**类定义标签**:

4. 类/单例类定义 (带文档注释):
   ```
   (comment)* @doc . [
     (class name: [constant / scope_resolution]) @definition.class
     (singleton_class value: [constant / scope_resolution]) @definition.class
   ]
   ```
   - `@definition.class` -- 匹配类定义和单例类定义
   - 名字从 `constant` 或 `scope_resolution.name` 提取

**模块定义标签**:

5. 模块定义:
   ```
   (module name: [constant / scope_resolution]) @definition.module
   ```
   - `@definition.module` -- 匹配模块定义

**调用引用标签**:

6. 方法调用:
   ```
   (call method: (identifier) @name) @reference.call
   ```
   - `@reference.call` / `@name` -- 匹配方法调用

7. 非局部变量/常量引用:
   ```
   [(identifier) (constant)] @name @reference.call
   (#is-not? local)
   (#not-match? @name "^(lambda|load|require|require_relative|__FILE__|__LINE__)$")
   ```
   - `@reference.call` -- 匹配非局部变量、非内置名的标识符/常量引用（排除 lambda, load, require 等）

## 结构化提取要点

### 函数/方法提取

- **方法定义**: `method` 节点，字段 `name`（方法名，类型为 _method_name：identifier / constant / operator / setter / simple_symbol / delimited_symbol），`parameters`（method_parameters），`body`（body_statement 或单表达式）
- **单例方法**: `singleton_method` 节点，额外有 `object` 字段指定接收者
- **块**: `do_block`（do...end）和 `block`（{ }），均含 `parameters` 和 `body`
- **lambda**: `lambda` 节点，字段 `parameters`（lambda_parameters），`body`（block / do_block）
- **方法调用**: `call` 节点，字段 `receiver`（调用者）、`operator`（. / &. / ::）、`method`（方法名）、`arguments`、`block`
- **setter 方法**: `setter` 节点，字段 `name`

### 类/模块提取

- **类定义**: `class` 节点，`name`（constant 或 scope_resolution），`superclass`（可选），`body`（body_statement）
- **模块定义**: `module` 节点，`name` 和 `body`
- **单例类**: `singleton_class` 节点，`value`（被打开的对象）和 `body`
- **作用域解析**: `scope_resolution` 节点，`scope` 和 `name`（constant）

### 导入提取

- Ruby 没有传统的 import 语句。`require` 和 `require_relative` 是普通方法调用（`call` 节点），方法名为 `require` 或 `require_relative`，参数为字符串路径
- `load` 同样是方法调用

### 注释/文档字符串提取

- **注释**: `comment` 节点（extra 节点），以 `#` 开头
- **tags.scm 中文档提取**: 通过 `(comment)* @doc . (method ...)` 模式关联前导注释与方法定义，`#strip! @doc "^#\\s*"` 去除注释标记
- **内联文档**: Ruby 使用 `#` 注释作为文档，无专用 docstring 节点

### 特殊构造

- **字符串插值**: `interpolation` 节点内嵌于 `string`、`bare_string`、`bare_symbol`、`delimited_symbol`、`subshell`、`regex` 中，使用 `#{}` 语法
- **Heredoc**: `heredoc_beginning` 作为占位标记，`heredoc_body` 包含实际内容
- **模式匹配 (Ruby 3.0+)**: 支持 `case_match`（case...in），`array_pattern`、`hash_pattern`、`find_pattern`、`as_pattern`、`alternative_pattern` 等
- **BEGIN/END 块**: `begin_block` 和 `end_block` 节点
- **修饰符语句**: `if_modifier`、`unless_modifier`、`while_modifier`、`until_modifier`、`rescue_modifier` 是后缀条件/异常处理
- **多重赋值**: `left_assignment_list`（左侧）和 `right_assignment_list`（右侧），支持 `rest_assignment`（*var）和 `destructured_left_assignment`
- **前向参数**: `forward_parameter`（...）和 `forward_argument` 支持方法参数透传
- **Safe Navigation**: `_call_operator` 包含 `&.` 安全导航运算符
- **命令执行**: `subshell` 节点（反引号 `` ` `` 或 %x{}）

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构

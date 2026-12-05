# R Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: R
- **文件扩展名**: `.R`, `.r`
- **上游仓库**: https://github.com/r-lib/tree-sitter-r
- **TSLP 修订**: v1.2.0

## AST 节点类型 (node-types.json)

### 核心结构节点

| 节点类型 | 字段 (Fields) | 说明 |
|---------|--------------|------|
| `program` | 子节点: 各种表达式类型 | 根节点，表示整个 R 文件 |
| `function_definition` | `name`: "function" / "\\", `parameters`: parameters, `body`: expression | 函数定义 |
| `if_statement` | `open`, `condition`, `consequence`, `alternative` (可选), `close` | if-else 条件语句 |
| `for_statement` | `open`, `variable`, `sequence`, `body`, `close` | for 循环 |
| `while_statement` | `open`, `condition`, `body`, `close` | while 循环 |
| `repeat_statement` | `body` | repeat 无限循环 |
| `braced_expression` | `open` ({), `body` (多值), `close` (}) | 花括号表达式块 |
| `parenthesized_expression` | `open` ((), `body`, `close` ()) | 括号表达式 |

### 表达式/语句节点

| 节点类型 | 字段 (Fields) | 说明 |
|---------|--------------|------|
| `binary_operator` | `lhs`, `operator`, `rhs` | 二元运算（包括赋值 <-, =, 管道 |> 等） |
| `unary_operator` | `operator` (!/+/ -/?/~), `rhs` | 一元运算 |
| `call` | `function`, `arguments` | 函数调用 |
| `arguments` | `open` (/[/[[), `argument` (多值), `close` (/]/]]), 子节点: comma | 调用参数列表 |
| `argument` | `name` (identifier/string/dots/dot_dot_i/null), `value` | 命名或位置参数 |
| `subset` | `function`, `arguments` | 单括号子集 [ |
| `subset2` | `function`, `arguments` | 双括号子集 [[ |
| `extract_operator` | `lhs`, `operator` ($/@), `rhs` | 提取运算符 ($ / @) |
| `namespace_operator` | `lhs`, `operator` (::/:::), `rhs` | 命名空间运算符 |

### 数据/字面量节点

| 节点类型 | 说明 |
|---------|------|
| `identifier` | 标识符/变量名 |
| `string` | 字符串 (open/content/close) |
| `string_content` | 字符串内容，子节点: escape_sequence |
| `integer` | 整数 |
| `float` | 浮点数 |
| `complex` | 复数 |
| `true` / `false` | 布尔值 TRUE/FALSE |
| `null` | NULL |
| `inf` | Inf |
| `nan` | NaN |
| `na` | NA |
| `dots` | ... (省略号/剩余参数) |
| `dot_dot_i` | ..1, ..2 等 (省略号索引) |
| `comma` | 逗号分隔符 |

### 参数/参数列表节点

| 节点类型 | 字段 | 说明 |
|---------|------|------|
| `parameters` | `open` ((), `parameter` (多值), `close` ()), 子节点: comma | 函数参数列表 |
| `parameter` | `name` (identifier/dots/dot_dot_i), `default` (可选) | 函数参数定义（可含默认值） |

### 特殊节点

| 节点类型 | 说明 |
|---------|------|
| `comment` | 注释 (#...)，extra 节点 |
| `escape_sequence` | 字符串转义序列 |
| `return` | return 语句 |
| `break` | break 语句 |
| `next` | next 语句 (R 的 continue 等价物) |

## SCM 查询模式

### highlights.scm

1. `(integer) @number`
   - `@number` -- 匹配整数

2. `(float) @number`
   - `@number` -- 匹配浮点数

3. `(complex) @number`
   - `@number` -- 匹配复数 (如 1+2i)

4. `(string) @string`
   - `@string` -- 匹配字符串

5. `(string (string_content (escape_sequence) @string.escape))`
   - `@string.escape` -- 匹配字符串中的转义序列

6. `(comment) @comment`
   - `@comment` -- 匹配注释

7. 运算符列表:
   ```
   ["?" ":=" "=" "<-" "<<-" "->" "->>" "~" "|>" "||" "|" "&&" "&"
    "<" "<=" ">" ">=" "==" "!=" "+" "-" "*" "/" "::" ":::"
    "**" "^" "$" "@" ":" "!" "special"] @operator
   ```
   - `@operator` -- 匹配所有运算符，包括:
     - 赋值: `<-`, `<<-`, `=`, `:=`, `->`, `->>`
     - 管道: `|>`
     - 逻辑: `||`, `|`, `&&`, `&`
     - 比较: `<`, `<=`, `>`, `>=`, `==`, `!=`
     - 算术: `+`, `-`, `*`, `/`, `**`, `^`
     - 命名空间: `::`, `:::`
     - 提取: `$`, `@`
     - 公式: `~`
     - 其他: `?`, `:`, `!`, `special` (用户自定义中缀运算符 %foo%)

8. 括号列表:
   ```
   ["(" ")" "{" "}" "[" "]" "[[" "]]"] @punctuation.bracket
   ```
   - `@punctuation.bracket` -- 匹配各类括号

9. `(comma) @punctuation.delimiter`
   - `@punctuation.delimiter` -- 匹配逗号

10. `(identifier) @variable`
    - `@variable` -- 匹配标识符作为变量

11. `(binary_operator lhs: (identifier) @function operator: "<-" rhs: (function_definition))`
    - `@function` -- 匹配通过 <- 赋值定义的函数名

12. `(binary_operator lhs: (identifier) @function operator: "=" rhs: (function_definition))`
    - `@function` -- 匹配通过 = 赋值定义的函数名（等价赋值形式）

13. `(call function: (identifier) @function)`
    - `@function` -- 匹配函数调用中的函数名

14. `(parameters (parameter name: (identifier) @variable.parameter))`
    - `@variable.parameter` -- 匹配函数参数定义中的参数名

15. `(arguments (argument name: (identifier) @variable.parameter))`
    - `@variable.parameter` -- 匹配函数调用中命名参数的参数名

16. `(namespace_operator lhs: (identifier) @namespace)`
    - `@namespace` -- 匹配命名空间运算符左侧的包名 (pkg::fun 中的 pkg)

17. `(call function: (namespace_operator rhs: (identifier) @function))`
    - `@function` -- 匹配命名空间限定调用中的函数名 (pkg::fun 中的 fun)

18. `(function_definition name: "function" @keyword.function)`
    - `@keyword.function` -- 匹配 function 关键字

19. `(function_definition name: "\\" @operator)`
    - `@operator` -- 匹配 lambda 简写语法中的 \ 运算符 (R 4.1+)

20. `["in" (return) (next) (break)] @keyword`
    - `@keyword` -- 匹配控制流关键字

21. `["if" "else"] @conditional`
    - `@conditional` -- 匹配条件语句关键字

22. `["while" "repeat" "for"] @repeat`
    - `@repeat` -- 匹配循环关键字

23. `[(true) (false)] @boolean`
    - `@boolean` -- 匹配布尔值 TRUE/FALSE

24. `[(null) (inf) (nan) (na) (dots) (dot_dot_i)] @constant.builtin`
    - `@constant.builtin` -- 匹配内置常量: NULL, Inf, NaN, NA, ..., ..1

25. `(ERROR) @error`
    - `@error` -- 匹配解析错误

### injections.scm

R 无 injections.scm 文件。

### locals.scm

locals.scm 定义了 R 语言的作用域和变量追踪规则：

**作用域 (Scopes)**:

1. `(function_definition) @local.scope`
   - 函数定义创建新的变量作用域

**变量定义 (Definitions)**:

2. `(argument name: (identifier) @local.definition)`
   - 函数调用中的命名参数定义变量

3. `(parameter name: (identifier) @local.definition)`
   - 函数参数定义变量

4. `(binary_operator lhs: (identifier) @local.definition operator: "<-")`
   - 左箭头赋值 (<-) 定义变量

5. `(binary_operator lhs: (identifier) @local.definition operator: "=")`
   - 等号赋值 (=) 定义变量

6. `(binary_operator operator: "->" rhs: (identifier) @local.definition)`
   - 右箭头赋值 (->) 定义变量（变量在右侧）

**变量引用 (References)**:

7. `(identifier) @local.reference`
   - 所有标识符作为局部变量引用

### tags.scm

tags.scm 定义了 R 语言的代码导航标签提取规则：

**函数定义标签**:

1. 左箭头赋值函数定义:
   ```
   (binary_operator lhs: (identifier) @name operator: "<-" rhs: (function_definition)) @definition.function
   ```
   - `@definition.function` / `@name` -- 匹配 `name <- function(...) {...}` 形式的函数定义

2. 等号赋值函数定义:
   ```
   (binary_operator lhs: (identifier) @name operator: "=" rhs: (function_definition)) @definition.function
   ```
   - `@definition.function` / `@name` -- 匹配 `name = function(...) {...}` 形式的函数定义

3. 字符串名函数定义 (左箭头):
   ```
   (binary_operator lhs: (string) @name operator: "<-" rhs: (function_definition)) @definition.function
   ```
   - `@definition.function` / `@name` -- 匹配 `"name" <- function(...)` 形式（通过字符串定义函数名）

4. 字符串名函数定义 (等号):
   ```
   (binary_operator lhs: (string) @name operator: "=" rhs: (function_definition)) @definition.function
   ```
   - `@definition.function` / `@name` -- 匹配 `"name" = function(...)` 形式

**调用引用标签**:

5. 直接函数调用:
   ```
   (call function: (identifier) @name) @reference.call
   ```
   - `@reference.call` / `@name` -- 匹配直接函数调用 (func(...))

6. 命名空间限定调用:
   ```
   (call function: (namespace_operator rhs: (identifier) @name)) @reference.call
   ```
   - `@reference.call` / `@name` -- 匹配命名空间限定函数调用 (pkg::func(...))

## 结构化提取要点

### 函数/方法提取

- **函数定义**: R 中函数通过赋值创建，`binary_operator` 节点中 `operator` 为 `<-` 或 `=`，`rhs` 为 `function_definition`
- **function_definition 节点**: 字段 `name`（"function" 关键字或 "\" lambda 简写），`parameters`（parameters 节点），`body`（函数体表达式）
- **Lambda 简写 (R 4.1+)**: `\` 语法，`function_definition` 中 `name` 为 `\`
- **函数调用**: `call` 节点，字段 `function`（被调用函数）和 `arguments`（参数列表）
- **命名空间限定调用**: `call` 中 `function` 为 `namespace_operator`，如 `base::print()`
- **R 没有 S4/S3 方法专用节点**: 方法分派通过 UseMethod/NextMethod/standardGeneric 调用实现

### 类/模块提取

- R 没有原生的类定义语法节点。S3 类通过 `structure()` 或在函数上设置 `class` 属性创建
- S4 类通过 `setClass()` 调用定义（作为普通函数调用节点 `call` 处理）
- R6 类通过 `R6Class()` 调用定义
- **namespace_operator** (`::`, `:::`) 用于从包命名空间导出/访问对象

### 导入提取

- R 没有传统的 import 语法。包加载通过以下方式：
  - `library()` / `require()` 调用 -- 作为 `call` 节点
  - `::` / `:::` 命名空间运算符 -- `namespace_operator` 节点，`lhs` 为包名，`rhs` 为函数名
  - `box::use` / `modules::use` 等现代导入方案 -- 同样是函数调用

### 注释/文档字符串提取

- **注释**: `comment` 节点（extra 节点），以 `#` 开头至行尾
- **Roxygen 文档**: 以 `#'` 开头的注释，用于生成 .Rd 文档。在 tree-sitter 中作为普通 `comment` 节点处理，需要通过前缀 `#'` 模式区分
- R 没有专用的 docstring 节点类型

### 特殊构造

- **管道运算符 `|>`**: R 4.1+ 原生管道，作为 `binary_operator` 节点的 `operator`
- **公式对象 `~`**: `~` 运算符创建公式对象，广泛用于统计建模
- **命名空间运算符**: `::` (导出) 和 `:::` (内部) 访问包中的对象
- **提取运算符**: `$` (列表/数据框元素) 和 `@` (S4 对槽位)
- **子集操作**: `subset` (`[`) 和 `subset2` (`[[`) 两种子集操作
- **省略号**: `dots` (`...`) 作为函数参数的剩余参数，`dot_dot_i` (`..1`, `..2`) 引用省略号的特定位置
- **特殊值**: `na` (NA), `null` (NULL), `inf` (Inf), `nan` (NaN) 都是独立节点类型
- **`special` 运算符**: 用户自定义中缀运算符（`%>%`, `%>%`, `%in%` 等，用 `%` 包裹）作为 `special` 标记
- **四种赋值形式**: `<-` (推荐), `=` (等价), `<<-` (全局作用域), `->`/`->>` (右赋值)
- **repeat 循环**: 无限循环，只有 `body` 字段

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构

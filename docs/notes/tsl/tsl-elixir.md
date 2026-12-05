# Elixir Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

---

## 1. AST 节点类型概览

根节点：`source`，子节点为任意表达式节点的多重列表。

### 1.1 调用节点 (call)

**核心字段：**
- `target`：调用目标，类型为 `call`（嵌套调用）、`dot`（远程调用）或 `identifier`（本地调用）
- 子节点：`arguments`（参数列表）和 `do_block`（do 块）

**调用目标层次：**

| 目标类型 | 说明 | 示例 |
|----------|------|------|
| `(identifier)` | 本地函数调用 | `foo(1, 2)` |
| `(dot right: (identifier))` | 远程函数调用 | `Mod.func(1)` |
| `(call)` | 嵌套调用目标 | `(get_func()).(args)` |

### 1.2 运算符节点

#### 二元运算符 (binary_operator)

**关键字段：** `left`, `operator`, `right`

支持的运算符（44 个）：
- 比较：`!=`, `!==`, `==`, `===`, `<`, `<=`, `>`, `>=`, `=~`
- 算术：`*`, `**`, `+`, `-`, `/`, `//`
- 列表/字符串：`++`, `---`, `+++`, `--`, `<>`, `..`
- 逻辑：`&&`, `&&&`, `||`, `|||`, `^^^`, `and`, `or`
- 位运算：`<<<`, `>>>`, `<<~`, `~>`, `~>>`
- 管道：`|>`, `<|`
- 模式匹配：`=`, `<-`, `=>`, `::`
- 守卫：`when`
- 其他：`\\`（默认参数）, `in`, `not in`, `<~`, `<~>`, `<|>`, `|`

#### 一元运算符 (unary_operator)

**关键字段：** `operator`, `operand`

支持的运算符：`!`, `&`, `+`, `-`, `@`, `^`, `not`, `~~~`

**特殊语义：**
- `@`：模块属性（`@doc`, `@spec` 等）
- `&`：捕获运算符（`&1`, `&function/1`）
- `^`：钉子运算符（`^var`）

### 1.3 容器节点

| 节点 | 子节点 | 说明 |
|------|--------|------|
| `list` | 任意表达式 + `keywords` | 列表 `[1, 2, a: 3]` |
| `tuple` | 任意表达式 | 元组 `{:ok, val}` |
| `bitstring` | 任意表达式 + `keywords` | 二进制 `<<1, 2::size(8)>>` |
| `map` | `map_content` / `struct` | map `%{a: 1}` 或 `%Struct{a: 1}` |
| `map_content` | 任意表达式 + `keywords` | map 内容 |
| `struct` | `alias`, `atom`, `call`, `dot`, `identifier`, `quoted_atom`, `unary_operator` | struct 名 |

### 1.4 字符串和插值

| 节点 | 字段 | 说明 |
|------|------|------|
| `string` | `quoted_start`, `quoted_end`；子节点 `escape_sequence`, `interpolation`, `quoted_content` | 双引号字符串 |
| `charlist` | `quoted_start`, `quoted_end`；子节点 `escape_sequence`, `interpolation`, `quoted_content` | 单引号字符列表 |
| `interpolation` | 子节点为任意表达式 | `"Hello #{name}"` 中的 `#{name}` |
| `quoted_atom` | `quoted_start`, `quoted_end`；子节点 `escape_sequence`, `interpolation`, `quoted_content` | 引用原子 `:"foo"` |

### 1.5 Sigil 节点

**字段：**
- `quoted_start`：起始定界符（`"`, `'`, `/`, `(`, `<`, `[`, `{`, `|`）
- `quoted_end`：结束定界符
- 子节点：`sigil_name`, `quoted_content`, `escape_sequence`, `interpolation`, `sigil_modifiers`

### 1.6 控制流节点

| 节点 | 说明 |
|------|------|
| `do_block` | `do...end` 块，可包含 `rescue_block`, `catch_block`, `after_block`, `else_block` |
| `stab_clause` | 匿名函数子句 `args -> body`，字段 `left` (arguments/binary_operator), `operator` (->), `right` (body) |
| `anonymous_function` | `fn ... end`，子节点为 `stab_clause` 列表 |
| `body` | stab clause 右侧的体部 |

### 1.7 Do Block 子块

| 节点 | 说明 |
|------|------|
| `rescue_block` | `rescue` 异常处理块 |
| `catch_block` | `catch` 异常捕获块 |
| `after_block` | `after` 清理块 |
| `else_block` | `else` 分支块 |

### 1.8 其他重要节点

| 节点 | 说明 |
|------|------|
| `alias` | 模块别名（大写开头标识符，如 `MyModule`） |
| `identifier` | 普通标识符（小写开头） |
| `atom` | 原子 `:foo` |
| `boolean` | `true` / `false` |
| `nil` | `nil` |
| `integer` | 整数 |
| `float` | 浮点数 |
| `char` | 字符 `?a` |
| `keyword` | 关键字 `key:` |
| `quoted_keyword` | 引用关键字 `"key":` |
| `pair` | 关键字对，字段 `key` (keyword/quoted_keyword), `value` |
| `keywords` | 关键字列表，子节点为 `pair` 列表 |
| `dot` | 点运算符，字段 `left`, `operator` (.), `right` (alias/charlist/identifier/operator_identifier/string/tuple) |
| `operator_identifier` | 运算符标识符（如 `+`, `*` 等用作函数名） |
| `comment` | 注释 `# ...` |
| `access_call` | 方括号访问 `arr[key]`，字段 `target`, `key` |

---

## 2. SCM 查询模式

### 2.1 highlights.scm (224 行)

#### 标点符号

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `["%"]` | `@punctuation` | 百分号（struct 前缀） |
| `["," ";"]` | `@punctuation.delimiter` | 分隔符 |
| `["(" ")" "[" "]" "{" "}" "<<" ">>"]` | `@punctuation.bracket` | 括号 |

#### 字面量

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `[(boolean) (nil)]` | `@constant` | 布尔值和 nil |
| `[(integer) (float)]` | `@number` | 数字 |
| `(char)` | `@constant` | 字符 `?a` |

#### 标识符

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(identifier)` | `@variable` | 普通标识符 |
| `((identifier) @comment.unused (#match? @comment.unused "^_"))` | `@comment.unused` | `_` 开头的未使用变量 |
| `((identifier) @constant.builtin (#any-of? @constant.builtin "__MODULE__" "__DIR__" "__ENV__" "__CALLER__" "__STACKTRACE__"))` | `@constant.builtin` | 特殊内置常量 |

#### 注释

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(comment)` | `@comment` | 注释 `# ...` |

#### 字符串和插值

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(interpolation "#{" @punctuation.special "}" @punctuation.special)` | `@embedded` | 字符串插值 `#{...}` |
| `(escape_sequence)` | `@string.escape` | 转义序列 |
| `[(string) (charlist)]` | `@string` | 字符串和字符列表 |
| `[(atom) (quoted_atom) (keyword) (quoted_keyword)]` | `@string.special.symbol` | 原子和关键字 |

#### Sigil

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(sigil (sigil_name) @__name__ quoted_start: _ @string.special quoted_end: _ @string.special)` | `@string.special` | 默认 sigil 为特殊字符串 |
| `(sigil (sigil_name) @__name__ quoted_start: _ @string quoted_end: _ @string (#match? @__name__ "^[sS]$"))` | `@string` | `~s`/`~S` sigil 为普通字符串 |
| `(sigil (sigil_name) @__name__ quoted_start: _ @string.regex quoted_end: _ @string.regex (#match? @__name__ "^[rR]$"))` | `@string.regex` | `~r`/`~R` sigil 为正则表达式 |

#### 函数调用

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(call target: (identifier) @function)` | `@function` | 本地函数调用 |
| `(call target: (dot right: (identifier) @function))` | `@function` | 远程函数调用 `Mod.func()` |
| `(call target: (dot right: (identifier) @property) .)` | `@property` | 无括号无 block 的字段访问 |
| `(call target: (dot left: [(alias) (atom)] right: (identifier) @function) .)` | `@function` | 远程调用（alias/atom 左侧，无括号无 block 时覆盖为函数） |

#### 定义关键字

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(call target: (identifier) @keyword (#any-of? @keyword "def" "defdelegate" "defexception" "defguard" "defguardp" "defimpl" "defmacro" "defmacrop" "defmodule" "defn" "defnp" "defoverridable" "defp" "defprotocol" "defstruct"))` | `@keyword` | 定义关键字 |

#### Kernel / Special Forms 关键字

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(call target: (identifier) @keyword (#any-of? @keyword "alias" "case" "cond" "for" "if" "import" "quote" "raise" "receive" "require" "reraise" "super" "throw" "try" "unless" "unquote" "unquote_splicing" "use" "with"))` | `@keyword` | kernel / special forms 关键字 |

#### 函数定义中的标识符

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(call target: (identifier) @keyword (arguments [(identifier) @function (binary_operator left: (identifier) @function operator: "when")]) (#any-of? @keyword "def" "defdelegate" "defguard" "defguardp" "defmacro" "defmacrop" "defn" "defnp" "defp"))` | `@function` | def/defp 等定义中的函数名标识符 |

#### 管道运算符

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(binary_operator operator: "\|>" right: (identifier) @function)` | `@function` | 管道右侧标识符为函数调用 |
| `(call target: (identifier) @keyword (arguments (binary_operator operator: "\|>" right: (identifier) @variable)) (#any-of? @keyword "def" "defdelegate" ...))` | `@variable` | 管道右侧在 def 中为变量 |
| `(binary_operator operator: "\|>" right: (call target: (dot right: (identifier) @function)))` | `@function` | 管道右侧远程调用 |

#### 运算符

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(unary_operator operator: "&" operand: (integer) @operator)` | `@operator` | 捕获运算符 `&1` |
| `(operator_identifier)` | `@operator` | 运算符标识符 |
| `(unary_operator operator: _ @operator)` | `@operator` | 一元运算符 |
| `(binary_operator operator: _ @operator)` | `@operator` | 二元运算符 |
| `(dot operator: _ @operator)` | `@operator` | 点运算符 |
| `(stab_clause operator: _ @operator)` | `@operator` | 箭头运算符 `->` |

#### 模块属性

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(unary_operator operator: "@" @attribute operand: [(identifier) @attribute (call target: (identifier) @attribute) (boolean) @attribute (nil) @attribute])` | `@attribute` | 模块属性 `@attr` |

#### 文档字符串

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(unary_operator operator: "@" @comment.doc operand: (call target: (identifier) @comment.doc.__attribute__ (arguments [(string) @comment.doc (charlist) @comment.doc (sigil quoted_start: _ @comment.doc quoted_end: _ @comment.doc) @comment.doc (boolean) @comment.doc])) (#any-of? @comment.doc.__attribute__ "moduledoc" "typedoc" "doc"))` | `@comment.doc` | 文档注释 `@doc`, `@moduledoc`, `@typedoc` |

#### 模块

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(alias)` | `@module` | 模块别名（大写标识符） |
| `(call target: (dot left: (atom) @module))` | `@module` | 原子前缀的远程调用 `:erlang.term_to_binary` |

#### 保留关键字

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `["when" "and" "or" "not" "in" "not in" "fn" "do" "end" "catch" "rescue" "after" "else"]` | `@keyword` | 保留关键字 |

### 2.2 injections.scm (64 行)

所有注入均基于 sigil 节点。

| S-表达式 | 注入语言 | 说明 |
|----------|----------|------|
| `(sigil (sigil_name) @_sigil_name (quoted_content) @injection.content) (#any-of? @_sigil_name "H" "LVN" "HOLO") (#set! injection.language "heex") (#set! injection.combined)` | `heex` | Phoenix HEEX/LVN/HOLO 模板 |
| `(sigil (sigil_name) @_sigil_name (quoted_content) @injection.content) (#any-of? @_sigil_name "r" "R") (#set! injection.language "regex") (#set! injection.combined)` | `regex` | 正则表达式 sigil `~r`/`~R` |
| `(sigil (sigil_name) @_sigil_name (quoted_content) @injection.content) (#eq? @_sigil_name "SQL") (#set! injection.language "sql") (#set! injection.combined)` | `sql` | SQL sigil `~SQL` |
| `(sigil (sigil_name) @_sigil_name (quoted_content) @injection.content) (#eq? @_sigil_name "MD") (#set! injection.language "markdown") (#set! injection.combined)` | `markdown` | Markdown sigil `~MD` |
| `(sigil (sigil_name) @_sigil_name (quoted_content) @injection.content) (#eq? @_sigil_name "PY") (#set! injection.language "python") (#set! injection.combined)` | `python` | Python sigil `~PY` |
| `(sigil (sigil_name) @_sigil_name (quoted_content) @injection.content) (#eq? @_sigil_name "BASH") (#set! injection.language "bash") (#set! injection.combined)` | `bash` | Bash sigil `~BASH` |
| `(sigil (sigil_name) @_sigil_name (quoted_content) @injection.content) (#eq? @_sigil_name "JS") (#set! injection.language "javascript") (#set! injection.combined)` | `javascript` | JavaScript sigil `~JS` |
| `(sigil (sigil_name) @_sigil_name (quoted_content) @injection.content) (#eq? @_sigil_name "VUE") (#set! injection.language "vue") (#set! injection.combined)` | `vue` | Vue sigil `~VUE` |

所有注入均使用 `(#set! injection.combined)`，表示嵌入式内容与宿主语言代码交织（通过 interpolation 节点）。

### 2.3 tags.scm (55 行)

#### 模块定义

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(call target: (identifier) @ignore (arguments (alias) @name) (#any-of? @ignore "defmodule" "defprotocol"))` | `@definition.module` | defmodule / defprotocol 模块定义 |

#### 函数/宏定义

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(call target: (identifier) @ignore (arguments [(identifier) @name (call target: (identifier) @name) (binary_operator left: (call target: (identifier) @name) operator: "when")]) (#any-of? @ignore "def" "defp" "defdelegate" "defguard" "defguardp" "defmacro" "defmacrop" "defn" "defnp"))` | `@definition.function` | 函数/宏/委托定义 |

函数定义参数的三种形式：
1. 零元函数无括号：`(identifier) @name`
2. 常规函数子句：`(call target: (identifier) @name)`
3. 带守卫的函数子句：`(binary_operator left: (call target: (identifier) @name) operator: "when")`

#### 引用忽略（过滤特殊形式）

| S-表达式 | 说明 |
|----------|------|
| `(call target: (identifier) @ignore (#any-of? @ignore "def" "defp" ... "use" "with"))` | 忽略 kernel/special forms 调用，不标记为引用 |
| `(unary_operator operator: "@" operand: (call target: (identifier) @ignore))` | 忽略模块属性调用 |

#### 函数调用引用

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(call target: [(identifier) @name (dot right: (identifier) @name)])` | `@reference.call` | 本地或远程函数调用 |
| `(binary_operator operator: "\|>" right: (identifier) @name)` | `@reference.call` | 管道右侧函数引用 |

#### 模块引用

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(alias) @name` | `@reference.module` | 所有 alias 均为模块引用 |

---

## 3. 结构化提取要点

### 3.1 函数定义提取

**核心节点：** `call`，通过 `target` 字段识别定义关键字。

**提取规则：**
1. `target` 为 `identifier` 且值为 `def`, `defp`, `defmacro`, `defmacrop`, `defn`, `defnp`, `defdelegate`, `defguard`, `defguardp` → 函数/宏定义
2. 函数名在 `arguments` 第一个子节点中：
   - `(identifier)` → 零元函数
   - `(call target: (identifier))` → 普通函数
   - `(binary_operator left: (call target: (identifier)) operator: "when")` → 带守卫
3. 函数体在 `do_block` 中（可选）

**私有 vs 公开：** `defp` 为私有，`def` 为公开。`defmacrop` 为私有宏。

### 3.2 模块定义提取

**核心节点：** `call`，`target` 为 `defmodule` 或 `defprotocol`。

- 模块名：`arguments` 第一个 `(alias)` 节点（如 `MyApp.UserService`）
- 模块体：`do_block` 子节点
- Protocol：`defprotocol` 同理

**模块引用：** 所有 `(alias)` 节点均为模块引用。

### 3.3 导入和别名提取

**alias：**
- `alias MyApp.Module` → `call`，`target` = `alias`
- `alias MyApp.Module, as: M` → 同上，带 `keywords` 参数

**import：**
- `import MyApp.Module` → `call`，`target` = `import`
- `import MyApp.Module, only: [func: 1]` → 带选项

**require：**
- `require MyApp.Module` → `call`，`target` = `require`

**use：**
- `use MyApp.Module` → `call`，`target` = `use`

### 3.4 模块属性和文档提取

**模块属性：**
- `@attr` → `unary_operator`，`operator` = `@`，`operand` 为 `identifier` 或 `call`
- 常见属性：`@doc`, `@moduledoc`, `@typedoc`, `@spec`, `@type`, `@callback`, `@impl`

**文档字符串：**
- `@doc "string"` / `@moduledoc "string"` / `@typedoc "string"` → `unary_operator` 的特殊模式
- 内容类型：`(string)`, `(charlist)`, `(sigil)`, `(boolean)` (如 `@doc false`)

### 3.5 Sigil 提取

**节点结构：** `(sigil)` → `(sigil_name)` + `(quoted_content)` + `(sigil_modifiers)`

**语言注入映射：**
- `~H` / `~LVN` / `~HOLO` → HEEX 模板
- `~r` / `~R` → 正则表达式
- `~SQL` → SQL
- `~MD` → Markdown
- `~PY` → Python
- `~BASH` → Bash
- `~JS` → JavaScript
- `~VUE` → Vue

**Sigil 定界符：** 支持多种定界符对（`/`, `|`, `""`, `''`, `()`, `[]`, `<>`, `{}`），通过 `quoted_start` / `quoted_end` 字段识别。

### 3.6 管道运算符提取

管道 `|>` 是 Elixir 的核心特性之一。

**节点：** `(binary_operator operator: "|>")`

**管道链：** 管道运算符左结合，形成嵌套的 `binary_operator` 树。

**提取规则（来自 highlights.scm）：**
- 管道右侧的 `(identifier)` → `@function`（函数调用）
- 管道右侧的 `(call target: (dot right: (identifier)))` → `@function`（远程函数调用）
- 但在 def 定义内的管道右侧 `(identifier)` → `@variable`（定义中的管道操作）

### 3.7 匿名函数提取

**节点：** `(anonymous_function)` → `(stab_clause)` 列表

**stab_clause 结构：**
- `left`：参数 `(arguments)` 或条件 `(binary_operator)`
- `operator`：`->`
- `right`：函数体 `(body)`

### 3.8 远程调用和模块路径提取

**dot 节点：**
- `(dot left: (alias) right: (identifier))` → 模块.函数（如 `Mod.func`）
- `(dot left: (atom) right: (identifier))` → 原子模块调用（如 `:erlang.apply`）
- `(dot left: (identifier) right: (identifier))` → 链式调用（如 `obj.method`）

**从 node-types.json 的 dot.right 支持类型：** `alias`, `charlist`, `identifier`, `operator_identifier`, `string`, `tuple`

# Haskell Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

---

## 1. AST 节点类型概览

根节点：`haskell`

### 1.1 顶层声明节点 (declaration)

`declaration` 是抽象类型，包含以下子类型：

| 子类型 | 说明 |
|--------|------|
| `class` | type class 声明 |
| `data_family` | data family 声明 |
| `data_instance` | data instance 声明 |
| `data_type` | data 类型声明 |
| `decl` | 值/函数声明组 (bind, function, signature) |
| `default_types` | default 类型列表 |
| `deriving_instance` | deriving instance |
| `fixity` | fixity 声明 (infixl/infixr/infix) |
| `foreign_export` | FFI 导出 |
| `foreign_import` | FFI 导入 |
| `instance` | type class instance |
| `newtype` | newtype 声明 |
| `pattern_synonym` | pattern synonym |
| `standalone_deriving` | 独立 deriving 声明 |
| `type_family` | type family 声明 |
| `type_instance` | type family instance |
| `type_synonym` | type 别名 |

### 1.2 值声明节点 (decl)

`decl` 是抽象类型，包含：

| 子类型 | 说明 |
|--------|------|
| `bind` | 简单值绑定 (如 `x = 5`) |
| `function` | 函数定义 (带 pattern matching) |
| `signature` | 类型签名 (如 `foo :: Int -> Int`) |

**关键字段：**
- `bind` / `function`: `name` (variable), `names` (binding_list), `patterns` (patterns), `match` (match)
- `signature`: `name` (variable), `type` (type/quantified_type), `pattern` (pattern)

### 1.3 表达式节点 (expression)

`expression` 是抽象类型，包含：

| 子类型 | 说明 |
|--------|------|
| `apply` | 函数应用 |
| `case` | case 表达式 |
| `conditional` | if-then-else |
| `do` | do-notation |
| `infix` | 中缀表达式 |
| `lambda` | lambda 表达式 |
| `let_in` | let-in 表达式 |
| `list_comprehension` | 列表推导 |
| `literal` | 字面量 |
| `parens` | 括号表达式 |
| `quasiquote` | QuasiQuote |
| `record` | record 构造/更新 |
| `splice` | Template Haskell splice |
| `tuple` | 元组 |
| `qualified` | 限定名 (Module.name) |
| `variable` | 变量引用 |
| `wildcard` | 通配符 `_` |

### 1.4 模式节点 (pattern)

`pattern` 是抽象类型，包含：

| 子类型 | 说明 |
|--------|------|
| `apply` | 构造器应用模式 |
| `as` | as-模式 (@) |
| `constructor` | 构造器模式 |
| `infix` | 中缀模式 |
| `list` | 列表模式 |
| `literal` | 字面量模式 |
| `parens` | 括号模式 |
| `record` | record 模式 |
| `tuple` | 元组模式 |
| `variable` | 变量绑定模式 |
| `wildcard` | 通配符模式 |

### 1.5 类型节点 (type)

`type` 是抽象类型，包含：`apply`, `infix`, `literal`, `name`, `parens`, `promoted`, `qualifier`, `star`, `tuple`, `variable`, `wildcard`

`quantified_type` 包含：`context` (约束上下文), `forall` (全称量词), `function` (函数类型), `linear_function` (线性函数类型), `type`

### 1.6 导入系统

- `import`: 字段 `module` (module), `alias` (module_alias), `names` (import_names), `package` (string)

---

## 2. SCM 查询模式

### 2.1 highlights.scm (444 行)

#### 参数和变量

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(variable)` | `@variable` | 普通变量，低优先级以避免覆盖解构参数 |
| `(pattern/wildcard)` | `@variable` | 通配符模式 `_` |
| `(decl/function patterns: (patterns (_) @variable.parameter))` | `@variable.parameter` | 函数定义中的参数模式 |
| `(expression/lambda (_)+ @variable.parameter "->")` | `@variable.parameter` | Lambda 表达式中的参数 |
| `(decl/function (infix (pattern) @variable.parameter))` | `@variable.parameter` | 中缀函数定义中的参数 |

#### 字面量和注释

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(integer)` | `@number` | 整数 |
| `(negation)` | `@number` | 负数 |
| `(expression/literal (float))` | `@number.float` | 浮点数 |
| `(char)` | `@character` | 字符字面量 |
| `(string)` | `@string` | 字符串 |
| `(unit)` | `@string.special.symbol` | unit 类型 `()` |
| `(comment)` | `@comment` | 普通注释 |
| `((haddock))` | `@comment.documentation` | Haddock 文档注释 |

#### 标点符号

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `["(" ")" "{" "}" "[" "]"]` | `@punctuation.bracket` | 括号 |
| `["," ";"]` | `@punctuation.delimiter` | 分隔符 |

#### 关键字

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `["forall"]` | `@keyword.repeat` | 全称量词关键字 |
| `(pragma)` | `@keyword.directive` | LANGUAGE pragma |
| `["if" "then" "else" "case" "of"]` | `@keyword.conditional` | 条件关键字 |
| `["import" "qualified" "module"]` | `@keyword.import` | 导入关键字 |
| `["where" "let" "in" "class" "instance" "pattern" "data" "newtype" "family" "type" "as" "hiding" "deriving" "via" "stock" "anyclass" "do" "mdo" "rec" "infix" "infixl" "infixr"]` | `@keyword` | 通用关键字 |

#### 运算符

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `[(operator) (constructor_operator) (all_names) (wildcard) "." ".." "=" "\|" "::" "=>" "->" "<-" "\\" "\`" "@"]` | `@operator` | 运算符 |

#### 模块

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(module (module_id) @module)` | `@module` | 模块名 |

#### 函数定义

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(decl [name: (variable) @function names: (binding_list (variable) @function)])` | `@function` | 顶层函数/值定义名 |
| `(decl/bind name: (variable) @variable)` | `@variable` | 简单 bind 绑定默认为变量 |

#### 函数 vs 变量消歧（高级模式）

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(decl/signature name: (variable) @variable type: (type))` | `@variable` | 简单类型签名视为变量 |
| `(decl/signature name: (variable) @function type: (type/apply constructor: (name) @_type) (#eq? @_type "IO"))` | `@function` | IO 类型签名视为函数 |
| `(decl/bind name: (variable) @function (match expression: (expression/lambda)))` | `@function` | bind 右侧为 lambda 则视为函数 |
| `(decl/bind name: (variable) @function (#eq? @function "main"))` | `@function` | `main` 始终视为函数 |

#### 函数调用

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(view_pattern [(expression/variable) @function.call (expression/qualified (variable) @function.call)])` | `@function.call` | view pattern 中的函数调用 |
| `(infix [(variable) @function.call (qualified ((module) @module (variable) @function.call))] . (operator))` | `@function.call` | 中缀位置的函数调用 |
| `([(expression/variable) @function.call] . (operator) @_op (#any-of? @_op "$" "<$>" ">>=" "=<<"))` | `@function.call` | 应用运算符前的函数调用 |
| `(apply [(expression/variable) @function.call (expression/qualified (variable) @function.call)])` | `@function.call` | 函数应用表达式 |

#### 函数组合

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `([(expression/variable) @function] . (operator) @_op (#any-of? @_op "." ">>>" "***" ">=>" "<=<"))` | `@function` | 函数组合运算符前后均为函数 |

#### 类型

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(name)` | `@type` | 类型名（大写开头） |
| `(type/star)` | `@type` | `*` kind |
| `(variable)` | `@type` | 类型变量 |
| `(constructor)` | `@constructor` | 构造器 |
| `((constructor) @boolean (#any-of? @boolean "True" "False"))` | `@boolean` | 布尔值 True/False |
| `((variable) @boolean (#eq? @boolean "otherwise"))` | `@boolean` | otherwise (= True) |

#### QuasiQuote

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(quoter)` | `@function.call` | QuasiQuote 引用器 |
| `(quasiquote [(quoter) @_name (_ (variable) @_name)] (#eq? @_name "qq") (quasiquote_body))` | `@string` | qq quasi-quote 视为字符串 |
| `(quasiquote (_ (module) @module . (variable) @function.call))` | `@function.call` / `@module` | 限定名的 quasi-quoter |

#### 异常处理

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `((variable) @keyword.exception (#any-of? @keyword.exception "error" "undefined" "try" "tryJust" ...))` | `@keyword.exception` | 异常处理函数名（error, undefined, try, catch, throw, bracket 等） |

#### 调试

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `((variable) @keyword.debug (#any-of? @keyword.debug "trace" "traceId" "traceShow" ...))` | `@keyword.debug` | 调试函数名（trace 系列） |

#### 字段

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(field_name (variable) @variable.member)` | `@variable.member` | record 字段名 |
| `(import_name (name) . (children (variable) @variable.member))` | `@variable.member` | 导入的子名 |

#### 拼写检查

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(comment)` | `@spell` | 注释进行拼写检查 |

### 2.2 injections.scm (77 行)

| S-表达式 | 注入语言 | 说明 |
|----------|----------|------|
| `(quasiquote (quoter) @injection.language (quasiquote_body) @injection.content)` | 动态（由 quoter 决定） | 通用 quasi-quote 语言注入 |
| `((comment) @injection.content (#set! injection.language "comment"))` | `comment` | 注释注入 |
| `(quasiquote (quoter) @_name (#any-of? @_name "cassius" "lucius") (quasiquote_body) @injection.content)` | `css` | Shakespeare CSS (Cassius/Lucius) |
| `(quasiquote (quoter) @_name (#any-of? @_name "shamlet" "xshamlet" "hamlet" "xhamlet" "ihamlet") (quasiquote_body) @injection.content)` | `html` | Shakespeare HTML (Hamlet) |
| `(quasiquote (quoter) @_name (#any-of? @_name "js" "julius") (quasiquote_body) @injection.content)` | `javascript` | Shakespeare JS (Julius) |
| `(quasiquote (quoter) @_name (#any-of? @_name "tsc" "tscJSX") (quasiquote_body) @injection.content)` | `typescript` | TypeScript quasi-quoter |
| `(quasiquote (quoter) @_name (#eq? @_name "hsx") (quasiquote_body) @injection.content)` | `html` | HSX (Haskell JSX) |
| `(quasiquote (quoter) @_name (#eq? @_name "aesonQQ") (quasiquote_body) @injection.content)` | `json` | aeson QQ JSON |
| `(quasiquote (quoter) @injection.language (#eq? @injection.language "sql") (quasiquote_body) @injection.content)` | `sql` | SQL quasi-quoter |
| `(quasiquote (quoter) @_name (#any-of? @_name "persistUpperCase" "persistLowerCase" "persistWith") (quasiquote_body) @injection.content)` | `haskell_persistent` | Persistent 模板 |

### 2.3 locals.scm (5 行)

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(signature name: (variable))` | `@local.definition` | 类型签名中的名称定义 |
| `(function name: (variable))` | `@local.definition` | 函数定义名 |
| `(pattern/variable)` | `@local.definition` | 模式中的变量绑定 |
| `(expression/variable)` | `@local.reference` | 表达式中的变量引用 |

**注意：** Haskell 的 locals.scm 非常简洁，未定义显式的 `@local.scope`，依赖 tree-sitter 的隐式作用域推断。

---

## 3. 结构化提取要点

### 3.1 函数定义提取

**核心节点：** `decl/function` 和 `decl/bind`

提取路径：
- 函数名：`name` 字段 → `(variable)` 节点
- 函数参数：`patterns` 字段 → `(patterns)` → 内含 `(pattern/variable)` 等
- 函数体：`match` 字段 → `(match)` → `expression` 字段

**关键判定规则（来自 highlights.scm）：**
1. `decl/function` 的 `name` 始终为 `@function`
2. `decl/bind` 默认为 `@variable`，但在以下条件时为 `@function`：
   - 右侧为 lambda 表达式
   - 名称前有 IO 类型签名
   - 名称前有量化类型签名（含函数箭头）
   - 名称为 `main`
   - 紧跟在带量化类型的 `decl/signature` 后且名称匹配
3. `decl/signature` 默认为 `@variable`（简单类型），但以下条件为 `@function`：
   - 类型涉及 `IO` 构造器
   - 类型为 `quantified_type`（如含 `->`）

### 3.2 模块和导入提取

**模块定义：**
- 节点：`module`，字段 `module_id`

**导入：**
- 节点：`import`
- 字段 `module` → 模块名
- 字段 `alias` → 别名（`as` 关键字后）
- 字段 `names` → `(import_names)` → `(import_name)` 列表
- 字段 `package` → 包名（`from` 关键字后）

### 3.3 类型 class/instance 提取

**Type Class 声明：**
- 节点：`class` (属于 `declaration`)
- 字段：`context` (约束), `name` (name/variable), `fundeps` (函数依赖), `class_decl`

**Instance 声明：**
- 节点：`instance` / `deriving_instance`
- 字段：`context`, `name` (name), `instance_decl`

### 3.4 注释和文档提取

- 普通注释：`(comment)` → `@comment`
- Haddock 文档：`(haddock)` → `@comment.documentation`
- Pragma：`(pragma)` → `@keyword.directive`

### 3.5 特殊构造

**QuasiQuote：** 节点 `(quasiquote)`，字段 `(quoter)` + `(quasiquote_body)`。通过 injections.scm 支持多种嵌入语言。

**Template Haskell：** `(splice)` 节点用于 Template Haskell splice。

**Record：** `(record)` 节点用于 record 构造/更新，`(field_name)` 用于字段名提取。

# Erlang Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

---

## 1. AST 节点类型概览

根节点：`source_file`，字段 `forms_only`（包含 `_form` 列表）和 `exprs`（包含 `_expr` 列表或 `.` 分隔符）。

### 1.1 表单节点 (_form)

`_form` 是抽象类型，包含：

| 子类型 | 说明 |
|--------|------|
| `_preprocessor_directive` | 预处理器指令（子类型见下） |
| `behaviour_attribute` | behaviour 声明，字段 `name` (_name) |
| `callback` | callback 声明，字段 `fun` (_name), `module` (module), `sigs` (type_sig 列表) |
| `compile_options_attribute` | compile 属性，字段 `options` (_expr) |
| `deprecated_attribute` | deprecated 属性，字段 `attr` (_deprecated_details) |
| `export_attribute` | export 声明，字段 `funs` (fa 列表) |
| `export_type_attribute` | export_type 声明，字段 `types` (fa 列表) |
| `feature_attribute` | feature 声明，字段 `feature` (_expr), `flag` (_expr) |
| `file_attribute` | file 属性，字段 `original_file` (string), `original_line` (integer) |
| `fun_decl` | 函数声明，字段 `clause` (_function_or_macro_clause) |
| `import_attribute` | import 声明，字段 `module` (_name), `funs` (fa 列表) |
| `module_attribute` | module 声明，字段 `name` (_name) |
| `nominal` | nominal 类型，字段 `name` (type_name), `ty` (_expr) |
| `opaque` | opaque 类型，字段 `name` (type_name), `ty` (_expr) |
| `optional_callbacks_attribute` | optional_callbacks 属性，字段 `callbacks` (fa 列表) |
| `record_decl` | record 声明，字段 `name` (_name), `fields` (record_field 列表) |
| `shebang` | shebang 行 |
| `spec` | spec 声明，字段 `fun` (_name), `module` (module), `sigs` (type_sig 列表) |
| `ssr_definition` | SSR 定义 |
| `type_alias` | type 别名，字段 `name` (type_name), `ty` (_expr) |
| `wild_attribute` | 通用属性，字段 `name` (attr_name), `value` (_expr) |

### 1.2 预处理器指令 (_preprocessor_directive)

| 子类型 | 说明 |
|--------|------|
| `pp_define` | 宏定义，字段 `lhs` (macro_lhs), `replacement` (_macro_def_replacement) |
| `pp_elif` | elif 条件，字段 `cond` (_expr) |
| `pp_else` | else 分支 |
| `pp_endif` | endif 结束 |
| `pp_if` | if 条件，字段 `cond` (_expr) |
| `pp_ifdef` | ifdef 条件，字段 `name` (_macro_name) |
| `pp_ifndef` | ifndef 条件，字段 `name` (_macro_name) |
| `pp_include` | include 包含，字段 `file` (_include_detail 列表) |
| `pp_include_lib` | include_lib 包含，字段 `file` (_include_detail 列表) |
| `pp_undef` | undef 取消定义，字段 `name` (_macro_name) |

### 1.3 表达式节点 (_expr)

`_expr` 是抽象类型，包含：

| 子类型 | 说明 |
|--------|------|
| `_expr_max` | 基本表达式（见下） |
| `ann_type` | 注解类型，字段 `var` (ann_var), `ty` (_expr) |
| `binary_op_expr` | 二元运算，字段 `lhs`, `rhs` |
| `call` | 函数调用，字段 `expr` (_expr), `args` (expr_args) |
| `catch_expr` | catch 表达式，字段 `expr` (_expr) |
| `cond_match_expr` | 条件匹配 `:=`，字段 `lhs`, `rhs` |
| `dotdotdot` | `...` 省略号（用于类型规格） |
| `map_expr` | map 表达式，字段 `fields` (map_field 列表) |
| `map_expr_update` | map 更新，字段 `expr` (_map_expr_base), `fields` (map_field 列表) |
| `match_expr` | 模式匹配 `=`，字段 `lhs`, `rhs` |
| `pipe` | 管道 `\|`，字段 `lhs`, `rhs` |
| `range_type` | 范围类型 `..`，字段 `lhs`, `rhs` |
| `record_expr` | record 表达式，字段 `name` (record_name), `fields` (record_field 列表) |
| `record_field_expr` | record 字段访问，字段 `expr` (_record_expr_base), `name` (record_name), `field` (record_field_name) |
| `record_index_expr` | record 索引，字段 `name` (record_name), `field` (record_field_name) |
| `record_update_expr` | record 更新，字段 `expr` (_record_expr_base), `name` (record_name), `fields` (record_field 列表) |
| `remote` | 远程调用 `mod:fun`，字段 `module` (remote_module), `fun` (_expr_max) |
| `unary_op_expr` | 一元运算，字段 `operand` (_expr) |

### 1.4 基本表达式 (_expr_max)

| 子类型 | 说明 |
|--------|------|
| `anonymous_fun` | 匿名函数 `fun ... end`，字段 `clauses` (fun_clause 列表) |
| `atom` | 原子 |
| `binary` | 二进制 `<<...>>`，字段 `elements` (bin_element 列表) |
| `binary_comprehension` | 二进制推导 `<<...||...>>` |
| `block_expr` | 块表达式 `begin...end`，字段 `exprs` (_expr 列表) |
| `case_expr` | case 表达式，字段 `expr` (_expr), `clauses` (_cr_clause_or_macro 列表) |
| `char` | 字符 |
| `concatables` | 字符串拼接，字段 `elems` (_concatable 列表) |
| `external_fun` | 外部函数 `fun mod:fun/arity`，字段 `module` (module), `fun` (_name), `arity` (arity) |
| `float` | 浮点数 |
| `fun_type` | 函数类型 |
| `if_expr` | if 表达式，字段 `clauses` (if_clause 列表) |
| `integer` | 整数 |
| `internal_fun` | 内部函数 `fun name/arity`，字段 `fun` (_name), `arity` (arity) |
| `list` | 列表 `[...]`，字段 `exprs` (_expr 列表) |
| `list_comprehension` | 列表推导 `[...||...]` |
| `macro_call_expr` | 宏调用 `?NAME`，字段 `name` (_macro_name), `args` (macro_call_args) |
| `macro_string` | 宏字符串 `??NAME`，字段 `name` (_macro_name) |
| `map_comprehension` | map 推导 |
| `maybe_expr` | maybe 表达式，字段 `exprs` (_expr 列表), `clauses` (_cr_clause_or_macro 列表) |
| `paren_expr` | 括号表达式，字段 `expr` (_expr) |
| `receive_expr` | receive 表达式，字段 `clauses` (_cr_clause_or_macro 列表), `after` (receive_after) |
| `string` | 字符串 |
| `try_expr` | try 表达式，字段 `exprs` (_expr 列表), `clauses` (_cr_clause_or_macro 列表), `catch` (catch_clause 列表), `after` (try_after) |
| `tuple` | 元组 `{...}`，字段 `expr` (_expr 列表) |
| `var` | 变量 |

### 1.5 函数相关节点

| 节点 | 说明 |
|------|------|
| `fun_decl` | 函数声明（顶层），字段 `clause` (_function_or_macro_clause) |
| `function_clause` | 函数子句，字段 `name` (_name), `args` (expr_args), `guard` (guard), `body` (clause_body) |
| `fun_clause` | 匿名函数子句，字段 `name` (var), `args` (expr_args), `guard` (guard), `body` (clause_body) |
| `expr_args` | 表达式参数列表，字段 `args` (_expr 列表) |
| `clause_body` | 子句体，字段 `exprs` (_expr 列表) |
| `guard` | 守卫，字段 `clauses` (guard_clause 列表) |
| `guard_clause` | 守卫子句，字段 `exprs` (_expr 列表) |

### 1.6 辅助类型

| 类型 | 说明 |
|------|------|
| `fa` | 函数/元数对，字段 `fun` (_name), `arity` (arity) |
| `arity` | 元数，字段 `value` (_arity_value) |
| `module` | 模块名，字段 `name` (_name) |
| `record_name` | record 名，字段 `name` (_name) |
| `record_field_name` | record 字段名，字段 `name` (_name) |
| `type_name` | 类型名，字段 `name` (_name), `args` (var_args) |
| `type_sig` | 类型签名，字段 `args` (expr_args), `guard` (type_guards), `ty` (_expr) |
| `macro_lhs` | 宏定义左侧，字段 `name` (_macro_name), `args` (var_args) |
| `catch_clause` | catch 子句，字段 `class` (try_class), `pat` (_catch_pat), `guard` (guard), `stack` (try_stack), `body` (clause_body) |

---

## 2. SCM 查询模式

### 2.1 highlights.scm (230 行)

#### 原始类型

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(string)` | `@string` | 字符串 |
| `(char)` | `@constant` | 字符 |
| `(integer)` | `@number` | 整数 |
| `(var)` | `@variable` | 变量 |
| `(atom)` | `@string.special.symbol` | 原子 |

#### 注释和丢弃变量

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `((var) @comment.discard (#match? @comment.discard "^_"))` | `@comment.discard` | 以 `_` 开头的变量（丢弃变量） |
| `(dotdotdot)` | `@comment.discard` | `...` 省略号 |
| `(comment)` | `@comment` | 注释 `% ...` |

#### 函数

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(fa fun: (atom) @function)` | `@function` | export/import 中的函数名 |
| `(type_name name: (atom) @function)` | `@function` | type_name 中的函数名 |
| `(call expr: (atom) @function)` | `@function` | 函数调用中的本地函数名 |
| `(function_clause name: (atom) @function)` | `@function` | 函数子句定义名 |
| `(internal_fun fun: (atom) @function)` | `@function` | 内部函数引用 `fun name/N` |
| `(binary_op_expr lhs: (atom) @function rhs: (integer))` | `@function` | 函数导出格式 `name/arity` |
| `(remote_module module: (atom) @module)` | `@module` | 远程调用的模块名 |
| `(remote fun: (atom) @function)` | `@function` | 远程调用的函数名 `mod:fun` |
| `(macro_call_expr name: (var) @constant)` | `@constant` | 宏调用 `?NAME` |
| `(macro_call_expr name: (var) @keyword.directive args: (_))` | `@keyword.directive` | 带参数的宏调用 |
| `(macro_call_expr name: (atom) @keyword.directive)` | `@keyword.directive` | atom 名的宏调用 |
| `(record_field_name name: (atom) @property)` | `@property` | record 字段名 |
| `(record_name name: (atom) @type)` | `@type` | record 名 |

#### 属性

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(module_attribute name: (atom) @module)` | `@module` | `-module(Name).` 模块名 |
| `(behaviour_attribute name: (atom) @module)` | `@module` | `-behaviour(Name).` 行为名 |
| `(import_attribute module: (atom) @module)` | `@module` | `-import(Mod).` 导入的模块名 |
| `(record_decl name: (atom) @type)` | `@type` | `-record(Name, {...}).` record 名 |
| `(record_decl name: (macro_call_expr name: (var) @constant))` | `@constant` | record 名为宏调用 |
| `(record_field name: (atom) @property)` | `@property` | record 字段定义 |
| `(spec fun: (atom) @function)` | `@function` | `-spec Name(...).` spec 函数名 |
| `(spec module: (module name: (atom) @module) fun: (atom) @function)` | `@module` / `@function` | `-spec Mod:Name(...).` 远程 spec |
| `(callback fun: (atom) @function)` | `@function` | `-callback Name(...).` callback 函数名 |
| `(wild_attribute name: (attr_name name: (atom) @keyword))` | `@keyword` | 通用属性名 `-attr(...).` |

#### 预处理器指令

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(pp_ifdef name: (_) @keyword.directive)` | `@keyword.directive` | `-ifdef(Name).` 条件编译 |
| `(pp_ifndef name: (_) @keyword.directive)` | `@keyword.directive` | `-ifndef(Name).` 条件编译 |
| `(pp_define lhs: (macro_lhs name: (var) @constant))` | `@constant` | `-define(NAME, ...).` 宏定义名 |
| `(pp_define lhs: (macro_lhs name: (_) @keyword.directive args: (var_args args: (var))))` | `@keyword.directive` | 带参数的宏定义 |

#### 保留字

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `["after" "and" "band" "begin" "behavior" "behaviour" "bnot" "bor" "bsl" "bsr" "bxor" "callback" "case" "catch" "compile" "define" "div" "elif" "else" "end" "endif" "export" "export_type" "file" "fun" "if" "ifdef" "ifndef" "import" "include" "include_lib" "module" "of" "opaque" "optional_callbacks" "or" "receive" "record" "spec" "try" "type" "undef" "unit" "when" "xor"]` | `@keyword` | 保留关键字 |
| `["andalso" "orelse"]` | `@keyword.operator` | 短路逻辑运算符 |

#### 标点符号

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `["," "." ";"]` | `@punctuation.delimiter` | 分隔符 |
| `["(" ")" "{" "}" "[" "]" "<<" ">>"]` | `@punctuation.bracket` | 括号 |

#### 运算符

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `["!" "->" "<-" "#" "::" "\|" ":" "=" "\|\|" "+" "-" "bnot" "not" "/" "*" "div" "rem" "band" "and" "+" "-" "bor" "bxor" "bsl" "bsr" "or" "xor" "++" "--" "==" "/=" "=<" "<" ">=" ">" "=:=" "=/="]` | `@operator` | 所有运算符 |

### 2.2 injections.scm

**无文件。** Erlang grammar 不提供 injections.scm。Erlang 没有内嵌语言注入需求。

---

## 3. 结构化提取要点

### 3.1 函数定义提取

**函数子句结构：**
- 顶层节点：`fun_decl` → `function_clause`
- 函数名：`name` 字段 → `(atom)` 节点
- 参数：`args` 字段 → `(expr_args)` → `(args)` 列表中的 `_expr` 子节点
- 守卫：`guard` 字段 → `(guard)` → `(guard_clause)` 列表
- 函数体：`body` 字段 → `(clause_body)` → `(exprs)` 列表

**同一函数多个子句：** 多个 `fun_decl` 可共享相同的 `function_clause.name`，组成同一函数的不同子句。

**匿名函数：**
- 节点：`anonymous_fun` → `fun_clause` 列表
- 可选名称绑定：`name` 字段 `(var)`

**函数导出格式 `name/arity`：**
- `fa` 节点：字段 `fun` (atom 或 _name), `arity` (arity → _arity_value)
- `binary_op_expr` 中 `lhs` 为 `(atom)` + `rhs` 为 `(integer)` 也表示函数/元数

### 3.2 模块系统提取

**模块声明：**
- `-module(Name).` → `module_attribute`，字段 `name` → `(atom)`

**导入：**
- `-import(Mod, [f1/1, f2/2]).` → `import_attribute`，字段 `module` → `(atom)`, `funs` → `fa` 列表

**导出：**
- `-export([f1/1, f2/2]).` → `export_attribute`，字段 `funs` → `fa` 列表
- `-export_type([t1/0]).` → `export_type_attribute`

**远程调用：**
- `mod:fun(Args)` → `call` 节点，`expr` 为 `remote`
- `remote` 字段 `module` → `remote_module` → `(atom)`, `fun` → `(atom)`

### 3.3 Record 和 Map 提取

**Record 定义：**
- `-record(Name, {Field1 = Default, Field2}).` → `record_decl`
- 字段：`fields` 列表中的 `record_field`，字段 `name` → `_name`, `expr` (可选默认值)

**Record 使用：**
- 创建：`#Name{field1 = Val}` → `record_expr`
- 访问：`Rec#Name.field` → `record_field_expr`
- 索引：`#Name.field` → `record_index_expr`
- 更新：`Rec#Name{field = NewVal}` → `record_update_expr`

**Map：**
- 创建：`#{key => val}` → `map_expr`
- 更新：`Map#{key := val}` → `map_expr_update`
- 推导：`#{K => V || ...}` → `map_comprehension`

### 3.4 类型系统提取

**Type 声明：**
- `-type Name() :: Type.` → `type_alias`，字段 `name` (type_name), `ty` (_expr)
- `-opaque Name() :: Type.` → `opaque`
- `-nominal Name() :: Type.` → `nominal`

**Spec 声明：**
- `-spec Name(ArgTypes) -> ReturnType.` → `spec`，字段 `fun` (_name), `sigs` (type_sig 列表)
- 远程 spec：`-spec Mod:Name(...) -> ...`，字段 `module` (module)

**Callback：**
- `-callback Name(ArgTypes) -> ReturnType.` → `callback`

**类型表达式：** 类型使用 `_expr` 节点表示，包括 `ann_type`, `fun_type`, `range_type`, `pipe` 等。

### 3.5 预处理器提取

**宏定义：**
- `-define(NAME, Replacement).` → `pp_define`
- 带参数：`-define(NAME(X, Y), ...).` → `macro_lhs` 字段 `args` (var_args)
- 宏调用：`?NAME` → `macro_call_expr`，字段 `name` (_macro_name)
- 宏字符串：`??NAME` → `macro_string`

**条件编译：**
- `-ifdef(Name).` / `-ifndef(Name).` → `pp_ifdef` / `pp_ifndef`
- `-if(Expr).` / `-elif(Expr).` → `pp_if` / `pp_elif`
- `-else.` → `pp_else`
- `-endif.` → `pp_endif`

**文件包含：**
- `-include("file.hrl").` → `pp_include`
- `-include_lib("app/file.hrl").` → `pp_include_lib`

### 3.6 OTP 行为模式提取

**行为声明：**
- `-behaviour(gen_server).` → `behaviour_attribute`
- `-callback init(Args) -> Result.` → `callback`

**Spec 和 Callback 可用于提取行为接口定义。**

### 3.7 异常处理提取

**Try 表达式：**
- `try ... catch Class:Reason:Stack -> ... after ... end` → `try_expr`
- 字段：`exprs` (try 体), `clauses` (of 子句), `catch` (catch_clause 列表), `after` (try_after)
- `catch_clause`：字段 `class` (try_class), `pat` (_catch_pat), `guard`, `stack` (try_stack), `body` (clause_body)

**Catch 表达式：**
- `catch Expr` → `catch_expr`，字段 `expr`

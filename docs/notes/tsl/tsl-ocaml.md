# OCaml Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

---

## 1. AST 节点类型概览

OCaml grammar 包含三个子语法：`ocaml`（实现 .ml）、`interface`（接口 .mli）、`type`（类型定义）。

### 1.1 实现文件 (.ml)

根节点：`compilation_unit`，字段 `forms_only` 包含 `_structure_item` 列表。

#### 模式层次

| 抽象类型 | 包含子类型 |
|----------|-----------|
| `_binding_pattern` | `_effect_binding_pattern`, `alias_pattern`, `cons_pattern`, `effect_pattern`, `exception_pattern`, `or_pattern`, `range_pattern`, `tuple_pattern` |
| `_effect_binding_pattern` | `lazy_pattern`, `module_pattern`, `record_pattern`, `signature_pattern`, `tuple_pattern`, `type_constraint`, `value_pattern`, `variant_pattern` |
| `_pattern` | `_binding_pattern`, `lazy_pattern`, `record_pattern`, `tuple_pattern`, `value_pattern`, `variant_pattern` |
| `_effect_pattern` | `effect_pattern`, `exception_pattern` |

#### 表达式层次

`_expression` 抽象类型包含：

| 子类型 | 说明 |
|--------|------|
| `application_expression` | 函数应用 (字段 `function`, `argument`) |
| `array_expression` | 数组表达式 `[|...|]` |
| `assign_expression` | 赋值 `<-` |
| `batch_expression` | 顺序表达式 `;;` |
| `begin_expression` | begin...end 块 |
| `bracket_expression` | 括号表达式 |
| `class_expression` | class 表达式 |
| `coerce_expression` | 类型强制转换 `:>` |
| `extension_expression` | 扩展节点 `[%%...]` |
| `for_expression` | for 循环 |
| `fun_expression` | fun 匿名函数 |
| `function_expression` | function 模式匹配 |
| `if_expression` | if 条件 |
| `indexing_expression` | 索引表达式 `.()` |
| `infix_expression` | 中缀运算 |
| `let_expression` | let 绑定 |
| `list_expression` | 列表表达式 |
| `match_expression` | match 模式匹配 |
| `mutation_expression` | 可变字段更新 |
| `new_expression` | new 对象创建 |
| `object_expression` | object 表达式 |
| `open_expression` | open 表达式 |
| `paren_expression` | 括号表达式 |
| `prefix_expression` | 前缀运算 |
| `record_expression` | record 表达式 |
| `record_update_expression` | record 更新 |
| `sequence_expression` | 顺序 `;` |
| `set_expression` | set 表达式 |
| `try_expression` | try 异常处理 |
| `tuple_expression` | 元组表达式 |
| `type_constraint` | 类型约束 `:` |
| `value_name` | 值名（作为表达式） |
| `value_path` | 值路径 `M.x` |
| `variant_expression` | 构造器 `A` |
| `while_expression` | while 循环 |

#### 模块系统

| 节点 | 说明 |
|------|------|
| `module_definition` | 模块定义 |
| `module_binding` | 模块绑定，字段 `module_name`, `module_type`, `module_expression` |
| `functor` | 函子定义 |
| `structure` | 结构体 |
| `include_module` | include 模块 |
| `open_module` | open 模块 |
| `module_path` | 模块路径 |
| `module_name` | 模块名标识符 |
| `module_type_definition` | 模块类型定义 |
| `module_type_name` | 模块类型名 |
| `module_type_path` | 模块类型路径 |

#### 类型系统

| 节点 | 说明 |
|------|------|
| `type_definition` | 类型定义 |
| `type_binding` | 类型绑定，字段 `type_constructor`, `type_params`, `type_equation` |
| `variant_declaration` | 变体声明 |
| `record_declaration` | record 声明 |
| `polymorphic_variant_type` | 多态变体类型 |
| `object_type` | 对象类型 |
| `constructor_declaration` | 构造器声明，字段 `constructor_name`, `constructor_arguments` |
| `field_declaration` | 字段声明，字段 `field_name`, `field_type` |
| `type_constructor` | 类型构造器 |
| `type_variable` | 类型变量 `'a` |

#### 类系统

| 节点 | 说明 |
|------|------|
| `class_definition` | class 定义 |
| `class_binding` | class 绑定，字段 `class_name`, `class_type`, `class_expression` |
| `class_type_definition` | class type 定义 |
| `method_definition` | 方法定义 |
| `method_name` | 方法名 |
| `instance_variable_definition` | 实例变量定义 |
| `instance_variable_name` | 实例变量名 |

### 1.2 接口文件 (.mli)

根节点：`compilation_unit`，字段 `forms_only` 包含 `_signature_item` 列表。

**与实现文件的关键区别：**

| 实现文件 (.ml) | 接口文件 (.mli) |
|----------------|-----------------|
| `value_definition` | `value_specification` |
| `method_definition` | `method_specification` |
| `include_module` | `include_module_type` |
| `_structure_item` | `_signature_item` |
| `module_expression` | `module_type` |

`_signature_item` 包含：`value_specification`, `type_definition`, `exception_definition`, `module_definition`, `module_type_definition`, `open_module`, `include_module_type`, `class_description`, `class_type_description`, `external`, `type_extension`, `extension`, `item_extension`, `attribute`, `item_attribute`, `floating_attribute`, `comment`

**`value_specification`** 节点：字段 `value_name`, 类型注解。用于声明值的外部可见类型。

---

## 2. SCM 查询模式

### 2.1 highlights.scm (149 行)

#### 标点符号

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `["," "." ";" ":" "=" "\|" "~" "?" "+" "-" "!" ">" "&" "->" ";;" ":>" "+=" ":=" ".."]` | `@punctuation.delimiter` | 分隔符 |
| `["(" ")" "[" "]" "{" "}" "[\|" "\|]" "[<" "[>"]` | `@punctuation.bracket` | 括号 |
| `(object_type ["<" ">"] @punctuation.bracket)` | `@punctuation.bracket` | 对象类型尖括号 |
| `"%"` | `@punctuation.special` | 特殊标点 |
| `(attribute ["[@" "]"] @punctuation.special)` | `@punctuation.special` | 属性标点 |
| `(item_attribute ["[@@" "]"] @punctuation.special)` | `@punctuation.special` | 项级属性标点 |
| `(floating_attribute ["[@@@" "]"] @punctuation.special)` | `@punctuation.special` | 浮动属性标点 |
| `(extension ["[%" "]"] @punctuation.special)` | `@punctuation.special` | 扩展标点 |
| `(item_extension ["[%%" "]"] @punctuation.special)` | `@punctuation.special` | 项级扩展标点 |
| `(quoted_extension ["{%" "}"] @punctuation.special)` | `@punctuation.special` | 引用扩展标点 |
| `(quoted_item_extension ["{%%" "}"] @punctuation.special)` | `@punctuation.special` | 引用项级扩展标点 |

#### 关键字

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `["and" "as" "assert" "begin" "class" "constraint" "do" "done" "downto" "effect" "else" "end" "exception" "external" "for" "fun" "function" "functor" "if" "in" "include" "inherit" "initializer" "lazy" "let" "match" "method" "module" "mutable" "new" "nonrec" "object" "of" "open" "private" "rec" "sig" "struct" "then" "to" "try" "type" "val" "virtual" "when" "while" "with"]` | `@keyword` | 通用关键字（含 effect 关键字） |

#### 运算符

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `[(prefix_operator) (sign_operator) (pow_operator) (mult_operator) (add_operator) (concat_operator) (rel_operator) (and_operator) (or_operator) (assign_operator) (hash_operator) (indexing_operator) (let_operator) (let_and_operator) (match_operator)]` | `@operator` | 类型化运算符 |
| `(match_expression (match_operator) @keyword)` | `@keyword` | match 运算符作为关键字 |
| `(value_definition [(let_operator) (let_and_operator)] @keyword)` | `@keyword` | let 运算符作为关键字 |
| `["*" "#" "::" "<-"]` | `@operator` | 额外运算符 |

#### 常量

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(boolean)` | `@constant` | 布尔值 |
| `[(number) (signed_number)]` | `@number` | 数字 |
| `[(string) (character)]` | `@string` | 字符串和字符 |
| `(quoted_string "{" @string "}" @string)` | `@string` | 引用字符串 `{id|...|id}` |
| `(escape_sequence)` | `@escape` | 转义序列 |
| `(conversion_specification)` | `@string.special` | 格式化转换说明 `%d` 等 |

#### 变量

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `[(value_name) (type_variable)]` | `@variable` | 值名和类型变量 |
| `(value_pattern)` | `@variable.parameter` | 值模式（参数绑定） |

#### 属性

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `[(label_name) (field_name) (instance_variable_name)]` | `@property` | 属性名 |

#### 函数

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(let_binding pattern: (value_name) @function (parameter))` | `@function` | let 绑定中有参数的为函数 |
| `(let_binding pattern: (value_name) @function body: [(fun_expression) (function_expression)])` | `@function` | let 绑定中 body 为 fun/function |
| `(value_specification (value_name) @function)` | `@function` | .mli 中的值声明 |
| `(external (value_name) @function)` | `@function` | external 声明 |
| `(method_name)` | `@function.method` | 方法名 |
| `(application_expression function: (value_path (value_name) @function))` | `@function` | 函数应用中的被调函数 |
| `(infix_expression left: (value_path (value_name) @function) operator: (concat_operator) @operator (#eq? @operator "@@"))` | `@function` | `@@` 管道前函数 |
| `(infix_expression operator: (rel_operator) @operator right: (value_path (value_name) @function) (#eq? @operator "\|>"))` | `@function` | `\|>` 管道后函数 |
| `((value_name) @function.builtin (#match? @function.builtin "^(raise(_notrace)?\|failwith\|invalid_arg)$"))` | `@function.builtin` | 内置异常函数 |

#### 类型

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `[(class_name) (class_type_name) (type_constructor)]` | `@type` | 类型构造器/class 名 |
| `((type_constructor) @type.builtin (#match? @type.builtin "^(int\|char\|bytes\|string\|float\|bool\|unit\|exn\|array\|list\|option\|int32\|int64\|nativeint\|format6\|lazy_t)$"))` | `@type.builtin` | 内置类型 |
| `[(constructor_name) (tag)]` | `@constructor` | 构造器和多态变体 tag |

#### 模块

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `[(module_name) (module_type_name)]` | `@module` | 模块名和模块类型名 |

#### 属性/注释

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(attribute_id)` | `@tag` | 属性标识符 |
| `[(comment) (line_number_directive) (directive) (shebang)]` | `@comment` | 注释和指令 |

### 2.2 locals.scm (25 行)

#### 作用域

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(let_binding)` | `@local.scope` | let 绑定作用域 |
| `(class_binding)` | `@local.scope` | class 绑定作用域 |
| `(class_function)` | `@local.scope` | class 函数作用域 |
| `(method_definition)` | `@local.scope` | 方法定义作用域 |
| `(fun_expression)` | `@local.scope` | fun 匿名函数作用域 |
| `(object_expression)` | `@local.scope` | object 表达式作用域 |
| `(for_expression)` | `@local.scope` | for 循环作用域 |
| `(match_case)` | `@local.scope` | match case 作用域 |
| `(attribute_payload)` | `@local.scope` | 属性载荷作用域 |

#### 定义和引用

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(value_pattern)` | `@local.definition` | 值模式定义 |
| `(value_path . (value_name) @local.reference)` | `@local.reference` | 值路径引用（仅路径的第一个名称） |

### 2.3 tags.scm (171 行)

#### 模块

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(module_definition (module_binding (module_name) @name))` | `@definition.module` | 模块定义 |
| `(module_path (module_name) @name)` | `@reference.module` | 模块路径引用 |
| `(extended_module_path (module_name) @name)` | `@reference.module` | 扩展模块路径引用 |
| `(module_type_definition (module_type_name) @name)` | `@definition.interface` | 模块类型定义 |
| `(module_type_path (module_type_name) @name)` | `@reference.implementation` | 模块类型引用 |

**文档注释提取：** 上述定义模式前方可选 `(comment)? @doc`，并使用 `#strip!` 去除 `(**...*)` 边界。

#### 类

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(class_definition (class_binding (class_name) @name))` | `@definition.class` | class 定义 |
| `(class_type_definition (class_type_binding (class_type_name) @name))` | `@definition.class` | class type 定义 |
| `[(class_path (class_name) @name) (class_type_path (class_type_name) @name)]` | `@reference.class` | class 路径引用 |
| `(method_definition (method_name) @name)` | `@definition.method` | 方法定义 |
| `(method_invocation (method_name) @name)` | `@reference.call` | 方法调用引用 |

#### 类型

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(type_definition (type_binding name: [(type_constructor) @name (type_constructor_path (type_constructor) @name)]))` | `@definition.type` | 类型定义 |
| `(type_constructor_path (type_constructor) @name)` | `@reference.type` | 类型构造器引用 |
| `(constructor_declaration (constructor_name) @name)` | `@definition.enum_variant` | 构造器声明 |
| `(tag_specification (tag) @name)` | `@definition.enum_variant` | 多态变体 tag 声明 |
| `(constructor_path (constructor_name) @name)` | `@reference.enum_variant` | 构造器引用 |
| `(tag) @name` | `@reference.enum_variant` | 多态变体 tag 引用 |
| `(field_declaration (field_name) @name)` | `@definition.field` | 字段声明 |
| `(field_path (field_name) @name)` | `@reference.field` | 字段引用 |

#### 函数

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(value_definition (let_binding pattern: (value_name) @name (parameter)))` | `@definition.function` | 有参数的值定义 |
| `(value_definition (let_binding pattern: (value_name) @name body: [(fun_expression) (function_expression)]))` | `@definition.function` | body 为 fun/function 的值定义 |
| `(external (value_name) @name)` | `@definition.function` | external 定义 |
| `(application_expression function: (value_path (value_name) @name))` | `@reference.call` | 函数调用引用 |
| `(infix_expression left: (value_path (value_name) @name) operator: (concat_operator) @reference.call (#eq? @reference.call "@@"))` | `@reference.call` | `@@` 前函数调用 |
| `(infix_expression operator: (rel_operator) @reference.call right: (value_path (value_name) @name) (#eq? @reference.call "\|>"))` | `@reference.call` | `\|>` 后函数调用 |

#### 运算符

| S-表达式 | 捕获名 | 说明 |
|----------|--------|------|
| `(value_definition (let_binding pattern: (parenthesized_operator (_) @name) (parameter)))` | `@definition.operator` | 有参数的运算符定义 |
| `(value_definition (let_binding pattern: (parenthesized_operator (_) @name) body: [(fun_expression) (function_expression)]))` | `@definition.operator` | body 为 fun/function 的运算符定义 |
| `(application_expression function: (value_path (parenthesized_operator (_) @name)))` | `@reference.call` | 运算符函数调用 |
| `(prefix_expression operator: (prefix_operator) @name)` | `@reference.call` | 前缀运算符调用 |
| `(hash_expression operator: (hash_operator) @name)` | `@reference.call` | hash 运算符调用 |
| `(infix_expression operator: (_) @name)` | `@reference.call` | 中缀运算符调用 |
| `(indexing_operator_path (indexing_operator) @name)` | `@reference.call` | 索引运算符调用 |
| `(value_definition [(let_operator) (let_and_operator)] @name)` | `@reference.call` | let 运算符调用 |
| `(match_expression (match_operator) @name)` | `@reference.call` | match 运算符调用 |

---

## 3. 结构化提取要点

### 3.1 函数定义提取

**实现文件 (.ml) 中的函数：**
- 节点：`value_definition` → `let_binding`
- 判定条件（来自 highlights.scm）：
  1. `let_binding` 中有 `parameter` 子节点 → 函数
  2. `let_binding` 中 `body` 为 `fun_expression` 或 `function_expression` → 函数
- 函数名：`pattern` 字段中的 `value_name`
- 函数参数：`parameter` 子节点
- 函数体：`body` 字段

**接口文件 (.mli) 中的函数声明：**
- 节点：`value_specification`
- 函数名：`value_name` 字段
- 类型信息包含在类型注解中

**External 函数：**
- 节点：`external`
- 函数名：`value_name` 字段

### 3.2 模块系统提取

**模块定义：**
- 节点：`module_definition` → `module_binding`
- 名称：`module_name` 字段
- 签名：`module_type` 字段
- 实现：`module_expression` 字段（可为 `structure`, `functor` 等）

**函子：**
- `functor` 节点，含参数和返回模块类型

**Open/Include：**
- `open_module`: 模块引用
- `include_module` / `include_module_type`: 模块引用

### 3.3 类型定义提取

- 节点：`type_definition` → `type_binding`
- 类型名：`type_constructor` 或 `type_constructor_path` → `type_constructor`
- 类型参数：`type_params` 字段
- 变体构造器：`variant_declaration` → `constructor_declaration`（字段 `constructor_name`, `constructor_arguments`）
- Record 字段：`record_declaration` → `field_declaration`（字段 `field_name`, `field_type`）
- 多态变体：`polymorphic_variant_type` 中的 `tag_specification`

### 3.4 类系统提取

- 类定义：`class_definition` → `class_binding`（字段 `class_name`）
- 类类型：`class_type_definition` → `class_type_binding`
- 方法：`method_definition`（字段 `method_name`）
- 实例变量：`instance_variable_definition`（字段 `instance_variable_name`）

### 3.5 注释提取

- 普通注释：`(comment)` → `@comment`
- 行号指令：`(line_number_directive)` → `@comment`
- 编译器指令：`(directive)` → `@comment`
- Shebang：`(shebang)` → `@comment`
- 文档注释（tags.scm）：使用 `(comment)? @doc` 前置捕获，并用 `#strip!` 去除 `(**` `*)` 边界

### 3.6 模式匹配提取

- `match_expression`：字段 `expression`（被匹配值），子节点 `match_case`
- `match_case`：字段 `pattern` 和 `body`
- `function_expression`：直接包含 `match_case` 列表
- 模式类型涵盖：`value_pattern`, `variant_pattern`, `record_pattern`, `tuple_pattern`, `cons_pattern`, `or_pattern`, `alias_pattern`, `lazy_pattern`, `exception_pattern`, `range_pattern`

### 3.7 属性系统提取

- `attribute`：`[@...]` 节点级属性
- `item_attribute`：`[@@...]` 项级属性
- `floating_attribute`：`[@@@...]` 浮动属性
- `extension`：`[%...]` 扩展
- `item_extension`：`[%%...]` 项级扩展
- `quoted_extension`：`{%...}` 引用扩展
- 属性名通过 `attribute_id` 提取

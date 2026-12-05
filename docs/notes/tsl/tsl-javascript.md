# JavaScript Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: JavaScript
- **文件扩展名**: `.js`, `.mjs`, `.cjs`, `.jsx`
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-javascript
- **TSLP 版本**: 0.25.0

## AST 节点类型 (node-types.json)

### 抽象类型层级 (Supertypes)

| 抽象类型 | 子类型 |
|----------|--------|
| `declaration` | `class_declaration`, `function_declaration`, `generator_function_declaration`, `lexical_declaration`, `using_declaration`, `variable_declaration` |
| `expression` | `assignment_expression`, `augmented_assignment_expression`, `await_expression`, `binary_expression`, `jsx_element`, `jsx_self_closing_element`, `new_expression`, `primary_expression`, `ternary_expression`, `unary_expression`, `update_expression`, `yield_expression` |
| `pattern` | `array_pattern`, `identifier`, `member_expression`, `object_pattern`, `rest_pattern`, `subscript_expression`, `undefined` |
| `primary_expression` | `array`, `arrow_function`, `call_expression`, `class`, `false`, `function_expression`, `generator_function`, `identifier`, `member_expression`, `meta_property`, `null`, `number`, `object`, `parenthesized_expression`, `regex`, `string`, `subscript_expression`, `super`, `template_string`, `this`, `true`, `undefined` |
| `statement` | `break_statement`, `continue_statement`, `debugger_statement`, `declaration`, `do_statement`, `empty_statement`, `export_statement`, `expression_statement`, `for_in_statement`, `for_statement`, `if_statement`, `import_statement`, `labeled_statement`, `return_statement`, `statement_block`, `switch_statement`, `throw_statement`, `try_statement`, `while_statement`, `with_statement` |

### 核心结构节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `program` | children: `hash_bang_line`, `statement` | 根节点，包含 shebang 和语句 |
| `statement_block` | children: `statement`* | 语句块，用于函数体等 |
| `class_body` | member: `class_static_block`, `field_definition`, `method_definition` | 类成员容器 |
| `formal_parameters` | children: `assignment_pattern`, `pattern` | 函数参数列表 |

### 函数/方法节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `function_declaration` | name(`identifier`), parameters(`formal_parameters`), body(`statement_block`) | 函数声明 |
| `function_expression` | name?(`identifier`), parameters(`formal_parameters`), body(`statement_block`) | 函数表达式 (匿名/具名) |
| `generator_function_declaration` | name(`identifier`), parameters(`formal_parameters`), body(`statement_block`) | Generator 函数声明 |
| `generator_function` | name?(`identifier`), parameters(`formal_parameters`), body(`statement_block`) | Generator 函数表达式 |
| `arrow_function` | parameter?(`identifier`), parameters?(`formal_parameters`), body(`expression`/`statement_block`) | 箭头函数 |
| `method_definition` | name, parameters(`formal_parameters`), body(`statement_block`), decorator* | 类方法定义 |

### 类/对象节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `class_declaration` | name(`identifier`), body(`class_body`), decorator*, child: `class_heritage`? | 类声明 |
| `class` | name?(`identifier`), body(`class_body`), decorator*, child: `class_heritage`? | 类表达式 |
| `class_heritage` | children: `expression` | extends 子句 |
| `field_definition` | property, value?(`expression`), decorator* | 类字段定义 |
| `class_static_block` | body(`statement_block`) | static 代码块 |

### 导入/导出节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `import_statement` | source(`string`), children: `import_clause`, `import_attribute` | import 语句 |
| `import_clause` | children: `identifier`, `named_imports`, `namespace_import` | import 子句 |
| `import_specifier` | name, alias? | 具名导入 `import {x as y}` |
| `named_imports` | children: `import_specifier`* | `{a, b, c}` |
| `namespace_import` | children: `identifier` | `* as foo` |
| `import_attribute` | children: `object` | `with {type: "json"}` |
| `export_statement` | declaration?, source?, value?, decorator*, child: `export_clause`/`namespace_export` | export 语句 |
| `export_clause` | children: `export_specifier`* | `export {a, b}` |
| `export_specifier` | name, alias? | 具名导出 |

### 表达式节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `call_expression` | function(`expression`/`import`), arguments(`arguments`/`template_string`), optional_chain? | 函数调用 |
| `member_expression` | object(`expression`/`import`), property(`property_identifier`/`private_property_identifier`), optional_chain? | 成员访问 `a.b` |
| `subscript_expression` | object(`expression`), index(`expression`), optional_chain? | 下标访问 `a[b]` |
| `new_expression` | constructor(`primary_expression`/`new_expression`), arguments?(`arguments`) | new 表达式 |
| `assignment_expression` | left(`pattern`), right(`expression`) | 赋值表达式 |
| `binary_expression` | left(`expression`/`private_property_identifier`), operator, right(`expression`) | 二元运算 |
| `ternary_expression` | condition, consequence, alternative | 三元表达式 |
| `await_expression` | children: `expression` | await 表达式 |
| `yield_expression` | children: `expression`? | yield 表达式 |

### 解构/模式节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `array_pattern` | children: `assignment_pattern`, `pattern` | 数组解构 `[a, b]` |
| `object_pattern` | children: `object_assignment_pattern`, `pair_pattern`, `rest_pattern`, `shorthand_property_identifier_pattern` | 对象解构 `{a, b}` |
| `assignment_pattern` | left(`pattern`), right(`expression`) | 默认值 `a = 1` |
| `rest_pattern` | children: `identifier` 等 | 剩余参数 `...args` |

### JSX 节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `jsx_element` | open_tag(`jsx_opening_element`), close_tag(`jsx_closing_element`), children: `jsx_element`, `jsx_expression`, `jsx_self_closing_element`, `jsx_text`, `html_character_reference` | JSX 元素 |
| `jsx_self_closing_element` | name, attribute*(`jsx_attribute`/`jsx_expression`) | `<Comp />` |
| `jsx_opening_element` | name, attribute* | `<Comp>` |
| `jsx_closing_element` | name | `</Comp>` |
| `jsx_attribute` | children: `property_identifier`, `string`, `jsx_expression` 等 | JSX 属性 |
| `jsx_expression` | children: `expression`, `sequence_expression`, `spread_element` | `{expr}` |
| `jsx_namespace_name` | children: `identifier`* | `ns:tag` |

### 变量声明节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `lexical_declaration` | kind(`const`/`let`), children: `variable_declarator`+ | `let`/`const` 声明 |
| `variable_declaration` | children: `variable_declarator`+ | `var` 声明 |
| `variable_declarator` | name(`identifier`/`array_pattern`/`object_pattern`), value?(`expression`) | 单个变量定义 |
| `using_declaration` | kind(`using`/`await using`), children: `variable_declarator`+ | `using` 声明 (Explicit Resource Management) |

### 注释节点

| 节点类型 | 说明 |
|----------|------|
| `comment` | 行注释或块注释 (extra node，可出现在任意位置) |
| `html_comment` | HTML 风格注释 (extra node) |

## SCM 查询模式

### highlights.scm

| 模式 | @capture | 说明 |
|------|----------|------|
| `(identifier)` | `@variable` | 所有标识符作为变量 |
| `(property_identifier)` | `@property` | 属性标识符 |
| `(function_expression name: (identifier) @function)` | `@function` | 函数表达式中的函数名 |
| `(function_declaration name: (identifier) @function)` | `@function` | 函数声明中的函数名 |
| `(method_definition name: (property_identifier) @function.method)` | `@function.method` | 类方法定义中的方法名 |
| `(pair key: (property_identifier) @function.method value: [(function_expression) (arrow_function)])` | `@function.method` | 对象字面量中值为函数的属性名 |
| `(assignment_expression left: (member_expression property: (property_identifier) @function.method) right: [(function_expression) (arrow_function)])` | `@function.method` | 赋值右侧为函数时的成员属性名 |
| `(variable_declarator name: (identifier) @function value: [(function_expression) (arrow_function)])` | `@function` | 变量声明中值为函数的变量名 |
| `(assignment_expression left: (identifier) @function right: [(function_expression) (arrow_function)])` | `@function` | 赋值右侧为函数时的标识符 |
| `(call_expression function: (identifier) @function)` | `@function` | 函数调用中的被调用标识符 |
| `(call_expression function: (member_expression property: (property_identifier) @function.method))` | `@function.method` | 方法调用中的属性名 |
| `((identifier) @constructor (#match? @constructor "^[A-Z]"))` | `@constructor` | 大写开头的标识符 (构造函数/类) |
| `([(identifier) (shorthand_property_identifier) (shorthand_property_identifier_pattern)] @constant (#match? @constant "^[A-Z_][A-Z\\d_]+$"))` | `@constant` | 全大写标识符 (常量) |
| `((identifier) @variable.builtin (#match? @variable.builtin "^(arguments\|module\|console\|window\|document)$") (#is-not? local))` | `@variable.builtin` | 内置全局变量 |
| `((identifier) @function.builtin (#eq? @function.builtin "require") (#is-not? local))` | `@function.builtin` | `require` 内置函数 |
| `(this)` | `@variable.builtin` | `this` 关键字 |
| `(super)` | `@variable.builtin` | `super` 关键字 |
| `[(true) (false) (null) (undefined)]` | `@constant.builtin` | 布尔/null/undefined 字面量 |
| `(comment)` | `@comment` | 注释 |
| `[(string) (template_string)]` | `@string` | 字符串和模板字符串 |
| `(regex)` | `@string.special` | 正则表达式字面量 |
| `(number)` | `@number` | 数字字面量 |
| `[";" (optional_chain) "." ","]` | `@punctuation.delimiter` | 标点分隔符 |
| `["-" "--" "-=" "+" "++" "+=" "*" "*=" "**" "**=" "/" "/=" "%" "%=" "<" "<=" "<<" "<<=" "=" "==" "===" "!" "!=" "!==" "=>" ">" ">=" ">>" ">>=" ">>>" ">>>=" "~" "^" "&" "|" "^=" "&=" "\|=" "&&" "\|\|" "??" "&&=" "\|\|=" "??="]` | `@operator` | 运算符 |
| `["(" ")" "[" "]" "{" "}"]` | `@punctuation.bracket` | 括号 |
| `(template_substitution "${" @punctuation.special "}" @punctuation.special)` | `@embedded` + `@punctuation.special` | 模板字符串插值 `${...}` |
| `["as" "async" "await" "break" "case" "catch" "class" "const" "continue" "debugger" "default" "delete" "do" "else" "export" "extends" "finally" "for" "from" "function" "get" "if" "import" "in" "instanceof" "let" "new" "of" "return" "set" "static" "switch" "target" "throw" "try" "typeof" "var" "void" "while" "with" "yield"]` | `@keyword` | 关键字 |

### highlights-jsx.scm

| 模式 | @capture | 说明 |
|------|----------|------|
| `(jsx_opening_element (identifier) @tag (#match? @tag "^[a-z][^.]*$"))` | `@tag` | JSX 开标签中的小写标识符 (HTML 标签) |
| `(jsx_closing_element (identifier) @tag (#match? @tag "^[a-z][^.]*$"))` | `@tag` | JSX 闭标签中的小写标识符 |
| `(jsx_self_closing_element (identifier) @tag (#match? @tag "^[a-z][^.]*$"))` | `@tag` | JSX 自闭合标签中的小写标识符 |
| `(jsx_attribute (property_identifier) @attribute)` | `@attribute` | JSX 属性名 |
| `(jsx_opening_element (["<" ">"]) @punctuation.bracket)` | `@punctuation.bracket` | JSX 开标签的 `<` 和 `>` |
| `(jsx_closing_element (["</" ">"]) @punctuation.bracket)` | `@punctuation.bracket` | JSX 闭标签的 `</` 和 `>` |
| `(jsx_self_closing_element (["<" "/>"]) @punctuation.bracket)` | `@punctuation.bracket` | JSX 自闭合标签的 `<` 和 `/>` |

### highlights-params.scm

| 模式 | @capture | 说明 |
|------|----------|------|
| `(formal_parameters (identifier) @variable.parameter)` | `@variable.parameter` | 函数参数中的简单标识符 |
| `(formal_parameters (array_pattern (identifier) @variable.parameter))` | `@variable.parameter` | 函数参数中的数组解构标识符 |
| `(formal_parameters (object_pattern [(pair_pattern value: (identifier) @variable.parameter) (shorthand_property_identifier_pattern) @variable.parameter]))` | `@variable.parameter` | 函数参数中的对象解构标识符 |

### injections.scm

| 模式 | @capture | 说明 |
|------|----------|------|
| `(call_expression function: [(identifier) @injection.language (member_expression property: (property_identifier) @injection.language)] arguments: (template_string (string_fragment) @injection.content)) (#set! injection.combined) (#set! injection.include-children)` | `@injection.language` + `@injection.content` | 标签模板字面量语言注入，根据标签名推断语言 (如 `css`...`, `html`...`) |
| `((regex_pattern) @injection.content (#set! injection.language "regex"))` | `@injection.content` | 正则表达式模式注入 regex 语言 |
| `((comment) @injection.content (#set! injection.language "jsdoc"))` | `@injection.content` | JSDoc 注释注入 jsdoc 语言 |
| `(call_expression function: ((identifier) @_name (#eq? @_name "hbs")) arguments: ((template_string) @glimmer (#offset! @glimmer 0 1 0 -1)))` | `@glimmer` | `hbs` 模板字面量注入 Glimmer/Handlebars 语言 |

### locals.scm

**作用域节点 (Scopes):**

```
[
  (statement_block)
  (function_expression)
  (arrow_function)
  (function_declaration)
  (method_definition)
] @local.scope
```

以上五种节点构成局部作用域。

**定义 (Definitions):**

| 模式 | @capture | 说明 |
|------|----------|------|
| `(pattern/identifier) @local.definition` | `@local.definition` | 模式中的标识符定义 |
| `(variable_declarator name: (identifier) @local.definition)` | `@local.definition` | 变量声明中的名称定义 |

**引用 (References):**

| 模式 | @capture | 说明 |
|------|----------|------|
| `(identifier) @local.reference` | `@local.reference` | 所有标识符引用 |

### tags.scm

**方法定义提取:**

```
(
  (comment)* @doc
  .
  (method_definition
    name: (property_identifier) @name) @definition.method
  (#not-eq? @name "constructor")
  (#strip! @doc "^[\\s\\*/]+|^[\\s\\*/]$")
  (#select-adjacent! @doc @definition.method)
)
```

- 提取类方法，排除 constructor
- 紧邻的注释作为 `@doc` 文档
- `#strip!` 清理注释标记

**类定义提取:**

```
(
  (comment)* @doc
  .
  [
    (class name: (_) @name)
    (class_declaration name: (_) @name)
  ] @definition.class
  (#strip! @doc "^[\\s\\*/]+|^[\\s\\*/]$")
  (#select-adjacent! @doc @definition.class)
)
```

- 提取 class 声明和 class 表达式

**函数定义提取:**

```
(
  (comment)* @doc
  .
  [
    (function_expression name: (identifier) @name)
    (function_declaration name: (identifier) @name)
    (generator_function name: (identifier) @name)
    (generator_function_declaration name: (identifier) @name)
  ] @definition.function
  ...
)
```

- 提取所有形式的函数定义

**变量赋值为函数:**

```
(
  (comment)* @doc
  .
  (lexical_declaration
    (variable_declarator
      name: (identifier) @name
      value: [(arrow_function) (function_expression)]) @definition.function)
  ...
)
```

- `const/let foo = function(){}` 或 `const foo = () => {}` 提取为函数定义

**赋值表达式中的函数:**

```
(assignment_expression
  left: [
    (identifier) @name
    (member_expression property: (property_identifier) @name)
  ]
  right: [(arrow_function) (function_expression)]
) @definition.function
```

**对象字面量中的函数:**

```
(pair
  key: (property_identifier) @name
  value: [(arrow_function) (function_expression)]) @definition.function
```

**函数调用引用:**

```
(
  (call_expression
    function: (identifier) @name) @reference.call
  (#not-match? @name "^(require)$")
)
```

- 排除 `require()` 调用

```
(call_expression
  function: (member_expression
    property: (property_identifier) @name)
  arguments: (_) @reference.call)
```

**类实例化引用:**

```
(new_expression constructor: (_) @name) @reference.class
```

**导出常量定义:**

```
(export_statement value: (assignment_expression left: (identifier) @name right: [
  (number) (string) (identifier) (undefined) (null)
  (new_expression) (binary_expression) (call_expression)
])) @definition.constant
```

## 结构化提取要点

### 函数/方法提取

- **函数声明**: `function_declaration` 节点，fields: `name`, `parameters`, `body`
- **函数表达式**: `function_expression` 节点，`name` 为可选
- **箭头函数**: `arrow_function` 节点，单参数时 `parameter` 字段为 `identifier`，多参数时 `parameters` 字段为 `formal_parameters`
- **Generator**: `generator_function_declaration` / `generator_function`
- **类方法**: `method_definition` 节点在 `class_body` 内，fields: `name`, `parameters`, `body`
- **tags.scm** 提取逻辑: 通过检查 `variable_declarator` 和 `assignment_expression` 的右侧是否为 `arrow_function`/`function_expression` 来识别变量形式的函数定义

### 类/接口/结构体提取

- **类声明**: `class_declaration` 节点，fields: `name`(identifier), `body`(class_body)
- **类表达式**: `class` 节点，`name` 可选
- **继承**: `class_heritage` 子节点出现在 `class`/`class_declaration` 中
- **类成员**:
  - `method_definition` — 方法定义
  - `field_definition` — 字段定义 (property + value?)
  - `class_static_block` — static 代码块
- **Decorator**: `decorator` 子节点出现在 `class_declaration`, `method_definition`, `field_definition` 上

### 导入/模块提取

- **import**: `import_statement` 节点
  - `source` 字段: 模块路径 (string)
  - `import_clause` 子节点包含:
    - `identifier` — default import
    - `named_imports` -> `import_specifier` (name/alias)
    - `namespace_import` — `* as x`
  - `import_attribute` — `with {type: "json"}`
- **export**: `export_statement` 节点
  - `declaration` 字段: 导出的声明
  - `export_clause` -> `export_specifier` (name/alias)
  - `namespace_export` — `* as x`
  - `source` 字段: re-export 来源
  - `value` 字段: `export default expr`

### 注释/文档提取

- `comment` 是 extra node，可出现在任意位置 (行注释 `//` 或块注释 `/* */`)
- `html_comment` 也是 extra node
- `tags.scm` 中通过 `(comment)* @doc .` 模式收集紧邻定义前的注释作为文档
- 使用 `#strip!` 清理注释标记 (`//`, `/*`, `*/`, `*`)
- 使用 `#select-adjacent!` 关联文档注释与定义

### 特殊构造

- **JSX**: 完整的 JSX 支持 (opening/closing/self-closing elements, attributes, expressions, text, namespace)
- **Optional Chaining**: `?.` 通过 `optional_chain` 字段标记在 `call_expression`, `member_expression`, `subscript_expression` 上
- **Template Literals**: `template_string` 包含 `string_fragment` 和 `template_substitution`
- **Private Properties**: `private_property_identifier` (以 `#` 开头)
- **Hashbang**: `hash_bang_line` 在 `program` 根节点
- **Using Declaration**: `using_declaration` 支持 Explicit Resource Management 提案
- **Meta Property**: `meta_property` (如 `import.meta`, `new.target`)
- **Sequence Expression**: `sequence_expression` 用于逗号表达式

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构

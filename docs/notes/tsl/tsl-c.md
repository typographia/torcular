# C Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: C
- **文件扩展名**: `.c`, `.h`
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-c
- **TSLP 修订**: `ae19b676b13bdcc13b7665397e6d9b14975473dd`

## AST 节点类型 (node-types.json)

### 核心结构节点

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `translation_unit` | children (multiple) | 根节点，包含整个编译单元的所有顶层声明和语句 |
| `function_definition` | `type`, `declarator`, `body` + children: `storage_class_specifier`, `type_qualifier`, `attribute_declaration` | 函数定义 |
| `declaration` | `type`, `declarator` + children: `storage_class_specifier`, `type_qualifier`, `attribute_declaration` | 变量/函数声明 |
| `struct_specifier` | `name` (type_identifier), `body` (field_declaration_list) | 结构体定义 |
| `union_specifier` | `name` (type_identifier), `body` (field_declaration_list) | 联合体定义 |
| `enum_specifier` | `name` (type_identifier), `body` (enumerator_list), `underlying_type` | 枚举定义 |
| `type_definition` | `type`, `declarator` | typedef 定义 |
| `field_declaration` | `type`, `declarator` + children: `bitfield_clause`, `type_qualifier` | 结构体/联合体字段声明 |
| `field_declaration_list` | children: `field_declaration` | 结构体/联合体体部 |

### 表达式节点

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `binary_expression` | `left`, `operator`, `right` | 二元运算表达式 |
| `unary_expression` | `argument`, `operator` | 一元运算 (`!`, `+`, `-`, `~`) |
| `update_expression` | `argument`, `operator` | 自增/自减 (`++`, `--`) |
| `assignment_expression` | `left`, `operator`, `right` | 赋值表达式 |
| `call_expression` | `function`, `arguments` (argument_list) | 函数调用 |
| `field_expression` | `argument`, `field`, `operator` | 成员访问 (`.` / `->`) |
| `subscript_expression` | `argument`, `index` | 数组下标 |
| `pointer_expression` | `argument`, `operator` | 取值/取地址 (`*` / `&`) |
| `cast_expression` | `type`, `value` | 类型转换 |
| `conditional_expression` | `condition`, `consequence`, `alternative` | 三元条件运算 |
| `sizeof_expression` | `type` 或 `value` | sizeof 运算 |
| `alignof_expression` | `type` | alignof 运算 |
| `compound_literal_expression` | `type`, `value` | 复合字面量 |
| `generic_expression` | children: `expression`, `type_descriptor` | _Generic 表达式 |
| `parenthesized_expression` | children: `expression` | 括号表达式 |
| `comma_expression` | `left`, `right` | 逗号表达式 |
| `offsetof_expression` | `type`, `member` | offsetof 运算 |
| `extension_expression` | children: `expression` | GCC __extension__ 表达式 |

### 语句节点

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `compound_statement` | children | 代码块 `{ ... }` |
| `if_statement` | `condition`, `consequence`, `alternative` (else_clause) | 条件语句 |
| `for_statement` | `initializer`, `condition`, `update`, `body` | for 循环 |
| `while_statement` | `condition`, `body` | while 循环 |
| `do_statement` | `body`, `condition` | do-while 循环 |
| `switch_statement` | `condition`, `body` | switch 语句 |
| `case_statement` | `value` + children | case 分支 |
| `return_statement` | children: `expression` | 返回语句 |
| `break_statement` | - | break |
| `continue_statement` | - | continue |
| `goto_statement` | `label` | goto 跳转 |
| `labeled_statement` | `label`, children | 标签语句 |
| `expression_statement` | children: `expression` | 表达式语句 |
| `attributed_statement` | children: `attribute_declaration`, `statement` | 带属性的语句 |
| `seh_try_statement` | `body` + children | SEH try (Windows) |
| `seh_leave_statement` | - | SEH __leave |

### 类型节点

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `primitive_type` | - | 基本类型 (int, void, char 等) |
| `type_identifier` | - | 用户定义类型名 |
| `sized_type_specifier` | `type` | 大小类型说明符 (long, short, unsigned 等) |
| `type_descriptor` | `type`, `declarator` + children: `type_qualifier` | 完整类型描述符 |
| `type_qualifier` | children: `alignas_qualifier` | 类型限定符 (const, volatile, restrict 等) |
| `pointer_declarator` | `declarator` | 指针声明器 |
| `array_declarator` | `declarator`, `size` | 数组声明器 |
| `function_declarator` | `declarator`, `parameters` | 函数声明器 |
| `parameter_list` | children: `parameter_declaration`, `variadic_parameter` | 参数列表 |
| `parameter_declaration` | `type`, `declarator` | 参数声明 |
| `macro_type_specifier` | `name`, `type` | 宏类型说明符 |

### 预处理节点

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `preproc_include` | `path` | #include 指令 |
| `preproc_def` | `name`, `value` | #define 宏定义 |
| `preproc_function_def` | `name`, `parameters`, `value` | #define 函数宏 |
| `preproc_if` | `condition`, `alternative` + children | #if 指令 |
| `preproc_ifdef` | `name`, `alternative` + children | #ifdef 指令 |
| `preproc_elif` | `condition`, `alternative` + children | #elif 指令 |
| `preproc_elifdef` | `name`, `alternative` + children | #elifdef 指令 |
| `preproc_else` | children | #else 指令 |
| `preproc_call` | `directive`, `argument` | 其他预处理指令 |
| `preproc_defined` | children: `identifier` | defined 运算 |
| `preproc_params` | children: `identifier` | 宏参数列表 |

### 其他叶子节点

| 节点类型 | 说明 |
|---|---|
| `identifier` | 普通标识符 |
| `field_identifier` | 结构体字段标识符 |
| `statement_identifier` | 语句标签/goto 标签 |
| `type_identifier` | 类型名标识符 |
| `number_literal` | 数字字面量 |
| `string_literal` | 字符串字面量 (含 `string_content`, `escape_sequence`) |
| `char_literal` | 字符字面量 |
| `system_lib_string` | 系统库字符串 `<...>` |
| `null` | NULL |
| `true` | true (C23) |
| `false` | false (C23) |
| `comment` | 注释 (extra 节点，可出现在任意位置) |
| `storage_class_specifier` | 存储类说明符 (extern, static, register, inline 等) |

## SCM 查询模式

### highlights.scm

#### 变量与常量

| S-expression 模式 | @capture 名称 | 说明 |
|---|---|---|
| `(identifier)` | `@variable` | 所有标识符高亮为变量 |
| `((identifier) @constant (#match? @constant "^[A-Z][A-Z\\d_]*$"))` | `@constant` | 全大写标识符匹配为常量 |

#### 关键字

| S-expression 模式 | @capture 名称 | 说明 |
|---|---|---|
| `"break"` | `@keyword` | break 关键字 |
| `"case"` | `@keyword` | case 关键字 |
| `"const"` | `@keyword` | const 关键字 |
| `"continue"` | `@keyword` | continue 关键字 |
| `"default"` | `@keyword` | default 关键字 |
| `"do"` | `@keyword` | do 关键字 |
| `"else"` | `@keyword` | else 关键字 |
| `"enum"` | `@keyword` | enum 关键字 |
| `"extern"` | `@keyword` | extern 关键字 |
| `"for"` | `@keyword` | for 关键字 |
| `"if"` | `@keyword` | if 关键字 |
| `"inline"` | `@keyword` | inline 关键字 |
| `"return"` | `@keyword` | return 关键字 |
| `"sizeof"` | `@keyword` | sizeof 关键字 |
| `"static"` | `@keyword` | static 关键字 |
| `"struct"` | `@keyword` | struct 关键字 |
| `"switch"` | `@keyword` | switch 关键字 |
| `"typedef"` | `@keyword` | typedef 关键字 |
| `"union"` | `@keyword` | union 关键字 |
| `"volatile"` | `@keyword` | volatile 关键字 |
| `"while"` | `@keyword` | while 关键字 |

#### 预处理指令

| S-expression 模式 | @capture 名称 | 说明 |
|---|---|---|
| `"#define"` | `@keyword` | #define 预处理指令 |
| `"#elif"` | `@keyword` | #elif 预处理指令 |
| `"#else"` | `@keyword` | #else 预处理指令 |
| `"#endif"` | `@keyword` | #endif 预处理指令 |
| `"#if"` | `@keyword` | #if 预处理指令 |
| `"#ifdef"` | `@keyword` | #ifdef 预处理指令 |
| `"#ifndef"` | `@keyword` | #ifndef 预处理指令 |
| `"#include"` | `@keyword` | #include 预处理指令 |
| `(preproc_directive)` | `@keyword` | 其他预处理指令 |

#### 运算符

| S-expression 模式 | @capture 名称 | 说明 |
|---|---|---|
| `"--"` | `@operator` | 自减运算符 |
| `"-"` | `@operator` | 减法/取负运算符 |
| `"-="` | `@operator` | 减法赋值运算符 |
| `"->"` | `@operator` | 指针成员访问运算符 |
| `"="` | `@operator` | 赋值运算符 |
| `"!="` | `@operator` | 不等运算符 |
| `"*"` | `@operator` | 乘法/解引用运算符 |
| `"&"` | `@operator` | 取地址/位与运算符 |
| `"&&"` | `@operator` | 逻辑与运算符 |
| `"+"` | `@operator` | 加法运算符 |
| `"++"` | `@operator` | 自增运算符 |
| `"+="` | `@operator` | 加法赋值运算符 |
| `"<"` | `@operator` | 小于运算符 |
| `"=="` | `@operator` | 等于运算符 |
| `">"` | `@operator` | 大于运算符 |
| `"||"` | `@operator` | 逻辑或运算符 |

#### 分隔符

| S-expression 模式 | @capture 名称 | 说明 |
|---|---|---|
| `"."` | `@delimiter` | 成员访问分隔符 |
| `";"` | `@delimiter` | 语句结束分隔符 |

#### 字符串与字面量

| S-expression 模式 | @capture 名称 | 说明 |
|---|---|---|
| `(string_literal)` | `@string` | 字符串字面量 |
| `(system_lib_string)` | `@string` | 系统库字符串 (尖括号包含路径) |
| `(null)` | `@constant` | NULL 常量 |
| `(number_literal)` | `@number` | 数字字面量 |
| `(char_literal)` | `@number` | 字符字面量 |

#### 标识符类型

| S-expression 模式 | @capture 名称 | 说明 |
|---|---|---|
| `(field_identifier)` | `@property` | 结构体字段标识符 |
| `(statement_identifier)` | `@label` | 语句标签标识符 |
| `(type_identifier)` | `@type` | 类型名称标识符 |
| `(primitive_type)` | `@type` | 基本类型关键字 |
| `(sized_type_specifier)` | `@type` | 带大小类型说明符 |

#### 函数调用

| S-expression 模式 | @capture 名称 | 说明 |
|---|---|---|
| `(call_expression function: (identifier) @function)` | `@function` | 通过标识符的直接函数调用 |
| `(call_expression function: (field_expression field: (field_identifier) @function))` | `@function` | 通过成员访问的函数调用 (如 `obj.method()`) |
| `(function_declarator declarator: (identifier) @function)` | `@function` | 函数声明中的函数名 |
| `(preproc_function_def name: (identifier) @function.special)` | `@function.special` | 宏函数定义中的名称 |

#### 注释

| S-expression 模式 | @capture 名称 | 说明 |
|---|---|---|
| `(comment)` | `@comment` | 注释 |

### injections.scm

C 语言的 highlights.scm 中未包含 injections.scm 文件。

### tags.scm

| S-expression 模式 | @capture 名称 | 说明 |
|---|---|---|
| `(struct_specifier name: (type_identifier) @name body:(_)) @definition.class` | `@name` / `@definition.class` | 提取 struct 定义：将 `type_identifier` 捕获为类名，整个节点标记为 class 定义。用于代码导航中定位 struct 定义。 |
| `(declaration type: (union_specifier name: (type_identifier) @name)) @definition.class` | `@name` / `@definition.class` | 提取 union 声明：将 union 名捕获为类名，标记为 class 定义。用于代码导航中定位 union 类型。 |
| `(function_declarator declarator: (identifier) @name) @definition.function` | `@name` / `@definition.function` | 提取函数定义：将 `identifier` 捕获为函数名，标记为 function 定义。用于代码导航中定位函数定义。 |
| `(type_definition declarator: (type_identifier) @name) @definition.type` | `@name` / `@definition.type` | 提取 typedef 定义：将 `type_identifier` 捕获为类型别名，标记为 type 定义。用于代码导航中定位 typedef。 |
| `(enum_specifier name: (type_identifier) @name) @definition.type` | `@name` / `@definition.type` | 提取 enum 定义：将枚举名捕获为类型名，标记为 type 定义。用于代码导航中定位 enum 类型。 |

## 结构化提取要点

### 函数提取

函数在 C tree-sitter 中通过 `function_definition` 节点表示：

- **`type`** 字段：返回值类型（`type_specifier`），如 `int`、`void` 等
- **`declarator`** 字段：函数声明器，内部包含：
  - 嵌套的 `function_declarator`，其 `declarator` 字段包含函数名（`identifier`），`parameters` 字段包含 `parameter_list`
  - 可选的 `pointer_declarator`（当返回指针时）
- **`body`** 字段：函数体（`compound_statement`）
- 可选 children：`storage_class_specifier`（static/extern）、`type_qualifier`（const 等）、`attribute_declaration`（__attribute__）

提取函数签名时需递归遍历 `declarator` 链，可能经过 `pointer_declarator` -> `function_declarator` -> `identifier`。

函数声明（无 body）通过 `declaration` 节点表示，其 `declarator` 字段包含 `function_declarator`。

### 类/结构体提取

- **`struct_specifier`** 节点：
  - `name`：结构体名（`type_identifier`）
  - `body`：成员列表（`field_declaration_list`），内含多个 `field_declaration`
  - 每个 `field_declaration` 有 `type` 和 `declarator` 字段

- **`union_specifier`** 节点：结构与 struct 类似

- **`enum_specifier`** 节点：
  - `name`：枚举名
  - `body`：枚举值列表（`enumerator_list`），含多个 `enumerator`
  - 每个 `enumerator` 有 `name`（identifier）和可选 `value`（expression）

### 导入/包含提取

通过 `preproc_include` 节点提取：

- **`path`** 字段：
  - `string_literal`：用户头文件 `"header.h"`
  - `system_lib_string`：系统头文件 `<stdio.h>`
  - `identifier` 或 `call_expression`：宏展开的包含路径

### 注释提取

- `comment` 是 extra 节点，可出现在 AST 中任意位置
- 通过 `(comment)` 模式在 highlights.scm 中捕获为 `@comment`
- tree-sitter 自动处理 `//` 和 `/* */` 两种注释风格

### 特殊构造

- **GNU 内联汇编**：`gnu_asm_expression`，含 `assembly_code`、`input_operands`、`output_operands`、`clobbers`、`goto_labels` 等字段
- **SEH 异常处理**（Windows）：`seh_try_statement`、`seh_except_clause`、`seh_finally_clause`、`seh_leave_statement`
- **属性系统**：`attribute_declaration`、`attribute`、`attribute_specifier` 支持 `__attribute__` 和 `[[...]]` 两种语法
- **复合字面量**：`compound_literal_expression`，含 `type` 和 `value`
- **_Generic 表达式**：`generic_expression`
- **位域**：`bitfield_clause` 作为 `field_declaration` 的 child
- **MSVC 扩展**：`ms_declspec_modifier`、`ms_call_modifier`、`ms_pointer_modifier` 等
- **预处理器条件**：`preproc_if`、`preproc_ifdef`、`preproc_elif`、`preproc_elifdef` 支持嵌套条件编译，每个分支的 children 中可包含完整声明

## See also

- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构
- [kreuzberg-tree-sitter-rust.md](../kreuzberg-tree-sitter-rust.md) -- Rust 语言分析示例

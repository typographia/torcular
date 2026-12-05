# C++ Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: C++
- **文件扩展名**: `.cpp`, `.cxx`, `.cc`, `.hpp`, `.hxx`
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-cpp
- **TSLP 修订**: `8b5b49eb196bec7040441bee33b2c9a4838d6967`

## AST 节点类型 (node-types.json)

### 核心结构节点

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `translation_unit` | children (multiple) | 根节点，包含整个编译单元 |
| `function_definition` | `type`, `declarator`, `body` + children: `storage_class_specifier`, `type_qualifier`, `attribute_declaration`, `default_method_clause`, `delete_method_clause`, `explicit_function_specifier`, `field_initializer_list`, `pure_virtual_clause`, `try_statement` | 函数定义 |
| `class_specifier` | `name`, `body` (field_declaration_list), children: `base_class_clause`, `attribute_declaration`, `virtual_specifier` | 类定义 |
| `struct_specifier` | `name`, `body` (field_declaration_list), children: `base_class_clause` | 结构体定义 |
| `union_specifier` | `name`, `body` (field_declaration_list) | 联合体定义 |
| `enum_specifier` | `name`, `body` (enumerator_list), `base` | 枚举定义（支持 C++11 scoped enum 底层类型） |
| `type_definition` | `type`, `declarator` | typedef 定义 |
| `alias_declaration` | `name` (type_identifier), `type` (type_descriptor) | using 别名 (using T = ...) |
| `namespace_definition` | `name`, `body` (declaration_list) | 命名空间定义 |
| `namespace_alias_definition` | `name` | 命名空间别名 |
| `template_declaration` | `parameters` (template_parameter_list), children | `alias_declaration`, `concept_definition`, `declaration`, `function_definition`, `template_declaration` | 模板声明 |
| `concept_definition` | `name`, children: `expression` | C++20 concept 定义 |
| `field_declaration` | `type`, `declarator`, `default_value` | 类/结构体成员声明 |
| `field_declaration_list` | children: `access_specifier`, `alias_declaration`, `declaration`, `field_declaration`, `friend_declaration`, `function_definition`, `template_declaration`, `type_definition`, `using_declaration` | 类体成员列表（含访问控制） |
| `friend_declaration` | children: `declaration`, `function_definition`, `type_identifier` | 友元声明 |
| `using_declaration` | children: `attribute_declaration`, `identifier`, `qualified_identifier` | using 声明 |
| `import_declaration` | `name` (module_name), `header`, `partition` | C++20 模块导入 |
| `module_declaration` | `name` (module_name), `partition` | C++20 模块声明 |
| `lambda_expression` | `captures`, `declarator`, `template_parameters`, `constraint`, `body` | lambda 表达式 |

### 表达式节点

| 节点类型 | 字段 | 说明 |
|---|---|---|
| `binary_expression` | `left`, `operator`, `right` | 二元运算（含 `<=>`, `and`, `or`, `xor`, `bitand`, `bitor`, `not_eq` 等替代拼写） |
| `unary_expression` | `argument`, `operator` | 一元运算（含 `compl`, `not`） |
| `update_expression` | `argument`, `operator` | 自增/自减 |
| `assignment_expression` | `left`, `operator`, `right` | 赋值表达式（含 `and_eq`, `or_eq`, `xor_eq`） |
| `call_expression` | `function`, `arguments` | 函数调用 |
| `field_expression` | `argument`, `field`, `operator` | 成员访问（`->`, `.`+ `.*`） |
| `subscript_expression` | `argument`, `indices` | 数组下标（含 multi-arg `subscript_argument_list`） |
| `pointer_expression` | `argument`, `operator` | 取值/取地址 |
| `cast_expression` | `type`, `value` | C 风格类型转换 |
| `conditional_expression` | `condition`, `consequence`, `alternative` | 三元条件运算 |
| `sizeof_expression` | `type` 或 `value` | sizeof |
| `new_expression` | `type`, `declarator`, `placement`, `arguments` | new 表达式 |
| `delete_expression` | children: `expression` | delete 表达式 |
| `fold_expression` | `left`, `operator`, `right` | 折叠表达式 |
| `co_await_expression` | `argument`, `operator` | co_await 表达式 |
| `lambda_expression` | `captures`, `declarator`, `template_parameters`, `body` | lambda 表达式 |
| `parameter_pack_expansion` | `pattern` | 参数包展开 |
| `qualified_identifier` | `scope`, `name` | 限定标识符 `A::B` |
| `template_function` | `name`, `arguments` | 模板函数调用 `f<int>` |
| `template_method` | `name`, `arguments` | 模板方法调用 `obj.f<int>` |
| `raw_string_literal` | `delimiter` | C++11 原始字符串字面量 |
| `user_defined_literal` | children | 用户自定义字面量 |
| `reflect_expression` | children | C++26 反射表达式 |
| `splice_expression` | children | C++26 切片表达式 |
| `requires_expression` | `parameters`, `requirements` | requires 表达式 |

| `requires_clause` | `constraint` | requires 子句 |

### 语句节点
| 节点类型 | 字段 | 说明 |
|---|---|---|
| `compound_statement` | children | 代码块 |
| `if_statement` | `condition` (condition_clause), `consequence`, `alternative` | 条件语句（支持 condition_clause 中的 init-statement） |
| `for_statement` | `initializer`, `condition`, `update`, `body` | 传统 for 循环 |
| `for_range_loop` | `initializer`, `type`, `declarator`, `right`, `body` | 范围 for 循环 |
| `while_statement` | `condition` (condition_clause), `body` | while 循环 |
| `do_statement` | `body`, `condition` | do-while 循环 |
| `switch_statement` | `condition` (condition_clause), `body` | switch 语句 |
| `case_statement` | `value` + children | case 分支 |
| `try_statement` | `body` + children: `catch_clause`, `field_initializer_list` | try-catch 语句 |
| `catch_clause` | `body`, `parameters` | catch 子句 |
| `throw_statement` | children: `expression` | throw 语句 |
| `co_return_statement` | children: `expression` | 协程返回 |
| `co_yield_statement` | children: `expression` | 协程 yield |
| `return_statement` | children | return 语句 |
| `expansion_statement` | `type`, `declarator`, `initializer`, `right`, `body` | C++26 展开语句 |

### 类型节点
| 节点类型 | 字段 | 说明 |
|---|---|---|
| `primitive_type` | - | 基本类型（int, void, char, bool 等） |
| `type_identifier` | - | 用户自定义类型名 |
| `sized_type_specifier` | `type` | 尺寸类型说明符（long, short, signed, unsigned 等） |
| `template_type` | `name`, `arguments` | 模板类型 `vector<int>` |
| `class_specifier` | `name`, `body` | 类类型说明符 |
| `struct_specifier` | `name`, `body` | 结构体类型说明符 |
| `enum_specifier` | `name`, `body`, `base` | 枚举类型说明符 |
| `union_specifier` | `name`, `body` | 联合体类型说明符 |
| `decltype` | children: `expression`, `auto` | decltype 表达式 |
| `placeholder_type_specifier` | `constraint`, children: `auto`, `decltype` | auto/decltype 占位类型 |
| `dependent_type` | children: `type_specifier` | 依赖类型 |
| `qualified_identifier` | `scope`, `name` | 限定类型名 `A::B` |
| `auto` | - | auto 关键字（作为命名类型） |

## SCM 查询模式

### highlights.scm

| S-expression 模式 | @capture 名称 | 中文解释 |
|---|---|---|
| `(call_expression function: (qualified_identifier name: (identifier) @function))` | `@function` | 通过限定标识符的函数调用，如 `std::func()` |
| `(template_function name: (identifier) @function)` | `@function` | 模板函数名 |
| `(template_method name: (field_identifier) @function)` | `@function` | 模板方法名 |
| `(template_function name: (identifier) @function)` | `@function` | 模板函数名（重复条目） |
| `(function_declarator declarator: (qualified_identifier name: (identifier) @function))` | `@function` | 限定标识符函数声明器中的函数名 |
| `(function_declarator declarator: (field_identifier) @function)` | `@function` | 字段标识符函数声明器（成员函数） |
| `((namespace_identifier) @type (#match? @type "^[A-Z]"))` | `@type` | 以大写字母开头的命名空间标识符（约定为类型） |
| `(auto) @type` | `@type` | auto 关键字 |
| `(this) @variable.builtin` | `@variable.builtin` | this 指针 |
| `(null "nullptr" @constant)` | `@constant` | nullptr 字面量 |
| `(module_name (identifier) @module)` | `@module` | 模块名标识符 |
| `["catch" "class" "co_await" "co_return" "co_yield" "constexpr" "constinit" "consteval" "delete" "explicit" "final" "friend" "mutable" "namespace" "noexcept" "new" "override" "private" "protected" "public" "template" "throw" "try" "typename" "using" "concept" "requires" "virtual" "import" "export" "module"] @keyword` | `@keyword` | C++ 特有关键字（catch, class, constexpr, co_await, co_return, co_yield, constinit, consteval, delete, explicit, final, friend, mutable, namespace, noexcept, new, override, private, protected, public, template, throw, try, typename, using, concept, requires, virtual, import, export, module） |
| `(raw_string_literal) @string` | `@string` | C++11 原始字符串字面量 |

### injections.scm

| S-expression 模式 | @capture 名称 | 中文解释 |
|---|---|---|
| `(raw_string_literal delimiter: (raw_string_delimiter) @injection.language (raw_string_content) @injection.content)` | `@injection.language`, `@injection.content` | raw string literal 中的语言注入。`delimiter` 捕获分隔符作为语言标识（如 `lua`），内容作为待注入的代码。支持将嵌入式 DSL 巷入到 C++ 代码中。 |

### tags.scm

| S-expression 模式 | @capture 名称 | 中文解释 |
|---|---|---|
| `(struct_specifier name: (type_identifier) @name body:(_)) @definition.class` | `@name` -> `@definition.class` | 结构体定义，提取结构体名称作为类定义标记。要求同时有 name 和 body。 |
| `(declaration type: (union_specifier name: (type_identifier) @name)) @definition.class` | `@name` -> `@definition.class` | 联合体定义，通过声明语句中的 union_specifier 提取，标记为类定义。 |
| `(function_declarator declarator: (identifier) @name) @definition.function` | `@name` -> `@definition.function` | 自由函数定义，从函数声明器中提取函数名。 |
| `(function_declarator declarator: (field_identifier) @name) @definition.function` | `@name` -> `@definition.function` | 成员函数定义，从 field_identifier 提取方法名。 |
| `(function_declarator declarator: (qualified_identifier scope: (namespace_identifier) @local.scope name: (identifier) @name)) @definition.method` | `@name` -> `@definition.method` | 限定成员函数定义（如 `Ns::func`），提取 namespace 作为 scope，函数名作为 name。 |
| `(type_definition declarator: (type_identifier) @name) @definition.type` | `@name` -> `@definition.type` | typedef 定义，提取类型别名。 |
| `(enum_specifier name: (type_identifier) @name) @definition.type` | `@name` -> `@definition.type` | 枚举定义，提取枚举名作为类型定义。 |
| `(class_specifier name: (type_identifier) @name) @definition.class` | `@name` -> `@definition.class` | 类定义，提取类名作为类定义标记。 |

## 结构化提取要点

### 函数提取
- **`function_definition`** 节点是 C++ 函数的主要容器
  - `type` 字段：返回值类型（type_specifier）
  - `declarator` 字段：函数声明器（内含 `function_declarator`）
  - `body` 字段：函数体（`compound_statement` 或 `try_statement`）
  - children 可包含：`storage_class_specifier`（static 等）、`type_qualifier`（const 等）、`attribute_declaration`、`explicit_function_specifier`、`default_method_clause`、`delete_method_clause`、`field_initializer_list`（构造函数初始化列表）、`pure_virtual_clause`
- 函数名通过递归 `declarator` -> `function_declarator` -> `declarator` (identifier/field_identifier/qualified_identifier) 获取
- 支持特殊函数形式：构造函数（无返回类型）、析构函数（destructor_name）、operator 重载（operator_name）、模板函数（template_function）

### 类/结构体提取
- **`class_specifier`** / **`struct_specifier`**:
  - `name` 字段：类/结构体名（`type_identifier` 或 `qualified_identifier` 或 `template_type`）
  - `body` 字段：`field_declaration_list`
  - children 可包含 `base_class_clause`（继承列表）、`attribute_declaration`、`virtual_specifier`
- **`field_declaration_list`** 包含：
  - `access_specifier`（public/private/protected）
  - `field_declaration`（成员变量）
  - `function_definition`（成员函数，含内联定义）
  - `friend_declaration`
  - `template_declaration`
  - `type_definition`
  - `using_declaration`

### 导入/包含提取
- **`preproc_include`** 节点：
  - `path` 字段：`string_literal`（用户头文件）或 `system_lib_string`（系统头文件）
- **`import_declaration`** 节点（C++20 模块）：
  - `name` 字段：`module_name`
  - `header` 字段：`string_literal` 或 `system_lib_string`
  - `partition` 字段：`module_partition`
- **`using_declaration`** 节点：`using namespace` 和 `using` 声明

### 注释提取
- `comment` 是 extra 节点，可出现在 AST 中任何位置
- 通过 `(comment)` 模式在 highlights.scm 中捕获为 `@comment`
- 支持 `//` 和 `/* */` 两种风格

### 特殊构造

#### 模板系统
- `template_declaration`：模板声明，含 `parameters`（template_parameter_list）
- `template_parameter_list`：模板参数列表，包含 `type_parameter_declaration`、`variadic_type_parameter_declaration`、`optional_type_parameter_declaration`、`template_template_parameter_declaration`、`parameter_declaration`、`optional_parameter_declaration`、`variadic_parameter_declaration`
- `template_function` / `template_method`：模板函数/方法的实例化调用
- `template_type`：模板类型实例化，如 `vector<int>`

#### Lambda 表达式
- `lambda_expression` 节点：
  - `captures`：捕获列表（`lambda_capture_specifier`）
  - `declarator`：可选的 lambda 声明器（含参数列表、trailing return type、 noexcept 等）
  - `template_parameters`：可选的模板参数
  - `body`：lambda 体

#### 协程 (Coroutines)
- `co_await_expression`：co_await 操作
- `co_return_statement`：协程返回
- `co_yield_statement`：协程 yield

#### Concepts 和 Constraints (C++20)
- `concept_definition`：概念定义
- `requires_clause`：requires 子句
- `requires_expression`：requires 表达式
- `constraint_conjunction` / `constraint_disjunction`：约束合取/析取

#### 命名空间
- `namespace_definition`：`name`（namespace_identifier 或 nested_namespace_specifier），`body`（declaration_list）
- `namespace_alias_definition`：命名空间别名
- `nested_namespace_specifier`：嵌套命名空间

#### 异常处理
- `try_statement`：`body`（compound_statement），children 包含 `catch_clause` 和可选的 `field_initializer_list`（函数 try 块）
- `catch_clause`：`parameters`（parameter_list），`body`（compound_statement）
- `throw_statement`：children 包含可选的 `expression`
- `noexcept`：noexcept 规范
- `throw_specifier`：动态异常规范

#### 其他
- `static_assert_declaration`：`condition` 和可选的 `message`
- `fold_expression`：折叠表达式 `(init ... op)` 等
- `new_expression` / `delete_expression`：内存管理
- `operator_cast`：转换运算符
- `operator_name`：运算符重载名
- `structured_binding_declarator`：结构化绑定声明 `auto [a, b] = ...`
- `placeholder_type_specifier`：auto/decltype(auto) 占位
- `trailing_return_type`：尾置返回类型
- `ref_qualifier`：引用限定符（`&` / `&&`）

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构
- [kreuzberg-tree-sitter-rust.md](../kreuzberg-tree-sitter-rust.md) -- Rust 语言分析示例
- [tsl-c.md](tsl-c.md) -- C 语言分析（C++ 的基础语言）

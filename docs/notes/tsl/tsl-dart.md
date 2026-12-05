# Dart Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Dart
- **文件扩展名**: `.dart`
- **上游仓库**: tree-sitter/tree-sitter-dart (上游 package.json 未指定 repository 字段)
- **TSLP 修订**: 1.0.0

## AST 节点类型 (node-types.json)

### 核心结构节点

| 节点类型 | 字段 | 说明 |
|---------|------|------|
| `source_file` | children: `_statement`, `declaration`, `class_definition`, `enum_declaration`, `mixin_declaration`, `extension_declaration`, `import_or_export` 等 | 顶层文件节点 |
| `class_definition` | fields: `body`(class_body), `name`(identifier), `interfaces`(interfaces), `superclass`(superclass), `type_parameters`(type_parameters); children: `abstract`, `annotation`, `base`, `interface`, `mixin`, `mixin_application_class`, `sealed` | 类定义 |
| `enum_declaration` | fields: `body`(enum_body), `name`(identifier); children: `annotation`, `interfaces`, `mixins`, `type_parameters` | 枚举声明 |
| `enum_body` | children: `annotation`, `declaration`, `enum_constant`, `function_body`, `method_signature` | 枚举体 |
| `enum_constant` | field: `name`(identifier); children: `annotation`, `argument_part`, `arguments`, `type_arguments` | 枚举常量 |
| `mixin_declaration` | children: `mixin` 关键字, identifier | mixin 声明 |
| `extension_declaration` | field: `name`(identifier) | 扩展声明 |

### 表达式/语句节点

| 节点类型 | 说明 |
|---------|------|
| `function_signature` | field: `name`(identifier) -- 函数签名 |
| `function_body` | 函数体 |
| `getter_signature` | getter 签名 |
| `setter_signature` | field: `name`(identifier) -- setter 签名 |
| `constructor_signature` | field: `name`(identifier) -- 构造器签名 |
| `factory_constructor_signature` | 工厂构造器签名 |
| `operator_signature` | 运算符重载签名 |
| `method_signature` | 方法签名 (包装 function_signature/getter/setter/constructor) |
| `formal_parameter` | field: `name`(identifier) -- 形参 |
| `formal_parameter_list` | 参数列表 |
| `named_argument` | 命名参数 |
| `type_identifier` | 类型标识符 |
| `type_arguments` | 类型参数列表 (`<...>`) |
| `type_parameters` | 类型参数定义 |
| `scoped_identifier` | 作用域标识符 (如 `prefix.Name`) |
| `cascade_section` | 级联操作 (`..`) |
| `this` | this 引用 |
| `super` | super 引用 |
| `new_expression` | new 表达式 |
| `function_expression` | 匿名函数/lambda |
| `postfix_expression` | 后缀表达式 |

### 类型/协议节点

| 节点类型 | 说明 |
|---------|------|
| `type_identifier` | 类型标识符 |
| `function_type` | 函数类型 (`void Function(int)`) |
| `nullable_type` | 可空类型 (`String?`) |
| `record_type` | 记录类型 (Dart 3) |
| `interfaces` | implements 列表 |
| `superclass` | extends 父类 |
| `mixins` | with mixin 列表 |
| `annotation` | field: `name`(identifier/scoped_identifier) -- 注解 (`@name`) |
| `documentation_comment` | extra node -- 文档注释 |

### 字面量节点

| 节点类型 | 说明 |
|---------|------|
| `_literal` (abstract) | 子类型: decimal_floating_point_literal, decimal_integer_literal, false, hex_integer_literal, list_literal, null_literal, record_literal, set_or_map_literal, string_literal, symbol_literal, true |
| `string_literal` | 字符串字面量 (支持模板插值) |
| `symbol_literal` | Symbol 字面量 |
| `list_literal` | 列表字面量 |
| `set_or_map_literal` | 集合/Map 字面量 |
| `record_literal` | 记录字面量 (Dart 3) |

## SCM 查询模式

### highlights.scm

| S-expression 模式 | @capture 名称 | 匹配说明 |
|---|---|---|
| `(identifier)` | `@variable` | 普通标识符 |
| `[(assert_builtin) (break_builtin) (const_builtin) (part_of_builtin) (rethrow_builtin) (void_type) "abstract" "as" "async" "async*" "await" "base" "case" "catch" "class" "continue" "covariant" "default" "deferred" "do" "else" "enum" "export" "extends" "extension" "external" "factory" "final" "finally" "for" "Function" "hide" "if" "implements" "import" "in" "interface" "is" "late" "library" "mixin" "new" "on" "operator" "part" "required" "return" "sealed" "show" "static" "super" "switch" "sync*" "throw" "try" "typedef" "var" "when" "while" "with" "yield"]` | `@keyword` | 关键字 |
| `(((identifier) @function (#match? @function "^_?[a-z]")) . (selector . (argument_part)))` | `@function` | 函数调用识别（以小写字母开头且后跟参数的标识符） |
| `(template_substitution "$" "{" "}")` | `@punctuation.special` / `@none` | 字符串模板插值 `${...}` |
| `(template_substitution "$" (identifier_dollar_escaped) @variable)` | `@none` / `@variable` | 字符串模板插值 `$var` |
| `(escape_sequence)` | `@string.escape` | 转义序列 |
| `["@" "=>" ".." "??" "==" "?" ":" "&&" "%" "<" ">" "=" ">=" "<=" "\|\|" "~/" (increment_operator) (is_operator) (prefix_operator) (equality_operator) (additive_operator)]` | `@operator` | 运算符 |
| `(type_arguments "<" ">" )` | `@punctuation.bracket` | 类型参数括号 |
| `(type_parameters "<" ">")` | `@punctuation.bracket` | 类型参数定义括号 |
| `["(" ")" "[" "]" "{" "}"]` | `@punctuation.bracket` | 括号 |
| `[";" "." ","]` | `@punctuation.delimiter` | 分隔符 |
| `(type_identifier)` | `@type` | 类型标识符 |
| `((type_identifier) @type.builtin (#match? @type.builtin "^(int\|double\|String\|bool\|List\|Set\|Map\|Runes\|Symbol)$"))` | `@type.builtin` | 内置类型 |
| `(class_definition name: (identifier) @type)` | `@type` | 类名 |
| `(constructor_signature name: (identifier) @type)` | `@type` | 构造器名 |
| `(scoped_identifier scope: (identifier) @type)` | `@type` | 作用域标识符的前缀作为类型 |
| `(function_signature name: (identifier) @function)` | `@function` | 函数签名中的函数名 |
| `(getter_signature "get" @keyword (identifier) @function)` | `@keyword` + `@function` | getter 名称 |
| `(setter_signature "set" @keyword name: (identifier) @function)` | `@keyword` + `@function` | setter 名称 |
| `((scoped_identifier scope: (identifier) @type name: (identifier) @type) (#match? @type "^[a-zA-Z]"))` | `@type` | 作用域标识符中两部分均识别为类型 |
| `(enum_declaration name: (identifier) @type)` | `@type` | 枚举名 |
| `(enum_constant name: (identifier) @identifier.constant)` | `@identifier.constant` | 枚举常量 |
| `(inferred_type)` | `@keyword` | `var` 关键字（推断类型） |
| `((identifier) @type (#match? @type "^_?[A-Z].*[a-z]"))` | `@type` | 大写开头含小写字母的标识符推断为类型 |
| `("Function" @type)` | `@type` | Function 类型关键字 |
| `(this)` | `@variable.builtin` | this 内置变量 |
| `(unconditional_assignable_selector (identifier) @property)` | `@property` | 属性访问 (`.`) |
| `(conditional_assignable_selector (identifier) @property)` | `@property` | 可空属性访问 (`?.`) |
| `(cascade_section (cascade_selector (identifier) @property))` | `@property` | 级联属性 (`..`) |
| `((selector (unconditional_assignable_selector (identifier) @function)) (selector (argument_part (arguments))))` | `@function` | 链式调用中最后带参数的为函数 |
| `(cascade_section (cascade_selector (identifier) @function) (argument_part (arguments)))` | `@function` | 级联中的函数调用 |
| `(assignment_expression left: (assignable_expression) @variable)` | `@variable` | 赋值左侧的变量 |
| `(this)` | `@variable.builtin` | this (重复条目) |
| `(formal_parameter name: (identifier) @identifier.parameter)` | `@identifier.parameter` | 形式参数 |
| `(named_argument (label (identifier) @identifier.parameter))` | `@identifier.parameter` | 命名参数标签 |
| `[(hex_integer_literal) (decimal_integer_literal) (decimal_floating_point_literal)]` | `@number` | 数值字面量 |
| `(string_literal)` | `@string` | 字符串字面量 |
| `(symbol_literal (identifier) @constant) @constant` | `@constant` | Symbol 字面量 |
| `(true)` | `@boolean` | true |
| `(false)` | `@boolean` | false |
| `(null_literal)` | `@constant.null` | null |
| `(documentation_comment)` | `@comment` | 文档注释 |
| `(comment)` | `@comment` | 普通注释 |
| `(annotation "@" @attribute name: (identifier) @attribute)` | `@attribute` | 注解 |

### injections.scm

Dart 语法未提供 injections.scm 文件。

### locals.scm

Dart 语法未提供 locals.scm 文件。

### tags.scm

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(class_definition name: (identifier) @name)` | `@definition.class` | 类定义 tag |
| `(method_signature (function_signature))` | `@definition.method` | 方法定义 tag (通过 function_signature) |
| `(type_alias (type_identifier) @name)` | `@definition.type` | 类型别名 tag |
| `(method_signature (getter_signature name: (identifier) @name))` | `@definition.method` | getter 方法 tag |
| `(method_signature (setter_signature name: (identifier) @name))` | `@definition.method` | setter 方法 tag |
| `(method_signature (function_signature name: (identifier) @name))` | `@definition.method` | 函数方法 tag |
| `(method_signature (factory_constructor_signature (identifier) @name))` | `@definition.method` | 工厂构造器 tag |
| `(method_signature (constructor_signature name: (identifier) @name))` | `@definition.method` | 构造器 tag |
| `(method_signature (operator_signature))` | `@definition.method` | 运算符重载 tag |
| `(method_signature)` | `@definition.method` | 兜底方法签名 tag |
| `(mixin_declaration (mixin) (identifier) @name)` | `@definition.mixin` | mixin 定义 tag |
| `(extension_declaration name: (identifier) @name)` | `@definition.extension` | extension 定义 tag |
| `(new_expression (type_identifier) @name)` | `@reference.class` | new 表达式中的类引用 |
| `(enum_declaration name: (identifier) @name)` | `@definition.enum` | 枚举定义 tag |
| `(function_signature name: (identifier) @name)` | `@definition.function` | 顶层函数定义 tag |
| `(initialized_variable_definition name: (identifier) value: (identifier) @name value: (selector "!"? (argument_part (arguments (argument)*))?)?)` | `@reference.class` | 变量初始化时值标识符为类引用 |
| `(assignment_expression left: (assignable_expression (identifier) (unconditional_assignable_selector "." (identifier) @name)))` | `@reference.call` | 赋值中的方法调用引用 |
| `(assignment_expression left: (assignable_expression (identifier) (conditional_assignable_selector "?." (identifier) @name)))` | `@reference.call` | 赋值中的可空调用引用 |
| `((identifier) @name (selector ... (cascade_section (cascade_selector (identifier)) @name (argument_part (arguments (argument)*))?)?))` | `@reference.call` | 标识符后跟随选择器/参数的调用引用 |

**代码导航提取要点**:
- `class_definition` 被识别为 `definition.class`
- `enum_declaration` 被识别为 `definition.enum`
- `mixin_declaration` 被识别为 `definition.mixin`（这是 Dart 特有的 tag 类型）
- `extension_declaration` 被识别为 `definition.extension`（Dart 特有）
- 方法通过 `method_signature` 包装各种签名类型（function/getter/setter/constructor/factory_constructor/operator）统一识别
- `new_expression` 中的 `type_identifier` 被识别为类引用 `reference.class`
- 函数调用通过复杂的选择器模式识别为 `reference.call`

## 结构化提取要点

### 函数/方法提取

Dart 的函数签名通过多种节点表示:
- **`function_signature`**: field `name`(identifier) -- 普通函数
- **`getter_signature`**: "get" 关键字 + name(identifier)
- **`setter_signature`**: "set" 关键字 + name(identifier)
- **`constructor_signature`**: field `name`(identifier)
- **`factory_constructor_signature`**: 工厂构造器
- **`operator_signature`**: 运算符重载

所有方法签名被 `method_signature` 节点包装，在 tags 中统一识别为 `definition.method`。

### 类/结构体/协议提取

- **`class_definition`**: fields `name`, `body`, `interfaces`, `superclass`, `type_parameters`; children 包含修饰符 `abstract`, `base`, `interface`, `mixin`, `sealed`
- **`enum_declaration`**: fields `name`, `body`(enum_body); `enum_constant` 有 `name` field
- **`mixin_declaration`**: 通过 `mixin` 关键字 + identifier
- **`extension_declaration`**: field `name`(identifier)

### 导入提取

Dart 的 `import_or_export` 节点在 highlights 中通过 `"import"` 关键字高亮为 `@keyword`。具体导入路径信息需在 `import_or_export` 的子节点中获取。

### 注释/文档提取

- `comment` -- 普通注释 (`//`)
- `documentation_comment` -- 文档注释 (`///` 或 `/** */`), 作为 extra node 出现在任意位置
- 两者都被标记为 `@comment`

### 特殊构造

- **Dart 3 Records**: `record_literal`, `record_type` 节点
- **Null Safety**: `nullable_type`, `conditional_assignable_selector` (`?.`)
- **Cascade**: `cascade_section`, `cascade_selector` (`..` 操作符)
- **注解**: `annotation` 节点 (field `name`)
- **泛型**: `type_arguments` 和 `type_parameters` 节点
- **Mixin**: `mixin_declaration`, `mixins` 节点
- **Extension**: `extension_declaration` 节点
- **Sealed class**: `sealed` 修饰符节点
- **String Interpolation**: `template_substitution` 节点 (`$var` 和 `${expr}`)
- **Symbol Literal**: `symbol_literal` 节点
- **Pattern matching**: Dart 3 的模式匹配相关节点
- **Sync/Async generators**: `sync*` 和 `async*` 关键字

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构

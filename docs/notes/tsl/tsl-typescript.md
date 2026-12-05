# TypeScript Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: TypeScript / TSX
- **文件扩展名**: `.ts` (TypeScript), `.tsx` (TSX), `.js` (Flow)
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-typescript
- **TSLP 版本**: 0.23.2
- **继承**: 基于 JavaScript grammar，通过 tree-sitter.json 层叠 JS 的 highlights/locals/tags/injections 查询

## 与 JavaScript 的关键差异

TypeScript grammar 在 JavaScript 基础上增加了:

1. **类型系统节点**: 类型注解、类型参数、接口、类型别名、枚举等
2. **声明增强**: `abstract_class_declaration`, `ambient_declaration`, `enum_declaration`, `interface_declaration`, `type_alias_declaration`, `module`
3. **表达式增强**: `as_expression`, `satisfies_expression`, `type_assertion`, `instantiation_expression`, `non_null_expression`
4. **参数增强**: `required_parameter`, `optional_parameter` (带 type 字段)
5. **类成员增强**: `abstract_method_signature`, `method_signature`, `public_field_definition`, `index_signature`

## AST 节点类型 (node-types.json)

### 抽象类型层级 (Supertypes)

| 抽象类型 | 子类型 (对比 JS 增量) |
|----------|--------|
| `declaration` | JS 基础 + `abstract_class_declaration`, `ambient_declaration`, `enum_declaration`, `function_signature`, `import_alias`, `interface_declaration`, `internal_module`, `module`, `type_alias_declaration` |
| `expression` | JS 基础 + `as_expression`, `instantiation_expression`, `satisfies_expression`, `type_assertion`；移除 `jsx_element`, `jsx_self_closing_element` |
| `pattern` | JS 基础 + `non_null_expression` |
| `primary_expression` | JS 基础 + `non_null_expression`；移除 `jsx_element` 相关 |
| `primary_type` (新增) | `array_type`, `conditional_type`, `const`, `existential_type`, `flow_maybe_type`, `generic_type`, `index_type_query`, `intersection_type`, `literal_type`, `lookup_type`, `nested_type_identifier`, `object_type`, `parenthesized_type`, `predefined_type`, `template_literal_type`, `this_type`, `tuple_type`, `type_identifier`, `type_query`, `union_type` |
| `type` (新增) | `call_expression`, `constructor_type`, `function_type`, `infer_type`, `member_expression`, `primary_type`, `readonly_type` |
| `statement` | 与 JS 相同 |

### TypeScript 独有的核心结构节点

#### 类相关

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `abstract_class_declaration` | name(`type_identifier`), body(`class_body`), type_parameters?, decorator*, child: `class_heritage`? | 抽象类声明 |
| `class_body` | decorator*, children: `abstract_method_signature`, `class_static_block`, `index_signature`, `method_definition`, `method_signature`, `public_field_definition` | 类体 (比 JS 增加了 abstract_method_signature, method_signature, index_signature, public_field_definition) |
| `public_field_definition` | name, type?, value?, decorator* | 公共字段定义 (含类型注解) |
| `abstract_method_signature` | name, parameters(`formal_parameters`), return_type?, type_parameters?, children: `accessibility_modifier`?, `override_modifier`? | 抽象方法签名 |
| `method_signature` | name, parameters, return_type?, type_parameters? | 方法签名 (接口中) |
| `index_signature` | -- | 索引签名 `[key: string]: T` |

#### 接口与类型

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `interface_declaration` | name(`type_identifier`), body(`object_type`), type_parameters? | 接口声明 |
| `type_alias_declaration` | name(`type_identifier`), type_parameters?, value(`type`) | 类型别名 `type X = ...` |
| `enum_declaration` | name(`type_identifier`), body(`enum_body`) | 枚举声明 |
| `enum_body` | name, children: `enum_assignment` | 枚举体 |
| `enum_assignment` | name, value? | 枚举成员赋值 |
| `type_parameter` | name(`type_identifier`), constraint?, value? | 类型参数 `<T extends U>` |
| `type_parameters` | children: `type_parameter`* | 类型参数列表 |
| `type_arguments` | children: `type`* | 类型实参列表 `<string, number>` |

#### 类型节点

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `predefined_type` | -- | 内置类型 `string`, `number`, `boolean`, `any`, `void`, `never`, `unknown`, `null`, `undefined`, `object`, `symbol` |
| `type_identifier` | -- | 自定义类型标识符 |
| `generic_type` | name(`type_identifier`), type_arguments(`type_arguments`) | 泛型类型 `Array<T>` |
| `array_type` | children: `primary_type` | 数组类型 `T[]` |
| `tuple_type` | children: `type`* | 元组类型 `[A, B]` |
| `union_type` | children: `type`* | 联合类型 `A \| B` |
| `intersection_type` | children: `type`* | 交叉类型 `A & B` |
| `conditional_type` | left, right, consequence, alternative | 条件类型 `T extends U ? X : Y` |
| `object_type` | children: 各种签名 | 对象类型 `{a: string; b(): void}` |
| `function_type` | parameters, return_type?, type_parameters? | 函数类型 `(a: T) => U` |
| `constructor_type` | parameters, type?, type_parameters? | 构造函数类型 `new () => T` |
| `literal_type` | children: 字面量 | 字面量类型 `"hello"`, `42`, `true` |
| `template_literal_type` | children: `template_substitution_type`, `type` | 模板字面量类型 `` `hello ${T}` `` |
| `type_query` | children: `identifier` 等 | `typeof x` 类型查询 |
| `index_type_query` | children: `type` | `keyof T` |
| `infer_type` | children: `type_identifier` | `infer R` 推断类型 |
| `readonly_type` | children: `type` | `readonly T[]` |
| `this_type` | -- | `this` 类型 |
| `type_annotation` | children: `type` | `: Type` 类型注解 |
| `asserts_annotation` | children: `asserts` | `asserts x` 断言注解 |
| `type_predicate` | name, type? | `x is T` 类型谓词 |
| `type_predicate_annotation` | children: `type_predicate` | 类型谓词注解 |

#### 模块/命名空间

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `module` | name(`identifier`/`string`), children: `statement`* | 命名空间 `namespace X {}` |
| `internal_module` | -- | 内部模块 |
| `import_alias` | name, value | `import X = require(...)` |
| `ambient_declaration` | children: `declaration`, `property_identifier`, `statement_block`, `type` | `declare` 声明 |

#### 参数节点 (TS 独有)

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `required_parameter` | name?(`identifier`), pattern?, type?, value?, decorator? | 必选参数 (含类型) |
| `optional_parameter` | name?(`identifier`), pattern?, type?, value?, decorator? | 可选参数 `x?: T` |

#### 修饰符

| 节点类型 | 说明 |
|----------|------|
| `accessibility_modifier` | `public` / `private` / `protected` |
| `override_modifier` | `override` |
| `readonly` (关键字) | `readonly` 修饰符 |

#### TS 独有表达式

| 节点类型 | 字段 | 说明 |
|----------|------|------|
| `as_expression` | children: `expression`, `type` | `expr as Type` 类型断言 |
| `satisfies_expression` | children: `expression`, `type` | `expr satisfies Type` |
| `type_assertion` | children: `type`, `expression` | `<Type>expr` 旧式断言 |
| `instantiation_expression` | -- | 泛型调用表达式 |
| `non_null_expression` | children: `expression` | `expr!` 非空断言 |

### 增强的 JS 共有节点 (字段变更)

| 节点类型 | 新增字段 | 说明 |
|----------|----------|------|
| `arrow_function` | `return_type`, `type_parameters` | 箭头函数支持返回类型和类型参数 |
| `function_declaration` | `return_type`, `type_parameters` | 函数声明支持返回类型和类型参数 |
| `function_expression` | `return_type`, `type_parameters` | 函数表达式同上 |
| `generator_function` | `return_type`, `type_parameters` | Generator 同上 |
| `call_expression` | `type_arguments` | 调用表达式支持类型参数 `fn<T>()` |
| `catch_clause` | `type` | catch 子句支持类型注解 `catch (e: Error)` |
| `class` | `type_parameters` | 类支持类型参数 |
| `class_declaration` | `type_parameters` | 类声明支持类型参数 |
| `variable_declarator` | `type` | 变量声明支持类型注解 `const x: T = v` |
| `parenthesized_expression` | `type` | 括号表达式可含类型断言 |

### TSX node-types.json 额外节点

TSX 在 TypeScript 基础上恢复并扩展了 JSX 支持，额外包含:
- `jsx_element`, `jsx_self_closing_element`, `jsx_opening_element`, `jsx_closing_element`
- `jsx_attribute`, `jsx_expression`, `jsx_namespace_name`, `jsx_text`
- `html_character_reference`

TSX 的 `primary_expression` subtypes 包含 `jsx_element` 和 `jsx_self_closing_element`。

## SCM 查询模式

### highlights.scm (TypeScript 专用，层叠于 JS highlights 之上)

| 模式 | @capture | 说明 |
|------|----------|------|
| `(type_identifier) @type` | `@type` | 所有类型标识符 |
| `(predefined_type) @type.builtin` | `@type.builtin` | 内置类型 (string, number, boolean 等) |
| `((identifier) @type (#match? @type "^[A-Z]"))` | `@type` | 大写开头的标识符视为类型 |
| `(type_arguments "<" @punctuation.bracket ">" @punctuation.bracket)` | `@punctuation.bracket` | 类型参数的 `<>` 括号 |
| `(required_parameter (identifier) @variable.parameter)` | `@variable.parameter` | 必选参数名 |
| `(optional_parameter (identifier) @variable.parameter)` | `@variable.parameter` | 可选参数名 |
| `["abstract" "declare" "enum" "export" "implements" "interface" "keyof" "namespace" "private" "protected" "public" "type" "readonly" "override" "satisfies"]` | `@keyword` | TypeScript 额外关键字 |

TypeScript 层叠使用 JavaScript 的 `highlights.scm`，因此 JS 中定义的所有高亮规则也适用于 TS。包括:
- 变量/属性/函数/方法高亮
- 构造函数/常量识别
- 内置变量/函数识别
- 字面量/注释高亮
- 运算符/关键字/括号

TSX 额外层叠 `highlights-jsx.scm`，因此 JSX 标签和属性高亮也适用于 TSX。

### locals.scm (TypeScript 专用，层叠于 JS locals)

| 模式 | @capture | 说明 |
|------|----------|------|
| `(required_parameter (identifier) @local.definition)` | `@local.definition` | 必选参数定义 |
| `(optional_parameter (identifier) @local.definition)` | `@local.definition` | 可选参数定义 |

TypeScript 层叠使用 JavaScript 的 `locals.scm`，因此 JS 中定义的作用域和引用规则也适用。

### tags.scm (TypeScript 专用，层叠于 JS tags)

| 模式 | @capture | 说明 |
|------|----------|------|
| `(function_signature name: (identifier) @name) @definition.function` | `@definition.function` | 函数签名 (无函数体) 的定义提取 |
| `(method_signature name: (property_identifier) @name) @definition.method` | `@definition.method` | 方法签名 (接口中) |
| `(abstract_method_signature name: (property_identifier) @name) @definition.method` | `@definition.method` | 抽象方法签名 |
| `(abstract_class_declaration name: (type_identifier) @name) @definition.class` | `@definition.class` | 抽象类声明 |
| `(module name: (identifier) @name) @definition.module` | `@definition.module` | 命名空间/模块定义 |
| `(interface_declaration name: (type_identifier) @name) @definition.interface` | `@definition.interface` | 接口定义 |
| `(type_annotation (type_identifier) @name) @reference.type` | `@reference.type` | 类型注解中的类型引用 |
| `(new_expression constructor: (identifier) @name) @reference.class` | `@reference.class` | new 表达式中的类引用 |

TypeScript 层叠使用 JavaScript 的 `tags.scm`，因此 JS 中定义的函数/类/方法/调用等标签提取也适用于 TS。注意 TS 中的 `new_expression` constructor 使用 `identifier` 而非 JS 的通配 `_`。

## 结构化提取要点

### 函数/方法提取

- **函数声明**: `function_declaration` — 增加 `return_type` 和 `type_parameters` 字段
- **函数签名**: `function_signature` — 只有签名没有函数体，常用于 `declare` 上下文
- **方法签名**: `method_signature` — 接口中的方法签名
- **抽象方法**: `abstract_method_signature` — 抽象类中的方法
- **参数形式**: TypeScript 区分 `required_parameter` 和 `optional_parameter`，两者都有 `type` 和 `name` 字段

### 类/接口/结构体提取

- **抽象类**: `abstract_class_declaration`，name 类型为 `type_identifier`
- **普通类**: `class_declaration`，增加 `type_parameters` 字段
- **接口**: `interface_declaration`，body 为 `object_type`
- **类成员**:
  - `public_field_definition` (替代 JS 的 `field_definition`)
  - `method_signature` (接口方法)
  - `abstract_method_signature` (抽象方法)
  - `index_signature` (索引签名)
  - 保留了 `method_definition` 和 `class_static_block`
- **访问修饰符**: `accessibility_modifier` (public/private/protected), `override_modifier`

### 导入/模块提取

- **import**: 继承 JS 的 `import_statement`，增加 `import_alias` (`import X = require(...)`)
- **命名空间**: `module` 节点，children 包含语句列表
- **declare**: `ambient_declaration` 包裹其他声明
- **导出**: 继承 JS 的 `export_statement`

### 类型系统提取

- **类型注解**: `type_annotation` 节点 (`: Type`)，出现在变量、参数、返回类型等位置
- **类型断言**: `as_expression` (`as Type`), `type_assertion` (`<Type>expr`)
- **类型守卫**: `type_predicate` (`x is T`), `asserts` (`asserts x`)
- **泛型**: `type_parameters` 定义泛型参数, `type_arguments` 使用泛型, `generic_type` 泛型类型引用
- **内置类型**: `predefined_type` 覆盖所有内置类型
- **高级类型**: `conditional_type`, `mapped_type`, `template_literal_type`, `infer_type`

### 注释/文档提取

- 继承 JS 的注释处理方式
- `tags.scm` 中 TypeScript 函数签名也有文档提取 (通过 JS 层叠)
- 接口和抽象类定义也支持文档提取

### 特殊构造

- **Enum**: `enum_declaration` -> `enum_body` -> `enum_assignment`
- **Type Alias**: `type_alias_declaration` (name + value)
- **Satisfies**: `satisfies_expression` (TS 4.9+)
- **Non-null**: `non_null_expression` (`expr!`)
- **Decorators**: 与 JS 相同的 `decorator` 节点
- **Keyof**: 通过 `index_type_query` 节点
- **Const Type Parameter**: `const` 作为 `primary_type` 子类型
- **Instantiation Expression**: `instantiation_expression` 用于泛型表达式

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构
- [tsl-javascript.md](tsl-javascript.md) -- JavaScript 基础分析 (TS 层叠继承)

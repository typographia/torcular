# Groovy Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Groovy
- **文件扩展名**: `.groovy`, `.gradle`
- **上游仓库**: https://github.com/Decodetalkers/tree-sitter-groovy (由 Decodetalkers 维护)
- **版本**: 0.1.0

## AST 节点类型 (grammar.js)

**注意**: Groovy 语法仓库未包含预生成的 `node-types.json` 文件。以下节点类型信息通过分析 `grammar.js` 推导得出。

### 根节点与顶层结构

| 节点类型 | 字段/children | 说明 |
|---|---|---|
| `source_file` | children: shebang (optional), command (repeat) | 根节点，含可选 shebang 和多个命令 |
| `command` | children: _command_unit (repeat1), 换行/分号 | 命令行 (Groovy 脚本的基本执行单元) |
| `end_command` | children: _command_unit (repeat1) | 块结束命令 |

### 核心结构

| 节点类型 | 字段/children | 说明 |
|---|---|---|
| `block` | children: _command_unit, command (repeat), end_command (optional) | 代码块 `{ ... }` |
| `unit` | children: _unit, 可选 `.` 链式 _unit/string | 标识符单元 (含点号链式访问) |
| `func` | children: identifier/generics_class, arg_block | 函数调用 (标识符 + 参数块) |
| `arg_block` | children: _args (optional) | 参数块 `(...)` |
| `decorate` | children: `@`, identifier | 注解 `@Name` |

### 辅助节点

| 节点类型 | 字段/children | 说明 |
|---|---|---|
| `_command_unit` | (choice) | 命令单元: decorate, list, unit, operators, string, number, arg_spliter, block |
| `_unit` | (choice) | 单元: identifier, generics_class, func |
| `_args` | children: string/unit/list/operators/arg_block/number (repeat with arg_spliter) | 参数列表 |
| `generics_class` | field: `generics_type` (identifier) + child: identifier | 泛型 `Name<Type>` |
| `arg_spliter` | choice(",", ":") | 参数分隔符 |
| `leading_key` | `$` | 字符串插值前缀 |

### 字符串

| 节点类型 | 字段/children | 说明 |
|---|---|---|
| `string` | (choice: 单引号字符串 / 双引号字符串) | 字符串字面量。双引号支持 `$identifier` 和 `${...}` 插值 |
| `escape_sequence` | token.immediate: `\\` + escape code | 转义序列 |
| `list` | children: _args (optional) | 列表 `[...]` |

### 数值

| 节点类型 | 说明 |
|---|---|
| `number` | 数值字面量 (支持十进制、十六进制 0x、二进制 0b、八进制 0o、BigInt 后缀 n、浮点、科学记数法) |

### 标识符与运算符

| 节点类型 | 说明 |
|---|---|
| `identifier` | 标识符正则: `[A-Za-z\u00C0-\uFFFE$_][A-Za-z\u00C0-\uFFFE\d_]*` |
| `operators` | 运算符: `+=`, `=`, `-=`, `+`, `-`, `~`, `->`, `&`, `\|`, `!=`, `!` |

### 注释 (extras)

| 节点类型 | 说明 |
|---|---|
| `line_comment` | 行注释 `//...` |
| `block_comment` | 块注释 `/* ... */` |
| `shebang` | shebang `#!...` |

## SCM 查询模式

### highlights.scm (test/queries/highlights.scm)

**注意**: 此 highlights 文件位于 `test/queries/` 目录下，为测试版本。

#### 变量

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(unit (identifier) @variable)` | `@variable` | unit 中的标识符 |
| `(string (identifier) @variable)` | `@variable` | 字符串中的标识符 |

#### 转义序列

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(escape_sequence)` | `@string.escape` | 转义序列 |

#### 命名空间

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(block (unit (identifier) @namespace))` | `@namespace` | block 级别 unit 的标识符 |

#### 函数

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(func (identifier) @function)` | `@function` | func 节点中的标识符 |

#### 数字与布尔

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(number)` | `@number` | 数值字面量 |
| `((identifier) @boolean (#any-of? @boolean "true" "false" "True" "False" "null"))` | `@boolean` | 布尔和 null 标识符 |

#### 常量

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `((identifier) @constant (#lua-match? @constant "^[A-Z][A-Z%d_]*$"))` | `@constant` | 全大写标识符 |

#### 类型定义

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `((identifier) @type.definition (#any-of? @type.definition "string" "String" "Map" "Object" "Boolean" "Integer" "List" "void" "id" "version" "apply" "implementation" "testImplementation" "androidTestImplementation" "debugImplementation"))` | `@type.definition` | 类型/Gradle DSL 关键字 |

#### 关键字

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `((identifier) @keyword (#any-of? @keyword "static" "abstract" "protected" "private" "public" "class" "def" "import" "package" "assert" "extends" "implements" "instanceof" "interface" "new"))` | `@keyword` | 修饰符与声明关键字 |

#### 异常

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `((identifier) @exception (#any-of? @exception "throw" "finally" "try" "catch"))` | `@exception` | 异常处理关键字 |

#### 字符串与注释

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(string)` | `@string` | 字符串 |
| `[(line_comment) (block_comment)]` | `@comment` / `@spell` | 注释 |
| `((block_comment) @comment.documentation (#lua-match? @comment.documentation "^/[*][*][^*].*[*]/$"))` | `@comment.documentation` | Javadoc 风格块注释 |
| `((line_comment) @comment.documentation (#lua-match? @comment.documentation "^///[^/]"))` | `@comment.documentation` | 三斜线文档注释 |
| `((line_comment) @comment.documentation (#lua-match? @comment.documentation "^///$"))` | `@comment.documentation` | 单独三斜线注释 |

#### 运算符与标点

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `(operators)` | `@operator` | 运算符 |
| `(leading_key)` | `@operator` | $ 插值前缀 |
| `["(" ")" "[" "]" "{" "}"]` | `@punctuation.bracket` | 括号 |

### injections.scm (test/queries/injections.scm)

| S-expression 模式 | @capture | 说明 |
|---|---|---|
| `[(block_comment) (line_comment)]` | `@comment` | 注释中注入语言 (用于后续解析) |

### tags.scm

Groovy 语法无 tags.scm 文件。

### locals.scm

Groovy 语法无 locals.scm 文件。

## 结构化提取要点

### 语法完整性限制

Groovy tree-sitter 语法 (v0.1.0) 是一个早期实现，存在以下限制：

- **无 node-types.json**: 未包含预生成的节点类型定义文件
- **简化的 AST 结构**: 语法将 Groovy 代码建模为扁平的 `command` 序列，而非传统的语句/声明层次
- **缺少专用节点**: 没有专门的 class_declaration, method_declaration, import_declaration 等节点
- **所有标识符统一**: 使用统一的 `identifier` 节点，关键字/类型/方法名依赖 highlights.scm 中的模式匹配区分

### 函数/方法提取

Groovy 中的函数调用通过 `func` 节点表示：

- `func` = `identifier` + `arg_block` (参数块)
- 函数名通过 `(func (identifier) @function)` 模式提取
- 泛型函数通过 `generics_class` + `arg_block` 表示

### 类提取

Groovy 的类声明没有专用节点。需通过以下方式间接识别：

- `((identifier) @keyword (#eq? @keyword "class"))` 匹配 class 关键字
- 后续 `unit` 中的 `identifier` 为类名
- 类体通过 `block` 节点表示

### Gradle DSL 提取

highlights.scm 包含 Gradle 构建脚本的特定标识符识别：

- `apply`, `implementation`, `testImplementation`, `androidTestImplementation`, `debugImplementation` 被标记为 `@type.definition`
- 这表明该语法部分面向 Gradle 构建脚本分析

### 字符串插值

双引号字符串支持两种插值形式：

- `$identifier`：通过 `leading_key` + `identifier` 表示
- `${expression}`：通过 `leading_key` + `{` + `_command_unit` + `}` 表示

### 注释提取

- `line_comment`：`//...`
- `block_comment`：`/* ... */`
- `shebang`：`#!...`
- Javadoc 风格注释通过 `#lua-match?` 检测 (`/** ... */`)

### 与其他 JVM 语言的对比

| 特性 | Java | Kotlin | Scala | Groovy |
|---|---|---|---|---|
| node-types.json | 完整 | 完整 | 完整 | 缺失 |
| class 专用节点 | class_declaration | class_declaration | class_definition | 无 |
| method 专用节点 | method_declaration | function_declaration | function_definition | 无 (func 为调用) |
| imports 专用节点 | import_declaration | import_header | import_declaration | 无 |
| highlights.scm | 完整 | 完整 | 完整 | 基础 (test 版) |
| tags.scm | 有 | 有 | 有 | 无 |
| locals.scm | 无 | 无 | 有 | 无 |
| injections.scm | 无 | 无 | 无 | 基础 (仅注释) |

## See also

- [tsl-java.md](tsl-java.md) -- Java TSLP 分析
- [tsl-kotlin.md](tsl-kotlin.md) -- Kotlin TSLP 分析
- [tsl-scala.md](tsl-scala.md) -- Scala TSLP 分析

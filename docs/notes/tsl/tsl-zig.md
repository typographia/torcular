# Zig Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Zig
- **文件扩展名**: `.zig`
- **上游仓库**: tree-sitter/tree-sitter-zig (上游 package.json 未指定 repository 字段)
- **TSLP 修订**: 0.0.1

## AST 节点类型 (node-types.json)

### 核心结构节点

| 节点类型 | 字段 | 说明 |
|---------|------|------|
| `source_file` | children: `ComptimeDecl`, `ContainerField`, `Decl`, `TestDecl`, `container_doc_comment`, `doc_comment` | 顶层文件节点 |
| `ContainerDecl` | children: `ComptimeDecl`, `ContainerDeclType`, `ContainerField`, `Decl`, `TestDecl`, `container_doc_comment`, `doc_comment` | 容器声明 (struct/union/enum/opaque) |
| `ContainerDeclType` | children: 多种表达式和 ErrorUnionExpr | 容器类型修饰符 (包含对齐、地址空间等) |
| `ContainerField` | field `field_member`: `IDENTIFIER`; children: `ArrayTypeStart`, `ByteAlign`, `doc_comment` 等 | 容器字段 |
| `Decl` | children: `FnProto`, `VarDecl`, `STRINGLITERALSINGLE` 等 | 顶层声明 (函数或变量) |
| `VarDecl` | field `variable_type_function`: `IDENTIFIER`; children: `AddrSpace`, `ByteAlign`, `LinkSection` 等 | 变量声明 |
| `FnProto` | field `function`: `IDENTIFIER`, `exception`: `!`; children: `AddrSpace`, `ByteAlign`, `CallConv`, `LinkSection`, `ParamDeclList` | 函数原型/签名 |
| `TestDecl` | children: `Block`, `IDENTIFIER`, `STRINGLITERALSINGLE`, `doc_comment` | 测试声明 |
| `ComptimeDecl` | children: `Block` | comptime 块声明 |

### 表达式/语句节点

| 节点类型 | 字段 | 说明 |
|---------|------|------|
| `Block` | children: `Statement` | 代码块 |
| `Statement` | children: `AssignExpr`, `BlockExprStatement`, `IfStatement`, `LabeledStatement`, `SwitchExpr`, `VarDecl` | 语句 |
| `AssignExpr` | children: `AssignOp`, 各种表达式 | 赋值表达式 |
| `BinaryExpr` | fields: `left`, `operator`(AdditionOp/BitShiftOp/BitwiseOp/CompareOp/MultiplyOp/and/or), `right` | 二元表达式 |
| `UnaryExpr` | fields: `left`, `operator`(PrefixOp) | 一元表达式 |
| `IfExpr` / `IfStatement` | children: `IfPrefix`, `Payload`, 各表达式 | if 表达式/语句 |
| `SwitchExpr` | children: `SwitchProng` | switch 表达式 |
| `SwitchProng` | children: `AssignExpr`, `PtrIndexPayload`, `SwitchCase` | switch 分支 |
| `SwitchCase` | children: `SwitchItem` | switch 条件项 |
| `ForExpr` / `ForStatement` | children: `ForPrefix`, `Payload` | for 循环 |
| `ForPrefix` | children: `ForArgumentsList`, `PtrListPayload` | for 前缀 |
| `WhileExpr` / `WhileStatement` | children: `WhilePrefix`, `Payload` | while 循环 |
| `WhilePrefix` | children: `PtrPayload`, `WhileContinueExpr` | while 前缀 (含 continue 表达式) |
| `LoopExpr` / `LoopStatement` | 循环表达式/语句 (for/while 的联合节点) |
| `SuffixExpr` | fields: `variable_type_function`: `IDENTIFIER`, `field_constant`: `IDENTIFIER`; children: `FieldOrFnCall`, `FnCallArguments` 等 | 后缀表达式 (字段访问/函数调用) |
| `FieldOrFnCall` | fields: `field_access`: `IDENTIFIER`, `function_call`: `IDENTIFIER`; children: `FnCallArguments` | 字段访问或函数调用 |
| `ErrorUnionExpr` | field `exception`: `!`; children: `PrefixTypeOp`, `SuffixExpr` | 错误联合表达式 |
| `InitList` | children: `FieldInit` 等 | 初始化列表 (结构体/数组字面量) |
| `FieldInit` | field `field_member`: `IDENTIFIER` | 字段初始化 |
| `AsmExpr` | 内联汇编表达式 |
| `GroupedExpr` | 括号分组表达式 |

### 类型/参数节点

| 节点类型 | 字段 | 说明 |
|---------|------|------|
| `PrefixTypeOp` | children: `PtrTypeStart`, `SliceTypeStart`, `ArrayTypeStart`, `ByteAlign`, `AddrSpace` | 类型前缀操作 (指针/切片/数组) |
| `PtrTypeStart` | 指针类型前缀 |
| `SliceTypeStart` | 切片类型前缀 |
| `ArrayTypeStart` | 数组类型前缀 |
| `BuildinTypeExpr` | 内置类型表达式 |
| `ParamDecl` | field `parameter`: `IDENTIFIER`; children: `ParamType`, `doc_comment` | 参数声明 |
| `ParamDeclList` | children: `ParamDecl` | 参数列表 |
| `ParamType` | children: `ErrorUnionExpr`, `PrefixTypeOp` | 参数类型 |
| `Payload` | field `variable`: `IDENTIFIER` | for/if/while 的捕获变量 (值) |
| `PtrPayload` | field `variable`: `IDENTIFIER` | 指针捕获变量 |
| `PtrIndexPayload` | field `variable`: `IDENTIFIER`(multiple) | 指针索引捕获 |
| `PtrListPayload` | field `variable`: `IDENTIFIER`(multiple) | for 循环指针捕获列表 |
| `ErrorSetDecl` | field `field_constant`: `IDENTIFIER`(multiple); children: `doc_comment` | 错误集声明 |
| `BlockLabel` / `BreakLabel` | children: `IDENTIFIER` | 块标签 / break 标签 |

## SCM 查询模式

### highlights.scm

| S-expression 模式 | @capture 名称 | 匹配说明 |
|---|---|---|
| `[(container_doc_comment) (doc_comment) (line_comment)]` | `@comment @spell` | 注释 (container_doc_comment, doc_comment, line_comment) |
| `[variable: (IDENTIFIER) variable_type_function: (IDENTIFIER)]` | `@variable` | 变量和变量/类型/函数标识符 |
| `parameter: (IDENTIFIER)` | `@parameter` | 参数 |
| `[field_member: (IDENTIFIER) field_access: (IDENTIFIER)]` | `@field` | 字段成员/字段访问 |
| `([variable_type_function: (IDENTIFIER) field_access: (IDENTIFIER) parameter: (IDENTIFIER)] @type (#match? @type "^[A-Z]([a-z]+[A-Za-z0-9]*)*$"))` | `@type` | TitleCase 命名的标识符推断为类型 |
| `([variable_type_function: (IDENTIFIER) field_access: (IDENTIFIER) parameter: (IDENTIFIER)] @function (#match? @function "^[a-z]+([A-Z][a-z0-9]*)+$"))` | `@function` | camelCase 命名的标识符推断为函数 |
| `([variable_type_function: (IDENTIFIER) field_access: (IDENTIFIER)] @constant (#match? @constant "^[A-Z][A-Z_0-9]+$"))` | `@constant` | 全大写标识符推断为常量 |
| `[function_call: (IDENTIFIER) function: (IDENTIFIER)]` | `@function` | 函数调用标识符 |
| `exception: "!"` | `@exception` | 错误联合运算符 `!` |
| `((IDENTIFIER) @variable.builtin (#eq? @variable.builtin "_"))` | `@variable.builtin` | 下划线 `_` 为内置丢弃变量 |
| `(PtrTypeStart "c" @variable.builtin)` | `@variable.builtin` | C 指针前缀 `c` |
| `((ContainerDeclType [(ErrorUnionExpr) "enum"]) (ContainerField (IDENTIFIER) @constant))` | `@constant` | enum 容器中的字段识别为常量 |
| `field_constant: (IDENTIFIER)` | `@constant` | 字段常量 |
| `(BUILTINIDENTIFIER)` | `@function.builtin` | 内置函数标识符 (如 @import) |
| `((BUILTINIDENTIFIER) @include (#any-of? @include "@import" "@cImport"))` | `@include` | @import 和 @cImport 识别为导入 |
| `(INTEGER)` | `@number` | 整数 |
| `(FLOAT)` | `@float` | 浮点数 |
| `["true" "false"]` | `@boolean` | 布尔值 |
| `[(LINESTRING) (STRINGLITERALSINGLE)]` | `@string @spell` | 字符串 |
| `(CHAR_LITERAL)` | `@character` | 字符字面量 |
| `(EscapeSequence)` | `@string.escape` | 转义序列 |
| `(FormatSequence)` | `@string.special` | 格式化序列 |
| `(BreakLabel (IDENTIFIER))` | `@label` | break 标签 |
| `(BlockLabel (IDENTIFIER))` | `@label` | 块标签 |
| `["asm" "defer" "errdefer" "test" "struct" "union" "enum" "opaque" "error"]` | `@keyword` | 关键字 |
| `["async" "await" "suspend" "nosuspend" "resume"]` | `@keyword.coroutine` | 协程关键字 |
| `["fn"]` | `@keyword.function` | 函数声明关键字 |
| `["and" "or" "orelse"]` | `@keyword.operator` | 关键字运算符 |
| `["return"]` | `@keyword.return` | return 关键字 |
| `["if" "else" "switch"]` | `@conditional` | 条件关键字 |
| `["for" "while" "break" "continue"]` | `@repeat` | 循环关键字 |
| `["usingnamespace"]` | `@include` | usingnamespace 导入 |
| `["try" "catch"]` | `@exception` | try/catch 异常处理 |
| `["anytype" (BuildinTypeExpr)]` | `@type.builtin` | 内置类型 (anytype 和其他如 u8, bool 等) |
| `["const" "var" "volatile" "allowzero" "noalias"]` | `@type.qualifier` | 类型限定符 |
| `["addrspace" "align" "callconv" "linksection"]` | `@storageclass` | 存储类说明符 |
| `["comptime" "export" "extern" "inline" "noinline" "packed" "pub" "threadlocal"]` | `@attribute` | 属性关键字 |
| `["null" "unreachable" "undefined"]` | `@constant.builtin` | 内置常量 |
| `[(CompareOp) (BitwiseOp) (BitShiftOp) (AdditionOp) (AssignOp) (MultiplyOp) (PrefixOp) "*" "**" "->" ".?" ".*" "?"]` | `@operator` | 运算符 |
| `[";" "." "," ":"]` | `@punctuation.delimiter` | 分隔符 |
| `[".." "..."]` | `@punctuation.special` | 特殊标点 (范围) |
| `["[" "]" "(" ")" "{" "}" (Payload "\|") (PtrPayload "\|") (PtrIndexPayload "\|")]` | `@punctuation.bracket` | 括号和 payload 分隔符 |
| `(ERROR)` | `@error` | 解析错误 |

### injections.scm

| S-expression 模式 | 设置 | 说明 |
|---|---|---|
| `[(container_doc_comment) (doc_comment) (line_comment)] @injection.content` | `(#set! injection.language "comment")` | 将注释注入为 comment 语言解析 |

## 结构化提取要点

### 函数/方法提取

Zig 的函数通过 `FnProto` (函数原型) 和 `Decl` (声明包装) 表示:
- **`FnProto`** fields:
  - `function`: `IDENTIFIER` -- 函数名
  - `exception`: `!` -- 是否返回错误联合类型
- **子节点**: `ParamDeclList` (参数), `AddrSpace`, `ByteAlign`, `CallConv`, `LinkSection`
- 函数体通过 `Decl` 的子节点 (Block 等) 或 `SuffixExpr` 内联提供
- 函数声明结构: `fn name(params) type { body }`

### 类/结构体/协议提取

Zig 没有类。其容器类型通过 `ContainerDecl` 表示:
- **`ContainerDecl`** children: `ContainerDeclType` + `ContainerField` + `Decl` + `TestDecl` + `ComptimeDecl`
- `ContainerDeclType` 中包含具体的关键字: `struct`, `union`, `enum`, `opaque`
- `ContainerField` field `field_member`: `IDENTIFIER` -- 字段名
- Zig 结构体是值类型，无继承

### 导入提取

Zig 的导入通过内置函数实现:
- `@import("path")` -- 通过 `BUILTINIDENTIFIER` + `@include` 捕获
- `@cImport` -- C 导入
- `usingnamespace` -- 通过 `@include` 捕获

### 注释/文档提取

Zig 有三种注释类型:
- `line_comment` -- 普通行注释 (`//`)
- `doc_comment` -- 文档注释 (`///`)
- `container_doc_comment` -- 容器文档注释 (`//!`)

所有注释都通过 injections.scm 注入为 comment 语言。`doc_comment` 和 `container_doc_comment` 也出现在 `ContainerDecl`、`ContainerField`、`ParamDecl`、`TestDecl`、`ErrorSetDecl` 的子节点中，关联到具体声明。

### 特殊构造

- **comptime**: `ComptimeDecl` 节点 -- 编译时执行块; `comptime` 关键字也用于表达式和语句
- **Error Sets**: `ErrorSetDecl` field `field_constant` -- 定义错误类型集合
- **Error Union**: `ErrorUnionExpr` field `exception` (`!`) -- 错误联合类型 (如 `!void`, `error{Foo}!int`)
- **Payload 捕获**: `Payload`, `PtrPayload`, `PtrIndexPayload`, `PtrListPayload` -- 用于 for/if/while/switch 中的变量捕获
- **标签**: `BlockLabel`, `BreakLabel` -- 块和 break 的标签
- **内联汇编**: `AsmExpr`, `AsmOutput`, `AsmInput`, `AsmInputItem`, `AsmOutputItem`, `AsmClobbers`
- **Built-in Functions**: `BUILTINIDENTIFIER` -- 所有 `@` 开头的内置函数 (如 `@import`, `@cImport`, `@intCast` 等)
- **类型系统**: `PrefixTypeOp` 包含 `PtrTypeStart` (指针 `*`), `SliceTypeStart` (切片 `[]`), `ArrayTypeStart` (数组 `[N]`), `ByteAlign` (对齐 `align(N)`), `AddrSpace` (地址空间 `addrspace(N)`)
- **链接控制**: `LinkSection` (`linksection(...)`) 和 `CallConv` (`callconv(...)`)
- **Testing**: `TestDecl` 节点包含测试名 (`IDENTIFIER` 或 `STRINGLITERALSINGLE`) 和测试体 (`Block`)
- **初始化列表**: `InitList` 和 `FieldInit` (field `field_member`) 用于结构体/数组字面量
- **字符串格式化**: `FormatSequence` 在字符串中识别格式化占位符
- **不透明类型**: `opaque` 关键字
- **usingnamespace**: 将另一个容器的声明导入当前作用域

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构

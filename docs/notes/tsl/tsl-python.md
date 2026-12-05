# Python Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Python
- **文件扩展名**: `.py`
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-python
- **TSLP 修订**: v0.25.0

## AST 节点类型 (node-types.json)

### 核心结构节点

| 节点类型 | 字段 (Fields) | 子节点 (Children) | 说明 |
|---------|--------------|-------------------|------|
| `module` | - | `_compound_statement`, `_simple_statement` | 根节点，表示整个 Python 文件 |
| `block` | `alternative`: case_clause | `_compound_statement`, `_simple_statement` | 代码块，用于函数体、类体等 |
| `class_definition` | `name`: identifier, `body`: block, `superclasses`: argument_list, `type_parameters`: type_parameter | - | 类定义 |
| `function_definition` | `name`: identifier, `parameters`: parameters, `body`: block, `return_type`: type, `type_parameters`: type_parameter | - | 函数定义 |
| `decorated_definition` | `definition`: class_definition / function_definition | `decorator` | 带装饰器的定义 |
| `decorator` | - | `expression` | 装饰器表达式 |

### 语句节点

| 节点类型 | 字段 (Fields) | 说明 |
|---------|--------------|------|
| `if_statement` | `condition`, `consequence`: block, `alternative`: elif_clause / else_clause | if 条件语句 |
| `elif_clause` | `condition`, `consequence`: block | elif 子句 |
| `else_clause` | `body`: block | else 子句 |
| `for_statement` | `left`: pattern, `right`: expression, `body`: block, `alternative`: else_clause | for 循环 |
| `while_statement` | `condition`, `body`: block, `alternative`: else_clause | while 循环 |
| `try_statement` | `body`: block | 子节点: except_clause, else_clause, finally_clause |
| `with_statement` | `body`: block | 子节点: with_clause |
| `with_clause` | - | 子节点: with_item |
| `with_item` | `value`: expression | with 上下文管理项 |
| `match_statement` | `subject`: expression, `body`: block | match 模式匹配语句 (Python 3.10+) |
| `import_statement` | `name`: dotted_name / aliased_import | import 语句 |
| `import_from_statement` | `module_name`: dotted_name / relative_import, `name`: dotted_name / aliased_import | from...import 语句 |
| `return_statement` | - | 子节点: expression / expression_list |
| `raise_statement` | `cause`: expression | 子节点: expression / expression_list |
| `assert_statement` | - | 子节点: expression |
| `global_statement` | - | 子节点: identifier |
| `nonlocal_statement` | - | 子节点: identifier |
| `pass_statement` | - | pass 空语句 |
| `break_statement` | - | break 语句 |
| `continue_statement` | - | continue 语句 |
| `delete_statement` | - | 子节点: expression / expression_list |
| `expression_statement` | - | 子节点: assignment / augmented_assignment / expression / tuple_expression / yield |

### 表达式/语句节点

| 节点类型 | 字段 (Fields) | 说明 |
|---------|--------------|------|
| `assignment` | `left`: pattern, `right`: expression, `type`: type | 赋值表达式 |
| `augmented_assignment` | `left`: pattern, `operator` (`+=`, `-=`, etc.), `right`: expression | 增量赋值 |
| `call` | `function`: primary_expression, `arguments`: argument_list / generator_expression | 函数调用 |
| `argument_list` | - | 子节点: expression, keyword_argument, list_splat, dictionary_splat |
| `keyword_argument` | `name`: identifier, `value`: expression | 关键字参数 |
| `binary_operator` | `left`: primary_expression, `operator`, `right`: primary_expression | 二元运算 |
| `boolean_operator` | `left`: expression, `operator` (and/or), `right`: expression | 布尔运算 |
| `comparison_operator` | `operators` (多个比较运算符) | 子节点: primary_expression |
| `unary_operator` | `operator` (+/-/~), `argument`: primary_expression | 一元运算 |
| `not_operator` | `argument`: expression | not 运算 |
| `conditional_expression` | - | 子节点: expression (三元表达式 a if b else c) |
| `lambda` | `parameters`: lambda_parameters, `body`: expression | lambda 表达式 |
| `named_expression` | `name`: identifier, `value`: expression | 海象运算符 := |
| `await` | - | 子节点: primary_expression |
| `attribute` | `object`: primary_expression, `attribute`: identifier | 属性访问 (obj.attr) |
| `subscript` | `value`: primary_expression, `subscript`: expression / slice | 下标访问 |
| `slice` | - | 子节点: expression |
| `yield` | - | 子节点: expression / expression_list |
| `as_pattern` | `alias`: as_pattern_target | 模式匹配中的 as 模式 |

### 类型/特殊节点

| 节点类型 | 字段/子节点 | 说明 |
|---------|-----------|------|
| `type` | 子节点: expression / generic_type / union_type / member_type / constrained_type / splat_type | 类型注解 |
| `type_parameter` | 子节点: type | 类型参数 (Python 3.12+) |
| `generic_type` | 子节点: identifier, type_parameter | 泛型类型 |
| `union_type` | 子节点: type | 联合类型 (A \| B) |
| `member_type` | 子节点: identifier, type | 成员类型 |
| `constrained_type` | 子节点: type | 约束类型 |
| `type_alias_statement` | `left`: type, `right`: type | 类型别名语句 (type X = Y) |
| `parameters` | 子节点: parameter | 函数参数列表 |
| `default_parameter` | `name`: identifier / tuple_pattern, `value`: expression | 默认参数 |
| `typed_parameter` | `type`: type, 子节点: identifier / list_splat_pattern / dictionary_splat_pattern | 带类型注解的参数 |
| `typed_default_parameter` | `name`: identifier, `type`: type, `value`: expression | 带类型和默认值的参数 |
| `keyword_separator` | - | `*` 分隔位置参数与关键字参数 |
| `positional_separator` | - | `/` 分隔仅位置参数 |
| `interpolation` | `expression`, `format_specifier`, `type_conversion` | f-string 插值表达式 |
| `string` | 子节点: string_start, string_content, string_end, interpolation | 字符串字面量 |
| `string_content` | 子节点: escape_sequence, escape_interpolation | 字符串内容 |
| `case_pattern` | 子节点: as_pattern / class_pattern / dict_pattern / list_pattern / tuple_pattern / union_pattern / keyword_pattern 等 | match-case 模式 |
| `case_clause` | `consequence`: block, `guard`: if_clause | 子节点: case_pattern |
| `class_pattern` | 子节点: dotted_name, case_pattern | 类解构模式 |
| `dict_pattern` | `key`, `value` | 字典解构模式 |
| `keyword_pattern` | 子节点: 各类模式 | 关键字模式 |

### 集合/推导式节点

| 节点类型 | 说明 |
|---------|------|
| `list` | 列表字面量 |
| `tuple` | 元组字面量 |
| `set` | 集合字面量 |
| `dictionary` | 字典字面量，子节点: pair / dictionary_splat |
| `pair` | 字典键值对，字段: key, value |
| `list_comprehension` | 列表推导式 |
| `set_comprehension` | 集合推导式 |
| `dictionary_comprehension` | 字典推导式 |
| `generator_expression` | 生成器表达式 |
| `for_in_clause` | 推导式中 for 子句 |
| `if_clause` | 推导式中 if 过滤子句 |

### 导入相关节点

| 节点类型 | 字段 | 说明 |
|---------|------|------|
| `aliased_import` | `name`: dotted_name, `alias`: identifier | 别名导入 (import X as Y) |
| `dotted_name` | 子节点: identifier | 点分名称 (a.b.c) |
| `relative_import` | 子节点: import_prefix, dotted_name | 相对导入 (from . import X) |
| `import_prefix` | - | 相对导入前缀 (点和点点) |
| `wildcard_import` | - | 通配符导入 (from X import *) |
| `future_import_statement` | `name`: dotted_name / aliased_import | from __future__ import |

## SCM 查询模式

### highlights.scm

1. `(identifier) @variable`
   - `@variable` -- 匹配所有标识符作为变量

2. `((identifier) @constructor (#match? @constructor "^[A-Z]"))`
   - `@constructor` -- 匹配以大写字母开头的标识符作为构造器/类名

3. `((identifier) @constant (#match? @constant "^[A-Z][A-Z_]*$"))`
   - `@constant` -- 匹配全大写标识符作为常量 (如 MAX_SIZE)

4. `(decorator) @function`
   - `@function` -- 匹配整个装饰器作为函数

5. `(decorator (identifier) @function)`
   - `@function` -- 匹配装饰器中的标识符

6. `(call function: (attribute attribute: (identifier) @function.method))`
   - `@function.method` -- 匹配方法调用 (obj.method())

7. `(call function: (identifier) @function)`
   - `@function` -- 匹配函数调用 (func())

8. `((call function: (identifier) @function.builtin) (#match? @function.builtin "^(abs|all|any|ascii|bin|bool|breakpoint|bytearray|bytes|callable|chr|classmethod|compile|complex|delattr|dict|dir|divmod|enumerate|eval|exec|filter|float|format|frozenset|getattr|globals|hasattr|hash|help|hex|id|input|int|isinstance|issubclass|iter|len|list|locals|map|max|memoryview|min|next|object|oct|open|ord|pow|print|property|range|repr|reversed|round|set|setattr|slice|sorted|staticmethod|str|sum|super|tuple|type|vars|zip|__import__)$"))`
   - `@function.builtin` -- 匹配 Python 内置函数调用

9. `(function_definition name: (identifier) @function)`
   - `@function` -- 匹配函数定义中的函数名

10. `(attribute attribute: (identifier) @property)`
    - `@property` -- 匹配属性访问中的属性名

11. `(type (identifier) @type)`
    - `@type` -- 匹配类型注解中的类型名

12. `[(none) (true) (false)] @constant.builtin`
    - `@constant.builtin` -- 匹配 None, True, False 内置常量

13. `[(integer) (float)] @number`
    - `@number` -- 匹配整数和浮点数

14. `(comment) @comment`
    - `@comment` -- 匹配注释

15. `(string) @string`
    - `@string` -- 匹配字符串

16. `(escape_sequence) @escape`
    - `@escape` -- 匹配转义序列

17. `(interpolation "{" @punctuation.special "}" @punctuation.special) @embedded`
    - `@punctuation.special` / `@embedded` -- 匹配 f-string 插值中的花括号和嵌入内容

18. 运算符列表 `["-" "-=" "!=" ...] @operator`
    - `@operator` -- 匹配所有运算符: `-`, `-=`, `!=`, `*`, `**`, `**=`, `*=`, `/`, `//`, `//=`, `/=`, `&`, `&=`, `%`, `%=`, `^`, `^=`, `+`, `->`, `+=`, `<`, `<<`, `<<=`, `<=`, `<>`, `=`, `:=`, `==`, `>`, `>=`, `>>`, `>>=`, `|`, `|=`, `~`, `@=`, `and`, `in`, `is`, `not`, `or`, `is not`, `not in`

19. 关键字列表 `["as" "assert" "async" "await" ...] @keyword`
    - `@keyword` -- 匹配所有关键字: `as`, `assert`, `async`, `await`, `break`, `class`, `continue`, `def`, `del`, `elif`, `else`, `except`, `exec`, `finally`, `for`, `from`, `global`, `if`, `import`, `lambda`, `nonlocal`, `pass`, `print`, `raise`, `return`, `try`, `while`, `with`, `yield`, `match`, `case`

### injections.scm

Python 无 injections.scm 文件。

### locals.scm

Python 无 locals.scm 文件。

### tags.scm

1. `(module (expression_statement (assignment left: (identifier) @name) @definition.constant))`
   - `@definition.constant` / `@name` -- 匹配模块级常量赋值 (如 `X = 1` 在模块顶层)

2. `(class_definition name: (identifier) @name) @definition.class`
   - `@definition.class` / `@name` -- 匹配类定义，提取类名用于代码导航

3. `(function_definition name: (identifier) @name) @definition.function`
   - `@definition.function` / `@name` -- 匹配函数定义，提取函数名用于代码导航

4. `(call function: [(identifier) @name (attribute attribute: (identifier) @name)]) @reference.call`
   - `@reference.call` / `@name` -- 匹配函数调用，提取被调用的函数名或方法名，用于引用跳转

## 结构化提取要点

### 函数/方法提取

- **函数定义**: `function_definition` 节点，字段 `name` 获取函数名，`parameters` 获取参数列表，`body` 获取函数体，`return_type` 获取返回类型注解，`type_parameters` 获取类型参数
- **装饰器函数**: 通过 `decorated_definition` 包装 `function_definition`，`decorator` 子节点包含装饰器表达式
- **Lambda 表达式**: `lambda` 节点，字段 `parameters` 和 `body`（单表达式）
- **函数调用**: `call` 节点，字段 `function` 为被调用函数，`arguments` 为参数列表
- **方法调用**: `call` 节点中 `function` 为 `attribute` 节点时为方法调用

### 类/模块提取

- **类定义**: `class_definition`，字段 `name`（类名）、`superclasses`（父类列表，argument_list）、`body`（类体 block）、`type_parameters`（类型参数）
- **模块**: 根节点为 `module`，包含 `_compound_statement` 和 `_simple_statement` 子节点
- **嵌套类**: 类体 block 中可包含 `class_definition`

### 导入提取

- **`import X`**: `import_statement` 节点，`name` 字段包含 `dotted_name` 或 `aliased_import`
- **`from X import Y`**: `import_from_statement` 节点，`module_name` 字段（dotted_name / relative_import），`name` 字段为导入列表
- **`import X as Y`**: `aliased_import` 节点，`name` 为原名，`alias` 为别名
- **`from . import X`**: `relative_import` 节点包含 `import_prefix` 和 `dotted_name`
- **`from __future__ import`**: `future_import_statement` 节点

### 注释/文档字符串提取

- **注释**: `comment` 节点（extra 节点，可出现在任何位置），以 `#` 开头
- **文档字符串 (docstring)**: Python 中 docstring 是函数/类/模块体 block 中的第一个 `expression_statement` 下的 `string` 节点，需要通过位置推断（无专用节点类型）

### 特殊构造

- **Match 语句 (Python 3.10+)**: `match_statement` 包含 `subject` 和 `body`（含 `case_clause` 节点），每个 `case_clause` 包含 `case_pattern`、`guard`（可选 `if_clause`）和 `consequence`（block）
- **f-string 插值**: `interpolation` 节点内嵌于 `string` 节点，包含 `expression`、`format_specifier`、`type_conversion`
- **海象运算符 `:=`**: `named_expression` 节点，字段 `name` 和 `value`
- **类型注解系统**: `type` 节点支持 `generic_type`（泛型）、`union_type`（联合类型 `A | B`）、`member_type`、`constrained_type`、`splat_type`（`*Ts`）
- **类型别名**: `type_alias_statement` 节点，字段 `left` 和 `right`（均为 `type`）
- **推导式**: `list_comprehension`、`set_comprehension`、`dictionary_comprehension` 均包含 `body` 和子节点 `for_in_clause`、`if_clause`
- **异步**: `async` 和 `await` 为关键字标记，`await` 节点包含 `primary_expression` 子节点
- **`*args` / `**kwargs`**: 通过 `list_splat_pattern` / `dictionary_splat_pattern` 参数节点表示
- **`/` 位置参数分隔符**: `positional_separator` 节点

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构

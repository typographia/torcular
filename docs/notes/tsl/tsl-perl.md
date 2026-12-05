# Perl Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: Perl
- **文件扩展名**: `.pm`, `.pl`, `.t`
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-perl
- **TSLP 修订**: v1.0.0
- **注意**: 本分析仅基于 highlights.scm 和 injections.scm；node-types.json 未在源码树中预编译生成

## AST 节点类型 (node-types.json)

> node-types.json 未包含在源码树中（通常由 tree-sitter 编译时自动生成）。以下节点类型信息基于 highlights.scm 和 injections.scm 中引用的节点类型推断。

### 从 highlights.scm 推断的核心节点类型

| 节点类型 | 推断说明 |
|---------|---------|
| `comment` | Perl 注释 (#...) |
| `pod` | POD 文档 |
| `number` | 数值字面量 |
| `version` | 版本号 (如 v5.38) |
| `string_literal` | 普通字符串 |
| `interpolated_string_literal` | 带插值的字符串 |
| `quoted_word_list` | qw() 词列表 |
| `command_string` | 命令字符串 (反引号 / qx) |
| `heredoc_content` | Heredoc 内容 |
| `heredoc_token` / `command_heredoc_token` / `heredoc_end` | Heredoc 标记 |
| `replacement` | 替换内容 (s/// 中的替换部分) |
| `transliteration_content` | 音译内容 (tr///) |
| `escape_sequence` / `escaped_delimiter` | 转义序列 |
| `quoted_regexp` / `match_regexp` / `regexp_content` | 正则表达式 |
| `autoquoted_bareword` | 自动引用的裸词 (如 => 左侧) |
| `use_statement` | use 语句 |
| `package_statement` | package 语句 |
| `class_statement` | class 语句 (Perl 5.38+) |
| `require_expression` | require 表达式 |
| `subroutine_declaration_statement` | 子程序声明 (sub name) |
| `method_declaration_statement` | 方法声明 (method name) |
| `attribute_name` / `attribute_value` | 属性名/值 |
| `function` | 函数标识符 |
| `function_call_expression` | 函数调用表达式 |
| `method_call_expression` | 方法调用表达式 |
| `func0op_call_expression` / `func1op_call_expression` | 零元/一元内置操作符调用 |
| `relational_expression` | 关系表达式 |
| `conditional_expression` | 条件表达式 (三元) |
| `phaser_statement` / `class_phaser_statement` | 阶段器 (BEGIN/END/INIT/CHECK/UNITCHECK) |
| `yadayada` | ... 占位符 (yada yada yada) |
| `label` / `statement_label` | 标签 |
| `eof_marker` | __END__ / __DATA__ 标记 |
| `data_section` | __DATA__ 之后的数据段 |
| `scalar` / `array` / `arraylen` / `hash` / `glob` | 变量类型 ($var, @arr, %hash, *glob) |
| `varname` / `filehandle` | 变量名/文件句柄 |
| `scalar_deref_expression` / `array_deref_expression` / `hash_deref_expression` / `glob_deref_expression` / `amper_deref_expression` | 解引用表达式 |
| `array_element_expression` / `slice_expression` | 数组元素/切片表达式 |
| `array_deref_expression` / `arraylen_deref_expression` / `hash_deref_expression` | 解引用变体 |
| `modifiers` | 正则修饰符 |
| `ERROR` | 解析错误 |

## SCM 查询模式

### highlights.scm

1. `((source_file . (comment) @preproc) (#lua-match? @preproc "^#!/"))`
   - `@preproc` -- 匹配 shebang 行 (#!/usr/bin/perl)

2. `["use" "no" "require"] @include`
   - `@include` -- 匹配模块导入/加载关键字

3. `["if" "elsif" "unless" "else"] @conditional`
   - `@conditional` -- 匹配条件语句关键字

4. `(conditional_expression ["?" ":"] @conditional.ternary)`
   - `@conditional.ternary` -- 匹配三元运算符 ? :

5. `["while" "until" "for" "foreach"] @repeat`
   - `@repeat` -- 匹配循环关键字

6. `("continue" @repeat (block))`
   - `@repeat` -- 匹配 continue 块（在循环上下文中）

7. `["try" "catch" "finally"] @exception`
   - `@exception` -- 匹配异常处理关键字 (Perl 5.34+ try/catch 语法或使用模块)

8. `"return" @keyword.return`
   - `@keyword.return` -- 匹配 return 关键字

9. `["sub" "method" "async" "extended"] @keyword.function`
   - `@keyword.function` -- 匹配函数/方法定义关键字

10. `["map" "grep" "sort"] @function.builtin`
    - `@function.builtin` -- 匹配内置列表处理函数 map/grep/sort

11. `["package" "class" "role"] @include`
    - `@include` -- 匹配命名空间声明关键字

12. `["defer" "do" "eval" "my" "our" "local" "dynamically" "state" "field" "last" "next" "redo" "goto" "undef" "await"] @keyword`
    - `@keyword` -- 匹配各类关键字

13. `(yadayada) @exception`
    - `@exception` -- 匹配 ... 占位符 (未实现标记)

14. `(phaser_statement phase: _ @keyword.phaser)`
    - `@keyword.phaser` -- 匹配阶段器 (BEGIN/END/INIT/CHECK/UNITCHECK)

15. `(class_phaser_statement phase: _ @keyword.phaser)`
    - `@keyword.phaser` -- 匹配类阶段器

16. `(_ operator: _ @operator)`
    - `@operator` -- 匹配任何带 operator 字段的节点中的运算符

17. `"\\" @operator`
    - `@operator` -- 匹配引用运算符 (\)

18. `["or" "xor" "and" "eq" "ne" "cmp" "lt" "le" "ge" "gt" "isa"] @keyword.operator`
    - `@keyword.operator` -- 匹配单词运算符

19. `(eof_marker) @preproc`
    - `@preproc` -- 匹配 __END__ / __DATA__ 标记

20. `(data_section) @comment`
    - `@comment` -- 匹配 __DATA__ 之后的数据段（作为注释高亮）

21. `(pod) @text`
    - `@text` -- 匹配 POD 文档

22. `[(number) (version)] @number`
    - `@number` -- 匹配数值和版本号

23. `[(string_literal) (interpolated_string_literal) (quoted_word_list) (command_string) (heredoc_content) (replacement) (transliteration_content)] @string`
    - `@string` -- 匹配各类字符串

24. `[(heredoc_token) (command_heredoc_token) (heredoc_end)] @label`
    - `@label` -- 匹配 heredoc 标记

25. `[(escape_sequence) (escaped_delimiter)] @string.escape`
    - `@string.escape` -- 匹配转义序列

26. `(_ modifiers: _ @character.special)`
    - `@character.special` -- 匹配正则/字符串修饰符

27. `[(quoted_regexp) (match_regexp) (regexp_content)] @string.regex`
    - `@string.regex` -- 匹配正则表达式

28. `(autoquoted_bareword) @string.special`
    - `@string.special` -- 匹配自动引用裸词

29. `(use_statement (package) @type)`
    - `@type` -- 匹配 use 语句中的包名

30. `(package_statement (package) @type)`
    - `@type` -- 匹配 package 语句中的包名

31. `(class_statement (package) @type)`
    - `@type` -- 匹配 class 语句中的包名

32. `(require_expression (bareword) @type)`
    - `@type` -- 匹配 require 表达式中的裸词包名

33. `(subroutine_declaration_statement name: (bareword) @function)`
    - `@function` -- 匹配子程序声明中的函数名

34. `(method_declaration_statement name: (bareword) @method)`
    - `@method` -- 匹配方法声明中的方法名

35. `(attribute_name) @attribute`
    - `@attribute` -- 匹配属性名

36. `(attribute_value) @string`
    - `@string` -- 匹配属性值

37. `(label) @label`
    - `@label` -- 匹配标签

38. `(statement_label label: _ @label)`
    - `@label` -- 匹配语句标签

39. `(relational_expression operator: "isa" right: (bareword) @type)`
    - `@type` -- 匹配 isa 运算符右侧的类型名

40. `(function) @function`
    - `@function` -- 匹配函数标识符

41. `(function_call_expression (function) @function.call)`
    - `@function.call` -- 匹配函数调用

42. `(method_call_expression (method) @method.call)`
    - `@method.call` -- 匹配方法调用

43. `(method_call_expression invocant: (bareword) @type)`
    - `@type` -- 匹配方法调用中的调用者类型

44. `(func0op_call_expression function: _ @function.builtin)`
    - `@function.builtin` -- 匹配零元内置操作符

45. `(func1op_call_expression function: _ @function.builtin)`
    - `@function.builtin` -- 匹配一元内置操作符

46. 大量内置函数匹配 (正则表达式):
    ```
    ([(function)(expression_statement (bareword))] @function.builtin
     (#match? @function.builtin "^(accept|atan2|bind|binmode|bless|crypt|chmod|chown|connect|die|dbmopen|exec|fcntl|flock|getpriority|getprotobynumber|gethostbyaddr|getnetbyaddr|getservbyname|getservbyport|getsockopt|glob|index|ioctl|join|kill|link|listen|mkdir|msgctl|msgget|msgrcv|msgsend|opendir|print|printf|push|pack|pipe|return|rename|rindex|read|recv|reverse|say|select|seek|semctl|semget|semop|send|setpgrp|setpriority|seekdir|setsockopt|shmctl|shmread|shmwrite|shutdown|socket|socketpair|split|sprintf|splice|substr|system|symlink|syscall|sysopen|sysseek|sysread|syswrite|tie|truncate|unlink|unpack|utime|unshift|vec|warn|waitpid|formline|open|sort)$"))
    ```
    - `@function.builtin` -- 匹配大量 Perl 内置函数名

47. `([(varname) (filehandle)] @variable.builtin (#match? @variable.builtin "^((ENV|ARGV|INC|ARGVOUT|SIG|STDIN|STDOUT|STDERR)|[_ab]|\\W|\\d+|\\^.*)$"))`
    - `@variable.builtin` -- 匹配内置变量名（ENV, ARGV, STDIN 等）和特殊变量 ($_, $a, $b 等)

48. `[(array) (arraylen)] @variable.array`
    - `@variable.array` -- 匹配数组变量 (@arr) 和 $#arr

49. `(glob) @variable.builtin`
    - `@variable.builtin` -- 匹配类型团 (*glob)

50. `(scalar) @variable.scalar`
    - `@variable.scalar` -- 匹配标量变量 ($var)

51. `(hash) @variable.hash`
    - `@variable.hash` -- 匹配哈希变量 (%hash)

52. `(amper_deref_expression ["&" "*"] @function.call)`
    - `@function.call` -- 匹配 &foo 形式的函数调用

53. `(glob_deref_expression "*" @variable.builtin)`
    - `@variable.builtin` -- 匹配 *foo 形式的类型团解引用

54. `(glob_slot_expression "*" @variable.builtin)`
    - `@variable.builtin` -- 匹配类型团槽表达式

55. `(scalar_deref_expression ["$" "*"] @variable.scalar)`
    - `@variable.scalar` -- 匹配 $$var 形式的标量解引用

56. 通用数组/哈希 sigil 匹配:
    ```
    (_ [array: (_) @variable.array hash: (_) @variable.hash])
    ```
    - `@variable.array` / `@variable.hash` -- 匹配任何节点中的数组/哈希字段

57. `(array_deref_expression ["@" "*"] @variable.array)`
    - `@variable.array` -- 匹配 @$ref 形式

58. `(arraylen_deref_expression ["$#" "*"] @variable.array)`
    - `@variable.array` -- 匹配 $#$ref 形式

59. `(hash_deref_expression ["%" "*"] @variable.hash)`
    - `@variable.hash` -- 匹配 %$ref 形式

60. `(array_element_expression array:(_) @variable.array)`
    - `@variable.array` -- 匹配数组元素访问中的数组

61. `(slice_expression array:(_) @variable.array)`
    - `@variable.array` -- 匹配切片表达式中的数组

62. `(comment) @comment`
    - `@comment` -- 匹配注释

63. `["=>" "," ";" "->"] @punctuation.delimiter`
    - `@punctuation.delimiter` -- 匹配分隔符

64. `["[" "]" "{" "}" "(" ")"] @punctuation.bracket`
    - `@punctuation.bracket` -- 匹配括号

65. 变量名花括号标记:
    ```
    (_ "{" @punctuation.special (varname) "}" @punctuation.special)
    ```
    - `@punctuation.special` -- 匹配 ${var} 中的花括号

66. 块解引用花括号:
    ```
    (varname (block "{" @punctuation.special "}" @punctuation.special))
    ```
    - `@punctuation.special` -- 匹配 $var->{key} 中的块花括号

### injections.scm

1. `((comment) @injection.content (#set! injection.language "comment"))`
   - 将注释内容注入为 "comment" 语言 -- 用于注释内部的拼写检查或特殊高亮

2. `((pod) @injection.content (#set! injection.language "pod"))`
   - 将 POD 文档内容注入为 "pod" 语言 -- 用于 POD 格式高亮

3. 替换正则表达式中的 Perl 代码注入:
   ```
   ((substitution_regexp
     (replacement) @injection.content
     (substitution_regexp_modifiers) @_modifiers)
   (#match? @_modifiers "e")
   (#not-match? @_modifiers "e.*e")
   (#set! injection.language "perl"))
   ```
   - 当 s///e 修饰符存在（且仅有一个 e）时，将替换部分作为 Perl 代码注入
   - `e` 修饰符表示替换部分是 Perl 表达式，需作为代码执行
   - 排除 `ee` 双修饰符情况（可能需要不同的注入处理）

### locals.scm

Perl 无 locals.scm 文件。

### tags.scm

Perl 无 tags.scm 文件。

## 结构化提取要点

### 函数/方法提取

- **子程序声明**: `subroutine_declaration_statement` 节点，字段 `name` 为 bareword
- **方法声明**: `method_declaration_statement` 节点，字段 `name` 为 bareword (使用 method 关键字或 Perl 5.38+ class 语法)
- **函数调用**: `function_call_expression` 节点，`function` 子节点
- **方法调用**: `method_call_expression` 节点，`method` 和 `invocant` 子节点
- **匿名子程序**: 可能通过 `function` 节点和 sub 关键字表示
- **& 前缀调用**: `amper_deref_expression` 节点

### 类/模块提取

- **package 声明**: `package_statement` 节点，含 `package` 子节点作为类型名
- **class 声明**: `class_statement` 节点 (Perl 5.38+ 原生类)，含 `package` 子节点
- **role 声明**: 可通过 `role` 关键字声明（从 highlights 中可见）
- **use 语句**: `use_statement` 节点，含 `package` 子节点
- **require 表达式**: `require_expression` 节点，含 bareword

### 导入提取

- **use**: `use_statement` 节点，`package` 子节点表示加载的模块名
- **require**: `require_expression` 节点，bareword 或字符串表示模块/文件
- **no**: 与 `use` 类似，用于反导入模块
- 注意: use/require/no 在 highlights.scm 中被标记为 `@include` 类别

### 注释/文档字符串提取

- **注释**: `comment` 节点，# 开头至行尾
- **POD 文档**: `pod` 节点，=head1, =over, =cut 等 POD 格式，通过 injections.scm 注入为 "pod" 语言独立高亮
- **__END__/__DATA__**: `eof_marker` 节点标记文件代码段结束，`data_section` 节点为数据段
- **Shebang**: source_file 第一个 comment 以 `#!` 开头，被标记为 `@preproc`

### 特殊构造

- **Sigil 变量系统**: 四种主要变量类型 -- `$scalar`, `@array`, `%hash`, `*glob`，以及 `arraylen` ($#arr)
- **解引用**: `scalar_deref_expression`, `array_deref_expression`, `hash_deref_expression`, `glob_deref_expression` 表示对不同类型引用的解引用
- **正则表达式**: 三种形式 -- `quoted_regexp` (qr//), `match_regexp` (m//), `regexp_content` (内嵌于操作中)
- **替换表达式**: `substitution_regexp` (s///)，含 `replacement` 子节点；当有 `e` 修饰符时，替换内容被注入为 Perl 代码
- **音译**: `transliteration_content` (tr///)
- **Heredoc**: `heredoc_token`/`command_heredoc_token` 标记起始，`heredoc_content` 为内容，`heredoc_end` 为结束标记
- **Phaser 阶段器**: `phaser_statement` 和 `class_phaser_statement`，phase 字段标识 BEGIN/END/INIT/CHECK/UNITCHECK
- **yada yada**: `yadayada` 节点表示 `...` 未实现占位符
- **自动引用**: `autoquoted_bareword` 表示在 => 右侧或 +hash 键等上下文中自动引用的裸词
- **try/catch/finally**: 作为 `@exception` 类别高亮（Perl 5.34+ 实验性特性或使用模块）
- **属性**: `attribute_name` 和 `attribute_value` 用于子程序/变量属性
- **内置变量**: 通过正则匹配识别 ENV, ARGV, STDIN, STDOUT, STDERR, SIG 等特殊变量名，以及 $_, $a, $b 等

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) -- 通用 TSLP 集成架构

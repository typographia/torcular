# SQL Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: SQL
- **文件扩展名**: .sql
- **上游仓库**: https://github.com/DerekStride/tree-sitter-sql
- **查询文件**: highlights.scm
- **特殊说明**: grammar 需要 `tree-sitter generate` 生成 parser.c，本地未生成，因此没有 node-types.json。本分析基于 highlights.scm 推断节点类型。

## 从 highlights.scm 推断的 AST 节点

### 标识符与引用

| 节点类型 | 字段/匹配 | 说明 |
|---------|----------|------|
| `object_reference` | name: (identifier) | 对象引用（表名、函数名等） |
| `invocation` | (object_reference name: (identifier)) | 函数调用 |
| `relation` | alias: (identifier) | 表引用（含别名） |
| `field` | name: (identifier) | 字段引用 |
| `term` | alias: (identifier) | 项（含别名） |
| `identifier` | — | 通用标识符 |
| `parameter` | — | 参数占位符 `?` 或 `$1` |

### 函数调用

| 节点类型 | @capture | 说明 |
|---------|----------|------|
| `invocation > object_reference[name:]` | `@function.call` | 通用函数调用 |
| `keyword_gist` | `@function.call` | GIST 索引方法 |
| `keyword_btree` | `@function.call` | BTREE 索引方法 |
| `keyword_hash` | `@function.call` | HASH 索引方法 |
| `keyword_spgist` | `@function.call` | SPGIST 索引方法 |
| `keyword_gin` | `@function.call` | GIN 索引方法 |
| `keyword_brin` | `@function.call` | BRIN 索引方法 |
| `keyword_array` | `@function.call` | ARRAY 构造 |
| `keyword_object_id` | `@function.call` | OID 函数 |
| `cast` (keyword_cast) | `@function.call` | CAST 表达式 |

### 字面量

| 节点类型 | 说明 |
|---------|------|
| `literal` | 字面量值（字符串、数字等） |
| `(literal) @string` | 字符串字面量 |
| `(literal) @number` (#match "^[-+]?%d+$") | 整数字面量 |
| `(literal) @float` (#match "^[-+]?%d*.%d*$") | 浮点字面量 |

### 注释

| 节点类型 | @capture | 说明 |
|---------|----------|------|
| `comment` | `@comment` + `@spell` | SQL 注释 `-- ...` |
| `marginalia` | `@comment` | 边注（MySQL `# ...`） |

## SCM 查询模式

### highlights.scm — 完整分类

#### 标识符高亮

| 模式 | @capture | 说明 |
|------|----------|------|
| `(object_reference name: (identifier) @type)` | `@type` | 对象引用名（表名/视图名） |
| `(invocation (object_reference name: (identifier) @function.call))` | `@function.call` | 函数调用名 |
| `[keyword_gist ... keyword_object_id]` (8 个) | `@function.call` | 内置函数/索引方法 |
| `(relation alias: (identifier) @variable)` | `@variable` | 表别名 |
| `(field name: (identifier) @field)` | `@field` | 字段名 |
| `(term alias: (identifier) @variable)` | `@variable` | 项别名 |
| `(literal) @string` | `@string` | 字符串字面量 |
| `((literal) @number (#match? ...))` | `@number` | 整数字面量 |
| `((literal) @float (#match? ...))` | `@float` | 浮点字面量 |
| `(parameter) @parameter` | `@parameter` | 参数占位符 |
| `[keyword_true keyword_false]` | `@boolean` | 布尔值 |

#### 属性关键字 (@attribute)

```scheme
[
  keyword_asc keyword_desc keyword_terminated keyword_escaped
  keyword_unsigned keyword_nulls keyword_last keyword_delimited
  keyword_replication keyword_auto_increment keyword_default
  keyword_collate keyword_concurrently keyword_engine keyword_always
  keyword_generated keyword_preceding keyword_following keyword_first
  keyword_current_timestamp keyword_immutable keyword_atomic
  keyword_parallel keyword_leakproof keyword_safe keyword_cost keyword_strict
] @attribute
```

#### 存储类关键字 (@storageclass)

```scheme
[
  keyword_materialized keyword_recursive keyword_temp keyword_temporary
  keyword_unlogged keyword_external keyword_parquet keyword_csv
  keyword_rcfile keyword_textfile keyword_orc keyword_avro
  keyword_jsonfile keyword_sequencefile keyword_volatile
] @storageclass
```

#### 条件关键字 (@conditional)

```scheme
[keyword_case keyword_when keyword_then keyword_else] @conditional
```

#### 主关键字 (@keyword)

涵盖所有主要 SQL 关键字（约 130+ 个）：

| 类别 | 关键字示例 |
|------|-----------|
| DML | select, insert, update, delete, merge, replace, values |
| DDL | create, alter, drop, truncate |
| 查询构造 | from, where, join, on, group, having, order, limit, offset |
| 连接 | left, right, outer, inner, full, cross, lateral, natural |
| 集合 | union, except, intersect, distinct |
| 约束 | primary, foreign, key, constraint, references, unique, check |
| 事务 | begin, commit, rollback, transaction |
| 索引 | index, analyze, explain, verbose, optimize, vacuum |
| 函数 | function, procedure, return, returns, setof |
| 安全 | grant, revoke, role, user, password, security, policy |
| 分区 | partition, partitioned, split, tablets |
| 其他 | table, view, schema, database, column, trigger, copy, cast |

#### 类型限定符 (@type.qualifier)

```scheme
[
  keyword_restrict keyword_unbounded keyword_unique keyword_cascade
  keyword_delayed keyword_high_priority keyword_low_priority
  keyword_ignore keyword_nothing keyword_check keyword_option
  keyword_local keyword_cascaded keyword_wait keyword_nowait
  keyword_metadata keyword_incremental keyword_bin_pack
  keyword_noscan keyword_stats keyword_statistics
  keyword_maxvalue keyword_minvalue
] @type.qualifier
```

#### 内置类型 (@type.builtin)

```scheme
[
  keyword_int keyword_null keyword_boolean keyword_binary
  keyword_varbinary keyword_image keyword_bit keyword_inet
  keyword_character keyword_smallserial keyword_serial keyword_bigserial
  keyword_smallint keyword_mediumint keyword_bigint keyword_tinyint
  keyword_decimal keyword_float keyword_double keyword_numeric keyword_real
  double keyword_money keyword_smallmoney
  keyword_char keyword_nchar keyword_varchar keyword_nvarchar keyword_varying
  keyword_text keyword_string keyword_uuid
  keyword_json keyword_jsonb keyword_xml keyword_bytea keyword_enum
  keyword_date keyword_datetime keyword_time keyword_datetime2
  keyword_datetimeoffset keyword_smalldatetime
  keyword_timestamp keyword_timestamptz
  keyword_geometry keyword_geography keyword_box2d keyword_box3d
  keyword_interval
] @type.builtin
```

#### 操作符关键字 (@keyword.operator)

```scheme
[keyword_in keyword_and keyword_or keyword_not keyword_by
 keyword_on keyword_do keyword_union keyword_except keyword_intersect] @keyword.operator
```

#### 操作符 (@operator)

```scheme
["+" "-" "*" "/" "%" "^" ":=" "=" "<" "<=" "!=" ">=" ">" "<>"
 op_other op_unary_other] @operator
```

#### 标点

```scheme
["(" ")"] @punctuation.bracket
[";" "," "."] @punctuation.delimiter
```

## 结构化提取要点

### 查询提取
- **invocation** 节点匹配函数调用：`COUNT(x)`, `MAX(y)` 等
- **object_reference** 匹配表名和函数名
- **relation** 匹配表引用（含别名 `SELECT u.name FROM users u`）

### 字段/表达式提取
- **field** 节点匹配字段引用
- **term** 节点匹配表达式项（含可选别名）
- **literal** 匹配值字面量
- **parameter** 匹配参数占位符

### 类型识别
- 大量 SQL 方言内置类型：PostgreSQL（timestamptz, bytea, regclass）、MySQL（tinyint, mediumint）、SQL Server（datetime2, smalldatetime）
- 数值类型通过 `#match?` 正则区分整数和浮点数

### CAST 表达式
- 特殊匹配 cast 节点的 keyword_cast 为 `@function.call`
- 包含可选 parameter 子节点

### 注释
- `comment` 匹配 `--` 行注释
- `marginalia` 匹配 `#` 行注释（MySQL 风格）

### 关键字覆盖
- 130+ 个 keyword 类型节点，涵盖 DML、DDL、事务、索引、安全、分区等
- 按语义分类为 @keyword、@attribute、@storageclass、@type.qualifier、@keyword.operator、@conditional

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) — 通用 TSLP 集成架构

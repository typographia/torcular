# veraPDF WCAG 验证规则

> PDF 无障碍合规的规则引擎 — WTPDF 1.0 Accessibility Profile
> See also: [[verapdf-library]], [[odl-pdf-capabilities]]

## 概述

veraPDF 的 WCAG/WTPDF 无障碍验证包含 **1100+ 条规则**，
覆盖文档结构、表格、列表、替代文本、注解等维度。
规则以 JavaScript 表达式定义，由 Mozilla Rhino 引擎执行。

---

## 规则类别

### 1. 结构规则 (607+ 条)

| 检查项 | 说明 |
|--------|------|
| StructTreeRoot 存在性 | 文档必须有结构树根 |
| 结构元素父子关系 | 验证嵌套合法性 |
| 循环映射检测 | 防止角色映射形成环 |
| Document 元素 | 根元素必须为 Document 类型 |
| TOC 结构 | 目录结构合规 |

### 2. 表格规则 (357+ 条)

| 检查项 | 说明 |
|--------|------|
| 表格结构元素 | Table/TR/TH/TD 正确嵌套 |
| Caption 要求 | 表格应有标题 |
| 表头要求 | 表格应有列/行标题 |
| 单元格属性 | 跨行跨列属性正确 |

### 3. 列表规则 (157+ 条)

| 检查项 | 说明 |
|--------|------|
| 列表结构 | L/LI/LBody 正确嵌套 |
| 列表项标签 | 编号/符号一致 |

### 4. 替代文本规则 (32+ 条)

| 检查项 | JavaScript 表达式 |
|--------|-------------------|
| Figure 有 Alt | `Alt != null \|\| ActualText != null` |
| PUA 字形有文本 | `unicodePUA == false \|\| actualTextPresent \|\| altPresent` |
| 注解有描述 | 所有注解类型需 alternate description |
| 表单字段 | 需要替代文本 |

### 5. 字体规则 (15 条)

字体嵌入和编码合规检查。

### 6. 注解规则

各类注解（链接、控件、标记）的无障碍验证。

---

## 规则执行引擎

### JavaScript 求值器

```java
// JavaScriptEvaluator 工作流程:
1. 编译表达式为 Rhino Script
2. 创建包装函数，注入对象属性
3. 执行脚本，访问 PDF 对象方法
4. 返回布尔结果
```

### 表达式示例

```javascript
// 检查替代文本
"Alt != null || ActualText != null"

// 检查结构树
"containsStructTreeRoot == true"

// 检查 PUA 字形
"isRealContent == false || unicodePUA == false
 || actualTextPresent == true || altPresent == true"

// 检查 PDF 声明
"declarations.contains(
   'http://pdfa.org/declarations/wtpdf#accessibility1.0') == true"
```

---

## 核心 WCAG 要求

| # | 要求 | 说明 |
|---|------|------|
| 1 | PDF 声明 | 必须包含无障碍合规声明 |
| 2 | MarkInfo | 文档必须标记为 Marked=true |
| 3 | 结构树 | 必须有 StructTreeRoot 及正确层级 |
| 4 | 替代文本 | Figure 等元素必须有 Alt 或 ActualText |
| 5 | 角色映射 | 非标准元素必须映射到标准类型 |
| 6 | 阅读顺序 | 结构元素必须定义合理阅读顺序 |
| 7 | 表格结构 | 表格必须有正确的 TH/TD 结构 |
| 8 | 列表结构 | 列表必须有正确的 L/LI/LBody |

---

## 验证配置选择

```
PDFAFlavour 枚举选择验证标准:

PDF/UA-1   → PDF 通用无障碍 1.0
PDF/UA-2   → PDF 通用无障碍 2.0
WCAG-2.1   → Web 无障碍指南 2.1
WCAG-2.2   → Web 无障碍指南 2.2
WTPDF-1.0  → 良好标记 PDF 1.0
```

### 验证器类型

| 验证器 | 适用场景 |
|--------|----------|
| BaseValidator | 完整验证 |
| FastFailValidator | 快速失败（达到上限停止）|
| FlavourValidator | 特定标准验证 |

---

## 对 ODL 的支撑

ODL 基于这些 WCAG 规则构建了：

| ODL 能力 | 依赖的 veraPDF WCAG 能力 |
|----------|--------------------------|
| Tagged PDF 提取 | StructTreeRoot 结构规则 |
| 表格结构检测 | Table 结构规则 (357+ 条) |
| 列表检测 | List 结构规则 (157+ 条) |
| 图片 Alt 文本 | Alt-Text 规则 (32+ 条) |
| PDF/UA 合规 | 全部规则 |
| 内容安全 | 隐藏文本/页外内容检测 |

---

## 验证报告

每条规则的执行结果以 `TestAssertion` 输出:

| 字段 | 说明 |
|------|------|
| status | passed / failed / error |
| ruleId | 规则标识 |
| location | PDF 对象位置 |
| message | 错误描述 |
| standardRef | 引用的标准条款 |

最终汇总为 `ValidationResult`: compliant / non-compliant。

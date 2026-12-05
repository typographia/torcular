# veraPDF-library 详解

> PDF/A 验证引擎 — 规则执行、元数据修复、特征提取
> See also: [[verapdf-ecosystem]], [[verapdf-model]]

## 定位

veraPDF 生态的顶层组件，提供:
- PDF/A 和 PDF/UA 合规验证
- XMP 元数据验证与修复
- PDF 特征提取
- 可配置的规则系统

---

## 模块结构

```
veraPDF-library/
├── core/           # 核心验证 API 与类型
│   └── src/main/java/org/verapdf/
│       ├── pdfa/           # 验证接口与类
│       ├── pdfa/flavours/  # PDF/A 标准枚举
│       ├── pdfa/validation/       # 验证引擎
│       ├── pdfa/validation/profiles/  # 验证配置
│       ├── features/       # 特征提取框架
│       ├── metadata/       # 元数据处理与修复
│       ├── component/      # 组件架构基础
│       └── processor/      # 处理管线
└── xmp-core/       # Adobe XMP 工具包集成
```

---

## 验证引擎

### 工作流程

```
1. PDFAParser 解析 PDF → 模型对象
2. 选择 ValidationProfile (基于目标标准)
3. 逐条执行规则 (JavaScript 表达式)
4. 收集 TestAssertion 结果
5. 汇总 → ValidationResult (合规/不合规)
```

### 规则系统

| 特性 | 说明 |
|------|------|
| 规则语言 | JavaScript 表达式 |
| 执行引擎 | Mozilla Rhino 1.7.14.1 |
| 规则结构 | 条件 + 错误信息 + 标准引用 |
| 延迟执行 | 支持 deferred 规则 |
| 规则分类 | 支持标签 (tagging) |
| 错误定位 | 含位置信息和标准条款引用 |

### 验证器类型

| 验证器 | 说明 |
|--------|------|
| BaseValidator | 完整验证，可配置输出 |
| FastFailValidator | 达到最大失败数后停止 |
| FlavourValidator | 针对特定 PDF/A flavor 验证 |

### 配置

```java
ValidatorConfig config = ...;
PDFAValidator validator = ValidatorFactory.createValidator(
    PDFAFlavour.PDFA_2_A, false
);
ValidationResult result = validator.validate(parser);
```

---

## 支持的验证标准

### PDF/A 系列 (归档)

| 标准 | Level | 基于 |
|------|-------|------|
| PDF/A-1 | 1a (完全), 1b (基础) | PDF 1.4 |
| PDF/A-2 | 2a, 2b, 2u (Unicode) | PDF 1.7 |
| PDF/A-3 | 3a, 3b, 3u | PDF 1.7 + 嵌入文件 |
| PDF/A-4 | 4f, 4e | PDF 2.0 |

a/b 区别: a 级要求 Tagged PDF + 无障碍; b 级仅视觉保真。

### 无障碍标准

| 标准 | 版本 | 说明 |
|------|------|------|
| PDF/UA | 1, 2 | PDF 通用无障碍 |
| WCAG | 2.1, 2.2 | Web 内容无障碍指南 |
| WTPDF | 1.0 | 良好标记 PDF 规范 |

---

## 元数据修复

- XMP 元数据自动修复
- Adobe XMP Toolkit 集成
- `MetadataFixer` 接口

```java
MetadataFixerResult fixResult = MetadataFixer.fixMetadata(parser, config);
```

---

## 特征提取

`FeatureExtractor` 框架提取 PDF 结构分析报告:
- 字体信息
- 色彩空间
- 图片详情
- 注解统计
- 文档结构概览

```java
FeatureExtractorConfig config = ...;
FeatureExtractionResult features = FeatureExtractor.extract(parser, config);
```

---

## 处理管线

`Processor` 提供统一的处理入口，可组合:
- 验证
- 特征提取
- 元数据修复

```java
ProcessorConfig config = ProcessorConfig.from(
    validatorConfig, featureConfig, metadataConfig
);
ProcessorResult result = Processor.process(input, config);
```

---

## 关键依赖

| 依赖 | 用途 |
|------|------|
| Mozilla Rhino 1.7.14.1 | JavaScript 规则执行引擎 |
| JAXB 2.4.0 | XML 序列化/反序列化 |
| Saxon-HE 12.8 | XSLT / XPath 处理 |
| Jackson 2.21.1 | JSON 处理 |
| veraPDF pdf-model 1.31.0+ | PDF 对象模型接口 |
| veraPDF xmp-core | XMP 处理 |

---

## API 总览

### 入口接口

| 接口 | 说明 |
|------|------|
| `PDFAValidator` | 主验证接口 |
| `PDFAParser` | PDF 解析接口 |
| `VeraPDFFoundry` | 工厂: 创建 parser/validator |
| `MetadataFixer` | 元数据修复 |
| `FeatureExtractor` | 特征提取 |
| `Processor` | 统一处理管线 |

### 结果类型

| 类型 | 说明 |
|------|------|
| `ValidationResult` | 合规状态 + 测试断言列表 |
| `MetadataFixerResult` | 元数据修复操作记录 |
| `FeatureExtractionResult` | 提取的 PDF 特征 |
| `TestAssertion` | 单条验证结果 (通过/失败/错误) |

### 配置类型

| 类型 | 说明 |
|------|------|
| `ValidatorConfig` | 验证行为配置 |
| `FeatureExtractorConfig` | 特征提取配置 |
| `ProcessorConfig` | 高级处理配置 |
| `ValidationProfile` | 验证规则集定义 |

---

## 可扩展性

1. **自定义验证配置** — 可定义新的 ValidationProfile
2. **新特征提取器** — 可注册 FeatureExtractor
3. **JavaScript 规则** — 灵活的规则表达式
4. **插件架构** — 额外验证规则

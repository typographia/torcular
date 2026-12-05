# veraPDF 生态系统总览

> PDF/A 和 PDF/UA 行业标准验证工具链 — PDF Association 官方参考实现
> See also: [[verapdf-parser]], [[verapdf-model]], [[verapdf-library]], [[odl-overview]]

## 基本信息

| 属性 | 值 |
|------|-----|
| 语言 | Java 8+ (支持到 Java 25) |
| 许可证 | 双许可: GPLv3+ / MPLv2+ |
| 维护方 | PDF Association + Dual Lab |
| 定位 | PDF/A 验证行业标准参考实现 |

## 三组件架构

```
┌──────────────────────────────────────────────────────────┐
│                    veraPDF-library                        │
│  验证引擎 / 规则系统 / 元数据修复 / 特征提取             │
├──────────────────────────────────────────────────────────┤
│                    veraPDF-model                          │
│  DSL 对象模型规范 (XText) — 定义接口契约                 │
│  CosLayer → PDLayer → SALayer → SELayer                  │
├──────────────────────────────────────────────────────────┤
│                    veraPDF-parser                         │
│  PDF 解析器 — 字节流 → COS 对象模型                      │
│  纯 Java 实现，无外部依赖                                │
└──────────────────────────────────────────────────────────┘
```

### 数据流

```
PDF 文件
  → veraPDF-parser (字节流解析)
  → veraPDF-model 接口 (COS/PD/SA 对象)
  → veraPDF-library (验证规则执行)
  → ValidationResult (合规报告)
```

## 各组件职责

| 组件 | 职责 | 有实现代码 |
|------|------|-----------|
| veraPDF-parser | PDF 文件解析，字节→对象 | 是 |
| veraPDF-model | PDF 对象模型 DSL 规范 | 否（生成接口）|
| veraPDF-library | 验证引擎、规则、报告 | 是 |

## 支持的 PDF 标准

| 标准 | 版本 | 说明 |
|------|------|------|
| **PDF/A-1** | 1a, 1b | 基于 PDF 1.4 |
| **PDF/A-2** | 2a, 2b, 2u | 基于 PDF 1.7 |
| **PDF/A-3** | 3a, 3b, 3u | 支持嵌入文件 |
| **PDF/A-4** | 4f, 4e | 基于 PDF 2.0 |
| **PDF/UA** | 1, 2 | 通用无障碍 |
| **WCAG** | 2.1, 2.2 | Web 无障碍指南 |
| **WTPDF** | 1.0 | 良好标记 PDF |

## 核心能力

1. **PDF/A 合规验证** — 全标准覆盖
2. **PDF/UA 无障碍验证** — Tagged PDF 检查
3. **XMP 元数据验证/修复** — Adobe XMP 工具包集成
4. **特征提取** — PDF 结构分析报告
5. **元数据修复** — 自动修复 XMP 问题
6. **加密 PDF 处理** — 密码保护文档验证

## 在 ODL 中的角色

OpenDataLoader PDF 将 veraPDF 作为核心 PDF 引擎，在其之上构建：
- XY-Cut++ 阅读顺序
- WCAG 算法
- Tagged PDF 结构提取/生成
- PDF/UA 合规自动化

> 详见 [[odl-overview]], [[odl-pdf-capabilities]]

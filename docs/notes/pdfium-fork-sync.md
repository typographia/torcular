# PDFium fork 本地同步记录（2026-10-18）

> 把 `/home/nzinfo/src.pdfium/pdfium` 的 `wasi` 分支从 `98be17817`（2026-03-17）快进到 `72c5eb114`（2026-10-17，+1314 提交），上游写侧新增 API 已一并进入本地
>
> See also: [[cross-pdfium-edit-adequacy]], [[cross-pdfium-api-adequacy]], [[cross-qpdf-vs-pdfium]]

## 一、操作记录

| 步骤 | 命令 / 内容 | 结果 |
| --- | --- | --- |
| 抓取 fork 新提交 | `git fetch origin --prune` | origin/embedpdf/main 前进 1314 个提交（此前本地 tracking 信息是旧的，以为只落后 22） |
| 注册上游 | `git remote add upstream https://pdfium.googlesource.com/pdfium.git` | 新增远端 `upstream` |
| 抓上游（省空间） | `git fetch --filter=blob:none --no-tags upstream main:refs/remotes/upstream/main` | `.git` 仅从 231M → 248M；`upstream/main` = `9c866a447`（2026-10-16） |
| 安全锚点 | `git tag -f pre-update-98be 98be17817` | 回退：`git checkout -B wasi pre-update-98be` |
| 处理本地改动 | `git stash push -m wasi-build-tweak -- third_party/libwebp/.../gradle-wrapper.properties` | 该改动是本地把 gradle 6.1.1 改成 8.9 |
| 快进 | `git merge --ff-only origin/embedpdf/main` | `wasi` 与 `embedpdf/main` 均到 `72c5eb114` |
| 冲突处理 | 新基座 `ef09b36d5`（2026-04-29）**已删除 libwebp**（含 `public/fpdf_webp.h`、`fpdfsdk/epdf_webp_shim.cpp`） | `git reset -- <path>` 解除未合并状态，文件保留为未跟踪；`git stash drop` |

**同步后的相对位置**：与 `upstream/main` 的合并基点是 `7c55203ed`（2026-10-15）——fork 通过 `embedpdf/sync/<upstream-sha>` 的 merge PR 持续跟上游，实际上只落后约两天。

## 二、上游写侧新增（已在新基座里，附提交号）

| 能力 | 提交 | 关键位置 |
| --- | --- | --- |
| 字体子集化雏形 | `4f046db1f` Introduce CPDF_FontSubsetter to subset new fonts on PDF save | `core/fpdfapi/edit/cpdf_fontsubsetter.{cpp,h}`、`cpdf_font_util.{cpp,h}` |
| 子集化打磨 | `fcfdf1c3e` Polish、`994e1f365` Tidy | 同上 |
| 子集 `/W` 数组 | `ede18738c` Subset the /W array during font subsetting | 宽度表随子集重排 |
| 子集 `/ToUnicode` | `546af275b` Subset /ToUnicode streams during font subsetting | 复制/检索不乱码 |
| OpenType CFF 字体 | `e7bc1f3ec` Update PDF objects correctly when subsetting OpenType CFF fonts | CFF 路径 |
| 子集名前缀 | `022291b51` Add a prefix to font subset name | `ABCDEF+FontName` 规范 |
| 保存开关 | `7771b0f69` Add FPDF_SUBSET_NEW_FONTS flag | `public/fpdf_save.h:54` |
| Creator 接线 | `core/fpdfapi/edit/cpdf_creator.cpp` 行 310 / 365 / 902 | flag → `subset_new_fonts_` → `CPDF_FontSubsetter` |
| 改字号 API | `2f8e2ce0d` Add FPDFTextObj_SetFontSize() public API | `public/fpdf_edit.h:1503` |
| 逐字定位 API（实验） | `d5960c827` Add experimental FPDFText_SetPositions() API | `public/fpdf_edit.h:1421`；内部 `SetAbsolutePositions` + `SetDirty` |
| 内容标记 | `1029a965b` Create FDPFPageObj_AddExistingMark()（提交信息里 FDPF 是笔误） | 复用已有 marked content |
| 路径控制点 | `784a524dd` Add FPDFPath_GetBezierControlPoints() API | 曲线几何 |

**仍然没有的**：`FPDFTextObj_SetFont`（换字体）。跨语言翻译依旧要「新建文本对象 + 处理原对象」。

## 三、fork 自身在同期的新增（PR 分支名即功能）

最近一个月的合并（`git log --merges 98be17817..HEAD`）：

- 产品能力：`feature/redaction`(#47)、`feature/rich-text`(#45/#46)、`feature/signatures`(#43/#44)、`feature/measurement`(#51)、`feature/layer-transaction`(#60/#62)、`feature/roundtrip`(#56)、`feature/print-copy`(#77)、`codex/gradient-pattern-stroke-order`(#76)
- 修复与性能：`fix/stamp-appearance`(#53/#55)、`fix/font-issue`(#52)、`fix/chrome-text-spaces-boxes`(#79)、`feature/performance`(#50/#54)
- 工程：`ci/release-gates`(#74)、`chore/fork-ledger`(#63)、`docs/ledger-freetype-notes`(#73)
- 同步：`sync/<upstream-sha>` 系列（`fcfdf1c3e`、`d5960c827`、`d438a4e61`、`33a499ea1`、`f4facdd26`、`cfe3a2413`、`3c9748bd6`、`06fbf69b3`、`59ea54cce`、`7c55203ed`）

## 四、构建影响 / 待办

- `third_party/libwebp/` 现在是**未跟踪残留**（上游/ fork 已移除 WebP 支持）——确认无引用后可删除；当前仅 `build/linux/unbundle/libwebp.gn` 这类 Chromium 通用 shim 还提到 libwebp
- `third_party/harfbuzz/` 与 `third_party/harfbuzz-ng/` 都在本地（子集化必需；DEPS 里 `harfbuzz_revision = ff36703b…`）
- DEPS 变化很大（`git diff --stat 98be17817..HEAD -- DEPS` ≈ +376/-220 行），新增 `vpython.toml` / `vpython.toml.uv.lock`；若走 gclient 路线需重新 `gclient sync`
- `wasi-v1` 分支（3 个自有提交：`69d85ba03` 加 WASI 支持、`9a4d28cc5` GN 警告修复、`4fc45593d` rebase 修复）**仍基于旧基座**，要用到新基座需 rebase 到 `72c5eb114`
- `pdfium_wasi.patch`（未跟踪）保持原样，未受影响

## 五、验证清单

- [ ] GN/Ninja 重建（或跑 `build_wasi.sh`），确认 WASI 目标不受 libwebp 移除与 DEPS 变化影响
- [ ] 用 `FPDF_SUBSET_NEW_FONTS` 保存一份"新增 CJK 文本"的 PDF，对比开关前后的文件大小（预期从"整字体嵌入"降到子集大小）
- [ ] 用 `FPDFTextObj_SetFontSize` + `FPDFText_SetPositions` 写最小示例，验证断行/定位可控
- [ ] `FPDFPage_GenerateContent` 后交叉验证渲染（Chrome / Acrobat / pdftoppm）与文本可选中性
- [ ] 评估把 `wasi-v1` rebase 到新基座，或改为"每步一个 patch 文件"的 ledger 方式便于跟上游

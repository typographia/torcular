# Vendor fork 分支约定与同步记录（2026-11-23）

> 目标：每个被 Torcular 使用的 vendor 仓库只保留**一个使用分支**，补丁分支可以存在，但落地后必须合进使用分支；其余上游/实验分支原样保留，不删除、不改写历史。
>
> 判定"使用分支"的依据：Torcular 的 `Cargo.toml` / `crates/*/Cargo.toml` 指向的目录，加上该目录当前 checkout 的分支。

## 一、总览

| 仓库 | 角色 | Torcular 依赖方式 | 使用分支 | 使用分支 tip | 本次动作 |
| --- | --- | --- | --- | --- | --- |
| [coreseekdev/tiny-skia](https://github.com/coreseekdev/tiny-skia) | 光栅化后端（Skia 移植） | `[patch.crates-io]` → `path = "../tiny-skia"`、`"../tiny-skia/path"` | `main` | `1222a2d` | 本地 5 个补丁提交此前未推送，已 push（`5d47547..1222a2d`，快进） |
| [coreseekdev/hayro](https://github.com/coreseekdev/hayro) | JBIG2 / JPEG2000 解码 | `[patch.crates-io]` → `path = "../hayro/hayro-jbig2"`、`"../hayro/hayro-jpeg2000"` | `torcular-patches` | `67886ea2` | 无需合并：只有该分支带解码器补丁（逐分支核验见下） |
| [coreseekdev/lopdf](https://github.com/coreseekdev/lopdf) | PDF 对象模型 / 解析 / 写出 | **不直接依赖**；实际编译的是 `vendor/lopdf` 快照 | `torcular` | `4db41dd` | `torcular-inline-colorspace` 已合入；随后恢复了测试基线（dev-deps、旧 PdfString/PdfName 测试、挂起测试 ignore），`cargo test --lib` 139 passed |
| （无 fork）`vendor/fax` | CCITT G3/G4 解码 | `path = "../../vendor/fax"` | — | crates.io 0.2.6 源码副本 | 无分支可管，见 `vendor/README.md` |

## 二、tiny-skia

远端：`https://github.com/coreseekdev/tiny-skia.git`（`origin`），上游 `linebender/tiny-skia`。

- `main`：使用分支。上游 `v0.12.0`（`e48b902`）+ 上游 3 个提交（tip `5d47547`）+ Torcular 补丁 5 个：
  - `d7cfc29` scan: harden the edge walk against adversarial geometry
  - `ff76a21` scan/aa: clamp blit_h spans to the clip window
  - `5d995f3` pipeline: clip non-separable blends on the low side, like Skia
  - `ae1a121` pipeline: add Skia's 8x8 ordered dither stage
  - `1222a2d` pipeline: pin the whole 8x8 dither tile
- 其余分支均为历史上游分支，与 Torcular 无关，保持不动：`gh-pages`（2022）、`std-simd`（2023）、`wm-lq`（2026-02，扫掠渐变 lowq，未消费）。

同步方法（补丁永远叠在 `main` 顶端，不另开长期分支）：

```sh
git -C ../tiny-skia fetch origin
git -C ../tiny-skia log --oneline --decorate origin/main..main   # 应只剩未推送的补丁
git -C ../tiny-skia push origin main
```

## 三、hayro

远端：`https://github.com/coreseekdev/hayro.git`，上游 `LaurenzV/hayro`。

- 基座：`3f3825c3`（同一次发布里的 `hayro-jbig2-v0.4.0` / `hayro-jpeg2000-v0.5.0` 标签；Torcular 只用这两个 crate，解释器不在依赖内）。
- `torcular-patches`：使用分支，`67886ea2`，10 个解码器提交（jbig2 损坏流恢复、EOF 填充、区域窗口；jpx 5/3 逆小波、`data_u16` 高位深输出等），并在 `8fb5280c` 打了 `torcular-v0.1.0` 标签。
- 分支核验（`git rev-list --count origin/main..<branch> -- hayro-jbig2 hayro-jpeg2000`）：`torcular-patches` = 10，其余每个远端分支都是 0。
- 未合并、也不该合并的分支：
  - `group-flags`：`origin/main` + 3 个提交，全部在 `hayro-interpret`（把 form group 的 isolated/knockout 标志传给 device）。与 Torcular 无关（Torcular 自带解释器，只用解码器）；且它基于更新的上游线，合进来等于顺带升级一堆上游提交。
  - `codex/alpha-mask-without-cs`：`hayro-interpret` 的软掩模修复，基座更老（v0.8.0），同样不消费。
  - `main`、`bump-pdf-writer`、`custom-test-harness`、`flate-bufread`、`skip-read-agree`、`v`、`hayro-v0.7.1`：上游 PR / 版本分支。

同步方法：

```sh
git -C ../hayro fetch origin --prune
git -C ../hayro log --oneline --decorate origin/main..torcular-patches -- hayro-jbig2 hayro-jpeg2000
git -C ../hayro push origin torcular-patches
```

## 四、lopdf

远端：`git@github.com:coreseekdev/lopdf.git`（`main` 只作为上游镜像：tip `7bc1a6d`，上游 `J-F-Liu/lopdf` `#673`）。

两个东西必须分清：

1. **实际编译的是 `vendor/lopdf`**：`crates/torcular-syntax/Cargo.toml` 里是 `lopdf = { path = "../../vendor/lopdf" }`。`vendor/lopdf` **不是 git 子仓**，它是 Torcular 仓库内的受控快照，上游锚点在 `refs.lock`（`rust/lopdf` = `15406c5f`），每一处本地改动都记在 `vendor/lopdf/CHANGELOG.torcular.md`。
2. **fork 的 `torcular` 分支是外部分支镜像**：`7bc1a6d` + 80 个提交（手写头/尾/交叉引用/内容流扫描器、借用式名字与字面串、CMap、内联图像、加密加载等性能重构），其中也带着 `vendor/lopdf` 的共享修复（已抽查：`decompressed_before_image_filter`、大纲环检测、内联图像颜色空间 resolver）。

因此 **`vendor/lopdf` 的树与 fork `torcular` 分支并不逐字节相同**：基线不同（`15406c5f` vs 更新的上游 `7bc1a6d`），各自还带有不同子集的改动。同步只能按补丁走，不能整棵树互相覆盖。

- `torcular`：使用分支，本次合并后 tip `4db41dd`（resolver + 测试基线恢复：lib 139 passed / 18 ignored；`tests/inline_colorspace` 4 passed；全测试可编译）。
- `torcular-inline-colorspace`：本次补丁分支（`5dbe5c8`，内联图像 `/CS` 通过回调解析，`Content::decode_with_inline_colorspaces`），已快进合入 `torcular`，分支本身保留。
- `main`：上游镜像，不动。

同步方法（fork 没有本地常驻克隆，按需 clone）：

```sh
git clone git@github.com:coreseekdev/lopdf.git /tmp/lopdf-fork
cd /tmp/lopdf-fork && git checkout torcular
git merge --ff-only origin/<patch-branch>     # 能快进就快进；不能快进才普通 merge，禁止 force
git push origin torcular
```

把改动搬进编译路径（反向）：把 fork 分支上的改动按文件贴回 `vendor/lopdf/src`，在 `CHANGELOG.torcular.md` 追加一条，然后跑 writer 往返与语料 gate；不要整树替换。

## 五、规则

- 每个仓库只有一个"被 Torcular 使用"的分支：tiny-skia `main`、hayro `torcular-patches`、lopdf `torcular`。
- 补丁分支允许存在（如 `torcular-inline-colorspace`），落地即合入使用分支；合入用快进优先，非快进用普通 merge，**不使用 force / rebase 改写已发布历史**。
- 上游 / 实验分支（`group-flags`、`wm-lq`、`std-simd`、`gh-pages` 等）不删除、不合并，除非确认其提交属于 Torcular 补丁。
- 判断"某个分支是否属于 Torcular"：看它是否改动 Torcular 实际消费的 crate（tiny-skia 光栅核心；hayro 仅 `hayro-jbig2` / `hayro-jpeg2000`；lopdf 的解析与写出），以及作者/提交信息是否指向本项目的参考对齐工作。
- 使用分支的 tip 变了就更新本文件的 tip；hayro 用 `torcular-vX.Y.Z` 标签标记被消费的快照。
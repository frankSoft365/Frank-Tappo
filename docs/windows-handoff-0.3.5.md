# Windows 0.3.5 版本 bump 交接与构建说明

本文件由 macOS 侧在 0.3.5 准备阶段留下，供 Windows 侧同步后直接执行。**版本号已经由 macOS 侧 bump 到 0.3.5，Windows 侧只需核对，不要再次 bump 成 0.3.6。**

## 1. 当前状态

- 工作分支：`main`。
- 功能提交：`8b20d990b0599eb30274616fd560acf4e8428886`（`feat: add the playground tab and refine the pet counter board`）
- 版本提交：`d933b5d29f5a1e29c2082e7bfe2edcf3ef68e058`（`chore: bump version to 0.3.5`）
- macOS 侧状态：**仅本地提交与本地构建，尚未 push、未打 `v0.3.5` tag、未创建 Release**；`origin/main` 仍停在 `22dda78`。
- `/Applications/Frank Tappo.app` 保持 0.3.4（用户明确要求手动升级，未替换安装版）。
- 工作区仅 `site/` 为 untracked（按约定不提交）。
- `src-tauri/target/release/latest.json` 仍是旧的 0.3.4 合并清单，**不是 0.3.5 清单**，发布前必须重新生成并合并。

## 2. 0.3.5 变更范围（相对 v0.3.4）

1. **游乐场标签页**：内置西格丽卡 / 莫宁预览，5 个图层显示开关、z 轴排序（0–99，带说明 tooltip）、眨眼节奏（0.2–3.0s，默认 1.5s，可立即眨眼）、眼睛 / 身体状态卡分开展示；首次进入自动弹出 coach mark，大标题旁「新手引导」按钮可重看；中英文文案与响应式样式齐全。
2. **桌宠计数板比例调整**：计数板 padding `4.2u → 3.6u`，数字 `32u → 34u` 并按 `Math.min(34, 340 / 文本长度)` 自适应，长数字保持在 220u 计数框内不溢出；设置按钮 `58u → 56u`，按钮内图标 `48u → 51u`；游乐场预览计数板同步为 230×43、数字 23px、icon 38×38、svg 35×35。
3. **预览配件锚点修复**：`5ae9b65`（`fix: anchor the preview accessory inside the letterboxed art rect`），v0.3.4 之后、0.3.5 之前已合入 `main`，0.3.5 一并带上。
4. 其他：Agent 教学相关改动不在本版本中，已从工作区剥离保存。

## 3. 版本号六处（已全部为 0.3.5）

| 文件 | 位置 / 字段 | 当前值 |
| --- | --- | --- |
| `package.json` | 第 4 行 `version` | `0.3.5` |
| `package-lock.json` | 第 3 行、第 9 行 `version` | `0.3.5` |
| `src-tauri/Cargo.toml` | 第 3 行 `[package] version` | `0.3.5` |
| `src-tauri/Cargo.lock` | `name = "frank-tappo"` 包块（第 943–944 行）`version` | `0.3.5` |
| `src-tauri/tauri.conf.json` | 第 4 行 `version` | `0.3.5` |
| `src/settings.ts` | 第 28 行 `FALLBACK_VERSION` | `"0.3.5"` |

注意：

- `src/settings.ts` 的 `FALLBACK_VERSION` 在 0.3.4 时曾经漏升、后补，本次必须核对，不允许停留在 0.3.4。
- `src-tauri/Cargo.lock` 中存在无关依赖的 `0.3.5` 版本号（约第 776 行），不要误改依赖版本。
- 不要再改 `README.md` 的版本号：README 与下载页目前仍如实描述已发布的 0.3.4；等真正发布 0.3.5 时再由发布者统一更新。

## 4. macOS 侧已完成的 0.3.5 构建（仅本机产物，未发布）

路径根：`src-tauri/target/release/bundle/`

| 产物 | 大小 | SHA-256 |
| --- | --- | --- |
| `dmg/Frank Tappo_0.3.5_aarch64.dmg` | 5,515,525 字节 | `8142918ef51e28b690a2b70d306ac62cf7094093264cb71ecdd80d179b8efc41` |
| `macos/Frank Tappo.app.tar.gz` | 4,463,514 字节 | `f2f08788b0dc69647715cd40da8ea4aa712b33d06637d5b2fc5048330184fb77` |
| `macos/Frank Tappo.app.tar.gz.sig` | 428 字节 | （updater 签名，随发布上传） |

校验结果：

- DMG `hdiutil verify`：VALID。
- DMG 内 `Frank Tappo.app`：`CFBundleShortVersionString = 0.3.5`，`CFBundleIdentifier = com.franktappo.app`，`lipo -archs = arm64`。
- `codesign --verify --deep --strict`：valid on disk / satisfies its Designated Requirement；`Identifier=com.franktappo.app`，`flags=0x10000(runtime)`，`Authority=Apple Development: frankzhen2025@outlook.com (229C85AXHC)`，`TeamIdentifier=GML6M83HDT`。
- 构建时带 `APPLE_SIGNING_IDENTITY` 与 `TAURI_SIGNING_PRIVATE_KEY`（私钥在 `/Users/frank/myCodes/secret-key/frank-tappo.key`，仓库外，绝不提交/粘贴）。
- macOS 构建日志中的 `AtomicU64`、`initial_taskbar_icon`、`PressSource` 未使用警告是 macOS 条件编译下的既有警告，非阻塞。

## 5. Windows 侧操作步骤

### 5.1 同步与核对

先同步到包含本文件的提交（至少包含 `8b20d99` 与 `d933b5d`），然后核对版本六处仍为 `0.3.5`，确认工作区干净、没有把版本改成 0.3.6。若 Windows 本地有未同步改动，先合并/rebase 再核对，不要覆盖或重复 bump。

### 5.2 构建 NSIS 安装包

在仓库根目录 PowerShell 执行：

```powershell
npm ci
npm run build

$env:TAURI_SIGNING_PRIVATE_KEY = "$env:USERPROFILE\.tauri\frank-tappo.key"

npm run tauri -- build --target x86_64-pc-windows-msvc --bundles nsis --ci
```

私钥位于 `C:\Users\朕\.tauri\frank-tappo.key`（无密码、仓库外）；**绝不提交、绝不粘贴到聊天或 Issue，也不要打印私钥内容**。

预期产物：

- `src-tauri\target\x86_64-pc-windows-msvc\release\bundle\nsis\Frank Tappo_0.3.5_x64-setup.exe`
- `src-tauri\target\x86_64-pc-windows-msvc\release\bundle\nsis\Frank Tappo_0.3.5_x64-setup.exe.sig`

构建完成后记录并回报：

```powershell
$exe = "src-tauri\target\x86_64-pc-windows-msvc\release\bundle\nsis\Frank Tappo_0.3.5_x64-setup.exe"
(Get-Item $exe).Length
(Get-FileHash $exe -Algorithm SHA256).Hash
Test-Path "$exe.sig"
```

同时确认安装包 `FileVersion` / 应用运行版本为 `0.3.5`，`.sig` 非空且与 `src-tauri/tauri.conf.json` 的 updater 公钥配对。

### 5.3 不要擅自动已安装版本或发布

- 未经用户明确要求，不要替换用户机器上的已安装应用，也不要创建/修改 GitHub Release、tag 或推送。
- Windows 侧当前任务只是版本核对 + 构建 `0.3.5` NSIS 安装包并回报产物数据；后续发布由用户确认后双平台一起进行。

## 6. 若后续收到发布指令（latest.json 注意事项）

发布前必须先满足以下条件，避免重演 0.3.4 的 Windows「更新失败」：

1. **双平台资产都是 0.3.5**：`latest.json` 顶层 `version` 是全局比较口径，平台条目只有 `url` + `signature`，没有平台级版本。任何平台的新清单都不能指向旧安装器（0.3.4 及更早），也不能在缺某个平台 0.3.5 安装器时伪造或复用旧链接。
2. 资产名按点号形式上传（与既有惯例一致）：`Frank.Tappo_0.3.5_x64-setup.exe`、`Frank.Tappo_0.3.5_x64-setup.exe.sig`；macOS 为 `Frank.Tappo_0.3.5_aarch64.app.tar.gz`、`.sig`。可在构建目录复制/改名为点号名后再运行 `node scripts/update-manifest.mjs`，保证 URL 使用点号名且 `.sig` 同名可读。
3. 合并清单包含 `darwin-aarch64` 与 `windows-x86_64` 两条，都由各自平台 0.3.5 的 `.sig` 生成；URL 指向 `releases/download/v0.3.5/...`。
4. Release 同时上传两个固定别名资产供官网下载按钮使用：`FrankTappo-macos-arm64.dmg`、`FrankTappo-windows-x64-setup.exe`（站点本身版本无关，无需改版）。
5. 上传后把线上 `https://github.com/frankSoft365/Frank-Tappo/releases/latest/download/latest.json` 与本地合并清单逐字节比对，必须完全一致。
6. 发布完成后才更新 README 的版本 / 更新说明、打 tag `v0.3.5` 并推送，再验证 0.3.4 → 0.3.5 在线更新闭环（设置页检查更新 → 下载 → 自动重启为新版，计数器与设置保留）。

## 7. 验收要点（Windows 构建后 / 发版前）

- Windows NSIS 安装包与 `.sig` 均存在，大小、SHA-256 已记录，资源版本为 `0.3.5`。
- 设置页出现「游乐场」标签页，可打开内置角色预览、图层开关、z 轴、眨眼节奏、状态卡与新手引导；中英文无 raw i18n key。
- 桌宠计数板视觉为调整后的中间档（不要退回 0.3.4 的厚度或过激版本），长数字不溢出；点击计数后计数板位置稳定。
- 确认未改动 macOS 已构建产物；若执行发布，按第 6 节核对 `latest.json`。

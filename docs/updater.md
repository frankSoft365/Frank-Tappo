# 应用内更新（tauri-plugin-updater）

> 用户在已安装的原应用上直接更新：设置页一键「立即更新」，安装器就地覆盖旧版并自动重启，不再手动删除后重装。
> 相关代码：`src/settings.ts`（更新卡片）、`src/main.ts`（齿轮红点）、`src-tauri/tauri.conf.json`（`plugins.updater`）、`scripts/update-manifest.mjs`（发布清单）。

## 1. 运行时怎么工作

1. **检查**：插件拉取 `https://github.com/frankSoft365/Frank-Tappo/releases/latest/download/latest.json`，与当前版本做 SemVer 比较。旧版基于 raw.githubusercontent.com 的检查已废弃（该域在国内网络不可达且无法安装更新）。
2. **入口**：
   - 平时静默检查：桌宠启动 1.5s 后查一次，之后每 6 小时复查；发现新版本只在齿轮按钮上冒小红点，不打扰用户；
   - 设置页不自动检查：结论行（已是最新/发现新版本）只在用户点「检查更新」后出现，之后再点同一按钮才是下载安装。
3. **下载与安装**：点「立即更新」→ 下载 `*-setup.exe`（显示百分比）→ 校验 minisign 签名 → 以 `passive` 模式静默运行 NSIS 安装器。Windows 安装器会退出旧进程、就地覆盖安装、装完自动拉起新版本；进程在安装阶段退出属平台限制。
4. **数据不受影响**：安装目录（D:\Frank Tappo）路径不变，计划任务、计数器、settings、皮肤（APPDATA）全部保留。
5. **macOS**：同一清单机制，`.app.tar.gz` 替换后调 `relaunch()`；尚未在真机验证。
6. **dev 防护**：`tauri dev` 构建的按钮只打开 release 页，绝不触发自装（避免 dev 进程被安装器结束）。

## 2. 签名密钥（必须保管好）

- 私钥：`C:\Users\朕\.tauri\frank-tappo.key`，无密码，**在仓库之外**。必须离线备份（U 盘/密码管理器）。丢失或泄漏的后果：无法再为已安装用户签名新版本，用户只能手动重装。
- 公钥：已写入 `tauri.conf.json` 的 `plugins.updater.pubkey`（可公开，绝不能替换成不配对的私钥）。
- 私钥绝不提交、绝不粘贴到聊天/Issues。

## 3. 构建（每台打包机）

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "$env:USERPROFILE\.tauri\frank-tappo.key"
npm run tauri -- build --target x86_64-pc-windows-msvc --bundles nsis --ci
```

`bundle.createUpdaterArtifacts: true` 后，**打包必须带签名私钥**（`tauri dev` 不受影响），否则构建直接报错。产物：

- `src-tauri/target/release/bundle/nsis/Frank Tappo_<ver>_x64-setup.exe`
- `...setup.exe.sig`（签名，发布时要一起上传）

macOS 在 Mac 上构建，额外得到 `bundle/macos/Frank Tappo.app.tar.gz` + `.sig`。

## 4. 发布流程

1. 版本号同步：`package.json`、`package-lock.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock`、`src-tauri/tauri.conf.json`、`src/settings.ts` 的 `FALLBACK_VERSION`。
2. 按第 3 节构建（确保带上一步的私钥环境变量）。
3. 生成更新清单：`node scripts/update-manifest.mjs` → `src-tauri/target/release/latest.json`（自动读取包版本、`.sig` 与平台，URL 指向 `releases/download/v<ver>/<资产名>`）。
4. 发布：`gh release create v<ver>`，资产必须包含 **setup.exe、setup.exe.sig、latest.json**（macOS 版再加 `.app.tar.gz` + `.sig`）。资产文件名与 manifest 里 URL 编码后的名字保持一致（含空格）。
5. 验证：装旧版 → 设置页检查更新 → 出现「立即更新」→ 一键更新后版本变化、计数器与设置保持。

## 5. 首次升级注意

- 0.3.2 及更早的已安装版本**没有**更新插件，无法自更新：它们仍走旧逻辑（打开 release 页手动下载）。需要手动安装一次带本功能的首个版本（0.3.3+），此后全部在线更新。
- 老版本的检查按钮打开的是 release 页面，不受 latest.json 影响。

## 6. 常见失败

| 现象 | 原因 |
| --- | --- |
| 检查失败（错误态） | latest.json 未随 Release 上传，或网络不可达 github.com |
| 下载后提示 signature verification failed | 打包私钥与内嵌公钥不配对 |
| 更新后版本没变（Windows 装回旧版） | latest.json 顶层 `version` 是全局比较口径（没有平台级版本）。某平台未构建新版时，不能把该平台条目指向旧安装器：客户端会被提示新版，装回来的却是旧版。未构建期间先移除该平台条目，构建后再补录 |
| 检查失败 target not found | latest.json 缺当前平台的条目（该平台新版未构建/未补录；如 Windows 0.3.4 未构建期间，windows 条目被暂时移除） |

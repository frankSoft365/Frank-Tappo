# Frank Tappo

一只跨平台的开源桌面宠物：你在电脑上敲键盘、点鼠标或按手柄，桌面上的像素角色就跟着拍手回应，并累计总次数。

![Frank Tappo 桌宠截图](./docs/assets/pet-screenshot.jpg)

## Get Started

### 下载

| 平台 | 安装包 |
| --- | --- |
| macOS 12+（Apple Silicon） | [FrankTappo-macos-arm64.dmg](https://github.com/frankSoft365/Frank-Tappo/releases/latest/download/FrankTappo-macos-arm64.dmg) |
| Windows 10/11 x64 | [FrankTappo-windows-x64-setup.exe](https://github.com/frankSoft365/Frank-Tappo/releases/latest/download/FrankTappo-windows-x64-setup.exe) |

链接固定指向最新版本（当前双平台均为 0.3.7），也可以从 [Releases](https://github.com/frankSoft365/Frank-Tappo/releases/latest) 或[下载页](https://frank-tappo-mbsdnguf5si.qoder.zone) 获取。

### 安装

- **macOS**：打开 DMG，将应用拖进「应用程序」后启动。首次使用需在「系统设置 → 隐私与安全性 → 输入监控」中允许 Frank Tappo，然后从托盘退出并重新打开。当前为 Apple Development 签名、未公证，若被拦下先执行 `xattr -dr com.apple.quarantine "/Applications/Frank Tappo.app"` 去掉隔离属性。
- **Windows**：运行安装包；SmartScreen 提示「未知发布者」时选择「更多信息 → 仍要运行」。首次启动需在 UAC 弹窗中同意创建登录计划任务（全窗口计数依赖它）。

### 使用

- 启动后桌宠出现在桌面右下角：敲键盘、点鼠标、按手柄，它都会拍手回应，角色下方的控制栏显示累计总次数。
- 点控制栏的 ☰ 打开「更多」窗口：切换角色与配件、导入自己的角色包（ZIP）、调整大小（60%–150%）、透明度、隐藏快捷键（默认 F9）与开机自启。
- 按住桌宠或控制栏可拖动；托盘菜单可切换「隐藏桌宠 / 显示桌宠」、打开设置或退出。退出请用托盘「退出」，保证最后的计数保存。

详细安装包与哈希见 [安装包与试用](#安装包与试用)，完整交互说明见 [交互与界面](#交互与界面)；其他文档：[PRD](./PRD.md) · [皮肤包契约](./docs/skin-manifest.md) · [设计稿规范](./docs/design-draft-spec.md) · [开发日志](./docs/dev-log.md)。

## 0.3.7 更新

- 修复：Windows「导入角色包」的点击导入按钮现在由提权宿主进程弹出系统文件选择框，解决提权运行时无法弹出选择框的问题；首次打开「更多」窗口即完成拖放目标注册。由于资源管理器拖入仍受权限隔离限制，Windows 文案改为仅提示点击导入。
- 修复：右键点击桌宠打开与托盘一致的菜单，不再出现浏览器默认菜单；再次右键即可关闭菜单，连续右键不会重复弹出或叠加菜单；「更多」窗口在前台时也能正常右键打开；菜单关闭后恢复原来的前台窗口。
- 调整：桌宠窗口的鼠标指针改为始终默认箭头样式，仅计数板上的「更多」按钮显示小手。
- 移除：双平台删除点击穿透功能——托盘菜单不再提供该开关，桌宠状态徽标及相关前端入口同步移除。
- macOS 安装包：`Frank.Tappo_0.3.7_aarch64.dmg`（5,569,829 字节，SHA-256 `1ac692964baf78ea16c2cecc0ba8f1a8acbeccb64cb5351d8f6a03c49d426b0a`）；应用内更新包 `Frank.Tappo_0.3.7_aarch64.app.tar.gz`（4,518,504 字节，SHA-256 `82820f56d1eb56e275ce51984a285bd0b6c6516b45c47bc2a8c14c0f2d18a971`）。0.3.3–0.3.6 用户可直接在设置页应用内更新到本版。
- Windows 安装包：`Frank.Tappo_0.3.7_x64-setup.exe`（NSIS，2,918,173 字节，SHA-256 `ba2950bd88630f53cf2c9554a9294eb48f14fd9a6a78b30835632fdf01155b33`）。0.3.3–0.3.6 用户可直接在设置页应用内更新到本版。

## 0.3.6 更新

- 创作页新增「创作引导」：8 步上手画角色——准备 Aseprite、准备画布、睁眼 head、闭眼 head、常态身体、左手拍击、右手拍击、导出并创建。每一步带示例图与检查清单，软件步骤提供官网购买与源码编译链接；完成后进入「导入角色包」页，选择或拖入 ZIP 即可创建会眨眼、会拍手的角色。
- 角色页新增「管理」页签：列出我导入的角色包，可重命名、删除（删除正在使用的角色会切回默认角色），也可从这里导入新角色；导入页支持直接拖入 ZIP。
- 修复：Windows 开启 140% 文本缩放等窄窗下，「游乐场」改为自适应两列布局（更窄时侧栏收成图标栏），整页不出现横向溢出与多余滚动，新手引导 3 步的目标元素与气泡保持在视口内。
- 修复：手柄摇杆方向参与计数——推离中心 ≥50% 计一次，回落到 ≤35% 才松开；斜推双轴只计一次，反向直推先松开旧方向再计新方向；连接后 500ms 稳定期内已推住的摇杆不补计，断开时清理按住状态。手柄按钮与扳机行为不变。
- macOS 安装包：`Frank.Tappo_0.3.6_aarch64.dmg`（5,555,649 字节，SHA-256 `5a776879634dd3d78be84c7f03691858fd3674fa526584c8ed17778e8d98adc2`）；应用内更新包 `Frank.Tappo_0.3.6_aarch64.app.tar.gz`（4,503,963 字节，SHA-256 `58395d84b13212b65b78107a3d7f216235378a5a7a7781e8584180a784649652`）。0.3.3–0.3.5 用户可直接在设置页应用内更新到本版。
- Windows 安装包：`Frank.Tappo_0.3.6_x64-setup.exe`（NSIS，2,904,646 字节，SHA-256 `8bb2755eaa146c3b64e82de28cd5f96944d73c8b2369f2402df016c6907d91bc`）。0.3.3–0.3.5 用户可直接在设置页应用内更新到本版。

## 0.3.5 更新

- 新增「游乐场」标签页：内置西格丽卡与莫宁预览，可开关角色图层、调整 z 轴层级（0–99，带含义提示）与眨眼节奏（0.2–3.0 秒，默认 1.5 秒，可让角色立刻眨眼），并分别查看眼睛状态与身体状态。首次进入自动弹出新手引导，之后可点大标题旁的「新手引导」重看；支持中英文与窄窗布局。
- 桌宠计数板比例调整：缩小上下留白，放大数字与「更多」按钮图标；长数字按位数自适应，保持在计数框内不溢出。游乐场预览计数板同步调整。
- 修复：设置页角色预览中的配件锚点在角色画布存在留白时发生偏移。
- macOS 安装包：`Frank.Tappo_0.3.5_aarch64.dmg`（5,515,525 字节，SHA-256 `8142918ef51e28b690a2b70d306ac62cf7094093264cb71ecdd80d179b8efc41`）；应用内更新包 `Frank.Tappo_0.3.5_aarch64.app.tar.gz`（4,463,514 字节，SHA-256 `f2f08788b0dc69647715cd40da8ea4aa712b33d06637d5b2fc5048330184fb77`）。
- Windows 安装包：`Frank.Tappo_0.3.5_x64-setup.exe`（NSIS，2,869,617 字节，SHA-256 `dfcf0b76421d11e20ec0fbfc07db00d05e19910b928ed1bd2b70612472fc3ffb`）。0.3.3、0.3.4 用户可直接在设置页应用内更新到本版。

## 0.3.4 更新

- 侧面配件系统：配件 manifest 新增 `attach` 相对锚点（`u`/`v` 为 0–1，相对当前角色主体 alpha 包围盒）。同一配件不再需要为每个皮肤手写挂点：运行时按角色实际画布自动推导位置，创作页导入的新角色也能直接佩戴；皮肤 manifest 的显式 `mounts.side` 仍作为精确覆盖、优先于 `attach`。
- 首个正式配件包「小翼龙·冷凝」：静态小翼龙戴在角色头部左侧（97×97 RGBA 原画，显示宽度 156）。角色页配件栏点击装备/卸下，设置页预览与桌宠同步生效。
- 更新检查更安静：设置页不再打开即自动检查，「已是最新 / 发现新版本」结论行只在用户点「检查更新」后出现，再点同一按钮才是下载安装。平时仍由桌宠在启动 1.5 秒后、之后每 6 小时静默检查，落后时只在齿轮按钮上冒红点。
- 修复：设置页角色预览的配件层在 0.3.x 重构后不显示（前台配件改挂覆盖 SVG）。
- macOS 安装包：`Frank.Tappo_0.3.4_aarch64.dmg`（5,508,625 字节，SHA-256 `b90f3b3e9d526a848a70bdbfb32926b5293cd448991bca18362908c5df9c61dd`）；应用内更新包 `Frank.Tappo_0.3.4_aarch64.app.tar.gz`（4,454,595 字节，SHA-256 `d5ed9ce3e10f66d74127fb16479af2f30ed0361f063ec0b350d676bf2699472b`）。
- Windows 安装包：`Frank.Tappo_0.3.4_x64-setup.exe`（NSIS，2,860,786 字节，SHA-256 `d08eed92526092573cffb4e622f2fea9b60663f90891b15acda3e06aacf088d8`）。0.3.3 用户可直接在设置页应用内更新到本版。

## 0.3.3 更新

- 应用内更新：设置页新增「检查更新」卡片，打开设置即自动检查（30 分钟内不重复），发现新版本可一键下载安装；桌宠控制栏的齿轮在有待装更新时显示红点（启动 1.5 秒后静默检查，之后每 6 小时一次）。清单走 GitHub Release 的 `latest.json`，安装包经 minisign 签名校验；Windows 用 NSIS `passive` 模式就地覆盖并自动拉起新版本，macOS 替换 `.app` 后重启。**0.3.2 及更早没有更新插件，本版需要手动下载安装一次**，之后即可在线更新。
- 拍手机制重做（三处修复）：① 一拍只计一次——组合键、鼠标多键同包、键鼠同时按下，从拍起点 25ms 内的按下都视为同一动作；② 每次计数立即拍一下，拍手节奏跟随输入快慢（旧的固定 200ms 下拍 + 70ms 抬手 + 欠拍队列已删除）；③ 被计数那一按的物理抬起立即收手（最短 50ms 可见停留，200ms 为无释放来源的上限；macOS 修饰键因没有单键身份沿用 200ms 兜底）。
- macOS 安装包：`Frank.Tappo_0.3.3_aarch64.dmg`（5,492,720 字节，SHA-256 `e69ead1535e4497e192dd04dab520830347a414fe0503283894592358b1e9c05`）；应用内更新包 `Frank.Tappo_0.3.3_aarch64.app.tar.gz`（4,440,964 字节，SHA-256 `a442ac7ea1be7a63e608725500c79cfcf6d0093ba7f3154bce572560d1eaf4af`）。
- Windows 安装包：`Frank.Tappo_0.3.3_x64-setup.exe`（NSIS，2,846,211 字节，SHA-256 `f7b66bc45f08dbb7cd751b159bb4a36660dc52efccc922998b560a46a23d7e31`）。

## 0.3.2 更新

- 新增「开机自动启动」设置项，默认开启：macOS 写入每用户 LaunchAgent（`~/Library/LaunchAgents/com.franktappo.app.plist`），Windows 改写登录计划任务的 LogonTrigger；设置页切换立即生效并持久化。
- 「隐藏桌宠」设置项下方补充说明「通过快捷键切换显示或者隐藏桌宠」。
- 内置莫宁角色包：format 1 六层，58×58 画布按 alpha 并集裁剪、展示宽度 300、贴板下移 7；角色页现在有西格莉卡与莫宁两个角色。
- 合并 Windows 侧修复：隐藏时保持复杂遮挡区域、dev 构建跳过提权转交、快捷键录入器重做（占用/缺修饰键提示、自适应宽度）。
- macOS 安装包：`Frank.Tappo_0.3.2_aarch64.dmg`（4,578,157 字节，SHA-256 `9bf19d25b765e834d9ecfba2afb15e29c284b72b159d139afa61b33f28ca6042`）。
- Windows 安装包：`Frank.Tappo_0.3.2_x64-setup.exe`（NSIS，2,011,226 字节，SHA-256 `32d773a70cae62e72424cc988c08891b5927f5ed80ce054974bcb1a8b4837e6d`）。

## 0.3.1 更新

- 新增显示/隐藏桌宠的全局快捷键：设置页「隐藏桌宠」左侧点入录入框即清空待录、光标闪烁，按下组合键立即记录并全局生效；未改直接离开保留原值。默认 F9，F1–F24 可单独绑定，其它按键需带至少一个修饰键，× 一键清空。
- 创作页改为「角色包」单文件导入：画师把六张设计稿（完整图、睁眼主体、闭眼主体、常态手臂、左手拍击、右手拍击）按固定文件名打成 ZIP，用户只导入这一个文件即可生成会眨眼、会拍手的角色。选包时即按文件名检查缺层（64MB 上限），创建时校验同一画布、睁眼/闭眼有差异并自动裁剪，创建成功后自动切换新角色；已存在的用户角色不受影响。
- macOS 安装包：`Frank.Tappo_0.3.1_aarch64.dmg`（4,569,368 字节，SHA-256 `b6f720263929984f3ec99dcee6d798bb434e1dac7105caa0c2352aa9cfe4dcef`）。
- Windows：本版暂未构建 0.3.1 安装包，Windows 用户继续使用 0.2.6。

## 0.3.0 更新

- 重构角色形象动态实现，统一角色资产模型：xigerika 升级为分层资产——一张完整图 + 五个同画布透明图层（`head1/head2/body1/body2/body3`），头部在下、身体在上叠放，出拳手臂不再被胸像盖住；拍击火花完全由原画动作层提供，不再叠加计数板火花；画布按六层 alpha 并集裁剪并用 `display.drop` 补偿，常态身体底边与计数板顶边像素级贴合。
- 角色列表仅保留 xigerika，配件列表清空；角色切换与配件装配的加载管线保留——新增角色/配件仍是新增目录即生效，设置中的角色页、配件空态与 `set_skin`/`set_accessory` 命令照常工作。

## 0.2.3 更新

- Windows：覆盖层实现实机验证基本完成——桌宠不再影响被遮挡应用（Qoder 等）的渲染，点击不抢前台；「更多」窗口在前台时桌宠也能正常拖动；「查看日志」按钮可用；运行日志带时间戳写入本地日志文件（含会话环境与失败诊断）。
- 本版新增 Windows x64 安装包：`Frank.Tappo_0.2.3_x64-setup.exe`（NSIS，1,934,429 字节，SHA-256 `9ef5252fd7dab3f204be797450510a60b783dc9252e6362a81c01165d12b4086`），见 [Release v0.2.3](https://github.com/frankSoft365/Frank-Tappo/releases/tag/v0.2.3)；macOS 请使用 0.2.6 DMG（macOS 行为与本版一致）。

## 0.2.4 更新

- Windows：新增「游戏内计数」开关（设置页，默认关闭）。开启后首次需在 UAC 中授权一次创建登录计划任务；之后每次启动都会经由该任务静默以管理员权限运行（与 Wuwa Tappo 相同），从而统计运行在管理员权限下的游戏与启动器窗口里的点击。取消授权不会改动任何设置；关闭开关会删除该计划任务。
- Windows：全局键鼠监听从低级钩子换成 Raw Input 隐藏接收窗。低级钩子在管理员权限窗口上会被 UIPI 过滤（这正是此前游戏里不计数的根因）；Raw Input sink 在普通与提权实例中都能收到完整输入，长按去重、左右键独立计数的行为不变。
- 本版安装包：`Frank.Tappo_0.2.4_x64-setup.exe`（NSIS，1,945,497 字节，SHA-256 `05f94ffdd39a77ed383d18ceb2542e5c4f1d289059c14ee430bf3cce4fde01b2`），见 [Release v0.2.4](https://github.com/frankSoft365/Frank-Tappo/releases/tag/v0.2.4)。

## 0.2.5 更新

- Windows：桌宠的绘制位置改由页面自己上报的像素比例（`window.devicePixelRatio`）决定。开启系统「文本缩放」（本机 140%）时，WebView2 会把文本缩放乘进页面栅格化比例，旧版本按显示缩放换算裁剪区，导致角色被画到裁剪区之外——屏幕上找不到桌宠，但它仍在计数。0.2.1~0.2.4 在文本缩放 ≠100% 的机器上都有此问题，0.2.5 起修复。
- Windows：「隐藏桌宠」不再撤掉任务栏图标。此前隐藏走 `ShowWindow(SW_HIDE)`，会清掉窗口的可见标志、shell 随之收起任务栏按钮；现在隐藏改为把裁剪区置空（既不绘制也不接收点击），窗口保持可见，任务栏图标常驻。代价是隐藏后窗口仍出现在任务栏与 Alt+Tab 列表里，缩略图为空白。
- Windows：全窗口计数改为默认行为，删除设置页的「游戏内计数」开关。静默提权（计划任务）在建窗之前完成，任何权限级别的前台窗口里的点击开箱即统计；首次仍需在一次 UAC 中授权创建计划任务，取消授权则本次以普通权限运行并在下次启动自动重试。
- Windows：启动日志顺序改为反映真实执行顺序（转交 → WebView2 参数 → 会话横幅 → 权限 → 输入监听）。
- 本版安装包：`Frank.Tappo_0.2.5_x64-setup.exe`（NSIS，1,944,563 字节，SHA-256 `eb8fa54285b99288fe60c855335e9b7dc4b6da2c8e91f1402a108385a394fe66`），见 [Release v0.2.5](https://github.com/frankSoft365/Frank-Tappo/releases/tag/v0.2.5)。
- 已知限制：升级或移动安装位置后，计划任务仍指向旧 exe 路径，重启一次应用即可自动重建；桌宠的物理尺寸现在随文本缩放变化，设置里的「大小」滑杆含义是 CSS 尺寸而非屏幕尺寸。
- 已知问题（0.2.5）：点「隐藏桌宠」再点「显示桌宠」后，整个应用无响应（页面不再更新，只能结束进程；独立线程的计数仍在累加，所以气泡数字会滞后）。原因是 unhide 时主线程重复锁同一个几何互斥量而自锁，托盘菜单走的是同一条路径，因此设置页和托盘都会触发。**已在 0.2.6 修复，0.2.5 用户建议直接升级。**

## 0.2.6 更新

- Windows：修复「隐藏桌宠 → 显示桌宠」往返后整个应用无响应（0.2.5 引入）。显示时 `set_pet_hidden_state` 还持着 canvas 锁，就去调用同样要拿这把锁的 `commit_overlay_canvas`；标准库 Mutex 不可重入，于是主线程每次显示都把自己锁死——设置页开关和托盘菜单走同一条路径，两边都能触发。计数跑在独立线程，所以现象是「气泡数字还在涨、页面彻底不动」，只能结束进程。现在改为先把几何拷出、锁在语句结束即释放，再提交 canvas。
- macOS：补齐 macOS（Apple Silicon）DMG，行为与 0.2.3 一致（0.2.4–0.2.6 的改动全部位于 Windows 专属路径）；Apple Development 签名、未公证，首次安装需在「输入监控」中授权后重启应用。
- 本版安装包：Windows `Frank.Tappo_0.2.6_x64-setup.exe`（NSIS，1,945,087 字节，SHA-256 `aaac36dd6a85da1ab3f37580157180971c1782bcb3462f5be8c31dac6f57347b`）；macOS `Frank.Tappo_0.2.6_aarch64.dmg`（4,741,553 字节，SHA-256 `5697b2b5a301aea20ad1184fe63af88ad4b3e0495cec20dedb3bf1c99dbeb785`）。见 [Release v0.2.6](https://github.com/frankSoft365/Frank-Tappo/releases/tag/v0.2.6)。
- 除该回归修复外，0.2.6 与 0.2.5 功能一致；文本缩放几何、隐藏保留任务栏图标、默认全窗口计数等改动均沿用 0.2.5。

## 安装包与试用

### Apple Silicon Mac

- 安装包（macOS 最新 0.3.7）：`Frank.Tappo_0.3.7_aarch64.dmg`（5,569,829 字节，SHA-256 `1ac692964baf78ea16c2cecc0ba8f1a8acbeccb64cb5351d8f6a03c49d426b0a`），仅适用于 M 系列芯片 Mac。
- GitHub Release（macOS 当前可用）：[v0.3.7](https://github.com/frankSoft365/Frank-Tappo/releases/tag/v0.3.7)（GitHub 展示资产名时会把空格规范成点号）。
- 从 0.3.2 及更早升级：那一代没有更新插件，需手动安装一次 0.3.3 或更新版本；之后设置页「检查更新」即可在线升级。0.3.3–0.3.6 用户可直接在设置页在线更新到 0.3.7。
- 打开DMG，将应用拖到“应用程序”后启动。首次使用在系统设置的“隐私与安全性 → 输入监控”中允许Frank Tappo，然后从托盘退出并重新打开。
- 当前使用Apple Development开发签名，未做Developer ID分发签名或Apple公证。本机实测：给解包后的应用加上 `com.apple.quarantine` 再评估，`spctl -a -t exec` 直接返回 `rejected`（普通打开和右键打开两种上下文都是），所以别的Mac上“仍要打开”流程不一定出现。确认安装包来自可信来源后，先拖进“应用程序”，再执行 `xattr -dr com.apple.quarantine "/Applications/Frank Tappo.app"` 去掉隔离属性即可正常启动；不要关闭系统安全检查，也不要长期跳过签名校验。
- 不要同时运行开发实例和安装版，两者共享同一设置与累计计数文件。退出应使用托盘“退出”，保证最后的计数保存。
- 托盘菜单：「隐藏桌宠 / 显示桌宠」「设置…」「角色…」「退出」。后两项直接打开「更多」窗口的对应页面。

### Windows 10/11 x64

- 安装包（0.3.7）：`Frank.Tappo_0.3.7_x64-setup.exe`（NSIS，2,918,173 字节，SHA-256 `ba2950bd88630f53cf2c9554a9294eb48f14fd9a6a78b30835632fdf01155b33`），从 [Release v0.3.7](https://github.com/frankSoft365/Frank-Tappo/releases/tag/v0.3.7) 下载；GitHub 展示资产名时会把空格规范成点号。0.2.5 带「隐藏→显示往返后应用无响应」的回归，请直接跳过它装 0.3.7。从 0.3.2 及更早升级需要手动安装一次 0.3.3 或更新版本，此后可在设置页在线更新；0.3.3–0.3.6 用户可直接在设置页在线更新到 0.3.7。
- 未配置分发签名，安装或启动时 SmartScreen 可能提示「未知发布者」，确认来源可信后选择「仍要运行」；不要关闭系统防护。
- 缺少 WebView2 时安装程序会联网安装运行时；应用不需要账号或远端服务。
- 不要同时运行开发实例和安装版，两者共享同一设置与累计计数文件。退出应使用托盘「退出」，保证最后的计数保存。

#### 本机构建

把源码包解压到Windows电脑后，先安装Node.js 24 LTS、Rust稳定版MSVC工具链、Visual Studio 2022 Build Tools的“使用C++的桌面开发”工作负载和Windows SDK，再打开新的PowerShell窗口。

在包含package.json的项目目录执行：

```powershell
npm ci
npm run build
rustup target add x86_64-pc-windows-msvc
cargo test --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc
npm run tauri -- build --target x86_64-pc-windows-msvc --bundles nsis --ci
```

构建完成后，从`src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/`取得安装程序；首次构建需要联网下载依赖与构建工具。

发给其他同学前，在构建电脑上实际验证安装/启动、键鼠长按只计一次、松开重按、隐藏/显示菜单、设置缩放、切换角色、退出后计数恢复；手柄支持还需连接真实设备测试。构建成功不等于这些功能已通过验收。

#### Windows 覆盖窗拖动

Windows 自 0.2.3 起将宠物渲染在工作区大小的透明非激活覆盖窗里：窗内只有宠物矩形参与命中，其余区域不接收鼠标事件，不抢前台，也不影响被遮挡应用的渲染。拖动全程在网页内完成——指针捕获后直接改画布 CSS 偏移，零逐帧 IPC；真正起拖时原生侧临时解除区域裁剪（`begin_overlay_pet_drag`），松手时一次性提交（`end_overlay_pet_drag`：钳制边界、收紧区域、回写画布）。窗口本身始终不移动，因此不存在抓取点漂移或往返累积偏移；不限制或移动鼠标指针。边距保持顶部/左右 24 逻辑像素、底部 0；「更多」窗口在前台时拖动同样有效。macOS 仍走已验证的网页拖动路径。

验收时分别在角色中心、边缘和控制栏按下拖动，快速来回移动并急停，检查拖动跟手、原地单击不跳位、松手后停在钳制边界内（右侧与底部可贴边）；再检查「更多」窗口在前台时仍可拖动。Windows 目标的类型检查与浏览器回归不能替代系统级拖动验收。

## 角色与皮肤包

![西格莉卡](./src/assets/skins/xigerika/default.png)
![莫宁](./src/assets/skins/moning/default.png)

- 每个皮肤包 = `src/assets/skins/<id>/manifest.json` + 像素素材；两种契约格式并存：
  - **format 0（整帧）**：六张同画布 PNG，`手 ∈ {抬起, 左, 右} × 眼 ∈ {睁, 闭}` 六态直接切换。运行时仍支持该格式；0.3.0 起发布包只含 format 1 的 xigerika 与 moning。
  - **format 1（分层）**：一张完整图 `image` + 五个透明图层 `head1/head2/body1/body2/body3`，同一画布。`head1` 常显、`head2` 是闭眼头部；`body1` 是常态、`body2`/`body3` 是左手/右手动作。头部在下、身体在上叠放（出拳手臂不被胸像盖住），配件再压最上层；拍击火花来自动作层原画，前端不另绘。xigerika 为 459×401 画布；moning 为 58×58 画布（展示宽度 300、drop 7）。
- 两种格式共享同一状态机：眨眼只翻 `data-eyes`，拍击只翻 `data-hand`，渲染由 CSS 按 `html[data-skin-format]` 组合可见性；同画布让对齐与缩放由构造保证，不会切出接缝。
- 安全回退：format 1 缺 `head1` 或 `body1` 时整包退回静态 `image`；缺 `head2`/`body2`/`body3` 时对应状态保持常态层，不会出现破图或 undefined。切换角色时等全部图 decode 完成后一次性置换，旧定时器只翻状态属性，不会覆盖新角色；快速连点按 `armPending` 合并，不积压也不闪烁。
- manifest 记录画布与展示宽度（含贴板下移 `drop`）；format 0 另有三块区域的 rows/cols/changed_px 与六帧摘要，format 1 是 `layers` 文件名表与 `files` 摘要。运行时只读显示参数，图位由 `src/skins.ts` 装配。
- 新增角色不需要改拍击或眨眼代码：按[设计稿规范](./docs/design-draft-spec.md)交六张分层 PNG + manifest，即出现在「更多」窗口的角色页。契约定量见 [docs/skin-manifest.md](./docs/skin-manifest.md) 第 12 节。
- 校验器：`cd src-tauri && cargo test --test skin_manifest`，format 0 核对帧哈希、区域交集与“区域外 0 变化”；format 1 核对图层完整性与同画布、文件哈希与半动画防护。**当前 xigerika 包只剩 1 条 license TODO fail**（原画来源与再分发权限待确认），属已知待拍板项，不是校验器误报。

## 交互与界面

### 控制栏与「更多」窗口

- 控制栏显示累计总数与汉堡按钮，按钮无悬停变色；点汉堡开/关「更多」窗口，首次启动默认落在「角色」页，关掉后再打开继承上次所在页；托盘「设置…」「角色…」分别直达对应页。
- 「更多」窗口为 880×640 透明圆角整窗（Tauri 标签仍是 `settings`）：左侧 176px 侧栏分「角色 / 创作 / 设置」，顶栏可拖动。
- 角色页：当前角色预览（底部缺口圆盘背景，含已装备的侧面配件）；顶部有「角色 / 配件 / 管理」三个页签，前两栏各固定 5 列网格，点选立即切换并保存，配件点击装备、再点卸下，装备状态跨角色继承（0.3.0 起配件列表清空，页面显示「配件列表暂无」）；「管理」页签列出导入的角色包，可重命名、删除（删除在用角色会切回默认角色）或导入新角色。
- 创作页：顶部可选「创作引导」或「导入角色包」。创作引导按 8 步（准备 Aseprite / 准备画布 / 睁眼 head / 闭眼 head / 常态身体 / 左手拍击 / 右手拍击 / 导出并创建）配示例图与检查清单，完成后进入导入页；导入一个角色包（ZIP，可选择或拖入）即可生成新角色——包内是画师交付的六张固定命名图层 PNG（完整图、睁眼/闭眼主体、常态手臂、左/右手拍击），应用按文件名识别、校验同一画布后自动裁剪，角色仍会眨眼、会拍手；按包名预填角色名，创建后自动切换。包规范见 `docs/skin-manifest.md` 第 13 节。
- 游乐场页：内置西格丽卡与莫宁预览，可开关角色图层、调整 z 轴层级（0–99）与眨眼节奏（0.2–3.0 秒，可立即眨眼），并查看眼睛/身体状态与尝试点击计数；首次进入自动弹出 3 步新手引导，大标题旁「新手引导」可重看；窄窗下自动切换两列 / 图标栏布局。
- 设置页：语言（跟随系统 / 中文 / English，即时生效并持久化）、大小滑杆（60%–150%，默认 100%，拖动只预览、松手保存）、禁用拖动（阻止桌宠移动）、隐藏桌宠（左侧快捷键框：点入即清空待录并显示闪烁光标、按下组合键即记录并全局生效，未录入直接离开则保留原值，默认 F9；F1–F24 可单独使用，其余按键要求至少一个修饰键，× 一键清空；下方说明「通过快捷键切换显示或者隐藏桌宠」）、开机自动启动（默认开启，登录系统后自动运行）、在任务栏显示图标（仅 Windows）、桌宠透明度滑杆（0%–100%，默认 100%，0% 时完全透明，拖动只预览、松手保存）、查看日志（macOS 在 Finder 定位 `~/Library/Logs/com.franktappo.app/frank-tappo.log`，Windows 在资源管理器定位 `%LOCALAPPDATA%\com.franktappo.app\logs\frank-tappo.log`）、退出应用；页脚含作者邮箱、「开源组件声明」与「关于 Frank Tappo」弹窗。

### 拖动、缩放与边界

- 按住角色或控制栏拖动，位移超过 3 屏幕像素才开始拖动，原地单击不移动窗口；设置里开启「禁用拖动」后桌宠不再响应拖动。macOS 与 Windows 两条拖动路径见上文。
- 以默认实际尺寸为 100%；macOS 保持网页画布不变，通过原生容器整体缩放，避免每档重排。贴底时放大、缩小均固定底边；贴左/右/顶部时，放大固定所在边，缩小按当前窗口中心；角落按横纵轴组合，窗口始终完整可见。
- 拖动与缩放限制在显示器可用桌面内（避开菜单栏和 Dock/任务栏）：顶部、左右各留 24 逻辑像素，底部不留额外间距；启动默认在右下角。

### 计数与持久化

- 计数由 Rust 统一累计，前端只显示权威总数；隐藏桌宠仍计数，显示时重新同步。`counter.json` 仅保存总数，每 5 秒有变化才原子写入，正常托盘退出时保存最后状态；强制终止或断电可能丢失最近 5 秒。语言、角色、配件、大小、拖动开关、显隐与透明度同样持久化到应用配置目录。
- 浏览器预览计数仅在当前页面有效，不写入原生累计值。

### 输入支持

- 手柄使用原生 gilrs 监听，不依赖网页焦点：macOS 为 IOHID，Windows 选择 XInput 而非需要窗口焦点的 WGI。Windows 仅覆盖最多 4 个 XInput 兼容设备，不含任意 DirectInput 设备，后台/独占游戏及设备兼容性仍需真机验证。浏览器预览只响应键鼠，手柄需运行原生应用。
- 手柄按钮与模拟扳机只接受 ButtonPressed 事件，包括映射为按钮的扳机越过库内按下阈值；左右摇杆的四个方向在推离中心超过 50% 时计一次，回落到 35% 以内才算松开，持续推动或小幅抖动不重复计数，回中或反向再推才再次累计，松开只结束当前这一拍。连接后的前 500ms 用于初始状态稳定，期间已推住的摇杆不会补计；断开连接时清理该手柄尚未松开的摇杆状态。键盘长按忽略自动重复，鼠标同一按钮在释放前只计一次，释放后再次按下重新累计；不同按键和按钮独立计数，macOS 修饰键释放不另计一次。手柄监听阻塞等待事件，未启用震动反馈。

## 技术栈

| 层 | 选型 |
| --- | --- |
| 外壳 | Tauri 2（Rust） |
| 前端 | TypeScript + Vite（无框架） |
| 全局输入 | 自建 CGEventTap（macOS）/ Raw Input 隐藏接收窗（Windows）监听键鼠；gilrs 监听手柄（macOS IOHID / Windows XInput） |
| 显隐快捷键 | tauri-plugin-global-shortcut 原生全局热键（macOS Carbon RegisterEventHotKey / Windows RegisterHotKey），不需要额外系统权限 |
| 角色显示 | 皮肤包透明 PNG：整帧六帧（format 0）或分层图层（format 1），按 `#stage[data-hand][data-eyes]` 组合可见性、等比缩放 |
| 设置界面 | 独立 `settings.html`（880×640 透明 WebView，启动时预创建隐藏） |

## 开发

```bash
npm install
npm run tauri dev   # 启动桌面应用（Windows；macOS 见下方说明）
npm run dev         # 仅启动前端，在浏览器里预览拍击与「更多」窗口
npm run build       # 前端类型检查 + 打包
cd src-tauri && cargo test   # Rust 测试
```

macOS 开发注意事项：

- 全局键盘监听需要**「输入监控」**权限（系统设置 → 隐私与安全性 → 输入监控），并且权限会记在**启动应用的父进程**名下。用 `npm run tauri dev` 从终端启动时，勾选 `frank-tappo` 也不会生效。
- 请改用 `./scripts/dev-macos.sh`：它会启动 Vite、编译后用 `launchctl submit` 让系统直接拉起二进制（label `com.franktappo.dev`）。日志在 `/tmp/frank-err.log`。
- 授权后**必须重启一次应用**——macOS 15 会在进程内缓存授权判定。重新编译不再影响授权：脚本会用本机 Apple Development 证书对二进制签名，签名身份固定。
- 应用以 `Accessory` 模式运行（无 Dock 图标），通过菜单栏托盘图标操作。
- 发布包：`APPLE_SIGNING_IDENTITY="Apple Development: ……" npx tauri build`；不指定身份时 Tauri 只做 adhoc 签名。DMG 阶段偶发临时挂载卷占用导致 `hdiutil couldn't unmount`，卸载该构建卷后重跑即可。

## 目录结构

```
src/main.ts                拍击 / 眨眼 / 计数显示 / 拖动时序
src/skins.ts               皮肤包加载、切换与显示参数装配
src/settings.ts            「更多」窗口逻辑（角色页 / 管理页 / 创作页 / 设置页 / 弹窗）
src/create-guide.ts        创作页 8 步创作引导
src/playground.ts          游乐场标签页预览、图层 / 眨眼 / 新手引导
src/i18n.ts                中英文案字典与本地化应用
src/styles.css             桌宠与控制栏样式
index.html                 桌宠窗口
settings.html              「更多」窗口
src/assets/skins/<id>/     manifest.json + 素材（六帧整帧或分层图；当前 xigerika、moning）
src-tauri/src/input.rs     全局输入监听与计数持久化
src-tauri/src/windows_pet.rs  Windows 覆盖窗、区域裁剪与非激活实现
src-tauri/src/permissions.rs  macOS 权限检测
src-tauri/src/settings.rs  语言 / 角色 / 大小持久化与系统语言解析
src-tauri/src/lib.rs       窗口、托盘、命令注册、拖动命令
src-tauri/tests/skin_manifest.rs  皮肤包校验器
scripts/dev-macos.sh       macOS 开发启动（launchctl + 稳定签名）
docs/                      皮肤契约、设计稿规范、开发日志
PRD.md                     产品需求文档
```

## 已知限制

- macOS 安装包为 Apple Development 开发签名、未公证；Intel Mac 未构建验证。
- Windows 安装包未做分发签名（可能出现 SmartScreen 提示）；手柄支持已在 Windows XInput 手柄上实测按键与摇杆计数，其他设备兼容性仍需真机验收。
- Windows 全窗口计数依赖登录计划任务静默提权：首次启动需在一次 UAC 中授权创建该任务，之后每次启动自动以管理员权限静默接管；计划任务对当前用户可见、可随时删除。取消授权则本次以普通权限运行（管理员权限窗口里的点击不计），下次启动自动重试。升级或移动安装位置后需重启一次应用以重建任务。
- Windows 隐藏桌宠后，窗口仍出现在任务栏与 Alt+Tab 列表（缩略图为空白）：这是为保留任务栏图标而做的取舍。
- 皮肤包 license TODO：xigerika 包剩 1 条 license fail（原画来源与再分发权限待确认），等素材归位与 manifest 三条口径拍板。
- 应用内更新自 0.3.3 起提供；macOS 的 0.3.3 → 0.3.4 在线更新闭环已于 2026-12-09 真机验证通过（设置页检查 → 一键更新 → 自动重启为 0.3.4）。0.3.7 的 `latest.json` 已包含 `darwin-aarch64` 与 `windows-x86_64` 双平台条目并逐字节线上复核，0.3.3–0.3.6 用户双平台均可直接在设置页在线更新到 0.3.7。
- 空闲 CPU 优化仍在待办（M1 首要项）。

## 隐私约定（不可妥协）

- 键盘、鼠标和手柄统一只向界面传递 `input:activity`，载荷只有时间戳与十进制字符串总数；不传递键位分区、鼠标按钮、设备标识或模拟轴值，不建立输入历史。
- macOS 监听器不读取虚拟键码；按键字符、输入内容不读取、不落盘、不上传、不打印。
- 无账号、无远端服务即可使用。
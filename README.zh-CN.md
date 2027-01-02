# Quest 3 投屏（QuestMirror）

[![release](https://img.shields.io/github/v/release/yiayiz/QuestMirror?label=release)](https://github.com/yiayiz/QuestMirror/releases) [![license](https://img.shields.io/github/license/yiayiz/QuestMirror?label=license)](LICENSE) [![downloads](https://img.shields.io/github/downloads/yiayiz/QuestMirror/total?label=downloads)](https://github.com/yiayiz/QuestMirror/releases) ![platform](https://img.shields.io/badge/platform-Windows%20x64-blue) ![language](https://img.shields.io/badge/language-Rust%2070.1%25%20%7C%20C%23%2028.8%25-blue) [![code size](https://img.shields.io/github/languages/code-size/yiayiz/QuestMirror?label=code%20size)](https://github.com/yiayiz/QuestMirror) [![last commit](https://img.shields.io/github/last-commit/yiayiz/QuestMirror?label=last%20commit)](https://github.com/yiayiz/QuestMirror/commits/main)

**中文** | [English](README.md)

把 **Meta Quest 3 / Quest 3S** 的画面通过 WiFi 投到 Windows 电脑上的轻量小工具。

- Quest 端**不需要安装任何投屏 App**，只需要打开开发者模式和无线调试（或装一个开源小工具 Oculus Wireless ADB 一键开启）。
- Windows 端打开软件后自动查找头显、自动连接、自动出画面；头显关机/重启后自动重连。
- 画面默认裁剪成**单眼 16:9**，自动适配 Quest 3 / Quest 3S 的屏幕和镜头角度。
- 纯观看、无声音、无账号、无云端，局域网直连，绿色免安装。

仓库里保留了两个实现，功能完全一致，按喜好下载任意一个即可：

| 版本 | 技术栈 | 界面 | 绿色版大小 | 下载 |
| --- | --- | --- | --- | --- |
| **Rust 版 v1.1.1**（推荐） | Rust + Windows.UI.Composition + Direct2D | 玻璃岛屿风格：悬浮玻璃顶栏、胶囊按钮、弹簧动画、深浅主题跟随系统 | 11.4 MB（exe 约 650 KB） | [QuestMirror-v1.1.1-win-x64.zip](https://github.com/yiayiz/QuestMirror/releases/download/v1.1.1/QuestMirror-v1.1.1-win-x64.zip) |
| **C# 版 v1.1.1** | C# .NET 8 WinForms | 经典浅色圆角卡片界面 | 72 MB（便携目录版，自带 .NET 运行时） | [QuestMirror-csharp-v1.1.1-win-x64.zip](https://github.com/yiayiz/QuestMirror/releases/download/v1.1.1/QuestMirror-csharp-v1.1.1-win-x64.zip) |

两个版本共用同一个配置目录 `%APPDATA%\QuestMirror`，设置和日志互通，可以随时换用。

## 两个版本的区别

| | Rust 版 v1.1.1 | C# 版 v1.1.1 |
| --- | --- | --- |
| 源码位置 | [`rust/`](rust/) | 仓库根目录（`*.cs`） |
| 投屏功能 | 自动发现 / 自动重连 / 配对 / USB 开启 / 裁剪 / 全屏 / 自启 | 同左 |
| 界面 | 玻璃岛屿、胶囊、弹簧动画、深浅主题、实时背景模糊 | 浅色圆角卡片 |
| 窗口 | 无边框，按住任意空白处或画面即可拖动；全屏不置顶 | 系统标题栏 |
| 体积 | exe 约 650 KB，压缩包 11.4 MB | 自包含便携目录，压缩包 72 MB |
| 运行时依赖 | 无（Windows 10/11 自带组件） | 无（已打包 .NET 运行时） |
| 内存占用 | 私有内存约 55 MB | 约 100 MB 级 |

## 界面

Rust 版（v1.1.1）：

![Rust 版主界面](rust/docs/images/ui.png)

![Rust 版深色主题](rust/docs/images/ui-dark.png)

![Rust 版设置](rust/docs/images/settings.png)

C# 版（v1.1.1）：

![C# 版主界面](docs/images/ui.png)

![C# 版设置](docs/images/settings.png)

## 功能（两版一致）

- 自动发现：已连接设备 → mDNS 无线调试服务 → 上次连接的 IP → 局域网 5555 端口扫描
- 自动连接 / 断线自动重连 / 头显关机不卡死
- 单眼 16:9（推荐）、单眼 1:1、双眼三种画面模式
- 画质三档：流畅 8 Mbps / 均衡 16 Mbps / 高清 30 Mbps；帧率 30 / 60 FPS
- 全屏观看（F11 / Esc）
- 开机自动启动
- 内置 `adb.exe` + `scrcpy 5.2`，不需要另外安装

## 下载（绿色版）

前往 [Releases](../../releases) 选择版本下载：

1. 解压到任意文件夹（例如 `D:\QuestMirror`）。
2. 双击 `QuestMirror.exe` 即可运行，无需安装，也无需安装任何运行时。
3. 需要 Windows 10 / 11 x64。

> 首次运行如果 Windows 防火墙弹窗，请允许 `adb.exe` 访问专用网络（mDNS 自动发现需要）。

## 第一次使用

### 方式一：Oculus Wireless ADB（推荐，重启后也能一键开启）

Quest 重启后系统会自动关闭无线调试。可以装一个开源小工具 [Oculus Wireless ADB](https://github.com/thedroidgeek/oculus-wireless-adb)（MIT 协议）来一键开启：

```bash
adb install oculus-wireless-adb.apk
adb shell pm grant tdg.oculuswirelessadb android.permission.WRITE_SECURE_SETTINGS
```

之后每次重启：

1. 戴上头显，在应用库（可能在“未知来源”）里打开 **Oculus Wireless ADB**。
2. 打开开关 **Enable wireless ADB**。
3. 电脑上的 **Quest 3 投屏** 会自动通过 mDNS 发现并连接（电脑的 ADB 密钥已授权过，不需要配对码）。

### 方式二：无线调试 + 配对码（不需要数据线）

1. 手机上打开 **Meta Horizon** App → 设备 → 头显设置 → 开发者模式 → 打开（需要免费的 Meta 开发者账号）。
2. 戴上头显：设置 → 系统 → 开发者选项 → 调试 → **无线调试**。
3. 打开“使用无线调试”，点“使用配对码配对设备”，头显会显示 6 位配对码。
4. 在电脑软件里填配对码，点“配对并连接”（地址一般会自动发现，没发现就填头显上显示的 `IP:端口`）。

### 方式三：USB 线一次性开启（更省事）

1. 用 USB-C 数据线把 Quest 3 连到电脑。
2. 头显里弹出“允许 USB 调试”，点“允许”。
3. 软件会自动检测到 USB 设备，开启无线调试并通过 WiFi 连接。
4. 连接成功后拔掉数据线即可。

## 设置

| 选项 | 说明 |
| --- | --- |
| 画质 | 流畅 8 Mbps / 均衡 16 Mbps / 高清 30 Mbps |
| 画面 | 单眼 16:9（推荐）/ 单眼 1:1 / 双眼 |
| 帧率 | 30 / 60 FPS |
| 开机自动启动 | 登录 Windows 后自动打开软件并连接 |

## 常见问题

- **找不到头显**：确认头显和电脑在同一个 WiFi（最好都连 5GHz），头显处于唤醒状态，并且“无线调试”已打开（或 Oculus Wireless ADB 的开关已打开）。
- **画面黑屏，但头显里正常**：这是 Horizon OS 74+ 上 scrcpy 的已知问题（[scrcpy#5913](https://github.com/Genymobile/scrcpy/issues/5913)）。软件连接时会自动执行 `setprop debug.oculus.guardian_pause 0` 缓解；如果仍然黑屏，**退出 Quest 浏览器**（浏览器会导致 scrcpy 黑屏），或按 Meta 键回到主界面/重新打开游戏，再点“重新扫描”。
- **只有某个视频 App 黑屏（头显里能看）**：这是 DRM 版权保护视频（如云视听小电视/部分 B 站、爱奇艺内容），Android 会禁止截屏，scrcpy 无法投屏这类画面。退出该视频 App 或换非 DRM 内容即可恢复；可执行 `adb shell "dumpsys SurfaceFlinger | grep -c 'secure=true'"` 确认，结果大于 0 就是 DRM 保护。
- **头显摘下来后电脑黑屏**：Quest 检测到未佩戴会自动黑屏，戴上头显即可恢复。
- **配对失败**：确认配对码是头显当前显示的 6 位数字，且头显停留在“使用配对码配对设备”页面。配对码过期就关掉页面重新打开。
- **画面卡顿/闪烁**：把画质调成“流畅”，或把帧率调成 30。
- **画面是左右两个眼睛**：在设置里把“画面”改成“单眼 16:9”或“单眼 1:1”。
- **画面拉伸**：检查头显显示尺寸是否被其他工具改过：`adb shell wm size` 应显示 `Physical size: 4128x2208` 且没有 `Override size`；如果有，执行 `adb shell wm size reset`。
- **日志**：`%APPDATA%\QuestMirror\logs\app.log`。

## 工作原理

```
Quest 3（无线调试 / ADB）
   │  MediaProjection 采集 + MediaCodec 硬件编码 H.264
   ▼
scrcpy-server（运行在头显上，通过 adb 通道传回）
   │  WiFi / TCP
   ▼
Windows：scrcpy.exe 解码 → 嵌入到本软件窗口显示
```

- 软件自带 `adb.exe`、`scrcpy.exe`、`scrcpy-server`（scrcpy 5.2），不需要另外安装。
- 自动发现顺序：已连接的设备 → mDNS 无线调试服务 → 上次连接的 IP → 局域网 5555 端口扫描。
- 画面裁剪参数来自 Quest 3 / Quest 3S 的实测屏幕几何（单眼 16:9 右眼：`1792:1008:2200:600`，旋转 `-22°`）。

## 从源码构建

### Rust 版（`rust/` 目录）

需要 Rust 工具链（rustup，stable，`x86_64-pc-windows-gnu` 或 `x86_64-pc-windows-msvc` 均可）：

```powershell
cd rust
cargo build --release
# 生成绿色版压缩包（exe + scrcpy 运行时）
pwsh -File build.ps1 -Version 1.1.1
```

输出：`rust\dist\QuestMirror-v1.1.1-win-x64.zip`。详见 [rust/README.zh-CN.md](rust/README.zh-CN.md)。

### C# 版（仓库根目录）

需要 .NET 8 SDK（Windows）：

```powershell
# 开发构建
dotnet build -c Release

# 生成绿色版压缩包（自包含便携目录 + scrcpy 运行时）
pwsh -File build.ps1 -Version 1.1.1
```

输出：`dist\QuestMirror-csharp-v1.1.1-win-x64.zip`。

## 目录结构

```
QuestMirror/
├─ README.md             英文版总览（English）
├─ README.zh-CN.md       本文件（中文总览）
├─ LICENSE               MIT
├─ QuestMirror.csproj    C# 版项目文件
├─ Program.cs            入口 / 单实例
├─ MainForm.cs           主界面与连接流程
├─ SettingsForm.cs       设置窗口
├─ Discovery.cs          自动发现 / 配对 / 局域网扫描
├─ Adb.cs                adb 命令封装与输出解析
├─ ScrcpyLauncher.cs     启动 scrcpy、裁剪参数、窗口嵌入
├─ Config.cs             配置与开机自启
├─ Native.cs             Win32 P/Invoke
├─ Ui.cs                 界面配色与控件
├─ SelfTest.cs           --selftest 解析自测
├─ build.ps1             C# 版打包脚本
├─ docs/images/          C# 版界面截图
├─ runtime/scrcpy/       C# 版随软件分发的 adb + scrcpy 5.2
└─ rust/                 Rust 版（v1.1.1）
   ├─ Cargo.toml
   ├─ src/               源码（app / window / gfx / glass / painter / adb / discovery / scrcpy …）
   ├─ build.ps1          Rust 版打包脚本
   ├─ docs/images/       Rust 版界面截图
   └─ runtime/scrcpy/    Rust 版随软件分发的 adb + scrcpy 5.2
```

## 版本历史

每个版本的安装包都在 [Releases](../../releases) 页面，下面按版本顺序（从旧到新）列出：

| 版本 | 主要更新 | 下载 |
| --- | --- | --- |
| [v1.0.0（C# 版）](https://github.com/yiayiz/QuestMirror/releases/tag/v1.0.0) | 首个版本：C# WinForms 界面，自动发现 / 自动重连 / 配对 / USB 开启 / 单眼 16:9 裁剪 / 全屏 / 开机自启 | [QuestMirror-v1.0.0-win-x64.zip](https://github.com/yiayiz/QuestMirror/releases/download/v1.0.0/QuestMirror-v1.0.0-win-x64.zip) |
| [v1.1.0（Rust 版）](https://github.com/yiayiz/QuestMirror/releases/tag/v1.1.0) | Rust 重写版：玻璃岛屿界面、弹簧动画、深浅主题；无边框窗口按住任意空白处或画面即可拖动；全屏不置顶；界面与 `--version` 显示版本号；修复视频视图下设置面板被视频窗口遮挡 | [QuestMirror-v1.1.0-win-x64.zip](https://github.com/yiayiz/QuestMirror/releases/download/v1.1.0/QuestMirror-v1.1.0-win-x64.zip) |
| [v1.1.1（Rust + C#）](https://github.com/yiayiz/QuestMirror/releases/tag/v1.1.1)（最新） | 修复退出与旧任务干扰；校验 scrcpy 窗口归属，避免嵌入旧窗口或错误窗口；Rust 优先使用硬件渲染，保留 WARP 回退；改进发现流程取消和 WiFi 地址解析 | [Rust ZIP](https://github.com/yiayiz/QuestMirror/releases/download/v1.1.1/QuestMirror-v1.1.1-win-x64.zip) · [C# ZIP](https://github.com/yiayiz/QuestMirror/releases/download/v1.1.1/QuestMirror-csharp-v1.1.1-win-x64.zip) |

## 致谢

- [scrcpy](https://github.com/Genymobile/scrcpy)（Apache-2.0）：投屏核心
- [Android platform-tools](https://developer.android.com/tools/releases/platform-tools)：adb
- [Oculus Wireless ADB](https://github.com/thedroidgeek/oculus-wireless-adb)（MIT）：头显端一键开启无线调试
- C# 版界面风格参考 [quest-cast](https://github.com/bilili-syy/quest-cast)
- Rust 版界面风格参考 [Smooth](https://github.com/fursonek/smooth)（GPL-3.0，仅借鉴视觉与交互风格，未复制其代码）

## 免责声明

本项目与 Meta 无关，仅用于投屏自己的设备。受 DRM / `FLAG_SECURE` 保护的内容无法被截屏，这是 Android 系统机制。

## 许可证

[MIT](LICENSE)

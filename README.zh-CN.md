<h1 align="center">
  <img src="assets/banner.png" alt="VILauncher 2.0：安装、更新和游玩社区游戏项目。背景为 Rockstar Games 的 GTA VI 美术图。" width="960">
</h1>

<p align="center">
  <a href="README.md" lang="en" hreflang="en">English</a> ·
  <a href="README.zh-TW.md" lang="zh-Hant" hreflang="zh-Hant">繁體中文</a> ·
  <b lang="zh-Hans">简体中文</b>
</p>

<p align="center">
  <a href="LICENSE"><img alt="许可证：GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-ff4fa8"></a>
  <a href="https://github.com/dazacode/vilauncher/actions/workflows/build.yml"><img alt="构建状态" src="https://github.com/dazacode/vilauncher/actions/workflows/build.yml/badge.svg"></a>
  <a href="https://github.com/dazacode/vilauncher/releases/latest"><img alt="最新版本" src="https://img.shields.io/github/v/release/dazacode/vilauncher?color=ff4fa8&cacheSeconds=300"></a>
</p>

> 这是英文版 [README.md](README.md) 的翻译。如果内容有出入或尚未更新，以英文版为准。标有（英文）的链接只有英文版。

**VILauncher 是免费、开源的 GTA VI（GTA 6）联机、模组与社区构建版本启动器**，支持 Windows、macOS 和 Linux。在一份列表里找到各个联机项目的服务器，选择你玩的构建版本，点击**加入**：VILauncher 会从该项目团队的发布版获取正确的客户端，并直接把游戏开到服务器上。通过 Keystone 模组加载器为每个构建版本开启模组，并逐个开关每个模组。它也会列出 [actiVIty](https://activity.wtf) 上的社区构建版本，用 Git 和 Cargo 下载并构建，再用**你自己的游戏文件**启动。

![VILauncher 项目库：项目列表，以及显示在 GTA VI 美术图上的所选构建版本和它的“开始游戏”按钮](assets/screenshots/library.png)

> **不含任何游戏**。VILauncher 不附带也不下载任何游戏文件，并且与 Rockstar Games、Take-Two Interactive 或任何其他发行商无关。请参阅 [LEGAL.md](LEGAL.md)（英文）。

## GTA VI 联机

**多人游戏**页面把社区的 GTA VI 联机与合作项目集中在一处，不必为每个项目各装一个启动器、各看一份 Discord 教程、各管一个模组文件夹。

![多人游戏页面：FasterMP、VI-MP、AmericasM 等项目的服务器在同一个列表里，带玩家人数和“加入”按钮](assets/screenshots/multiplayer-servers.png)

- **一个服务器浏览器。** 实时读取 VI-MP、FasterMP、AmericasM、GotTwoApples 和 LeonidaMP 的公开服务器列表，合并成一个：可搜索，显示玩家人数、官方和加锁的服务器；你的构建版本无法加入的服务器会折叠起来。
- **用你玩的构建版本加入。** 选择构建版本后点击“加入”。VILauncher 会检查网络连接、构建版本、客户端及其版本，以及构建版本模组文件夹里的冲突，补装缺少的部分，然后把游戏直接开到服务器上（VI-MP、AmericasM）、打开游戏等你加入（FasterMP），或打开该项目自己的启动器（其他项目）。
- **出问题时会说明原因。** 游戏关闭后，启动器会读取客户端的日志，告诉你为什么没进去（版本不符、服务器已满、被封禁、密码、账号、超时、崩溃）以及该怎么做。
- **搭建你自己的服务器。** VI-MP、FasterMP 和 AmericasM 的服务器，附端口、防火墙检查和服务器日志。默认私有：不出现在公开列表上，也不会打开路由器端口。
- **默认保护隐私。** 你可以自选加入时的名称，或每次使用新的随机名称；绝不使用你的电脑名称或 Windows 用户名。在各客户端允许的范围内，通过它自己的设置关闭 Discord 和 Steam 状态、日志上传和崩溃报告，无法关闭的项目会列出来。“主播模式”会隐藏服务器地址、你的网络地址和你的文件夹。
- **项目：** 可安装并加入 VI-MP、FasterMP、AmericasM、GotTwoApples、ReVIved-MP、Sawgrass、Menyoo DX12 Online 和 4PlayersCoop；LeonidaMP、Kerosene multiplayer 和 altify-mp 则列出并链接到它们自己的页面。

VILauncher 不托管任何内容。每个客户端和服务器都在你点击按钮时，从该团队自己的 GitHub 发布版下载，并用他们公布的校验和核对；每台服务器都由各自的团队运营。联机游玩会让服务器看到你的网络地址；是否联机由你决定。工作原理：[docs/MULTIPLAYER.md](docs/MULTIPLAYER.md)（英文）。

![多人游戏页面的“项目”：你搭建的服务器，以及可配合你的构建版本使用的联机与合作项目](assets/screenshots/multiplayer-projects.png)

## GTA VI 模组

**模组**页面通过 GTA VI 的开源模组加载器 [Keystone](https://github.com/dazacode/keystone)（MIT 或 Apache-2.0）加载模组。每个模组都是游戏文件夹 `mods` 里的一个文件夹，包含 `mod.json`，制作或分享模组都不需要安装程序。

![模组页面：已安装的 Keystone、每个构建版本的模组开关，以及游戏文件夹里每个模组的版本、状态和日志](assets/screenshots/mods.png)

- **一键安装 Keystone。** VILauncher 从 Keystone 的 GitHub 发布版下载，并核对 SHA-256 校验和。如果 PATH 里已经有 `keystone.exe`，就直接使用。
- **每个构建版本一个开关。** 模组加载到 larp 及其分支，例如 VODKA。你为哪个构建版本开启模组，“开始游戏”就为它加载；其他版本照常不带模组运行。
- **所有模组一目了然。** 名称、版本和状态（开启、关闭、因崩溃被搁置、无法加载），附开关、为被搁置的模组提供“修复”、各自的日志，以及 Keystone 自己的检查。“打开模组文件夹”直接带你到文件夹。
- **告诉你是哪个模组崩溃了。** 游戏关闭时，日志会列出 Keystone 因崩溃搁置的模组，以及被跳过的模组和原因。
- **ReShade（可选）。** 适用于 larp 构建版本：从 reshade.me 获取 ReShade、从作者的仓库获取效果包，以及预设，全部只在你需要时才下载。

模组由各自的作者制作和维护；VILauncher 不托管任何模组。Keystone 仅支持 Windows。如何编写模组：[Keystone 的 README](https://github.com/dazacode/keystone)（英文）。

## 由来

VILauncher 分叉自 Zettrox 的 [Mandyhub](https://github.com/TheGameOnAddict/mandyhub-sinkfinger)，由 VIPortLive 团队重新设计并扩展。它的功能已经远远超过 Mandyhub：

- 项目库不限于 VIctory 构建版本。任何有 Git URL 的 Rust 项目、任何预构建的 ZIP，以及任何已经在你电脑上的构建版本，都能用同样的方式添加和管理。
- 它会检查项目自己的说明和报告中的已知问题，并能修复和验证其中的许多问题（请参阅[功能](#功能)）。
- 它提供更新的一级还原、磁盘空间管理、可以打开 GitHub issue 的“反馈问题”按钮，以及面向开发者的可选 AI 代理接口。

首次启动时会沿用 Mandyhub 的设置和已安装的项目，不必白白重新构建。

## 你可以和不可以做什么

**你可以分叉它，我们也希望你这样做**。代码采用 GPL-3.0-or-later 许可证。你可以使用、研究、修改和再分发它，包括作为你自己启动器的基础，或者回馈贡献。许可证要求你分发的任何副本或修改版本：

- 保持 GPL-3.0-or-later 许可证，并附带源代码；
- 保留版权和许可证声明，并注明 Mandyhub 和 VILauncher 的作者；
- 清楚标明你改了什么。

**你不能把它变成闭源**。你分发的修改版本必须以相同的许可证发布。这是 GPL 定下的规则，不是我们的请求。

**这些项目不是我们的**。VILauncher 管理的是其他人制作的项目。它不审查、不认证，也不担保它们的代码。运行前请先看一看。

**Rockstar 和 GTA**。VILauncher 显示的社区项目，适用于一款你必须已经拥有其文件的游戏。它从不包含、下载或分发游戏文件。Rockstar Games 和 Take-Two Interactive 与本项目无关，也从未为其背书。他们的名称和商标归他们所有。

## 2.0 新功能

完整说明请见 [CHANGELOG.md](CHANGELOG.md#200)（英文）和 [Releases](https://github.com/dazacode/vilauncher/releases/latest)。

- **全新设计**：所选构建版本显示在官方 GTA VI 美术图上；项目库可折叠为图标，“Mods”有自己的页面，“设置 → 外观”可选背景，并自定义最多三套外观，用代码分享。
- **社区性能数据**：数字是从构建版本自己的输出在玩家电脑上测得的，不是手动填写。“Players with a card like yours”（概览）显示同级显卡玩家在该项目上的中位帧率、1 % 低帧、每小时崩溃次数和内存。数据来自 [dazacode/vilauncher-bench](https://github.com/dazacode/vilauncher-bench)，设计见 [docs/COMMUNITY-BENCHMARK.md](docs/COMMUNITY-BENCHMARK.md)（英文）。
- **游戏会话报告**：每次“开始游戏”在“活动”标签页都有自己的报告，更新后可与上一个构建版本并排比较。数据不会离开你的电脑。
- **分享此会话**：打开一个公开的 GitHub issue，先完整显示内容；启动器只会填好表单，由你点击 Submit。
- **信任提示**：首次安装项目前，说明代码来源，以及没有人替它审查。
- **Changes 标签页和 What's new?**、**存档保护**（默认关闭）、**HTTP 代理**、**收藏、关注和批量操作**、**PS4 和 PS5 手柄**作为 Xbox 手柄使用（Windows，默认关闭）。
- **九种语言**：新增 Polski、Magyar 和 Português (Brasil)。

## 下载

从 [Releases](https://github.com/dazacode/vilauncher/releases/latest) 获取：

- **Windows**：`VILauncher.exe`（便携版）或安装程序。
- **macOS**：`.dmg`（通用版：Apple 芯片和 Intel）。把 VILauncher 拖到“应用程序”。Gatekeeper 和如何检查下载文件：[docs/MACOS.md](docs/MACOS.md)（英文）。
- **Linux**：AppImage、`.deb` 或 `.rpm`（Fedora）。
- **包管理器**：Scoop（Windows）、Homebrew（macOS），见 [docs/PACKAGES.md](docs/PACKAGES.md)。

在 Windows 和 macOS 上，启动器会在启动时检查自身更新，验证下载文件的 SHA-256 摘要后替换自身（Windows 上是便携版 exe，macOS 上是整个 app）。在 Linux 上，请从 Releases 更新。

列表中的预构建版本是 Windows 程序。在 macOS 和 Linux 上可以安装，但运行时需要兼容层；Rust 项目则会原生构建和运行。

### 杀毒软件误报

已签名的版本可以用 `Get-AuthenticodeSignature` 验证（签名者：VIPortLive team），版本页面上也有 SHA-256 摘要；版本尚未签名时，请改为比对 SHA-256。Trapmine 等机器学习引擎偶尔仍会把新的构建版本标记为威胁。原因和报告方式：[docs/FALSE-POSITIVES.md](docs/FALSE-POSITIVES.md)（英文）。

### Linux

启动器可以在 Linux 上原生运行。请使用同一个版本页面上的 **AppImage**（`VILauncher_<version>_amd64.AppImage`）或 **.deb**：

```sh
chmod +x VILauncher_*_amd64.AppImage
./VILauncher_*_amd64.AppImage
```

- `VILauncher.exe` 是 Windows 版。在 Proton 下运行需要 Microsoft 的 WebView2 运行时，而 Proton 不提供。请用 Protontricks（`protontricks <appid> webview2`）或 Winetricks（`WINEPREFIX=<prefix> winetricks webview2`）把它安装到你运行时使用的 Proton prefix 中。建议改用 AppImage 或 .deb。
- 启动器在启动时会关闭 WebKit 的 DMA-BUF 渲染器。如果窗口一直是白色，可以用 `WEBKIT_DISABLE_DMABUF_RENDERER=0` 启动，试试另一种设置。
- 游戏是 Windows 程序。启动器可以在 Linux 上构建并启动它们，但某个游戏能否运行，取决于游戏本身和 Proton。

## 功能

- **联机。** 一个涵盖各 GTA VI 联机项目的服务器浏览器、用你玩的构建版本“加入”、搭建自己的服务器，并默认保护隐私。请参阅 [GTA VI 联机](#gta-vi-联机)。
- **模组。** 通过 Keystone 模组加载器加载模组，可按构建版本和逐个模组开关，附崩溃检测、日志和可选的 ReShade。请参阅 [GTA VI 模组](#gta-vi-模组)。
- **项目库**：来自 actiVIty 的项目、你自己的 Git 仓库，以及预构建的 ZIP。每个项目都会显示报告的帧率、制作时针对的显卡，以及是否已验证。VIPortLive 已下架的项目默认隐藏；你可以选择显示，此时它会打开 VIPortLive 上的页面。
- **适配警告**：启动器会读取你的显卡、内存和处理器，并与每个构建版本作者报告的数据比较。不匹配的构建版本会显示警告；这是作者实际看到的用量，不是最低要求。你可以在“高级：按电脑配置”中自行设置内存和显存。没有“推荐”列表：这些项目还太新，无法根据报告排名。
- **筛选和排序**：按名称、帧率、星标数或最近的提交排序；按等级和显卡筛选。
- **工具配置**：查找 Git、Rust 以及 Rust 链接时需要的构建工具，并安装缺少的工具：Windows 上用 winget（C++ 构建工具），macOS 上用 Apple 的安装程序和 rustup（Xcode Command Line Tools）。系统会先征求你的许可。
- **安装、更新、开始游戏**：只下载并构建一次，之后就会保留。更新时，未提交的更改会保存为补丁文件，上一个构建版本会保留以便一步还原，并且会先显示警告。
- **修复已知问题**：在开始游戏前，以及在“活动”标签页中，启动器会检查项目自己的说明和构建中的已知问题，并修复能修复的部分。Agility SDK 文件取自 Microsoft 的 NuGet 包，并用固定的 SHA-256 哈希值核对；会查找缺少的文件、安装工具、清除缓存，并在内存不足或设备丢失导致崩溃后调低图形设置。每个结果都会再读回确认。
- **反馈问题**：任务失败后，点一下即可打开已填好日志的 GitHub issue。名称和文件夹会先被移除。在你于 GitHub 上按下 Submit 之前，不会发送任何内容。
- **存储**：“设置”会显示每个项目占用的磁盘空间（源代码、构建版本、上一个构建版本、着色器缓存、存档）。你可以清除上一个构建版本和着色器缓存。存档永远不会从这里清除。
- **存档**：继续某个存档、重新开始、从另一个构建版本复制，或者从命名的检查点开始。导入或导出存档 ZIP。
- **启动预设和图形**：每个项目可以有命名的参数和环境变量预设，以及单独的图形设置。
- **预编译着色器**：在支持的项目第一次启动前构建着色器缓存。
- **活动日志**：完整的 Git 和 Cargo 输出，可以复制和导出。每个任务的日志也会保存在磁盘上。
- **AI 代理访问（默认关闭）**：让 AI 代理读取日志，并在你确认后应用补丁并运行项目的构建。请参阅[代理工具](#代理工具agent-tools)。
- **截图模式**：隐藏名称、路径、笔记和日志，方便分享截图。
- **语言**：English、繁體中文、简体中文、Français、Magyar、Español、Русский、Português (Brasil)、Polski 和 Türkçe。默认跟随系统语言，也可以在“设置 → 外观 → 语言”中选择。项目名称、说明和构建日志保持原文。要添加或改进语言，请参阅 [docs/I18N.md](docs/I18N.md)（英文）。

## 截图

多人游戏和模组页面的截图在[上方](#gta-vi-联机)。

| | |
| --- | --- |
| ![多人游戏的检查：网络、GitHub 下载、服务器列表、构建版本可运行的客户端，以及搭建服务器的网络检查](assets/screenshots/multiplayer-checks.png) | ![跟踪正在运行的程序：正在运行的程序列表，已选好看起来像这个项目的程序](assets/screenshots/track.png) |
| 加入前的“检查”（多人游戏） | 跟踪正在运行的程序 |
| ![概览页：每日游玩时间图表，以及你的电脑和同级显卡玩家的成绩](assets/screenshots/community.png) | ![活动页：这个版本与上一个版本的对比、一份会话报告，以及“移除”](assets/screenshots/session-report.png) |
| 游玩时间记录与同级显卡玩家的成绩（概览） | 游戏会话报告与“移除”（活动） |
| ![变更页：已安装的提交、可用更新、上一个版本，以及可安装的版本列表](assets/screenshots/changes.png) | ![larp 构建版本的图形页：游戏设置、默认图形和启动方式](assets/screenshots/game-settings.png) |
| 安装任意版本（变更） | larp 的游戏设置与启动方式（图形） |
| ![添加构建版本 › 此电脑上：在下载文件夹找到的构建版本，已对应到各自的项目](assets/screenshots/found-on-pc.png) | ![选择存档：继续、重新开始或之前的存档，各自附文件夹位置，以及导入](assets/screenshots/saves.png) |
| 添加构建版本 › 此电脑上 | 选择存档与导入 |

截图中的界面是英文，使用浏览器模拟后端的示例数据，不是真实的电脑或账号。项目库页面上的 GTA VI 主视觉和标志归 Rockstar Games 所有，仅用于识别游戏；请参阅 [assets/gta6-src](assets/gta6-src/README.md)（英文）。

## 系统要求

- Windows 10 或 11，64 位，需要 WebView2（Windows 自带；如果缺少，安装程序会自动下载）
- 或 macOS 13 及以上版本，Apple 芯片或 Intel
- 或带有 WebKitGTK 4.1 的 64 位 Linux 桌面
- 项目需要的任何游戏，你自己的副本
- 构建 Rust 项目需要 Git、Rust 和构建工具：Windows 上是 C++ 构建工具，macOS 上是 Xcode Command Line Tools，Linux 上是 C 编译器（VILauncher 可以在 Windows 和 macOS 上安装它们）

## 数据存放位置

| 路径 | 内容 |
| --- | --- |
| `%LOCALAPPDATA%\VILauncher`（Windows）、`~/Library/Application Support/VILauncher`（macOS）、`~/.local/share/VILauncher`（Linux） | 仓库、构建版本、着色器缓存、存档和配置文件（`data`）、上一个构建版本、补丁、日志。安装文件夹可以在“设置”中更改。 |
| `%APPDATA%\VILauncher\settings.json`（Windows）；macOS 和 Linux 上是上述文件夹中的 `settings.json` | 设置 |

存档位于 `data`，更新、还原或清除缓存都永远不会动到它们。

## 从源代码构建

需要 Node.js 22、pnpm 10 和 Rust stable。开发期间，界面也能在普通浏览器中配合模拟后端运行。

```sh
pnpm install
pnpm tauri dev     # 以热重载运行
pnpm tauri build   # 发布版构建
```

输出：

- Windows：`src-tauri\target\release\VILauncher.exe` 和 `src-tauri\target\release\bundle\nsis\VILauncher_<version>_x64-setup.exe`
- macOS：`src-tauri/target/release/bundle/macos/VILauncher.app` 和 `bundle/dmg/`（一个 app 同时支持两种处理器：请参阅 [docs/MACOS.md](docs/MACOS.md#building-on-a-mac)（英文））
- Linux：`src-tauri/target/release/bundle/appimage/` 和 `bundle/deb/`

### 像 CI 一样检查构建

```sh
pnpm ci:check                                  # 安装、类型检查、翻译、vite 构建、cargo test
node scripts/ci.mjs --only typecheck,test      # 只运行部分步骤
node scripts/ci.mjs --tauri --keep-going       # 同时构建安装程序，并运行每个步骤
node scripts/ci.mjs --json                     # 同时写入 .ci/last-run.json
```

每个步骤都会打印 PASS 或 FAIL 和耗时；失败的步骤会显示其输出的最后 40 行。只有每个运行过的步骤都通过，退出码才会是 0。CI 会在每次推送和拉取请求时运行相同的检查；`v*` 标签会发布新版本。

## 代理工具（Agent tools）

`scripts/vilauncher-agent.mjs`（用 `pnpm agent <command>` 运行）让 AI 代理查看启动器的项目和构建版本、读取日志、运行启动器自己的“修复并验证”，并把代理的修复做成补丁，让你先审查。只读命令随时可用。任何会更改文件的操作，都需要在启动器中打开 **AI 代理访问** 设置，并在命令中加上 `--yes`。运行 `pnpm agent help` 可以查看命令列表和安全规则。

可选：REA MCP 服务器（`npx rea-agents@6.10.1 mcp`，MIT 许可证，来自 [morluto/rea](https://github.com/morluto/rea)）为代理提供逆向工程工具。它的原生分析需要你自己安装 Hopper、Ghidra、IDA 或 Kuna。请只用它分析你有权分析的构建版本。VILauncher 不附带 REA。

## 开发者模式与代理

设置 › 开发者 中可以开启开发者模式（开启前会显示警告）：保留每次任务的日志、详细构建与诊断构建、在控制台运行（按“开始游戏”的方式启动一次构建，保存完整输出和可在终端重新运行的脚本）、各系统的运行环境检查、开发者工具，以及代理工具包：代理工具、供 Claude Code、Codex、Cursor 和 Gemini CLI 使用的 MCP 服务器，和一个 Claude Code 技能。启动器也有命令行：`VILauncher cli <命令>`。完整指南（面向开发者和 AI 代理）见 [docs/DEVELOPER.md](docs/DEVELOPER.md)。

## 参与贡献

欢迎贡献。提交拉取请求前，请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md)（英文）。简单来说：大的改动请先开 issue，运行 `pnpm ci:check`，并让改动保持专注。

**项目**本身的问题（它的游戏、代码、结果）请找该项目的作者。**列表**的问题请找 VIPortLive。**VILauncher 本身**的问题请在这里报告。

## 项目结构

| 路径 | 内容 |
| --- | --- |
| `src/` | React 界面（TypeScript、Tailwind CSS） |
| `src/dev/mock.ts` | 浏览器用的模拟后端 |
| `src-tauri/` | Rust 启动器（Tauri 2）：项目列表、Git 和 Cargo 任务、存档、预设、更新、诊断 |
| `src-tauri/src/brand.rs` | 名称、链接、文件夹和项目列表来源 |
| `src-tauri/src/platform/` | Windows、macOS 和 Linux 之间的差异 |
| `scripts/` | CI 检查（`ci.mjs`）和代理工具（`vilauncher-agent.mjs`） |

项目列表来自 actiVIty（`https://activity.wtf/api/v1/builds`），并叠加 VIPortLive 的数据（`https://viportlive.com/api/launcher`），用于下架信息、镜像、分支和画面准确度。actiVIty 需要密钥，在启动器运行或构建时从 `VILAUNCHER_ACTIVITY_KEY` 读取。没有密钥或 actiVIty 无法访问时，改用 VIPortLive 的列表，再不行则用 PortWatch 的 `tracker.json`。

## 法律声明

VILauncher 是项目管理工具。它不包含、下载或分发任何游戏、游戏构建版本或游戏文件。项目需要的任何游戏，你都必须自己提供副本。你要为自己安装、构建和运行的内容负责，也要确保你有权使用你提供的文件。本软件不提供任何担保，VILauncher 与任何游戏发行商或开发商无关。

完整条款请见 [LEGAL.md](LEGAL.md)（英文）。启动器第一次启动时会用你的语言显示这份声明，并请你同意后才打开项目库。译文与英文版有出入时，以英文版为准。

## 致谢

- 分叉自 Zettrox 和 Mandyhub 贡献者的 [Mandyhub](https://github.com/TheGameOnAddict/mandyhub-sinkfinger)
- 启动器重新设计：ellion369
- macOS 移植：Dolo22
- Linux 支持：karrot0
- 存档选择器、检查点、预设和构建跟踪：TheGameOnAddict
- 巴西葡萄牙语翻译，以及改名的 VIctory 程序支持：ySKELLETONX
- 匈牙利语翻译：akosd127
- 项目更新的 What's new：neocromicon
- Changes 标签页和存档保护：Matartos
- PS4 和 PS5 手柄支持：donpolloasd
- 安全建议，以及首次安装前的信任提示：[GTA SIX Whispers](https://x.com/GTA6Whisper)
- VIctory：Marvisak 及其贡献者
- 项目列表和跟踪数据来自 PortWatch，由 VIPortLive 提供
- 字体：Inter 和 Schibsted Grotesk（SIL Open Font License）、Yellowtail（Apache License 2.0），通过 Fontsource 获取

## 许可证

GPL-3.0-or-later。请参阅 [LICENSE](LICENSE)（英文）。第三方组件保留各自的许可证。

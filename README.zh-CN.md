<!-- translation-of: README.md blob: fafc79e57df106ee6a3e9248bb218c129c835571 -->
<!-- 本文件是 README.md 的简体中文译文。两者不一致时以英文版为准。上一行记录了翻译所依据的英文版本（git blob）。翻译规则见 docs/TRANSLATIONS.md。 -->
<p align="center">
  <img src="assets/banner.svg" width="100%" alt="Sayglyph：按住一个键、说话、松开，干净的文字就出现在任何 App 中。Whisper 和本地语言模型在你自己的电脑上运行。仅在本机运行，支持 99 种语言，加密的历史记录，MDM 策略，MCP 服务器。">
</p>

<p align="center"><a href="README.md">English</a> · <b>简体中文</b></p>

<p align="center">
  <b>免费、开源的语音听写，声音永远不会离开你的电脑。</b><br>
  按住 <kbd>fn</kbd>（Windows 和 Linux 上为右 <kbd>Ctrl</kbd>）、说话、松开：你说的话会被转写，按你当前所在 App 的语气润色，<br>
  然后输入到光标所在的位置。Whisper 和本地语言模型在你的设备上完成这一切。没有云端，无需账户。
</p>

<p align="center">
  <a href="https://github.com/DamienDrash/sayglyph/actions/workflows/ci.yml"><img src="https://github.com/DamienDrash/sayglyph/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/DamienDrash/sayglyph/releases"><img src="https://img.shields.io/github/v/release/DamienDrash/sayglyph?label=release&color=ee7f2d" alt="最新版本"></a>
  <a href="https://github.com/DamienDrash/sayglyph/releases"><img src="https://img.shields.io/github/downloads/DamienDrash/sayglyph/total?label=downloads&color=ee7f2d" alt="下载量"></a>
  <img src="https://img.shields.io/badge/status-stable%201.0-ee7f2d" alt="状态：稳定版 1.0">
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="许可证：MIT 或 Apache-2.0"></a>
  <a href="https://github.com/sponsors/DamienDrash"><img src="https://img.shields.io/github/sponsors/DamienDrash?label=Sponsor&logo=GitHub" alt="赞助"></a>
  <br>
  <a href="#installation"><img src="https://img.shields.io/badge/macOS-13%2B%20%C2%B7%20Apple%20silicon-0b1020?logo=apple" alt="macOS 13 及以上，Apple 芯片"></a>
  <a href="docs/PLATFORMS.md"><img src="https://img.shields.io/badge/Windows%20%C2%B7%20Linux-x64-0b1020" alt="Windows 和 Linux，x64"></a>
  <a href="#package-managers"><img src="https://img.shields.io/badge/Homebrew-damiendrash%2Ftap%2Fsayglyph-0b1020?logo=homebrew" alt="Homebrew"></a>
  <a href="#package-managers"><img src="https://img.shields.io/scoop/v/sayglyph?bucket=https%3A%2F%2Fgithub.com%2FDamienDrash%2Fscoop-bucket&label=Scoop&color=0b1020" alt="Scoop"></a>
  <br>
  <img src="https://img.shields.io/badge/runs-100%25%20local-ee7f2d" alt="100% 在本机运行">
  <img src="https://img.shields.io/badge/telemetry-none-ee7f2d" alt="遥测：无">
  <img src="https://img.shields.io/badge/account-none-ee7f2d" alt="账户：无">
  <img src="https://img.shields.io/badge/dictation-99%20languages-ee7f2d" alt="听写支持 99 种语言">
  <img src="https://img.shields.io/badge/app-12%20languages-ee7f2d" alt="App 界面支持 12 种语言">
  <img src="https://img.shields.io/badge/Rust-1.94%2B-b7410e?logo=rust" alt="Rust 1.94+">
  <img src="https://img.shields.io/badge/Tauri-2-24c8db?logo=tauri" alt="Tauri 2">
  <a href="docs/MCP.md"><img src="https://img.shields.io/badge/MCP-server-7c5cff" alt="MCP 服务器"></a>
  <br>
  <a href="https://www.bestpractices.dev/projects/17437"><img src="https://www.bestpractices.dev/projects/17437/badge" alt="OpenSSF 最佳实践：银级"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/DamienDrash/sayglyph"><img src="https://api.scorecard.dev/projects/github.com/DamienDrash/sayglyph/badge" alt="OpenSSF Scorecard"></a>
  <a href="https://github.com/DamienDrash/sayglyph/actions/workflows/reuse.yml"><img src="https://github.com/DamienDrash/sayglyph/actions/workflows/reuse.yml/badge.svg" alt="符合 REUSE 规范"></a>
  <a href="https://github.com/DamienDrash/sayglyph/actions/workflows/codeql.yml"><img src="https://github.com/DamienDrash/sayglyph/actions/workflows/codeql.yml/badge.svg" alt="CodeQL"></a>
  <a href="docs/enterprise/DEPLOYMENT.md"><img src="https://img.shields.io/badge/MDM-managed%20preferences-0b1020" alt="MDM：托管偏好设置"></a>
  <a href="https://github.com/jaywcjlove/awesome-mac#voice-to-text"><img src="https://awesome.re/mentioned-badge.svg" alt="已收录于 Awesome Mac"></a>
  <a href="https://registry.modelcontextprotocol.io/v0/servers?search=io.github.DamienDrash/sayglyph"><img src="https://img.shields.io/badge/MCP%20Registry-io.github.DamienDrash%2Fsayglyph-7c5cff" alt="官方 MCP Registry"></a>
  <a href="https://glama.ai/mcp/servers/DamienDrash/sayglyph"><img src="https://glama.ai/mcp/servers/DamienDrash/sayglyph/badges/score.svg" alt="Glama 上的 Sayglyph MCP 服务器" height="20"></a>
</p>

<p align="center">
  <a href="#how-it-works">工作原理</a> ·
  <a href="#why-sayglyph">为什么选 Sayglyph</a> ·
  <a href="#installation">安装</a> ·
  <a href="#command-line">命令行</a> ·
  <a href="#with-your-ai-assistant-mcp">AI 助手</a> ·
  <a href="#for-organisations">组织</a> ·
  <a href="docs/USER-GUIDE.md">用户指南（英文）</a> ·
  <a href="docs/FAQ.md">常见问题（英文）</a> ·
  <a href="docs/TROUBLESHOOTING.md">故障排除（英文）</a> ·
  <a href="docs/COMPARISON.md">对比（英文）</a> ·
  <a href="#support-sayglyph"><b>赞助</b></a>
</p>

> [!TIP]
> **Sayglyph 免费，并将一直免费：没有订阅，无需账户，没有跟踪。** 主流云端听写 App 每年收费 120–144 美元（[对比](docs/COMPARISON.md)，英文），并把你的声音发送到它们的服务器。如果 Sayglyph 替代了其中一款，请考虑[赞助这个项目](https://github.com/sponsors/DamienDrash)。

> 状态：**稳定版** · 版本 1.1.0。下面介绍的一切在 macOS 上都已端到端可用，经过真实麦克风的手动测试，也经过按手动测试步骤驱动打包后 App 的自动化测试；下载文件已签名并经过公证，更新也经过签名。Windows 和 Linux 运行的是同一个 App，它的测试在 CI 中也在这两个系统上运行，但它在真实 Windows 和 Linux 桌面上的使用比在 macOS 上少，欢迎[报告](https://github.com/DamienDrash/sayglyph/issues)你发现的问题（[平台说明](docs/PLATFORMS.md)，英文）。从 1.0 起适用[稳定性承诺](docs/STABILITY.md)（英文）。

---

<p align="center">
  <img src="assets/readme/demo-dictate.svg" width="100%" alt="动画：按住 fn 键，说话人说 'um the release moves to Wednesday and I'll send the notes tonight'。一个黑色胶囊从 MacBook 的刘海中伸出，带有圆点音量表；转写时它变成一团圆点，随后显示一个对勾和 '11 words'。Mail 窗口中现在写着：'The release moves to Wednesday, and I'll send the notes tonight.'">
</p>

<a id="how-it-works"></a>
## 工作原理

1. **按住按键并说话。** 在任意 App 中按住 <kbd>fn</kbd>。一个小胶囊从刘海中伸出，显示你的音量；它绝不会抢走你所在 App 的焦点。
2. **松开。** [whisper.cpp](https://github.com/ggml-org/whisper.cpp) 在你的设备上转写，然后由本地语言模型（[llama.cpp](https://github.com/ggml-org/llama.cpp) 加 Qwen3 4B）润色文字。
3. **文字出现在光标处**，在 M 系列 Mac 上通常是松开后两到三秒。剪贴板随后会被恢复。

连按两下 <kbd>fn</kbd>（或在按住时按 <kbd>space</kbd>）进入免按住模式，按 <kbd>esc</kbd> 取消。想用别的键？可以选择右侧的 <kbd>⌥</kbd>、<kbd>⌘</kbd> 或 <kbd>⌃</kbd>，或者录制你自己的快捷键。

<a id="it-writes-what-you-meant"></a>
### 写下你真正想说的

<p align="center">
  <img src="assets/readme/demo-cleanup.svg" width="100%" alt="动画：原始转写为 'um so the cooper netties upgrade ships on tuesday no wednesday uh at nine'。'um' 和 'uh' 作为语气词被划掉，'tuesday no' 作为口头更正被划掉，'cooper netties' 被词典条目 Kubernetes 替换。这些词落入最终输入的结果：'So the Kubernetes upgrade ships on Wednesday at nine.'">
</p>

语气词（"um"、"uh"、"äh"）被去掉，标点被补上；你在句中改口时，只保留更正后的内容。你的词典会修正 Whisper 识别错的名字和术语。防止改写原意、擅自翻译和提示注入的保护机制会在触发时退回到基于规则的润色，因此模型只编辑你的话，绝不回答你的话。

<a id="in-the-tone-of-the-app-you-are-in"></a>
### 按你所在 App 的语气

<p align="center">
  <img src="assets/readme/demo-styles.svg" width="100%" alt="动画：同一句话 'um so the deploy is moving to friday uh I'll update the release notes'，在 Messages 中变成不带句号的聊天消息，在 Mail 中变成正式邮件（'The deploy is moving to Friday. I will update the release notes.'），在 VS Code 中变成逐字的注释。">
</p>

五个类别（私人消息、工作聊天、邮件、代码和终端、其他所有），五种风格（正式、随意、非常随意、热情、逐字）。Messages 得到聊天口吻，Mail 得到完整的句子，Xcode 和终端得到你一字不差的原话。任何 App 都可以移到另一个类别。

<a id="change-selected-text-by-voice"></a>
### 用语音修改所选文本

<p align="center">
  <img src="assets/readme/demo-command.svg" width="100%" alt="动画：文档中选中了一行 'the numbers look fine i guess, just send them whenever'。按住 fn 和 control，胶囊变成淡紫色并显示 'Command mode · say what to change'，说话人说 'make this more formal'。松开后，所选内容被替换为 'The figures look correct. Please send them at your convenience.'">
</p>

选中文本，按住 <kbd>fn</kbd>+<kbd>⌃</kbd>，然后说 "make this more formal"（改得更正式）、"translate into English"（翻译成英文）或 "turn this into bullet points"（改成要点列表）。本地模型会就地改写所选内容。

<a id="why-sayglyph"></a>
## 为什么选 Sayglyph

<p align="center">
  <img src="assets/readme/demo-local.svg" width="100%" alt="示意图：在标有 'Your device'（你的设备）的方框内，麦克风的音频进入识别（whisper.cpp、Whisper 和 Silero VAD），然后进入润色（llama.cpp、Qwen3 4B），再进入你的 App。通往云端的路径被划掉：没有服务器、无需账户、没有遥测、不存储音频。网络只用于你主动开始的模型下载。">
</p>

| | Sayglyph | Wispr Flow | Superwhisper | Aqua Voice | VoiceInk | Apple 听写 |
|---|---|---|---|---|---|---|
| 价格 | **免费** | 15 美元/月或 144 美元/年 | 84.99 美元/年或一次性 249.99 美元 | 12 美元/月或 120 美元/年 | 一次性 25 美元 | 系统自带 |
| 音频去向 | **你的设备** | 云端 | 设备或云端 | 云端 | 设备或云端 | 设备或 Apple，取决于语言和 Mac |
| 开源 | **MIT 或 Apache-2.0** | 否 | 否 | 否 | GPL-3.0 | 否 |
| 账户 | **无** | 需要 | 许可证密钥 | 需要 | 许可证密钥 | 不需要 |
| AI 润色 | 本地模型 | 云端 | 本地（英文）或云端 | 云端 | 本地或云端 | 拼写和标点（英文，M3 或更新） |
| 改写所选文本 | 支持 | 支持 | 未见说明 | 支持 | 支持 | 在“语音控制”中 |
| 面向 IT 的集中策略 | MDM、审计日志 | MDM、SSO、SOC 2 | MDM、SSO、SOC 2 | SSO、SOC 2 | 未找到 | 一个限制键 |
| 平台 | macOS、Windows、Linux | macOS、Windows、iOS、Android | macOS、Windows、Linux、iOS、Android | macOS、Windows、iOS、Android | macOS（+ iOS） | Apple 设备 |

付费档位、价格和功能以各厂商在 2026 年 12 月 2 日公布的为准。Sayglyph 没有移动 App，没有边说边流式出现的文字，没有会议记录，也不读取屏幕上下文。包含 Willow、MacWhisper、Windows 语音输入、Dragon、Talon、Handy、OpenWhispr 和 nerd-dictation 的完整表格，以及每一项说法的来源：**[docs/COMPARISON.md](docs/COMPARISON.md)**（英文）。

<a id="what-sayglyph-does"></a>
## Sayglyph 能做什么

- **在每个 App 中按住说话**，免按住模式，<kbd>esc</kbd> 取消，意外的短按会被忽略。也可以用你自己的快捷键；系统自身使用的快捷键会被拒绝。
- **在设备上识别**：Whisper large-v3-turbo 在 GPU 上运行（macOS 上为 Metal），配合 Silero 人声检测，支持 99 种语言。
- **在设备上润色**：去掉语气词、补标点、处理口头更正、执行口述命令（"new paragraph"，另起一段）。也可以指向你自己电脑上的 OpenAI 兼容服务器（Ollama、LM Studio、llama-server；仅限 loopback）。
- **按 App 类别设置风格**，带“听成”更正的**词典**，以及能展开口述提示词（"my address"，我的地址）的**文本片段**。
- 针对所选文本的**命令模式**。
- **不经润色插入**：如果润色改动太多，托盘菜单或主页可以插入你实际说的话（只应用你的词典写法）；先选中润色后的文本，它就会被替换。
- **加密的历史记录**（SQLCipher，密钥存放在系统钥匙串中），可搜索和重新插入，保留 1–3650 天或关闭。每分钟字词数、节省的时间、连续天数、热力图。
- **默认安全**：不会输入到密码框或锁屏界面；剪贴板会被恢复，并会告知剪贴板管理器忽略临时条目。
- 供脚本和 AI 助手使用的**命令行和 MCP 服务器**；也能转写音频文件。
- **面向组织**：macOS 上的托管偏好设置，Windows 上的组策略，Linux 上由 root 拥有的策略文件；可指定禁止听写的 App；不含文本的审计日志；离线分发模型。
- **App 界面支持 12 种语言**：English、中文、हिन्दी、Español、العربية（从右到左）、Français、বাংলা、Português、Русский、Bahasa Indonesia、Deutsch、Български。可完全用键盘操作，支持浅色和深色，遵循“减少动态效果”设置。

<a id="desktop-app"></a>
## 桌面 App

<p align="center">
  <img src="assets/screenshots/home-dark.png" width="100%" alt="Sayglyph 主页：今日字词数及与平均值的比较、每分钟字词数、节省的时间、连续天数、出字时间中位数、一张列出快捷键的使用说明卡片，以及每日字词图表。">
</p>

| | |
|---|---|
| <img src="assets/screenshots/styles-dark.png" alt="风格：每个 App 类别一种风格，每种都有一个示例句子，从正式到逐字。"> | <img src="assets/screenshots/history-dark.png" alt="历史记录：可搜索的听写表格，包含 App、风格、字词数和时间。"> |
| **风格**：每个 App 类别一种语气，附带试验区 | **历史记录**：搜索、拷贝、重新插入，把听错的字词加入词典 |
| <img src="assets/screenshots/models-light.png" alt="模型：语音、人声检测和润色模型，显示大小、许可证和下载进度。"> | <img src="assets/screenshots/settings-light.png" alt="设置：快捷键、免按住、命令模式、最短按压时间、最长时长、声音、指示器位置；由组织固定的行标记为受管理。"> |
| **模型**：版本固定、经哈希校验的下载，或使用你自己的本地服务器 | **设置**：显示由你的组织管理的行 |

一个菜单栏 App，带有引导设置 macOS 三项权限（麦克风、输入监控、辅助功能）的流程；在 Windows 和 Linux 上它位于系统托盘中，只请求系统需要的权限。*截图使用的是虚构的示例数据。*

<a id="installation"></a>
## 安装

| 平台 | 状态 | 下载（随首个公开版本发布在 [Releases](https://github.com/DamienDrash/sayglyph/releases)） | 听写 | 命令模式 |
|---|---|---|---|---|
| **macOS** 13 或更新，Apple 芯片 | 稳定 | `.dmg`，已签名并经过公证；或从源码构建（见下文） | 按住 <kbd>fn</kbd> | <kbd>fn</kbd>+<kbd>⌃</kbd> |
| **Windows** 10 和 11，x64 | 稳定，新增 | NSIS 安装程序 `.exe`（按用户安装，无需管理员权限），或用于软件分发的 `.msi` | 按住右 <kbd>Ctrl</kbd> | 右 <kbd>Ctrl</kbd>+<kbd>Shift</kbd> |
| **Linux** X11 | 稳定，新增 | `.deb`、`.rpm` 或 `.AppImage` | 按住右 <kbd>Ctrl</kbd> | 右 <kbd>Ctrl</kbd>+<kbd>Shift</kbd> |
| **Linux** Wayland | 稳定，新增 | 同样的软件包 | 通过桌面的 GlobalShortcuts portal 使用 <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Space</kbd>（桌面会询问一次；可在其键盘设置中更改） | 第二个 portal 快捷键 |

> [!NOTE]
> **Windows 版本没有代码签名。** 第一次运行安装程序时 SmartScreen 会发出警告：点击 **More info**（更多信息），核对文件名，然后点击 **Run anyway**（仍要运行）。请先用发布中的 `SHA256SUMS` 核对文件。在 Windows 和 Linux 上，语音识别和润色在处理器（CPU）上运行；如果有显卡，你可以自行[为 Vulkan 或 CUDA 构建 Sayglyph](docs/PLATFORMS.md#gpu-builds)（英文），速度会快好几倍。按 App 设置的风格和被禁止的 App 需要知道当前聚焦的 App，而 Wayland 不提供这一信息。各系统之间的所有差异（权限、托盘、文本插入、策略）见 **[docs/PLATFORMS.md](docs/PLATFORMS.md)**（英文）。

<a id="package-managers"></a>
### 软件包管理器

```bash
brew install --cask damiendrash/tap/sayglyph      # macOS: app + `sayglyph` command (Homebrew may ask: brew trust damiendrash/tap)
```

```powershell
scoop bucket add sayglyph https://github.com/DamienDrash/scoop-bucket
scoop install sayglyph/sayglyph                   # Windows: app + `sayglyph` command, no installer, no admin rights
winget install DamienDrash.Sayglyph               # Windows, once accepted into winget
```

```bash
yay -S sayglyph-bin                               # Arch Linux (AUR), once published
docker run -i --rm -v sayglyph-data:/data -e SAYGLYPH_DB_KEY=<64 hex> ghcr.io/damiendrash/sayglyph   # MCP server only
```

（代码块中的注释保持英文：Homebrew 同时安装 App 和 `sayglyph` 命令，可能会要求执行 `brew trust damiendrash/tap`；Scoop 同时安装 App 和 `sayglyph` 命令，无需安装程序和管理员权限；winget 和 AUR 要等被接受或发布后才可用；Docker 镜像只包含 MCP 服务器。）

这些清单由每个版本的校验和生成，并在发布前于 CI 中在真实机器上安装测试（[docs/PACKAGING.md](docs/PACKAGING.md)，英文）。

macOS 上的要求：8 GB 内存（默认润色模型推荐 16 GB），模型约需 3.5 GB 磁盘空间。完成一次性的模型下载后，Sayglyph 可以离线工作。

从源码构建**桌面 App**：

```bash
git clone https://github.com/DamienDrash/sayglyph && cd sayglyph
scripts/build-app.sh                  # needs Rust ≥ 1.94, Node.js 22, CMake, Xcode command line tools
open target/release/bundle/dmg/Sayglyph_*.dmg
```

从源码安装**命令行**：

```bash
cargo install --git https://github.com/DamienDrash/sayglyph sayglyph
sayglyph models download whisper-large-v3-turbo-q5
sayglyph models download silero-vad-v5
sayglyph models download qwen3-4b
sayglyph doctor
```

每个模型都从其发布者在 Hugging Face 上的页面下载，固定到某个版本，并用 SHA-256 哈希校验。

在中国大陆通常无法访问 Hugging Face。请在“设置 → 模型”中把“下载来源”切换为“ModelScope 魔搭”，或运行 `sayglyph models download --source modelscope <id>`。那里的文件逐字节相同，并用同一个 SHA-256 校验；Parakeet 模型在那里没有副本。详见[常见问题（英文）](docs/FAQ.md#models)。

<a id="command-line"></a>
## 命令行

```bash
sayglyph doctor                                  # models, permissions, policy, database – what to fix
sayglyph listen                                  # dictate in this terminal, without the app
sayglyph transcribe meeting.m4a                  # transcribe a file and clean it up
echo "um so we ship on friday" | sayglyph clean - --style casual
sayglyph dict add Kubernetes --heard-as "cooper netties"
sayglyph snippets add "my address" "Example Street 1, 12345 Berlin"
sayglyph history list --search invoice
sayglyph history raw                             # the last dictation before clean-up
sayglyph shortcut ctrl+shift+space               # choose your own shortcut
sayglyph stats                                   # words, wpm, streaks, top apps
sayglyph policy                                  # what your organisation fixes
```

每个命令都支持 `--json`。分步说明：[docs/USER-GUIDE.md](docs/USER-GUIDE.md)（英文）。

<a id="with-your-ai-assistant-mcp"></a>
## 配合你的 AI 助手（MCP）

`sayglyph mcp` 让 Claude Desktop、Claude Code、Cursor 或任何 MCP 客户端可以按 Sayglyph 的方式润色文本、转写你电脑上的音频文件、读取你的统计数据，以及维护你的词典和文本片段。

```bash
claude mcp add sayglyph -- /Applications/Sayglyph.app/Contents/MacOS/sayglyph-cli mcp
```

在 Windows 上，程序是安装文件夹中的 `sayglyph-cli.exe`，在 Linux 上是 `/usr/bin/sayglyph-cli`；通过 Homebrew、Scoop 或 AUR 安装时直接用 `sayglyph`。容器镜像（`ghcr.io/damiendrash/sayglyph`）可以在没有桌面 App 的情况下运行该服务器。所有客户端和路径：[llms-install.md](llms-install.md)（英文）。

它**不能**启动麦克风、向其他 App 输入文字、更改设置或删除任何内容：AI 助手绝不能有机会偷听。`--read-only` 和 `--no-history` 可以进一步收窄它的权限。工具返回的内容会发送给你的 AI 助手的提供商；详情见 [docs/MCP.md](docs/MCP.md)（英文）。

<a id="what-sayglyph-deliberately-does-not-do"></a>
## Sayglyph 有意不做的事

| 不做 | 原因 |
|---|---|
| 把音频或文本发送到服务器 | 识别和润色都在你的设备上运行。唯一的网络访问是你主动开始的模型下载（版本固定、经哈希校验），以及每天一次在 GitHub 上检查更新，这个请求不携带任何标识符（更新经过签名，只有在你确认后才安装；可以关闭） |
| 收集遥测、崩溃报告或使用数据 | 没有可以接收这些数据的服务器，也没有建立服务器的计划 |
| 要求账户或订阅 | 没有需要登录的地方；没有许可证检查 |
| 在你没有按住按键时录音 | 只有在按住快捷键（或开启免按住）时麦克风才会打开 |
| 存储音频 | 采样数据只在一次听写期间留在内存中，随后被丢弃 |
| 记录你的按键 | 按键监听只关注你的快捷键、<kbd>esc</kbd> 和 <kbd>space</kbd>，并且什么都不保留 |
| 输入到密码框 | 对安全文本框和锁屏界面拒绝插入；文字只会被拷贝 |
| 让 AI 助手偷听 | MCP 服务器没有麦克风或插入工具 |

<a id="for-organisations"></a>
## 面向组织

Sayglyph 适合声音不能离开设备的场合：法律、医疗、公共部门、金融、受保密协议约束的工程工作。由于除了设备本身之外没有任何地方处理数据，它不会增加 GDPR 意义上的处理者或子处理者。

- **集中策略**：macOS 上的托管偏好设置（`dev.sayglyph.app`，[示例描述文件](packaging/mdm/Sayglyph-policy.mobileconfig)），Windows 上的组策略（[ADMX 模板](packaging/windows/Sayglyph.admx)），Linux 上的 `/etc/sayglyph/policy.json`：历史记录的开关和保留期限、允许的模型、禁止下载、禁止本地端点、润色级别、语言、命令模式、审计日志、更新的开关。受管理的设置会在 App 中标出，并且无法在 App 中更改。
- **禁止听写的 App**（`BlockedApps`）：列出禁止听写的 App。录音开始时检查一次，插入文字前再检查一次，因此不会有任何内容进入这些 App，即使通过剪贴板也不会。
- 每次听写记录元数据的**审计日志**（绝不包含文本），作为听写留在本地的证据。
- **离线分发**：用你的软件分发工具分发模型，用 `sayglyph models verify` 校验。
- **静态加密**：SQLCipher，随机密钥存放在登录钥匙串中；文件夹权限 0700，文件权限 0600。

以下文档均为英文：[部署指南](docs/enterprise/DEPLOYMENT.md) · [威胁模型](docs/THREAT-MODEL.md) · [安全要求与保证论证](docs/SECURITY-ASSURANCE.md) · [隐私](docs/PRIVACY.md) · [无障碍](docs/ACCESSIBILITY.md) · [架构](docs/ARCHITECTURE.md) · [安全策略](SECURITY.md) · [验证下载文件](docs/VERIFYING.md)

<a id="project-layout"></a>
## 项目结构

```text
crates/core   sayglyph-core: engine, audio, recognition, clean-up, insertion, key listener,
              encrypted store, policy, models, audit log
crates/llm    sayglyph-llm: model host process (llama.cpp)
crates/cli    sayglyph: command line and MCP server
app/          desktop app (Tauri 2 + Svelte 5)
docs/         user guide, FAQ, troubleshooting, enterprise deployment, MCP, comparison, threat model,
              privacy, architecture, stability (SemVer from 1.0)
packaging/    MDM sample profile, Group Policy template, Linux policy example
scripts/      app build, notarization, live end-to-end tests
```

欢迎贡献，包括翻译：[CONTRIBUTING.md](CONTRIBUTING.md)（英文）。项目如何运作：[GOVERNANCE.md](GOVERNANCE.md)；未来一年的方向：[docs/DIRECTION.md](docs/DIRECTION.md)（均为英文）。

<a id="support-sayglyph"></a>
## 支持 Sayglyph

<p align="center">
  <a href="https://github.com/sponsors/DamienDrash"><img src="https://img.shields.io/badge/Sponsor%20Sayglyph-GitHub%20Sponsors-ea4aaa?style=for-the-badge&logo=githubsponsors&logoColor=white" alt="在 GitHub Sponsors 上赞助 Sayglyph"></a>
</p>

Sayglyph 在你自己的设备上完成订阅制听写 App 所做的事。它对所有人保持免费，而且**赞助不会解锁 App 中的任何东西**：没有付费功能，没有抢先版本。赞助用于支付代码签名（Apple Developer Program、Windows 证书）、三个系统的测试机器，以及编写和审查大部分代码所用的 AI 配额。

无法赞助？[报告一个 bug](https://github.com/DamienDrash/sayglyph/issues)、翻译这个 App，或者把它介绍给别人；点一个 star 也能帮助其他人找到它。

<a id="license"></a>
## 许可证

© 2026 Damien Frigewski and the Sayglyph contributors.

以下是摘要，不具法律约束力；以许可证原文为准。

- 代码：[MIT](LICENSE-MIT) **或** [Apache-2.0](LICENSE-APACHE)，由你选择。可以自由使用、修改和再分发，包括在组织内和商业用途中。
- 模型从其发布者处下载，并保留各自的许可证（Whisper：MIT，Parakeet：NVIDIA 的 CC-BY-4.0，Silero VAD：MIT，Qwen：Apache-2.0），见 [NOTICE](NOTICE)。

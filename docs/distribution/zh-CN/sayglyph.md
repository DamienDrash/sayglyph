# Sayglyph: Chinese descriptions and launch drafts

> Drafts only. **Nothing here is posted by an agent**; the owner adapts and publishes each text himself.
> Written with AI help, so there is no V2EX draft (V2EX does not accept AI-generated content).

**Status:** drafts of 2026-12-04, moved here on 2026-12-07 and brought in line with the README at
v1.0.0: stable on macOS, Windows and Linux (Windows and Linux new in 1.0, less tried on real
desktops). Before each use: compare with the current README, shorten, adapt in the owner's own words.

Models: Hugging Face is widely reported as unreachable from mainland China
([Rest of World, 2026](https://restofworld.org/2026/china-open-source-ai-hugging-face-modelscope-moark/)).
From the release after 1.0.0 (1.1), the download source can be switched to ModelScope (all models
except Parakeet, same SHA-256). The drafts say "1.1 起"; use them only once that release is out.
Updates and installers still come from GitHub, which can be slow from China.

Fixed wording: 免费、开源 (MIT 或 Apache-2.0)、无账户、无遥测; 语音识别和文本整理都在本机运行;
macOS (Apple Silicon)、Windows 和 Linux 均为稳定版 (1.0), Windows 和 Linux 是 1.0 新增的平台.

## Fact sheet

| 项目 | 内容 |
|---|---|
| 是什么 | 按住一个键说话，松开后文字出现在光标处：按住 fn（Windows 和 Linux 上为右 Ctrl） |
| 识别 | whisper.cpp（Whisper large-v3-turbo，Silero VAD），在本机运行，Whisper 支持 99 种语言（含中文） |
| 整理 | 本地语言模型（llama.cpp + Qwen3 4B）去掉语气词、加标点、保留口头更正后的内容；也可以接本机的 OpenAI 兼容服务（Ollama、LM Studio，仅限 loopback） |
| 中文 | 界面有简体中文；中文文本插入时不加空格。README 中的整理示例是英文和德文，中文整理效果没有单独的测试记录 |
| 其他 | 按应用类别选择风格、词典、片段、选中文字后用语音改写（命令模式）、加密历史（SQLCipher） |
| 隐私 | 没有服务器、没有账户、没有遥测、不保存音频；网络只用于你启动的模型下载，以及每天一次不带标识的 GitHub 更新检查（可关闭） |
| 组织 | macOS 托管偏好设置（MDM）、Windows 组策略、Linux 策略文件；不含文字的审计日志 |
| MCP | `sayglyph mcp`：整理文本、转写音频文件、读统计、维护词典；不能打开麦克风或向其他应用输入 |
| 平台 | macOS 13+（Apple Silicon）签名公证；Windows 10/11 和 Linux 为 1.0 新增的稳定版，Windows 安装包未签名 |
| 需求 | 8 GB 内存（推荐 16 GB），模型约 3.5 GB 磁盘 |
| 安装 | `brew install --cask damiendrash/tap/sayglyph`；Windows：Scoop；或 GitHub Releases |
| 链接 | https://github.com/DamienDrash/sayglyph |

## One line (≤ 100 characters)

> Sayglyph：免费开源的本地语音输入，按住 fn 说话、松开即输入，Whisper 与本地模型在本机运行，无账户无遥测。

## 阮一峰 科技爱好者周刊 (issue)

Title: `【软件自荐】Sayglyph：完全在本机运行的开源语音输入`

```markdown
**Sayglyph**（https://github.com/DamienDrash/sayglyph）

免费开源（MIT 或 Apache-2.0）的语音输入工具：在任意应用里按住 fn 说话，松开后，Whisper 在本机识别，本地语言模型（Qwen3 4B）去掉语气词、加上标点，文字直接出现在光标处。没有服务器、没有账户、没有遥测。

- macOS（Apple Silicon）稳定版，签名并公证；Windows 和 Linux 为 1.0 新增的稳定版
- 界面支持简体中文；Whisper 识别 99 种语言
- 模型默认从 Hugging Face 下载；在中国大陆可在设置中切换为 ModelScope 魔搭（1.1 起），文件与 SHA-256 完全相同

（作者投稿）
```

## HelloGitHub (issue form `[开源推荐]`)

| Field | Draft |
|---|---|
| 项目地址 | https://github.com/DamienDrash/sayglyph |
| 类别 | Rust |
| 项目标题 (~20 字) | 完全在本机运行的开源语音输入工具 |
| 项目描述 (32–256 字) | Sayglyph 是一个用 Rust 和 Tauri 编写的语音输入应用：按住一个键说话，松开后文字出现在任意应用的光标处。语音识别用 whisper.cpp，文本整理用 llama.cpp 运行的本地模型，全部在本机完成，不需要账户，也没有遥测。适合想了解如何把 Whisper 和本地大模型做成桌面应用、如何处理全局快捷键和文本插入的开发者。 |
| 亮点 | 1. 识别和整理都在本机运行，音频不保存。2. 按应用类别切换风格（聊天、邮件、代码）。3. 选中文字后用语音改写。4. 自带命令行和 MCP 服务器，MCP 服务器不能使用麦克风。5. 面向组织：MDM、组策略、不含文字的审计日志。 |
| 示例代码 | `echo "um so we ship on friday" \| sayglyph clean - --style casual` |
| 后续计划 | 在更多真实的 Windows 和 Linux 桌面上验证；提供国内可访问的模型下载源 |

## GitHubDaily (issue)

Title: `【开源自荐】Sayglyph：本地运行的开源语音输入，按住 fn 说话`

```markdown
项目地址：https://github.com/DamienDrash/sayglyph

Sayglyph 是一个免费开源（MIT 或 Apache-2.0）的语音输入应用。在任意应用里按住 fn 说话，松开后由 whisper.cpp 在本机识别，再由本地模型（Qwen3 4B）去掉语气词、加标点，文字直接输入到光标处。没有服务器、没有账户、没有遥测，音频不保存。

现状：macOS（Apple Silicon）、Windows 和 Linux 均为稳定版（1.0），Windows 和 Linux 是新增平台，Windows 安装包未签名。需要 8 GB 内存（推荐 16 GB），模型约 3.5 GB。模型默认从 Hugging Face 下载，在中国大陆可切换为 ModelScope 魔搭（1.1 起）；安装包和更新仍来自 GitHub。

安装：brew install --cask damiendrash/tap/sayglyph
```

## 小众软件 (forum, 发现)

```markdown
标题：[自荐] Sayglyph — 开源、完全离线的语音输入（macOS、Windows、Linux）

我是 Sayglyph 的作者。它做的事情很简单：在任何应用里按住 fn 说话，松开后文字出现在光标处。识别（Whisper）和整理（本地 Qwen3 4B 模型）都在你的电脑上完成，不联网、不需要账户、没有遥测。

几个可能有用的功能：按应用切换说话风格；选中一段文字后说“改得正式一点”就地改写；词典纠正专有名词；加密的历史记录。

需要说明的限制：首次需要下载约 3.5 GB 模型（默认来自 Hugging Face；国内可在设置中切换为 ModelScope 魔搭，1.1 起）；推荐 16 GB 内存；Windows 和 Linux 是 1.0 新增的平台，实际使用还比 macOS 少。

下载：https://github.com/DamienDrash/sayglyph/releases
```

## 少数派 Matrix (outline, real-name verification first)

Written by the maker as the maker, not as a user, no press-release tone.

1. 为什么做：云端听写要把声音发到服务器
2. 一次听写的过程：按住、说话、松开，两三秒后文字出现（README：M 系列 Mac 上通常两到三秒）
3. 它怎么整理文字：语气词、口头更正、按应用的风格（截图来自真实应用）
4. 隐私边界：没有服务器、不保存音频、MCP 服务器不能用麦克风
5. 不足：中文整理效果未单独测试、Parakeet 模型在魔搭上没有副本、安装包和更新仍来自 GitHub、Windows/Linux 是新增平台，真实桌面上的使用还不多
6. 下载与反馈

## Awesome-MCP-ZH (optional, only if the list welcomes it)

```markdown
| [Sayglyph](https://github.com/DamienDrash/sayglyph) | 本地语音输入应用自带的 MCP 服务器：整理文本、转写本机音频文件、维护词典；不能使用麦克风或向其他应用输入 | 社区实现, Rust 开发 🦀, 本地运行 🏠 |
```

## V2EX: no draft

V2EX does not accept AI-generated content; only a post the owner writes himself from the fact sheet.

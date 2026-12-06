# Translations

English is the authoritative language of Sayglyph's documentation. A translation follows its English
source and may lag behind it; where the two differ, the English text applies. This page says what is
translated, how a translation is marked and how it is kept current. The app's own interface strings
are a separate matter: they live in `app/src/locales/` and are covered in
[CONTRIBUTING.md](../CONTRIBUTING.md#translations).

## What is translated

| Translation | English source | Language |
|---|---|---|
| [README.zh-CN.md](../README.zh-CN.md) | [README.md](../README.md) | Simplified Chinese |

The other documents are in English only; a translation links to them and says so ("（英文）").
`python3 -I scripts/check-translations.py list` prints every translation with its state.

## The blob marker

The first line of a translation names its English source and the Git blob id of the version that
was translated. The example is indented so that this page is not taken for a translation:

    <!-- translation-of: README.md blob: <40 hex digits> -->

The second line says, in the translation's language, that the English text applies where the two
differ. The path is relative to the repository root; the id is what `git hash-object README.md`
prints. It is computed from the file's content, so it stays the same however the commit is merged.

## Rules for a translation

1. **Change no command, code, path, flag, setting, policy key, tool name or URL.** Code blocks stay
   as they are, comments included; a short note below a block may explain its comments. Names that
   developers use in English stay in English: MCP, Whisper, whisper.cpp, llama.cpp, Qwen3, Silero
   VAD, SQLCipher, MDM, CI, GPU, Metal, Vulkan, CUDA, Wayland, X11, portal.
2. **Same facts, no new claims.** A translation may say less and link to the English text for the
   detail; it never adds a feature, number or promise the English source does not make. The honest
   limits stay, for example that Windows and Linux have seen less use than macOS and that the Windows
   installer is not code-signed.
3. **Licence text is not translated.** The licence section is summarized, says that the summary is
   not binding and links the licence files.
4. **Links work from the translation's place.** Relative links point to the English documents unless
   a translation of the target exists. In-page links keep the English anchors: each translated
   heading is preceded by `<a id="english-anchor"></a>`, so `#installation` works in every language.
5. **Images and badges** keep their files and URLs; their alt texts are translated. Text that the
   image itself shows in English (a quoted sentence in an animation) stays in English.
6. **Language switcher.** Every README version links all the others near its top:
   `<p align="center"><b>English</b> · <a href="README.zh-CN.md">简体中文</a></p>`, with the current
   language in bold.

## Terminology (Simplified Chinese)

The README uses the app's own words from `app/src/locales/zh.json`, so that a reader finds in the app
what the README names.

| English | 简体中文 | Where in the app |
|---|---|---|
| dictation, dictate | 听写 | `mode.dictate` |
| clean-up, clean up | 润色 | `styles.cleanupTitle`, `nav.insertRaw` |
| insert without clean-up | 不经润色插入 | `nav.insertRaw` |
| hands-free | 免按住 | `home.handsFree` |
| command mode | 命令模式 | `phase.command` |
| style; formal, casual, very casual, excited, verbatim | 风格；正式、随意、非常随意、热情、逐字 | `style.*.name` |
| category; personal, work, email, code, other | 类别；私人消息、工作聊天、邮件、代码和终端、其他所有 | `category.*` |
| dictionary; heard as | 词典；听成 | `dictionary.*` |
| snippets; cue | 文本片段；提示词 | `snippets.*` |
| history | 历史记录 | `nav.history` |
| models; speech; voice activity detection | 模型；语音识别；人声检测 | `models.kind.*` |
| shortcut | 快捷键 | `settings.dictation.trigger` |
| managed (by your organisation) | 由你的组织管理 | `common.managed` |
| organisation policy | 组织策略 | `home.policyInvalidTitle` |
| audit log | 审计日志 | `settings.privacy.audit` |
| updates | 更新 | `settings.updates.title` |
| microphone, input monitoring, accessibility | 麦克风、输入监控、辅助功能 | `needs.*` |
| menu bar; system tray | 菜单栏；系统托盘 | `onboarding.done.text`, `pc.settings.dictation.loginText` |
| copy | 拷贝 | `common.copy` |
| app | App | `history.colApp` |

Words the app does not use, as the README translates them:

| English | 简体中文 |
|---|---|
| filler words | 语气词 |
| self-correction | 口头更正 |
| managed preferences (macOS) | 托管偏好设置 |
| Group Policy (Windows) | 组策略 |
| on-device, local | 在设备上、本地、在本机 |
| telemetry | 遥测 |
| stable; new (platform status) | 稳定；新增 |
| signed and notarized | 已签名并经过公证 |

## When the English source changes

The CI workflow [Translations](../.github/workflows/translations.yml) runs
`python3 -I scripts/check-translations.py check`:

- **Error** (the check fails): a `<name>.<language tag>.md` file next to an English `<name>.md` has no
  marker, the marker does not parse, or its blob id is not in the repository (a typo, or a version of
  the English file that was never committed).
- **Warning** (the check passes, with an annotation on the pull request): the English source changed
  since the recorded blob. A change of the English README is never blocked by its translations.

To update a translation:

1. `python3 -I scripts/check-translations.py list` shows the stale translation, the `git diff`
   command that shows what changed in English, and the blob id to record.
2. Translate the changed parts, then set the marker to the new blob id. Do not move the marker
   without updating the text: that hides the change.
3. `python3 -I scripts/check-translations.py check --strict` passes when every translation is
   current.

A pull request that changes `README.md` does not have to update `README.zh-CN.md`. Whoever maintains
the translation updates it later, with the listing as the to-do list.

## Adding a language

Add `README.<language tag>.md` with the marker, add it to the switcher of every README version and to
the table above, and use the app's terms from `app/src/locales/<language>.json`.

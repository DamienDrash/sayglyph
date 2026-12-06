# User guide

Sayglyph turns speech into clean text in any app on your computer – macOS, Windows or Linux. Recognition and clean-up run on your computer; nothing you say leaves it. This guide shows macOS; what differs on Windows and Linux is in [PLATFORMS.md](PLATFORMS.md).

## Contents

1. [First start](#first-start)
2. [Dictating](#dictating)
3. [Choosing a shortcut](#choosing-a-shortcut)
4. [Styles per app](#styles-per-app)
5. [Dictionary and snippets](#dictionary-and-snippets)
6. [Command mode](#command-mode)
7. [History and stats](#history-and-stats)
8. [Models](#models)
9. [Settings reference](#settings-reference)
10. [App language](#app-language)
11. [Troubleshooting](#troubleshooting)

Also: [FAQ](FAQ.md) · [Troubleshooting on macOS, Windows and Linux](TROUBLESHOOTING.md) · [Platforms](PLATFORMS.md)

## First start

Open Sayglyph. A short set-up walks you through three permissions and the models:

| Permission | Why Sayglyph needs it | Where in System Settings |
|---|---|---|
| **Microphone** | to hear you while you hold the shortcut; never otherwise | Privacy & Security → Microphone |
| **Input Monitoring** | to notice the shortcut (Fn by default) in every app. Sayglyph only looks for the shortcut, Esc and Space; it never records what you type | Privacy & Security → Input Monitoring |
| **Accessibility** | to insert text into the app you are in, read selected text for command mode, and detect password fields | Privacy & Security → Accessibility |

Then the set-up downloads two models (about 3.1 GB together) from their publishers on Hugging Face. Each download is pinned to a fixed revision and checked against a SHA-256 hash before it is used. If Hugging Face cannot be reached from your network (as in mainland China), choose ModelScope under Models → Download source. After that, Sayglyph works without a network connection.

Sayglyph lives in the menu bar. The window can be closed; dictation keeps working.

> [!TIP]
> If the Fn key opens the emoji picker or starts Apple's dictation, set System Settings → Keyboard → "Press 🌐 key to" → **Do Nothing**, or choose another shortcut in Settings.

## Dictating

| You do | Sayglyph does |
|---|---|
| Hold **Fn**, speak, release | records while you hold, then transcribes, cleans up and inserts the text where your cursor is |
| Tap **Fn** twice quickly | hands-free: records until you tap Fn once more |
| Press **Space** while holding Fn | switches to hands-free; you can let go |
| Press **Esc** while recording | cancels; nothing is inserted |
| Hold Fn and press another key (such as Fn+F5) | the recording is cancelled; the key does what it always does |
| Tap Fn shorter than 0.3 s | nothing – accidental presses are ignored |
| Menu bar → **Paste last** | inserts the last dictation again |
| Menu bar → **Insert last dictation without clean-up** (also on Home) | inserts what you said as it was recognised: no clean-up and no snippets, only your dictionary spellings. It replaces the selection, so select the cleaned text first to swap it, or undo the insertion (⌘Z) and then choose it. `sayglyph history raw` prints the same text |

Fn is the default. Everything here works the same with the shortcut you choose (next section).

While you dictate, the **recording indicator** grows out of the notch at the top of the screen (on screens without a notch: top centre, just below the menu bar). Its rim colour tells you what is happening:

| Rim | Glyph | Means |
|---|---|---|
| amber | microphone, level meter | listening while you hold the shortcut; release to insert |
| cyan | ∞, level meter | listening hands-free; press the shortcut again to finish |
| lilac | star, level meter | command mode: say what to change in the selected text |
| silver, narrower | swarm of dots | writing the text |
| green | check, the number of words | inserted (or copied, if it could not be inserted) |
| coral | warning sign | nothing was heard, or the dictation failed |

The indicator never takes the focus from the app you are in and lets every click through. With VoiceOver, the result ("Inserted", "Copied", the error) is read aloud; "listening" is not, so it does not end up in the dictation. Settings → Dictation → **Recording indicator** moves it to the bottom of the screen or hides it. With "Reduce motion" on, the states cross-fade instead of moving.

**Spacing:** when the character before the cursor is a letter, a digit or punctuation such as "." and the dictation starts with a letter or digit, Sayglyph puts a space in front, so "…works now." followed by "We meet…" reads "works now. We meet…". After a space, a line break or an opening bracket or quote, and before text that starts with punctuation, nothing is added. Chinese, Japanese and Thai text gets no spaces. If the app does not tell Sayglyph what is before the cursor, the text is inserted as it is.

Say **"new line"** / **"neue Zeile"** or **"new paragraph"** / **"neuer Absatz"** for line breaks. Fillers such as "um", "uh", "äh" and "ähm" are removed. When you correct yourself ("on Tuesday – no, I mean Wednesday"), only the correction remains.

**Password fields:** when the focused field is a password field, or the screen is locked, Sayglyph inserts nothing and only copies the text to the clipboard.

**Clipboard:** Sayglyph inserts by pasting. Your clipboard is saved before and restored afterwards, and clipboard managers are told to ignore the temporary entry ([nspasteboard.org](http://nspasteboard.org) markers). If you prefer, Settings → Insertion → **Type** types the text instead (slower, no clipboard involved).

## Choosing a shortcut

Settings → Dictation → **Shortcut** offers suggestions (Fn, right Option, right Command, right Control, Control+Option, Control+Shift+Space) and **Record…** for your own: press the keys, Esc cancels. In the terminal: `sayglyph shortcut ctrl+shift+space` (add `--check` to test without saving).

What macOS allows, and what Sayglyph therefore accepts:

| Allowed | Refused, and why |
|---|---|
| Modifier keys alone, such as Fn, right ⌥ or ⌃+⌥: hold to talk, every other key stays free for typing | Shift alone or left ⌘ alone: needed for typing and app shortcuts |
| Up to three keys with at least one of Fn, ⌃, ⌥ or ⌘, such as ⌃+⇧+Space or ⌥+F5 | Shortcuts macOS uses: ⌘Space (Spotlight), ⌃Space and ⌃⌥Space (input sources), ⌘Tab, ⌘⇧3/4/5 (screenshots), ⌃⌘Q (lock screen), ⌃⌘F, ⌘⌥D, ⌘⌥Esc, Fn+E/F/A/C/N/Q/D/H/M |
| ⌥ or ⌥⇧ with a key – Sayglyph listens with an event tap, which macOS 15 still allows (registered hotkeys with only ⌥ are refused by macOS 15) | ⌘ with a letter or ⇧⌘ with a letter: apps use these for their own commands |
| | Esc, Return, Tab, Delete, Caps Lock and arrow keys, and Shift with a key |

With modifier keys alone, Space while holding switches to hands-free. With a shortcut that includes a key, double-tap the shortcut for hands-free instead; Space stays a normal key. Sayglyph holds back the shortcut's own key so it does not also type into your app; this needs **Accessibility**. Command mode adds the first of ⌃, ⌥, ⇧ (or ⌘) that your shortcut does not use; Settings and Help show the exact keys.

## Styles per app

Sayglyph adjusts the clean-up to where you are writing. Apps fall into five categories:

| Category | Examples | Default style |
|---|---|---|
| Personal | Messages, WhatsApp, Signal, Telegram | Casual – no full stop at the end of a chat message |
| Work | Slack, Teams, Notion, Linear, Pages, Word | Formal |
| Email | Mail, Outlook, Spark, Superhuman | Formal |
| Code | Xcode, VS Code, Cursor, JetBrains IDEs, Terminal | Verbatim – no rewording |
| Other | everything else | Casual |

Styles: **Formal**, **Casual**, **Very casual** (lower case, minimal punctuation), **Excited** (an exclamation mark where it fits) and **Verbatim** (only fillers and spacing are tidied). Change the style per category in **Styles**, and move an app to another category in **Styles → Apps**.

The clean-up level in Settings decides how much is changed overall: **None** (raw transcript), **Light** (rules only: fillers, dictionary, snippets, spoken commands) or **Full** (rules plus the local language model).

## Dictionary and snippets

**Dictionary.** Add names, products and terms Sayglyph should spell correctly. They are passed to recognition as vocabulary. If a word keeps coming out wrong, add the wrong spelling as *heard as*: "Seigliff" → "Sayglyph".

**Suggestions (learning dictionary).** If you correct a dictated name or term within a minute – "Seigliff" to "Sayglyph" – Sayglyph notices and proposes the entry under Dictionary → **Suggestions**: **Add** puts it in the dictionary, **Dismiss** drops it for good. Nothing is added on its own. Only small, similar-sounding fixes inside the dictated text count; rewording, grammar and numbers are ignored. macOS and Windows; switch it off in Settings → Privacy.

**Names from the field (opt-in).** With Settings → Privacy → *Use names from the field you dictate into*, Sayglyph looks at the text before the cursor when you start – say the mail you are replying to – and passes the names and terms in it to recognition and clean-up as spelling hints. Nothing is stored. macOS and Windows.

**Snippets.** A snippet is a spoken cue that expands to text. Say "my address" and your full address is inserted; say "calendar link" and your booking link appears. A snippet replaces the cue wherever it occurs in the dictation.

Both can be imported and exported as JSON (app or `sayglyph dict import|export`, `sayglyph snippets import|export`).

## Command mode

Select text in any app, hold **Fn + Control** (your shortcut plus the key shown in Help) and say what to do: "make this more formal", "translate into English", "turn this into bullet points". Sayglyph replaces the selection with the result. Command mode uses the local language model and can be switched off in Settings (or by your organisation).

## History and stats

**History** keeps your dictations – raw transcript and final text, app, style and timing – in an encrypted database on your computer (SQLCipher; the key is in the system credential store: the login keychain on macOS, Credential Manager on Windows, the Secret Service – GNOME Keyring, KWallet or KeePassXC – on Linux). Search, copy, re-insert or delete entries; switch the history off completely or keep it for 1–3650 days.

**Home** shows words dictated, your speaking speed in words per minute, time saved compared with typing at 40 wpm, your daily streak, a calendar heatmap and the apps you dictate into most. Stats contain counts only, never text.

## Models

| Model | Use | Size | Notes |
|---|---|---|---|
| Whisper large-v3-turbo (q5) | speech recognition | 574 MB | default; 99 languages; best balance |
| Whisper large-v3-turbo | speech recognition | 1.6 GB | full precision |
| Whisper small / base | speech recognition | 488 / 148 MB | for older Macs |
| Silero VAD v5 | voice activity detection | 0.9 MB | skips silence; prevents invented text |
| Qwen3 4B (Q4_K_M) | clean-up and command mode | 2.5 GB | default; best quality |
| Qwen2.5 1.5B (Q4_K_M) | clean-up and command mode | 1.1 GB | faster, for 8 GB Macs |

Instead of the built-in model, Sayglyph can use an OpenAI-compatible server **on your own Mac** (Ollama, LM Studio, llama-server). Only loopback addresses (`127.0.0.1`, `::1`, `localhost`) are accepted; any other address is refused.

## Settings reference

Settings are stored in `~/Library/Application Support/dev.Sayglyph.Sayglyph/settings.json` (owner-only). `sayglyph settings` prints the active values. Settings your organisation fixes are marked **Managed** and cannot be changed – see [enterprise/DEPLOYMENT.md](enterprise/DEPLOYMENT.md).

| Setting | Default | |
|---|---|---|
| Shortcut | Fn | a suggestion or your own, see [Choosing a shortcut](#choosing-a-shortcut) |
| Double tap for hands-free | on | |
| Command mode | on | shortcut plus the first of ⌃, ⌥, ⇧ it does not use (Fn + Control by default) |
| Minimum press | 300 ms | shorter presses are ignored |
| Maximum recording | 10 min | |
| Microphone | system default | |
| Sounds | on | start, stop, cancel |
| Language | automatic | or fixed: de, en, fr, es, … |
| Clean-up | full | none, light, full |
| Insertion | paste | paste or type |
| Restore clipboard | on | |
| Recording indicator | notch | notch (top centre without a notch), bottom, hidden |
| History | on, 30 days | off or 1–3650 days |
| Command mode reads the selection | on | off: command mode only writes new text from your instruction |
| Suggest dictionary entries from corrections | on | proposals only, see [Dictionary and snippets](#dictionary-and-snippets); not on Linux |
| Use names from the field you dictate into | off | spelling hints from the text before the cursor; not on Linux |
| Launch at login | off | |

## App language

Settings → Language → **App language** follows the system by default. Sayglyph's windows and menu bar menu are available in English, Chinese (Simplified), Hindi, Spanish, Arabic (right to left), French, Bengali, Portuguese, Russian, Indonesian, German and Bulgarian. This is separate from the dictation language: Whisper recognises 99 languages whatever the app language is.

## Troubleshooting

`sayglyph doctor` checks models, permissions, policy and the database, and says what to fix. Common cases on macOS are below; every system, models, speed and logs: [TROUBLESHOOTING.md](TROUBLESHOOTING.md). Questions: [FAQ.md](FAQ.md).

| Symptom | Fix |
|---|---|
| Nothing happens when I hold Fn | Input Monitoring is missing, or macOS uses Fn for the emoji picker (see the tip above). Then quit and reopen Sayglyph. |
| Text is copied but not inserted | Accessibility is missing, the field is a password field, or the screen was locked. |
| Text appears in the wrong language | Set a fixed language in Settings. |
| The clean-up changes too much | Choose Verbatim for that app's category, or clean-up level Light. |
| Sayglyph is slow on a computer with 8 GB of memory | Switch the clean-up model to Qwen2.5 1.5B. |

Reset everything: Settings → Data → **Delete all data**, or `sayglyph reset --yes`. This deletes history, dictionary, snippets, stats and the database key; models stay installed.

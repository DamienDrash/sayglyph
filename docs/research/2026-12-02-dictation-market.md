# Market research: AI dictation on macOS (2026-12-02)

Purpose: decide the feature set and interface of Sayglyph. Sources: the public websites, documentation and changelogs of the products named, read on 2026-12-02. No product was decompiled or installed.

## Wispr Flow (reference for the feature set)

| Area | What it does | Sayglyph |
|---|---|---|
| Trigger | hold Fn; Fn+Space or double tap for hands-free; Esc cancels; presses under ~0.5 s ignored | same; minimum press configurable (default 300 ms) |
| Feedback | "Flow Bar" at the bottom of the screen with three states | recording pill with six states, position configurable |
| Clean-up | cloud LLM: fillers, punctuation, self-corrections | local model with faithfulness and language guards |
| Tone | styles per category (personal, work, email, other) | five categories incl. code, five styles |
| Vocabulary | dictionary, learns corrections | dictionary with "heard as" |
| Snippets | spoken cues | same |
| Command mode | Fn+Ctrl to edit selected text | same, locally |
| Stats | words, WPM, streaks, heatmap | same |
| Paste last | menu and shortcut | menu bar and Home |
| Privacy | cloud processing, "privacy mode", SOC 2 | nothing leaves the Mac |
| Enterprise | admin console; MDM manages only the update channel | managed preferences with 11 keys, audit log |

Gap Sayglyph fills: organisations that cannot send audio to a cloud get the same workflow with central policy.

## Local competitors

| Product | Model | Notes for Sayglyph |
|---|---|---|
| superwhisper | whisper.cpp, optional cloud LLM | "modes" per app – confirms the per-app style idea; complex settings |
| VoiceInk | whisper.cpp, local or cloud LLM | open source (GPL); "power mode" per app; screen context |
| MacWhisper | whisper.cpp | file transcription first; dictation second |
| Handy | whisper / Parakeet, Tauri | MIT, minimal; shows Tauri works for this class of app |
| Aqua Voice | cloud | fast streaming, screen context |

## Interface elements adopted

- A small, non-focusable recording pill with live level (all products) – with an `esc` hint and a timer.
- Key caps in onboarding and help, so the gesture is learned in seconds.
- Stats on the start screen (Wispr Flow) – in the 404ME card style, with a heatmap.
- Per-app style examples shown inline (superwhisper's modes made visible).
- "Add to dictionary" directly from a history entry (Wispr Flow learns automatically; Sayglyph asks, because it never changes text behind the user's back).

## Ideas for after v0.1

- Streaming recognition while speaking; Parakeet as a faster engine on English.
- Context from the focused field for names (VoiceInk, Aqua).
- More UI languages; Homebrew cask; MCP registry listing.

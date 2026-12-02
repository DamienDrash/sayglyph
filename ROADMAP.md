# Roadmap · Sayglyph

## M1 · MVP: Fn halten, sprechen, Text einfügen · Gewicht 25 · erfüllt: 18
- [x] **M1.1 Rust-Workspace (core + app), fmt/clippy sauber** — `cargo clippy --all-targets` ohne Warnung, 3 Tests, 2026-12-02
- [x] **M1.2 Lokale Erkennung mit whisper.cpp (Metal)** — `sayglyph transcribe`: 7,1 s deutsche Testsprache in 0,8–1,6 s auf dem Mac, 2026-12-02
- [x] **M1.3 Modell-Download mit fester Revision und SHA-256** — `large-v3-turbo-q5` geladen und geprüft, 2026-12-02
- [x] **M1.4 Menüleisten-App, Fn per Event Tap, Einfügen per ⌘V mit Rücksicherung der Zwischenablage** — baut, `scripts/bundle.sh` erzeugt signiertes `Sayglyph.app` (ad hoc)
- [ ] **M1.5 Handtest: Diktat in TextEdit, Mail, Slack, Terminal** 👤 — Rechte (Mikrofon, Eingabeüberwachung, Bedienungshilfen) und Fn-Druck brauchen Damien
- [ ] **M1.6 Einstellungsfenster statt Umgebungsvariablen** ⚙

## M2 · Flow-Schicht · Gewicht 30 · erfüllt: 0
- [ ] **M2.1 Lokale LLM-Bereinigung (Füllwörter, Satzzeichen, Selbstkorrekturen)** ⚙ — llama.cpp, Modell 1–4B, fester Prompt
- [ ] **M2.2 Ton je App (Mail förmlich, Chat locker, Code wörtlich)** ⚙
- [ ] **M2.3 Persönliches Wörterbuch und Ersetzungen** ⚙ — z. B. „Seigliff“ → „Sayglyph“
- [ ] **M2.4 Snippets per Sprachkürzel** ⚙
- [ ] **M2.5 Verlauf (SQLite), abschaltbar, lokal** ⚙

## M3 · Command Mode · Gewicht 15 · erfüllt: 0
- [ ] **M3.1 Markierten Text per Sprache umschreiben** ⚙ — Accessibility-API
- [ ] **M3.2 Einfügen ohne Zwischenablage über AXUIElement, wo möglich** ⚙

## M4 · Tempo und Qualität · Gewicht 15 · erfüllt: 0
- [ ] **M4.1 VAD und Erkennung schon während des Sprechens** ⚙
- [ ] **M4.2 Parakeet (ONNX) als schnelle Alternative** ⚙
- [ ] **M4.3 Latenz-Messreihe mit echter Sprache** ⚙

## M5 · Verteilung · Gewicht 15 · erfüllt: 0
- [ ] **M5.1 Signiert und notarisiert (Developer ID)** 👤
- [ ] **M5.2 Lizenz festlegen** 👤
- [ ] **M5.3 Öffentliches Repo und erste Version** 👤 GO-1
- [ ] **M5.4 MCP-Schnittstelle (Diktat auslösen, Verlauf lesen)** ⚙

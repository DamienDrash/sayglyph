# ROADMAP · Sayglyph

**Stand:** 2026-12-02 · **Fortschritt: 84,8 %** (gewichtet, belegt; je Meilenstein Gewicht × erledigt/gesamt)

Sayglyph: lokale Diktier-App für macOS in Rust (Funktionsumfang wie Wispr Flow, aber nichts verlässt den Mac). „Fertig“ heißt: signiertes und notarisiertes `Sayglyph.app`, von Damien mit echtem Mikrofon getestet, Repo auf GitHub, erste Version getaggt.

Referenzdokumente: [README](README.md) · [Benutzerhandbuch](docs/USER-GUIDE.md) · [Unternehmen](docs/enterprise/DEPLOYMENT.md) · [Bedrohungsmodell](docs/THREAT-MODEL.md) · [Architektur](docs/ARCHITECTURE.md) · [Marktrecherche](docs/research/2026-12-02-dictation-market.md)

## M1 · Diktat-Kern · Gewicht 25 · erfüllt: 25
- [x] **M1.1 Rust-Workspace core, llm, cli, app** — `cargo clippy --workspace --all-targets -- -D warnings` ohne Befund, 2026-12-02
- [x] **M1.2 Erkennung mit whisper.cpp (Metal) und Silero-VAD** — `crates/core/src/stt.rs`; Live-Test: 9 s deutsche Sprache in 1,4 s erkannt
- [x] **M1.3 Modellkatalog mit fester Revision und SHA-256** — `crates/core/src/models.rs`, 7 Modelle; `sayglyph models verify` grün
- [x] **M1.4 Trigger-Taste per Event Tap (Fn, rechte ⌥/⌘/⌃; seit M2.7 frei wählbar), Freihändig, Esc, Mindestdruckdauer** — `hotkey.rs`, `engine.rs`; Live-Test: kurzer Tipp verworfen, Doppeltipp freihändig
- [x] **M1.5 Einfügen per ⌘V mit Rücksicherung der Zwischenablage** — `insert.rs`; Live-Test: Text in TextEdit, Zwischenablage wiederhergestellt
- [x] **M1.6 Kein Einfügen in Passwortfelder und Sperrbildschirm** — `context.rs::secure_input_active`; Live-Test bei gesperrtem Bildschirm: Einfügen verweigert
- [x] **M1.7 Lokale LLM-Bereinigung (Qwen3 4B, eigener Prozess)** — `crates/llm`; Selbstkorrektur „Dienstag – nein, Mittwoch“ → „Mittwoch“, 0,9–1,3 s
- [x] **M1.8 Schutz vor Umformulieren, Übersetzen und Prompt-Injection** — Längen-, Wort- und Sprachprüfung mit Rückfall auf Regeln, Tests in `pipeline.rs`
- [x] **M1.9 Stil je App-Kategorie** — 5 Kategorien, 5 Stile, `settings.rs`, `prompt.rs`
- [x] **M1.10 Wörterbuch, Textbausteine, gesprochene Befehle** — `text.rs`; Live-Test: „Seigliff“ → „Sayglyph“, „meine Signatur“ → Grußformel
- [x] **M1.11 Befehlsmodus (Fn+⌃) für markierten Text** — `engine.rs` Mode::Command
- [x] **M1.12 Sauberes Beenden (GPU-Ressourcen vor Prozessende frei)** — `Handle::shutdown`, SIGTERM-Pfad; Live-Test ohne GGML-Assert

## M2 · Desktop-App · Gewicht 20 · erfüllt: 17,5
- [x] **M2.1 Tauri-Shell: Menüleiste, Overlay ohne Fokus, Einzelinstanz, Autostart** — `app/src-tauri/src/lib.rs`
- [x] **M2.2 Oberfläche im 404ME-Stil (8 Bildschirme, hell/dunkel, DE/EN)** — `app/src`, `npm run build` mit svelte-check 0 Warnungen, 57 Screenshots
- [x] **M2.3 Einrichtung in 5 Schritten mit den drei macOS-Rechten** — `Onboarding.svelte`, `permissions.rs`
- [x] **M2.4 Strikte Rechte je Befehl, Overlay nur Ereignisse, CSP** — `capabilities/`, `tauri.conf.json`
- [x] **M2.5 Live-Test der gebündelten App bis in TextEdit** — `scripts/e2e-app.sh` PASS 2026-12-02 05:16 (2,5 s vom Loslassen bis Text)
- [x] **M2.7 Tastenkürzel frei wählbar, Fn bleibt Standard** — `crates/core/src/shortcut.rs` (Regeln nach Apple: von macOS belegte Kürzel, ⌘+Buchstabe, Tipptasten abgelehnt; höchstens 3 Tasten), Aufnahme in Einstellungen, `sayglyph shortcut`; 51 Core-Tests; Live-Test 2026-12-02 mit fn, rechter ⌥ und ⌃⇧Leertaste je PASS, Leertaste kommt nicht in der App an
- [x] **M2.8 Oberfläche in 12 Sprachen (Top 10 + Deutsch + Bulgarisch), Arabisch von rechts nach links, Menüleiste mitübersetzt** — `app/src/locales/*.json` (552 Schlüssel je Sprache, `npm run check:i18n` grün), `tray_text.rs` mit Test; Screenshots ar/ru/zh/bg/hi geprüft; echte App 2026-12-02 in ar (⌃⇧Leertaste) und hi (rechte ⌥) per `scripts/e2e-app.sh` PASS, Menüleiste in der jeweiligen Sprache
- [ ] **M2.6 Handtest mit echtem Mikrofon und echter Fn-Taste** 👤 — Mikrofonrecht kann nur Damien erteilen; Schritte in PO-STATUS

## M3 · Unternehmen · Gewicht 15 · erfüllt: 15
- [x] **M3.1 Verschlüsselte Ablage (SQLCipher, Schlüssel im Schlüsselbund, Dateien 0600)** — `store.rs`, `secrets.rs`, `paths.rs`
- [x] **M3.2 MDM-Richtlinie über Managed Preferences** — 11 Schlüssel, `policy.rs`; Beispielprofil `packaging/mdm/Sayglyph-policy.mobileconfig`, `plutil -lint` OK, `sayglyph policy` liest es
- [x] **M3.3 Audit-Log ohne Text, abschaltbar per Richtlinie** — `audit.rs`
- [x] **M3.4 Offline-Verteilung der Modelle** — `docs/enterprise/DEPLOYMENT.md`
- [x] **M3.5 Unterlagen für die Sicherheitsprüfung** — THREAT-MODEL, PRIVACY, ARCHITECTURE, SECURITY ✍

## M4 · Kommandozeile und MCP · Gewicht 10 · erfüllt: 10
- [x] **M4.1 CLI mit 14 Befehlen und `--json`** — `crates/cli`, `sayglyph doctor` grün
- [x] **M4.2 MCP-Server ohne Mikrofon- und Einfügewerkzeuge** — `crates/cli/src/mcp.rs`, 11 Werkzeuge, Protokolltests
- [x] **M4.3 `sayglyph listen` ohne App** — Ctrl+C beendet sauber

## M5 · Qualität und Sicherheit · Gewicht 15 · erfüllt: 11,3
- [x] **M5.1 Unit-Tests** — 39 Tests grün (`cargo test --workspace`), 2026-12-02
- [x] **M5.2 Live-End-to-End-Test des Kerns** — `scripts/e2e-live.sh` PASS 2026-12-02 05:10
- [x] **M5.3 Live-Test der App** — siehe M2.5
- [x] **M5.4 fmt, clippy `-D warnings`, svelte-check ohne Warnung** — 2026-12-02
- [x] **M5.5 `cargo audit` ohne Schwachstelle** — 10 Hinweise „unmaintained“ dokumentiert in `.cargo/audit.toml`
- [x] **M5.6 Bedrohungsmodell (STRIDE)** — `docs/THREAT-MODEL.md`
- [ ] **M5.7 CI auf GitHub einmal grün** ⚙ — `.github/workflows/ci.yml` vorbereitet, läuft erst nach dem Push (GO-1)
- [ ] **M5.8 `reuse lint` grün** ⚙ — `REUSE.toml` vorhanden, Prüfung läuft im CI

## M6 · Verteilung · Gewicht 15 · erfüllt: 6
- [x] **M6.1 Build von `Sayglyph.app` und `.dmg`** — `scripts/build-app.sh`, 49 MB App, 19 MB dmg, ad hoc signiert
- [x] **M6.2 Notarisierungsskript** — `scripts/notarize.sh` (Keychain-Profil, kein Passwort im Repo)
- [ ] **M6.3 Developer-ID-Signatur und Notarisierung** 👤 — braucht Damiens Zertifikat und ein notarytool-Profil
- [ ] **M6.4 GitHub-Repo anlegen und pushen** 👤 GO-1
- [ ] **M6.5 Version v0.1.0 taggen und veröffentlichen** 👤 GO-2

## Ideen nach v0.1 (aus der Marktrecherche, nicht gewichtet)
- Live-Transkription schon während des Sprechens (Streaming), Parakeet als schnelle Alternative
- Kontext aus dem fokussierten Feld (Namen aus der Mail, auf die man antwortet)
- Weitere UI-Sprachen (FR, ES, IT wie bei 404ME)
- Homebrew-Cask, MCP-Registry-Eintrag, `.mcpb`-Paket für Claude Desktop
- Windows-Version (Tauri ist plattformübergreifend; Tastenhaken und Einfügen fehlen)

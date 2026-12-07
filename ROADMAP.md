# ROADMAP · Sayglyph

**Stand:** 2026-12-03 · **Fortschritt: 98,1 %** (gewichtet, belegt; je Meilenstein Gewicht × erledigt/gesamt)

Sayglyph: lokale Diktier-App für macOS, Windows und Linux in Rust (Funktionsumfang wie Wispr Flow, aber nichts verlässt den Rechner). Seit dem Port (M7) sind die Gewichte neu verteilt; der Fortschritt sinkt dadurch, ohne dass etwas verloren ging. „Fertig“ heißt: signiertes und notarisiertes `Sayglyph.app`, von Damien mit echtem Mikrofon getestet, Repo auf GitHub, erste Version getaggt.

Referenzdokumente: [README](README.md) · [Plattformen](docs/PLATFORMS.md) · [Benutzerhandbuch](docs/USER-GUIDE.md) · [Unternehmen](docs/enterprise/DEPLOYMENT.md) · [Bedrohungsmodell](docs/THREAT-MODEL.md) · [Architektur](docs/ARCHITECTURE.md) · [Marktrecherche](docs/research/2026-12-02-dictation-market.md)

## M1 · Diktat-Kern · Gewicht 19 · erfüllt: 19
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

## M2 · Desktop-App · Gewicht 16 · erfüllt: 16
- [x] **M2.1 Tauri-Shell: Menüleiste, Overlay ohne Fokus, Einzelinstanz, Autostart** — `app/src-tauri/src/lib.rs`
- [x] **M2.2 Oberfläche im 404ME-Stil (8 Bildschirme, hell/dunkel, DE/EN)** — `app/src`, `npm run build` mit svelte-check 0 Warnungen, 57 Screenshots
- [x] **M2.3 Einrichtung in 5 Schritten mit den drei macOS-Rechten** — `Onboarding.svelte`, `permissions.rs`
- [x] **M2.4 Strikte Rechte je Befehl, Overlay nur Ereignisse, CSP** — `capabilities/`, `tauri.conf.json`
- [x] **M2.5 Live-Test der gebündelten App bis in TextEdit** — `scripts/e2e-app.sh` PASS 2026-12-02 05:16 (2,5 s vom Loslassen bis Text)
- [x] **M2.7 Tastenkürzel frei wählbar, Fn bleibt Standard** — `crates/core/src/shortcut.rs` (Regeln nach Apple: von macOS belegte Kürzel, ⌘+Buchstabe, Tipptasten abgelehnt; höchstens 3 Tasten), Aufnahme in Einstellungen, `sayglyph shortcut`; 51 Core-Tests; Live-Test 2026-12-02 mit fn, rechter ⌥ und ⌃⇧Leertaste je PASS, Leertaste kommt nicht in der App an
- [x] **M2.8 Oberfläche in 12 Sprachen (Top 10 + Deutsch + Bulgarisch), Arabisch von rechts nach links, Menüleiste mitübersetzt** — `app/src/locales/*.json` (552 Schlüssel je Sprache, `npm run check:i18n` grün), `tray_text.rs` mit Test; Screenshots ar/ru/zh/bg/hi geprüft; echte App 2026-12-02 in ar (⌃⇧Leertaste) und hi (rechte ⌥) per `scripts/e2e-app.sh` PASS, Menüleiste in der jeweiligen Sprache
- [x] **M2.9 „Ohne Glättung einfügen“: letztes Diktat roh (nur Wörterbuch-Schreibweisen) an der Einfügemarke, ersetzt die Auswahl** — Menüleiste, Startseite, `sayglyph history raw`, MCP `get_last_raw_text` (fügt nie ein); `engine.rs` Command::InsertRaw, `pipeline::raw_with_dictionary`, `Store::last_dictation`; 12 Sprachen, `npm run check:i18n` 628 Schlüssel; Tests in `store.rs`, `pipeline.rs`, `mcp.rs`; Branch `prerelease` 2026-12-02. Nicht live getestet (keine Tastatureingaben während Damien am Mac arbeitet)
- [x] **M2.6 Handtest mit echtem Mikrofon und echter Fn-Taste** — Damien 2026-12-02: Einfügen in Notizen (gehalten, freihändig, Befehlsmodus, Selbstkorrektur), eigenes Kürzel ⌃⇧Leertaste, ⌘Leertaste abgelehnt, Rückwechsel auf fn, Notch-Anzeige schwarz und über fremden Overlays; Absturz beim Einfügen behoben in a41f90c

## M3 · Unternehmen · Gewicht 11 · erfüllt: 11
- [x] **M3.1 Verschlüsselte Ablage (SQLCipher, Schlüssel im Schlüsselbund, Dateien 0600)** — `store.rs`, `secrets.rs`, `paths.rs`
- [x] **M3.2 MDM-Richtlinie über Managed Preferences** — 11 Schlüssel (seit M3.6: 12), `policy.rs`; Beispielprofil `packaging/mdm/Sayglyph-policy.mobileconfig`, `plutil -lint` OK, `sayglyph policy` liest es
- [x] **M3.3 Audit-Log ohne Text, abschaltbar per Richtlinie** — `audit.rs`
- [x] **M3.4 Offline-Verteilung der Modelle** — `docs/enterprise/DEPLOYMENT.md`
- [x] **M3.5 Unterlagen für die Sicherheitsprüfung** — THREAT-MODEL, PRIVACY, ARCHITECTURE, SECURITY ✍
- [x] **M3.6 Richtlinienschlüssel `BlockedApps`: kein Diktat in gelisteten Apps** — macOS-Bundle-IDs, Windows-Exe-Namen, Linux-WM_CLASS; geprüft beim Start der Aufnahme und vor jedem Einfügen (auch „Letztes Diktat einfügen“ und „Ohne Glättung einfügen“), Text für eine gesperrte App wird verworfen, nicht kopiert; unbekannte App gilt als gesperrt, solange die Liste gesetzt ist (Wayland); Hinweis `app_blocked` in 12 Sprachen, Audit `dictation_blocked` ohne Text; ADMX/ADML, mobileconfig (`plutil -lint` OK), `policy.example.json`; Tests `policy::tests::blocked_apps_*`; Branch `prerelease`
- [x] **M3.7 `SAYGLYPH_POLICY_FILE` nur noch in Debug-Builds, auch auf macOS** — Release-Builds lesen die Richtlinie nur aus den verwalteten Quellen; `policy.rs::env_override`, THREAT-MODEL T5, DEPLOYMENT, CHANGELOG `### Security`; Branch `prerelease` 5293313

## M4 · Kommandozeile und MCP · Gewicht 7 · erfüllt: 7
- [x] **M4.1 CLI mit 14 Befehlen und `--json`** — `crates/cli`, `sayglyph doctor` grün
- [x] **M4.2 MCP-Server ohne Mikrofon- und Einfügewerkzeuge** — `crates/cli/src/mcp.rs`, 11 Werkzeuge (seit M2.9: 12), Protokolltests
- [x] **M4.3 `sayglyph listen` ohne App** — Ctrl+C beendet sauber

## M5 · Qualität und Sicherheit · Gewicht 11 · erfüllt: 11
- [x] **M5.1 Unit-Tests** — 39 Tests grün (`cargo test --workspace`), 2026-12-02; Branch `prerelease`: 83 Tests grün, 1 Live-Test übersprungen (`cargo test --workspace --locked` auf macOS)
- [x] **M5.2 Live-End-to-End-Test des Kerns** — `scripts/e2e-live.sh` PASS 2026-12-02 05:10
- [x] **M5.3 Live-Test der App** — siehe M2.5
- [x] **M5.4 fmt, clippy `-D warnings`, svelte-check ohne Warnung** — 2026-12-02
- [x] **M5.5 `cargo audit` ohne Schwachstelle** — 10 Hinweise „unmaintained“ dokumentiert in `.cargo/audit.toml`
- [x] **M5.6 Bedrohungsmodell (STRIDE)** — `docs/THREAT-MODEL.md`
- [x] **M5.7 CI auf GitHub einmal grün** — Lauf 46907657561 (macOS, Windows, Ubuntu, Audit, App-Bündel) grün, 2026-12-02
- [x] **M5.8 `reuse lint` grün** — REUSE-Workflow auf main grün seit dem ersten Push, 2026-12-02

## M6 · Verteilung · Gewicht 10 · erfüllt: 10
- [x] **M6.1 Build von `Sayglyph.app` und `.dmg`** — `scripts/build-app.sh`, 49 MB App, 19 MB dmg, ad hoc signiert
- [x] **M6.2 Notarisierungsskript** — `scripts/notarize.sh` (Keychain-Profil, kein Passwort im Repo)
- [x] **M6.3 Developer-ID-Signatur und Notarisierung** — DMG v0.2.0 mit Developer ID signiert, Notarisierung Accepted (9ff07505-853e-4608-a532-bc14dc38f126), gestapelt; `spctl`: Notarized Developer ID
- [x] **M6.4 GitHub-Repo anlegen und pushen** — https://github.com/DamienDrash/sayglyph öffentlich seit 2026-12-02 (Damiens Auftrag vom 2026-12-02 nach der Funktionsbewertung)
- [x] **M6.5 Erste Version taggen und veröffentlichen** — v0.2.0 veröffentlicht: https://github.com/DamienDrash/sayglyph/releases/tag/v0.2.0 (DMG, NSIS, MSI, deb, rpm, AppImage, SHA256SUMS)

## M7 · Windows und Linux · Gewicht 7 · erfüllt: 5,8
- [x] **M7.1 Kern: Tastenhaken, Einfügen, Kontext, Töne, Richtlinie für Windows und Linux** — 75d2a5c (Windows: Low-Level-Hook, Strg+V mit Zwischenablage-Sicherung, UI Automation für Passwortfelder, Registry-Richtlinie; Linux: XInput2/X11, GlobalShortcuts-Portal auf Wayland, wtype/ydotool/RemoteDesktop-Portal, root-eigene `/etc/sayglyph/policy.json`)
- [x] **M7.2 App und Oberfläche: Overlay, Rechte, Tray-Sprache, Sidecars, Plattformtexte in 12 Sprachen** — 2883251, b97e946
- [x] **M7.3 Pakete und Richtlinienvorlagen: NSIS/MSI, deb/rpm/AppImage, ADMX/ADML, Linux-Beispiel** — 6234393, 5eb2782
- [x] **M7.4 CI-Matrix macOS/Linux/Windows und Release-Workflow angelegt** — 7647986 (`.github/workflows/ci.yml`, `release.yml`, Actions per SHA gepinnt); Doku `docs/PLATFORMS.md` c76291f; zusammengeführt in main 080d9c1
- [~] **M7.5 Linux-Build und Tests in einer Lima-VM** ⚙ — laut Port-Sitzung grün; Protokoll liegt nicht im Repo, Beleg nachtragen
- [x] **M7.6 CI auf allen drei Plattformen einmal grün** — Lauf 46907657561; Release-Lauf 46914150276 baut alle drei Plattformen

## M8 · Nach der Veröffentlichung · Gewicht 4 · erfüllt: 4
Ergebnis der Funktionsbewertung vom 2026-12-02: Der Kern ist vollständig; diese Punkte kommen nach der Veröffentlichung.
- [x] **M8.1 Lernendes Wörterbuch aus Korrekturen** ⚙ — wenn der Nutzer eingefügten Text korrigiert, „gehört als“-Einträge vorschlagen — Beleg: Merge e9d0654: `crates/core/src/learn.rs`, Vorschläge unter Wörterbuch, Richtlinie `LearnFromCorrections`; 15 Tests
- [x] **M8.2 Kontext aus dem fokussierten Feld** ⚙ — Namen und Begriffe aus dem Feld (z. B. der Mail, auf die man antwortet) als Hinweise für Erkennung und Glättung — Beleg: Merge e9d0654: `crates/core/src/hints.rs`, nur Einzelbegriffe, Schutz `pipeline::adds_context_term`, Richtlinie `ContextFromField`; 11 Tests
- [x] **M8.3 Text schon während des Sprechens (Streaming), Parakeet als schnelle Erkennung** ⚙ — Beleg: #12 Live-Text (`crates/core/src/live.rs`, 13 Tests), #14 Parakeet TDT 0.6B v3 als zweite Erkennung (sherpa-onnx gepinnt, Mehrdatei-Modelle, Rückfall auf Whisper), Messungen `docs/research/2026-12-03-parakeet.md`

## M9 · Stabil 1.0 · Gewicht 15 · erfüllt: 14,3
Damiens Entscheidung vom 2026-12-02 abends: erst alles hier, dann umfangreiche automatisierte Handtests; nur wenn alle bestehen, Version v1.0.0 (stable).
- [x] **M9.1 Signierte automatische Updates (Tauri-Updater, eigene Signatur), per MDM-Richtlinie abschaltbar** ⚙ — Beleg: Merge 5780e98: `tauri-plugin-updater`, Schlüssel E0785705BFF7F8AF in geschützter Umgebung `release`, Richtlinie `UpdatesEnabled`, `docs/RELEASING.md`, `scripts/release-macos.sh`; erstes echtes Update erst ab v1.0.0
- [x] **M9.2 Schnittstellen festgeschrieben (CLI, MCP-Werkzeuge, Richtlinienschlüssel, Einstellungsformat) und getesteter Umstieg 0.2 → 1.0 (Einstellungen, verschlüsselte Datenbank)** ⚙ — Beleg: Merge 37f8ab5: `docs/STABILITY.md`, Vertrags-Snapshots (CLI, MCP, Richtlinien, Einstellungen, DB-Schema), Upgrade-Tests mit Daten aus v0.2.0
- [x] **M9.3 Barrierefreiheit: VoiceOver, NVDA, Orca, vollständig per Tastatur bedienbar** ⚙ — Beleg: Merge dc7cffc: `docs/ACCESSIBILITY.md`, `npm run a11y` (192 axe-Prüfungen, 0 Verstöße, CI-Job), Windows-UIA-Ansagen; VoiceOver-Live-Lauf steht in M9.10
- [x] **M9.4 Bedrohungsmodell um Windows und Linux ergänzt (Hook, Portale, Registry, Richtliniendatei)** ⚙ — Beleg: Merge 37f8ab5: `docs/THREAT-MODEL.md` A9–A10, S3–S4, T13–T18, I9–I17, R3
- [x] **M9.5 Fuzz-Tests: Richtlinien-Parser und Protokoll zum Sprachmodell-Prozess** ⚙ — Beleg: Merge 37f8ab5: `fuzz/` mit 9 Zielen, ~40 Mio. Läufe ohne Fund, `.github/workflows/fuzz.yml`
- [x] **M9.6 OpenSSF Best Practices bis Silber** ⚙👤 — Beleg: https://www.bestpractices.dev/projects/17437 Passing 100 %, Silber 100 % (2026-12-03, Formular per Claude in Chrome mit Damiens Anmeldung); Nachfolge in GOVERNANCE.md#continuity; Badge im README
- [x] **M9.7 Dokumentation: Fehlerbehebung je Plattform und FAQ** ⚙ — Beleg: Merge 37f8ab5: `docs/TROUBLESHOOTING.md`, `docs/FAQ.md`
- [x] **M9.8 Dauertest (Stunden, Ruhezustand, Monitor- und Mikrofonwechsel, Layoutwechsel) ohne Speicherzuwachs; Hauptthread-Aufrufe geprüft** ⚙ — Beleg: #18: 2 h, 1198 Diktate ohne Fehler, Footprint 585,3 → 586,9 MiB, Threads und Dateideskriptoren konstant (`docs/research/2026-12-03-soak.md`); Mikrofonverlust, Wiederaufnahme des Tastenhörers, 25 Befehle vom Hauptthread genommen; Ruhezustand, Monitore und Mikrofon abziehen als Handschritte in `docs/research/2026-12-03-handtests-1.0.md`
- [~] **M9.9 Leistung auf Windows und Linux: Vulkan-Builds oder kleineres Standardmodell, Messziel ≤ 2 s vom Loslassen bis Text** ⚙ — Beleg: #12 CPU-Standards (Whisper Small Q5, Aufräumen nach Regeln, halbe Kerne): ~2 s auf 4 Kernen (M1-Ersatzmessung, `docs/research/2026-12-02-latency.md`); x86-Laptop noch nicht gemessen; Vulkan als Selbstbau-Anleitung (#13), Paket nach 1.0
- [x] **M9.10 Umfangreiche automatisierte Handtests bestanden** ⚙ — Beleg: #20, `docs/research/2026-12-03-handtests-1.0-results.md`: 13 bestanden, 6 teilweise, 3 Fehler gefunden (Verlaufssuche, großes Wörterbuch, Zurücksetzen mit `SAYGLYPH_DB_KEY`) und behoben; 237 Tests grün. Rund 30 Schritte brauchen Hardware oder eine Person (Mikrofon abziehen, Ruhezustand, Sperre, Berechtigungen, Monitore, Windows/Linux) und sind dort als offene Handschritte gelistet; Damien „Mach weiter“ am 2026-12-03
- [x] **M9.11 Version v1.0.0 (stable) veröffentlicht** ⚙ — Beleg: Release v1.0.0 vom 2026-12-03 (Freigabe Damien in der Umgebung `release`): notarisiertes DMG, Windows/Linux mit Build-Herkunft, `latest.json` mit allen vier Updater-Einträgen, SHA256SUMS geprüft; Homebrew-Tap und Scoop-Bucket auf 1.0.0, Container über den Release-Workflow

## Nach 1.0 (ungewichtet, Damien 2026-12-07)
- [x] **China: Modell-Download aus Festland-China** — Beleg: #28, Quelle Hugging Face (Standard) / ModelScope / eigener Spiegel, Richtlinien `ModelSource`/`ModelMirrorUrl`, 9 von 10 Modellen auf ModelScope bytegleich (ohne Parakeet), `docs/research/2026-12-07-china-model-mirror.md`; ausgeliefert mit v1.1.0. Damien 2026-12-07: ModelScope als eingebaute Quelle ok, private Whisper-Kopie ok (offizielle Kopie später), Standard bleibt Hugging Face
- [x] **Chinesische Launch-Texte übernommen** — `docs/distribution/zh-CN/sayglyph.md` (Entwürfe, Veröffentlichung nur durch Damien)
- [x] **README.zh-CN.md mit Sprachumschalter** — Beleg: #27, `docs/TRANSLATIONS.md`, `scripts/check-translations.py` mit CI-Workflow
- [ ] **Offizielle Sayglyph-Kopie der Whisper-Modelle auf ModelScope** — statt der Kopie eines privaten Nutzers; braucht Damiens ModelScope-Konto
- [ ] **AUR `sayglyph-bin`** — wartet, bis AUR die Registrierung wieder öffnet

## Ideen nach v0.1 (aus der Marktrecherche, nicht gewichtet)
- Handtests auf echten Windows- und Linux-Desktops (X11, Wayland GNOME/KDE): nice to have, Nutzer bestätigen sie mit der Zeit (Damien 2026-12-02)
- Gegenlesen der Übersetzungen durch Muttersprachler: nicht nötig, „passt so“ (Damien 2026-12-02)
- Nach 1.0: ein Windows/Linux-Paket, das die Grafikkarte (Vulkan) nutzt, wenn eine da ist, sonst den Prozessor; bis dahin Anleitung zum Selbstbauen in docs/PLATFORMS.md#gpu-builds (Damien 2026-12-03)
- Weitere UI-Sprachen (z. B. Italienisch, Japanisch)
- Homebrew-Cask, MCP-Registry-Eintrag, `.mcpb`-Paket für Claude Desktop

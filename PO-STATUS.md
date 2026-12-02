# PO-STATUS · Sayglyph

**Phase:** 3 (veröffentlicht, Reichweite)
**Fortschritt:** 93,5 % (belegt, siehe ROADMAP.md)
**Version:** 0.2.0, veröffentlicht 2026-12-02: https://github.com/DamienDrash/sayglyph/releases/tag/v0.2.0
**Reifegrad:** beta auf macOS, alpha auf Windows und Linux
**Vertrieb:** GitHub-Release (DMG signiert und notarisiert; Windows unsigniert); Homebrew-Tap `damiendrash/tap/sayglyph`, Scoop-Bucket, MCP Registry live; winget-PR #495280 und 12 Listen-Einreichungen offen (Liste: `~/.local/state/sayglyph/RESULT.md`)
**Plattformen:** macOS 13+ auf Apple silicon (beta); Windows 10/11 und Linux X11/Wayland (alpha, neu)

Nachtrag 2026-12-02 nachmittags: **Veröffentlicht.** Repo öffentlich, Autorenadresse in der ganzen Historie auf Damiens GitHub-noreply-Adresse umgeschrieben (seine Entscheidung), Geheimnis-Scan (gitleaks, trufflehog) ohne Befund. CI auf macOS, Windows und Linux grün (Lauf 46907657561), Release-Lauf 46914150276 baut alle Pakete; DMG lokal mit Developer ID signiert, notarisiert (Accepted) und als Release-Datei ersetzt, `SHA256SUMS` und `.sha256` passend. Handtest M2.6 mit Damien bestanden.

Stand 2026-12-02 morgens: Sayglyph ist als vollständige App gebaut und live getestet. Die gebündelte `Sayglyph.app` hat im Live-Test eine deutsche Testsprache per synthetischem Fn-Druck aufgenommen, erkannt, bereinigt (Füllwörter weg, Selbstkorrektur aufgelöst, „Seigliff“ → „Sayglyph“, Textbaustein eingesetzt) und in TextEdit eingefügt: 2,5 s vom Loslassen bis zum Text. Verlauf, Statistik und Audit-Log werden geschrieben, das Beenden ist sauber. Offen ist nur, was Damien selbst tun muss: echtes Mikrofon freigeben und testen, signieren, pushen.

Nachtrag 2026-12-02 vormittags: Das Diktier-Kürzel ist frei wählbar (Fn bleibt Standard), die Oberfläche gibt es in 12 Sprachen inklusive Arabisch von rechts nach links und Bulgarisch. Live-Tests mit fn, rechter ⌥ und ⌃⇧Leertaste sowie der App-Test sind grün.

Nachtrag 2026-12-02, Port und Vorbereitung der Veröffentlichung: **Windows und Linux sind portiert** (M7, Commits 75d2a5c … 5eb2782, in main seit 080d9c1): rechte Strg halten zum Diktieren, rechte Strg+Umschalt für den Befehlsmodus, auf Wayland Strg+Umschalt+Leertaste über das GlobalShortcuts-Portal; Pakete NSIS/MSI, deb/rpm/AppImage; Richtlinie per Gruppenrichtlinie bzw. `/etc/sayglyph/policy.json`. Linux-Tests in einer Lima-VM laut Port-Sitzung grün, CI auf allen drei Plattformen steht aus (läuft erst nach dem Push). Auf echten Windows- und Linux-Desktops ist noch nicht von Hand getestet; README und Vergleich nennen beides deshalb „beta“. Vor der Veröffentlichung auf Branch `prerelease` (nicht zusammengeführt): `SAYGLYPH_POLICY_FILE` gilt auch auf macOS nur noch in Debug-Builds, „Ohne Glättung einfügen“ (M2.9), Richtlinienschlüssel `BlockedApps` (M3.6), README mit den Plattformfakten; fmt, clippy, 83 Tests, svelte-check und Frontend-Build grün auf macOS.

## Freigaben und Entscheidungen

- 2026-12-02: **Linux- und Windows-Port, README neu mit animierten Abläufen, Funktionsbewertung, dann öffentliches Repo, Push und Einträge in alle sinnvollen Listen; Vergleich mit anderen Tools inkl. Preis** — Damien (beantwortet die früheren Fragen 1 und 2 zu Push und Signatur: öffentlich; Developer ID wie bei 404ME und Ferris IDEA).
- 2026-12-02: **Commit-Adresse ist die GitHub-noreply-Adresse**, die Historie wurde vor dem Push umgeschrieben — Damien.
- 2026-12-02: **Projektname Sayglyph** — Damien.
- 2026-12-02: **Generalvollmacht über Nacht**: production-ready Enterprise-Lösung statt MVP, nur lokales Git, „wenn es fertig ist soll es remote gepusht werden, aber jetzt noch nicht“; README nach iphone-mcp, Ferris IDEA und 404ME; Oberfläche nach 404ME; Recherche für UI und Funktionen erwünscht — Damien.
- 2026-12-02: **Lizenz MIT OR Apache-2.0** wie bei 404ME — im Rahmen der Generalvollmacht entschieden (beantwortet die frühere Frage 1); Damien kann sie vor dem ersten Push ändern.
- 2026-12-02: **Eigener Neubau statt Teile aus Handy** — im Rahmen der Generalvollmacht (frühere Frage 3); Handy, VoiceInk und superwhisper nur als Ideengeber.
- 2026-12-02: **Fn bleibt Standard, Kürzel in den Einstellungen änderbar, nach Apples Regeln** — Damien (beantwortet die frühere Frage 3). Umgesetzt: Vorschläge und eigene Aufnahme; abgelehnt werden von macOS belegte Kürzel (⌘Leertaste, ⌃Leertaste, ⌃⌥Leertaste, ⌘Tab, Bildschirmfotos, Sperren …), ⌘ mit Buchstabe, Esc/Return/Tab/Feststelltaste; ⌥-only-Kürzel gehen, weil Sayglyph per Event Tap statt RegisterEventHotKey hört (macOS 15 sperrt nur Letzteres).
- 2026-12-02: **Oberfläche in den 10 meistgesprochenen Sprachen plus Bulgarisch** — Damien (beantwortet die frühere Frage 4). Umgesetzt: en, zh, hi, es, ar (rechts nach links), fr, bn, pt, ru, id, de, bg; Menüleiste folgt der App-Sprache.
- 2026-12-02: **Windows-Builds bleiben vorerst unsigniert** — Damien. SmartScreen warnt beim ersten Start; README und `docs/PLATFORMS.md` erklären „Weitere Informationen → Trotzdem ausführen“ und den Abgleich mit `SHA256SUMS`.
- 2026-12-02: **Funktionsbewertung: Der Kern ist vollständig**; lernendes Wörterbuch, Kontext aus dem fokussierten Feld, Text beim Sprechen (mit Parakeet), Muttersprachler-Review der PC-Texte und Handtests auf echten Windows- und Linux-Desktops kommen nach der Veröffentlichung (M8) — Bewertung im Rahmen der Generalvollmacht.
- 2026-12-02: **`SAYGLYPH_POLICY_FILE` nur in Debug-Builds, auf allen Plattformen** — Agent nach „Sicherheit zuerst“: sonst könnte ein Nutzer auf dem Mac die Richtlinie der Organisation mit einer eigenen Datei ersetzen.
- 2026-12-02: **`BlockedApps` sperrt im Zweifel**: Solange die Liste gesetzt ist, gilt eine App, die Sayglyph nicht erkennen kann, als gesperrt; auf Wayland (kein fokussiertes Fenster erkennbar) ist Diktieren mit Sperrliste deshalb ganz aus. Text für eine gesperrte App wird verworfen, nicht in die Zwischenablage gelegt — Agent nach „Sicherheit zuerst“; Damien kann es lockern.
- 2026-12-02: **„Ohne Glättung einfügen“ fügt an der Einfügemarke ein und ersetzt die Auswahl**, statt den zuletzt eingefügten Text selbst zurückzumarkieren (das wäre je App unzuverlässig); der Hinweis sagt, dass man den geglätteten Text vorher markiert. Rohtext = Erkennung plus Wörterbuch-Schreibweisen, ohne Textbausteine und Sprachmodell — Agent.
- 2026-12-02: **Bereinigungsmodell Qwen3 4B in eigenem Prozess**, Qwen2.5 1.5B als schnelle Wahl für 8-GB-Macs — Agent, belegt durch Messung (0,9–1,3 s).

## Wartet auf dich

1. **Container-Paket öffentlich schalten (einmal):** Der Registry-Eintrag `io.github.DamienDrash/sayglyph` ist schon live, das Image aber noch privat. github.com/users/DamienDrash/packages/container/sayglyph → Package settings → Change visibility → Public. Danach trägt der Container-Workflow den MCP-Server in die offizielle MCP Registry ein (falls der erste Lauf scheiterte: `gh workflow run container.yml -R DamienDrash/sayglyph -f tag=v0.2.0 -f publish=true`).
2. **Glama:** auf glama.ai/mcp/servers mit GitHub anmelden, „Add server“ → `DamienDrash/sayglyph`. Voraussetzung für den Eintrag in punkpeye/awesome-mcp-servers (99k ★).
3. **Web-Verzeichnisse mit Anmeldung:** LobeHub (MCP), AlternativeTo (als Alternative zu Wispr Flow, Superwhisper, MacWhisper, Dragon), openalternative.co, opensourcealternative.to. Texte liegen bereit.
4. **Launch-Posts (nur Entwürfe, posten nur du):** Show HN, r/macapps, r/LocalLLaMA, Product Hunt. Entwürfe am Ende von `~/.local/state/sayglyph/LISTINGS.md`.
6. **winget-CLA:** Im PR https://github.com/microsoft/winget-pkgs/pull/495280 fragt Microsofts Bot nach der Contributor License Agreement; zustimmen kannst nur du (`@microsoft-github-policy-service agree` als Kommentar).
5. **Handtest auf echtem Windows- und Linux-Desktop (M8.5)**, wenn du Zeit hast.

## Offene Fragen

1. **Sollen Muttersprachler die neuen Übersetzungen gegenlesen, bevor wir veröffentlichen?** Die 10 neuen Sprachen sind maschinell übersetzt und vollständig geprüft (Schlüssel, Platzhalter, Pluralformen), aber nicht von Muttersprachlern gelesen; das gilt auch für die neuen PC-Texte (Abschnitte `pc`, `windows`, `linux`) und die Texte zu „Ohne Glättung einfügen“ und `BlockedApps`. Geplant als M8.4 nach der Veröffentlichung. Unsicher sind vor allem die macOS-Namen der Option „🌐-Taste drücken für“ / „Keine Aktion“ in zh, hi, es, ar, ru und alle Hindi-Begriffe. *Default:* Veröffentlichung ohne Gegenlesen, Korrekturen über Issues; Hindi und Arabisch zuerst prüfen lassen, falls du jemanden hast.

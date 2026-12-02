# PO-STATUS · Sayglyph

**Phase:** 2 (Umsetzung)
**Fortschritt:** 79,6 % (belegt, siehe ROADMAP.md; Gewichte wegen des Ports neu verteilt)
**Version:** 0.1.0 (nicht veröffentlicht, nur lokales Git)
**Reifegrad:** alpha
**Vertrieb:** in Entwicklung
**Plattformen:** macOS 13+ auf Apple silicon (alpha); Windows 10/11 und Linux X11/Wayland (beta, neu)

Stand 2026-12-02 morgens: Sayglyph ist als vollständige App gebaut und live getestet. Die gebündelte `Sayglyph.app` hat im Live-Test eine deutsche Testsprache per synthetischem Fn-Druck aufgenommen, erkannt, bereinigt (Füllwörter weg, Selbstkorrektur aufgelöst, „Seigliff“ → „Sayglyph“, Textbaustein eingesetzt) und in TextEdit eingefügt: 2,5 s vom Loslassen bis zum Text. Verlauf, Statistik und Audit-Log werden geschrieben, das Beenden ist sauber. Offen ist nur, was Damien selbst tun muss: echtes Mikrofon freigeben und testen, signieren, pushen.

Nachtrag 2026-12-02 vormittags: Das Diktier-Kürzel ist frei wählbar (Fn bleibt Standard), die Oberfläche gibt es in 12 Sprachen inklusive Arabisch von rechts nach links und Bulgarisch. Live-Tests mit fn, rechter ⌥ und ⌃⇧Leertaste sowie der App-Test sind grün.

Nachtrag 2026-12-02, Port und Vorbereitung der Veröffentlichung: **Windows und Linux sind portiert** (M7, Commits 75d2a5c … 5eb2782, in main seit 080d9c1): rechte Strg halten zum Diktieren, rechte Strg+Umschalt für den Befehlsmodus, auf Wayland Strg+Umschalt+Leertaste über das GlobalShortcuts-Portal; Pakete NSIS/MSI, deb/rpm/AppImage; Richtlinie per Gruppenrichtlinie bzw. `/etc/sayglyph/policy.json`. Linux-Tests in einer Lima-VM laut Port-Sitzung grün, CI auf allen drei Plattformen steht aus (läuft erst nach dem Push). Auf echten Windows- und Linux-Desktops ist noch nicht von Hand getestet; README und Vergleich nennen beides deshalb „beta“. Vor der Veröffentlichung auf Branch `prerelease` (nicht zusammengeführt): `SAYGLYPH_POLICY_FILE` gilt auch auf macOS nur noch in Debug-Builds, „Ohne Glättung einfügen“ (M2.9), Richtlinienschlüssel `BlockedApps` (M3.6), README mit den Plattformfakten; fmt, clippy, 83 Tests, svelte-check und Frontend-Build grün auf macOS.

## Freigaben und Entscheidungen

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

1. **Handtest mit echtem Mikrofon (M2.6), etwa 5 Minuten:** `open ~/Projects/sayglyph/target/release/bundle/dmg/Sayglyph_0.1.0_aarch64.dmg`, App nach /Applications ziehen und starten. Die Einrichtung fragt nach Mikrofon, Eingabeüberwachung und Bedienungshilfen. Falls die Fn-Taste den Emoji-Picker öffnet: Systemeinstellungen → Tastatur → „🌐-Taste drücken für“ → „Keine Aktion“. Dann in Notizen Fn halten, sprechen, loslassen; einmal mit Selbstkorrektur, einmal freihändig (zweimal Fn), einmal Befehlsmodus (Text markieren, Fn+⌃, „mach das förmlicher“). Danach unter Einstellungen → Diktat → „Aufnehmen…“ ein eigenes Kürzel (z. B. ⌃⇧Leertaste) setzen und einmal damit diktieren. Neu (nach dem Zusammenführen von `prerelease` und `scripts/build-app.sh`): nach einem Diktat den eingefügten Text markieren und in der Menüleiste „Letztes Diktat ohne Glättung einfügen“ wählen – der Rohtext ersetzt die Markierung.
2. **Branch `prerelease` ansehen und zusammenführen:** `git -C ~/Projects/sayglyph log main..prerelease`; Worktree `~/Projects/_worktrees/sayglyph-prerelease`.
3. **Push freigeben (GO-1):** Siehe Frage 1. Danach läuft das CI erstmals auf macOS, Linux und Windows (M7.6).
4. **Signieren und notarisieren (M6.3):** Siehe Frage 2.

## Offene Fragen

1. **Soll ich das Repo jetzt auf GitHub anlegen und pushen, privat oder öffentlich?** Alle Commits liegen lokal in `~/Projects/sayglyph`, nichts ist gepusht. Nach dem Push läuft das vorbereitete CI (macOS-Runner) zum ersten Mal. *Default:* privates Repo `DamienDrash/sayglyph` nach deinem Handtest, öffentlich mit der ersten signierten Version.
2. **Mit welchem Zertifikat signieren?** `scripts/build-app.sh` signiert mit `SAYGLYPH_SIGN_IDENTITY`, `scripts/notarize.sh` nutzt ein notarytool-Profil `sayglyph-notary`, das du einmal mit `xcrun notarytool store-credentials` anlegst (Passwort bleibt im Schlüsselbund). *Default:* dein vorhandenes Developer-ID-Zertifikat wie bei 404ME und Ferris IDEA.
3. **Sollen Muttersprachler die neuen Übersetzungen gegenlesen, bevor wir veröffentlichen?** Die 10 neuen Sprachen sind maschinell übersetzt und vollständig geprüft (Schlüssel, Platzhalter, Pluralformen), aber nicht von Muttersprachlern gelesen; das gilt auch für die neuen PC-Texte (Abschnitte `pc`, `windows`, `linux`) und die Texte zu „Ohne Glättung einfügen“ und `BlockedApps`. Geplant als M8.4 nach der Veröffentlichung. Unsicher sind vor allem die macOS-Namen der Option „🌐-Taste drücken für“ / „Keine Aktion“ in zh, hi, es, ar, ru und alle Hindi-Begriffe. *Default:* Veröffentlichung ohne Gegenlesen, Korrekturen über Issues; Hindi und Arabisch zuerst prüfen lassen, falls du jemanden hast.

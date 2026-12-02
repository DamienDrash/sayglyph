# PO-STATUS · Sayglyph

**Phase:** 2 (Umsetzung)
**Fortschritt:** 84,0 % (belegt, siehe ROADMAP.md)
**Version:** 0.1.0 (nicht veröffentlicht, nur lokales Git)
**Reifegrad:** alpha
**Vertrieb:** in Entwicklung
**Plattformen:** macOS 13+ auf Apple silicon

Stand 2026-12-02 morgens: Sayglyph ist als vollständige App gebaut und live getestet. Die gebündelte `Sayglyph.app` hat im Live-Test eine deutsche Testsprache per synthetischem Fn-Druck aufgenommen, erkannt, bereinigt (Füllwörter weg, Selbstkorrektur aufgelöst, „Seigliff“ → „Sayglyph“, Textbaustein eingesetzt) und in TextEdit eingefügt: 2,5 s vom Loslassen bis zum Text. Verlauf, Statistik und Audit-Log werden geschrieben, das Beenden ist sauber. Offen ist nur, was Damien selbst tun muss: echtes Mikrofon freigeben und testen, signieren, pushen.

## Freigaben und Entscheidungen

- 2026-12-02: **Projektname Sayglyph** — Damien.
- 2026-12-02: **Generalvollmacht über Nacht**: production-ready Enterprise-Lösung statt MVP, nur lokales Git, „wenn es fertig ist soll es remote gepusht werden, aber jetzt noch nicht“; README nach iphone-mcp, Ferris IDEA und 404ME; Oberfläche nach 404ME; Recherche für UI und Funktionen erwünscht — Damien.
- 2026-12-02: **Lizenz MIT OR Apache-2.0** wie bei 404ME — im Rahmen der Generalvollmacht entschieden (beantwortet die frühere Frage 1); Damien kann sie vor dem ersten Push ändern.
- 2026-12-02: **Eigener Neubau statt Teile aus Handy** — im Rahmen der Generalvollmacht (frühere Frage 3); Handy, VoiceInk und superwhisper nur als Ideengeber.
- 2026-12-02: **Bereinigungsmodell Qwen3 4B in eigenem Prozess**, Qwen2.5 1.5B als schnelle Wahl für 8-GB-Macs — Agent, belegt durch Messung (0,9–1,3 s).

## Wartet auf dich

1. **Handtest mit echtem Mikrofon (M2.6), etwa 5 Minuten:** `open ~/Projects/sayglyph/target/release/bundle/dmg/Sayglyph_0.1.0_aarch64.dmg`, App nach /Applications ziehen und starten. Die Einrichtung fragt nach Mikrofon, Eingabeüberwachung und Bedienungshilfen. Falls die Fn-Taste den Emoji-Picker öffnet: Systemeinstellungen → Tastatur → „🌐-Taste drücken für“ → „Keine Aktion“. Dann in Notizen Fn halten, sprechen, loslassen; einmal mit Selbstkorrektur, einmal freihändig (zweimal Fn), einmal Befehlsmodus (Text markieren, Fn+⌃, „mach das förmlicher“).
2. **Push freigeben (GO-1):** Siehe Frage 1.
3. **Signieren und notarisieren (M6.3):** Siehe Frage 2.

## Offene Fragen

1. **Soll ich das Repo jetzt auf GitHub anlegen und pushen, privat oder öffentlich?** Alle Commits liegen lokal in `~/Projects/sayglyph`, nichts ist gepusht. Nach dem Push läuft das vorbereitete CI (macOS-Runner) zum ersten Mal. *Default:* privates Repo `DamienDrash/sayglyph` nach deinem Handtest, öffentlich mit der ersten signierten Version.
2. **Mit welchem Zertifikat signieren?** `scripts/build-app.sh` signiert mit `SAYGLYPH_SIGN_IDENTITY`, `scripts/notarize.sh` nutzt ein notarytool-Profil `sayglyph-notary`, das du einmal mit `xcrun notarytool store-credentials` anlegst (Passwort bleibt im Schlüsselbund). *Default:* dein vorhandenes Developer-ID-Zertifikat wie bei 404ME und Ferris IDEA.
3. **Bleibt Fn die Standardtaste?** Fn ist wie bei Wispr Flow die bequemste Taste, kollidiert aber mit der macOS-Voreinstellung (Emoji/Diktat); die Einrichtung erklärt die Umstellung. *Default:* Fn bleibt, rechte ⌥-Taste als dokumentierte Alternative.
4. **Weitere Sprachen für die Oberfläche?** Jetzt Englisch und Deutsch; die Erkennung kann 99 Sprachen. *Default:* FR, ES, IT nach v0.1, wie bei 404ME.

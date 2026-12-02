# PO-Status · Sayglyph

Stand 2026-12-02: Projekt angelegt, MVP gebaut. Lokale Erkennung mit whisper.cpp läuft auf dem Mac (7,1 s deutsche Testsprache in 0,8–1,6 s, Modell `large-v3-turbo-q5`, SHA-256 geprüft). Die Menüleisten-App mit Fn-Taste und Einfügen baut und lässt sich als `Sayglyph.app` bündeln, ist aber noch nicht von Hand getestet: dafür braucht es die drei Rechte und einen echten Fn-Druck. Nur lokales Git, kein Remote.

## Freigaben
- **Entscheidung** Projektname Sayglyph — Damien, 2026-12-02.

## Offene Fragen
1. **Unter welcher Lizenz soll Sayglyph stehen?** *Default:* bis zur Entscheidung keine Lizenzdatei, Repo privat.
2. **Soll das Repo auf GitHub (privat) angelegt werden?** *Default:* privates Repo `DamienDrash/sayglyph`, öffentlich erst mit GO-1.
3. **Eigener Neubau oder Teile aus Handy (Open Source, Rust/Tauri) übernehmen?** *Default:* eigener Neubau wie begonnen, Handy nur als Ideengeber.

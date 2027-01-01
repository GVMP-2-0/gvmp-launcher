# Zum GVMP Launcher beitragen

## Fehler melden

Beschreibe in einem [Issue](https://github.com/GVMP-2-0/gvmp-launcher/issues) die Schritte zum Fehler, das erwartete Ergebnis und was stattdessen passiert ist. Nenne die Launcher-Version oben links im Fenster, deine Windows-Version und bei Problemen mit GTA V den verwendeten Store.

Unter **Einstellungen → Diagnose kopieren** kannst du einen kurzen Bericht erstellen. Prüfe Text und Screenshots vor dem Hochladen auf persönliche Daten. Lass vollständige Logdateien, Pfade, Konto-IDs und Zugangsdaten weg.

Für Fragen zu deinem Spielkonto gibt es den [GVMP-Support](https://gvmp.de/ticket). Bitte melde [Sicherheitsprobleme vertraulich](SECURITY.md).

## Lokal entwickeln

Benötigt werden Node.js 22 ab 22.13 oder Node.js ab 24, npm und Rust ab 1.90. Für das native Fenster gelten zusätzlich die [Tauri-Voraussetzungen für Windows](https://v2.tauri.app/start/prerequisites/).

```sh
npm ci
npm run dev
```

Der Browser unter [localhost:1420](http://localhost:1420) nutzt Beispieldaten. Über `?scenario=` kannst du unter anderem `fresh`, `ready`, `voice-update`, `voice-unknown`, `join-failed`, `discord-close-failed`, `check-failed` und `rejoin` öffnen. Die verfügbaren Szenarien stehen in [mock-backend.ts](src/lib/mock-backend.ts). Das native Windows-Fenster startest du mit `npm run tauri -- dev`.

Die React-Oberfläche liegt in [src](src), die Prüfungen und Startlogik in [crates/core](crates/core). [src-tauri](src-tauri) verbindet beide mit dem Windows-Fenster und übernimmt die Launcher-Updates.

## Änderungen prüfen

```sh
node scripts/check-version.mjs
npm run lint
npm test
npm run build
npx playwright install chromium --only-shell
npm run test:ui
cargo fmt --all --check
cargo clippy --locked -p gvmp-launcher-core --all-targets -- -D warnings
cargo test --locked -p gvmp-launcher-core
```

Unter Windows prüfen `cargo clippy --locked --workspace --all-targets -- -D warnings` und `cargo test --locked --workspace` zusätzlich die Tauri-Anwendung. Mit `cargo run --locked -p gvmp-launcher-core --example check` kannst du die lokale Erkennung prüfen. Für einen echten Spielbeitritt gilt der [Testablauf für Windows](docs/testing.md).

## Windows-Build

Unter Windows erzeugt `npm run tauri -- build --ci -- --locked` die Datei `target/release/gvmp-launcher.exe`. Unter Linux baut `scripts/build-windows.sh` mit Docker und cargo-xwin die Datei `target/GVMP-Launcher.exe`. Die Oberfläche ist jeweils in der EXE enthalten.

## Pull Request einreichen

1. Erstelle in deinem Fork einen Branch für deine Änderung.
2. Ergänze bei einer Fehlerkorrektur möglichst einen Test, der das Problem zeigt.
3. Beschreibe im Pull Request gegen `main`, was sich ändert und welche Prüfungen du ausgeführt hast. Für Änderungen an der Oberfläche hilft ein Screenshot mit Beispieldaten.
4. Prüfe vor dem Commit die vorgemerkten Dateien. Build-Ausgaben und private Schlüssel gehören nicht ins Repository.

Die [Release-Anleitung](docs/releasing.md) beschreibt, wie das Projektteam Versionen und Tags vorbereitet. Für einen Beitrag brauchst du keine Release-Schlüssel. Wenn du einen eigenen Launcher veröffentlichst, beachte die [Hinweise zu Marken, Bildern und Bibliotheken](THIRD_PARTY.md) und verwende eigene Update-Adressen und Signaturschlüssel.

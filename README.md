# GVMP Launcher

Der Windows-Launcher für den [GVMP](https://gvmp.de)-Server prüft deine Installation, hilft beim Einrichten von FiveM, Discord und TeamSpeak und verbindet dich mit einem Klick mit dem Spiel.

![GVMP Launcher mit eingerichteten Komponenten und Beispieldaten](docs/screenshot.png)

## Erste Schritte

1. Starte `GVMP-Launcher.exe` aus einem Ordner, in dem du Dateien speichern darfst. Der Launcher selbst braucht keine Installation. Beim ersten Start kannst du ein Desktop-Symbol anlegen.
2. Prüfe die fünf Komponenten im Fenster. Fehlende Programme kannst du direkt über die jeweilige Karte einrichten. Bestätige die Installation im Fenster des Herstellers.
3. Melde dich in Discord an und aktiviere GVMP-Voice in TeamSpeak 3. Klicke auf **Spielen**. Der Launcher startet fehlende Anwendungen und öffnet die Serververbindung über FiveM.

Du brauchst Windows 10 oder 11 auf einem x64-PC und **GTA V Legacy**. Bei einer reinen Enhanced-Installation musst du Legacy zusätzlich über deinen Store installieren. Fehlt die WebView2 Runtime, bietet der Launcher die Einrichtung über Microsoft an.

| Komponente | Was der Launcher prüft |
|---|---|
| GTA V Legacy | Eigene Ordnerwahl, FiveM-Konfiguration, Steam, Rockstar Games Launcher und Epic Games |
| FiveM | Installation, Windows-Verknüpfung für `fivem://` und die für GVMP benötigten Starteinstellungen |
| TeamSpeak 3 | 64-Bit-Client in der Registry oder einem bekannten Installationsordner |
| GVMP-Voice | Plugin im TeamSpeak-Profil, bekannte Dateiversion und lokaler Dienst beim Spielstart |
| Discord | Stable, PTB oder Canary sowie der Anmeldestatus, sofern Discord ihn bereitstellt |

## Voice und Konten

Der Launcher bietet **GVMP-Voice 1.3.0** an. Hast du noch 1.2.5 oder 1.2.6-beta-8 installiert, kannst du über **Aktualisieren** wechseln. Der Spielstart bleibt möglich. Für die Anzeige der TeamSpeak-ID und die Prüfung der Serververbindung brauchst du die lokale ID-Abfrage, die ab 1.2.6-beta-2 verfügbar ist.

Beim Installieren oder Aktualisieren vergleicht der Launcher die [aktuelle Plugin-Version](https://cdn.gvmp.de/s/live/ts-plugin/version.json) mit der freigegebenen Version. Stimmen die Angaben überein, lädt er das Paket und prüft dessen SHA-256-Prüfsumme. Die Erkennung einer vorhandenen Installation funktioniert auch ohne Zugriff auf das CDN.

Der Launcher erkennt die in der Konfiguration hinterlegten Originaldateien anhand ihrer SHA-256-Prüfsummen. Eine abweichende Datei wird als „Version unbekannt“ angezeigt. Du entscheidest selbst, ob du das angebotene Paket installierst. Starte TeamSpeak nach einem Plugin-Wechsel neu.

Wenn FiveM dein Discord-Konto nicht erkannt hat, prüfe die Anmeldung in Discord und bestätige eine eventuell offene Anfrage von FiveM. Über die entsprechende Meldung im Launcher kannst du FiveM anschließend neu starten.

## Verbindung und Neustarts

Beim Klick auf **Spielen** liest der Launcher Spiel-Build, EXE-Build, Pure Mode und Speicherpools wie `FragmentStore` aus der `info.json` des GVMP-Servers. Er prüft die Werte und passt bei geschlossenem FiveM die vier zugehörigen Einträge unter `[Game]` in `FiveM.app\CitizenFX.ini` an. Pure Mode bleibt mindestens auf Stufe 1, eine vorhandene Stufe 2 bleibt erhalten.

Fehlt eine gültige Serverantwort, nutzt der Launcher die letzte vollständige Konfiguration aus der laufenden Launcher-Sitzung. Liegt noch keine vor, greift er auf die mitgelieferten GVMP-Werte zurück.

Die Einstellungen bleiben nach Spielende gespeichert. Beim Wechsel zu einem anderen Server kann FiveM sie wieder ändern. Läuft FiveM mit abweichenden Einstellungen, beende es über das Spielmenü und klicke im Launcher auf **Erneut prüfen**. Bei einer automatischen Wiederverbindung nach einem Serverneustart prüft der Launcher die Datei erneut.

Der Launcher öffnet den Server über die Windows-Shell und wertet neue Einträge im lokalen FiveM-Log aus. Bei einem bestimmten Fehler der Ticketanmeldung versucht er es bis zu zweimal erneut. Wenn der Beitritt scheitert, beachte auch die Meldung in FiveM.

**Automatisch neu verbinden** ist bei neuen Profilen ausgeschaltet. Du kannst es in den Einstellungen aktivieren, solange der Launcher nach dem Start geöffnet bleibt. Bei einem erkannten Server-Neustart oder Verbindungsabbruch beginnt ein abbrechbarer Countdown von zehn Sekunden. Anschließend fordert der Launcher FiveM zum Schließen auf. Reagiert das Spiel nicht, kann er erkannte FiveM-Prozesse der Installation beenden. Sobald der Server wieder erreichbar ist, folgt der neue Verbindungsversuch mit einer zufälligen Verzögerung von bis zu 30 Sekunden. Bei einem gewöhnlichen Kick endet die Sitzung.

## Datenschutz und Support

Einstellungen liegen im Windows-Benutzerprofil. Ordnerpfade, Discord-Name und TeamSpeak-ID bleiben zunächst verborgen. Halte die Maus kurz über die Zeile mit dem Ordnersymbol oder die Punkte, um den jeweiligen Wert zu sehen. Mit der Tabulatortaste kannst du ihn ebenfalls einblenden. Die Kontodaten dienen der lokalen Anzeige. Über den Zugang zum Spiel entscheidet der Server.

Unter **Einstellungen → Diagnose kopieren** kannst du einen Bericht für den [Support](https://gvmp.de/ticket) erstellen. Er enthält die Launcher-Version, den Status der Komponenten, bekannte Voice-Versionen, Einstellungen zum Verbindungsaufbau und Fehlercodes. Der Bericht enthält keine Namen, Kontokennungen, Logzeilen oder Dateipfade. Du entscheidest, ob du ihn weitergibst.

## Downloads und Updates

- Die Installer kommen über HTTPS von den in [launcher.config.json](launcher.config.json) zugelassenen Hosts. Der Launcher prüft die Windows-Signatur und den Herausgeber von FiveM, TeamSpeak, Discord und WebView2. Das Voice-Paket muss der hinterlegten SHA-256-Prüfsumme entsprechen.
- Der Launcher prüft beim Start das [Beta-Manifest auf dem GVMP-CDN](https://cdn.gvmp.de/s/live/launcher/beta/latest.json). Dafür brauchst du keinen GitHub-Zugang. Er lädt die EXE der angebotenen Version und prüft die an die Version gebundene Signatur. Wenn die Prüfung fehlschlägt, bleibt die installierte Version nutzbar.
- Nach dem Dateitausch bleibt die vorherige EXE als `.old` erhalten, bis die neue Oberfläche startet. Falls der neue Launcher nicht startet, kannst du nach Beenden aller Launcher-Prozesse die alte Datei wiederherstellen, sofern sie noch vorhanden ist.

## Entwicklung

Benötigt werden Node.js 22 ab 22.13 oder Node.js ab 24, npm und Rust ab 1.90. Für das native Fenster gelten zusätzlich die [Tauri-Voraussetzungen für Windows](https://v2.tauri.app/start/prerequisites/).

```sh
npm ci
npm run dev
```

Der Browser unter [localhost:1420](http://localhost:1420) nutzt Beispieldaten. Über `?scenario=` kannst du unter anderem `fresh`, `ready`, `voice-update`, `voice-unknown`, `join-failed`, `discord-close-failed`, `check-failed` und `rejoin` öffnen. Die verfügbaren Szenarien stehen in [mock-backend.ts](src/lib/mock-backend.ts). Das native Windows-Fenster startest du mit `npm run tauri -- dev`.

### Prüfen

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

### Bauen und veröffentlichen

Unter Windows erzeugt `npm run tauri -- build --ci -- --locked` die Datei `target/release/gvmp-launcher.exe`. Unter Linux baut `scripts/build-windows.sh` mit Docker und cargo-xwin die Datei `target/GVMP-Launcher.exe`. Die Oberfläche ist jeweils in der EXE enthalten.

Mit `npm run release -- "Commit-Nachricht"` kannst du auf `main` die vorgemerkten Änderungen und den Release-Tag signieren und gemeinsam pushen. Das startet die Veröffentlichung im Beta-Kanal. Die [Release-Anleitung](docs/releasing.md) beschreibt Versionswechsel, Prüfungen und Veröffentlichung.

## Lizenz

Für den Quellcode gilt die [MIT-Lizenz](LICENSE). Name, Logo und Bildmaterial sind davon ausgenommen. Hinweise zu den verwendeten Bibliotheken und Medien stehen in [THIRD_PARTY.md](THIRD_PARTY.md).

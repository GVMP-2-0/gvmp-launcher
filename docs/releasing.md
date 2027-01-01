# Release-Ablauf

Der Launcher wird als einzelne Windows-x64-EXE verteilt. **Ein erfolgreicher Release-Workflow für einen Tag `vX.Y.Z` veröffentlicht die Version automatisch im Beta-Kanal.** Der GitHub-Entwurf dient als Archiv. Das Repository kann privat bleiben. Wer den CDN-Link kennt, kann die EXE ohne GitHub-Anmeldung herunterladen.

## Vor dem ersten Release

1. Hinterlege in den GitHub-Actions-Secrets des Repositorys den Upload-Schlüssel als `GVMP_API_KEY`. Er wird nur beim Upload an die GVMP-API benötigt. Beschränke das Erstellen von Release-Tags auf die Personen, die eine Version ausliefern dürfen.
2. Hinterlege den zu `plugins.updater.pubkey` gehörenden privaten Update-Schlüssel als `TAURI_SIGNING_PRIVATE_KEY` und ggf. dessen Passwort als `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Bewahre den privaten Schlüssel außerhalb des Repositorys auf. Für eigene Ableger erzeuge ein eigenes Schlüsselpaar und ändere den öffentlichen Schlüssel vor der ersten Verteilung.
3. Vergleiche `voicePlugin.channel` mit der [Versionsdatei auf dem CDN](https://cdn.gvmp.de/s/live/ts-plugin/version.json). Für `stable` gilt `currentVersion`, für `beta` gilt `currentBetaVersion`. Sind beide identisch, verwende `"beta": null`, damit beide Kanäle dasselbe geprüfte Paket nutzen. Die Versionsdatei enthält keine Prüfsummen. Übernimm die SHA-256-Werte des freigegebenen Pakets und der enthaltenen `GVMP-Voice_win64.dll` in `launcher.config.json`. Verschiebe ersetzte Einträge nach `voicePlugin.previous` und aktualisiere die Tests.
4. Prüfe die [Hinweise zu Fremdanteilen](../THIRD_PARTY.md) und die Freigabe der mitgelieferten Medien für den jeweiligen Verteilungsweg.

Die Tauri-Signatur dient der Prüfung von Launcher-Updates. Windows-Authenticode ist ein separater Schritt und derzeit nicht im Workflow eingerichtet. Wenn die EXE eine Windows-Signatur erhalten soll, signiere sie vor der Erstellung der Tauri-Signatur und der Prüfsumme. Jede spätere Änderung der EXE macht die erzeugten Release-Dateien inkonsistent.

## Version erstellen

Der Launcher liest die Startwerte beim Beitritt und nach einem Serverneustart aus `/info.json` am konfigurierten `server.preconnectEndpoint`. Änderungen innerhalb der unterstützten Werte erfordern keinen Release. Bei einer fehlenden oder ungültigen Antwort verwendet er die letzte gültige Konfiguration der laufenden Sitzung. `server.clientSettings` in `launcher.config.json` liefert die Reserve für den ersten Start. Gleiche diese Werte vor einem Release mit dem Serverteam ab.

| FiveM-Server | Konfiguration im Launcher | Eintrag unter `[Game]` |
|---|---|---|
| `sv_enforceGameBuild` | `gameBuild` | `SavedBuildNumber` |
| `sv_defaultGameBuild` | `defaultBuild` | `DefaultBuild` |
| `sv_pureLevel` | `pureLevel` | `PureLevel` |
| `sv_poolSizesIncrease` | `poolSizesIncrease` | `PoolSizesIncrease` |

Der Server liefert die Werte unter `vars`. Für `sv_poolSizesIncrease` akzeptiert der Launcher ein JSON-Objekt oder dessen Textdarstellung. Ein explizit leerer String oder `{}` entfernt frühere Erhöhungen. Fehlende Pflichtfelder, ungültige Builds, unbekannte Pools oder zu hohe Werte verwerfen die gesamte Antwort. Der Launcher übernimmt keine weiteren INI-Schlüssel. Die [eingebetteten Poolgrenzen](../crates/core/src/config/pool_limits.json) entsprechen den [FiveM-Grenzwerten von Cfx.re](https://gss.cfx-services.net/v1/public/pool-size-limits/fivem). Für neue Pooltypen oder höhere Obergrenzen muss diese Liste aktualisiert werden.

Unter Windows zeigt `cargo run --locked -p gvmp-launcher-core --example check -- --prepare` die bei der Verbindungsvorbereitung gelesenen Werte an. Der Befehl startet kein Spiel und ändert keine INI-Datei.

Erhöhe die Version in `Cargo.toml` unter `[workspace.package]` und in `package.json`. Aktualisiere beide Lockfiles. Führe den [Windows-Test](testing.md) mit dem Release-Kandidaten durch. Merke auf `main` alle zum Release gehörenden Dateien mit `git add` vor und prüfe sie einschließlich der Workflows und der eingebetteten Konfiguration.

Mit einem Befehl kannst du Commit und Tag signieren und gemeinsam an `origin` übertragen. Der Tag ergibt sich aus der Launcher-Version in `package.json`. Ersetze die Beispielnachricht durch eine Beschreibung der Änderung.

```sh
git diff --cached
npm run release -- "Use the live CDN for GVMP-Voice installations"
```

Wenn der Commit bereits vorliegt und der Arbeitsbaum sauber ist, verwende `npm run release` ohne Nachricht. Das Skript prüft die Versionen, den Branch und den Arbeitsbaum. Es nimmt keine Dateien selbst auf. Der atomare Push aktualisiert Branch und Tag gemeinsam. Wird der Push abgelehnt, bleiben Commit und Tag lokal erhalten. Prüfe den Remote-Stand und wiederhole bei einem vorübergehenden Verbindungsfehler nur den angezeigten Push-Befehl.

Du musst vor dem Tag nicht auf die Branch-CI warten. Bei einem gemeinsamen Push können zwei CI-Läufe erscheinen. Der Release prüft den getaggten Stand selbst. Normale Commits und Pull Requests laden keine Version hoch.

Beim Push des Tags startet [Release](../.github/workflows/release.yml) die [CI](../.github/workflows/ci.yml) und den Windows-Release-Build parallel. Erst wenn beide erfolgreich sind, signiert der Job `windows` die EXE mit der App-Version und erzeugt das Manifest. Das in der CI gebaute Testprogramm prüft die fertige Datei mit dem im Launcher hinterlegten öffentlichen Schlüssel.

Die Zwischenstände `windows-unsigned` und `windows-verifier` werden sieben Tage lang aufbewahrt. Verwende für den Teamtest ausschließlich die geprüfte Version aus dem Beta-Kanal. Wenn eine Wiederholung nach Ablauf der Zwischenstände nötig ist, starte auch die zugehörigen Build-Jobs erneut.

Der Windows-Job archiviert `GVMP-Launcher.exe`, `GVMP-Launcher.exe.sig`, `latest.json` und `SHA256SUMS` als Workflow-Artefakt und GitHub-Entwurf. Anschließend prüft der Job `publish-beta` die Prüfsummen und sendet die drei Dateien in einem einzigen Multipart-POST an `https://api.gvmp.de/launcher/release/beta/{version}`. Der Header `gvmp-key` kommt aus dem Upload-Secret.

| Feld | Datei |
|---|---|
| `file` | `GVMP-Launcher.exe` |
| `signature` | `GVMP-Launcher.exe.sig` |
| `manifest` | `latest.json` |

Der Job erwartet HTTP 200 und gleicht `channel`, `version`, `url` und `manifest` mit dem vorgesehenen Release ab. Das [Beta-Manifest](https://cdn.gvmp.de/s/live/launcher/beta/latest.json) enthält für `windows-x86_64` die Signatur und den Download-Link `https://cdn.gvmp.de/s/live/launcher/beta/{version}/GVMP-Launcher.exe`. Der API-Pfad für den Upload bleibt unverändert.

Der Workflow veröffentlicht ausschließlich im Beta-Kanal. Für [Stable](https://cdn.gvmp.de/s/live/launcher/stable/latest.json) gilt dasselbe URL-Schema mit `stable` anstelle von `beta`. Der Kanal des Voice-Plugins ist unabhängig vom Launcher-Kanal.

Bei fehlender Bestätigung prüfe zuerst das Manifest und die bereitgestellte EXE. Ein abgebrochener Request kann serverseitig bereits verarbeitet worden sein. Ist die Veröffentlichung ausgeblieben, kannst du den fehlgeschlagenen Job mit den bereits geprüften Dateien erneut starten, solange das Artefakt verfügbar ist.

## Windows-Abnahme

Verteile 0.1.3 oder eine neuere Version einmal manuell an Tester mit 0.1.2 oder älter. Diese Builds verwenden einen früheren Update-Endpunkt. Ein Redirect des Manifests allein reicht für 0.1.2 nicht aus, da der Launcher auch die EXE-Adresse mit seiner eingebetteten Vorlage vergleicht. Teste danach mit zwei aufeinanderfolgenden Versionen im Beta-Kanal.

1. Starte die ältere EXE in einem beschreibbaren Ordner. Prüfe den Versionswechsel, den automatischen Neustart, die gespeicherten Einstellungen und eine bereits erstellte Desktop-Verknüpfung.
2. Prüfe die Fälle ohne Netzwerk und ohne Schreibrecht. Die vorhandene Version soll weiter starten. Prüfe außerdem, dass der Launcher eine Datei mit unpassender Signatur zurückweist.
3. Rufe das Manifest und die verlinkte EXE ohne GitHub-Anmeldung ab. Vergleiche die SHA-256-Prüfsumme der EXE mit dem archivierten Wert. Prüfe nach dem Update mit einem weiteren Start, dass die Version nicht erneut angeboten wird.

## Wiederherstellung

Scheitert ein Update vor dem Ersetzen der EXE, bleibt die vorhandene Version erhalten. Falls die neue Oberfläche nicht startet, beende den Launcher und prüfe, ob die vorherige EXE mit der Endung `.old` noch vorhanden ist. Sichere die fehlerhafte EXE unter einem anderen Namen und stelle die vorherige Datei unter ihrem ursprünglichen Namen wieder her.

Für eine Korrektur an bereits ausgelieferten Versionen erstelle einen neuen Release mit höherer Versionsnummer und neuer Signatur. Ersetze keine bereits veröffentlichten Dateien eines Tags.

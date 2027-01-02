# Releases des GVMP Launchers

Der Versionszusatz entscheidet über den Kanal. Das gilt für die in der Windows-EXE eingebettete Update-Adresse, den manuellen Download, die Upload-API und die Veröffentlichung bei GitHub.

| Version | Git-Tag | GitHub | CDN | Freigabe |
|---|---|---|---|---|
| `1.0.0` | `v1.0.0` | Latest | [Stable](https://cdn.gvmp.de/s/live/launcher/stable/latest.json) | Über das Environment `stable` |
| `1.1.0-beta.1` | `v1.1.0-beta.1` | Pre-Release | [Beta](https://cdn.gvmp.de/s/live/launcher/beta/latest.json) | Automatisch |

Eine Beta hat die Form `X.Y.Z-beta.N`, beginnend mit `N = 1`. Stable verwendet `X.Y.Z`. Der Launcher akzeptiert nur Updates aus seinem eigenen Kanal. Der Kanal für GVMP-Voice wird unabhängig davon in `launcher.config.json` eingestellt.

## Einmalige Einrichtung

1. Prüfe vor dem Wechsel zu einem öffentlichen Repository auch frühere Commits, [Actions-Protokolle und Artefakte](https://github.com/GVMP-2-0/gvmp-launcher/actions), Issues und Pull Requests. Prüfe die Freigabe der [Bilder und Fremdanteile](../THIRD_PARTY.md) für die öffentliche Verteilung.
2. Schütze `main` und beschränke das Erstellen und Verändern von Tags mit dem Muster `v*` über [GitHub-Regeln](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/creating-rulesets-for-a-repository) auf die Release-Verantwortlichen. Soll der gemeinsame Push von Commit und Tag möglich bleiben, benötigen sie auch die Berechtigung, direkt auf `main` zu pushen.
3. Lege unter **Settings → Environments** das Environment `stable` an. Aktiviere **Required reviewers**, wähle mindestens eine Person oder ein Team aus und speichere die Regeln. Wenn du allein freigibst, lass **Prevent self-review** ausgeschaltet. Sperre das Umgehen der Regeln durch Administratoren, wenn jede Freigabe bestätigt werden soll. Bei GitHub Free kann die Einrichtung erst nach dem Wechsel auf Public erfolgen. Der Workflow bricht vor dem Stable-Build ab, wenn keine Reviewer-Regel eingerichtet ist. Das Environment `beta` braucht für automatische Vorabversionen keine Freigaberegel.
4. Der Signier- und Upload-Job verwendet `TAURI_SIGNING_PRIVATE_KEY`, bei verschlüsseltem Schlüssel zusätzlich `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` und für die GVMP-API `GVMP_API_KEY`. Vorhandene Repository-Secrets funktionieren weiterhin. Für enger begrenzten Zugriff hinterlege die benötigten Secrets in den [Environments](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments), begrenze deren Deployment-Tags und entferne erst nach erfolgreicher Umstellung die entsprechenden Repository-Secrets. Bewahre den zu `plugins.updater.pubkey` passenden Schlüssel separat auf. Ein Wechsel des öffentlichen Schlüssels unterbricht Updates für bisherige Installationen.
5. Prüfe mit dem API-Betreiber die Berechtigungen für beide Kanäle und die Annahme der Versionsformate einschließlich `-beta.N`. Vor dem ersten Upload kann das jeweilige Manifest noch HTTP 404 liefern.

Die Tauri-Signatur dient der Prüfung von Launcher-Updates. Windows-Authenticode ist ein separater Schritt und derzeit nicht im Workflow eingerichtet. Wenn die EXE eine Windows-Signatur erhalten soll, signiere sie vor der Erstellung der Tauri-Signatur und der Prüfsumme. Jede spätere Änderung der EXE macht die erzeugten Release-Dateien inkonsistent.

## Server und Voice vor dem Release

Vergleiche `voicePlugin.channel` mit der [Versionsdatei auf dem CDN](https://cdn.gvmp.de/s/live/ts-plugin/version.json). Für `stable` gilt `currentVersion`, für `beta` gilt `currentBetaVersion`. Sind beide identisch, verwende `"beta": null`, damit beide Kanäle dasselbe geprüfte Paket nutzen. Die Versionsdatei enthält keine Prüfsummen. Übernimm die SHA-256-Werte des freigegebenen Pakets und der enthaltenen `GVMP-Voice_win64.dll` in `launcher.config.json`. Verschiebe ersetzte Einträge nach `voicePlugin.previous` und aktualisiere die Tests.

Der Launcher liest die Startwerte beim Beitritt und nach einem Serverneustart aus `/info.json` am konfigurierten `server.preconnectEndpoint`. Änderungen innerhalb der unterstützten Werte erfordern keinen Release. Bei einer fehlenden oder ungültigen Antwort verwendet er die letzte gültige Konfiguration der laufenden Sitzung. `server.clientSettings` in `launcher.config.json` liefert die Reserve für den ersten Start. Gleiche diese Werte vor einem Release mit dem Serverteam ab.

| FiveM-Server | Konfiguration im Launcher | Eintrag unter `[Game]` |
|---|---|---|
| `sv_enforceGameBuild` | `gameBuild` | `SavedBuildNumber` |
| `sv_defaultGameBuild` | `defaultBuild` | `DefaultBuild` |
| `sv_pureLevel` | `pureLevel` | `PureLevel` |
| `sv_poolSizesIncrease` | `poolSizesIncrease` | `PoolSizesIncrease` |

Der Server liefert die Werte unter `vars`. Für `sv_poolSizesIncrease` akzeptiert der Launcher ein JSON-Objekt oder dessen Textdarstellung. Ein explizit leerer String oder `{}` entfernt frühere Erhöhungen. Fehlende Pflichtfelder, ungültige Builds, unbekannte Pools oder zu hohe Werte verwerfen die gesamte Antwort. Der Launcher übernimmt keine weiteren INI-Schlüssel. Die [eingebetteten Poolgrenzen](../crates/core/src/config/pool_limits.json) entsprechen den [FiveM-Grenzwerten von Cfx.re](https://gss.cfx-services.net/v1/public/pool-size-limits/fivem). Für neue Pooltypen oder höhere Obergrenzen muss diese Liste aktualisiert werden.

Unter Windows zeigt `cargo run --locked -p gvmp-launcher-core --example check -- --prepare` die bei der Verbindungsvorbereitung gelesenen Werte an. Der Befehl startet kein Spiel und ändert keine INI-Datei.

## Version vorbereiten und veröffentlichen

Mit `npm run prepare-release -- 1.0.0` setzt du die Version und den Stable-Kanal. Für eine spätere Testversion verwendest du etwa `npm run prepare-release -- 1.1.0-beta.1`. Das Skript aktualisiert die beiden Versionsdateien und Lockfiles sowie die Tauri- und Launcher-Konfiguration. Es führt keine Git-Operation aus. Wenn du nach einer Beta die zugehörige Stable-Version veröffentlichst, stelle die Version erneut um und baue sie neu.

Führe die [lokalen Prüfungen](../CONTRIBUTING.md) und den [Windows-Test](testing.md) aus. Merke auf `main` alle zum Release gehörenden Dateien mit `git add` vor. Prüfe insbesondere die Workflow-Dateien, die Release-Hinweise und die eingebettete Konfiguration.

```sh
git diff --cached --stat
git diff --cached --check
npm run release -- "Release GVMP Launcher 1.0.0"
```

Wenn der Commit bereits vorliegt und der Arbeitsbaum sauber ist, verwende `npm run release` ohne Nachricht. Das Skript prüft die Versionen, den Branch und den Arbeitsbaum. Es nimmt keine Dateien selbst auf. Der atomare Push aktualisiert Branch und Tag gemeinsam. Wird der Push abgelehnt, bleiben Commit und Tag lokal erhalten. Prüfe den Remote-Stand und wiederhole bei einem vorübergehenden Verbindungsfehler nur den angezeigten Push-Befehl.

Du musst vor dem Tag nicht auf die Branch-CI warten. Bei einem gemeinsamen Push können zwei CI-Läufe erscheinen. Der Release prüft den getaggten Stand selbst. Normale Commits und Pull Requests laden keine Version hoch.

## Was der Workflow macht

1. Der [Release-Workflow](../.github/workflows/release.yml) führt [CI](../.github/workflows/ci.yml) und Windows-Build parallel aus. Er prüft, dass der Tag zu Version und Kanal passt und der Commit auf `main` liegt.
2. Bei Stable gibst du nach erfolgreichen Prüfungen unter **Actions → Release → Review deployments** das Environment `stable` frei. Erst danach erhält der Job die Secrets zum Signieren und Hochladen.
3. Der Windows-Job signiert die EXE mit der App-Version, erzeugt `latest.json` und `SHA256SUMS` und prüft das Update mit dem im Launcher hinterlegten öffentlichen Schlüssel. Er sichert das geprüfte Paket als `verified-<Tag>`.
4. Der Upload geht per Multipart-POST an `https://api.gvmp.de/launcher/release/{channel}/{version}`. Der Header `gvmp-key` wird nur an die API gesendet. Der Job erwartet HTTP 200 und prüft `channel`, `version`, `url` und `manifest`.
5. Sobald der Upload angenommen wurde, kann das CDN die neue Version bereits ausliefern. Vor der Veröffentlichung bei GitHub vergleicht der nächste Job das reguläre CDN-Manifest und die EXE mit dem geprüften Paket. Er wartet bei verzögerter Cache-Aktualisierung bis zu sechs Minuten. Danach lädt er die Dateien und Lizenzhinweise in einen GitHub-Entwurf, prüft die Anhänge erneut und veröffentlicht ihn automatisch. Für `v1.0.0` verwendet er die [Release Notes](../.github/release-notes.md), danach automatisch erzeugte Hinweise.

| Feld | Datei |
|---|---|
| `file` | `GVMP-Launcher.exe` |
| `signature` | `GVMP-Launcher.exe.sig` |
| `manifest` | `latest.json` |

Der öffentliche [Download der neuesten Stable-Version](https://github.com/GVMP-2-0/gvmp-launcher/releases/latest/download/GVMP-Launcher.exe) bleibt bei neuen Beta-Releases unverändert. Verteile keine Zwischenstände aus `windows-unsigned` oder `windows-verifier`.

## Fehler und Wiederholungen

- Fehlt die Freigaberegel, richte sie ein und wiederhole die fehlgeschlagenen Jobs desselben Laufs.
- Ist nach dem Upload die Antwort ausgeblieben, prüfe zuerst das Manifest. Bei einer Wiederholung verwendet der Job das bereits geprüfte Paket aus demselben Lauf. Liegen für diese Version identische Dateien auf dem CDN, überspringt er den Upload. Ältere Versionen oder abweichende Dateien bei gleicher Version führen zum Abbruch.
- Scheitert nur die GitHub-Veröffentlichung, wiederhole nur den fehlgeschlagenen Job. Der Job ergänzt fehlende Dateien in seinem Entwurf und bricht bei unerwarteten oder abweichenden Anhängen ab. Prüfe in diesem Fall den Entwurf und die SHA-256-Werte, bevor du fortfährst.
- Die Zwischenstände für Windows-Build und Signaturprüfung werden sieben Tage aufbewahrt. Wiederhole abgelaufene Build-Jobs nur, solange die Version nicht ausgeliefert wurde.

## Windows-Abnahme

Beim Wechsel von 0.1.7 oder älter zu Stable oder der ersten neuen Beta ist ein einmaliger manueller Austausch der EXE nötig. Prüfe danach zwei aufeinanderfolgende Versionen desselben Kanals.

1. Starte die ältere EXE in einem beschreibbaren Ordner. Prüfe den Versionswechsel, den automatischen Neustart, die gespeicherten Einstellungen und eine bereits erstellte Desktop-Verknüpfung.
2. Prüfe die Fälle ohne Netzwerk und ohne Schreibrecht. Die vorhandene Version soll weiter starten. Prüfe außerdem, dass der Launcher eine Datei mit unpassender Signatur zurückweist.
3. Rufe das Manifest und die verlinkte EXE ohne GitHub-Anmeldung ab. Vergleiche die SHA-256-Prüfsumme der EXE mit dem archivierten Wert. Prüfe nach dem Update mit einem weiteren Start, dass die Version nicht erneut angeboten wird.

## Wiederherstellung

Der Launcher löscht die vorherige EXE erst, wenn die Oberfläche den ersten Komponentenstatus angezeigt hat. Kommt vorher ein weiteres Update, bleibt die vorhandene `.old` erhalten. Der Launcher legt die noch nicht bestätigte Version vorübergehend als `.old.pending` ab.

Scheitert ein Update vor dem Ersetzen der EXE, bleibt die vorhandene Version erhalten. Falls die neue Oberfläche nicht startet, beende den Launcher und prüfe, ob die vorherige EXE mit der Endung `.old` noch vorhanden ist. Sichere die fehlerhafte EXE unter einem anderen Namen und stelle die vorherige Datei unter ihrem ursprünglichen Namen wieder her.

Für eine Korrektur an bereits ausgelieferten Versionen erstelle einen neuen Release mit höherer Versionsnummer und neuer Signatur. Ersetze keine bereits veröffentlichten Dateien eines Tags.

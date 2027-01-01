# GVMP Launcher

Mit dem GVMP Launcher richtest du GTA V Legacy, FiveM und den Sprachchat für [GVMP](https://gvmp.de) ein. Ein Klick auf **Spielen** verbindet dich mit dem Server `gig.gvmp.de`.

**[GVMP-Launcher.exe für Windows x64 herunterladen](https://github.com/GVMP-2-0/gvmp-launcher/releases/latest/download/GVMP-Launcher.exe)** · [Versionshinweise und Prüfsummen](https://github.com/GVMP-2-0/gvmp-launcher/releases/latest) · [Hilfe](https://gvmp.de/troubleshooting)

![GVMP Launcher mit fünf spielbereiten Komponenten und Beispieldaten](docs/screenshot.png)

## Erste Schritte

Du brauchst Windows 10 oder 11 auf einem x64-PC und **GTA V Legacy**. Wenn du nur GTA V Enhanced installiert hast, installiere Legacy zusätzlich über deinen Store.

1. Speichere `GVMP-Launcher.exe` in einem Ordner, in dem du Dateien ändern darfst. Starte die Datei direkt. Der Launcher braucht keine Installation. Beim ersten Start kannst du ein Desktop-Symbol anlegen.
2. Unter **Spielvorbereitung** siehst du, was noch fehlt. Klicke bei Bedarf auf **Installieren** und folge den Schritten im Fenster des Herstellers. Fehlt die WebView2 Runtime, bietet der Launcher die Einrichtung über Microsoft an.
3. Melde dich in Discord an und aktiviere GVMP-Voice in TeamSpeak 3. Klicke auf **Spielen**. Der Launcher startet die benötigten Anwendungen und öffnet die Serververbindung über FiveM.

## Von der Testversion 0.1.7 wechseln

**Wenn du noch 0.1.7 nutzt, ersetze die EXE einmal von Hand.** Diese Version prüft nur den Beta-Kanal und erkennt das neue Versionsformat für Vorabversionen nicht.

1. Lade die [aktuelle Stable-Version](https://github.com/GVMP-2-0/gvmp-launcher/releases/latest/download/GVMP-Launcher.exe) herunter. Möchtest du weiter testen, wähle stattdessen die nächste Vorabversion mit einem Zusatz wie `-beta.1`, sobald sie unter [Releases](https://github.com/GVMP-2-0/gvmp-launcher/releases) erscheint.
2. Schließe den Launcher vollständig und ersetze die bisherige EXE. Lass Dateinamen und Speicherort unverändert, damit deine Verknüpfung weiter funktioniert.
3. Starte die neue Datei und prüfe die Version oben links. Ab jetzt erhältst du Updates automatisch im gewählten Kanal.

## Was der Launcher prüft

| Komponente | Erkennung und Prüfung |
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

Hinweise auf Sicherheitsprobleme kannst du [vertraulich melden](SECURITY.md).

## Downloads und Updates

Jede Ausgabe prüft beim Start ihren eigenen Kanal auf dem GVMP-CDN. [Stable](https://cdn.gvmp.de/s/live/launcher/stable/latest.json) ist die reguläre Ausgabe. [Beta](https://cdn.gvmp.de/s/live/launcher/beta/latest.json) enthält Vorabversionen für Tests. Für automatische Updates brauchst du keinen GitHub-Zugang.

Wenn eine neuere Version verfügbar ist, lädt der Launcher die EXE, prüft die an die Version gebundene Signatur, ersetzt die Datei und startet neu. Warte dafür mit dem Spielstart, bis das Update abgeschlossen ist. Schlägt die Prüfung fehl, bleibt deine bisherige Version erhalten.

Falls die neue Oberfläche nach dem Austausch nicht startet, beende alle Launcher-Prozesse. Ist die vorherige EXE noch mit der Endung `.old` vorhanden, kannst du sie wiederherstellen.

Die Installer kommen über HTTPS von den in [launcher.config.json](launcher.config.json) zugelassenen Hosts. Der Launcher prüft die Windows-Signatur und den Herausgeber der Installer für FiveM, TeamSpeak, Discord und WebView2. Das Voice-Paket muss der hinterlegten SHA-256-Prüfsumme entsprechen.

## Mitmachen

Die [Anleitung für Beiträge](CONTRIBUTING.md) erklärt, wie du die Oberfläche mit Beispieldaten startest, die Tests ausführst und den Launcher baust. Für die Veröffentlichung gibt es eine [Release-Anleitung](docs/releasing.md).

## Lizenz

Für den Quellcode gilt die [MIT-Lizenz](LICENSE). Name, Logo und Bildmaterial sind davon ausgenommen. Hinweise zu den verwendeten Bibliotheken und Medien stehen in [THIRD_PARTY.md](THIRD_PARTY.md).

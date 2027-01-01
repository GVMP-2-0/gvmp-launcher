# Windows-Test für den GVMP Launcher

Verwende einen freigeschalteten Testzugang und einen Windows-PC mit GTA V Legacy. Vereinbare vor dem Test mit dem Serverteam ein Zeitfenster für den Neustart. Für die Neuinstallation eignet sich ein separates Windows-Profil. Entferne dafür keine Programme von einem produktiv genutzten PC.

## Vorbereitung

- Prüfe die Launcher-Version oben links im Fenster. Alle Teilnehmer einer Runde sollten dieselbe EXE verwenden. Vergleiche den SHA-256-Wert aus `Get-FileHash -Algorithm SHA256 .\GVMP-Launcher.exe` mit dem vom Team bereitgestellten Wert.
- Prüfe das Serverziel des Builds, die Freischaltung deines Zugangs und die TeamSpeak-Verknüpfung. Das Spielziel und der Voice-Kanal sind in der EXE eingebettet.
- Lass den Launcher beim Spielen geöffnet. Deaktiviere für die erste Runde **Automatisch neu verbinden**. Vorhandene Profile behalten ihre bisherigen Einstellungen.

## Erster Durchlauf

| Test | Erwartetes Ergebnis |
|---|---|
| Bestehende Installation | Alle vorhandenen Komponenten werden erkannt. Für fehlende Komponenten werden passende Schritte angeboten. |
| FiveM geschlossen | Klicke auf **Spielen**. FiveM sollte ohne zusätzlichen Neustart wegen Build, Pure Mode oder Speicherpools beitreten. Prüfe den Spawn und die Einträge in `FiveM.app\CitizenFX.ini`. |
| Geänderte Serverwerte | Vergleiche nach einem abgestimmten Serverwechsel die vier INI-Einträge mit `info.json` unter `vars`. Wiederhole die Prüfung bei einer automatischen Wiederverbindung mit demselben Launcher-Build. |
| Leere oder ungültige Serverantwort | Der Launcher verwendet das letzte gültige Profil der laufenden Sitzung oder die mitgelieferten Werte. Er übernimmt keine einzelnen Werte aus einer unvollständigen Antwort. |
| FiveM läuft mit abweichenden Einstellungen | Die Sitzung bleibt offen und die Datei unverändert. Schließe FiveM selbst und klicke auf **Erneut prüfen**. |
| Passende Einstellungen | Beim nächsten Start bleibt die Datei unverändert. Bei einem bereits gesetzten Pure Mode 2 bleibt dieser erhalten. |
| Abweichende schreibgeschützte Datei im Testprofil | Eine Meldung erklärt, wie du den Schreibschutz prüfst. Der Launcher startet keine Verbindung. |
| Geschlossenes Discord und TeamSpeak | Beide starten beim Klick auf **Spielen**. Discord fordert bei Bedarf zur Anmeldung auf. |
| Plugin 1.2.5 oder 1.2.6-beta-8 | Der Launcher bietet ein Update auf 1.3.0 an. Der Spielstart bleibt möglich. |
| Plugin 1.3.0 | Der Launcher erkennt die installierte Version und bietet kein weiteres Update an. Nach dem TeamSpeak-Neustart sind Verbindung und ID auf dem GVMP-TeamSpeak sichtbar. |
| Plugin-Installation | Der Launcher ruft zuerst `version.json` und dann das freigegebene `.ts3_plugin` vom GVMP-CDN ab. Bei fehlender oder abweichender Versionsangabe startet kein Installer. |
| Spielbeitritt | Du erreichst den Spawn. Prüfe mit einer zweiten Person, dass ihr euch gegenseitig hört. |
| Fehlende Discord-Kennung | Der Launcher zeigt die Discord-Hilfe. Kann FiveM nicht beendet werden, bleibt die Hilfe offen und es erfolgt kein zweiter Start. |
| Abgelehnter Zugang | Beachte die Meldung in FiveM. Eine fehlende Registrierung löst keinen Discord-Neustart aus. |
| Normales Beenden oder Kick | Der Launcher öffnet das Spiel nicht von allein erneut. |

## Wiederverbindung

Aktiviere die Wiederverbindung vor einem neuen Spielstart. Prüfe den geplanten Server-Neustart in zwei Durchläufen.

1. Brich während des Countdowns ab. FiveM bleibt geöffnet und der Launcher sendet keinen neuen Verbindungslink.
2. Lass den Countdown ablaufen. Prüfe, dass nur FiveM geschlossen wird und andere Programme geöffnet bleiben. Nach dem Hochfahren des Servers soll ein neuer Beitritt erfolgen. Prüfe den Spawn und die Sprachverbindung erneut.

Wiederhole den Test mit einem kontrollierten Verbindungsabbruch und einer Installation in einem eigenen Ordner auf einem zweiten Laufwerk.

## Ersteinrichtung und Updates

- Prüfe eine frische Einrichtung einschließlich abgebrochenem Download, abgelehnter Installation, erneutem Versuch und erstem Start von FiveM.
- Prüfe bei einer reinen Enhanced-Installation, dass der Launcher auf Legacy hinweist. Teste die manuelle Ordnerwahl und das Zurücksetzen.
- Prüfe bei einem nicht erreichbaren Update-Kanal, dass **Spielen** verfügbar bleibt. Für einen signierten Versionswechsel gilt die [Release-Anleitung](releasing.md).
- Teste Stable und Beta getrennt. Prüfe, dass ein Release im jeweils anderen Kanal kein Update auslöst und dass die neuere Version im eigenen Kanal beim nächsten vollständigen Start installiert wird.

## Fehler melden

Notiere Windows-Version, Store, Testschritt, erwartetes und tatsächliches Verhalten. Füge bei Bedarf den Text aus **Einstellungen → Diagnose kopieren** hinzu. Prüfe Screenshots auf persönliche Informationen. Schicke keine unbearbeiteten Protokolldateien in öffentliche Issues.

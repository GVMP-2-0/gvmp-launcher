# Fremdanteile

## Im Repository enthalten

| Bestandteil | Ort | Lizenz |
|---|---|---|
| Schrift „Jost“ | `src/assets/fonts/jost-600.woff2` | SIL Open Font License 1.1, siehe `licenses/OFL-Jost.txt` |
| Schrift „Inter“ | `src/assets/fonts/inter-latin-wght-normal.woff2` | SIL Open Font License 1.1, siehe `licenses/OFL-Inter.txt` |

## Nicht von der MIT-Lizenz erfasst

- **Name, Logo und Icon von GVMP** (`src/assets/img/logo.png`, `src/assets/img/icon.png`, `src-tauri/icons/`). Sie bleiben GVMP vorbehalten. Wer den Launcher für einen anderen Server weiterverwendet, ersetzt sie bitte durch eigene.
- **Hintergrundbild** (`src/assets/img/background.webp`). Es zeigt eine Szene aus Grand Theft Auto V. Die Rechte am Spiel liegen bei Rockstar Games. Für eigene Ableger bitte ebenfalls ersetzen.
- **Vordergrundsilhouette der GVMP-Webseite** (`src/assets/img/skyline-overlook.svg`). Für eigene Ableger bitte durch ein eigenes Motiv ersetzen.

## Über Paketmanager eingebunden

Diese Bibliotheken liegen nicht im Repository, werden aber in das fertige Programm eingebaut. Ihre Lizenztexte stehen im jeweiligen Paket.

| Bibliothek | Lizenz |
|---|---|
| Tauri und Tauri-Plugins (Dialog, Single Instance, Updater) | MIT oder Apache-2.0 |
| React, React DOM | MIT |
| Lucide Icons | ISC, für die aus Feather übernommenen Teile MIT |
| Tailwind CSS | MIT |
| tokio, winreg | MIT |
| reqwest, serde, serde_json, sha2, windows, windows-sys | MIT oder Apache-2.0 |

## Externe Programme

Für GTA V verweist der Launcher auf den jeweiligen Store. Die Installer für FiveM, TeamSpeak 3 und Discord lädt er bei Bedarf direkt von den offiziellen Adressen der Hersteller und startet sie unverändert. Die Microsoft Edge WebView2 Runtime lädt er von Microsoft, wenn sie auf dem Rechner fehlt. Das GVMP-Voice-Paket bezieht er vom GVMP-CDN.

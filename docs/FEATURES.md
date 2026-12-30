# WhisperBar – Feature-Inventar

Stand: erste Quellcodebasis / Phase 0–1. Status bezieht sich auf dieses Windows-Projekt, nicht auf das macOS-Referenzprodukt.

## Auf der öffentlichen WhisperBar-Seite belegt

Quelle: https://whisperbar.pro/, https://whisperbar.pro/help.html und https://whisperbar.pro/changelog.html (öffentlich gelesen; Changelog-Versionen 1.0 bis 2.2.1; frische REA-Evidence: `analyse/whisperbar-home-refresh.evidence`). Die Seite bewirbt ein Apple-Silicon-macOS-Produkt: Shortcut-Diktat, Live-Wellenform, Text an der aktiven Cursorposition, lokale Modelle, Textverbesserung und Datei-/Meetingtranskription. Das Design wird für Windows neu umgesetzt. Das offizielle App-Icon wurde nur auf ausdrücklichen Nutzerwunsch übernommen; eine separate Asset-Lizenz ist auf der Seite nicht ausgewiesen.

| Funktion | Öffentlicher Beleg | Status in diesem Projekt |
|---|---|---|
| Diktat per Shortcut direkt ins aktive Textfeld | Hauptseite / Hilfe | Offen |
| Floating-Pill mit Live-Wellenform | Hauptseite / Changelog | Offen |
| Lokale Modelle für Diktat und Verbesserung | Hauptseite / FAQ | Offen |
| Datei-/Meetingtranskription | Hauptseite / Hilfe | Offen |
| Text verbessern, umformulieren, übersetzen | Hauptseite | Offen |
| Verlauf und Custom Words | Hilfe / Changelog | Offen |

## Vom Auftrag ergänzt

| Funktion/Anforderung | Status |
|---|---|
| Windows 11, Rust und MinGW/GNU statt MSVC | Zielplattform laut Auftrag; hier nicht auf Windows gebaut |
| rust-glass Liquid-Glass-Framework | Als fest versionierte Cargo-Abhängigkeit 0.5.1 verwendet; Kompatibilität des finalen Windows-Overlays noch offen |
| Offline-Laufzeit und kein App-Netzwerkcode | In der momentanen Quellbasis keine Netzwerkroutine; Gesamtprodukt noch nicht fertig/auditiert |
| DE/EN/ES | Spezifikation aufgenommen; Schlüsseldateien werden in späterer Phase eingebunden |
| State Machine und Textbereinigung | Core-Grundlage implementiert; 5 Core-Unit-Tests bestanden |
| Worker IPC | Begrenztes Längenpräfix-Protokoll implementiert; noch keine Worker-Binaries |
| Dock nach `analyse/vorbild.png` | Referenzbild erhalten und in `analyse/vorbild.png` gespeichert; Overlay noch nicht implementiert |
| REA-Browseranalyse | Öffentliche Seite via REA 7.2.0 untersucht; Desktop-/Mobil-Captures und frische Desktop-Evidence unter `analyse/` |
| Modelle, Audio, Hotkeys, Verlauf, LLM, Meetings | Noch nicht implementiert |

## Recherche-Notizen

Das Repository `MasterKPG/rust-glass` beschreibt ein frühes immediate-mode Rust/wgpu-Framework für Windows, macOS und Linux. Crate 0.5.1 ist laut crates.io am 28.12.2026 aktualisiert, benötigt Rust 1.90+ und steht unter MIT OR Apache-2.0. Die README nennt Vulkan oder DirectX 12 auf Windows. Der Quellstand ist auf Revision `9498b9bfe447c5d309d02ef08ca48fe99c85915c` fixiert (Crate 0.5.1). Wegen der frühen Projektphase und der besonderen Anforderungen an ein inaktives No-Activate-Overlay muss das echte Windows-Verhalten getestet werden.

REA wurde zusätzlich nach der vom Nutzer genannten Referenz erneut auf `https://whisperbar.pro/` ausgeführt; Ergebnisbundle: `analyse/whisperbar-home-refresh.evidence`. Bildquelle des Docks: `https://github.com/hannacocoariel-lgtm/r/blob/main/Screenshot%202026-12-30%20131031.png`. App-Icon-Quelle: `https://whisperbar.pro/app-icon.png` (vom Nutzer explizit zur Verwendung angefordert; separate Lizenz nicht gefunden).

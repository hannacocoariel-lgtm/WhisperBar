# Architektur – Entwicklungsstand

## Ziel

Lokale, offline ausgelegte Diktier-App in Rust. Windows 11 mit GNU/MinGW über MSYS2 UCRT64 ist das primäre Ziel; zusätzlich werden Linux-X11-Hotkeys unterstützt. Die App enthält derzeit noch keine Audioaufnahme oder ASR.

## GUI und Hotkeys

`rust-glass` 0.5.1 rendert Dock und Dashboard. Das Dock startet verborgen. `global-hotkey` 0.11.0 übernimmt Strg+R (Dock ein/aus) und Strg+Shift+D (Dashboard ein/aus). Registrierung ist systemweit, aber nicht garantiert: Konflikte mit anderen Programmen können sie verhindern; der Zustand wird im Dashboard angezeigt. Auf Linux wird `WAYLAND_DISPLAY` erkannt und die Hotkeys werden als nicht unterstützt ausgewiesen. Die Crate unterstützt Linux X11, nicht Wayland. Quelle: https://docs.rs/global-hotkey/latest/global_hotkey/.

`notify-rust` wird für die Startmeldung mit Hotkey-Hinweisen verwendet. Plattformabhängige Zustellung und Branding sind noch nicht auf echten Windows-/Linux-Zielsystemen verifiziert. Quelle: https://docs.rs/notify-rust/latest/notify_rust/.

## Icon-Build

Das offizielle PNG liegt in `assets/whisperbar-app-icon.png`; das daraus erzeugte Mehrgrößen-ICO unter `assets/whisperbar-app-icon.ico`. `scripts/build.ps1` setzt `WHISPERBAR_EMBED_ICON=1` und `WINDRES`. Das App-`build.rs` wandelt die ICO per GNU `windres` in eine COFF-Ressource um und hängt sie an das Windows-Binärziel. Weder `windres` noch ein tatsächlicher Windows-GNU-Link sind in der Linux-ARM64-Umgebung verfügbar; das Einbetten muss auf dem Windows-Zielsystem verifiziert werden.

## Projektaufteilung

- `whisperbar-app`: rust-glass-Oberfläche, App-Lifecycle, Hotkeys und Startmeldung.
- `whisperbar-core`: Zustandsautomat und Textverarbeitung.
- `whisperbar-ipc`: begrenztes Längenpräfix-Framing.
- Audio, Eingabe, Persistenz und Modell-Worker werden erst mit implementierter Funktion ergänzt; keine Attrappen-Binaries.

## Offline- und Verifikationsgrenzen

Die Workspace-Abhängigkeiten werden vendored und die Prüfläufe mit `--offline` ausgeführt. Die App enthält keinen HTTP-/Servercode. Die bisherige Abhängigkeitsprüfung fand keine HTTP-/TLS-Client-Crates; ein vollständiger Netzwerkmitschnitt zur Laufzeit liegt nicht vor.

Offline erfolgreich waren Linux-`cargo check`, `cargo test` (10 Tests), Clippy mit `-D warnings`, `cargo fmt --check` und der Windows-GNU-`cargo check`. Letzterer ist nur ein Cross-Check und linkt keine `.exe`. Windows-Laufzeit, Toast-Zustellung, `WS_EX_NOACTIVATE`, DPI-/Mehrmonitorplatzierung und eingebettete Ressourcen wurden nicht ausgeführt. Linux-X11-Laufzeit wurde ebenfalls nicht abgenommen; Wayland-Unterstützung fehlt.

Mikrofon, echte Waveform, ASR, Einfügen an der Cursorposition und Tray sind noch nicht implementiert. Die UI macht dies transparent und zeigt keine Fake-Audiodaten.

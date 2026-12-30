# WhisperBar

WhisperBar ist ein Rust-Prototyp für ein lokales Diktier-Dock. Der aktuelle Stand enthält eine rust-glass-Oberfläche mit globalen Hotkeys, Dashboard und Startmeldung. **Mikrofonaufnahme, echte Wellenform, ASR und Texteingabe sind noch nicht implementiert.**

## Hotkeys

- **Strg+R:** Dock ein-/ausblenden.
- **Strg+Shift+D:** Dashboard ein-/ausblenden.

Die Hotkeys sind global, wenn ihre Registrierung erfolgreich ist. Auf Windows kann eine andere Anwendung die Tastenkombination belegen. Linux-Unterstützung ist für X11 vorgesehen; Wayland wird derzeit nicht unterstützt.

## Voraussetzungen und Build

Primäres Buildziel ist Windows 11 x86_64 GNU/MinGW aus MSYS2 UCRT64 (kein MSVC). Benötigt werden Rust/Cargo, die Rust-Standardbibliothek für `x86_64-pc-windows-gnu`, MinGW-w64 samt `windres` und die vendorten Cargo-Abhängigkeiten. Für Windows wird das offizielle PNG-Icon beim Build über `windres` als ICO-Ressource eingebettet.

Nach dem einmaligen Vendoring in einer Entwicklungsumgebung:

```bash
cargo vendor vendor
```

Dann in einer aus MSYS2 UCRT64 gestarteten PowerShell im Projektordner:

```powershell
./scripts/test.ps1
./scripts/build.ps1
./start.bat
```

`rustup` wird vom Skript nicht für den Buildbefehl benötigt; es prüft jedoch, ob die Rust-Standardbibliothek für das angeforderte GNU-Target vorhanden ist. Das Skript verwendet `scripts/cargo-vendor-config.toml` und Cargo `--offline`.

## Einschränkungen

Die aktuelle Entwicklungsumgebung war Linux ARM64. Offline-Workspace-Tests, Clippy, Formatprüfung und ein Windows-GNU-Cross-Check waren erfolgreich; keine Windows-EXE wurde hier gelinkt oder gestartet. Linux globale Hotkeys sind auf X11 begrenzt. Die App enthält noch keine Diktatfunktion. Details: `docs/PROGRESS.md`, `docs/UI.md` und `docs/ARCHITEKTUR.md`.

## Sprachen

- [Deutsch](README.md)
- [English](README.en.md)
- [Español](README.es.md)

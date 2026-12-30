# Fortschritt

## Erledigt

- [x] Öffentliche Startseite, Hilfeseite und Changelog von WhisperBar analysiert; REA 7.2.0 für die öffentliche Referenzseite verwendet.
- [x] `rust-glass` 0.5.1 geprüft und als UI-Basis eingesetzt; Dock-Referenz unter `analyse/vorbild.png` und offizielles App-Icon unter `assets/whisperbar-app-icon.png` abgelegt.
- [x] PNG-Icon in ein mehrskaliges ICO (16, 24, 32, 48, 64, 128 und 256 px) umgewandelt; Windows-GNU-Buildskript und `build.rs` so eingerichtet, dass `windres` das ICO beim Build als EXE-Ressource einbettet.
- [x] Globale Hotkeys auf Strg+R (Dock ein/aus) und Strg+Shift+D (Dashboard ein/aus) umgestellt. Bei erfolgreicher Registrierung ist Strg+R systemweit registriert und soll deshalb auch Browser-Reload abfangen; ein Registrierungskonflikt wird im Dashboard als Fehler ausgewiesen.
- [x] Startbenachrichtigung mit beiden Hotkeys ergänzt; bei nicht verfügbarer Benachrichtigung wird das Dashboard geöffnet.
- [x] Linux-Unterstützung für globale Hotkeys über X11 ergänzt. Wayland wird ausdrücklich als nicht unterstützt angezeigt.
- [x] Windows-Hook auf `WH_KEYBOARD_LL` umgestellt, damit Strg+R vom Browser-Reload konsumiert werden kann; Hookstatus wird erst nach erfolgreicher Installation gesetzt. Nur cross-kompiliert, noch nicht auf Windows getestet.
- [x] Start-Toast mit AUMID `WhisperBar.Desktop`, Registrierungswerten für Anzeigenamen/Icon und WhisperBar-App-ID vorbereitet; Windows-Zustellung/Branding noch nicht auf Zielsystem getestet.
- [x] Dock zeigt bei Windows-Audioaufnahme 24 mintfarbene Balken aus der RMS-Hüllkurve des echten CPAL-Eingabestreams; Stop sichert die 16-kHz-Mono-Aufnahme als WAV. Dock-/Aufnahmeverhalten noch nicht auf Windows visuell oder mit Mikrofon abgenommen.
- [x] Modellvergleich dokumentiert; Whisper large-v3-turbo Q5_0 (MIT, 574.041.195 Bytes) mit festem HF-Commit über `scripts/modelle-laden.ps1` geladen und Größe sowie SHA-256 verifiziert.
- [x] Whisper.cpp v1.9.6, Commit `96ec4d9823e9d0211944172da35f9f29134af990`, statisch und CPU-only gebaut; mit 4 Threads den 11-s-Englisch-Smoke-Test in 40,46 s auf ARM64-Sandbox transkribiert. Kein Zielhardwarebenchmark.
- [x] Persistenter Offline-ASR-Worker integriert: Modell einmal laden, 16-kHz-Mono-PCM-WAV über stdin/stdout-IPC annehmen, automatische Spracherkennung nutzen und Transkript/Fehler zurückgeben. Separater Smoke-Test mit echtem `samples/jfk.wav` lieferte den korrekten englischen Text.
- [x] Windows-App mit dem asynchronen Worker-Client verbunden. Der Worker startet beim App-Setup; nach Aufnahmeende wird die WAV-Datei transkribiert. Erfolgreiche Ergebnisse werden über Unicode-`SendInput` an die Vordergrundanwendung gesendet; diese Methode verändert die Zwischenablage nicht.
- [x] Esc-Abbruch während einer sichtbaren Windows-Dock-Aufnahme ergänzt: Der Hook konsumiert Esc, stoppt den Stream und verwirft die Aufnahme ohne Sicherung oder Einfügen. Nach Transkriptionsbeginn wird Esc noch nicht abgefangen.
- [x] Windows-GNU-Release-Cross-Build für App und ASR-Worker erfolgreich gelinkt. In der ARM64-Buildumgebung waren POSIX-MinGW-Compiler und `GGML_NATIVE=OFF` nötig; CMake musste nach Compilerwechseln vollständig neu gebaut werden.
- [x] Nach der Escape-Änderung: 13 Offline-Workspace-Tests bestanden, `cargo fmt --all -- --check`, Linux- und Windows-GNU-Clippy mit `-D warnings` sowie Windows-GNU-Release-Build erfolgreich.

## Offen

- [ ] Auf Windows 11 mit UCRT64/MSYS2-MinGW ausführen und Laufzeit prüfen: systemweiter Strg+R-Hook, Mikrofon, Dockverhalten, Toast/Branding und Texteingabe am Cursor.
- [ ] Die tatsächliche Anzeige der Windows-Toast-Benachrichtigung und die Linux-XDG-Benachrichtigung auf Zielsystemen testen.
- [ ] Linux-X11-Laufzeittest und Fenstergrößen-/Positionierungsverhalten prüfen; Wayland-Unterstützung benötigt eine separate, compositor-/portalbasierte Lösung.
- [ ] Esc-Unterbrechung während der Transkription ergänzen; Tray-Menü, sichere Aufnahmeaufbewahrung und Zwischenablage-Paste mit Wiederherstellung sind offen. Aktuell wird Text per Unicode-`SendInput` eingegeben.
- [ ] Auf dem Windows-11-Zielsystem ausführen und Testtranskripte in Deutsch, Englisch und Spanisch prüfen; Genauigkeit, Laufzeit, RAM und Threadzahl dort messen.

## Einschränkungen und Messwerte

- Diese Ausführung läuft in Linux ARM64, nicht auf dem Windows-11-Rechner des Nutzers. Windows-GNU-App und -Worker wurden cross-gelinkt, aber keine Windows-Runtime gestartet; `windres`, Mikrofon und Windows-Desktop sind hier nicht verfügbar.
- Verifiziert: vendorgestützte `cargo test --workspace --offline` (13 Tests bestanden), Formatprüfung, Linux- und Windows-GNU-Clippy mit `-D warnings` sowie Windows-GNU-Release-Build für das Workspace, jeweils nach Esc-Ergänzung.
- Verifiziert: Modell `models/asr/ggml-large-v3-turbo-q5_0.bin`, 574.041.195 Bytes, SHA-256 `394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2`, Status `downloaded-and-verified`.
- Runtime-smoke: whisper.cpp v1.9.6 hat `samples/jfk.wav` (11,0 s, Englisch) auf CPU mit 4 Threads korrekt transkribiert; Gesamtzeit 40,46 s in Linux ARM64. Nicht vergleichbar mit dem i5-13500H.
- Der Linux-X11-Hotkeybetrieb wurde nicht visuell oder auf einer echten Desktop-Sitzung abgenommen. `global-hotkey` unterstützt Windows und Linux X11, nicht Wayland; Strg+R kann nur abgefangen werden, wenn das Betriebssystem die Registrierung zulässt und kein Konflikt besteht. Quelle: https://docs.rs/global-hotkey/latest/global_hotkey/.
- `notify-rust` stellt plattformabhängige Windows-/Linux-Benachrichtigungen bereit; Zustellung und Branding bleiben auf Zielsystemen zu prüfen. Quelle: https://docs.rs/notify-rust/latest/notify_rust/.
- Die transitive Abhängigkeitsprüfung vor diesen Änderungen fand keine HTTP-/TLS-Client-Crates; App-Code enthält weiterhin keine Netzwerkfunktion. Eine vollständige abschließende Laufzeit-Netzwerkmessung wurde nicht durchgeführt.
- Das Icon stammt von `https://whisperbar.pro/app-icon.png`; auf der Website war keine separate Lizenzangabe gefunden worden. Die Verwendung erfolgt auf ausdrückliche Nutzeranweisung.
- Audioaufnahme-/Wellenformpfad, Aufnahme-Esc-Abbruch und Windows-ASR-Integration sind implementiert und cross-kompiliert; echtes Windows-Mikrofonverhalten, Cursor-Einfügung und Toast-Zustellung bleiben ungetestet. Der Test-WAV-Worker-Smoke ist separat erfolgreich, aber ein kompletter Windows-Aufnahme-bis-Einfügung-Lauf wurde nicht ausgeführt.

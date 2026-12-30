# WhisperBar – UI-Konzept und Analyse

## Quellen und Grenzen

REA 7.2.0 wurde für die öffentliche Domain `https://whisperbar.pro` genutzt; Startseite, Hilfe und Changelog wurden ausgewertet. Die Nutzerreferenz liegt unter `analyse/vorbild.png` und zeigt eine dunkle Pillenleiste mit mintfarbener linker Kachel, Waveform und Stopfläche. Das offizielle App-Icon liegt unter `assets/whisperbar-app-icon.png`; das Windows-ICO wird daraus erzeugt.

Die öffentliche Produktseite beschreibt ein macOS-Produkt und belegt keine Windows-Kompatibilität. WhisperBar ist eine eigenständige Rust-Anwendung.

## Implementierungsstand

| Element | Stand |
|---|---|
| Dock | `rust-glass`-Kapsel, 280 × 62 logische Pixel, beim Start verborgen. Links das App-Icon, mittig 24 mintfarbene Balken, rechts der Stopknopf. Für Windows ist `WS_EX_NOACTIVATE` vorgesehen. Keine Beschriftung in der Kapsel. |
| Dock-Hotkey | Unter Windows konsumiert ein Low-Level-Hook Strg+R und schaltet das Dock. Beim Öffnen startet die echte CPAL-Mikrofonaufnahme. Auf Linux ist Strg+R über `global-hotkey` auf X11 registriert; dort ist die Mikrofonaufnahme nicht eingebunden. |
| Aufnahme und Pegel | Windows nutzt den Standard-Eingabestream. Die Balken werden aus RMS-Pegeln der echten Audiodaten gespeist; es gibt keine synthetische Animation. Stop oder erneutes Strg+R beendet die Aufnahme und legt eine lokale WAV-Sicherung an. |
| ASR | Der persistente Offline-Worker lädt Whisper large-v3-turbo Q5_0 und erhält WAV-Pfade über längenpräfixiertes stdin/stdout-IPC. Englisch-Smoke-Test mit `samples/jfk.wav` erfolgreich; Deutsch und Spanisch sind noch nicht mit Testsätzen geprüft. |
| Texteingabe | Nach erfolgreicher Transkription sendet die Windows-App Unicode-Tasteneingaben an das Vordergrundfenster. Die Zwischenablage bleibt unverändert. Die Methode wurde cross-kompiliert, aber nicht in einer Windows-Anwendung getestet. |
| Esc | Esc wird während einer sichtbaren Dock-Aufnahme konsumiert, stoppt den Stream und verwirft die Aufnahme ohne Sicherung, Transkription oder Einfügen. Ein laufender ASR-Auftrag wird durch Esc derzeit nicht abgebrochen. |
| Dashboard | Strg+Shift+D öffnet das Dashboard mit Hotkey-, Mikrofon- und ASR-Status. Auf Linux-Wayland werden globale Hotkeys als nicht unterstützt angezeigt. |
| Startmeldung | Die Benachrichtigung enthält die Hotkeys. Windows-AUMID und App-Identität sind vorbereitet; Anzeige und Branding auf Zielsystemen bleiben ungetestet. |
| Fenster / Tray | Das Dock wird auf Windows als Topmost-Toolfenster ohne Aktivierung positioniert. Ein Tray-Menü, Verschieben/Positionsspeicherung, Vorschau, Animationen und mehrere Monitoreinstellungen sind nicht implementiert. |

## Zielablauf und offene Arbeit

Beim Start bleibt WhisperBar verborgen. Strg+R zeigt das Dock und startet unter Windows die Mikrofonaufnahme. Die Balken zeigen ausschließlich echte Eingabepegel. Stop oder erneutes Strg+R beendet die Aufnahme, sichert sie und beginnt die lokale Transkription. Danach wird erkannter Text per Unicode-Eingabe an das Vordergrundfenster gesendet.

Esc bricht eine laufende Aufnahme ab. Es gibt noch keinen Abbruch während der Transkription. Nach erfolgreichem Einfügen wird die WAV-Sicherung gelöscht; bei Fehlern bleibt sie für 24 Stunden erhalten und wird beim nächsten Aufnahmebeginn auf ihr Alter geprüft. Der komplette Windows-Aufnahme-bis-Einfügung-Ablauf ist noch nicht auf Windows 11 ausgeführt worden.

## Technische Grenzen

Die Ausführung und die Builds laufen in einer Linux-ARM64-Sandbox. Die Windows-App und der ASR-Worker wurden für `x86_64-pc-windows-gnu` cross-gelinkt und mit Clippy geprüft, aber nicht auf Windows gestartet. Daher sind Windows-Hook, Fokusverhalten, Iconressource, Toast, Mikrofonzugriff und Texteingabe nicht zur Laufzeit abgenommen.

`global-hotkey` unterstützt Windows und X11 unter Linux, nicht Wayland: https://docs.rs/global-hotkey/latest/global_hotkey/. Die eigentliche Windows-Tastaturhook-Implementierung ist davon getrennt und muss auf Windows geprüft werden. `notify-rust` stellt plattformabhängige Benachrichtigungen bereit; ihre Zustellung ist auf den Zielsystemen noch zu testen: https://docs.rs/notify-rust/latest/notify_rust/.

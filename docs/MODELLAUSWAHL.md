# ASR-Modellauswahl – Entwicklungsstand

## Empfehlung

Als Startmodell für Offline-Diktat auf dem beschriebenen Intel i5-13500H mit 16 GB RAM wurde `ggml-large-v3-turbo-q5_0.bin` aus `ggerganov/whisper.cpp` ausgewählt. Das Modell ist 574.041.195 Bytes groß (547 MiB) und unter MIT lizenziert. Der Download ist auf Hugging-Face-Commit `98aa99a0a9db05ae2342309f5096248665f7cba3` gepinnt und wurde durch `scripts/modelle-laden.ps1` geladen sowie anhand Dateigröße und SHA-256 bestätigt. Prüfsumme: `394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2`.

Das ist eine begründete Startempfehlung, kein auf dem Nutzer-PC gemessener Sieger. Ein CPU-Smoke-Test auf Linux ARM64 lädt das Modell und erkennt eine kurze englische Rede; Laufzeit und Wortfehlerrate auf dem i5-13500H wurden nicht gemessen. Iris Xe wird nicht als Beschleuniger vorausgesetzt. Null Rechtschreibfehler lassen sich für probabilistische Spracherkennung nicht garantieren.

## Kandidatenvergleich

| Kandidat | Datei/Größe | Sprachen und offizielle Angaben | Lizenz / Einschätzung |
|---|---|---|---|
| Whisper large-v3-turbo Q5_0 | `ggml-large-v3-turbo-q5_0.bin`; 574.041.195 B (547 MiB) | Mehrsprachiges Whisper-Modell; Deutsch, Englisch und Spanisch sind unterstützt. Quantisierte ggml-Datei für whisper.cpp. | MIT. Ausgewählt als Genauigkeits-/Größen-Kompromiss zum Start; Zielhardware-Speedtest fehlt. |
| Whisper small Q5_1 | `ggml-small-q5_1.bin`; 181 MiB | Mehrsprachiges Whisper; dieselben Zielsprachen. | MIT. Denkbarer schnellerer Fallback; keine Messung auf dem Zielrechner. |
| NVIDIA Parakeet TDT 0.6B v3 Q8_0 | `ggml-parakeet-tdt-0.6b-v3-q8_0.bin`; 669 MB; Q4_0: 356 MB | NVIDIA nennt 25 europäische Sprachen, automatische Spracherkennung, Satzzeichen/Großschreibung und WER auf FLEURS: Deutsch 5,04 %, Englisch 4,85 %, Spanisch 3,45 %. Das sind Modellkartenwerte, keine WhisperBar-Tests. | Originalmodell CC BY 4.0; ggml.org-Konvertierung als MIT markiert. NOTICE/Attribution wäre zu erhalten. Nicht als Standard gewählt, solange Runtime- und Lizenzhinweise nicht im Projekt geprüft sind. |

WER-Werte sind benchmark- und datensatzabhängig und nicht ohne Weiteres vergleichbar. Kein Modellbenchmark belegt Nullfehler bei Slang, Namen, Zahlen oder Selbstkorrekturen.

## Runtime und bisherige Messung

whisper.cpp v1.9.6, Commit `96ec4d9823e9d0211944172da35f9f29134af990`, wurde aus dem Release gebaut. Die Konfiguration war statisch, CPU-only, ohne Server, Modell-Downloadfunktion, SDL2 oder FFmpeg. Das Modell wurde mit vier CPU-Threads auf einer 11,0-Sekunden-Aufnahme getestet. Ergebnis: erkannter englischer Text begann korrekt mit „And so, my fellow Americans, ask not what your country can do for you…“. Gemessene Gesamtzeit: 40,46 Sekunden auf der ARM64-Sandbox. Das ist weder ein i5-Messwert noch ein WER-Test; Deutsch, Spanisch sowie 4/8/12 Threads auf der Zielhardware sind nicht vermessen.

Ein persistenter Rust-ASR-Worker, UI-Anbindung, Windows-GNU-Link und Cursor-Einfügung sind noch offen. `whisper-rs` 0.16.0 ist eine mögliche Rust-Bindung (Unlicense); die crates.io-Abhängigkeiten enthalten `whisper-rs-sys`, CMake und bindgen. Ihre Kompatibilität mit dem geforderten offline vendorten MinGW-Build ist noch nicht in WhisperBar integriert/verifiziert. Ziel bleibt ein lokaler Prozess bzw. stdin/stdout, niemals ein lokaler HTTP-Server.

Für den Smoke-Test kam die in whisper.cpp mitgelieferte `samples/jfk.wav` zum Einsatz. Das zugrundeliegende NASA-Material ist im NASA-Katalog als US-Regierungswerk mit „Public Use Permitted“ ausgewiesen. Diese einzelne englische Beispieldatei ist keine Sprachabnahme.

## Quellen

- Whisper-Modellkarte, Dateien und MIT-Lizenz: https://huggingface.co/ggerganov/whisper.cpp
- Gepinnter HF-Commit mit Modellhash und Dateigröße: https://huggingface.co/ggerganov/whisper.cpp/commit/98aa99a0a9db05ae2342309f5096248665f7cba3
- whisper.cpp v1.9.6-Release: https://github.com/ggml-org/whisper.cpp/releases/tag/v1.9.6
- whisper.cpp Quellcode, C-API, CPU-Quantisierung, Windows-Buildhinweise und MIT-Lizenz: https://github.com/ggml-org/whisper.cpp
- whisper-rs 0.16 API: https://docs.rs/whisper-rs/0.16.0/whisper_rs/
- whisper-rs-sys-Metadaten: https://crates.io/crates/whisper-rs-sys
- Parakeet GGUF-Modellkarte: https://huggingface.co/ggml-org/parakeet-GGUF
- NVIDIA Parakeet-Sprachen, Lizenz und Benchmarkangaben: https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3
- NASA-Katalogeintrag zur Rice-University-Rede: https://ntrs.nasa.gov/citations/19940010921
- Wikimedia-Commons-Lizenzangabe zur NASA-Aufnahme: https://commons.wikimedia.org/wiki/File:President_Kennedy%27s_Speech_at_Rice_University.ogv
- CPAL-Eingabe-API: https://docs.rs/cpal/latest/cpal/

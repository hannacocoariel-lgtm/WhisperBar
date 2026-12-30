use std::io::{self, Write};
use std::path::Path;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};
use whisperbar_ipc::{FrameError, read_frame, write_frame};

const RESPONSE_OK: u8 = 0;
const RESPONSE_ERROR: u8 = 1;
const THREAD_COUNT: i32 = 4;
const REQUIRED_RATE: u32 = 16_000;

fn main() {
    if let Err(error) = run() {
        eprintln!("WhisperBar-ASR: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let model_path = std::env::args_os()
        .nth(1)
        .ok_or_else(|| "Modellpfad fehlt; Aufruf: whisperbar-asr <model-path>".to_owned())?;
    let model_path = Path::new(&model_path);
    if !model_path.is_file() {
        return Err(format!(
            "ASR-Modell nicht gefunden: {}",
            model_path.display()
        ));
    }
    let model_path = model_path
        .to_str()
        .ok_or_else(|| "Der Modellpfad ist keine gültige UTF-8-Zeichenfolge".to_owned())?;

    let context = WhisperContext::new_with_params(model_path, WhisperContextParameters::default())
        .map_err(|error| format!("Whisper-Modell konnte nicht geladen werden: {error}"))?;

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut input = stdin.lock();
    let mut output = stdout.lock();
    write_response(&mut output, RESPONSE_OK, b"ready")?;

    loop {
        let path_frame = match read_frame(&mut input) {
            Ok(frame) => frame,
            Err(FrameError::Io(error)) if error.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(error) => return Err(format!("Worker-Eingabe fehlgeschlagen: {error}")),
        };
        if path_frame.is_empty() {
            break;
        }

        let result = std::str::from_utf8(&path_frame)
            .map_err(|error| format!("Audio-Pfad ist nicht UTF-8: {error}"))
            .and_then(|path| transcribe_file(&context, Path::new(path)));
        match result {
            Ok(text) => write_response(&mut output, RESPONSE_OK, text.as_bytes())?,
            Err(error) => write_response(&mut output, RESPONSE_ERROR, error.as_bytes())?,
        }
    }
    Ok(())
}

fn transcribe_file(context: &WhisperContext, path: &Path) -> Result<String, String> {
    let mut reader = hound::WavReader::open(path)
        .map_err(|error| format!("WAV-Datei konnte nicht geöffnet werden: {error}"))?;
    let spec = reader.spec();
    if spec.channels != 1 || spec.sample_rate != REQUIRED_RATE {
        return Err(format!(
            "WAV muss Mono mit {REQUIRED_RATE} Hz sein (erhalten: {} Kanal/Kanäle, {} Hz)",
            spec.channels, spec.sample_rate
        ));
    }
    if spec.sample_format != hound::SampleFormat::Int || spec.bits_per_sample != 16 {
        return Err(format!(
            "WAV muss PCM-16 enthalten (erhalten: {:?}, {} Bit)",
            spec.sample_format, spec.bits_per_sample
        ));
    }

    let samples = reader
        .samples::<i16>()
        .map(|sample| {
            sample
                .map(|value| f32::from(value) / 32768.0)
                .map_err(|error| format!("WAV-Audiodaten sind ungültig: {error}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if samples.len() < (REQUIRED_RATE as usize / 2) {
        return Ok(String::new());
    }
    if samples.iter().all(|sample| sample.abs() < 0.0005) {
        return Ok(String::new());
    }

    let mut state = context
        .create_state()
        .map_err(|error| format!("Whisper-Zustand konnte nicht angelegt werden: {error}"))?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_n_threads(THREAD_COUNT);
    params.set_language(Some("auto"));
    params.set_translate(false);
    params.set_suppress_nst(true);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    params.set_no_context(true);
    state
        .full(params, &samples)
        .map_err(|error| format!("Whisper-Transkription fehlgeschlagen: {error}"))?;

    let count = state.full_n_segments();
    let mut text = String::new();
    for index in 0..count {
        let segment = state
            .get_segment(index)
            .ok_or_else(|| format!("Whisper-Segment {index} ist nicht verfügbar"))?;
        let segment = segment.to_str().map_err(|error| {
            format!("Whisper-Segment {index} konnte nicht gelesen werden: {error}")
        })?;
        let segment = segment.trim();
        if !segment.is_empty() {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(segment);
        }
    }
    Ok(text.trim().to_owned())
}

fn write_response(output: &mut impl Write, status: u8, body: &[u8]) -> Result<(), String> {
    let mut frame = Vec::with_capacity(body.len() + 1);
    frame.push(status);
    frame.extend_from_slice(body);
    write_frame(output, &frame)
        .map_err(|error| format!("Worker-Ausgabe fehlgeschlagen: {error}"))?;
    output
        .flush()
        .map_err(|error| format!("Worker-Ausgabe konnte nicht geleert werden: {error}"))
}

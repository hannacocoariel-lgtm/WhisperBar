use std::io::BufReader;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use whisperbar_ipc::{read_frame, write_frame};

const RESPONSE_OK: u8 = 0;
const RESPONSE_ERROR: u8 = 1;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

enum Request {
    Transcribe(PathBuf),
    Shutdown,
}

pub enum Event {
    Ready,
    Failed(String),
    Completed {
        audio_path: PathBuf,
        result: Result<String, String>,
    },
}

pub struct AsrClient {
    requests: Sender<Request>,
    events: Receiver<Event>,
}

impl AsrClient {
    pub fn start(worker_path: PathBuf, model_path: PathBuf) -> Self {
        let (request_tx, request_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let spawn_events = event_tx.clone();
        if let Err(error) = thread::Builder::new()
            .name("WhisperBar-ASR-IPC".to_owned())
            .spawn(move || run_worker(worker_path, model_path, request_rx, event_tx))
        {
            let _ = spawn_events.send(Event::Failed(format!(
                "ASR-Worker-Thread konnte nicht gestartet werden: {error}"
            )));
        }
        Self {
            requests: request_tx,
            events: event_rx,
        }
    }

    pub fn transcribe(&self, audio_path: PathBuf) -> Result<(), String> {
        self.requests
            .send(Request::Transcribe(audio_path))
            .map_err(|error| format!("ASR-Worker ist nicht erreichbar: {error}"))
    }

    pub fn try_event(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }
}

impl Drop for AsrClient {
    fn drop(&mut self) {
        let _ = self.requests.send(Request::Shutdown);
    }
}

fn run_worker(
    worker_path: PathBuf,
    model_path: PathBuf,
    requests: Receiver<Request>,
    events: Sender<Event>,
) {
    use std::os::windows::process::CommandExt;

    let mut command = Command::new(&worker_path);
    command
        .arg(&model_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            let _ = events.send(Event::Failed(format!(
                "ASR-Worker konnte nicht gestartet werden ({}): {error}",
                worker_path.display()
            )));
            return;
        }
    };
    let Some(mut input) = child.stdin.take() else {
        let _ = events.send(Event::Failed("stdin des ASR-Workers fehlt".to_owned()));
        let _ = child.kill();
        return;
    };
    let Some(output) = child.stdout.take() else {
        let _ = events.send(Event::Failed("stdout des ASR-Workers fehlt".to_owned()));
        let _ = child.kill();
        return;
    };
    let mut output = BufReader::new(output);
    match read_response(&mut output) {
        Ok(Ok(text)) if text == "ready" => {
            if events.send(Event::Ready).is_err() {
                let _ = child.kill();
                return;
            }
        }
        Ok(Ok(text)) => {
            let _ = events.send(Event::Failed(format!(
                "Unerwartete Antwort beim Start des ASR-Workers: {text}"
            )));
            let _ = child.kill();
            return;
        }
        Ok(Err(error)) | Err(error) => {
            let _ = events.send(Event::Failed(error));
            let _ = child.kill();
            return;
        }
    }

    while let Ok(request) = requests.recv() {
        match request {
            Request::Shutdown => {
                let _ = write_frame(&mut input, &[]);
                break;
            }
            Request::Transcribe(audio_path) => {
                let result = transcribe_request(&mut input, &mut output, &audio_path);
                if events
                    .send(Event::Completed { audio_path, result })
                    .is_err()
                {
                    break;
                }
            }
        }
    }
    drop(input);
    let _ = child.wait();
}

fn transcribe_request(
    input: &mut impl std::io::Write,
    output: &mut impl std::io::Read,
    audio_path: &std::path::Path,
) -> Result<String, String> {
    let path = audio_path
        .to_str()
        .ok_or_else(|| "Der WAV-Pfad ist keine gültige UTF-8-Zeichenfolge".to_owned())?;
    write_frame(input, path.as_bytes()).map_err(|error| {
        format!("Audio-Pfad konnte nicht an den ASR-Worker gesendet werden: {error}")
    })?;
    input
        .flush()
        .map_err(|error| format!("ASR-Worker-Eingabe konnte nicht geleert werden: {error}"))?;
    read_response(output)?
}

fn read_response(input: &mut impl std::io::Read) -> Result<Result<String, String>, String> {
    let frame = read_frame(input)
        .map_err(|error| format!("ASR-Worker-Antwort konnte nicht gelesen werden: {error}"))?;
    let Some((&status, body)) = frame.split_first() else {
        return Err("ASR-Worker lieferte eine leere Antwort".to_owned());
    };
    let body = String::from_utf8(body.to_vec())
        .map_err(|error| format!("ASR-Worker lieferte ungültiges UTF-8: {error}"))?;
    match status {
        RESPONSE_OK => Ok(Ok(body)),
        RESPONSE_ERROR => Ok(Err(body)),
        other => Err(format!(
            "ASR-Worker lieferte unbekannten Statuscode {other}"
        )),
    }
}

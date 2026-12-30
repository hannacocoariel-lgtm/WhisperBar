#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
use std::sync::atomic::AtomicBool;
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};
#[cfg(target_os = "windows")]
use std::time::Duration;

#[cfg(not(target_os = "windows"))]
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use notify_rust::Notification;
use rust_glass::prelude::*;
use rust_glass::{ImageId, WindowIcon};

#[cfg(target_os = "windows")]
mod asr_client;
#[cfg(target_os = "windows")]
mod platform_windows;

const ICON_RGBA: &[u8] = include_bytes!("../../../assets/whisperbar-app-icon-64.rgba");
const ICON_WIDTH: u32 = 64;
const DOCK_WIDTH: f32 = 280.0;
const DOCK_HEIGHT: f32 = 62.0;
const DASHBOARD_WIDTH: f32 = 620.0;
const DASHBOARD_HEIGHT: f32 = 440.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
enum View {
    Hidden = 0,
    Dock = 1,
    Dashboard = 2,
}

impl View {
    fn from_code(value: u8) -> Self {
        match value {
            1 => Self::Dock,
            2 => Self::Dashboard,
            _ => Self::Hidden,
        }
    }
}

const HOTKEY_PENDING: u8 = 0;
const HOTKEY_REGISTERED: u8 = 1;
const HOTKEY_FAILED: u8 = 2;
const HOTKEY_UNAVAILABLE: u8 = 3;

struct SharedState {
    requested_view: AtomicU8,
    #[cfg(target_os = "windows")]
    cancel_requested: AtomicBool,
    dock_hotkey: AtomicU8,
    dashboard_hotkey: AtomicU8,
}

struct WhisperBarApp {
    shared: Arc<SharedState>,
    current_view: View,
    icon: Option<ImageId>,
    #[cfg(not(target_os = "windows"))]
    hotkey_manager: Option<GlobalHotKeyManager>,
    #[cfg(target_os = "windows")]
    hotkey_hook: Option<platform_windows::HotkeyHook>,
    #[cfg(target_os = "windows")]
    audio_capture: Option<whisperbar_audio::AudioCapture>,
    #[cfg(target_os = "windows")]
    audio_status: Option<String>,
    #[cfg(target_os = "windows")]
    asr_client: Option<asr_client::AsrClient>,
    #[cfg(target_os = "windows")]
    hwnd: Option<isize>,
    #[cfg(target_os = "windows")]
    scale_factor: f64,
}

impl WhisperBarApp {
    fn new(initial_view: View) -> Self {
        Self {
            shared: Arc::new(SharedState {
                requested_view: AtomicU8::new(initial_view as u8),
                #[cfg(target_os = "windows")]
                cancel_requested: AtomicBool::new(false),
                dock_hotkey: AtomicU8::new(HOTKEY_PENDING),
                dashboard_hotkey: AtomicU8::new(HOTKEY_PENDING),
            }),
            current_view: initial_view,
            icon: None,
            #[cfg(not(target_os = "windows"))]
            hotkey_manager: None,
            #[cfg(target_os = "windows")]
            hotkey_hook: None,
            #[cfg(target_os = "windows")]
            audio_capture: None,
            #[cfg(target_os = "windows")]
            audio_status: None,
            #[cfg(target_os = "windows")]
            asr_client: None,
            #[cfg(target_os = "windows")]
            hwnd: None,
            #[cfg(target_os = "windows")]
            scale_factor: 1.0,
        }
    }

    fn request_view(&self, view: View, ctx: &mut Context) {
        self.shared
            .requested_view
            .store(view as u8, Ordering::Release);
        ctx.request_repaint();
    }

    fn hotkey_description(&self, dashboard: bool) -> String {
        let state = if dashboard {
            self.shared.dashboard_hotkey.load(Ordering::Acquire)
        } else {
            self.shared.dock_hotkey.load(Ordering::Acquire)
        };
        match state {
            HOTKEY_REGISTERED => "registriert".to_owned(),
            HOTKEY_FAILED => {
                "nicht registriert (belegt oder Registrierung fehlgeschlagen)".to_owned()
            }
            HOTKEY_UNAVAILABLE => "auf diesem Fenstersystem nicht unterstützt".to_owned(),
            _ => "wird registriert …".to_owned(),
        }
    }

    #[cfg(not(target_os = "windows"))]
    fn register_hotkeys(&mut self, ctx: &mut Context) {
        #[cfg(target_os = "linux")]
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            self.shared
                .dock_hotkey
                .store(HOTKEY_UNAVAILABLE, Ordering::Release);
            self.shared
                .dashboard_hotkey
                .store(HOTKEY_UNAVAILABLE, Ordering::Release);
            self.shared
                .requested_view
                .store(View::Dashboard as u8, Ordering::Release);
            return;
        }

        let dock = HotKey::new(Some(Modifiers::CONTROL), Code::KeyR);
        let dashboard = HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyD);
        let manager = match GlobalHotKeyManager::new() {
            Ok(manager) => manager,
            Err(error) => {
                self.shared
                    .dock_hotkey
                    .store(HOTKEY_FAILED, Ordering::Release);
                self.shared
                    .dashboard_hotkey
                    .store(HOTKEY_FAILED, Ordering::Release);
                self.shared
                    .requested_view
                    .store(View::Dashboard as u8, Ordering::Release);
                eprintln!(
                    "WhisperBar: globale Hotkeys konnten nicht initialisiert werden: {error}"
                );
                return;
            }
        };

        let dock_registered = manager.register(dock).is_ok();
        let dashboard_registered = manager.register(dashboard).is_ok();
        self.shared.dock_hotkey.store(
            if dock_registered {
                HOTKEY_REGISTERED
            } else {
                HOTKEY_FAILED
            },
            Ordering::Release,
        );
        self.shared.dashboard_hotkey.store(
            if dashboard_registered {
                HOTKEY_REGISTERED
            } else {
                HOTKEY_FAILED
            },
            Ordering::Release,
        );

        if !dock_registered {
            self.shared
                .requested_view
                .store(View::Dashboard as u8, Ordering::Release);
        }

        if let Some(waker) = ctx.waker() {
            let shared = Arc::clone(&self.shared);
            let dock_id = dock.id();
            let dashboard_id = dashboard.id();
            GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
                if event.state() != HotKeyState::Pressed {
                    return;
                }
                let current = View::from_code(shared.requested_view.load(Ordering::Acquire));
                let next = if event.id() == dock_id {
                    if current == View::Dock {
                        View::Hidden
                    } else {
                        View::Dock
                    }
                } else if event.id() == dashboard_id {
                    if current == View::Dashboard {
                        View::Hidden
                    } else {
                        View::Dashboard
                    }
                } else {
                    return;
                };
                shared.requested_view.store(next as u8, Ordering::Release);
                waker.wake();
            }));
            self.hotkey_manager = Some(manager);
        } else {
            self.shared
                .dock_hotkey
                .store(HOTKEY_UNAVAILABLE, Ordering::Release);
            self.shared
                .dashboard_hotkey
                .store(HOTKEY_UNAVAILABLE, Ordering::Release);
            self.shared
                .requested_view
                .store(View::Dashboard as u8, Ordering::Release);
        }
    }

    #[cfg(target_os = "windows")]
    fn register_hotkeys(&mut self, ctx: &mut Context) {
        if let Some(waker) = ctx.waker() {
            match platform_windows::install_hotkey_hook(Arc::clone(&self.shared), waker) {
                Ok(hook) => {
                    self.shared
                        .dock_hotkey
                        .store(HOTKEY_REGISTERED, Ordering::Release);
                    self.shared
                        .dashboard_hotkey
                        .store(HOTKEY_REGISTERED, Ordering::Release);
                    self.hotkey_hook = Some(hook);
                }
                Err(error) => {
                    self.shared
                        .dock_hotkey
                        .store(HOTKEY_FAILED, Ordering::Release);
                    self.shared
                        .dashboard_hotkey
                        .store(HOTKEY_FAILED, Ordering::Release);
                    eprintln!("WhisperBar: globaler Windows-Tastaturhook fehlgeschlagen: {error}");
                }
            }
        } else {
            self.shared
                .dock_hotkey
                .store(HOTKEY_UNAVAILABLE, Ordering::Release);
            self.shared
                .dashboard_hotkey
                .store(HOTKEY_UNAVAILABLE, Ordering::Release);
        }
    }

    fn show_startup_notification(&mut self) {
        let dock_ready = self.shared.dock_hotkey.load(Ordering::Acquire) == HOTKEY_REGISTERED;
        let body = if dock_ready {
            "Läuft im Hintergrund. Dock ein-/ausblenden: Strg+R. Dashboard: Strg+Shift+D."
        } else {
            "WhisperBar wurde gestartet. Der globale Hotkey ist nicht verfügbar; Details stehen im Dashboard."
        };
        let mut notification = Notification::new();
        notification.appname("WhisperBar");
        #[cfg(target_os = "windows")]
        {
            let icon = find_app_icon();
            if let Err(error) = platform_windows::register_toast_identity(icon.as_deref()) {
                eprintln!(
                    "WhisperBar: Windows-Toast-Identität konnte nicht eingerichtet werden: {error}"
                );
            }
            notification.app_id(platform_windows::TOAST_APP_ID);
            if let Some(path) = icon {
                notification.image_path(&path.to_string_lossy());
            }
        }
        let result = notification
            .summary("WhisperBar läuft im Hintergrund")
            .body(body)
            .show();
        if let Err(error) = result {
            eprintln!("WhisperBar: Startbenachrichtigung fehlgeschlagen: {error}");
            self.shared
                .requested_view
                .store(View::Dashboard as u8, Ordering::Release);
        }
    }

    #[cfg(target_os = "windows")]
    fn start_asr_worker(&mut self) {
        let worker_path = std::env::current_exe()
            .ok()
            .and_then(|executable| executable.parent().map(std::path::Path::to_path_buf))
            .map(|directory| directory.join("whisperbar-asr.exe"));
        let Some(worker_path) = worker_path else {
            self.audio_status = Some("Pfad des ASR-Workers konnte nicht ermittelt werden.".into());
            return;
        };
        let model_path = project_root().join("models/asr/ggml-large-v3-turbo-q5_0.bin");
        if !worker_path.is_file() {
            self.audio_status = Some(format!(
                "ASR-Worker fehlt: {}. Bitte scripts/build.ps1 erneut ausführen.",
                worker_path.display()
            ));
            return;
        }
        if !model_path.is_file() {
            self.audio_status = Some(format!(
                "ASR-Modell fehlt: {}. Bitte scripts/modelle-laden.ps1 ausführen.",
                model_path.display()
            ));
            return;
        }
        self.asr_client = Some(asr_client::AsrClient::start(worker_path, model_path));
        self.audio_status = Some("ASR-Modell wird offline geladen …".to_owned());
    }

    #[cfg(target_os = "windows")]
    fn handle_asr_events(&mut self) {
        let mut events = Vec::new();
        if let Some(client) = self.asr_client.as_ref() {
            while let Some(event) = client.try_event() {
                events.push(event);
            }
        }
        for event in events {
            match event {
                asr_client::Event::Ready => {
                    self.audio_status = Some("Offline-ASR ist bereit.".to_owned());
                }
                asr_client::Event::Failed(error) => self.audio_status = Some(error),
                asr_client::Event::Completed { audio_path, result } => match result {
                    Ok(text) if text.trim().is_empty() => {
                        self.audio_status =
                            Some("Kein gesprochener Text erkannt; nichts eingefügt.".to_owned());
                    }
                    Ok(text) => match platform_windows::send_unicode_text(&text) {
                        Ok(()) => {
                            let _ = std::fs::remove_file(audio_path);
                            self.audio_status =
                                Some("Transkript an der Einfügemarke eingefügt.".to_owned());
                        }
                        Err(error) => {
                            self.audio_status = Some(format!(
                                "Transkript konnte nicht an der Einfügemarke eingegeben werden: {error}. Die WAV-Sicherung bleibt erhalten."
                            ));
                        }
                    },
                    Err(error) => {
                        self.audio_status = Some(format!(
                            "ASR fehlgeschlagen: {error}. Die WAV-Sicherung bleibt erhalten."
                        ));
                    }
                },
            }
        }
    }

    fn draw_dock(&mut self, ctx: &mut Context) {
        let screen = ctx.screen;
        #[cfg(target_os = "windows")]
        let levels = self
            .audio_capture
            .as_ref()
            .map(whisperbar_audio::AudioCapture::waveform)
            .unwrap_or([0.0; 24]);
        #[cfg(not(target_os = "windows"))]
        let levels = [0.0f32; 24];
        {
            let mut background = ctx.background();
            background.fill(screen, Corner::Capsule, Color::hex(0x161616));
        }

        let mut action = None;
        let icon = self.icon;
        Panel::new("whisperbar-dock", screen)
            .corner(Corner::Capsule)
            .padding(10.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|row| {
                    row.spacing = 10.0;
                    let icon_response = row.allocate_response(vec2(36.0, 36.0), Sense::Click);
                    let uv = Rect::from_min_size(vec2(0.0, 0.0), vec2(1.0, 1.0));
                    if let Some(icon) = icon {
                        row.painter().image(
                            icon_response.rect,
                            Corner::Radius(10.0),
                            icon,
                            uv,
                            Color::WHITE,
                        );
                    } else {
                        row.painter().fill(
                            icon_response.rect,
                            Corner::Radius(10.0),
                            Color::hex(0xA8E6C3),
                        );
                    }
                    if icon_response.clicked() {
                        action = Some(View::Dashboard);
                    }

                    let wave = row.allocate_response(vec2(166.0, 38.0), Sense::Hover);
                    let bar_width = 2.0;
                    let gap = 4.0;
                    for (index, level) in levels.iter().copied().enumerate() {
                        let center_weight =
                            0.70 + 0.30 * (1.0 - ((index as f32 - 11.5).abs() / 11.5));
                        let height =
                            (2.0 + level.clamp(0.0, 1.0) * 25.0 * center_weight).clamp(2.0, 27.0);
                        let x = wave.rect.min.x + 5.0 + index as f32 * (bar_width + gap);
                        let y = wave.rect.center().y - height * 0.5;
                        row.painter().fill(
                            Rect::from_min_size(vec2(x, y), vec2(bar_width, height)),
                            Corner::Capsule,
                            Color::hex(0xA8E6C3),
                        );
                    }

                    let stop = row.allocate_response(vec2(36.0, 36.0), Sense::Click);
                    row.painter().fill(
                        stop.rect,
                        Corner::Radius(11.0),
                        if stop.hovered() {
                            Color::hex(0x3A3A3A)
                        } else {
                            Color::hex(0x292D2D)
                        },
                    );
                    row.painter().stroke(
                        stop.rect.shrink(0.5),
                        Corner::Radius(11.0),
                        0.8,
                        Color::hex(0x505656),
                    );
                    let center = stop.rect.center();
                    if stop.hovered() {
                        let red = Color::hex(0xE34E58);
                        row.painter().line(
                            vec2(center.x - 3.2, center.y - 5.0),
                            vec2(center.x + 4.0, center.y),
                            2.6,
                            red,
                        );
                        row.painter().line(
                            vec2(center.x + 4.0, center.y),
                            vec2(center.x - 3.2, center.y + 5.0),
                            2.6,
                            red,
                        );
                        row.painter().line(
                            vec2(center.x - 3.2, center.y + 5.0),
                            vec2(center.x - 3.2, center.y - 5.0),
                            2.6,
                            red,
                        );
                    } else {
                        row.painter().fill(
                            Rect::from_center_size(center, vec2(10.0, 10.0)),
                            Corner::Radius(2.0),
                            Color::hex(0xC7CBCB),
                        );
                    }
                    if stop.clicked() {
                        action = Some(View::Hidden);
                    }
                });
                ui.painter().stroke(
                    screen.shrink(1.0),
                    Corner::Capsule,
                    0.8,
                    Color::hex(0x393939),
                );
            });

        if let Some(view) = action {
            self.request_view(view, ctx);
        }
    }

    fn draw_dashboard(&mut self, ctx: &mut Context) {
        let screen = ctx.screen;
        {
            let mut background = ctx.background();
            background.fill(screen, 0.0, Color::hex(0x101315));
        }

        let dock_status = self.hotkey_description(false);
        let dashboard_status = self.hotkey_description(true);
        let mut action = None;
        Panel::new("whisperbar-dashboard", screen.shrink(8.0))
            .corner(Corner::Radius(24.0))
            .padding(24.0)
            .show(ctx, |ui| {
                ui.heading("WhisperBar");
                ui.secondary("Lokales Diktat · Windows / Linux X11");
                ui.separator();
                ui.subheading("Status");
                ui.label("Anwendung: gestartet");
                ui.label(&format!("Dock ein/aus · Strg+R: {dock_status}"));
                ui.label(&format!(
                    "Dashboard ein/aus · Strg+Shift+D: {dashboard_status}"
                ));
                #[cfg(target_os = "windows")]
                {
                    let status = self.audio_status.as_deref().unwrap_or_else(|| {
                        if self.audio_capture.is_some() {
                            "Aufnahme läuft"
                        } else {
                            "Bereit (Aufnahme startet mit Strg+R)"
                        }
                    });
                    ui.label(&format!("Mikrofon: {status}"));
                    ui.label("Lokale Transkription: Whisper large-v3-turbo Q5_0");
                    ui.label(
                        "Textausgabe: Unicode-Tasteneingabe; Zwischenablage bleibt unverändert.",
                    );
                }
                #[cfg(not(target_os = "windows"))]
                {
                    ui.label("Mikrofon: Aufnahme ist nur für Windows eingebunden.");
                    ui.label("Diktat und Texteingabe: nur in der Windows-Version verfügbar.");
                }
                ui.separator();
                ui.secondary(
                    "Die Waveform wird ausschließlich aus echten Eingabepegeln gezeichnet.",
                );
                ui.horizontal(|row| {
                    if row.prominent_button("Dock öffnen").clicked() {
                        action = Some(View::Dock);
                    }
                    if row.button("Im Hintergrund ausblenden").clicked() {
                        action = Some(View::Hidden);
                    }
                });
            });

        if let Some(view) = action {
            self.request_view(view, ctx);
        }
    }
}

#[cfg(target_os = "windows")]
fn find_app_icon() -> Option<std::path::PathBuf> {
    let executable = std::env::current_exe().ok()?;
    for directory in executable.ancestors() {
        for candidate in [
            directory.join("whisperbar-app-icon.png"),
            directory.join("assets/whisperbar-app-icon.png"),
        ] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn project_root() -> std::path::PathBuf {
    if let Ok(executable) = std::env::current_exe()
        && let Some(root) = executable
            .ancestors()
            .find(|directory| directory.join("models/models.json").is_file())
    {
        return root.to_path_buf();
    }
    std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."))
}

#[cfg(target_os = "windows")]
fn save_audio_backup(
    recording: &whisperbar_audio::AudioRecording,
) -> Result<std::path::PathBuf, String> {
    use std::time::{SystemTime, UNIX_EPOCH};

    let directory = project_root().join("data/recordings");
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Backupordner konnte nicht angelegt werden: {error}"))?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let path = directory.join(format!("whisperbar-untranscribed-{timestamp}.wav"));
    recording
        .write_wav(&path)
        .map_err(|error| error.to_string())?;
    Ok(path)
}

#[cfg(target_os = "windows")]
fn cleanup_expired_audio_backups() {
    let directory = project_root().join("data/recordings");
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name
            .to_string_lossy()
            .starts_with("whisperbar-untranscribed-")
        {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let expired = metadata
            .modified()
            .ok()
            .and_then(|modified| std::time::SystemTime::now().duration_since(modified).ok())
            .is_some_and(|age| age > Duration::from_secs(24 * 60 * 60));
        if expired {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

impl App for WhisperBarApp {
    fn setup(&mut self, ctx: &mut Context) {
        ctx.theme.dark = true;
        ctx.theme.accent = Color::hex(0xA8E6C3);
        self.icon = Some(ctx.add_image(ICON_WIDTH, ICON_WIDTH, ICON_RGBA.to_vec()));
        self.register_hotkeys(ctx);
        #[cfg(target_os = "windows")]
        self.start_asr_worker();
        self.show_startup_notification();
    }

    fn close_requested(&mut self, ctx: &mut Context) -> bool {
        self.request_view(View::Hidden, ctx);
        false
    }

    fn window_created(&mut self, window: &rust_glass::winit::window::Window) {
        #[cfg(target_os = "windows")]
        {
            self.scale_factor = window.scale_factor();
            self.hwnd = platform_windows::hwnd_from_window(window);
            if let Some(hwnd) = self.hwnd {
                let initial = if self.current_view == View::Dashboard {
                    View::Dashboard
                } else {
                    View::Dock
                };
                platform_windows::prepare_window(hwnd, initial, self.scale_factor);
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = window;
    }

    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        #[cfg(target_os = "windows")]
        self.handle_asr_events();
        let requested = View::from_code(self.shared.requested_view.load(Ordering::Acquire));
        #[cfg(target_os = "windows")]
        let cancel_recording = requested == View::Hidden
            && self.current_view == View::Dock
            && self.shared.cancel_requested.swap(false, Ordering::AcqRel);
        if requested != self.current_view {
            #[cfg(target_os = "windows")]
            {
                if requested == View::Dock && self.current_view != View::Dock {
                    cleanup_expired_audio_backups();
                    self.audio_status = None;
                    match whisperbar_audio::AudioCapture::start() {
                        Ok(capture) => self.audio_capture = Some(capture),
                        Err(error) => {
                            self.audio_status = Some(error.to_string());
                            self.shared
                                .requested_view
                                .store(View::Dashboard as u8, Ordering::Release);
                        }
                    }
                } else if requested != View::Dock
                    && self.audio_capture.is_some()
                    && let Some(capture) = self.audio_capture.take()
                {
                    if cancel_recording {
                        drop(capture);
                        self.audio_status = Some("Aufnahme abgebrochen; nichts eingefügt.".into());
                    } else {
                        self.audio_status = Some(match capture.stop() {
                            Ok(recording) => {
                                let duration = recording.duration_seconds();
                                match save_audio_backup(&recording) {
                                    Ok(path) => match self
                                        .asr_client
                                        .as_ref()
                                        .map(|client| client.transcribe(path.clone()))
                                    {
                                        Some(Ok(())) => format!(
                                            "{duration:.1} s aufgenommen; lokale Transkription läuft."
                                        ),
                                        Some(Err(error)) => format!(
                                            "{duration:.1} s gesichert, ASR-Anfrage fehlgeschlagen: {error}"
                                        ),
                                        None => format!(
                                            "{duration:.1} s gesichert unter {}. ASR-Worker ist nicht verfügbar.",
                                            path.display()
                                        ),
                                    },
                                    Err(error) => format!(
                                        "{duration:.1} s aufgenommen, aber Backup fehlgeschlagen: {error}"
                                    ),
                                }
                            }
                            Err(error) => error.to_string(),
                        });
                    }
                }
            }
            self.current_view = requested;
            #[cfg(target_os = "windows")]
            if let Some(hwnd) = self.hwnd {
                platform_windows::apply_view(hwnd, requested, self.scale_factor);
            } else if requested == View::Hidden {
                ctx.hide_window();
            } else {
                ctx.show_window();
            }
            #[cfg(not(target_os = "windows"))]
            if requested == View::Hidden {
                ctx.hide_window();
            } else {
                ctx.show_window();
            }
        }

        match self.current_view {
            View::Hidden => {}
            View::Dock => {
                self.draw_dock(ctx);
                #[cfg(target_os = "windows")]
                if self.audio_capture.is_some() {
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
            }
            View::Dashboard => self.draw_dashboard(ctx),
        }
    }
}

fn main() -> Result<(), String> {
    let dashboard = std::env::args().any(|arg| arg == "--dashboard");
    let initial_view = if dashboard {
        View::Dashboard
    } else {
        View::Hidden
    };
    let (width, height) = if dashboard {
        (DASHBOARD_WIDTH, DASHBOARD_HEIGHT)
    } else {
        (DOCK_WIDTH, DOCK_HEIGHT)
    };
    let options = Options {
        title: "WhisperBar".into(),
        size: (width, height),
        visible: dashboard,
        icon: Some(WindowIcon {
            width: ICON_WIDTH,
            height: ICON_WIDTH,
            rgba: ICON_RGBA.to_vec(),
        }),
        low_power: true,
        ..Default::default()
    };
    run(options, WhisperBarApp::new(initial_view))
}

use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rust_glass::Waker;
use rust_glass::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use rust_glass::winit::window::Window;

use super::{DASHBOARD_HEIGHT, DASHBOARD_WIDTH, DOCK_HEIGHT, DOCK_WIDTH, SharedState, View};

type Hwnd = *mut c_void;
type Hmonitor = *mut c_void;
type Hrgn = *mut c_void;
type Hhook = *mut c_void;
type Hinstance = *mut c_void;
type Hkey = *mut c_void;
type KeyboardHookProc = unsafe extern "system" fn(i32, usize, isize) -> isize;

const GWL_STYLE: i32 = -16;
const GWL_EXSTYLE: i32 = -20;
const WS_POPUP: i32 = 0x8000_0000u32 as i32;
const WS_OVERLAPPEDWINDOW: i32 = 0x00CF_0000;
const WS_EX_TOPMOST: i32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: i32 = 0x0000_0080;
const WS_EX_APPWINDOW: i32 = 0x0004_0000;
const WS_EX_NOACTIVATE: i32 = 0x0800_0000u32 as i32;
const SW_HIDE: i32 = 0;
const SW_SHOWNORMAL: i32 = 1;
const SW_SHOWNOACTIVATE: i32 = 4;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;
const SWP_SHOWWINDOW: u32 = 0x0040;
const SPI_GETWORKAREA: u32 = 0x0030;
const MONITOR_DEFAULTTONEAREST: u32 = 2;
const HWND_TOP: Hwnd = null_mut();
const HWND_TOPMOST: Hwnd = -1isize as Hwnd;
const WH_KEYBOARD_LL: i32 = 13;
const HC_ACTION: i32 = 0;
const WM_KEYDOWN: usize = 0x0100;
const WM_KEYUP: usize = 0x0101;
const WM_SYSKEYDOWN: usize = 0x0104;
const WM_SYSKEYUP: usize = 0x0105;
const WM_QUIT: u32 = 0x0012;
const PM_NOREMOVE: u32 = 0;
const VK_CONTROL: i32 = 0x11;
const VK_SHIFT: i32 = 0x10;
const VK_MENU: i32 = 0x12;
const VK_ESCAPE: u32 = 0x1B;
const VK_R: u32 = 0x52;
const VK_D: u32 = 0x44;
const INPUT_KEYBOARD: u32 = 1;
const KEYEVENTF_KEYUP: u32 = 0x0002;
const KEYEVENTF_UNICODE: u32 = 0x0004;
const REG_SZ: u32 = 1;
const KEY_SET_VALUE: u32 = 0x0002;
const HKEY_CURRENT_USER: Hkey = 0x8000_0001usize as Hkey;
pub(super) const TOAST_APP_ID: &str = "WhisperBar.Desktop";

static HOOK_STATE: OnceLock<Arc<SharedState>> = OnceLock::new();
static HOOK_WAKER: OnceLock<Waker> = OnceLock::new();
static SUPPRESS_R_KEYUP: AtomicBool = AtomicBool::new(false);
static SUPPRESS_D_KEYUP: AtomicBool = AtomicBool::new(false);
static SUPPRESS_ESCAPE_KEYUP: AtomicBool = AtomicBool::new(false);

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct WinRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct WinPoint {
    x: i32,
    y: i32,
}

#[repr(C)]
struct MonitorInfo {
    size: u32,
    monitor: WinRect,
    work: WinRect,
    flags: u32,
}

#[repr(C)]
#[derive(Default)]
struct WinMessage {
    hwnd: Hwnd,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    point: WinPoint,
    private: u32,
}

#[repr(C)]
struct KeyboardLowLevelHookData {
    virtual_key: u32,
    scan_code: u32,
    flags: u32,
    time: u32,
    extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct KeyboardInput {
    virtual_key: u16,
    scan_code: u16,
    flags: u32,
    time: u32,
    extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MouseInput {
    dx: i32,
    dy: i32,
    mouse_data: u32,
    flags: u32,
    time: u32,
    extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HardwareInput {
    message: u32,
    low_parameter: u16,
    high_parameter: u16,
}

#[repr(C)]
union InputData {
    mouse: MouseInput,
    keyboard: KeyboardInput,
    hardware: HardwareInput,
}

#[repr(C)]
struct Input {
    input_type: u32,
    data: InputData,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowLongW(hwnd: Hwnd, index: i32) -> i32;
    fn SetWindowLongW(hwnd: Hwnd, index: i32, value: i32) -> i32;
    fn SetWindowPos(
        hwnd: Hwnd,
        insert_after: Hwnd,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
    fn ShowWindow(hwnd: Hwnd, command: i32) -> i32;
    fn SetForegroundWindow(hwnd: Hwnd) -> i32;
    fn SetWindowRgn(hwnd: Hwnd, region: Hrgn, redraw: i32) -> i32;
    fn GetCursorPos(point: *mut WinPoint) -> i32;
    fn MonitorFromPoint(point: WinPoint, flags: u32) -> Hmonitor;
    fn GetMonitorInfoW(monitor: Hmonitor, info: *mut MonitorInfo) -> i32;
    fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, win_ini: u32) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn SetWindowsHookExW(
        id_hook: i32,
        procedure: Option<KeyboardHookProc>,
        module: Hinstance,
        thread_id: u32,
    ) -> Hhook;
    fn UnhookWindowsHookEx(hook: Hhook) -> i32;
    fn CallNextHookEx(hook: Hhook, code: i32, w_param: usize, l_param: isize) -> isize;
    fn GetAsyncKeyState(key: i32) -> i16;
    fn GetMessageW(message: *mut WinMessage, hwnd: Hwnd, min: u32, max: u32) -> i32;
    fn PeekMessageW(message: *mut WinMessage, hwnd: Hwnd, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(message: *const WinMessage) -> i32;
    fn DispatchMessageW(message: *const WinMessage) -> isize;
    fn PostThreadMessageW(thread_id: u32, message: u32, w_param: usize, l_param: isize) -> i32;
    fn SendInput(count: u32, inputs: *const Input, input_size: i32) -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
    fn GetModuleHandleW(module_name: *const u16) -> Hinstance;
    fn GetLastError() -> u32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegCreateKeyExW(
        key: Hkey,
        subkey: *const u16,
        reserved: u32,
        class: *mut u16,
        options: u32,
        access: u32,
        security: *mut c_void,
        result: *mut Hkey,
        disposition: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        key: Hkey,
        name: *const u16,
        reserved: u32,
        value_type: u32,
        data: *const u8,
        data_bytes: u32,
    ) -> i32;
    fn RegCloseKey(key: Hkey) -> i32;
}

pub(super) struct HotkeyHook {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl Drop for HotkeyHook {
    fn drop(&mut self) {
        // SAFETY: the id belongs to this live hook thread; WM_QUIT asks its message loop to unhook and exit.
        unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub(super) fn install_hotkey_hook(
    shared: Arc<SharedState>,
    waker: Waker,
) -> Result<HotkeyHook, String> {
    HOOK_STATE
        .set(shared)
        .map_err(|_| "Der WhisperBar-Hookstatus wurde bereits initialisiert".to_owned())?;
    HOOK_WAKER
        .set(waker)
        .map_err(|_| "Der WhisperBar-UI-Waker wurde bereits initialisiert".to_owned())?;

    let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
    let thread = thread::Builder::new()
        .name("WhisperBar-Keyboard-Hook".to_owned())
        .spawn(move || {
            let thread_id = unsafe { GetCurrentThreadId() };
            // Ensure the thread has a message queue before publishing its id to the owner.
            let mut message = WinMessage::default();
            unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_NOREMOVE) };
            let module = unsafe { GetModuleHandleW(null_mut()) };
            let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), module, 0) };
            if hook.is_null() {
                let error = unsafe { GetLastError() };
                let _ = ready_sender.send(Err(format!(
                    "SetWindowsHookExW schlug fehl (Win32-Fehler {error})"
                )));
                return;
            }
            if ready_sender.send(Ok(thread_id)).is_err() {
                unsafe { UnhookWindowsHookEx(hook) };
                return;
            }

            loop {
                let result = unsafe { GetMessageW(&mut message, null_mut(), 0, 0) };
                if result <= 0 {
                    break;
                }
                unsafe {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            // SAFETY: this thread owns the hook and releases it after leaving its message loop.
            unsafe { UnhookWindowsHookEx(hook) };
        })
        .map_err(|error| format!("Hook-Thread konnte nicht gestartet werden: {error}"))?;

    match ready_receiver.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(thread_id)) => Ok(HotkeyHook {
            thread_id,
            thread: Some(thread),
        }),
        Ok(Err(error)) => {
            let _ = thread.join();
            Err(error)
        }
        Err(error) => Err(format!("Keine Rückmeldung vom Hook-Thread: {error}")),
    }
}

unsafe extern "system" fn keyboard_hook(code: i32, message: usize, data: isize) -> isize {
    if code == HC_ACTION {
        // SAFETY: Windows supplies a valid KBDLLHOOKSTRUCT for HC_ACTION keyboard messages.
        let key = unsafe { &*(data as *const KeyboardLowLevelHookData) };
        if message == WM_KEYUP || message == WM_SYSKEYUP {
            if key.virtual_key == VK_R && SUPPRESS_R_KEYUP.swap(false, Ordering::AcqRel) {
                return 1;
            }
            if key.virtual_key == VK_D && SUPPRESS_D_KEYUP.swap(false, Ordering::AcqRel) {
                return 1;
            }
            if key.virtual_key == VK_ESCAPE && SUPPRESS_ESCAPE_KEYUP.swap(false, Ordering::AcqRel) {
                return 1;
            }
        }

        if message == WM_KEYDOWN || message == WM_SYSKEYDOWN {
            if key.virtual_key == VK_ESCAPE {
                let recording = HOOK_STATE.get().is_some_and(|shared| {
                    View::from_code(shared.requested_view.load(Ordering::Acquire)) == View::Dock
                });
                if recording || SUPPRESS_ESCAPE_KEYUP.load(Ordering::Acquire) {
                    if recording && !SUPPRESS_ESCAPE_KEYUP.swap(true, Ordering::AcqRel) {
                        if let Some(shared) = HOOK_STATE.get() {
                            shared.cancel_requested.store(true, Ordering::Release);
                            shared
                                .requested_view
                                .store(View::Hidden as u8, Ordering::Release);
                        }
                        if let Some(waker) = HOOK_WAKER.get() {
                            waker.wake();
                        }
                    }
                    return 1;
                }
            }
            let control = unsafe { GetAsyncKeyState(VK_CONTROL) } < 0;
            let shift = unsafe { GetAsyncKeyState(VK_SHIFT) } < 0;
            let alt = unsafe { GetAsyncKeyState(VK_MENU) } < 0;
            if control && !shift && !alt && key.virtual_key == VK_R {
                if !SUPPRESS_R_KEYUP.swap(true, Ordering::AcqRel) {
                    toggle_requested_view(View::Dock);
                }
                return 1;
            }
            if control && shift && !alt && key.virtual_key == VK_D {
                if !SUPPRESS_D_KEYUP.swap(true, Ordering::AcqRel) {
                    toggle_requested_view(View::Dashboard);
                }
                return 1;
            }
        }
    }
    // SAFETY: unhandled key events are passed to the next installed keyboard hook.
    unsafe { CallNextHookEx(null_mut(), code, message, data) }
}

fn toggle_requested_view(target: View) {
    let Some(shared) = HOOK_STATE.get() else {
        return;
    };
    let current = View::from_code(shared.requested_view.load(Ordering::Acquire));
    let next = if current == target {
        View::Hidden
    } else {
        target
    };
    shared.requested_view.store(next as u8, Ordering::Release);
    if let Some(waker) = HOOK_WAKER.get() {
        waker.wake();
    }
}

pub(super) fn hwnd_from_window(window: &Window) -> Option<isize> {
    let handle = window.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Some(win32.hwnd.get()),
        _ => None,
    }
}

pub(super) fn prepare_window(hwnd: isize, initial: View, scale_factor: f64) {
    let hwnd = hwnd as Hwnd;
    match initial {
        View::Dashboard => configure_dashboard(hwnd),
        View::Dock | View::Hidden => configure_dock(hwnd),
    }
    position(hwnd, initial, scale_factor, false);
}

pub(super) fn apply_view(hwnd: isize, view: View, scale_factor: f64) {
    let hwnd = hwnd as Hwnd;
    match view {
        View::Hidden => {
            // SAFETY: hwnd is the live Win32 handle supplied by winit.
            unsafe { ShowWindow(hwnd, SW_HIDE) };
        }
        View::Dock => {
            configure_dock(hwnd);
            position(hwnd, View::Dock, scale_factor, true);
            // SAFETY: the dock is explicitly WS_EX_NOACTIVATE; this command also avoids focus.
            unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        }
        View::Dashboard => {
            configure_dashboard(hwnd);
            position(hwnd, View::Dashboard, scale_factor, true);
            // The dashboard is intentionally interactive and may take focus.
            // SAFETY: hwnd is the live Win32 handle supplied by winit.
            unsafe {
                ShowWindow(hwnd, SW_SHOWNORMAL);
                SetForegroundWindow(hwnd);
            }
        }
    }
}

fn configure_dock(hwnd: Hwnd) {
    // SAFETY: hwnd is a valid winit-created top-level window; style indices and bit flags are Win32 constants.
    unsafe {
        SetWindowLongW(hwnd, GWL_STYLE, WS_POPUP);
        let old = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let remove = WS_EX_APPWINDOW;
        let add = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        SetWindowLongW(hwnd, GWL_EXSTYLE, (old & !remove) | add);
    }
}

fn configure_dashboard(hwnd: Hwnd) {
    // SAFETY: hwnd is a valid winit-created top-level window; style indices and bit flags are Win32 constants.
    unsafe {
        SetWindowLongW(hwnd, GWL_STYLE, WS_OVERLAPPEDWINDOW);
        let old = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let remove = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        SetWindowLongW(hwnd, GWL_EXSTYLE, (old & !remove) | WS_EX_APPWINDOW);
        SetWindowRgn(hwnd, null_mut(), 1);
    }
}

fn position(hwnd: Hwnd, view: View, scale_factor: f64, show: bool) {
    let scale = scale_factor.clamp(1.0, 2.5);
    let (width, height) = match view {
        View::Dashboard => (DASHBOARD_WIDTH, DASHBOARD_HEIGHT),
        View::Dock | View::Hidden => (DOCK_WIDTH, DOCK_HEIGHT),
    };
    let width = (f64::from(width) * scale).round() as i32;
    let height = (f64::from(height) * scale).round() as i32;
    let area = active_work_area();
    let area_width = area.right - area.left;
    let area_height = area.bottom - area.top;
    let x = area.left + ((area_width - width) / 2).max(0);
    let y = match view {
        View::Dashboard => area.top + ((area_height - height) / 2).max(0),
        View::Dock | View::Hidden => area.bottom - height - (16.0 * scale).round() as i32,
    };

    let insert_after = if view == View::Dashboard {
        HWND_TOP
    } else {
        HWND_TOPMOST
    };
    let no_activate = view != View::Dashboard || !show;
    let flags = SWP_FRAMECHANGED
        | if show { SWP_SHOWWINDOW } else { 0 }
        | if no_activate { SWP_NOACTIVATE } else { 0 };
    // SAFETY: hwnd is valid and the requested bounds are derived from the current monitor work area.
    unsafe { SetWindowPos(hwnd, insert_after, x, y, width, height, flags) };
}

fn active_work_area() -> WinRect {
    // SAFETY: Win32 fills the monitor info only when the monitor handle and structure size are valid.
    unsafe {
        let mut cursor = WinPoint::default();
        if GetCursorPos(&mut cursor) != 0 {
            let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
            if !monitor.is_null() {
                let mut info = MonitorInfo {
                    size: size_of::<MonitorInfo>() as u32,
                    monitor: WinRect::default(),
                    work: WinRect::default(),
                    flags: 0,
                };
                if GetMonitorInfoW(monitor, &mut info) != 0 {
                    return info.work;
                }
            }
        }

        let mut work = WinRect::default();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut WinRect).cast(), 0) != 0 {
            return work;
        }
        WinRect {
            left: 0,
            top: 0,
            right: GetSystemMetrics(0),
            bottom: GetSystemMetrics(1),
        }
    }
}

pub(super) fn send_unicode_text(text: &str) -> Result<(), String> {
    let unit_count = text.encode_utf16().count();
    if unit_count == 0 {
        return Ok(());
    }
    let input_count = unit_count
        .checked_mul(2)
        .and_then(|count| u32::try_from(count).ok())
        .ok_or_else(|| "Transkript ist zu lang für die Windows-Eingabeschnittstelle".to_owned())?;
    let mut inputs = Vec::with_capacity(input_count as usize);
    for unit in text.encode_utf16() {
        let down = KeyboardInput {
            virtual_key: 0,
            scan_code: unit,
            flags: KEYEVENTF_UNICODE,
            time: 0,
            extra_info: 0,
        };
        let up = KeyboardInput {
            flags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
            ..down
        };
        inputs.push(Input {
            input_type: INPUT_KEYBOARD,
            data: InputData { keyboard: down },
        });
        inputs.push(Input {
            input_type: INPUT_KEYBOARD,
            data: InputData { keyboard: up },
        });
    }

    // SAFETY: each INPUT uses the documented C layout and the vector remains alive for SendInput.
    let sent = unsafe { SendInput(input_count, inputs.as_ptr(), size_of::<Input>() as i32) };
    if sent == input_count {
        Ok(())
    } else {
        Err(format!(
            "Windows hat nur {sent} von {input_count} Unicode-Eingabeereignissen angenommen; Zielfenster möglicherweise erhöht oder nicht textfähig"
        ))
    }
}

pub(super) fn register_toast_identity(icon_path: Option<&Path>) -> Result<(), String> {
    let key_path: Vec<u16> = format!(r"Software\Classes\AppUserModelId\{TOAST_APP_ID}")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut key = null_mut();
    let mut disposition = 0u32;
    // SAFETY: all strings are NUL-terminated UTF-16 and output pointers refer to initialized locals.
    let result = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key_path.as_ptr(),
            0,
            null_mut(),
            0,
            KEY_SET_VALUE,
            null_mut(),
            &mut key,
            &mut disposition,
        )
    };
    if result != 0 {
        return Err(format!(
            "AUMID-Registrierung fehlgeschlagen (Registry-Fehler {result})"
        ));
    }

    let display_result = set_registry_string(key, "DisplayName", "WhisperBar");
    let icon_result = match icon_path {
        Some(path) => set_registry_string(key, "IconUri", &path.to_string_lossy()),
        None => Ok(()),
    };
    // SAFETY: `key` was returned successfully by RegCreateKeyExW above.
    unsafe { RegCloseKey(key) };
    display_result?;
    icon_result
}

fn set_registry_string(key: Hkey, name: &str, value: &str) -> Result<(), String> {
    let name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let value: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_length = u32::try_from(value.len() * size_of::<u16>())
        .map_err(|_| "Registry-Textwert ist zu lang".to_owned())?;
    // SAFETY: both UTF-16 buffers are NUL-terminated and remain alive for the duration of the call.
    let result = unsafe {
        RegSetValueExW(
            key,
            name.as_ptr(),
            0,
            REG_SZ,
            value.as_ptr().cast(),
            byte_length,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(format!(
            "AUMID-Wert konnte nicht geschrieben werden (Registry-Fehler {result})"
        ))
    }
}

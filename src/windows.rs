//! Windows hotkey registration, tray icon, and input injection.

use std::{io, mem, ptr, thread, time::Duration};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, MOD_NOREPEAT,
            MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEINPUT, RegisterHotKey,
            SendInput, UnregisterHotKey, VK_LEFT,
        },
        Shell::{
            NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETVERSION,
            NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
        },
        WindowsAndMessaging::{
            AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
            DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetCursorPos, GetMessageW,
            GetWindowLongPtrW, HWND_MESSAGE, IDI_APPLICATION, LoadIconW, MF_SEPARATOR, MF_STRING,
            MSG, PostQuitMessage, RegisterClassW, SetForegroundWindow, SetWindowLongPtrW,
            TPM_BOTTOMALIGN, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_COMMAND,
            WM_DESTROY, WM_HOTKEY, WM_RBUTTONUP, WM_USER, WNDCLASSW,
        },
    },
};

use crate::{
    Binding, Config, DEFAULT_CONFIG_FILE, Error, InputAction, InputDelay, MouseMove, Result,
};

const TRAY_ICON_ID: u32 = 1;
const WM_TRAY_ICON: u32 = WM_USER + 1;
const MENU_RELOAD_CONFIG: usize = 1;
const MENU_QUIT: usize = 2;

pub(crate) fn run(config: &Config) -> Result<()> {
    let hwnd = create_message_window()?;
    let registration = HotkeyRegistration::register(hwnd, config)?;
    let tray_icon = TrayIcon::add(hwnd)?;
    let mut state = Box::new(AppState {
        hwnd,
        config: config.clone(),
    });

    // SAFETY: `hwnd` is a live window created on this thread. The stored pointer
    // remains valid until it is cleared immediately after the message loop exits.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&raw mut *state).cast::<()>() as isize);
    }

    let result = message_loop();

    // SAFETY: `hwnd` is still owned by this function; clearing user data prevents
    // later messages from observing a dangling pointer during teardown.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    }

    drop(tray_icon);
    drop(registration);
    drop(state);

    // SAFETY: `hwnd` was created by `create_message_window` and is no longer
    // referenced by application state.
    unsafe {
        DestroyWindow(hwnd);
    }

    result
}

struct AppState {
    hwnd: HWND,
    config: Config,
}

impl AppState {
    fn handle_hotkey(&self, hotkey_id: i32) {
        if let Some(binding) = self.config.binding_by_hotkey_id(hotkey_id)
            && let Err(error) = send_action(binding.action())
        {
            show_error_message(self.hwnd, "Input injection failed", &error.to_string());
        }
    }

    fn reload_config(&mut self) {
        match Config::from_file_or_default(DEFAULT_CONFIG_FILE) {
            Ok(config) => {
                self.config = config;
            }
            Err(error) => {
                show_error_message(
                    self.hwnd,
                    "Could not reload config.toml",
                    &error.to_string(),
                );
            }
        }
    }
}

struct HotkeyRegistration {
    hwnd: HWND,
    ids: [i32; crate::config::BINDING_COUNT],
    len: usize,
}

impl HotkeyRegistration {
    fn register(hwnd: HWND, config: &Config) -> Result<Self> {
        let mut ids = [0; crate::config::BINDING_COUNT];
        let mut len = 0;

        for binding in config.bindings() {
            let id = binding.id().as_i32();

            if ids[..len].contains(&id) {
                return Err(Error::DuplicateHotkeyId(binding.id().get()));
            }

            register_hotkey(hwnd, *binding)?;
            ids[len] = id;
            len += 1;
        }

        Ok(Self { hwnd, ids, len })
    }
}

impl Drop for HotkeyRegistration {
    fn drop(&mut self) {
        for id in &self.ids[..self.len] {
            // SAFETY: The id was registered against `self.hwnd` by
            // `register_hotkey`; unregistering uses the same pair.
            unsafe {
                let _ = UnregisterHotKey(self.hwnd, *id);
            }
        }
    }
}

struct TrayIcon {
    hwnd: HWND,
}

impl TrayIcon {
    fn add(hwnd: HWND) -> Result<Self> {
        let mut data = notify_icon_data(hwnd);

        // SAFETY: `data` is initialized with a valid owner window, icon id,
        // callback message, tooltip buffer, and a stock application icon.
        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &raw const data) };
        if added == 0 {
            return Err(Error::TrayIcon {
                operation: "add tray icon",
                source: io::Error::last_os_error(),
            });
        }

        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        // SAFETY: The icon has just been added; setting the version only changes
        // shell callback behavior. Failing here is non-fatal for basic tray use.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &raw const data);
        }

        Ok(Self { hwnd })
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        let data = notify_icon_data(self.hwnd);

        // SAFETY: The icon id/window pair matches the one used in `add`.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &raw const data);
        }
    }
}

fn create_message_window() -> Result<HWND> {
    let class_name = wide_null("f-ls-windows-tray-window");
    let window_name = wide_null("f-ls-windows");

    // SAFETY: A null module name requests the current executable module.
    let instance = unsafe { GetModuleHandleW(ptr::null()) };
    if instance.is_null() {
        return Err(Error::WindowClass {
            source: io::Error::last_os_error(),
        });
    }

    let window_class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        lpszClassName: class_name.as_ptr(),
        ..WNDCLASSW::default()
    };

    // SAFETY: `window_class` points to a fully initialized class definition and
    // `class_name` remains alive for the duration of the call.
    let class_atom = unsafe { RegisterClassW(&raw const window_class) };
    if class_atom == 0 {
        return Err(Error::WindowClass {
            source: io::Error::last_os_error(),
        });
    }

    // SAFETY: Class and window names are valid null-terminated UTF-16 strings.
    // `HWND_MESSAGE` creates a message-only hidden window.
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            window_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            ptr::null_mut(),
            instance,
            ptr::null(),
        )
    };

    if hwnd.is_null() {
        return Err(Error::WindowCreate {
            source: io::Error::last_os_error(),
        });
    }

    Ok(hwnd)
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    match message {
        WM_HOTKEY => {
            if let Some(state) = unsafe { app_state(hwnd) } {
                let hotkey_id = i32::try_from(w_param).unwrap_or_default();
                state.handle_hotkey(hotkey_id);
            }
            0
        }
        WM_COMMAND => {
            if let Some(state) = unsafe { app_state(hwnd) } {
                match w_param & 0xffff {
                    MENU_RELOAD_CONFIG => state.reload_config(),
                    MENU_QUIT => unsafe {
                        PostQuitMessage(0);
                    },
                    _ => {}
                }
            }
            0
        }
        WM_TRAY_ICON => {
            if u32::try_from(l_param).unwrap_or_default() == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            }
            0
        }
        WM_DESTROY => {
            // SAFETY: Posting quit from the owner thread is the standard way to
            // end the message loop after the hidden window is destroyed.
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        _ => {
            // SAFETY: Unhandled messages are delegated to the system default
            // window procedure with the original parameters.
            unsafe { DefWindowProcW(hwnd, message, w_param, l_param) }
        }
    }
}

unsafe fn app_state(hwnd: HWND) -> Option<&'static mut AppState> {
    // SAFETY: The pointer is written by `run` and cleared before the pointed
    // value is dropped.
    let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut AppState;

    if state.is_null() {
        None
    } else {
        // SAFETY: The pointer is valid while the message loop runs on this
        // thread, and all access is serialized by the Win32 message loop.
        Some(unsafe { &mut *state })
    }
}

fn show_tray_menu(hwnd: HWND) {
    // SAFETY: Creating a popup menu does not depend on external state.
    let menu = unsafe { CreatePopupMenu() };
    if menu.is_null() {
        show_error_message(
            hwnd,
            "Tray menu failed",
            &io::Error::last_os_error().to_string(),
        );
        return;
    }

    let reload = wide_null("Reload config.toml");
    let quit = wide_null("Quit");

    // SAFETY: `menu` is valid, and the menu item strings are live for the calls.
    unsafe {
        AppendMenuW(menu, MF_STRING, MENU_RELOAD_CONFIG, reload.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(menu, MF_STRING, MENU_QUIT, quit.as_ptr());
    }

    let mut point = POINT { x: 0, y: 0 };

    // SAFETY: `point` is valid writable memory.
    let has_cursor = unsafe { GetCursorPos(&raw mut point) };
    if has_cursor != 0 {
        // SAFETY: The hidden window owns the tray icon. Foreground activation is
        // required so the popup menu dismisses correctly when focus changes.
        unsafe {
            SetForegroundWindow(hwnd);
            TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                point.x,
                point.y,
                0,
                hwnd,
                ptr::null(),
            );
        }
    }

    // SAFETY: `menu` was created by `CreatePopupMenu` in this function.
    unsafe {
        DestroyMenu(menu);
    }
}

fn notify_icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: u32::try_from(mem::size_of::<NOTIFYICONDATAW>())
            .expect("NOTIFYICONDATAW size fits in u32"),
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_ICON,
        // SAFETY: `IDI_APPLICATION` is a stock icon resource.
        hIcon: unsafe { LoadIconW(ptr::null_mut(), IDI_APPLICATION) },
        ..NOTIFYICONDATAW::default()
    };

    fill_wide(&mut data.szTip, "f-ls-windows");
    data
}

fn register_hotkey(hwnd: HWND, binding: Binding) -> Result<()> {
    let modifiers = binding.hotkey().modifiers().bits() | MOD_NOREPEAT;

    // SAFETY: `hwnd` is a live window owned by the current thread, and the
    // id/modifier/vk values are plain Windows scalar parameters.
    let ok = unsafe {
        RegisterHotKey(
            hwnd,
            binding.id().as_i32(),
            modifiers,
            binding.hotkey().virtual_key(),
        )
    };

    if ok == 0 {
        return Err(Error::RegisterHotkey {
            id: binding.id().get(),
            source: io::Error::last_os_error(),
        });
    }

    Ok(())
}

fn message_loop() -> Result<()> {
    let mut msg = MSG::default();

    loop {
        // SAFETY: `msg` is valid writable memory for the duration of the call.
        let result = unsafe { GetMessageW(&raw mut msg, ptr::null_mut(), 0, 0) };

        match result {
            -1 => {
                return Err(Error::MessageLoop {
                    source: io::Error::last_os_error(),
                });
            }
            0 => return Ok(()),
            _ => {
                // SAFETY: `msg` was produced by `GetMessageW`.
                unsafe {
                    TranslateMessage(&raw const msg);
                    DispatchMessageW(&raw const msg);
                }
            }
        }
    }
}

fn send_action(action: InputAction) -> Result<()> {
    let movement = action.mouse_move();
    let keyboard_inputs = [key_input(VK_LEFT, 0), key_input(VK_LEFT, KEYEVENTF_KEYUP)];
    send_inputs(&keyboard_inputs)?;

    thread::sleep(randomized_delay(action.delay()));

    let mouse_inputs = [
        mouse_move_input(movement),
        mouse_button_input(MOUSEEVENTF_LEFTDOWN),
        mouse_button_input(MOUSEEVENTF_LEFTUP),
    ];
    send_inputs(&mouse_inputs)
}

fn send_inputs(inputs: &[INPUT]) -> Result<()> {
    let requested = u32::try_from(inputs.len()).expect("input batch length fits in u32");
    let input_size = i32::try_from(mem::size_of::<INPUT>()).expect("INPUT size fits in i32");

    // SAFETY: `inputs` points to a contiguous array of INPUT-compatible values
    // and `input_size` is exactly the size expected by the Windows API.
    let sent = unsafe { SendInput(requested, inputs.as_ptr(), input_size) };

    if sent != requested {
        return Err(Error::SendInput {
            requested,
            sent,
            source: io::Error::last_os_error(),
        });
    }

    Ok(())
}

fn randomized_delay(delay: InputDelay) -> Duration {
    let delay_ms = rand::random_range(delay.min_ms()..=delay.max_ms());
    Duration::from_millis(u64::from(delay_ms))
}

fn key_input(virtual_key: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: virtual_key,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn mouse_move_input(mouse_move: MouseMove) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: mouse_move.dx,
                dy: mouse_move.dy,
                mouseData: 0,
                dwFlags: MOUSEEVENTF_MOVE,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn mouse_button_input(flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn show_error_message(hwnd: HWND, title: &str, message: &str) {
    let title = wide_null(title);
    let message = wide_null(message);

    // SAFETY: Both strings are null-terminated UTF-16 buffers.
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
            hwnd,
            message.as_ptr(),
            title.as_ptr(),
            windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONERROR
                | windows_sys::Win32::UI::WindowsAndMessaging::MB_OK,
        );
    }
}

fn wide_null(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fill_wide(buffer: &mut [u16], value: &str) {
    let max = buffer.len().saturating_sub(1);

    for (slot, code_unit) in buffer.iter_mut().take(max).zip(value.encode_utf16()) {
        *slot = code_unit;
    }
}

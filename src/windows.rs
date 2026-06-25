//! Windows hotkey registration and input injection.

use std::{ffi::c_void, io, mem, ptr, thread, time::Duration};

use crate::{Binding, Config, Error, InputAction, InputDelay, MouseMove, Result};

const INPUT_MOUSE: u32 = 0;
const INPUT_KEYBOARD: u32 = 1;
const KEYEVENTF_KEYUP: u32 = 0x0002;
const MOD_NOREPEAT: u32 = 0x4000;
const MOUSEEVENTF_MOVE: u32 = 0x0001;
const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
const VK_LEFT: u16 = 0x25;
const WM_HOTKEY: u32 = 0x0312;

type Bool = i32;
type Hwnd = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: Point,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct KeyboardInput {
    w_vk: u16,
    w_scan: u16,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MouseInput {
    dx: i32,
    dy: i32,
    mouse_data: u32,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HardwareInput {
    u_msg: u32,
    w_param_l: u16,
    w_param_h: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
union InputData {
    mi: MouseInput,
    ki: KeyboardInput,
    hi: HardwareInput,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Input {
    input_type: u32,
    data: InputData,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterHotKey(hwnd: Hwnd, id: i32, fs_modifiers: u32, vk: u32) -> Bool;
    fn UnregisterHotKey(hwnd: Hwnd, id: i32) -> Bool;
    fn GetMessageW(msg: *mut Msg, hwnd: Hwnd, min_filter: u32, max_filter: u32) -> Bool;
    fn SendInput(input_count: u32, inputs: *const Input, input_size: i32) -> u32;
}

pub(crate) fn run(config: &Config) -> Result<()> {
    let _registration = HotkeyRegistration::register(config)?;
    message_loop(config)
}

struct HotkeyRegistration {
    ids: [i32; crate::config::BINDING_COUNT],
    len: usize,
}

impl HotkeyRegistration {
    fn register(config: &Config) -> Result<Self> {
        let mut ids = [0; crate::config::BINDING_COUNT];
        let mut len = 0;

        for binding in config.bindings() {
            let id = binding.id().as_i32();

            if ids[..len].contains(&id) {
                return Err(Error::DuplicateHotkeyId(binding.id().get()));
            }

            register_hotkey(*binding)?;
            ids[len] = id;
            len += 1;
        }

        Ok(Self { ids, len })
    }
}

impl Drop for HotkeyRegistration {
    fn drop(&mut self) {
        for id in &self.ids[..self.len] {
            // SAFETY: The id was registered for the current thread with a null
            // HWND in `register_hotkey`; unregistering uses the same pair.
            unsafe {
                let _ = UnregisterHotKey(ptr::null_mut(), *id);
            }
        }
    }
}

fn register_hotkey(binding: Binding) -> Result<()> {
    let modifiers = binding.hotkey().modifiers().bits() | MOD_NOREPEAT;

    // SAFETY: Passing a null HWND registers the hotkey on the current thread,
    // and the id/modifier/vk values are plain Windows scalar parameters.
    let ok = unsafe {
        RegisterHotKey(
            ptr::null_mut(),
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

fn message_loop(config: &Config) -> Result<()> {
    let mut msg = Msg {
        hwnd: ptr::null_mut(),
        message: 0,
        w_param: 0,
        l_param: 0,
        time: 0,
        pt: Point { x: 0, y: 0 },
    };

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
            _ if msg.message == WM_HOTKEY => {
                let hotkey_id = i32::try_from(msg.w_param).unwrap_or_default();
                if let Some(binding) = config.binding_by_hotkey_id(hotkey_id) {
                    send_action(binding.action())?;
                }
            }
            _ => {}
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

fn send_inputs(inputs: &[Input]) -> Result<()> {
    let requested = u32::try_from(inputs.len()).expect("input batch length fits in u32");
    let input_size = i32::try_from(mem::size_of::<Input>()).expect("INPUT size fits in i32");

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

fn key_input(virtual_key: u16, flags: u32) -> Input {
    Input {
        input_type: INPUT_KEYBOARD,
        data: InputData {
            ki: KeyboardInput {
                w_vk: virtual_key,
                w_scan: 0,
                dw_flags: flags,
                time: 0,
                dw_extra_info: 0,
            },
        },
    }
}

fn mouse_move_input(mouse_move: MouseMove) -> Input {
    Input {
        input_type: INPUT_MOUSE,
        data: InputData {
            mi: MouseInput {
                dx: mouse_move.dx,
                dy: mouse_move.dy,
                mouse_data: 0,
                dw_flags: MOUSEEVENTF_MOVE,
                time: 0,
                dw_extra_info: 0,
            },
        },
    }
}

fn mouse_button_input(flags: u32) -> Input {
    Input {
        input_type: INPUT_MOUSE,
        data: InputData {
            mi: MouseInput {
                dx: 0,
                dy: 0,
                mouse_data: 0,
                dw_flags: flags,
                time: 0,
                dw_extra_info: 0,
            },
        },
    }
}

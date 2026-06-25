# f-ls-windows

Small Windows-only Rust background app for triggering an input sequence through 16 global hotkeys.

By default, the hotkeys are:

- `Shift+1` through `Shift+0`
- `F1` through `F6`

Each hotkey sends, through `user32.dll`:

1. `Left Arrow`
2. a randomized delay between `80ms` and `140ms`
3. a relative mouse move
4. a left click

Mouse movements are configured as relative `x, y` deltas and default to `0, 0`.
The delay range is also configurable per action with `InputAction::with_delay(...)`.

The app runs without a console window on Windows and adds an icon to the notification area.
Right-click the tray icon to reload `config.toml` or quit the app.

## Configuration

At startup, the program automatically reads `config.toml` from the current directory if it exists.
Each section matches a hotkey binding id, with `x` and `y` for the relative mouse move:

```toml
[1]
x = 0
y = 0

[15]
x = 0
y = 0
```

Valid ids are `1` through `16`. You can define only `1` through `15` if the last hotkey should keep the default `0, 0` movement.

## Build

```bash
cargo build --release
```

The program only works on Windows. On other platforms, it still compiles and exits with a clear runtime error.

## Technical Notes

- Global hotkeys are registered with `RegisterHotKey`.
- A hidden message-only window owns the hotkeys and tray icon callbacks.
- The message loop uses `GetMessageW`.
- The notification area icon uses `Shell_NotifyIconW`.
- Input injection uses `SendInput` in two batches, preserving order while randomizing the keyboard/mouse delay.
- `MOD_NOREPEAT` is added during registration to avoid repeated triggers while a key is held down.

//! Static hotkey and action configuration.

use std::{collections::BTreeMap, fs, io, path::Path};

use serde::Deserialize;

use crate::{Error, Result};

/// Number of global hotkeys registered by the application.
pub const BINDING_COUNT: usize = 16;
/// Default minimum delay between keyboard and mouse inputs.
pub const DEFAULT_INPUT_DELAY_MIN_MS: u16 = 80;
/// Default maximum delay between keyboard and mouse inputs.
pub const DEFAULT_INPUT_DELAY_MAX_MS: u16 = 140;
/// Default TOML configuration file loaded by [`crate::run`].
pub const DEFAULT_CONFIG_FILE: &str = "config.toml";

const VK_0: u32 = 0x30;
const VK_1: u32 = 0x31;
const VK_2: u32 = 0x32;
const VK_3: u32 = 0x33;
const VK_4: u32 = 0x34;
const VK_5: u32 = 0x35;
const VK_6: u32 = 0x36;
const VK_7: u32 = 0x37;
const VK_8: u32 = 0x38;
const VK_9: u32 = 0x39;
const VK_F1: u32 = 0x70;
const VK_F2: u32 = 0x71;
const VK_F3: u32 = 0x72;
const VK_F4: u32 = 0x73;
const VK_F5: u32 = 0x74;
const VK_F6: u32 = 0x75;

/// One-based identifier passed to Windows for a hotkey registration.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[repr(transparent)]
pub struct BindingId(u8);

impl BindingId {
    /// Creates a one-based binding identifier.
    ///
    /// # Panics
    ///
    /// Panics if `value` is zero.
    #[must_use]
    pub const fn new(value: u8) -> Self {
        assert!(value != 0, "binding ids are one-based");
        Self(value)
    }

    /// Returns the raw Windows hotkey identifier.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// Returns the identifier as the `i32` expected by `RegisterHotKey`.
    #[must_use]
    pub const fn as_i32(self) -> i32 {
        self.0 as i32
    }
}

/// Windows hotkey modifier bitset.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(transparent)]
pub struct Modifiers(u32);

impl Modifiers {
    /// No modifier.
    pub const NONE: Self = Self(0);
    /// Windows `MOD_SHIFT`.
    pub const SHIFT: Self = Self(0x0004);

    /// Returns the raw Windows modifier bits.
    #[must_use]
    pub const fn bits(self) -> u32 {
        self.0
    }
}

/// Windows virtual-key based hotkey.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Hotkey {
    modifiers: Modifiers,
    virtual_key: u32,
}

impl Hotkey {
    /// Creates a new virtual-key hotkey.
    #[must_use]
    pub const fn new(modifiers: Modifiers, virtual_key: u32) -> Self {
        Self {
            modifiers,
            virtual_key,
        }
    }

    /// Returns the configured modifiers.
    #[must_use]
    pub const fn modifiers(self) -> Modifiers {
        self.modifiers
    }

    /// Returns the configured Windows virtual key.
    #[must_use]
    pub const fn virtual_key(self) -> u32 {
        self.virtual_key
    }
}

/// Relative mouse movement injected between the keyboard event and click.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MouseMove {
    /// Relative movement on the X axis.
    pub dx: i32,
    /// Relative movement on the Y axis.
    pub dy: i32,
}

impl MouseMove {
    /// No movement. Replace per binding when exact deltas are known.
    pub const ZERO: Self = Self { dx: 0, dy: 0 };
}

/// Random delay range inserted between keyboard and mouse inputs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InputDelay {
    min_ms: u16,
    max_ms: u16,
}

impl InputDelay {
    /// Creates a delay range in milliseconds.
    ///
    /// # Panics
    ///
    /// Panics if `min_ms` is greater than `max_ms`.
    #[must_use]
    pub const fn new(min_ms: u16, max_ms: u16) -> Self {
        assert!(min_ms <= max_ms, "minimum delay must be <= maximum delay");
        Self { min_ms, max_ms }
    }

    /// Returns the minimum delay in milliseconds.
    #[must_use]
    pub const fn min_ms(self) -> u16 {
        self.min_ms
    }

    /// Returns the maximum delay in milliseconds.
    #[must_use]
    pub const fn max_ms(self) -> u16 {
        self.max_ms
    }
}

/// Action executed when a hotkey is triggered.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InputAction {
    mouse_move: MouseMove,
    delay: InputDelay,
}

impl InputAction {
    /// Creates an action with a relative mouse movement and the default delay.
    #[must_use]
    pub const fn new(mouse_move: MouseMove) -> Self {
        Self::with_delay(
            mouse_move,
            InputDelay::new(DEFAULT_INPUT_DELAY_MIN_MS, DEFAULT_INPUT_DELAY_MAX_MS),
        )
    }

    /// Creates an action with a relative mouse movement and custom delay.
    #[must_use]
    pub const fn with_delay(mouse_move: MouseMove, delay: InputDelay) -> Self {
        Self { mouse_move, delay }
    }

    /// Returns the configured relative mouse movement.
    #[must_use]
    pub const fn mouse_move(self) -> MouseMove {
        self.mouse_move
    }

    /// Returns the randomized delay range.
    #[must_use]
    pub const fn delay(self) -> InputDelay {
        self.delay
    }
}

/// One global hotkey and the action it triggers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Binding {
    id: BindingId,
    hotkey: Hotkey,
    action: InputAction,
}

impl Binding {
    /// Creates a binding.
    #[must_use]
    pub const fn new(id: BindingId, hotkey: Hotkey, action: InputAction) -> Self {
        Self { id, hotkey, action }
    }

    /// Returns the Windows hotkey identifier.
    #[must_use]
    pub const fn id(self) -> BindingId {
        self.id
    }

    /// Returns the hotkey.
    #[must_use]
    pub const fn hotkey(self) -> Hotkey {
        self.hotkey
    }

    /// Returns the action.
    #[must_use]
    pub const fn action(self) -> InputAction {
        self.action
    }
}

/// Full static configuration used by the application.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Config {
    bindings: [Binding; BINDING_COUNT],
}

impl Config {
    /// Creates a configuration from 16 bindings.
    #[must_use]
    pub const fn new(bindings: [Binding; BINDING_COUNT]) -> Self {
        Self { bindings }
    }

    /// Returns all configured bindings.
    #[must_use]
    pub const fn bindings(&self) -> &[Binding; BINDING_COUNT] {
        &self.bindings
    }

    /// Creates the default configuration, then applies mouse moves from TOML.
    ///
    /// The TOML document uses one table per binding id:
    ///
    /// ```toml
    /// [1]
    /// x = 0
    /// y = 0
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error if the TOML is invalid or contains an unknown binding id.
    pub fn from_toml_str(contents: &str) -> Result<Self> {
        Self::from_toml_str_with_path(contents, Path::new("<memory>"))
    }

    /// Loads configuration from `path`, or returns defaults when the file is missing.
    ///
    /// # Errors
    ///
    /// Returns an error if the file exists but cannot be read, if the TOML is
    /// invalid, or if it contains an unknown binding id.
    pub fn from_file_or_default(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();

        match fs::read_to_string(path) {
            Ok(contents) => Self::from_toml_str_with_path(&contents, path),
            Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(Error::ConfigRead {
                path: path.to_path_buf(),
                source,
            }),
        }
    }

    /// Finds a binding by its Windows hotkey identifier.
    #[must_use]
    pub fn binding_by_hotkey_id(&self, hotkey_id: i32) -> Option<Binding> {
        self.bindings
            .iter()
            .copied()
            .find(|binding| binding.id().as_i32() == hotkey_id)
    }

    /// Sets the relative mouse movement for a binding.
    ///
    /// Returns `true` when the binding exists.
    pub fn set_mouse_move(&mut self, id: BindingId, mouse_move: MouseMove) -> bool {
        let Some(binding) = self.bindings.iter_mut().find(|binding| binding.id() == id) else {
            return false;
        };
        let action = binding.action();

        *binding = Binding::new(
            binding.id(),
            binding.hotkey(),
            InputAction::with_delay(mouse_move, action.delay()),
        );

        true
    }

    fn from_toml_str_with_path(contents: &str, path: &Path) -> Result<Self> {
        let file_config =
            toml::from_str::<FileConfig>(contents).map_err(|source| Error::ConfigParse {
                path: path.to_path_buf(),
                source,
            })?;
        let mut config = Self::default();

        for (id, mouse_move) in file_config.bindings {
            let id = parse_config_binding_id(&id)?;
            let applied = config.set_mouse_move(
                BindingId::new(id),
                MouseMove {
                    dx: mouse_move.x,
                    dy: mouse_move.y,
                },
            );

            debug_assert!(applied, "validated binding id must exist");
        }

        Ok(config)
    }
}

#[derive(Debug, Deserialize)]
struct FileConfig {
    #[serde(flatten)]
    bindings: BTreeMap<String, FileMouseMove>,
}

#[derive(Debug, Deserialize)]
struct FileMouseMove {
    x: i32,
    y: i32,
}

fn parse_config_binding_id(id: &str) -> Result<u8> {
    let Ok(id_value) = id.parse::<u8>() else {
        return Err(Error::InvalidConfigBindingId {
            id: id.to_owned(),
            max: BINDING_COUNT,
        });
    };

    if id_value == 0 || usize::from(id_value) > BINDING_COUNT {
        return Err(Error::InvalidConfigBindingId {
            id: id.to_owned(),
            max: BINDING_COUNT,
        });
    }

    Ok(id_value)
}

impl Default for Config {
    fn default() -> Self {
        Self::new(default_bindings())
    }
}

/// Returns the default 16 bindings.
#[must_use]
pub const fn default_bindings() -> [Binding; BINDING_COUNT] {
    const ACTION: InputAction = InputAction::new(MouseMove::ZERO);

    [
        Binding::new(
            BindingId::new(1),
            Hotkey::new(Modifiers::SHIFT, VK_1),
            ACTION,
        ),
        Binding::new(
            BindingId::new(2),
            Hotkey::new(Modifiers::SHIFT, VK_2),
            ACTION,
        ),
        Binding::new(
            BindingId::new(3),
            Hotkey::new(Modifiers::SHIFT, VK_3),
            ACTION,
        ),
        Binding::new(
            BindingId::new(4),
            Hotkey::new(Modifiers::SHIFT, VK_4),
            ACTION,
        ),
        Binding::new(
            BindingId::new(5),
            Hotkey::new(Modifiers::SHIFT, VK_5),
            ACTION,
        ),
        Binding::new(
            BindingId::new(6),
            Hotkey::new(Modifiers::SHIFT, VK_6),
            ACTION,
        ),
        Binding::new(
            BindingId::new(7),
            Hotkey::new(Modifiers::SHIFT, VK_7),
            ACTION,
        ),
        Binding::new(
            BindingId::new(8),
            Hotkey::new(Modifiers::SHIFT, VK_8),
            ACTION,
        ),
        Binding::new(
            BindingId::new(9),
            Hotkey::new(Modifiers::SHIFT, VK_9),
            ACTION,
        ),
        Binding::new(
            BindingId::new(10),
            Hotkey::new(Modifiers::SHIFT, VK_0),
            ACTION,
        ),
        Binding::new(
            BindingId::new(11),
            Hotkey::new(Modifiers::NONE, VK_F1),
            ACTION,
        ),
        Binding::new(
            BindingId::new(12),
            Hotkey::new(Modifiers::NONE, VK_F2),
            ACTION,
        ),
        Binding::new(
            BindingId::new(13),
            Hotkey::new(Modifiers::NONE, VK_F3),
            ACTION,
        ),
        Binding::new(
            BindingId::new(14),
            Hotkey::new(Modifiers::NONE, VK_F4),
            ACTION,
        ),
        Binding::new(
            BindingId::new(15),
            Hotkey::new(Modifiers::NONE, VK_F5),
            ACTION,
        ),
        Binding::new(
            BindingId::new(16),
            Hotkey::new(Modifiers::NONE, VK_F6),
            ACTION,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_has_sixteen_ordered_bindings() {
        let config = Config::default();

        for (index, binding) in config.bindings().iter().enumerate() {
            assert_eq!(usize::from(binding.id().get()), index + 1);
        }
    }

    #[test]
    fn default_config_uses_requested_hotkeys() {
        let bindings = default_bindings();

        assert_eq!(bindings[0].hotkey(), Hotkey::new(Modifiers::SHIFT, VK_1));
        assert_eq!(bindings[9].hotkey(), Hotkey::new(Modifiers::SHIFT, VK_0));
        assert_eq!(bindings[10].hotkey(), Hotkey::new(Modifiers::NONE, VK_F1));
        assert_eq!(bindings[15].hotkey(), Hotkey::new(Modifiers::NONE, VK_F6));
    }

    #[test]
    fn default_actions_keep_mouse_movement_configurable() {
        let bindings = default_bindings();

        assert!(
            bindings
                .iter()
                .all(|binding| binding.action().mouse_move() == MouseMove::ZERO)
        );
    }

    #[test]
    fn default_actions_use_randomized_delay_around_one_hundred_ms() {
        let bindings = default_bindings();

        assert!(bindings.iter().all(|binding| {
            binding.action().delay()
                == InputDelay::new(DEFAULT_INPUT_DELAY_MIN_MS, DEFAULT_INPUT_DELAY_MAX_MS)
        }));
    }

    #[test]
    fn toml_config_overrides_mouse_moves_by_binding_id() {
        let config = Config::from_toml_str(
            r#"
            [1]
            x = 12
            y = -3

            [15]
            x = -40
            y = 90
            "#,
        )
        .expect("valid config");

        assert_eq!(
            config.bindings()[0].action().mouse_move(),
            MouseMove { dx: 12, dy: -3 }
        );
        assert_eq!(
            config.bindings()[14].action().mouse_move(),
            MouseMove { dx: -40, dy: 90 }
        );
        assert_eq!(config.bindings()[15].action().mouse_move(), MouseMove::ZERO);
    }

    #[test]
    fn toml_config_rejects_unknown_binding_id() {
        let error = Config::from_toml_str(
            r#"
            [17]
            x = 0
            y = 0
            "#,
        )
        .expect_err("invalid binding id");

        assert!(matches!(error, Error::InvalidConfigBindingId { .. }));
    }
}

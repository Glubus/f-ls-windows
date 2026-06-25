//! Error types.

use std::{error, fmt, io, path::PathBuf};

/// Crate-local result type.
pub type Result<T> = std::result::Result<T, Error>;

/// Runtime errors returned by the input binder.
#[derive(Debug)]
pub enum Error {
    /// The program was launched on a non-Windows platform.
    UnsupportedPlatform,
    /// Two bindings use the same Windows hotkey identifier.
    DuplicateHotkeyId(BindingIdValue),
    /// The TOML configuration file could not be read.
    ConfigRead {
        /// Configuration file path.
        path: PathBuf,
        /// Underlying IO error.
        source: io::Error,
    },
    /// The TOML configuration file could not be parsed.
    ConfigParse {
        /// Configuration file path.
        path: PathBuf,
        /// Underlying TOML parse error.
        source: toml::de::Error,
    },
    /// The TOML configuration references a binding id that does not exist.
    InvalidConfigBindingId {
        /// Invalid binding id from the TOML table name.
        id: String,
        /// Highest supported binding id.
        max: usize,
    },
    /// The hidden Windows message window class could not be registered.
    WindowClass {
        /// Underlying OS error.
        source: io::Error,
    },
    /// The hidden Windows message window could not be created.
    WindowCreate {
        /// Underlying OS error.
        source: io::Error,
    },
    /// The Windows notification area icon operation failed.
    TrayIcon {
        /// Operation that failed.
        operation: &'static str,
        /// Underlying OS error.
        source: io::Error,
    },
    /// A Windows hotkey registration failed.
    RegisterHotkey {
        /// Windows hotkey identifier.
        id: BindingIdValue,
        /// Underlying OS error.
        source: io::Error,
    },
    /// The Windows message loop failed.
    MessageLoop {
        /// Underlying OS error.
        source: io::Error,
    },
    /// `SendInput` injected fewer events than requested.
    SendInput {
        /// Number of requested input events.
        requested: u32,
        /// Number of input events accepted by Windows.
        sent: u32,
        /// Underlying OS error.
        source: io::Error,
    },
}

/// Raw one-based binding identifier.
pub type BindingIdValue = u8;

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedPlatform => formatter.write_str("this program must be run on Windows"),
            Self::DuplicateHotkeyId(id) => {
                write!(formatter, "duplicate hotkey id: {id}")
            }
            Self::ConfigRead { path, source } => {
                write!(
                    formatter,
                    "failed to read configuration {}: {source}",
                    path.display()
                )
            }
            Self::ConfigParse { path, source } => {
                write!(
                    formatter,
                    "invalid TOML configuration in {}: {source}",
                    path.display()
                )
            }
            Self::InvalidConfigBindingId { id, max } => {
                write!(
                    formatter,
                    "invalid binding id in config.toml: {id} (expected: 1..={max})"
                )
            }
            Self::WindowClass { source } => {
                write!(
                    formatter,
                    "failed to register hidden window class: {source}"
                )
            }
            Self::WindowCreate { source } => {
                write!(
                    formatter,
                    "failed to create hidden message window: {source}"
                )
            }
            Self::TrayIcon { operation, source } => {
                write!(formatter, "failed to {operation}: {source}")
            }
            Self::RegisterHotkey { id, source } => {
                write!(formatter, "failed to register hotkey {id}: {source}")
            }
            Self::MessageLoop { source } => {
                write!(formatter, "Windows message loop failed: {source}")
            }
            Self::SendInput {
                requested,
                sent,
                source,
            } => write!(
                formatter,
                "SendInput sent {sent}/{requested} events: {source}"
            ),
        }
    }
}

impl error::Error for Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::ConfigRead { source, .. }
            | Self::WindowClass { source }
            | Self::WindowCreate { source }
            | Self::TrayIcon { source, .. }
            | Self::RegisterHotkey { source, .. }
            | Self::MessageLoop { source }
            | Self::SendInput { source, .. } => Some(source),
            Self::ConfigParse { source, .. } => Some(source),
            Self::UnsupportedPlatform
            | Self::DuplicateHotkeyId(_)
            | Self::InvalidConfigBindingId { .. } => None,
        }
    }
}

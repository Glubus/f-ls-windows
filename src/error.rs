//! Error types.

use std::{error, fmt, io};

/// Crate-local result type.
pub type Result<T> = std::result::Result<T, Error>;

/// Runtime errors returned by the input binder.
#[derive(Debug)]
pub enum Error {
    /// The program was launched on a non-Windows platform.
    UnsupportedPlatform,
    /// Two bindings use the same Windows hotkey identifier.
    DuplicateHotkeyId(BindingIdValue),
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
            Self::UnsupportedPlatform => {
                formatter.write_str("ce programme doit etre lance sous Windows")
            }
            Self::DuplicateHotkeyId(id) => {
                write!(formatter, "identifiant de hotkey duplique: {id}")
            }
            Self::RegisterHotkey { id, source } => {
                write!(
                    formatter,
                    "impossible d'enregistrer la hotkey {id}: {source}"
                )
            }
            Self::MessageLoop { source } => {
                write!(
                    formatter,
                    "la boucle de messages Windows a echoue: {source}"
                )
            }
            Self::SendInput {
                requested,
                sent,
                source,
            } => write!(
                formatter,
                "SendInput a envoye {sent}/{requested} evenements: {source}"
            ),
        }
    }
}

impl error::Error for Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::RegisterHotkey { source, .. }
            | Self::MessageLoop { source }
            | Self::SendInput { source, .. } => Some(source),
            Self::UnsupportedPlatform | Self::DuplicateHotkeyId(_) => None,
        }
    }
}

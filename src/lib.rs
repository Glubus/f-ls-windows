//! Core configuration and platform entry points for the Windows input binder.

pub mod config;
mod error;

#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
mod unsupported;

pub use config::{
    Binding, BindingId, Config, DEFAULT_CONFIG_FILE, Hotkey, InputAction, InputDelay, Modifiers,
    MouseMove,
};
pub use error::{Error, Result};

/// Runs the input binder with the default configuration.
///
/// # Errors
///
/// Returns an error if the platform is unsupported, a hotkey cannot be
/// registered, the Windows message loop fails, or input injection fails.
pub fn run() -> Result<()> {
    let config = Config::from_file_or_default(DEFAULT_CONFIG_FILE)?;
    run_with_config(&config)
}

/// Runs the input binder with a custom configuration.
///
/// # Errors
///
/// Returns an error if the platform is unsupported, a hotkey cannot be
/// registered, the Windows message loop fails, or input injection fails.
pub fn run_with_config(config: &Config) -> Result<()> {
    platform::run(config)
}

#[cfg(windows)]
mod platform {
    pub(crate) use crate::windows::run;
}

#[cfg(not(windows))]
mod platform {
    pub(crate) use crate::unsupported::run;
}

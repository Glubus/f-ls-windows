//! Non-Windows platform support.

use crate::{Config, Error, Result};

pub(crate) fn run(_config: &Config) -> Result<()> {
    Err(Error::UnsupportedPlatform)
}

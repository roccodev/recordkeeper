use std::convert::Infallible;
use thiserror::Error;

use crate::SaveVersion;

#[derive(Error, Debug)]
pub enum SaveError {
    #[error("Data file is unknown or unsupported.")]
    UnrecognizedFormat,
    #[error(
        "Unsupported version {0}. Please update the game to the latest version, \
    then save again in the new version. (Only versions {1:?} are supported.)"
    )]
    UnsupportedVersion(SaveVersion, Vec<SaveVersion>),
    #[error("{0}")]
    AssertionError(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("unreachable")]
    Infallible(#[from] Infallible),
    #[error("Unexpected EOF while writing byte")]
    UnexpectedEof,
    #[error("Could not set crafted accessory data: the craft inventory is full.")]
    MashaInventoryFull,
}

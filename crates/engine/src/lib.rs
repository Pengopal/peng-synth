//! Turns a table of real people into a synthetic one, with a differential privacy guarantee.
#![forbid(unsafe_code)]

/// The engine's version, shown on the data sheet.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

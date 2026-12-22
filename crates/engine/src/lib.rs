//! Turns a table of real people into a synthetic one, with a differential privacy guarantee.
#![forbid(unsafe_code)]

pub mod accountant;
mod domain;
mod error;
mod infer;
pub mod mechanisms;
pub mod random;
mod table;
pub mod types;

#[cfg(test)]
mod testing;

pub use error::EngineError;
pub use infer::infer_plan;
pub use table::{RealTable, SyntheticTable, read_csv, write_csv};

/// The engine's version, shown on the data sheet.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

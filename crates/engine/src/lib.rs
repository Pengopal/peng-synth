//! Turns a table of real people into a synthetic one, with a differential privacy guarantee.
#![forbid(unsafe_code)]

pub mod accountant;
mod consistency;
mod datasheet;
mod decode;
mod domain;
mod error;
mod fakes;
mod gum;
mod infer;
mod marginals;
pub mod mechanisms;
mod quality;
pub mod random;
mod sample;
mod select;
mod synthesize;
mod table;
pub mod types;

#[cfg(test)]
mod audit;
#[cfg(test)]
mod testing;

pub use consistency::{Model, PairTable};
pub use datasheet::data_sheet;
pub use domain::{Cell, Domain};
pub use error::EngineError;
pub use infer::infer_plan;
pub use marginals::Pair;
pub use quality::{Advice, ColumnQuality, LinkQuality, Quality, Rating, quality_of};
pub use sample::clinic_csv;
pub use synthesize::{Certificate, Rows, Stage, Synthetic, synthesize};
pub use table::{RealTable, SyntheticTable, read_csv, write_csv};

/// The engine's version, shown on the data sheet.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

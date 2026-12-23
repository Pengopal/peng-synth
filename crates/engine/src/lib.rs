//! Turns a table of real people into a synthetic one, with a differential privacy guarantee.
#![forbid(unsafe_code)]

pub mod accountant;
mod charts;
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

pub use charts::{Bar, Chart, charts};
pub use consistency::{Model, PairTable};
pub use datasheet::data_sheet;
pub use domain::{Cell, Domain, smallest_group};
pub use error::EngineError;
pub use infer::{almost_numbers, infer_plan, readings};
pub use marginals::Pair;
pub use quality::{Advice, ColumnQuality, LinkQuality, Quality, Rating, quality_of};
pub use sample::clinic_csv;
pub use synthesize::{Certificate, Rows, Stage, Synthetic, synthesize};
pub use table::{RealTable, SyntheticTable, first_row_looks_like_data, read_csv, read_csv_without_names, write_csv};

/// The engine's version, shown on the data sheet.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

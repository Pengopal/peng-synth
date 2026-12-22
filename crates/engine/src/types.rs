//! What the person decided about their file. None of this is protected: names, types and anything marked public are
//! treated as public knowledge.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Category,
    Number,
    Date,
    /// Names, emails, IDs. Never studied; new ones are invented.
    Identifier,
    Drop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum FakeKind {
    Sequence,
    Name,
    Email,
    Phone,
    Uuid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum DateOrder {
    Ymd,
    Mdy,
    Dmy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct DateFormat {
    pub order: DateOrder,
    pub separator: char,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct ColumnSpec {
    pub name: String,
    pub role: Role,
    /// Digits after the decimal point in the output.
    pub decimals: u8,
    /// A public lowest and highest value, if the person gave one. Otherwise a range is found privately.
    pub range: Option<(f64, f64)>,
    /// Values the person says are public knowledge, such as a list of provinces. These are never hidden.
    pub public_values: Option<Vec<String>>,
    pub fake: Option<FakeKind>,
    pub date_format: Option<DateFormat>,
}

impl ColumnSpec {
    pub fn new(name: impl Into<String>, role: Role) -> Self {
        Self { name: name.into(), role, decimals: 0, range: None, public_values: None, fake: None, date_format: None }
    }

    /// Whether this column's real values are studied at all.
    pub fn is_modelled(&self) -> bool {
        matches!(self.role, Role::Category | Role::Number | Role::Date)
    }
}

/// How to protect people who appear in several rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub column: String,
    pub max_rows: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub columns: Vec<ColumnSpec>,
    pub person: Option<Person>,
}

use std::fmt;

/// Everything that can go wrong, in terms the interface can explain to a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// The file has nothing in it.
    Empty,
    /// The file has column names but no rows.
    NoRows,
    TooBig,
    TooManyRows,
    TooManyColumns,
    /// Usually an Excel file saved as plain "CSV" rather than "CSV UTF-8".
    NotUtf8,
    Malformed {
        line: u64,
    },
    /// A quote mark opens and never closes, so the rest of the file reads as one value.
    OpenQuote {
        line: u64,
    },
    /// The choices sent by the interface don't fit the file.
    BadPlan(String),
    /// A calculation left the range where the guarantee holds. The run stops rather than continue without it.
    Arithmetic,
}

impl EngineError {
    /// A stable name the interface uses to choose its message.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::NoRows => "no-rows",
            Self::TooBig => "too-big",
            Self::TooManyRows => "too-many-rows",
            Self::TooManyColumns => "too-many-columns",
            Self::NotUtf8 => "not-utf8",
            Self::Malformed { .. } => "malformed",
            Self::OpenQuote { .. } => "open-quote",
            Self::BadPlan(_) => "bad-plan",
            Self::Arithmetic => "arithmetic",
        }
    }
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed { line } => write!(f, "malformed: line {line}"),
            Self::OpenQuote { line } => write!(f, "open-quote: line {line}"),
            Self::BadPlan(why) => write!(f, "bad-plan: {why}"),
            other => f.write_str(other.code()),
        }
    }
}

impl std::error::Error for EngineError {}

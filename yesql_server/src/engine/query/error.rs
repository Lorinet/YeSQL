use std::collections::HashMap;
use std::error::Error;
use std::fmt::{Display, Formatter};
use crate::engine::data::Data;

#[derive(Debug, Clone)]
pub enum QueryError {
    MissingParameter,
    CorruptedKey,
    InvalidData,
    InvalidFilterState,
    InvalidJoinState,
    InvalidReductionState,
    InvalidSortState,
}

impl Display for QueryError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingParameter => write!(f, "Missing query parameter"),
            Self::CorruptedKey => write!(f, "Corrupted key"),
            Self::InvalidData => write!(f, "Invalid data"),
            Self::InvalidFilterState => write!(f, "Invalid filter state"),
            Self::InvalidJoinState => write!(f, "Invalid join state"),
            Self::InvalidReductionState => write!(f, "Invalid reduction state"),
            Self::InvalidSortState => write!(f, "Invalid sort state"),
        }
    }
}

impl Error for QueryError {}

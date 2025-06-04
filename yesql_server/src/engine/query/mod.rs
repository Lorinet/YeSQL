pub mod data_index;
pub mod error;
pub mod filter;
pub mod select_builder;
pub mod range;
pub mod state;
pub mod pipeline;
pub mod reduction;
pub mod reduction_builder;
pub mod sort_builder;
pub mod filter_builder;

use crate::engine;
use crate::engine::data::{bytes_to_row, Data, Procedure, ID};
use crate::engine::data::{Row, Variable};
use crate::engine::database;
use crate::engine::query::error::QueryError;
use crate::engine::query::range::CustomRange;
use crate::engine::table::*;
use crate::engine::transaction::Transaction;
use crate::script::executor::{format_string, ProgramContext};
use anyhow::anyhow;
use canopydb::{Bytes, Error, RangeIter, RangeKeysIter, Tree};
use data_index::DataIndex;
use fancy_regex::Regex;
use filter::*;
use std::cmp::max;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::{Debug, Formatter};
use std::iter::Peekable;
use std::ops::Bound;
use std::sync::{Arc, Mutex};
use crate::engine::query::state::{FilterState, JoinState, QueryState};



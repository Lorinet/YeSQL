use crate::engine::query::anyhow;
use crate::engine;
use crate::engine::data::{bytes_to_row, Data, Procedure, ID};
use crate::engine::data::{Row, Variable};
use crate::engine::database;
use crate::engine::query::range::CustomRange;
use crate::engine::table::*;
use crate::engine::transaction::Transaction;
use crate::script::executor::{format_string, ProgramContext};
use canopydb::{Bytes, Error, RangeIter, RangeKeysIter, Tree};
use fancy_regex::Regex;
use std::cmp::max;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::{Debug, Formatter};
use std::iter::Peekable;
use std::ops::Bound;
use std::sync::{Arc, Mutex};
use super::data_index::DataIndex;
use crate::engine::query::error::QueryError;
use super::*;
#[derive(Debug, Clone)]
pub enum QueryCondition {
    /// begin-inclusive, end-exclusive
    Range {
        begin: Option<Data>,
        end: Option<Data>,
        begin_inclusive: bool,
        end_inclusive: bool,
    },
    Regex {
        regex: Regex,
    },
    Delegate {
        context: Arc<Mutex<ProgramContext>>,
    },
}

impl QueryCondition {
    pub fn is_indexable(&self) -> bool {
        match self {
            QueryCondition::Range { .. } => true,
            _ => false,
        }
    }

    pub fn evaluate(&self, data: Data) -> anyhow::Result<bool> {
        match self {
            Self::Range {
                begin,
                end,
                begin_inclusive,
                end_inclusive,
            } => {
                let left = if let Some(begin) = begin {
                    if *begin_inclusive {
                        data >= *begin
                    } else {
                        data > *begin
                    }
                } else {
                    true
                };
                let right = if let Some(end) = end {
                    if *end_inclusive {
                        data <= *end
                    } else {
                        data < *end
                    }
                } else {
                    true
                };
                Ok(left && right)
            }
            Self::Regex { regex } => {
                let string = data.as_string().ok_or(QueryError::InvalidData)?;
                Ok(regex.is_match(&string)?)
            }
            Self::Delegate { context } => Ok(ProgramContext::evaluate(context.clone())?
                .as_bool()
                .ok_or(anyhow!("Delegate does not return logical value"))?),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Filter {
    pub column_index: usize,
    pub negative: bool,
    pub condition: QueryCondition,
}

impl Filter {
    pub fn evaluate_row(&self, query_state: &QueryState, row: &Row) -> anyhow::Result<bool> {
        let eval = self.condition
            .evaluate(row[self.column_index].clone())?;
        Ok(if self.negative { !eval } else { eval })
    }
}

#[derive(Clone, Debug)]
pub struct Selection {
    pub filter_uid: usize,
    pub table_name: String,
    pub index_column_name: String,
    pub column_index: usize,
    pub negative: bool,
    pub condition: QueryCondition,
}

impl Selection {
    pub fn evaluate_row(&self, query_state: &QueryState, row: &Row) -> anyhow::Result<bool> {
        let filter_state = query_state
            .filter_states
            .get(&self.filter_uid)
            .ok_or(QueryError::InvalidFilterState)?;
        let eval = filter_state
            .current_condition
            .evaluate(row[filter_state.index_tree.column_index].clone())?;
        Ok(if self.negative { !eval } else { eval })
    }

    fn yield_row(&mut self, query_state: &mut QueryState) -> anyhow::Result<Option<(Data, Row)>> {
        let filter_state = query_state
            .filter_states
            .get_mut(&self.filter_uid)
            .ok_or(QueryError::InvalidFilterState)?;
        let mut keys_iter = filter_state
            .keys_iter
            .as_mut()
            .ok_or(QueryError::InvalidFilterState)?;
        if let Some(key) = keys_iter.peek() {
            // CHECK IF THIS STARTS WITH CURRENT KEY OR CRY ABOUT IT IF UB
            if let Err(error) = key {
                return Err(QueryError::CorruptedKey)?;
            }
            let key = key.as_ref().unwrap().clone();
            // suspicious unwrapment, check later
            let mut index_list_iter = filter_state
                .index_tree
                .get_byte_indexed_rows(&key, &query_state.rows_tree)?
                .unwrap()
                .into_iter()
                .skip(filter_state.index_list_index);
            if let Some(row) = index_list_iter.next() {
                filter_state.index_list_index += 1;
                Ok(Some((
                    row[filter_state.index_tree.column_index].clone(),
                    row,
                )))
            } else {
                let next_key = keys_iter.next();
                if let Some(_) = next_key {
                    filter_state.index_list_index = 0;
                    self.yield_row(query_state)
                } else {
                    Ok(None)
                }
            }
        } else {
            Ok(None)
        }
    }

    pub fn next(&mut self, query_state: &mut QueryState) -> anyhow::Result<Option<Row>> {
        while let Some((key, row)) = self.yield_row(query_state)? {
            if self.evaluate_row(query_state, &row)? {
                return Ok(Some(row));
            }
        }
        Ok(None)
    }

    pub fn negate(self) -> Self {
        Selection {
            negative: !self.negative,
            ..self
        }
    }

    pub fn fattiness(&self, query_state: &QueryState) -> anyhow::Result<u64> {
        let filter_state = query_state
            .filter_states
            .get(&self.filter_uid)
            .ok_or(anyhow!("Filter state not found for {}", self.filter_uid))?;

        if !filter_state.index_tree.index {
            filter_state.index_tree.tree.len();
        }

        Ok(match &self.condition {
            QueryCondition::Range {
                begin,
                end,
                begin_inclusive,
                end_inclusive,
            } => {
                let begin = begin.as_ref().map(|dat| match dat {
                    Data::Signature(Some(sig)) => {
                        if let Some(val) = filter_state.current_parameters.get(&sig.name) {
                            val.clone()
                        } else {
                            //Err(QueryError::MissingParameter)
                            Data::Integer(Some(0))
                        }
                    }
                    actual => actual.clone(),
                });
                let end = end.as_ref().map(|dat| match dat {
                    Data::Signature(Some(sig)) => {
                        if let Some(val) = filter_state.current_parameters.get(&sig.name) {
                            val.clone()
                        } else {
                            Data::Integer(Some(0))
                        }
                    }
                    actual => actual.clone(),
                });
                let a = begin.clone().map(|v| v.as_i64()).flatten().unwrap_or(0);
                let b = end
                    .clone()
                    .map(|v| v.as_i64())
                    .flatten()
                    .unwrap_or(filter_state.index_tree.tree.len() as i64);
                let heurisy = (b - a) as u64;
                if self.negative {
                    filter_state.index_tree.tree.len() - heurisy
                } else {
                    heurisy
                }
            }
            _ => filter_state.index_tree.tree.len(),
        })
    }
}

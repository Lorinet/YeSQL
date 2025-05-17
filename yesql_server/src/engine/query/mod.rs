pub mod optimizer;
pub mod range;

use crate::database;
use crate::database::data::{bytes_to_row, Data, Procedure};
use crate::database::data::{Row, Variable};
use crate::database::query::range::CustomRange;
use crate::script::executor::{format_string, ProgramContext};
use anyhow::anyhow;
use canopydb::{Bytes, Error, RangeIter, RangeKeysIter, Tree};
use fancy_regex::Regex;
use std::collections::{BTreeMap, HashSet};
use std::fmt::{Debug, Formatter};
use std::iter::Peekable;
use std::ops::Bound;
use std::sync::{Arc, Mutex};
use crate::database::Column;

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
                let string = data.as_string().ok_or(anyhow!(
                    "Data {:?} cannot be cast to string for regex",
                    data
                ))?;
                Ok(regex.is_match(&string)?)
            }
            Self::Delegate { context } => Ok(ProgramContext::evaluate(context.clone())?
                .as_bool()
                .ok_or(anyhow!("Delegate does not return logical value"))?),
        }
    }
}

#[derive(Debug)]
pub struct DataIndex<'a> {
    pub tree: Tree<'a>,
    pub column_index: usize,
    pub index: bool,
}

impl<'a> DataIndex<'a> {
    pub fn iter(&'a self) -> anyhow::Result<RangeKeysIter<'a>> {
        Ok(self.tree.keys()?)
    }

    pub fn iter_range(
        &'a self,
        starting: Option<Data>,
        ending: Option<Data>,
        start_inclusive: bool,
        end_inclusive: bool,
    ) -> anyhow::Result<RangeKeysIter<'a>> {
        if !self.index {
            return Ok(self.tree.keys()?);
        }
        let start_bytes = starting.map(|s| serde_cbor::to_vec(&s)).transpose()?;
        let end_bytes = ending.map(|s| serde_cbor::to_vec(&s)).transpose()?;
        let range = match (start_inclusive, end_inclusive) {
            (true, false) => CustomRange::new(
                if let Some(start_bytes) = start_bytes.as_ref() {
                    Bound::Included(start_bytes)
                } else {
                    Bound::Unbounded
                },
                if let Some(end_bytes) = end_bytes.as_ref() {
                    Bound::Excluded(end_bytes)
                } else {
                    Bound::Unbounded
                },
            ),
            (true, true) => CustomRange::new(
                if let Some(start_bytes) = start_bytes.as_ref() {
                    Bound::Included(start_bytes)
                } else {
                    Bound::Unbounded
                },
                if let Some(end_bytes) = end_bytes.as_ref() {
                    Bound::Included(end_bytes)
                } else {
                    Bound::Unbounded
                },
            ),
            (false, true) => CustomRange::new(
                if let Some(start_bytes) = start_bytes.as_ref() {
                    Bound::Excluded(start_bytes)
                } else {
                    Bound::Unbounded
                },
                if let Some(end_bytes) = end_bytes.as_ref() {
                    Bound::Included(end_bytes)
                } else {
                    Bound::Unbounded
                },
            ),
            (false, false) => CustomRange::new(
                if let Some(start_bytes) = start_bytes.as_ref() {
                    Bound::Excluded(start_bytes)
                } else {
                    Bound::Unbounded
                },
                if let Some(end_bytes) = end_bytes.as_ref() {
                    Bound::Excluded(end_bytes)
                } else {
                    Bound::Unbounded
                },
            ),
        };
        Ok(self.tree.range_keys(range)?)
    }

    pub fn get_byte_indexed_rows(
        &self,
        key: impl AsRef<[u8]> + std::fmt::Debug,
        rows_tree: &Tree<'a>,
    ) -> anyhow::Result<Option<Vec<Row>>> {
        let row_id_bytes = self.tree.get(key.as_ref())?;

        if let Some(row_id_bytes) = row_id_bytes {
            let row_ids = database::Database::get_index_list(&row_id_bytes.to_vec());
            let mut rows = Vec::new();
            for row_id in row_ids {
                let row_bytes = rows_tree
                    .get(&row_id)?
                    .ok_or(anyhow!("Corrupted index list for key {:?}", key))?;
                let row = bytes_to_row(row_bytes)?;
                rows.push(row);
            }
            Ok(Some(rows))
        } else {
            Ok(None)
        }
    }
}

pub struct Filter<'a> {
    pub rows_tree: &'a Tree<'a>,
    /// (iterator, index list index)
    pub index_tree: &'a DataIndex<'a>,
    pub keys_iter: Peekable<Box<dyn Iterator<Item = Result<Bytes, Error>> + 'a>>,
    pub index_list_index: usize,
    pub negative: bool,
    pub condition: QueryCondition,
}

impl<'a> Debug for Filter<'a> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Filter")
            .field("index", &self.index_tree.column_index)
            .field("negative", &self.negative)
            .field("condition", &self.condition)
            .finish()
    }
}

impl<'a> Filter<'a> {
    pub fn new(
        rows_tree: &'a Tree<'a>,
        index_tree: &'a DataIndex<'a>,
        negative: bool,
        condition: QueryCondition,
    ) -> anyhow::Result<Self> {
        let keys_iter: Peekable<Box<dyn Iterator<Item = Result<Bytes, Error>> + 'a>> =
            match &condition {
                QueryCondition::Range {
                    begin,
                    end,
                    begin_inclusive,
                    end_inclusive,
                } => {
                    if negative {
                        match (begin, end) {
                            (Some(begin), Some(end)) => {
                                let iter1 = index_tree.iter_range(
                                    None,
                                    Some(begin.clone()),
                                    true,
                                    !begin_inclusive,
                                )?;
                                let iter2 = index_tree.iter_range(
                                    Some(end.clone()),
                                    None,
                                    !end_inclusive,
                                    true,
                                )?;
                                let boxed: Box<dyn Iterator<Item = Result<Bytes, Error>> + 'a> =
                                    Box::new(iter1.chain(iter2));
                                boxed.peekable()
                            }
                            (Some(begin), None) => {
                                let iter = index_tree.iter_range(
                                    None,
                                    Some(begin.clone()),
                                    true,
                                    !begin_inclusive,
                                )?;
                                let boxed: Box<dyn Iterator<Item = Result<Bytes, Error>> + 'a> =
                                    Box::new(iter);
                                boxed.peekable()
                            }
                            (None, Some(end)) => {
                                let iter = index_tree.iter_range(
                                    Some(end.clone()),
                                    None,
                                    !end_inclusive,
                                    true,
                                )?;
                                let boxed: Box<dyn Iterator<Item = Result<Bytes, Error>> + 'a> =
                                    Box::new(iter);
                                boxed.peekable()
                            }
                            (None, None) => {
                                let iter = index_tree.iter()?;
                                let boxed: Box<dyn Iterator<Item = Result<Bytes, Error>> + 'a> =
                                    Box::new(iter);
                                boxed.peekable()
                            }
                        }
                    } else {
                        let boxed: Box<dyn Iterator<Item = Result<Bytes, Error>> + 'a> =
                            Box::new(index_tree.iter_range(
                                begin.clone(),
                                end.clone(),
                                *begin_inclusive,
                                *end_inclusive,
                            )?);
                        boxed.peekable()
                    }
                }
                _ => {
                    let boxed: Box<dyn Iterator<Item = Result<Bytes, Error>> + 'a> =
                        Box::new(index_tree.iter()?);
                    boxed.peekable()
                }
            };
        Ok(Self {
            rows_tree,
            index_tree,
            keys_iter,
            index_list_index: 0,
            condition,
            negative,
        })
    }

    pub fn evaluate_row(&self, row: &Row) -> anyhow::Result<bool> {
        let eval = self
            .condition
            .evaluate(row[self.index_tree.column_index].clone())?;
        Ok(if self.negative { !eval } else { eval })
    }

    fn yield_row(&mut self) -> anyhow::Result<Option<(Data, Row)>> {
        if let Some(key) = self.keys_iter.peek() {
            // CHECK IF THIS STARTS WITH CURRENT KEY OR CRY ABOUT IT IF UB
            if let Err(error) = key {
                return Err(anyhow!("Corrupted key {:?}", error));
            }
            let key = key.as_ref().unwrap().clone();
            // suspicious unwrapment, check later
            let mut index_list_iter = self
                .index_tree
                .get_byte_indexed_rows(&key, &self.rows_tree)?
                .unwrap()
                .into_iter()
                .skip(self.index_list_index);
            if let Some(row) = index_list_iter.next() {
                self.index_list_index = self.index_list_index + 1;
                Ok(Some((row[self.index_tree.column_index].clone(), row)))
            } else {
                let next_key = self.keys_iter.next();
                if let Some(_) = next_key {
                    self.index_list_index = 0;
                    self.yield_row()
                } else {
                    Ok(None)
                }
            }
        } else {
            Ok(None)
        }
    }

    pub fn next(&mut self) -> anyhow::Result<Option<Row>> {
        while let Some((key, row)) = self.yield_row()? {
            if self.evaluate_row(&row)? {
                return Ok(Some(row));
            }
        }
        Ok(None)
    }

    pub fn negate(self) -> Self {
        Filter {
            negative: !self.negative,
            ..self
        }
    }

    pub fn fattiness(&self) -> u64 {
        if !self.index_tree.index {
            self.index_tree.tree.len();
        }
        match &self.condition {
            QueryCondition::Range {
                begin,
                end,
                begin_inclusive,
                end_inclusive,
            } => {
                let a = begin.clone().map(|v| v.as_i64()).flatten().unwrap_or(0);
                let b = end
                    .clone()
                    .map(|v| v.as_i64())
                    .flatten()
                    .unwrap_or(self.index_tree.tree.len() as i64);
                let heurisy = (b - a) as u64;
                if self.negative {
                    self.index_tree.tree.len() - heurisy
                } else {
                    heurisy
                }
            }
            _ => self.index_tree.tree.len(),
        }
    }
}

pub struct QueryPipeline<'a> {
    pub signature: Option<Vec<Column>>,
    pub alternatives: Vec<Filter<'a>>,
    pub current_alternative: usize,
    pub next: Option<Box<QueryPipeline<'a>>>,
    pub active_fields: Option<Vec<usize>>,
}

impl<'a> Debug for QueryPipeline<'a> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QueryPipeline")
            .field("alternatives", &self.alternatives)
            .field("fattiness", &self.fattiness())
            .field("next", &self.next)
            .finish()
    }
}

impl<'a> QueryPipeline<'a> {
    pub fn new(alternatives: Vec<Filter<'a>>, signature: Option<Vec<Column>>, active_fields: Option<Vec<usize>>) -> anyhow::Result<Self> {
        Ok(QueryPipeline {
            signature,
            alternatives,
            current_alternative: 0,
            next: None,
            active_fields
        })
    }

    pub fn next(&mut self) -> anyhow::Result<Option<Row>> {
        if let Some(next) = &mut self.next {
            while let Some(row) = next.next()? {
                for filter in &self.alternatives {
                    if filter.evaluate_row(&row)? {
                        return Ok(Some(row));
                    }
                }
            }
        } else {
            loop {
                let row = self.alternatives[self.current_alternative].next()?;
                if let Some(row) = row {
                    return Ok(Some(row));
                }
                let next_alternative = self.current_alternative + 1;
                if next_alternative >= self.alternatives.len() {
                    return Ok(None);
                }
                self.current_alternative = next_alternative;
            }
        }
        Ok(None)
    }

    pub fn collect(mut self, primary_key_index: usize) -> anyhow::Result<Vec<Row>> {
        let mut rows = Vec::new();
        if let Some(signature) = self.signature.as_ref() {
            let signature = if let Some(active_fields) = &self.active_fields {
                active_fields.iter().map(|i| signature[*i].clone()).collect()
            } else {
                self.signature.as_ref().unwrap().clone()
            };
            rows.push(signature.iter().map(|sig| Data::Signature(Some(Box::new(sig.signature.clone())))).collect());
        };
        let mut dupecheck = HashSet::new();
        while let Some(mut row) = self.next()? {
            if dupecheck.contains(&row[primary_key_index].clone()) {
                continue;
            }
            dupecheck.insert(row[primary_key_index].clone());
            if let Some(active_fields) = &self.active_fields {
                let mut new_row = Vec::with_capacity(active_fields.len());
                for i in active_fields {
                    new_row.push(row[*i].clone());
                }
                row = new_row;
            }
            rows.push(row);
        }
        Ok(rows)
    }

    pub fn chain(&mut self, what: QueryPipeline<'a>) {
        if let Some(next) = self.next.as_mut() {
            next.chain(what)
        } else {
            self.next = Some(Box::new(what))
        }
    }

    pub fn prioritise_skinny(&mut self) {
        self.alternatives
            .sort_by(|a, b| a.fattiness().cmp(&b.fattiness()));
    }

    pub fn fattiness(&self) -> u64 {
        self.alternatives.iter().map(|a| a.fattiness()).sum()
    }

    fn split_list(
        mut head: Option<Box<QueryPipeline<'a>>>,
    ) -> (Option<Box<QueryPipeline<'a>>>, Option<Box<QueryPipeline<'_>>>) {
        if head.is_none() || head.as_ref().unwrap().next.is_none() {
            return (head, None);
        }

        let mut len = 0;
        let mut current = head.as_ref();
        while let Some(node) = current {
            len += 1;
            current = node.next.as_ref();
        }

        let split_point_index = (len - 1) / 2;

        let mut current_mut = head.as_mut().unwrap();
        for _ in 0..split_point_index {
            current_mut = current_mut.next.as_mut().unwrap();
        }

        let second_half = current_mut.next.take();

        (head, second_half)
    }


    fn merge_sorted_lists_descending(
        mut list1: Option<Box<QueryPipeline<'a>>>,
        mut list2: Option<Box<QueryPipeline<'a>>>,
    ) -> Option<Box<QueryPipeline<'a>>> {
        let mut dummy_head: Option<Box<QueryPipeline<'_>>> = None;
        let mut current_tail = &mut dummy_head;

        loop {
            match (list1.as_ref(), list2.as_ref()) {
                (Some(node1), Some(node2)) => {
                    if node1.fattiness() >= node2.fattiness() {
                        let mut chosen_node = list1.take().unwrap();
                        list1 = chosen_node.next.take();
                        current_tail = &mut current_tail.insert(chosen_node).next;
                    } else {
                        let mut chosen_node = list2.take().unwrap();
                        list2 = chosen_node.next.take();
                        current_tail = &mut current_tail.insert(chosen_node).next;
                    }
                }
                (Some(_), None) => {
                    current_tail.insert(list1.take().unwrap());
                    break;
                }
                (None, Some(_)) => {
                    current_tail.insert(list2.take().unwrap());
                    break;
                }
                (None, None) => {
                    break;
                }
            }
        }

        dummy_head
    }


    fn sort_pipeline(mut head: Option<Box<QueryPipeline<'a>>>) -> Option<Box<QueryPipeline<'a>>> {
        if head.is_none() || head.as_ref().unwrap().next.is_none() {
            return head;
        }

        let (list1, list2) = Self::split_list(head.take());

        let sorted_list1 = Self::sort_pipeline(list1);
        let sorted_list2 = Self::sort_pipeline(list2);

        Self::merge_sorted_lists_descending(sorted_list1, sorted_list2)
    }

    pub fn optimize(mut self) -> Self {
        *Self::sort_pipeline(Some(Box::new(self))).unwrap()
    }
}

pub mod optimizer;
pub mod range;
pub mod error;

use crate::engine;
use crate::engine::data::{bytes_to_row, Data, Procedure, ID};
use crate::engine::data::{Row, Variable};
use crate::engine::database;
use crate::engine::query::range::CustomRange;
use crate::engine::table::*;
use crate::engine::transaction::Transaction;
use crate::script::executor::{format_string, ProgramContext};
use anyhow::anyhow;
use canopydb::{Bytes, Error, RangeIter, RangeKeysIter, Tree};
use fancy_regex::Regex;
use std::cmp::max;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::{Debug, Formatter};
use std::iter::Peekable;
use std::ops::Bound;
use std::sync::{Arc, Mutex};
use crate::engine::query::error::QueryError;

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
                let string = data.as_string()
                                 .ok_or(QueryError::InvalidData)?;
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
    pub tree_name: String,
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
                    .get(&row_id)?.unwrap();
                let row = bytes_to_row(row_bytes)?;
                rows.push(row);
            }
            Ok(Some(rows))
        } else {
            Ok(None)
        }
    }
}

pub struct FilterState<'a> {
    pub index_tree: &'a DataIndex<'a>,
    pub index_list_index: usize,
    pub keys_iter: Option<Peekable<Box<dyn Iterator<Item = Result<Bytes, Error>> + 'a>>>,
    pub current_parameters: HashMap<String, Data>,
    pub current_condition: QueryCondition,
}

impl<'a> FilterState<'a> {
    pub fn create_state(
        index_tree: &'a DataIndex<'a>,
        filter: &mut Filter,
        parameters: &HashMap<String, Data>,
    ) -> anyhow::Result<Self> {
        let mut condition = filter.condition.clone();
        let keys_iter: Peekable<Box<dyn Iterator<Item = Result<Bytes, Error>> + 'a>> = match &mut condition
        {
            QueryCondition::Range {
                begin,
                end,
                begin_inclusive,
                end_inclusive,
            } => {
                //println!("CREATING STATE index: {:?}", index_tree);
                let begin = begin
                    .clone()
                    .map(|dat| match dat {
                        Data::Signature(Some(sig)) => {
                            //println!("Range begin value: {:?}", parameters.get(&sig.name));
                            if let Some(val) = parameters.get(&sig.name) {
                                *begin = Some(val.clone());
                                Ok(val.clone())
                            } else {
                                Err(anyhow!(
                                    "Parameter {} not supplied for filter uid {}",
                                    sig.name,
                                    filter.filter_uid
                                ))
                            }
                        }
                        actual => Ok(actual.clone()),
                    })
                    .transpose()?;
                let end = end
                    .clone()
                    .map(|dat| match dat {
                        Data::Signature(Some(sig)) => {
                            /*println!(
                                "Range begin value: {:?}, begin inclusive: {}, end inclusive: {}",
                                parameters.get(&sig.name),
                                begin_inclusive,
                                end_inclusive
                            );*/
                            if let Some(val) = parameters.get(&sig.name) {
                                *end = Some(val.clone());
                                Ok(val.clone())
                            } else {
                                Err(anyhow!(
                                    "Parameter {} not supplied for filter uid {}",
                                    sig.name,
                                    filter.filter_uid
                                ))
                            }
                        }
                        actual => Ok(actual.clone()),
                    })
                    .transpose()?;
                if filter.negative {
                    match (begin, end) {
                        (Some(begin), Some(end)) => {
                            let iter1 = index_tree.iter_range(
                                None,
                                Some(begin.clone()),
                                true,
                                !*begin_inclusive,
                            )?;
                            let iter2 = index_tree.iter_range(
                                Some(end.clone()),
                                None,
                                !*end_inclusive,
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
                                !*begin_inclusive,
                            )?;
                            let boxed: Box<dyn Iterator<Item = Result<Bytes, Error>> + 'a> =
                                Box::new(iter);
                            boxed.peekable()
                        }
                        (None, Some(end)) => {
                            let iter = index_tree.iter_range(
                                Some(end.clone()),
                                None,
                                !*end_inclusive,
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
        Ok(FilterState {
            index_tree,
            index_list_index: 0,
            keys_iter: Some(keys_iter),
            current_parameters: parameters.clone(),
            current_condition: condition,
        })
    }

    pub fn with_index(index_tree: &'a DataIndex<'a>, filter: &Filter) -> Self {
        FilterState {
            index_tree,
            index_list_index: 0,
            keys_iter: None,
            current_parameters: HashMap::new(),
            current_condition: filter.condition.clone(),
        }
    }
}
#[derive(Clone, Debug)]
pub struct JoinState {
    pub current_left_row: Option<Row>,
    pub current_parameters: HashMap<String, Data>,
}

pub struct QueryState<'a> {
    pub rows_tree: &'a Tree<'a>,
    pub filter_states: BTreeMap<usize, FilterState<'a>>,
    pub join_states: BTreeMap<usize, JoinState>,
}

#[derive(Clone, Debug)]
pub struct Filter {
    pub filter_uid: usize,
    pub table_name: String,
    pub index_column_name: String,
    pub column_index: usize,
    pub negative: bool,
    pub condition: QueryCondition,
}

impl Filter {
    pub fn evaluate_row(&self, query_state: &QueryState, row: &Row) -> anyhow::Result<bool> {
        let filter_state = query_state
            .filter_states
            .get(&self.filter_uid)
            .ok_or(QueryError::InvalidFilterState)?;
        let eval = filter_state.current_condition
                               .evaluate(row[filter_state.index_tree.column_index].clone())?;
        Ok(if self.negative { !eval } else { eval })
    }

    fn yield_row(&mut self, query_state: &mut QueryState) -> anyhow::Result<Option<(Data, Row)>> {
        let filter_state = query_state
            .filter_states
            .get_mut(&self.filter_uid)
            .ok_or(QueryError::InvalidFilterState)?;
        let mut keys_iter = filter_state.keys_iter.as_mut()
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
        Filter {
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
                let begin = begin
                    .as_ref()
                    .map(|dat| match dat {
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
                let end = end
                    .as_ref()
                    .map(|dat| match dat {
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

#[derive(Clone, Debug)]
pub enum QueryStage {
    Filter {
        alternatives: Vec<Filter>,
        current_alternative: usize,
        next: Option<Box<QueryPipeline>>,
    },
    Join {
        join_uid: usize,
        left: Box<QueryPipeline>,
        right: Box<QueryPipeline>,
        //matches: BTreeMap<ID, ID>,
        left_signature: Vec<Column>,
        left_inclusive: bool,
        right_inclusive: bool,
    },
}

#[derive(Clone, Debug)]
pub struct QueryPipeline {
    pub(crate) signature: Option<Vec<Column>>,
    active_fields: Option<Vec<usize>>,
    stage: QueryStage,
}

impl QueryPipeline {
    pub fn new_filter(
        alternatives: Vec<Filter>,
        signature: Option<Vec<Column>>,
        active_fields: Option<Vec<usize>>,
    ) -> anyhow::Result<Self> {
        Ok(QueryPipeline {
            signature,
            active_fields,
            stage: QueryStage::Filter {
                alternatives,
                current_alternative: 0,
                next: None,
            },
        })
    }

    pub fn new_join(
        left: QueryPipeline,
        right: QueryPipeline,
        left_inclusive: bool,
        right_inclusive: bool,
    ) -> anyhow::Result<Self> {
        let left_signature = left
            .signature_deduction().0
            .ok_or(anyhow!("Left signature could not be deduced"))?;
        let mut pipeline = QueryPipeline {
            signature: None,
            active_fields: None,
            stage: QueryStage::Join {
                join_uid: 0,
                left: Box::new(left),
                right: Box::new(right),
                //matches,
                left_signature,
                left_inclusive,
                right_inclusive,
            },
        };
        (pipeline.signature, pipeline.active_fields) = pipeline.signature_deduction();
        Ok(pipeline)
    }

    pub fn next(&mut self, query_state: &mut QueryState) -> anyhow::Result<Option<Row>> {
        match &mut self.stage {
            QueryStage::Filter {
                alternatives,
                current_alternative,
                next,
            } => {
                if let Some(next) = next {
                    while let Some(row) = next.next(query_state)? {
                        for filter in alternatives.iter() {
                            if filter.evaluate_row(query_state, &row)? {
                                return Ok(Some(row));
                            }
                        }
                    }
                } else {
                    loop {
                        let row = alternatives[*current_alternative].next(query_state)?;
                        if let Some(row) = row {
                            return Ok(Some(row));
                        }
                        let next_alternative = *current_alternative + 1;
                        if next_alternative >= alternatives.len() {
                            return Ok(None);
                        }
                        *current_alternative = next_alternative;
                    }
                }
                Ok(None)
            }
            QueryStage::Join {
                join_uid,
                left,
                right,
                //matches,
                left_signature,
                left_inclusive,
                right_inclusive,
            } => {
                let mut join_state = query_state
                    .join_states
                    .get(join_uid)
                    .ok_or(QueryError::InvalidJoinState)?
                    .clone();
                if join_state.current_left_row.is_none() {
                    join_state.current_left_row = left.next(query_state)?;
                    //println!("INITIALLY: got left row {:?}", join_state.current_left_row);
                    if join_state.current_left_row.is_some() {
                        for (i, col) in left_signature.iter().enumerate() {
                            join_state.current_parameters.insert(
                                col.signature.name.clone(),
                                join_state.current_left_row.as_ref().unwrap()[i].clone(),
                            );
                        }
                        right.set_parameters(query_state, &join_state.current_parameters)?;
                        //println!("Right params: {:#?}", right_params);
                    }
                }
                while let Some(left_row) = join_state.current_left_row.as_mut() {
                    if let Some(right_row) = right.next(query_state)? {
                        //println!("Got right row: {:#?}", right_row);
                        let mut final_row = Vec::with_capacity(left_row.len() + right_row.len());
                        final_row.extend(left_row.iter().cloned());
                        final_row.extend(right_row.into_iter());
                        query_state.join_states.insert(*join_uid, join_state);
                        //println!("Got final row: {:#?}", final_row);
                        return Ok(Some(final_row));
                    } else {
                        join_state.current_left_row = left.next(query_state)?;
                        //println!("got left row {:?}", join_state.current_left_row);
                        if join_state.current_left_row.is_some() {
                            for (i, col) in left_signature.iter().enumerate() {
                                join_state.current_parameters.insert(
                                    col.signature.name.clone(),
                                    join_state.current_left_row.as_ref().unwrap()[i].clone(),
                                );
                            }
                            right.set_parameters(query_state, &join_state.current_parameters)?;
                            //println!("Right params: {:#?}", right_params);
                        }
                    }
                }
                Ok(None)
            }
        }
    }

    pub fn signature_deduction(&self) -> (Option<Vec<Column>>, Option<Vec<usize>>) {
        match &self.stage {
            QueryStage::Filter { .. } => (self.signature.clone(), self.active_fields.clone()),
            QueryStage::Join { left, right, .. } => {
                let (mut left_signature, mut left_active_fields) = left.signature_deduction();
                let mut left_signature = left_signature.unwrap_or(Vec::new());
                let mut left_active_fields = left_active_fields.unwrap_or(left_signature.iter().enumerate().map(|(i, _)| i).collect::<Vec<usize>>());
                let (right_signature, right_active_fields) = right.signature_deduction();
                let right_signature = right_signature.unwrap_or(Vec::new());
                let right_active_fields = right_active_fields.unwrap_or(right_signature.iter().enumerate().map(|(i, _)| i).collect::<Vec<usize>>());
                for index in right_active_fields {
                    left_active_fields.push(index + left_signature.len());
                }
                left_signature.extend(right_signature);

                (if left_signature.is_empty() {
                    None
                } else {
                    Some(left_signature)
                }, if left_active_fields.is_empty() {
                    None
                } else {
                    Some(left_active_fields)
                })
            }
        }
    }

    pub fn table_names(&self) -> HashSet<String> {
        match &self.stage {
            QueryStage::Filter {
                alternatives, next, ..
            } => {
                let mut indexes = alternatives
                    .iter()
                    .map(|alt| alt.table_name.clone())
                    .collect::<HashSet<String>>();
                indexes.extend(
                    next.as_ref()
                        .map(|p| p.table_names())
                        .unwrap_or(HashSet::new()),
                );
                indexes
            }
            QueryStage::Join { left, right, .. } => {
                let mut indexes = left.table_names();
                indexes.extend(right.table_names());
                indexes
            }
        }
    }

    pub fn chain(&mut self, what: QueryPipeline) -> anyhow::Result<()> {
        if let QueryStage::Filter {
            alternatives, next, ..
        } = &mut self.stage
        {
            if let Some(next) = next {
                next.chain(what)
            } else {
                *next = Some(Box::new(what));
                Ok(())
            }
        } else {
            Err(anyhow!("Cannot chain to a non-filter pipeline"))
        }
    }

    pub fn prioritise_skinny(&mut self, query_state: &QueryState) -> anyhow::Result<()> {
        match &mut self.stage {
            QueryStage::Filter {
                alternatives, next, ..
            } => {
                // TODO: suspicious unwrapment, make sure to only optimize when context is valid
                alternatives.sort_by(|a, b| {
                    a.fattiness(query_state)
                     .unwrap()
                     .cmp(&b.fattiness(query_state).unwrap())
                });
                if let Some(next) = next {
                    next.prioritise_skinny(query_state)
                } else {
                    Ok(())
                }
            }
            QueryStage::Join { .. } => Ok(()),
        }
    }

    pub fn fattiness(&self, query_state: &QueryState) -> anyhow::Result<u64> {
        match &self.stage {
            QueryStage::Filter { alternatives, .. } => {
                alternatives.iter().map(|a| a.fattiness(query_state)).sum()
            }
            QueryStage::Join { left, right, .. } => {
                Ok(left.fattiness(query_state)? * right.fattiness(query_state)?)
            }
        }
    }

    fn split_list(
        mut head: Option<Box<QueryPipeline>>,
    ) -> (Option<Box<QueryPipeline>>, Option<Box<QueryPipeline>>) {
        if head.is_none() {
            return (head, None);
        }
        if let QueryStage::Filter { next, .. } = &mut head.as_mut().unwrap().stage {
            if next.is_none() {
                return (head, None);
            }

            let mut len = 0;
            let mut current = head.as_ref();
            while let Some(node) = current {
                if let QueryStage::Filter { next, .. } = &node.stage {
                    len += 1;
                    current = next.as_ref();
                } else {
                    panic!();
                }
            }

            let split_point_index = (len - 1) / 2;

            let mut current_mut = head.as_mut().unwrap();
            for _ in 0..split_point_index {
                if let QueryStage::Filter { next, .. } = &mut current_mut.stage {
                    current_mut = next.as_mut().unwrap();
                } else {
                    panic!();
                }
            }

            let second_half = if let QueryStage::Filter { next, .. } = &mut current_mut.stage {
                next.take()
            } else {
                panic!()
            };

            (head, second_half)
        } else {
            panic!();
        }
    }

    fn merge_sorted_lists_descending(
        query_state: &QueryState,
        mut list1: Option<Box<QueryPipeline>>,
        mut list2: Option<Box<QueryPipeline>>,
    ) -> anyhow::Result<Option<Box<QueryPipeline>>> {
        let mut dummy_head: Option<Box<QueryPipeline>> = None;
        let mut current_tail = &mut dummy_head;

        loop {
            match (list1.as_ref(), list2.as_ref()) {
                (Some(node1), Some(node2)) => {
                    if node1.fattiness(query_state)? >= node2.fattiness(query_state)? {
                        let mut chosen_node = list1.take().unwrap();
                        if let QueryStage::Filter { next, .. } = &mut chosen_node.stage {
                            list1 = next.take();
                            let reinserted = current_tail.insert(chosen_node);
                            if let QueryStage::Filter { next, .. } = &mut reinserted.stage {
                                current_tail = next;
                            } else {
                                panic!();
                            }
                        }
                    } else {
                        let mut chosen_node = list2.take().unwrap();
                        if let QueryStage::Filter { next, .. } = &mut chosen_node.stage {
                            list2 = next.take();
                            let reinserted = current_tail.insert(chosen_node);
                            if let QueryStage::Filter { next, .. } = &mut reinserted.stage {
                                current_tail = next;
                            } else {
                                panic!();
                            }
                        }
                    }
                }
                (Some(_), None) => {
                    let _ = current_tail.insert(list1.take().unwrap());
                    break;
                }
                (None, Some(_)) => {
                    let _ = current_tail.insert(list2.take().unwrap());
                    break;
                }
                (None, None) => {
                    break;
                }
            }
        }

        Ok(dummy_head)
    }

    fn sort_pipeline(
        query_state: &QueryState,
        mut head: Option<Box<QueryPipeline>>,
    ) -> anyhow::Result<Option<Box<QueryPipeline>>> {
        if head.is_none() {
            return Ok(head);
        }
        match &mut head.as_mut().unwrap().stage {
            QueryStage::Filter { next, .. } => {
                if next.is_none() {
                    return Ok(head);
                }

                let (list1, list2) = Self::split_list(head.take());

                let sorted_list1 = Self::sort_pipeline(query_state, list1)?;
                let sorted_list2 = Self::sort_pipeline(query_state, list2)?;

                Self::merge_sorted_lists_descending(query_state, sorted_list1, sorted_list2)
            }
            QueryStage::Join { left, right, join_uid, left_signature, left_inclusive, right_inclusive } => {
                *left = Box::new(left.clone().optimize(query_state)?);
                *right = Box::new(right.clone().optimize(query_state)?);
                Ok(head)
            }
        }
    }

    pub fn optimize(mut self, query_state: &QueryState) -> anyhow::Result<Self> {
        let mut intm = *Self::sort_pipeline(query_state, Some(Box::new(self)))?.unwrap();
        intm.prioritise_skinny(query_state)?;
        Ok(intm)
    }

    pub fn create_state<'a>(
        &mut self,
        rows_tree: &'a Tree<'a>,
        indexes_trees: &'a BTreeMap<String, DataIndex<'a>>,
        parameters: &HashMap<String, Data>,
    ) -> anyhow::Result<QueryState<'a>> {
        let mut query_state = QueryState {
            rows_tree,
            filter_states: BTreeMap::new(),
            join_states: BTreeMap::new(),
        };
        let mut filter_uid = 0;
        let mut join_uid = 0;
        self.init_state(
            &mut query_state,
            &indexes_trees,
            Some(parameters),
            &mut filter_uid,
            &mut join_uid,
        )?;
        Ok(query_state)
    }

    fn init_state<'a>(
        &mut self,
        query_state: &mut QueryState<'a>,
        indexes_trees: &'a BTreeMap<String, DataIndex<'a>>,
        parameters: Option<&HashMap<String, Data>>,
        filter_uid: &mut usize,
        join_uid: &mut usize,
    ) -> anyhow::Result<()> {
        match &mut self.stage {
            QueryStage::Filter {
                alternatives, next, ..
            } => {
                for filter in alternatives.iter_mut() {
                    filter.filter_uid = *filter_uid;
                    *filter_uid += 1;
                    let index = indexes_trees
                        .get(&(filter.table_name.clone() + "." + &filter.index_column_name))
                        .ok_or(anyhow!(
                            "Index tree for column {} not found",
                            filter.index_column_name
                        ))?;
                    let state = if let Some(parameters) = parameters {
                        FilterState::create_state(index, filter, parameters)?
                    } else {
                        FilterState::with_index(index, &filter)
                    };
                    query_state.filter_states.insert(filter.filter_uid, state);
                }
                if let Some(next) = next {
                    next.init_state(query_state, indexes_trees, parameters, filter_uid, join_uid)?;
                }
                Ok(())
            }
            QueryStage::Join {
                join_uid: this_join_uid,
                left,
                right,
                ..
            } => {
                *this_join_uid = *join_uid;
                *join_uid += 1;
                // left is a full blown query so
                query_state.join_states.insert(
                    *this_join_uid,
                    JoinState {
                        current_parameters: HashMap::new(),
                        current_left_row: None,
                    },
                );
                left.init_state(query_state, indexes_trees, parameters, filter_uid, join_uid)?;
                right.init_state(query_state, indexes_trees, None, filter_uid, join_uid)?;
                Ok(())
            }
        }
    }

    fn set_parameters(
        &mut self,
        query_state: &mut QueryState,
        parameters: &HashMap<String, Data>,
    ) -> anyhow::Result<()> {
        match &mut self.stage {
            QueryStage::Filter {
                alternatives, next, ..
            } => {
                for filter in alternatives.iter_mut() {
                    let filter_state = query_state
                        .filter_states
                        .get_mut(&filter.filter_uid)
                        .ok_or(QueryError::InvalidFilterState)?;
                    *filter_state = FilterState::create_state(
                        filter_state.index_tree.clone(),
                        filter,
                        parameters,
                    )?;
                }
                if let Some(next) = next {
                    next.set_parameters(query_state, parameters)?;
                }
                Ok(())
            }
            QueryStage::Join { left, right, .. } => {
                left.set_parameters(query_state, parameters)?;
                //right.switch_parameters(query_state, parameters)?;
                Ok(())
            }
        }
    }

    pub fn collect(
        mut self,
        rows_tree: &Tree,
        indexes_trees: &BTreeMap<String, DataIndex>,
        parameters: &HashMap<String, Data>,
    ) -> anyhow::Result<Vec<Row>> {
        let mut query_state = self.create_state(rows_tree, indexes_trees, parameters)?;
        self = self.optimize(&query_state)?;
        println!("OPTIMIZED: {:#?}", self);
        println!("STARTING");
        let mut header = None;
        if let Some(signature) = self.signature.as_ref() {
            let signature = if let Some(active_fields) = &self.active_fields {
                active_fields
                    .iter()
                    .map(|i| signature[*i].clone())
                    .collect()
            } else {
                self.signature.as_ref().unwrap().clone()
            };
            header = Some(
                signature
                    .iter()
                    .map(|sig| Data::Signature(Some(Box::new(sig.signature.clone()))))
                    .collect(),
            );
        };
        println!("FETCHING");
        let mut rows: HashSet<Row> = HashSet::with_capacity(100000);
        println!("pass");
        while let Some(mut row) = self.next(&mut query_state)? {
            if let Some(active_fields) = &self.active_fields {
                let mut new_row = Vec::with_capacity(active_fields.len());
                for i in active_fields {
                    new_row.push(row[*i].clone());
                }
                row = new_row;
            }
            if rows.contains(&row) {
                continue;
            }
            rows.insert(row);
        }
        println!("RETURNING");
        Ok(header
            .into_iter()
            .chain(rows.into_iter())
            .collect::<Vec<Row>>())
    }
}

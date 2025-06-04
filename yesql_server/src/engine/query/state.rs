use std::collections::{BTreeMap, HashMap};
use std::iter::Peekable;
use anyhow::anyhow;
use canopydb::{Bytes, Error, Tree};
use crate::engine::data::{Data, Row};
use crate::engine::query::data_index::DataIndex;
use crate::engine::query::error::QueryError;
use crate::engine::query::filter::{Selection, QueryCondition};
use crate::engine::query::reduction::ReductionOperator;

#[derive(Clone, Debug)]
pub struct JoinState {
    pub current_left_row: Option<Row>,
    pub current_parameters: HashMap<String, Data>,
}

pub struct ReductionState {
    pub default_reduction_fields_signature: Vec<Data>,
    pub groups: HashMap<Vec<Data>, Vec<Data>>,
    pub result: Option<Vec<Row>>,
    pub iter_index: usize,
}

impl ReductionState {
    pub fn collect(&mut self, reductions: HashMap<usize, ReductionOperator>, has_groups: bool) -> anyhow::Result<()> {
        let mut result = Vec::new();
        for (group, accumulators) in self.groups.drain() {
            let mut row = Vec::with_capacity(group.len() + accumulators.len());
            if has_groups {
                row.extend(group);
            }
            for (i, accumulator) in accumulators.into_iter().enumerate() {
                row.push(reductions.get(&i).ok_or(QueryError::InvalidReductionState)?.get_result(&accumulator)?);
            }
            result.push(row);
        }
        self.result = Some(result);
        self.iter_index = 0;
        Ok(())
    }

    pub fn next(&mut self) -> anyhow::Result<Option<Row>> {
        if self.iter_index < self.result.as_ref().ok_or(QueryError::InvalidReductionState)?.len() {
            let row = self.result.as_ref().ok_or(QueryError::InvalidReductionState)?.get(self.iter_index).cloned();
            self.iter_index += 1;
            Ok(row)
        } else {
            Ok(None)
        }
    }
}

pub struct SortState {
    pub result: Option<Vec<Row>>,
    pub iter_index: usize,
}

impl SortState {
    pub fn next(&mut self) -> anyhow::Result<Option<Row>> {
        if self.iter_index < self.result.as_ref().ok_or(QueryError::InvalidReductionState)?.len() {
            let row = self.result.as_ref().ok_or(QueryError::InvalidReductionState)?.get(self.iter_index).cloned();
            self.iter_index += 1;
            Ok(row)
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
        filter: &mut Selection,
        parameters: &HashMap<String, Data>,
    ) -> anyhow::Result<Self> {
        let mut condition = filter.condition.clone();
        let keys_iter: Peekable<Box<dyn Iterator<Item = Result<Bytes, Error>> + 'a>> =
            match &mut condition {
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

    pub fn with_index(index_tree: &'a DataIndex<'a>, filter: &Selection) -> Self {
        FilterState {
            index_tree,
            index_list_index: 0,
            keys_iter: None,
            current_parameters: HashMap::new(),
            current_condition: filter.condition.clone(),
        }
    }
}


pub struct QueryState<'a> {
    pub rows_tree: &'a Tree<'a>,
    pub filter_states: BTreeMap<usize, FilterState<'a>>,
    pub join_states: BTreeMap<usize, JoinState>,
    pub reduction_states: BTreeMap<usize, ReductionState>,
    pub sort_states: BTreeMap<usize, SortState>,
}

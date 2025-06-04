use crate::engine::data::{Attributes, Data, Row, Variable};
use crate::engine::query::data_index::DataIndex;
use crate::engine::query::error::QueryError;
use crate::engine::query::filter::{Filter, Selection};
use crate::engine::query::reduction::ReductionOperator;
use crate::engine::query::state::{FilterState, JoinState, QueryState, ReductionState, SortState};
use crate::engine::table::Column;
use anyhow::anyhow;
use canopydb::Tree;
use rayon::prelude::ParallelSliceMut;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Clone, Debug)]
pub enum QueryStage {
    Select {
        alternatives: Vec<Selection>,
        current_alternative: usize,
        next: Option<Box<QueryPipeline>>,
    },
    Filter {
        alternatives: Vec<Filter>,
        next: Option<Box<QueryPipeline>>,
    },
    Join {
        join_uid: usize,
        left: Box<QueryPipeline>,
        right: Box<QueryPipeline>,
        //matches: BTreeMap<ID, ID>,
        left_signature: Vec<Variable>,
        left_inclusive: bool,
        right_inclusive: bool,
    },
    Reduce {
        reduction_uid: usize,
        reductions: BTreeMap<usize, Vec<ReductionOperator>>,
        grouping_fields: Vec<usize>,
        next: Box<QueryPipeline>,
    },
    Sort {
        sort_uid: usize,
        sort_fields: Vec<(usize, bool)>,
        next: Box<QueryPipeline>,
    },
}

#[derive(Clone, Debug)]
pub struct QueryPipeline {
    pub(crate) signature: Option<Vec<Variable>>,
    pub(crate) active_fields: Option<Vec<usize>>,
    pub(crate) stage: QueryStage,
}

impl QueryPipeline {
    pub fn new_select(
        alternatives: Vec<Selection>,
        signature: Vec<Variable>,
        active_fields: Option<Vec<usize>>,
    ) -> anyhow::Result<Self> {
        Ok(QueryPipeline {
            signature: Some(signature),
            active_fields,
            stage: QueryStage::Select {
                alternatives,
                current_alternative: 0,
                next: None,
            },
        })
    }

    pub fn new_filter(alternatives: Vec<Filter>, next: Option<QueryPipeline>, active_fields: Option<Vec<usize>>) -> anyhow::Result<Self> {
        let (signature, next_active_fields) = next.clone().map(|next| next.signature_deduction()).unwrap_or((None, None));
        let active_fields = active_fields.or(next_active_fields);
        Ok(Self {
            signature,
            active_fields,
            stage: QueryStage::Filter {
                alternatives,
                next: next.map(|n| Box::new(n)),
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
            .signature_deduction()
            .0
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

    pub fn new_reduce(
        next: QueryPipeline,
        columns_reductions: HashMap<String, Vec<ReductionOperator>>,
        grouping_field_names: Vec<String>,
    ) -> anyhow::Result<Self> {
        let next_signature = next
            .signature_deduction()
            .0
            .ok_or(anyhow!("Left signature could not be deduced"))?;
        let mut reductions = BTreeMap::new();
        let mut grouping_fields = Vec::new();
        for (i, sig) in next_signature.iter().enumerate() {
            if columns_reductions.contains_key(&sig.name) {
                reductions.insert(i, columns_reductions.get(&sig.name).unwrap().clone());
            } else if grouping_field_names.contains(&sig.name) {
                grouping_fields.push(i);
            }
        }
        let mut pipeline = QueryPipeline {
            signature: None,
            active_fields: None,
            stage: QueryStage::Reduce {
                reduction_uid: 0,
                reductions,
                grouping_fields,
                next: Box::new(next),
            },
        };
        (pipeline.signature, pipeline.active_fields) = pipeline.signature_deduction();
        Ok(pipeline)
    }

    pub fn new_sort(
        next: QueryPipeline,
        columns_sorts: Vec<(String, bool)>,
    ) -> anyhow::Result<Self> {
        let next_signature = next
            .signature_deduction()
            .0
            .ok_or(anyhow!("Left signature could not be deduced"))?;
        let mut sorts = Vec::new();
        for (field_name, sort_direction) in columns_sorts.iter() {
            sorts.push((
                next_signature
                    .iter()
                    .position(|sig| sig.name == *field_name)
                    .unwrap(),
                sort_direction.clone(),
            ));
        }
        println!("SORTS INDICES: {:#?}", sorts);
        let mut pipeline = QueryPipeline {
            signature: None,
            active_fields: None,
            stage: QueryStage::Sort {
                sort_uid: 0,
                sort_fields: sorts,
                next: Box::new(next),
            },
        };
        (pipeline.signature, pipeline.active_fields) = pipeline.signature_deduction();
        Ok(pipeline)
    }

    pub fn next(&mut self, query_state: &mut QueryState) -> anyhow::Result<Option<Row>> {
        match &mut self.stage {
            QueryStage::Select {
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
                let mut no_match = false;
                if join_state.current_left_row.is_none() {
                    join_state.current_left_row = left.next(query_state)?;
                    //println!("INITIALLY: got left row {:?}", join_state.current_left_row);
                    if join_state.current_left_row.is_some() {
                        for (i, col) in left_signature.iter().enumerate() {
                            join_state.current_parameters.insert(
                                col.name.clone(),
                                join_state.current_left_row.as_ref().unwrap()[i].clone(),
                            );
                        }
                        right.set_parameters(query_state, &join_state.current_parameters)?;
                        //println!("Right params: {:#?}", right_params);
                    }
                    no_match = true;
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
                        let old_left_row = left_row.clone();
                        join_state.current_left_row = left.next(query_state)?;
                        //println!("got left row {:?}", join_state.current_left_row);
                        if join_state.current_left_row.is_some() {
                            for (i, col) in left_signature.iter().enumerate() {
                                join_state.current_parameters.insert(
                                    col.name.clone(),
                                    join_state.current_left_row.as_ref().unwrap()[i].clone(),
                                );
                            }
                            right.set_parameters(query_state, &join_state.current_parameters)?;
                            //println!("Right params: {:#?}", right_params);
                        }
                        query_state
                            .join_states
                            .insert(*join_uid, join_state.clone());
                        if *left_inclusive && no_match {
                            let mut final_row = Vec::with_capacity(
                                self.signature
                                    .as_ref()
                                    .ok_or(QueryError::InvalidJoinState)?
                                    .len(),
                            );
                            final_row.extend(old_left_row);
                            let difference = final_row.capacity() - final_row.len();
                            for _ in 0..difference {
                                final_row.push(Data::Integer(None));
                            }
                            return Ok(Some(final_row));
                        }
                        no_match = true;
                    }
                }
                Ok(None)
            }
            QueryStage::Reduce {
                reduction_uid,
                reductions,
                grouping_fields,
                next,
            } => {
                if query_state
                    .reduction_states
                    .get_mut(reduction_uid)
                    .ok_or(QueryError::InvalidReductionState)?
                    .result
                    .is_none()
                {
                    while let Some(row) = next.next(query_state)? {
                        let state = query_state
                            .reduction_states
                            .get_mut(reduction_uid)
                            .ok_or(QueryError::InvalidReductionState)?;
                        let mut group = Vec::new();
                        if grouping_fields.is_empty() {
                            group.push(Data::Logical(Some(true)));
                        } else {
                            for i in grouping_fields.iter() {
                                group.push(row.get(*i).ok_or(QueryError::InvalidData)?.clone());
                            }
                        }
                        let reduction_accumulators = state
                            .groups
                            .entry(group)
                            .or_insert(state.default_reduction_fields_signature.clone());
                        let mut acc_index = 0;
                        for (field_index, reductions) in reductions.iter() {
                            for reduction in reductions {
                                reduction.operate(
                                    row.get(*field_index)
                                        .ok_or(QueryError::InvalidData)?
                                        .clone(),
                                    reduction_accumulators
                                        .get_mut(acc_index)
                                        .ok_or(QueryError::InvalidData)?,
                                )?;
                                acc_index += 1;
                            }
                        }
                    }
                    let mut reductions_accumulator_index_map = HashMap::new();
                    let mut acc_index = 0;
                    for (field_index, reductions) in reductions.iter() {
                        for reduction in reductions {
                            reductions_accumulator_index_map.insert(acc_index, reduction.clone());
                            acc_index += 1;
                        }
                    }
                    query_state
                        .reduction_states
                        .get_mut(reduction_uid)
                        .ok_or(QueryError::InvalidReductionState)?
                        .collect(
                            reductions_accumulator_index_map,
                            !grouping_fields.is_empty(),
                        )?;
                }
                query_state
                    .reduction_states
                    .get_mut(reduction_uid)
                    .ok_or(QueryError::InvalidReductionState)?
                    .next()
            }
            QueryStage::Sort {
                sort_uid,
                sort_fields,
                next,
            } => {
                if query_state
                    .sort_states
                    .get(sort_uid)
                    .ok_or(QueryError::InvalidSortState)?
                    .result
                    .is_none()
                {
                    let mut rows = Vec::new();
                    while let Some(row) = next.next(query_state)? {
                        rows.push(row);
                    }
                    let sort_fields = sort_fields.clone();
                    rows.par_sort_unstable_by(move |a, b| {
                        for (field_index, direction) in sort_fields.iter() {
                            let a = &a[*field_index];
                            let b = &b[*field_index];
                            let ord = match direction {
                                true => (*a).cmp(b),
                                false => (*b).cmp(a),
                            };
                            if !ord.is_eq() {
                                return ord;
                            }
                        }
                        Ordering::Equal
                    });
                    let state = query_state
                        .sort_states
                        .get_mut(sort_uid)
                        .ok_or(QueryError::InvalidSortState)?;
                    state.result = Some(rows);
                    state.iter_index = 0;
                }
                query_state
                    .sort_states
                    .get_mut(sort_uid)
                    .ok_or(QueryError::InvalidSortState)?
                    .next()
            }
            QueryStage::Filter { alternatives, next } => {
                while let Some(row) = next.as_mut().unwrap().next(query_state)? {
                    for alternative in alternatives.iter() {
                        if alternative.evaluate_row(query_state, &row)? {
                            return Ok(Some(row));
                        }
                    }
                }
                Ok(None)
            }
        }
    }

    pub fn signature_deduction(&self) -> (Option<Vec<Variable>>, Option<Vec<usize>>) {
        match &self.stage {
            QueryStage::Select { .. } => (self.signature.clone(), self.active_fields.clone()),
            QueryStage::Join { left, right, .. } => {
                let (mut left_signature, mut left_active_fields) = left.signature_deduction();
                let mut left_signature = left_signature.unwrap_or(Vec::new());
                let mut left_active_fields = left_active_fields.unwrap_or(
                    left_signature
                        .iter()
                        .enumerate()
                        .map(|(i, _)| i)
                        .collect::<Vec<usize>>(),
                );
                let (right_signature, right_active_fields) = right.signature_deduction();
                let right_signature = right_signature.unwrap_or(Vec::new());
                let right_active_fields = right_active_fields.unwrap_or(
                    right_signature
                        .iter()
                        .enumerate()
                        .map(|(i, _)| i)
                        .collect::<Vec<usize>>(),
                );
                for index in right_active_fields {
                    left_active_fields.push(index + left_signature.len());
                }
                left_signature.extend(right_signature);

                (
                    if left_signature.is_empty() {
                        None
                    } else {
                        Some(left_signature)
                    },
                    if left_active_fields.is_empty() {
                        None
                    } else {
                        Some(left_active_fields)
                    },
                )
            }
            QueryStage::Reduce {
                next,
                reductions,
                grouping_fields,
                ..
            } => {
                let (next_signature, next_active_fields) = next.signature_deduction();
                let next_signature = next_signature.unwrap_or(Vec::new());
                let mut my_signature = Vec::new();
                //let mut my_active_fields = Vec::new();
                for i in grouping_fields.iter() {
                    my_signature.push(next_signature[*i].clone());
                    //my_active_fields.push(i.clone());
                }
                //let act_field_pos = my_active_fields.len();
                for (i, (red_col_i, reductions)) in reductions.iter().enumerate() {
                    for reduction in reductions {
                        my_signature.push(Variable {
                            name: next_signature.get(*red_col_i).unwrap().name.clone()
                                + "."
                                + &reduction.name(),
                            data: Data::Float(None),
                            attributes: Attributes::default(),
                        });
                    }
                    //my_active_fields.push(act_field_pos + i);
                }
                (Some(my_signature), None)
            }
            QueryStage::Sort { next, .. } => next.signature_deduction(),
            QueryStage::Filter { next, .. } => next.as_ref().unwrap().signature_deduction(),
        }
    }

    pub fn table_names(&self) -> HashSet<String> {
        match &self.stage {
            QueryStage::Select {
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
            QueryStage::Reduce { next, .. } => next.table_names(),
            QueryStage::Sort { next, .. } => next.table_names(),
            QueryStage::Filter { next, .. } => next.as_ref().unwrap().table_names(),
        }
    }

    pub fn chain(&mut self, what: QueryPipeline) -> anyhow::Result<()> {
        match &mut self.stage {
            QueryStage::Select {
                alternatives, next, ..
            } => {
                if let Some(next) = next {
                    next.chain(what)
                } else {
                    *next = Some(Box::new(what));
                    Ok(())
                }
            }
            QueryStage::Filter {
                alternatives, next, ..
            } => {
                if let Some(next) = next {
                    next.chain(what)
                } else {
                    *next = Some(Box::new(what));
                    Ok(())
                }
            }
            _ => {
                Err(anyhow!("Cannot chain to a non-filter pipeline"))
            }
        }
    }

    pub fn prioritise_skinny(&mut self, query_state: &QueryState) -> anyhow::Result<()> {
        match &mut self.stage {
            QueryStage::Select {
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
            QueryStage::Reduce { next, .. } => next.prioritise_skinny(query_state),
            QueryStage::Sort { next, .. } => next.prioritise_skinny(query_state),
            QueryStage::Filter { next, .. } => next.as_mut().unwrap().prioritise_skinny(query_state),
        }
    }

    pub fn fattiness(&self, query_state: &QueryState) -> anyhow::Result<u64> {
        match &self.stage {
            QueryStage::Select { alternatives, .. } => {
                alternatives.iter().map(|a| a.fattiness(query_state)).sum()
            }
            QueryStage::Join { left, right, .. } => {
                Ok(left.fattiness(query_state)? * right.fattiness(query_state)?)
            }
            QueryStage::Reduce { next, .. } => next.fattiness(query_state),
            QueryStage::Sort { next, .. } => next.fattiness(query_state),
            QueryStage::Filter { next, .. } => next.as_ref().unwrap().fattiness(query_state),
        }
    }

    fn split_list(
        mut head: Option<Box<QueryPipeline>>,
    ) -> (Option<Box<QueryPipeline>>, Option<Box<QueryPipeline>>) {
        if head.is_none() {
            return (head, None);
        }
        if let QueryStage::Select { next, .. } = &mut head.as_mut().unwrap().stage {
            if next.is_none() {
                return (head, None);
            }

            let mut len = 0;
            let mut current = head.as_ref();
            while let Some(node) = current {
                if let QueryStage::Select { next, .. } = &node.stage {
                    len += 1;
                    current = next.as_ref();
                } else {
                    panic!();
                }
            }

            let split_point_index = (len - 1) / 2;

            let mut current_mut = head.as_mut().unwrap();
            for _ in 0..split_point_index {
                if let QueryStage::Select { next, .. } = &mut current_mut.stage {
                    current_mut = next.as_mut().unwrap();
                } else {
                    panic!();
                }
            }

            let second_half = if let QueryStage::Select { next, .. } = &mut current_mut.stage {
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
                        if let QueryStage::Select { next, .. } = &mut chosen_node.stage {
                            list1 = next.take();
                            let reinserted = current_tail.insert(chosen_node);
                            if let QueryStage::Select { next, .. } = &mut reinserted.stage {
                                current_tail = next;
                            } else {
                                panic!();
                            }
                        }
                    } else {
                        let mut chosen_node = list2.take().unwrap();
                        if let QueryStage::Select { next, .. } = &mut chosen_node.stage {
                            list2 = next.take();
                            let reinserted = current_tail.insert(chosen_node);
                            if let QueryStage::Select { next, .. } = &mut reinserted.stage {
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
            QueryStage::Select { next, .. } => {
                if next.is_none() {
                    return Ok(head);
                }

                let (list1, list2) = Self::split_list(head.take());

                let sorted_list1 = Self::sort_pipeline(query_state, list1)?;
                let sorted_list2 = Self::sort_pipeline(query_state, list2)?;

                Self::merge_sorted_lists_descending(query_state, sorted_list1, sorted_list2)
            }
            QueryStage::Join {
                left,
                right,
                join_uid,
                left_signature,
                left_inclusive,
                right_inclusive,
            } => {
                *left = Box::new(left.clone().optimize(query_state)?);
                *right = Box::new(right.clone().optimize(query_state)?);
                Ok(head)
            }
            QueryStage::Reduce { next, .. } => {
                *next = Box::new(next.clone().optimize(query_state)?);
                Ok(head)
            }
            QueryStage::Sort { next, .. } => {
                *next = Box::new(next.clone().optimize(query_state)?);
                Ok(head)
            }
            QueryStage::Filter { next, .. } => {
                *next = Some(Box::new(next.clone().unwrap().optimize(query_state)?));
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
            reduction_states: BTreeMap::new(),
            sort_states: BTreeMap::new(),
        };
        let mut filter_uid = 0;
        let mut join_uid = 0;
        let mut reduction_uid = 0;
        let mut sort_uid = 0;
        self.init_state(
            &mut query_state,
            &indexes_trees,
            Some(parameters),
            &mut filter_uid,
            &mut join_uid,
            &mut reduction_uid,
            &mut sort_uid,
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
        reduction_uid: &mut usize,
        sort_uid: &mut usize,
    ) -> anyhow::Result<()> {
        match &mut self.stage {
            QueryStage::Select {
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
                    next.init_state(
                        query_state,
                        indexes_trees,
                        parameters,
                        filter_uid,
                        join_uid,
                        reduction_uid,
                        sort_uid,
                    )?;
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
                left.init_state(
                    query_state,
                    indexes_trees,
                    parameters,
                    filter_uid,
                    join_uid,
                    reduction_uid,
                    sort_uid,
                )?;
                right.init_state(
                    query_state,
                    indexes_trees,
                    None,
                    filter_uid,
                    join_uid,
                    reduction_uid,
                    sort_uid,
                )?;
                Ok(())
            }
            QueryStage::Reduce {
                reduction_uid: this_reduction_uid,
                next,
                reductions,
                ..
            } => {
                *this_reduction_uid = *reduction_uid;
                *reduction_uid += 1;
                let mut default_acc = Vec::new();
                for (i, reductions) in reductions {
                    for reduction in reductions {
                        default_acc.push(reduction.default_accumulator());
                    }
                }
                query_state.reduction_states.insert(
                    *this_reduction_uid,
                    ReductionState {
                        default_reduction_fields_signature: default_acc,
                        groups: HashMap::new(),
                        result: None,
                        iter_index: 0,
                    },
                );
                next.init_state(
                    query_state,
                    indexes_trees,
                    parameters,
                    filter_uid,
                    join_uid,
                    reduction_uid,
                    sort_uid,
                )?;
                Ok(())
            }
            QueryStage::Sort {
                sort_uid: this_sort_uid,
                next,
                ..
            } => {
                *this_sort_uid = *sort_uid;
                *sort_uid += 1;
                query_state.sort_states.insert(
                    *this_sort_uid,
                    SortState {
                        result: None,
                        iter_index: 0,
                    },
                );
                next.init_state(
                    query_state,
                    indexes_trees,
                    parameters,
                    filter_uid,
                    join_uid,
                    reduction_uid,
                    sort_uid,
                )
            }
            QueryStage::Filter { next, .. } => next.as_mut().unwrap().init_state(query_state, indexes_trees, parameters, filter_uid, join_uid, reduction_uid, sort_uid),
        }
    }

    fn set_parameters(
        &mut self,
        query_state: &mut QueryState,
        parameters: &HashMap<String, Data>,
    ) -> anyhow::Result<()> {
        match &mut self.stage {
            QueryStage::Select {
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
            QueryStage::Reduce { next, .. } => {
                next.set_parameters(query_state, parameters)?;
                Ok(())
            }
            QueryStage::Sort { next, .. } => {
                next.set_parameters(query_state, parameters)?;
                Ok(())
            }
            QueryStage::Filter { next, .. } => {
                next.as_mut().unwrap().set_parameters(query_state, parameters)?;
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
        let mut rows: Vec<Row> = Vec::with_capacity(100000);
        if let Some(signature) = self.signature.as_ref() {
            let signature = if let Some(active_fields) = &self.active_fields {
                active_fields
                    .iter()
                    .map(|i| signature[*i].clone())
                    .collect()
            } else {
                self.signature.as_ref().unwrap().clone()
            };
            rows.push(
                signature
                    .iter()
                    .map(|sig| Data::Signature(Some(Box::new(sig.clone()))))
                    .collect(),
            );
        };
        println!("FETCHING");
        println!("pass");
        while let Some(mut row) = self.next(&mut query_state)? {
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
}

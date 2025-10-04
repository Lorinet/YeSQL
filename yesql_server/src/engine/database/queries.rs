use crate::engine::data::{Data, Opaque, Row};
use crate::engine::database::Database;
use crate::engine::query;
use crate::engine::query::data_index::DataIndex;
use crate::engine::query::pipeline::QueryPipeline;
use crate::engine::query::reduction_builder::ReductionBuilder;
use crate::engine::query::sort_builder::SortBuilder;
use crate::engine::transaction::Transaction;
use crate::script::executor::ProgramContext;
use anyhow::anyhow;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

impl Database {
    pub fn get_all(&mut self, tx: &Transaction, table: &str) -> anyhow::Result<Vec<Row>> {
        let table = self
            .tables
            .iter()
            .find(|t| t.name == table)
            .ok_or(anyhow!("Table {} not found", table))?;
        let mut results = Vec::new();
        let table_tree_name = (if table.index_to.is_some() {
            String::from("index_")
        } else {
            String::from("table_")
        }) + &table.name;
        let table_tree = tx
            .get_tree(table_tree_name.as_bytes())?
            .ok_or(anyhow!("Table records not found"))?;
        let rows_tree = tx
            .get_tree("data".as_bytes())?
            .ok_or(anyhow!("Table records not found"))?;
        for key in table_tree.iter()? {
            let row_ids = key?.1;
            let row_ids = row_ids.chunks_exact(8).collect::<Vec<_>>();
            for row_id in row_ids {
                results.push(serde_cbor::from_slice::<Row>(
                    rows_tree.get(row_id)?.unwrap().as_ref(),
                )?)
            }
        }
        Ok(results)
    }

    pub fn run_query(
        &mut self,
        tx: &Transaction,
        pipeline: QueryPipeline,
    ) -> anyhow::Result<Vec<Row>> {
        let rows_tree = tx
            .get_tree("data".as_bytes())?
            .ok_or(anyhow!("Table records not found"))?;
        let mut indexes_trees = BTreeMap::new();
        let table_names = pipeline.table_names();
        for table_name in table_names {
            let table = self.get_table(table_name.as_str())?;
            let indexes_of = self.get_columns_indexes(&tx, &table)?;
            for (ix, (tree_name, tree)) in indexes_of {
                indexes_trees.insert(
                    table.name.clone() + "." + &table.columns[ix].signature.name,
                    DataIndex {
                        tree,
                        tree_name,
                        column_index: ix,
                        index: true,
                    },
                );
            }
            for (column_index, col) in table.columns.iter().enumerate() {
                let name = col.signature.name.clone();
                let name = table.name.clone() + "." + &name;
                let table_name_start = if table.index_to.is_some() {
                    "index_"
                } else {
                    "table_"
                };
                if !indexes_trees.contains_key(&name) {
                    let tree_name = table_name_start.to_string() + &table.name;
                    let tree = tx
                        .get_tree(tree_name.as_bytes())?
                        .ok_or(anyhow!("Table primary key tree not found"))?;
                    let index =
                        table.primary_key.is_some() && table.primary_key.clone().unwrap() == col.id;
                    indexes_trees.insert(
                        name,
                        DataIndex {
                            tree,
                            tree_name,
                            column_index,
                            index,
                        },
                    );
                }
            }
        }
        Ok(pipeline.collect(&rows_tree, &indexes_trees, &HashMap::new())?)
    }

    pub fn create_join(
        &mut self,
        tx: &Transaction,
        context: Arc<Mutex<ProgramContext>>,
        left: QueryPipeline,
        table: &str,
        right: Data,
        left_inclusive: bool,
        right_inclusive: bool,
    ) -> anyhow::Result<QueryPipeline> {
        let right = self.create_select(tx, context, table, Some(right))?;
        let joinage = QueryPipeline::new_join(left, right, left_inclusive, right_inclusive)?;
        Ok(joinage)
    }

    pub fn create_reduce(
        &mut self,
        next: QueryPipeline,
        condition: Data,
    ) -> anyhow::Result<QueryPipeline> {
        let idiot = ReductionBuilder::new(next);
        if let Data::Procedure(Some(proc)) = condition {
            idiot.assemble_pipeline(*proc)
        } else {
            Err(anyhow!("Invalid reduction procedure: {:?}", condition))
        }
    }

    pub fn create_sort(
        &mut self,
        next: QueryPipeline,
        condition: Data,
    ) -> anyhow::Result<QueryPipeline> {
        let idiot = SortBuilder::new(next);
        if let Data::Procedure(Some(proc)) = condition {
            idiot.assemble_pipeline(*proc)
        } else {
            Err(anyhow!("Invalid reduction procedure: {:?}", condition))
        }
    }

    pub fn create_select(
        &mut self,
        tx: &Transaction,
        context: Arc<Mutex<ProgramContext>>,
        table: &str,
        filter: Option<Data>,
    ) -> anyhow::Result<QueryPipeline> {
        let mut table = self
            .tables
            .iter()
            .find(|t| t.name == table)
            .ok_or(anyhow!("Table {} not found", table))?;
        if let Some(orig) = table.index_to.clone() {
            table = self.get_table(orig.as_str())?;
        }
        let mut indexes_trees = self
            .get_columns_indexes(&tx, &table)?
            .into_iter()
            .map(|(ix, (tree_name, tree))| {
                (
                    table.columns[ix].signature.name.clone(),
                    DataIndex {
                        tree,
                        tree_name,
                        column_index: ix,
                        index: true,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        for (column_index, col) in table.columns.iter().enumerate() {
            let name = col.signature.name.clone();
            if !indexes_trees.contains_key(&name) {
                let tree_name = (String::from("table_") + &table.name);
                let tree = tx
                    .get_tree(tree_name.as_bytes())?
                    .ok_or(anyhow!("Table primary key tree not found"))?;
                let index =
                    table.primary_key.is_some() && table.primary_key.clone().unwrap() == col.id;
                indexes_trees.insert(
                    name.clone(),
                    DataIndex {
                        tree,
                        tree_name,
                        column_index,
                        index,
                    },
                );
            }
        }
        let trees_column_indices = indexes_trees
            .iter()
            .map(|(col, src)| (col.clone(), (col.clone(), src.column_index)))
            .collect::<BTreeMap<_, _>>();
        let idiot = query::select_builder::SelectBuilder::new(
            context,
            table,
            &trees_column_indices,
            table.primary_key.clone().map(|id| {
                table
                    .columns
                    .iter()
                    .find(|c| c.id == id)
                    .unwrap()
                    .signature
                    .name
                    .clone()
            }),
        );
        //println!("FILTER: {:#?}", filter);
        let pipeline = match filter {
            Some(Data::Procedure(Some(filter))) => idiot.assemble_pipeline(*filter)?,
            Some(Data::List(Some(proj))) => {
                idiot.projection(proj.iter().map(|data| data.as_string()).collect())?
            }
            Some(Data::String(Some(proj))) => idiot.projection(Some(vec![proj.clone()]))?,
            None => idiot.projection(None)?,
            _ => {
                return Err(anyhow!("Invalid filter condition"));
            }
        };
        Ok(pipeline)
    }

    pub fn create_filter(
        &mut self,
        context: Arc<Mutex<ProgramContext>>,
        next: QueryPipeline,
        filter: Data,
    ) -> anyhow::Result<QueryPipeline> {

        let idiot = query::filter_builder::FilterBuilder::new(
            context,
            next,
        );
        //println!("FILTER: {:#?}", filter);
        let pipeline = match filter {
            Data::Procedure(Some(filter)) => idiot.assemble_pipeline(*filter)?,
            Data::List(Some(proj)) => {
                idiot.projection(proj.iter().map(|data| data.as_string()).collect())?
            }
            Data::String(Some(proj)) => idiot.projection(Some(vec![proj.clone()]))?,
            _ => {
                return Err(anyhow!("Invalid filter condition"));
            }
        };
        println!("PIPELINE: {:#?}", pipeline);
        Ok(pipeline)
    }
}

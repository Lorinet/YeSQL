use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use anyhow::anyhow;
use crate::engine::data::{Data, Row};
use crate::engine::database::Database;
use crate::engine::query;
use crate::engine::query::DataIndex;
use crate::script::executor::ProgramContext;

impl Database {
    pub fn retrieve(&mut self, table: &str, keyval: Data) -> anyhow::Result<Option<Row>> {
        let table = self
            .tables
            .iter()
            .find(|t| t.name == table)
            .ok_or(anyhow!("Table {} not found", table))?;

        let tx = self.record_file.as_mut().unwrap().begin_read()?;
        let result = {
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
            let key_bytes = serde_cbor::to_vec(&keyval)?;
            let row_key = table_tree.get(&key_bytes)?.map(|bytes| bytes.to_vec());
            if row_key.is_none() {
                return Ok(None);
            }
            let row_key = row_key.unwrap();
            rows_tree
                .get(&row_key)?
                .map(|bytes| serde_cbor::from_slice::<Row>(&bytes.to_vec()))
                .transpose()?
        };
        self.record_file.as_mut().unwrap().sync()?;
        self.save()?;
        println!("YES: {:?}", result);
        Ok(result)
    }
    
    pub fn get_all(&mut self, table: &str) -> anyhow::Result<Vec<Row>> {
        let table = self
            .tables
            .iter()
            .find(|t| t.name == table)
            .ok_or(anyhow!("Table {} not found", table))?;
        let mut results = Vec::new();
        let tx = self.record_file.as_mut().unwrap().begin_read()?;
        {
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
        }
        self.record_file.as_mut().unwrap().sync()?;
        self.save()?;
        Ok(results)
    }

    pub fn select(
        &mut self,
        context: Arc<Mutex<ProgramContext>>,
        table: &str,
        filter: Data,
    ) -> anyhow::Result<Vec<Row>> {
        let table = self
            .tables
            .iter()
            .find(|t| t.name == table)
            .ok_or(anyhow!("Table {} not found", table))?;
        let mut results = Vec::new();
        let tx = self.record_file.as_mut().unwrap().begin_read()?;
        {
            let rows_tree = tx
                .get_tree("data".as_bytes())?
                .ok_or(anyhow!("Table records not found"))?;
            let mut indexes_trees = self
                .get_columns_indexes(&tx, &table)?
                .into_iter()
                .map(|(ix, tree)| {
                    (
                        table.columns[ix].signature.name.clone(),
                        DataIndex {
                            tree,
                            column_index: ix,
                            index: true,
                        },
                    )
                })
                .collect::<BTreeMap<_, _>>();
            for (column_index, col) in table.columns.iter().enumerate() {
                let name = col.signature.name.clone();
                if !indexes_trees.contains_key(&name) {
                    let tree = tx
                        .get_tree((String::from("table_") + &table.name).as_bytes())?
                        .ok_or(anyhow!("Table primary key tree not found"))?;
                    let index =
                        table.primary_key.is_some() && table.primary_key.clone().unwrap() == col.id;
                    indexes_trees.insert(
                        name.clone(),
                        DataIndex {
                            tree,
                            column_index,
                            index,
                        },
                    );
                }
            }
            println!("{:#?}", indexes_trees.keys());
            let idiot = query::optimizer::Idiot::new(
                context,
                &indexes_trees,
                &rows_tree,
                Some(String::from("id")),
            );
            let pipeline = if let Data::Procedure(Some(filter)) = filter {
                idiot.assemble_pipeline(&table, *filter)?
            } else {
                return Err(anyhow!("Invalid filter condition"));
            };

            println!("PIPELINE: {:#?}", pipeline);

            /*let mut pipeline = QueryPipeline {
                alternatives: vec![Filter::new(
                    &rows_tree,
                    indexes_trees.get("price").unwrap(),
                    false,
                    QueryCondition::Range {
                        begin: None,
                        end: Some(Data::Float(Some(10000.0))),
                        begin_inclusive: false,
                        end_inclusive: false,
                    },
                )?],
                current_alternative: 0,
                next: None,
            };
            println!("COMPARE {:#?}", pipeline);*/
            results.append(&mut pipeline.collect(0)?);
        }
        self.record_file.as_mut().unwrap().sync()?;
        self.save()?;
        Ok(results)
    }
    
    
}
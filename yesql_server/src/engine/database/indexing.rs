use crate::engine::data::{Data, Row, ID};
use crate::engine::database::Database;
use crate::engine::table::Table;
use anyhow::anyhow;
use canopydb::Tree;
use std::collections::BTreeMap;
use crate::engine::transaction::Transaction;

impl Database {
    pub fn check_insert_index_list(key: &[u8], index_list: &[u8]) -> Vec<u8> {
        let mut res = index_list.to_vec();
        if index_list.chunks_exact(8).find(|i| *i == key).is_none() {
            res.extend_from_slice(key);
        }
        res
    }

    pub fn check_remove_index_list(key: &[u8], index_list: &[u8]) -> Vec<u8> {
        let mut res = index_list
            .chunks_exact(8)
            .filter(|&i| i != key)
            .flatten()
            .map(|i| *i)
            .collect::<Vec<_>>();
        res
    }

    pub fn get_index_list(index_list: &[u8]) -> Vec<Vec<u8>> {
        index_list
            .chunks_exact(8)
            .map(|i| i.to_vec())
            .collect::<Vec<_>>()
    }

    pub fn get_columns_indexes<'a>(
        &self,
        trax: &'a Transaction,
        table: &Table,
    ) -> anyhow::Result<BTreeMap<usize, (String, Tree<'a>)>> {
        let mut indexes_trees = BTreeMap::new();
        for index_name in table.indexes.iter() {
            let index_tab = self.get_table(&index_name)?;
            let index_key_meta = index_tab.columns[0].signature.attributes.clone();
            let index_key_index = {
                let (index_target, index_column_id) = index_key_meta
                    .reference
                    .ok_or(anyhow!("Invalid index table {}", index_name))?;
                if index_target != table.name {
                    return Err(anyhow!(
                        "Index table {} does not refer to {}",
                        index_name,
                        table.name
                    ));
                }
                table
                    .columns
                    .iter()
                    .position(|col| col.id == index_column_id)
                    .ok_or(anyhow!(
                        "Cannot find column {} in {}",
                        index_column_id,
                        table.name
                    ))?
            };
            let tree_name = (String::from("index_") + index_name.as_str());
            let index_tree = trax
                .get_tree(tree_name.as_bytes())?
                .ok_or(anyhow!("Index {} not found", index_name))?;
            indexes_trees.insert(index_key_index, (tree_name, index_tree));
        }
        Ok(indexes_trees)
    }

    pub fn get_index_column_index<'a>(&self, trax: &'a Transaction, index_tab: &Table) -> anyhow::Result<usize> {
        let index_key_meta = index_tab.columns[0].signature.attributes.clone();
        let index_key_index = {
            let (index_target, index_column_id) = index_key_meta
                .reference
                .ok_or(anyhow!("Invalid index table {}", index_tab.name))?;
            let table = self.get_table(&index_target)?;
            table
                .columns
                .iter()
                .position(|col| col.id == index_column_id)
                .ok_or(anyhow!(
                        "Cannot find column {} in {}",
                        index_column_id,
                        table.name
                    ))?
        };
        Ok(index_key_index)
    }

    pub fn get_xrefs_indexes<'a>(
        &self,
        trax: &'a Transaction,
        table: &Table,
    ) -> anyhow::Result<Vec<(usize, String, (String, Tree<'a>))>> {
        let mut indexes_trees = Vec::new();
        for other_table in self
            .get_tables()?
            .iter()
            .filter(|t| t.name != table.name && t.index_to.is_none())
        {
            let mut indexes_columns = self.get_columns_indexes(trax, other_table)?;
            for (col_ix, col) in other_table.columns.iter().enumerate() {
                if let Some((ref_table, ref_col_id)) = col.signature.attributes.reference.as_ref() {
                    if ref_table == &table.name {
                        let target_col_ix = table
                            .columns
                            .iter()
                            .position(|col| col.id == *ref_col_id)
                            .ok_or(anyhow!(
                                "Cannot find column #{} in table {}",
                                ref_col_id,
                                table.name
                            ))?;
                        indexes_trees.push((target_col_ix, other_table.name.clone(), indexes_columns.remove(&col_ix).ok_or(anyhow!("Cannot find mandatory index for column '{}' of table '{}' referencing column '{}' of table '{}'", col.signature.name, other_table.name, table.columns[target_col_ix].signature.name, table.name))?));
                    }
                }
            }
        }
        Ok(indexes_trees)
    }

    pub fn get_max_key(&mut self, tx: &Transaction, table: &str) -> anyhow::Result<Option<i64>> {
        let table = self
            .tables
            .iter()
            .find(|t| t.name == table)
            .ok_or(anyhow!("Table {} not found", table))?;

        let result = {
            let table_tree_name = (if table.index_to.is_some() {
                String::from("index_")
            } else {
                String::from("table_")
            }) + &table.name;
            let table_tree = tx
                .get_tree(table_tree_name.as_bytes())?
                .ok_or(anyhow!("Table records not found"))?;
            if table.primary_key.is_some() {
                table_tree
                    .last()?
                    .map(|pair| serde_cbor::from_slice::<Data>(&pair.0.to_vec()))
                    .transpose()?
                    .map(|key| key.as_i64())
                    .flatten()
            } else {
                None
            }
        };
        /*self.record_file.as_mut().unwrap().sync()?;
        self.save()?;*/
        Ok(result)
    }

    pub fn update_indexes(&mut self, tx: &Transaction, table: &str) -> anyhow::Result<()> {
        let table = self
            .tables
            .iter()
            .find(|t| t.name == table)
            .ok_or(anyhow!("Table {} not found", table))?;
        let mut table_tree =
            tx.get_or_create_tree((String::from("table_") + table.name.as_str()).as_bytes())?;
        let mut rows_tree = tx.get_or_create_tree("data".as_bytes())?;
        let mut indexes_trees = Vec::new();
        for index_name in table.indexes.iter() {
            let index_tab = self.get_table(&index_name)?;
            let index_key_meta = index_tab.columns[0].signature.attributes.clone();
            let index_key_index = {
                let (index_target, index_column_id) = index_key_meta
                    .reference
                    .ok_or(anyhow!("Invalid index table {}", index_name))?;
                if index_target != table.name {
                    return Err(anyhow!(
                        "Index table {} does not refer to {}, but instead to {}",
                        index_name,
                        table.name,
                        index_target
                    ));
                }
                table
                    .columns
                    .iter()
                    .position(|col| col.id == index_column_id)
                    .ok_or(anyhow!(
                        "Cannot find column {} in {}",
                        index_column_id,
                        table.name
                    ))?
            };
            let index_tree =
                tx.get_or_create_tree((String::from("index_") + index_name.as_str()).as_bytes())?;
            indexes_trees.push((index_key_index, index_tree));
        }
        for row in table_tree.iter()? {
            let row = row?;
            let row_ids = row.1.as_ref().chunks_exact(8).collect::<Vec<_>>();
            for row_id in row_ids.into_iter() {
                let row_data = serde_cbor::from_slice::<Row>(
                    rows_tree
                        .get(row_id)?
                        .ok_or(anyhow!(
                            "Row ID does not match any records in table {}",
                            table.name
                        ))?
                        .as_ref(),
                )?;
                for (index_key_index, index_tree) in indexes_trees.iter_mut() {
                    let index_key = &serde_cbor::to_vec(&row_data[*index_key_index])?;
                    let index_row_ids = Self::check_insert_index_list(
                        row_id,
                        index_tree
                            .get(&index_key)?
                            .map(|bytes| bytes.to_vec())
                            .unwrap_or(vec![])
                            .as_slice(),
                    );

                    index_tree.insert(index_key, &index_row_ids)?;
                }
            }
        }
        Ok(())
    }

    pub fn dump(&mut self) -> anyhow::Result<()> {
        {
            let tx = self.record_file.as_mut().unwrap().begin_read()?;
            let rows_tree = tx
                .get_tree("data".as_bytes())?
                .ok_or(anyhow!("Table records not found"))?;
            for table in self.tables.iter() {
                println!("TABLE {}:", table.name);
                let table_tree_name = (if table.index_to.is_some() {
                    String::from("index_")
                } else {
                    String::from("table_")
                }) + &table.name;
                let table_tree = tx
                    .get_tree(table_tree_name.as_bytes())?
                    .ok_or(anyhow!("Table records not found"))?;
                for key in table_tree.iter()? {
                    let key = key?;
                    if table.primary_key.is_some() {
                        print!("{:?}", serde_cbor::from_slice::<Data>(key.0.as_ref())?);
                    } else {
                        print!("{}", ID::from_be_bytes(key.0.as_ref().try_into()?));
                    }
                    let row_ids = key.1.as_ref();
                    let row_ids = row_ids
                        .chunks_exact(8)
                        .map(|bytes| ID::from_be_bytes(bytes.try_into().unwrap()).to_string())
                        .reduce(|a, b| a + ", " + b.as_str())
                        .unwrap_or("None".to_string());
                    print!("  ===>  {}", row_ids);
                    println!();
                }
            }
            println!("\nRAW DATA:");
            for row in rows_tree.iter()? {
                let row = row?;
                let row_id = ID::from_be_bytes(row.0.as_ref().try_into()?);
                let row_data = serde_cbor::from_slice::<Row>(row.1.as_ref())?;
                println!("{}: {:?}", row_id, row_data);
            }
        }
        self.record_file.as_mut().unwrap().sync()?;
        self.save()?;
        Ok(())
    }
}

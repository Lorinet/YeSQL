use anyhow::anyhow;
use canopydb::Tree;
use crate::engine::data::{Data, Row};
use crate::engine::database::Database;
use crate::engine::transaction::Transaction;

impl Database {
    pub fn insert(&mut self, tx: &Transaction, table: &str, values: Vec<Row>) -> anyhow::Result<()> {
        let table = self
            .tables
            .iter()
            .find(|t| t.name == table)
            .ok_or(anyhow!("Table {} not found", table))?;
        let columns = table.columns.clone();
        let primary_key_index = table
            .primary_key
            .clone()
            .map(|key_id| table.columns.iter().position(|col| col.id == key_id))
            .flatten();
            let mut table_tree =
                tx.get_or_create_tree((String::from("table_") + table.name.as_str()).as_bytes())?;
            let mut rows_tree = tx.get_or_create_tree("data".as_bytes())?;
            let mut indexes_trees = self.get_columns_indexes(&tx, &table)?;

            for value in values {
                let bson = serde_cbor::to_vec(&value)?;
                for (ix, sig) in (columns.iter().enumerate()) {
                    if sig.signature.attributes.key || sig.signature.attributes.unique {
                        let dupecheck_tree = if sig.signature.attributes.key {
                            &mut table_tree
                        } else {
                            &mut indexes_trees.get_mut(&ix).ok_or(anyhow!(
                                "Index not found for unique column '{}'",
                                sig.signature.name
                            ))?.1
                        };
                        let bson_val = serde_cbor::to_vec(&value[ix])?;
                        if dupecheck_tree.get(&bson_val)?.is_some() {
                            return Err(anyhow!(
                                "Duplicate value {:?} for unique or key column '{}'",
                                &value[ix],
                                sig.signature.name
                            ));
                        }
                    }
                    if let Some((ref_table, ref_col)) = sig.signature.attributes.reference.clone() {
                        // TODO: this only works for the key, but do we want to support other columns?
                        
                        let has = self.retrieve_reference_row(tx, &rows_tree, &ref_table, value[ix].clone())?.is_some();
                        
                        if !has {
                            return Err(anyhow!(
                                "Cannot insert row because reference column '{}' value '{:?}' references non-existing row in table '{}'",
                                sig.signature.name,
                                value[ix],
                                ref_table
                            ));
                        }
                    }
                }
                let row_id = self.create_id();
                let key = match primary_key_index {
                    Some(primary_key) => serde_cbor::to_vec(&value[primary_key])?,
                    None => row_id.to_be_bytes().to_vec(),
                };
                let row_id_bytes = row_id.to_be_bytes();
                let primary_row_ids = Self::check_insert_index_list(
                    &row_id_bytes,
                    table_tree
                        .get(&key)?
                        .map(|bytes| bytes.to_vec())
                        .unwrap_or(vec![])
                        .as_slice(),
                );
                table_tree.insert(&key, &primary_row_ids)?;
                rows_tree.insert(&row_id_bytes, &bson)?;
                for (index_key_index, (index_tree_name, index_tree)) in indexes_trees.iter_mut() {
                    let index_key = &value[*index_key_index];
                    let index_row_ids = Self::check_insert_index_list(
                        &row_id_bytes,
                        index_tree
                            .get(&serde_cbor::to_vec(index_key)?)?
                            .map(|bytes| bytes.to_vec())
                            .unwrap_or(vec![])
                            .as_slice(),
                    );
                    index_tree.insert(&serde_cbor::to_vec(index_key)?, &index_row_ids)?;
                }
            }
        Ok(())
    }

    fn retrieve_reference_row(
        &self,
        tx: &Transaction,
        rows_tree: &Tree,
        table: &str,
        keyval: Data,
    ) -> anyhow::Result<Option<Row>> {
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
        Ok(result)
    }
}
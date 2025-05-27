use crate::engine::data::{Data, Row};
use crate::engine::database::Database;
use anyhow::anyhow;
use canopydb::WriteTransaction;
use crate::engine::transaction::Transaction;

impl Database {
    pub fn yank(
        &mut self,
        tx: &Transaction,
        table: &str,
        keyval: Data,
    ) -> anyhow::Result<()> {
        let table = self
            .tables
            .iter()
            .find(|t| t.name == table)
            .ok_or(anyhow!("Table {} not found", table))?;
        let table_tree_name = (if table.index_to.is_some() {
            String::from("index_")
        } else {
            String::from("table_")
        }) + &table.name;
        let mut table_tree = tx
            .get_tree(table_tree_name.as_bytes())?
            .ok_or(anyhow!("Table records not found"))?;
        let mut rows_tree = tx
            .get_tree("data".as_bytes())?
            .ok_or(anyhow!("Table records not found"))?;

        let mut indexes_trees = self.get_columns_indexes(&tx, &table)?;
        let mut indexes_xrefs_trees = self.get_xrefs_indexes(&tx, &table)?;

        let keyval_bytes = serde_cbor::to_vec(&keyval)?;
        let row_key = table_tree
            .get(&keyval_bytes)?
            .ok_or(anyhow!(
                "Key {:?} not found in table {:?}",
                &keyval,
                &table.name
            ))?
            .to_vec();
        let row = serde_cbor::from_slice::<Row>(rows_tree.get(&row_key)?.unwrap().as_ref())?;
        for (column_index, ref_table, (index_tree_name, index_tree)) in indexes_xrefs_trees.iter_mut() {
            let index_key = serde_cbor::to_vec(&row[*column_index])?;
            if index_tree.get(&index_key)?.is_some() {
                return Err(anyhow!("Cannot delete row #{:?} because value for column '{}' is referenced by a reference column of table '{}'", row, table.columns[*column_index].signature.name, ref_table));
            }
        }

        assert!(table_tree.delete(&keyval_bytes)?);
        assert!(rows_tree.delete(&row_key)?);

        for (index_key_index, (index_tree_name, index_tree)) in indexes_trees.iter_mut() {
            let index_key = &row[*index_key_index];
            let index_row_ids = Self::check_remove_index_list(
                &row_key,
                index_tree
                    .get(&serde_cbor::to_vec(index_key)?)?
                    .map(|bytes| bytes.to_vec())
                    .unwrap_or(vec![])
                    .as_slice(),
            );
            if index_row_ids.is_empty() {
                index_tree.delete(&serde_cbor::to_vec(index_key)?)?;
            } else {
                index_tree.insert(&serde_cbor::to_vec(index_key)?, &index_row_ids)?;
            }
        }
        Ok(())
    }
}

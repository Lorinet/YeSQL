use crate::engine;
use crate::engine::data::{bytes_to_row, Data, Procedure, ID};
use crate::engine::data::{Row, Variable};
use crate::engine::database;
use crate::engine::query::anyhow;
use crate::engine::query::range::CustomRange;
use canopydb::{RangeKeysIter, Tree};
use std::fmt::{Debug, Formatter};
use std::ops::Bound;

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
                let row_bytes = rows_tree.get(&row_id)?.unwrap();
                let row = bytes_to_row(row_bytes)?;
                rows.push(row);
            }
            Ok(Some(rows))
        } else {
            Ok(None)
        }
    }
}

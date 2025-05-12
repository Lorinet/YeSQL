pub mod data;
pub mod query;

pub fn update_tables_file(database: &Database) -> anyhow::Result<()> {
    let table_names: Vec<String> = database
        .get_tables()?
        .into_iter()
        .map(|table| table.name.clone())
        .collect();

    fs::write("../yesql_client/suggestions/tables.ycs", table_names.join("\n"))?;
    Ok(())
}

use crate::database::data::{Attributes, Data, Row, Variable, ID};
use crate::database::query::{DataIndex, Filter, QueryCondition, QueryPipeline};
use crate::script::executor::ProgramContext;
use anyhow::anyhow;
use canopydb::{ReadTransaction, Transaction, Tree, WriteTransaction};
use fancy_regex::Regex;
use lazy_static::lazy_static;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

lazy_static! {
    pub static ref DATA_FOLDER: PathBuf = PathBuf::from("data");
    pub static ref LOADED_DATABASES: Arc<Mutex<BTreeMap<String, Database>>> =
        Arc::new(Mutex::new(BTreeMap::new()));
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Database {
    id_handout: ID,
    #[serde(skip)]
    record_file: Option<canopydb::Database>,
    pub name: String,
    pub tables: Vec<Table>,
}

impl Database {
    pub fn new(path: &Path) -> anyhow::Result<Database> {
        let obj_path = path.join("dbo");
        if path.exists() {
            return Err(anyhow!("Database already exists"));
        }
        fs::create_dir_all(&obj_path)?;
        let db = Database {
            id_handout: 0,
            record_file: Some(canopydb::Database::new(&obj_path)?),
            name: path
                .file_name()
                .ok_or(anyhow!("Invalid database path"))?
                .to_str()
                .unwrap()
                .to_string(),
            tables: Vec::new(),
        };
        let tx = db.record_file.as_ref().unwrap().begin_write()?;
        {
            let tree = tx.get_or_create_tree("data".as_bytes())?;
        }
        tx.commit()?;
        db.record_file.as_ref().unwrap().sync()?;
        db.save()?;
        Ok(db)
    }

    pub fn load(path: &Path) -> anyhow::Result<Database> {
        let mut db = serde_cbor::from_slice::<Database>(&fs::read(
            &path
                .join(&path.file_name().ok_or(anyhow!("Database not found"))?)
                .with_added_extension("ysd"),
        )?)?;
        let obj_path = path.join("dbo");
        fs::create_dir_all(&obj_path)?;
        db.record_file = Some(canopydb::Database::new(&obj_path)?);
        Ok(db)
    }

    pub fn unload(self) -> anyhow::Result<()> {
        self.record_file.unwrap().sync()?;
        Ok(())
    }

    pub fn reload(&mut self) -> anyhow::Result<()> {
        let file = DATA_FOLDER
            .join(self.name.clone())
            .join(self.name.to_string() + ".ysd");
        let buffer = fs::read(&file)?;
        *self = serde_cbor::from_slice(&buffer)?;
        Ok(())
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let file = DATA_FOLDER
            .join(self.name.clone())
            .join(self.name.to_string() + ".ysd");
        fs::write(&file, serde_cbor::to_vec(&self)?)?;
        Ok(())
    }

    pub fn get_tables(&self) -> anyhow::Result<Vec<&Table>> {
        Ok(self.tables.iter().collect())
    }

    pub fn get_table(&self, name: &str) -> anyhow::Result<&Table> {
        //self.reload()?;
        if let Some(table) = self.tables.iter().find(|t| t.name == name) {
            Ok(table)
        } else {
            Err(anyhow!("Table {} not found", name))
        }
    }

    pub fn create_table(&mut self, table: Table) -> anyhow::Result<()> {
        if self.tables.iter().find(|t| t.name == table.name).is_some() {
            return Err(anyhow!("Table {} already exists", table.name));
        }
        self.tables.push(table.clone());
        let tx = self.record_file.as_ref().unwrap().begin_write()?;
        {
            let tree =
                tx.get_or_create_tree((String::from("table_") + table.name.as_str()).as_bytes())?;
        }
        tx.commit()?;
        self.record_file.as_ref().unwrap().sync()?;
        self.save()?;
        update_tables_file(self)?;
        Ok(())
    }

    pub fn delete_table(&mut self, name: &str, check_empty: bool) -> anyhow::Result<()> {
        let table = self
            .tables
            .iter()
            .find(|t| t.name == name)
            .ok_or(anyhow!("Table {} not found", name))?
            .clone();
        let tx = self.record_file.as_ref().unwrap().begin_write()?;
        {
            let table_tree_name = (if table.index_to.is_some() {
                String::from("index_")
            } else {
                String::from("table_")
            }) + &table.name;
            let table_tree = tx.get_or_create_tree(table_tree_name.as_bytes())?;
            if check_empty && !table_tree.is_empty() {
                return Err(anyhow!("Table '{}' still has records in it!", table.name));
            }
            if let Some(parent) = table.index_to.as_ref() {
                let mut parent = self.get_table(parent)?.clone();
                parent.indexes.retain(|ix| ix != name);
                self.modify_table(parent)?;
            }
            for index in table.indexes.iter() {
                self.delete_table(index, false)?;
            }
            self.tables.retain(|t| t.name != name);
            tx.delete_tree((String::from("table_") + table.name.as_str()).as_bytes())?;
        }
        tx.commit()?;
        self.record_file.as_ref().unwrap().sync()?;
        self.save()?;
        update_tables_file(self)?;
        Ok(())
    }

    pub fn modify_table(&mut self, table: Table) -> anyhow::Result<()> {
        let table_mut = self
            .tables
            .iter_mut()
            .find(|t| t.name == table.name)
            .ok_or(anyhow!("Table {} not found", table.name))?;
        *table_mut = table;
        self.record_file.as_ref().unwrap().sync()?;
        self.save()?;
        Ok(())
    }

    fn check_insert_index_list(key: &[u8], index_list: &[u8]) -> Vec<u8> {
        let mut res = index_list.to_vec();
        if index_list.chunks_exact(8).find(|i| *i == key).is_none() {
            res.extend_from_slice(key);
        }
        res
    }

    fn check_remove_index_list(key: &[u8], index_list: &[u8]) -> Vec<u8> {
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

    fn get_columns_indexes<'a>(
        &self,
        trax: &'a Transaction,
        table: &Table,
    ) -> anyhow::Result<BTreeMap<usize, Tree<'a>>> {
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
            let index_tree = trax
                .get_tree((String::from("index_") + index_name.as_str()).as_bytes())?
                .ok_or(anyhow!("Index {} not found", index_name))?;
            indexes_trees.insert(index_key_index, index_tree);
        }
        Ok(indexes_trees)
    }

    fn get_xrefs_indexes<'a>(
        &self,
        trax: &'a WriteTransaction,
        table: &Table,
    ) -> anyhow::Result<Vec<(usize, String, Tree<'a>)>> {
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

    pub fn insert(&mut self, table: &str, values: Vec<Row>) -> anyhow::Result<()> {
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
        let tx = self.record_file.as_mut().unwrap().begin_write()?;
        {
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
                            indexes_trees.get_mut(&ix).ok_or(anyhow!(
                                "Index not found for unique column '{}'",
                                sig.signature.name
                            ))?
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
                        let has = self.retrieve(&ref_table, value[ix].clone())?.is_some();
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
                for (index_key_index, index_tree) in indexes_trees.iter_mut() {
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
        }
        tx.commit()?;
        self.record_file.as_mut().unwrap().sync()?;
        self.save()?;
        Ok(())
    }

    pub fn select(&mut self, table: &str) -> anyhow::Result<Vec<Row>> {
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

    pub fn filter(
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
                            index: true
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
                    let index = table.primary_key.is_some() && table.primary_key.clone().unwrap() == col.id;
                    indexes_trees.insert(name.clone(), DataIndex {
                        tree,
                        column_index,
                        index,
                    });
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
                idiot.assemble_pipeline(*filter)?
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

    pub fn get_max_key(&mut self, table: &str) -> anyhow::Result<Option<i64>> {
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
            table_tree
                .last()?
                .map(|pair| serde_cbor::from_slice::<Data>(&pair.0.to_vec()))
                .transpose()?
                .map(|key| key.as_i64())
                .flatten()
        };
        self.record_file.as_mut().unwrap().sync()?;
        self.save()?;
        Ok(result)
    }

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

    pub fn yank(&mut self, table: &str, keyval: Data) -> anyhow::Result<()> {
        let table = self
            .tables
            .iter()
            .find(|t| t.name == table)
            .ok_or(anyhow!("Table {} not found", table))?;
        let tx = self.record_file.as_mut().unwrap().begin_write()?;
        {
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
            for (column_index, ref_table, index_tree) in indexes_xrefs_trees.iter_mut() {
                let index_key = serde_cbor::to_vec(&row[*column_index])?;
                if index_tree.get(&index_key)?.is_some() {
                    return Err(anyhow!("Cannot delete row #{:?} because value for column '{}' is referenced by a reference column of table '{}'", row, table.columns[*column_index].signature.name, ref_table));
                }
            }

            assert!(table_tree.delete(&keyval_bytes)?);
            assert!(rows_tree.delete(&row_key)?);

            for (index_key_index, index_tree) in indexes_trees.iter_mut() {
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
        }
        tx.commit()?;
        self.record_file.as_mut().unwrap().sync()?;
        self.save()?;
        Ok(())
    }

    pub fn update_indexes(&mut self, table: &str) -> anyhow::Result<()> {
        let table = self
            .tables
            .iter()
            .find(|t| t.name == table)
            .ok_or(anyhow!("Table {} not found", table))?;
        let tx = self.record_file.as_mut().unwrap().begin_write()?;
        {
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
                let index_tree = tx.get_or_create_tree(
                    (String::from("index_") + index_name.as_str()).as_bytes(),
                )?;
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
        }
        tx.commit()?;
        self.record_file.as_mut().unwrap().sync()?;
        self.save()?;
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

    pub fn create_id(&mut self) -> ID {
        self.id_handout += 1;
        self.id_handout
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Table {
    pub name: String,
    pub index_to: Option<String>,
    pub primary_key: Option<ID>,
    pub columns: Vec<Column>,
    pub indexes: Vec<String>,
}

impl Table {}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Column {
    pub id: ID,
    pub signature: Variable,
}

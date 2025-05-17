use anyhow::anyhow;
use crate::engine::database::Database;
use crate::engine::table::Table;

impl Database {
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
}
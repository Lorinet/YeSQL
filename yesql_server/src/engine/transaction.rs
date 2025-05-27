use crate::engine;
use crate::engine::table::Table;
use anyhow::anyhow;
use canopydb::{ReadTransaction, Tree, WriteTransaction};

#[derive(Debug)]
pub struct Transaction {
    pub database: String,
    pub transaction: TransactionType,
}

#[derive(Debug)]
pub enum TransactionType {
    Read(ReadTransaction),
    Write(WriteTransaction),
}

impl Transaction {
    pub fn commit(self) -> anyhow::Result<()> {
        match self.transaction {
            TransactionType::Read(_) => Ok(()),
            TransactionType::Write(trees_transaction) => {
                trees_transaction.commit()?;
                println!("transaction committed");
                let mut db_lock = engine::LOADED_DATABASES.lock().expect("Nutex error");
                db_lock
                    .get_mut(self.database.as_str())
                    .expect("Computer got alzheimer")
                    .sync()?;
                println!("database synced");
                Ok(())
            }
        }
    }

    pub fn revert(self) -> anyhow::Result<()> {
        match self.transaction {
            TransactionType::Read(_) => Ok(()),
            TransactionType::Write(trees_transaction) => {
                println!("Rollbacking");
                trees_transaction.rollback()?;
                println!("transaction rollbacked");
                let mut db_lock = engine::LOADED_DATABASES.lock().expect("Nutex error");
                let db = db_lock
                    .get_mut(self.database.as_str())
                    .expect("Computer got alzheimer");
                println!("Syncing");
                db.sync()?;
                println!("database synced");
                Ok(())
            }
        }
    }

    pub fn as_transaction(&self) -> &canopydb::Transaction {
        match &self.transaction {
            TransactionType::Read(trex) => &*trex,
            TransactionType::Write(trees_transaction) => &*trees_transaction,
        }
    }

    pub fn as_write_transaction(&self) -> anyhow::Result<&WriteTransaction> {
        match &self.transaction {
            TransactionType::Read(_) => Err(anyhow!("Immutable transaction")),
            TransactionType::Write(trees_transaction) => Ok(trees_transaction),
        }
    }

    pub fn get_tree(&self, id: &[u8]) -> anyhow::Result<Option<Tree>> {
        Ok(self.as_transaction().get_tree(id)?)
    }

    pub fn get_or_create_tree(&self, id: &[u8]) -> anyhow::Result<Tree> {
        Ok(self.as_write_transaction()?.get_or_create_tree(id)?)
    }

    pub fn delete_tree(&self, id: &[u8]) -> anyhow::Result<bool> {
        Ok(self.as_write_transaction()?.delete_tree(id)?)
    }
}

use canopydb::{ReadTransaction, WriteTransaction};

#[derive(Debug)]
pub enum Transaction {
    Read(ReadTransaction),
    Write(WriteTransaction),
}

impl Transaction {
    pub fn commit(self) -> anyhow::Result<()> {
        match self {
            Self::Read(_) => Ok(()),
            Self::Write(tranx) => {
                tranx.commit()?;
                Ok(())
            }
        }
    }
    
    pub fn revert(self) -> anyhow::Result<()> {
        match self {
            Self::Read(_) => Ok(()),
            Self::Write(tranx) => {
                tranx.rollback()?;
                Ok(())
            }
        }
    }
}
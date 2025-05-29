use crate::engine::data::{Data, Row};
use crate::engine::query::error::QueryError;
use crate::engine::query::state::ReductionState;

#[derive(Debug, Clone, Copy)]
pub enum ReductionOperator {
    Count,
    Sum,
    Average,
    Minimum,
    Maximum,
}

impl ReductionOperator {
    pub fn default_accumulator(&self) -> Data {
        match self {
            Self::Average => Data::List(Some(Box::new(vec![Data::Float(Some(0.0)), Data::Integer(Some(0))]))),
            Self::Count => Data::Integer(Some(0)),
            _ => Data::Float(Some(0.0)),
        }
    }
    pub fn name(&self) -> String {
        match self {
            Self::Count => "count".to_string(),
            Self::Sum => "sum".to_string(),
            Self::Average => "average".to_string(),
            Self::Minimum => "minimum".to_string(),
            Self::Maximum => "maximum".to_string(),
        }
    }
    pub fn operate(
        &self,
        data: Data,
        accumulator: &mut Data,
    ) -> anyhow::Result<()> {
        match &self {
            Self::Count => {
                *accumulator = (accumulator.clone() + Data::Integer(Some(1)))
                    .ok_or(QueryError::InvalidReductionState)?
            }
            Self::Sum => {
                *accumulator =
                    (accumulator.clone() + data).ok_or(QueryError::InvalidReductionState)?
            }
            Self::Maximum => {
                if *accumulator < data {
                    *accumulator = data
                }
            }
            Self::Minimum => {
                if *accumulator > data {
                    *accumulator = data
                }
            }
            Self::Average => {
                if let Data::List(Some(avgstate)) = accumulator {
                    if avgstate.len() != 2 {
                        return Err(QueryError::InvalidReductionState.into());
                    }
                    avgstate[1] = (avgstate[1].clone() + Data::Integer(Some(1)))
                        .ok_or(QueryError::InvalidReductionState)?;
                    let avg_flt = avgstate[0]
                        .as_f64()
                        .ok_or(QueryError::InvalidReductionState)?;
                    let data_flt = data.as_f64().ok_or(QueryError::InvalidData)?;
                    let count_flt = avgstate[1]
                        .as_f64()
                        .ok_or(QueryError::InvalidReductionState)?;

                    avgstate[0] = Data::Float(Some(avg_flt + (data_flt - avg_flt) / count_flt));
                } else {
                    return Err(QueryError::InvalidReductionState.into());
                }
            }
        }
        Ok(())
    }
    
    pub fn get_result(&self, accumulator: &Data) -> anyhow::Result<Data> {
        match self {
            Self::Average => {
                if let Data::List(Some(avgstate)) = accumulator {
                    Ok(avgstate[0].clone())
                } else {
                    Err(QueryError::InvalidReductionState.into())
                }
            }
            _ => Ok(accumulator.clone()),
        }
    }
}

impl TryFrom<&str> for ReductionOperator {
    type Error = anyhow::Error;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "count" => Ok(Self::Count),
            "sum" => Ok(Self::Sum),
            "average" => Ok(Self::Average),
            "minimum" => Ok(Self::Minimum),
            "maximum" => Ok(Self::Maximum),
            _ => Err(anyhow::anyhow!("Invalid reduction operator: {}", value)),
        }
    }
}

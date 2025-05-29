use crate::engine::data::{Data, Procedure};
use crate::engine::query::pipeline::QueryPipeline;
use crate::engine::query::reduction::ReductionOperator;
use crate::script::dismangler;
use crate::script::dismangler::{Operator, Term};
use anyhow::anyhow;
use std::collections::HashMap;

pub struct SortBuilder {
    next: QueryPipeline,
}

impl SortBuilder {
    fn direction(what: &str) -> anyhow::Result<bool> {
        match what {
            "ascending" => Ok(true),
            "descending" => Ok(false),
            _ => Err(anyhow!("Invalid sort direction: {:?}", what)),
        }
    }
    
    fn extract_sort(term: &Term) -> anyhow::Result<(String, bool)> {
        match dismangler::unbracket_term(term) {
            Term::DoubleOperatorExpression {
                left:
                Some(box Term::Identifier {
                    name: field_name, ..
                }),
                operator: Operator::Stream,
                right:
                box Term::Identifier {
                    name: reduction_name,
                    ..
                },
                ..
            } =>
                Ok((field_name, Self::direction(reduction_name.as_str())?)),
            Term::DoubleOperatorExpression {
                left:
                Some(box Term::Identifier {
                    name: reduction_name,
                    ..
                }),
                operator: Operator::Apply,
                right:
                box Term::Identifier {
                    name: field_name, ..
                },
                ..
            } => Ok((field_name, Self::direction(reduction_name.as_str())?)),
            _ => return Err(anyhow!("Invalid reduction column: {:?}", term)),
        }
    }

    fn extract_sorts(
        term: &Term,
        sorts: &mut Vec<(String, bool)>,
    ) -> anyhow::Result<()> {
        match &dismangler::unbracket_term(term) {
            Term::DoubleOperatorExpression {
                left: Some(left),
                operator: Operator::Yield,
                right,
                ..
            } => {
                sorts.push(Self::extract_sort(left.as_ref())?);
                Self::extract_sorts(right.as_ref(), sorts)
            },
            other => {
                sorts.push(Self::extract_sort(other)?);
                Ok(())
            }
        }
    }
    
    pub fn new(next: QueryPipeline) -> Self {
        Self { next }
    }

    pub fn assemble_pipeline(self, proc: Procedure) -> anyhow::Result<QueryPipeline> {
        if let Procedure::Code { signature, term } = proc {
            let mut sorts = Vec::new();
            Self::extract_sorts(&term, &mut sorts)?;
            println!("SORTS: {:#?}", sorts);
            Ok(QueryPipeline::new_sort(self.next, sorts)?)
        } else {
            Err(anyhow!("Invalid procedure for reduction"))
        }
    }
}

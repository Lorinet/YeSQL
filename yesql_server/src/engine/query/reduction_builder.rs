use crate::engine::data::{Data, Procedure};
use crate::engine::query::pipeline::QueryPipeline;
use crate::engine::query::reduction::ReductionOperator;
use crate::script::dismangler;
use crate::script::dismangler::{Operator, Term};
use anyhow::anyhow;
use std::collections::HashMap;

pub struct ReductionBuilder {
    next: QueryPipeline,
}

impl ReductionBuilder {
    fn extract_reduction(term: &Term) -> anyhow::Result<(String, ReductionOperator)> {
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
                Ok((field_name, ReductionOperator::try_from(reduction_name.as_str())?)),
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
            } => Ok((field_name, ReductionOperator::try_from(reduction_name.as_str())?)),
            _ => return Err(anyhow!("Invalid reduction column: {:?}", term)),
        }
    }

    fn extract_reductions(
        term: &Term,
        reductions: &mut HashMap<String, Vec<ReductionOperator>>,
    ) -> anyhow::Result<()> {
        match &dismangler::unbracket_term(term) {
            Term::DoubleOperatorExpression {
                left: Some(left),
                operator: Operator::Yield,
                right,
                ..
            } => {
                let a = Self::extract_reduction(left.as_ref())?;
                reductions.entry(a.0).or_insert(Vec::new()).push(a.1);
                Self::extract_reductions(right.as_ref(), reductions)
            },
            other => {
                let a = Self::extract_reduction(other)?;
                reductions.entry(a.0).or_insert(Vec::new()).push(a.1);
                Ok(())
            }
        }
    }

    fn get_groups_and_reductions(
        proc: Procedure,
    ) -> anyhow::Result<(Vec<String>, HashMap<String, Vec<ReductionOperator>>)> {
        if let Procedure::Code { signature, term } = proc {
            let mut group_fields = Vec::new();
            let mut reductions = HashMap::new();
            for sig in signature {
                group_fields.push(
                    sig.data
                       .as_string()
                       .ok_or(anyhow!("Grouping column name expected in parameter list"))?,
                );
            }
            Self::extract_reductions(&term, &mut reductions)?;
            Ok((group_fields, reductions))
        } else {
            Err(anyhow!("Invalid procedure for reduction"))
        }
    }
    
    pub fn new(next: QueryPipeline) -> Self {
        Self { next }
    }

    pub fn assemble_pipeline(self, proc: Procedure) -> anyhow::Result<QueryPipeline> {
        let (group_fields, reductions) = Self::get_groups_and_reductions(proc)?;
        Ok(QueryPipeline::new_reduce(self.next, reductions, group_fields)?)
    }
}

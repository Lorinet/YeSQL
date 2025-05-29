use crate::engine::data::{Attributes, Data, Procedure, Variable};
use crate::engine::query::{Filter};
use crate::engine::table::Table;
use crate::script::dismangler::{unbracket_term, Operator, Term};
use crate::script::executor::{ProgramContext, ProgramType};
use anyhow::anyhow;
use canopydb::Tree;
use super::data_index::DataIndex;
use fancy_regex::Regex;
use super::filter::{QueryCondition};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use crate::engine::query::pipeline::{QueryPipeline, QueryStage};

pub struct SelectBuilder<'a> {
    trees_column_indices: &'a BTreeMap<String, (String, usize)>,
    primary_key: Option<String>,
    table: &'a Table,
    context: Arc<Mutex<ProgramContext>>,
}

impl<'a> SelectBuilder<'a> {
    pub fn new(
        context: Arc<Mutex<ProgramContext>>,
        table: &'a Table,
        trees_column_indices: &'a BTreeMap<String, (String, usize)>,
        primary_key: Option<String>,
    ) -> Self {
        Self {
            trees_column_indices,
            primary_key,
            table,
            context,
        }
    }

    fn comparation_filter(
        &self,
        operator: Operator,
        left: &Term,
        right: &Term,
    ) -> anyhow::Result<ConditionTree> {
        let (operator, key_name, operand) = match (left, right) {
            (Term::Identifier { name, .. }, Term::Value { value, .. }) => {
                (operator, name.clone(), value)
            }
            (Term::Value { value, .. }, Term::Identifier { name, .. }) => {
                (operator.mirror(), name.clone(), value)
            }
            (Term::Identifier { name: mine, .. }, Term::Identifier { name: theirs, .. }) => (
                operator,
                mine.clone(),
                &Data::Signature(Some(Box::new(Variable {
                    name: theirs.clone(),
                    data: Data::Opaque(None),
                    attributes: Attributes::default(),
                }))),
            ),
            _ => match operator {
                Operator::Stream => match (unbracket_term(left), unbracket_term(right)) {
                    (
                        Term::Identifier { name, .. },
                        Term::DoubleOperatorExpression {
                            left:
                                Some(box Term::Identifier {
                                    name: special_filter,
                                    ..
                                }),
                            right: box Term::Value { value, .. },
                            operator: Operator::Apply,
                            ..
                        },
                    ) => match special_filter.as_str() {
                        "match" => {
                            return Ok(ConditionTree::Filter {
                                key_name: name.clone(),
                                condition: QueryCondition::Regex {
                                    regex: Regex::new(
                                        &value
                                            .as_string()
                                            .ok_or(anyhow!("Invalid parameter to match"))?,
                                    )?,
                                },
                                negative: false,
                            })
                        }
                        _ => return Err(anyhow!("Invalid optimized filter {}", special_filter)),
                    },
                    _ => return Err(anyhow!("Invalid query condition {:?} {:?}", operator, left)),
                },
                Operator::Between => match (unbracket_term(left), unbracket_term(right)) {
                    (
                        Term::Identifier { name, .. },
                        Term::DoubleOperatorExpression {
                            left: Some(box Term::Value { value: start, .. }),
                            right: box Term::Value { value: end, .. },
                            operator: Operator::Yield,
                            ..
                        },
                    ) => (
                        operator.clone(),
                        name.clone(),
                        &Data::List(Some(Box::new(vec![start, end]))),
                    ),
                    _ => return Err(anyhow!("Invalid range for between operator {:?}", right)),
                },
                _ => return Err(anyhow!("Invalid query condition {:?} {:?}", operator, left)),
            },
        };
        let (cond, negative) = match (operator, operand) {
            (Operator::Between, Data::List(Some(list))) => {
                if list.len() != 2 {
                    return Err(anyhow!(
                        "Between operator takes a list of 2, got '{:?}'",
                        list
                    ));
                }
                (
                    QueryCondition::Range {
                        begin: Some(list[0].clone()),
                        end: Some(list[1].clone()),
                        begin_inclusive: true,
                        end_inclusive: true,
                    },
                    false,
                )
            }
            (Operator::Less, operand) => (
                QueryCondition::Range {
                    begin: None,
                    end: Some(operand.clone()),
                    begin_inclusive: false,
                    end_inclusive: false,
                },
                false,
            ),
            (Operator::Greater, operand) => (
                QueryCondition::Range {
                    begin: Some(operand.clone()),
                    end: None,
                    begin_inclusive: false,
                    end_inclusive: false,
                },
                false,
            ),
            (Operator::LessEqual, operand) => (
                QueryCondition::Range {
                    begin: None,
                    end: Some(operand.clone()),
                    begin_inclusive: false,
                    end_inclusive: true,
                },
                false,
            ),
            (Operator::GreaterEqual, operand) => (
                QueryCondition::Range {
                    begin: Some(operand.clone()),
                    end: None,
                    begin_inclusive: true,
                    end_inclusive: false,
                },
                false,
            ),
            (Operator::Equals, operand) => (
                QueryCondition::Range {
                    begin: Some(operand.clone()),
                    end: Some(operand.clone()),
                    begin_inclusive: true,
                    end_inclusive: true,
                },
                false,
            ),
            (Operator::NotEquals, operand) => (
                QueryCondition::Range {
                    begin: Some(operand.clone()),
                    end: Some(operand.clone()),
                    begin_inclusive: true,
                    end_inclusive: true,
                },
                true,
            ),
            _ => {
                return Err(anyhow!(
                    "Invalid query condition {:?} {:?}",
                    operator,
                    operand
                ))
            }
        };

        Ok(ConditionTree::Filter {
            key_name,
            condition: cond,
            negative,
        })
    }

    fn delegate_filter(&self, term: &Term) -> anyhow::Result<ConditionTree> {
        let context = self.context.clone();
        {
            context
                .lock()
                .unwrap()
                .set_command(ProgramType::Script(term.clone()));
        }
        Ok(ConditionTree::Filter {
            key_name: self
                .primary_key
                .clone()
                .expect("I told you to use primary keys"),
            condition: QueryCondition::Delegate { context },
            negative: false,
        })
    }

    fn transmogrify(&self, term: &Term) -> anyhow::Result<ConditionTree> {
        Ok(match term {
            Term::Bracket { term, .. } => self.transmogrify(term)?,
            Term::DoubleOperatorExpression {
                left,
                right,
                operator,
                ..
            } => {
                let left = left.clone().unwrap();
                match operator {
                    Operator::And => ConditionTree::And(
                        Box::new(self.transmogrify(left.as_ref())?),
                        Box::new(self.transmogrify(right.as_ref())?),
                    ),
                    Operator::Or => ConditionTree::Or(
                        Box::new(self.transmogrify(left.as_ref())?),
                        Box::new(self.transmogrify(right.as_ref())?),
                    ),
                    other => {
                        self.comparation_filter(other.clone(), left.as_ref(), right.as_ref())?
                    }
                }
            }
            Term::SingleOperatorExpression {
                term: new_term,
                operator,
                ..
            } => match operator {
                Operator::Not => {
                    ConditionTree::Not(Box::new(self.transmogrify(new_term.as_ref())?))
                }
                other => self.delegate_filter(term)?,
            },
            other => self.delegate_filter(other)?,
        })
    }

    fn extract_filters(&self, tree: &ConditionTree) -> anyhow::Result<Vec<Filter>> {
        match tree {
            ConditionTree::Or(a, b) => {
                let a_filters = self.extract_filters(a)?;
                let b_filters = self.extract_filters(b)?;
                Ok(a_filters.into_iter().chain(b_filters).collect())
            }
            ConditionTree::Filter {
                key_name,
                condition,
                negative,
            } => {
                let (tree, index) = &self.trees_column_indices.get(key_name).ok_or(anyhow!(
                    "Invalid key name: {} {:?}",
                    key_name,
                    self.trees_column_indices
                ))?;
                Ok(vec![Filter {
                    filter_uid: 0,
                    table_name: self.table.name.clone(),
                    index_column_name: tree.clone(),
                    column_index: *index,
                    negative: *negative,
                    condition: condition.clone(),
                }])
            }
            _ => Err(anyhow!("Or subtree cannot contain ands")),
        }
    }

    fn tree_to_pipeline(
        &self,
        tree: &ConditionTree,
        stage: Option<QueryPipeline>,
    ) -> anyhow::Result<QueryPipeline> {
        match tree {
            ConditionTree::And(a, b) => {
                let mut stage_1 = self.tree_to_pipeline(a.as_ref(), None)?;
                let stage_2 = self.tree_to_pipeline(b.as_ref(), None)?;
                stage_1.chain(stage_2);
                Ok(stage_1)
            }
            other => {
                let mut filters = self.extract_filters(other)?;
                let mut stage = stage.unwrap_or(QueryPipeline::new_filter(vec![], None, None)?);
                if let QueryStage::Filter { alternatives, .. } = &mut stage.stage {
                    alternatives.append(&mut filters);
                } else {
                    panic!("Invalid stage");
                }
                Ok(stage)
            }
        }
    }

    pub fn assemble_pipeline(&self, query: Procedure) -> anyhow::Result<QueryPipeline> {
        if let Procedure::Code { signature, term } = query {
            let tree = self.transmogrify(&term)?.rejumble()?;
            let mut pipeline = self.tree_to_pipeline(&tree, None)?;
            if signature.len() > 0 {
                let mut select = Vec::new();
                for sig in signature {
                    select.push(self.trees_column_indices[sig.name.as_str()].1)
                }
                pipeline.active_fields = Some(select);
            }
            let mut signature = self.table.columns.clone().into_iter().map(|col| col.signature).collect::<Vec<_>>();
            for sig in signature.iter_mut() {
                sig.name = self.table.name.clone() + "." + &sig.name;
            }
            pipeline.signature = Some(signature);
            Ok(pipeline)
        } else {
            Err(anyhow!("Invalid query type"))
        }
    }
    pub fn projection(&self, fields: Option<Vec<String>>) -> anyhow::Result<QueryPipeline> {
        let (index_column_name, column_index) = if let Some(primary_key) = &self.primary_key {
            self.trees_column_indices
                .get(primary_key)
                .ok_or(anyhow!(
                    "Could not find column {} in {:?}",
                    primary_key,
                    self.trees_column_indices
                ))?
                .clone()
        } else {
            // TODO: check this suspicious thing
            (
                self.table
                    .columns
                    .iter()
                    .next()
                    .unwrap()
                    .signature
                    .name
                    .clone(),
                0,
            )
        };
        let filter = Filter {
            filter_uid: 0,
            table_name: self.table.name.clone(),
            index_column_name,
            column_index,
            negative: false,
            condition: QueryCondition::Range {
                begin: None,
                end: None,
                begin_inclusive: true,
                end_inclusive: true,
            },
        };
        let mut signature = self.table.columns.clone().into_iter().map(|col| col.signature).collect::<Vec<_>>();
        for sig in signature.iter_mut() {
            sig.name = self.table.name.clone() + "." + &sig.name;
        }
        let active_fields = fields.map(|fields| {
            fields
                .iter()
                .map(|name| {
                    self.table
                        .columns
                        .iter()
                        .position(|c| c.signature.name == *name)
                        .clone()
                })
                .filter(|x| x.is_some())
                .map(|x| x.unwrap())
                .collect::<Vec<_>>()
        });
        let pipeline = QueryPipeline::new_filter(vec![filter], Some(signature), active_fields)?;
        Ok(pipeline)
    }
}

#[derive(Debug, Clone)]
pub enum ConditionTree {
    And(Box<ConditionTree>, Box<ConditionTree>),
    Or(Box<ConditionTree>, Box<ConditionTree>),
    Not(Box<ConditionTree>),
    Filter {
        key_name: String,
        condition: QueryCondition,
        negative: bool,
    },
}

impl<'a> ConditionTree {
    fn pushdown_negatives(self) -> ConditionTree {
        match self {
            Self::And(a, b) => Self::And(
                Box::new(a.pushdown_negatives()),
                Box::new(b.pushdown_negatives()),
            ),
            Self::Or(a, b) => Self::Or(
                Box::new(a.pushdown_negatives()),
                Box::new(b.pushdown_negatives()),
            ),
            Self::Not(a) => match *a {
                Self::And(a, b) => Self::Or(
                    Box::new(Self::Not(Box::new(*a)).pushdown_negatives()),
                    Box::new(Self::Not(Box::new(*b)).pushdown_negatives()),
                ),
                Self::Or(a, b) => Self::And(
                    Box::new(Self::Not(Box::new(*a)).pushdown_negatives()),
                    Box::new(Self::Not(Box::new(*b)).pushdown_negatives()),
                ),
                Self::Not(a) => a.pushdown_negatives(),
                Self::Filter {
                    key_name,
                    condition,
                    negative,
                } => Self::Filter {
                    key_name,
                    condition,
                    negative: !negative,
                },
            },
            filter => filter,
        }
    }

    fn get_and_subtrees(&self) -> Vec<ConditionTree> {
        match self {
            ConditionTree::And(left, right) => {
                let mut clauses = left.get_and_subtrees();
                clauses.extend(right.get_and_subtrees());
                clauses
            }
            other => vec![other.clone()],
        }
    }

    fn get_filters(&self) -> anyhow::Result<Vec<ConditionTree>> {
        match self {
            ConditionTree::Filter {
                key_name,
                condition,
                negative,
            } => Ok(vec![self.clone()]),

            ConditionTree::Or(left, right) => {
                let mut filters = left.get_filters()?;
                filters.extend(right.get_filters()?);
                Ok(filters)
            }

            _ => Err(anyhow!("Cannot have ands here")),
        }
    }

    fn assemble_or_tree(filters: Vec<ConditionTree>) -> anyhow::Result<ConditionTree> {
        if filters.is_empty() {
            return Err(anyhow!("Not enough filters"));
        }

        let mut tree = filters[0].clone();
        for filter in filters.into_iter().skip(1) {
            tree = ConditionTree::Or(Box::new(tree), Box::new(filter));
        }
        Ok(tree)
    }

    fn flatten_or(a: ConditionTree, b: ConditionTree) -> anyhow::Result<ConditionTree> {
        let mut filters = a.get_filters()?;
        filters.extend(b.get_filters()?);

        Self::assemble_or_tree(filters)
    }

    fn flatten_and(clauses: Vec<ConditionTree>) -> anyhow::Result<ConditionTree> {
        if clauses.is_empty() {
            return Err(anyhow!("Not enough alternatives"));
        }

        let mut tree = clauses[0].clone();
        for clause in clauses.into_iter().skip(1) {
            tree = ConditionTree::And(Box::new(tree), Box::new(clause));
        }
        Ok(tree)
    }

    fn eversion(self) -> anyhow::Result<ConditionTree> {
        match self {
            ConditionTree::And(a, b) => {
                let cnf_a = a.eversion()?;
                let cnf_b = b.eversion()?;
                Self::flatten_and(
                    cnf_a
                        .get_and_subtrees()
                        .into_iter()
                        .chain(cnf_b.get_and_subtrees().into_iter())
                        .collect(),
                )
            }
            ConditionTree::Or(a, b) => {
                let cnf_a_res = a.eversion()?;
                let cnf_b_res = b.eversion()?;

                let clauses_a = cnf_a_res.clone().get_and_subtrees();
                let clauses_b = cnf_b_res.clone().get_and_subtrees();

                if clauses_a.is_empty() {
                    return Ok(cnf_b_res);
                }
                if clauses_b.is_empty() {
                    return Ok(cnf_a_res);
                }

                let mut result_clauses: Vec<ConditionTree> = Vec::new();
                for cl_a in clauses_a.into_iter() {
                    for cl_b in clauses_b.iter() {
                        let combined_clause = Self::flatten_or(cl_a.clone(), cl_b.clone())?;
                        result_clauses.push(combined_clause);
                    }
                }

                Self::flatten_and(result_clauses)
            }
            ConditionTree::Not(_) => Err(anyhow!("Cannot not, can i?")),
            ConditionTree::Filter { .. } => Ok(self),
        }
    }

    pub fn rejumble(self) -> anyhow::Result<ConditionTree> {
        let negatives = self.pushdown_negatives();
        println!("NEGATIVES: {:#?}", negatives);
        let eversion = negatives.eversion()?;
        println!("EV: {:#?}", eversion);
        Ok(eversion)
    }
}

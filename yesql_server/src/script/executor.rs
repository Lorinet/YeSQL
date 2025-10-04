use crate::engine::data::{Attributes, Data, Procedure, Variable};
use crate::script;
use crate::script::commands::*;
use crate::script::dismangler::{dismangle_script, Operator, Term};
use crate::script::{commands, dismangler};
use anyhow::anyhow;
use fancy_regex::{Captures, Regex};
use lazy_static::lazy_static;
use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};
use std::sync::{Arc, Mutex};
use send_wrapper::SendWrapper;
use crate::engine::transaction::Transaction;

/// The type of script runtime error
#[derive(Debug, Copy, Clone)]
pub enum RuntimeErrorKind {
    InvalidType,
    InvalidData,
    InvalidOperator,
    InvalidCommand,
    InvalidVariable,
    VariableAlreadyDeclared,
}

/// This data structure holds information about the type and line of a runtime error
#[derive(Debug, Copy, Clone)]
pub struct RuntimeError {
    kind: RuntimeErrorKind,
    line: usize,
}

impl Display for RuntimeError {
    /// This function is used for displaying the appropriate error message for runtime errors
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self.kind {
            RuntimeErrorKind::InvalidType => write!(f, "Invalid type at line {}", self.line),
            RuntimeErrorKind::InvalidData => write!(f, "Invalid Data at line {}", self.line),
            RuntimeErrorKind::InvalidOperator => {
                write!(f, "Invalid operator at line {}", self.line)
            }
            RuntimeErrorKind::InvalidCommand => write!(f, "Invalid command at line {}", self.line),
            RuntimeErrorKind::InvalidVariable => {
                write!(f, "Invalid variable at line {}", self.line)
            }
            RuntimeErrorKind::VariableAlreadyDeclared => write!(
                f,
                "Variable at line {} was already declared in current scope",
                self.line
            ),
        }
    }
}

/// Contains information about a command type and the logic needed to evaluate it
#[derive(Clone, Debug)]
pub enum ProgramType {
    None,
    Internal {
        name: String,
        procedure: fn(Arc<Mutex<ProgramContext>>, &[Data]) -> anyhow::Result<Data>,
    },
    Script(Term),
}

/// Represents a shell program context and stores defined or inherited subcommands
#[derive(Debug)]
pub struct ProgramContext {
    pub parent_context: Option<Arc<Mutex<ProgramContext>>>,
    pub command: ProgramType,
    pub variables: BTreeMap<String, Variable>,
    pub active_database: Option<String>,
    pub active_transaction: Option<Arc<SendWrapper<Transaction>>>,
}

impl Default for ProgramContext {
    /// Constructs an empty shell program context
    fn default() -> Self {
        ProgramContext {
            parent_context: None,
            command: ProgramType::None,
            variables: BTreeMap::default(),
            active_database: None,
            active_transaction: None,
        }
    }
}

impl Drop for ProgramContext {
    fn drop(&mut self) {
        if let Some(tranx) = self.active_transaction.take() {
            if let Ok(tranx) = Arc::try_unwrap(tranx) {
                SendWrapper::take(tranx).commit().expect("Failed to commit transaction")
            }
        }
    }
}

impl ProgramContext {
    pub fn set_command(&mut self, command: ProgramType) {
        self.command = command;
    }

    /// Creates a shell program context from a script code tree
    pub fn from_procedure(
        context: Option<Arc<Mutex<ProgramContext>>>,
        args: Option<BTreeMap<String, Variable>>,
        script: Term,
    ) -> Arc<Mutex<ProgramContext>> {
        let ctx_db = context.as_ref().map(|ctx| ctx.lock().unwrap().active_database.clone()).flatten();
        let ctx_tranx = context.as_ref().map(|ctx| ctx.lock().unwrap().active_transaction.clone()).flatten();
        Arc::new(Mutex::new(ProgramContext {
            parent_context: context,
            command: ProgramType::Script(script),
            variables: args.unwrap_or_default(),
            active_database: ctx_db,
            active_transaction: ctx_tranx,
        }))
    }

    /// Creates a shell program context from a built in shell command function
    pub fn from_function(
        context: Option<Arc<Mutex<ProgramContext>>>,
        name: &str,
        procedure: fn(Arc<Mutex<ProgramContext>>, &[Data]) -> anyhow::Result<Data>,
    ) -> ProgramContext {
        ProgramContext {
            parent_context: context,
            command: ProgramType::Internal {
                name: name.to_string(),
                procedure,
            },
            variables: BTreeMap::default(),
            active_database: None,
            active_transaction: None,
        }
    }

    pub fn get_var(
        context: Arc<Mutex<ProgramContext>>,
        name: &str,
        line: usize,
    ) -> anyhow::Result<Data> {
        let mut context_lock = context.lock().unwrap();
        if context_lock.variables.contains_key(name) {
            Ok((*(context_lock.variables.get_mut(name).unwrap()))
                .data
                .clone())
        } else if let Some(parent_context) = &context_lock.parent_context {
            Self::get_var(parent_context.clone(), name, line)
        } else {
            Err(anyhow!(RuntimeError {
                kind: RuntimeErrorKind::InvalidVariable,
                line
            }))
        }
    }

    pub fn set_var(
        context: Arc<Mutex<ProgramContext>>,
        name: &str,
        value: Data,
        line: usize,
    ) -> anyhow::Result<Data> {
        let mut context_lock = context.lock().unwrap();
        if context_lock.variables.contains_key(name) {
            (*(context_lock.variables.get_mut(name).unwrap())).data = value.clone();
            Ok(value)
        } else if let Some(parent_context) = &context_lock.parent_context {
            Self::set_var(parent_context.clone(), name, value, line)
        } else {
            Err(anyhow!(RuntimeError {
                kind: RuntimeErrorKind::InvalidVariable,
                line
            }))
        }
    }

    /// Evaluates the shell program contained within the context
    pub fn evaluate(context: Arc<Mutex<ProgramContext>>) -> anyhow::Result<Data> {
        let context_lock = context.lock().unwrap();
        let cmd = context_lock.command.clone();
        drop(context_lock);
        match cmd {
            ProgramType::None => panic!("Not a script"),
            ProgramType::Internal { .. } => panic!("Not a script"),
            ProgramType::Script(term) => Self::evaluate_term(context.clone(), &term),
        }
    }

    /// Evaluates a shell script code tree recursively
    fn evaluate_term(context: Arc<Mutex<ProgramContext>>, term: &Term) -> anyhow::Result<Data> {
        match term {
            Term::Bracket { term, line } => Self::evaluate_term(context.clone(), &term),
            Term::Identifier { name, line } => {
                let var = Self::get_var(context.clone(), name.as_str(), *line);
                let val = if var.is_ok() {
                    var?
                } else if let Some(_) = Self::get_internal_procedure(name.as_str()) {
                    Data::Procedure(Some(Box::new(Procedure::Internal(name.clone()))))
                } else {
                    return Err(anyhow!("Invalid variable or procedure {name}"));
                };
                if let Data::Procedure(_) = &val {
                    Self::evaluate_term(
                        context.clone(),
                        &Term::DoubleOperatorExpression {
                            operator: Operator::Apply,
                            left: Some(Box::new(Term::Value {
                                value: val,
                                line: *line,
                            })),
                            right: Box::new(Term::None),
                            line: *line,
                        },
                    )
                } else {
                    Ok(val)
                }
            }
            Term::SingleOperatorExpression {
                operator,
                term,
                line,
            } => match operator {
                Operator::Delegate => {
                    let val = match term.as_ref() {
                        Term::Identifier { name, line } => {
                            let var = Self::get_var(context.clone(), name.as_str(), *line);
                            if var.is_ok() {
                                var?
                            } else if let Some(_) = Self::get_internal_procedure(name.as_str()) {
                                Data::Procedure(Some(Box::new(Procedure::Internal(name.clone()))))
                            } else {
                                return Err(anyhow!("Invalid variable or procedure {name}"));
                            }
                        }
                        other => Self::evaluate_term(context.clone(), &other)?,
                    };
                    Ok(val)
                }
                Operator::Scope => {
                    let mut subcontext = ProgramContext::from_procedure(
                        Some(context.clone()),
                        None,
                        term.as_ref().clone(),
                    );
                    {
                        let ctx_lock = context.lock().unwrap();
                        let mut subctx_lock = subcontext.lock().unwrap();
                        subctx_lock.active_database = ctx_lock.active_database.clone();
                        subctx_lock.active_transaction = ctx_lock.active_transaction.clone();
                    }
                    Self::evaluate(subcontext)
                }
                operator => {
                    let val = Self::evaluate_term(context.clone(), term.as_ref())?;
                    match operator {
                        Operator::Subtract => Self::option_to_result(-val, *line),
                        Operator::Not => Self::option_to_result(!val, *line),
                        Operator::BitwiseNot => Self::option_to_result(!val, *line),
                        /*Operator::Subtract => {
                            if let Data::Integer(Some(int)) = val {
                                Ok(Data::Integer(Some(-int)))
                            } else if let Data::Float(Some(flt)) = val {
                                Ok(Data::Float(Some(-flt)))
                            } else {
                                Err(anyhow!(RuntimeError {
                                    kind: RuntimeErrorKind::InvalidType,
                                    line: *line,
                                }))
                            }
                        }
                        Operator::Not => match val {
                            Data::Integer(Some(int)) => match int {
                                0 => Ok(Data::Integer(Some(1))),
                                1 => Ok(Data::Integer(Some(0))),
                                _ => Err(anyhow!(RuntimeError {
                                    kind: RuntimeErrorKind::InvalidData,
                                    line: *line,
                                })),
                            },
                            Data::Logical(Some(bool)) => Ok(Data::Logical(Some(!bool))),
                            _ => Err(anyhow!(RuntimeError {
                                kind: RuntimeErrorKind::InvalidType,
                                line: *line,
                            })),
                        },
                        Operator::BitwiseNot => {
                            if let Data::Integer(Some(int)) = val {
                                Ok(Data::Integer(Some(!int)))
                            } else {
                                Err(anyhow!(RuntimeError {
                                    kind: RuntimeErrorKind::InvalidType,
                                    line: *line,
                                }))
                            }
                        }*/
                        _ => Err(anyhow!(RuntimeError {
                            kind: RuntimeErrorKind::InvalidOperator,
                            line: *line,
                        })),
                    }
                }
            },
            Term::DoubleOperatorExpression {
                operator,
                left,
                right,
                line,
            } => match operator {
                Operator::Set => {
                    let names = match left.as_ref().unwrap().as_ref() {
                        Term::Identifier { name, .. } => vec![name.to_string()],
                        _ => {
                            let left_eval =
                                Self::evaluate_term(context.clone(), left.as_ref().unwrap())?;
                            match &left_eval {
                                Data::Signature(Some(variable)) => vec![variable.name.clone()],
                                Data::List(value) => {
                                    if let Some(Data::Signature(_)) = left_eval.prototype().as_ref()
                                    {
                                        value
                                            .as_ref()
                                            .map(|vec| {
                                                vec.iter()
                                                    .map(|bx| {
                                                        bx.as_signature().unwrap().name.clone()
                                                    })
                                                    .collect::<Vec<_>>()
                                            })
                                            .unwrap_or_default()
                                    } else {
                                        return Err(anyhow!(RuntimeError {
                                            kind: RuntimeErrorKind::InvalidVariable,
                                            line: *line,
                                        }));
                                    }
                                }
                                _ => {
                                    return Err(anyhow!(RuntimeError {
                                        kind: RuntimeErrorKind::InvalidVariable,
                                        line: *line,
                                    }))
                                }
                            }
                        }
                    };
                    let val = Self::evaluate_term(context.clone(), right.as_ref())?;
                    let mut val = match &val {
                        Data::List(value) => value
                            .as_ref()
                            .unwrap_or(&Box::new(vec![]))
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>(),
                        other => vec![other.clone()],
                    };
                    if names.len() == 1 && val.len() > 1 {
                        // assigning to a single list
                        val = vec![Data::List(Some(Box::new(val)))];
                    } else if val.len() != names.len() {
                        return Err(anyhow!("Tuple length does not match"));
                    }
                    for (name, value) in names.iter().zip(val.iter()) {
                        Self::set_var(
                            context.clone(),
                            name.as_str(),
                            Data::try_cast(
                                &Self::get_var(context.clone(), name.as_str(), *line)?,
                                value,
                            )
                            .ok_or(anyhow!("Type mistake"))?,
                            *line,
                        )?;
                    }
                    if val.len() == 1 {
                        Ok(val[0].clone())
                    } else {
                        Ok(Data::List(
                            //prototype: Box::new(val[0].clone()),
                            Some(Box::new(val.into_iter().collect())),
                        ))
                    }
                }
                Operator::Stream => {
                    let left_eval = Self::evaluate_term(context.clone(), left.as_ref().unwrap())?;
                    let unbracket_right = dismangler::unbracket_term(right.as_ref());
                    let (procedure, params) = match &unbracket_right {
                        Term::DoubleOperatorExpression {
                            operator: Operator::Apply,
                            left: proc,
                            right: parameters,
                            line,
                        } => (
                            proc.as_ref().unwrap().as_ref().clone(),
                            Some(parameters.as_ref().clone()),
                        ),
                        proc => (proc.clone(), None),
                    };
                    let mut newargs = match params {
                        Some(parameters) => {
                            match Self::evaluate_term(context.clone(), &parameters)? {
                                Data::List(Some(value)) => value,
                                other => Box::new(vec![other.clone()]),
                            }
                        }
                        None => Box::new(vec![]),
                    };
                    newargs.insert(0, left_eval);
                    let proc_call = Term::DoubleOperatorExpression {
                        operator: Operator::Apply,
                        left: Some(Box::new(procedure)),
                        right: Box::new(Term::Value {
                            value: Data::List(Some(newargs)),
                            line: *line,
                        }),
                        line: *line,
                    };
                    Self::evaluate_term(context.clone(), &proc_call)
                }
                Operator::Bind => {
                    let params = match left.as_ref().unwrap().as_ref() {
                        Term::None => vec![],
                        left => match Self::evaluate_term(context.clone(), left)? {
                            Data::List(Some(signature)) => {
                                let mut v = vec![];
                                for item in signature.iter() {
                                    if let Data::Signature(Some(sig)) = item {
                                        v.push(sig.as_ref().clone());
                                    } else {
                                        v.push(Variable {
                                            name: item.as_string().unwrap(),
                                            data: item.clone(),
                                            attributes: Default::default(),
                                        })
                                    }
                                }
                                v
                            }
                            Data::Signature(signature) => vec![signature
                                .map(|bx| bx.as_ref().clone())
                                .ok_or(anyhow!("Procedures expect parameter signatures"))?],
                            other => vec![Variable {
                                name: other.as_string().unwrap(),
                                data: other.clone(),
                                attributes: Default::default(),
                            }],
                        },
                    };
                    let body = right.as_ref().clone();
                    Ok(Data::Procedure(Some(Box::new(Procedure::Code {
                        signature: params,
                        term: body,
                    }))))
                }
                Operator::Yield => {
                    let right_is_undecomposable = if let Term::Bracket { .. } = right.as_ref() {
                        true
                    } else {
                        false
                    };
                    let left_eval = Self::evaluate_term(context.clone(), left.as_ref().unwrap())?;
                    let right_eval = Self::evaluate_term(context.clone(), right.as_ref())?;
                    match (left_eval, right_eval, right_is_undecomposable) {
                        (Data::Map(left_map), Data::Map(right_map), false) => {
                            let mut map = right_map.unwrap_or_default();
                            for (k, v) in left_map.unwrap_or_default().into_iter() {
                                map.insert(k, v);
                            }
                            Ok(Data::Map(Some(map)))
                        }
                        (left_eval, right_eval, right_is_undecomposable) => {
                            let res_vec = if right_is_undecomposable {
                                Box::new(vec![left_eval, right_eval])
                            } else {
                                match right_eval {
                                    Data::List(value) => {
                                        let mut v = value.unwrap_or_default();
                                        v.insert(0, left_eval);
                                        v
                                    }
                                    _ => Box::new(vec![left_eval, right_eval]),
                                }
                            };
                            Ok(Data::List(Some(res_vec)))
                        }
                    }
                }
                Operator::Glue => {
                    let left_eval = Self::evaluate_term(context.clone(), left.as_ref().unwrap())?;
                    let right_eval = Self::evaluate_term(context.clone(), right.as_ref())?;
                    match (left_eval.clone(), right_eval.clone()) {
                        (Data::Map(Some(left_map)), Data::Map(Some(right_map))) => {
                            let mut left_map = *left_map;
                            for (k, v) in right_map.into_iter() {
                                left_map.insert(k, v);
                            }
                            Ok(Data::Map(Some(Box::new(left_map))))
                        }
                        (Data::String(Some(left_str)), Data::String(Some(right_str))) => {
                            Ok(Data::String(Some(left_str + right_str.as_str())))
                        }
                        (Data::List(Some(left_list)), Data::List(Some(right_list))) => {
                            let mut left_list = left_list.as_ref().clone();
                            left_list.extend(right_list.into_iter());
                            Ok(Data::List(Some(Box::new(left_list))))
                        }
                        (Data::List(left_list), other) => {
                            let mut left_list = left_list.unwrap_or_default().as_ref().clone();
                            left_list.push(other);
                            Ok(Data::List(Some(Box::new(left_list))))
                        }
                        _ => Err(anyhow!(
                            "Cannot glue anything other than strings, lists and maps! {:?} {:?}", left_eval, right_eval
                        )),
                    }
                }
                Operator::Sequence => {
                    Self::evaluate_term(context.clone(), left.as_ref().unwrap())?;
                    Self::evaluate_term(context.clone(), right.as_ref())
                }
                Operator::Apply => {
                    let params = match right.as_ref() {
                        Term::None => vec![],
                        _ => match Self::evaluate_term(context.clone(), right.as_ref())? {
                            Data::List(value) => value
                                .map(|val| val.iter().cloned().collect::<Vec<Data>>())
                                .unwrap_or_default(),
                            data => vec![data],
                        },
                    };
                    let delegate_func = Term::SingleOperatorExpression {
                        operator: Operator::Delegate,
                        term: left
                            .as_ref()
                            .ok_or(anyhow!("No procedure to apply"))?
                            .clone(),
                        line: *line,
                    };
                    match Self::evaluate_term(context.clone(), &delegate_func)? {
                        Data::Procedure(Some(procedure)) => match procedure.as_ref() {
                            Procedure::Code { signature, term } => {
                                let signature = signature.clone();
                                let code_tree = term.clone();
                                let mut argmap = BTreeMap::new();
                                if params.len() != signature.len() {
                                    return Err(anyhow!(
                                        "Procedure call parameter list length mismatch"
                                    ));
                                }
                                for i in 0..params.len() {
                                    if signature[i].data.is(&params[i]) {
                                        argmap.insert(
                                            signature[i].name.clone(),
                                            Variable {
                                                name: signature[i].name.clone(),
                                                data: params[i].clone(),
                                                attributes: signature[i].attributes.clone(),
                                            },
                                        );
                                    } else {
                                        return Err(anyhow!(
                                            "Procedure call expected {:?} but got {:?}",
                                            signature[i].data,
                                            params[i]
                                        ));
                                    }
                                }
                                let new_context = ProgramContext::from_procedure(
                                    Some(context.clone()),
                                    Some(argmap),
                                    code_tree,
                                );
                                Self::evaluate(new_context)
                            }
                            Procedure::Internal(name) => {
                                let proc = Self::get_internal_procedure(name.as_str()).unwrap();
                                proc(context.clone(), params.as_slice())
                            }
                        },
                        data => Ok(data.clone()),
                    }
                }
                Operator::Associate => {
                    let left_eval = Self::evaluate_term(context.clone(), left.as_ref().unwrap())?;
                    let right_eval = Self::evaluate_term(context.clone(), right.as_ref())?;
                    Ok(Data::Map(Some(Box::new(BTreeMap::from([(
                        left_eval, right_eval,
                    )])))))
                }
                Operator::Checkpoint => {
                    let left_try_eval =
                        Self::evaluate_term(context.clone(), left.as_ref().unwrap());
                    match left_try_eval {
                        Ok(data) => Ok(data),
                        Err(error) => Self::evaluate_term(
                            context.clone(),
                            &Term::DoubleOperatorExpression {
                                operator: Operator::Apply,
                                left: Some(Box::new(right.as_ref().clone())),
                                right: Box::new(Term::Value {
                                    value: Data::String(Some(error.to_string())),
                                    line: *line,
                                }),
                                line: *line,
                            },
                        ),
                    }
                }
                Operator::Between => {
                    let operand = Self::evaluate_term(context.clone(), left.as_ref().unwrap())?;
                    let bounds = Self::evaluate_term(context.clone(), right.as_ref())?;
                    match bounds {
                        Data::List(Some(list)) => {
                            if list.len() != 2 {
                                Err(anyhow!(RuntimeError {
                                    kind: RuntimeErrorKind::InvalidType,
                                    line: *line,
                                }))
                            } else {
                                let gequal = Self::math(Operator::GreaterEqual, operand.clone(), list[0].clone(), *line)?.as_bool().unwrap();
                                let lequal = Self::math(Operator::LessEqual, operand.clone(), list[1].clone(), *line)?.as_bool().unwrap();
                                Ok(Data::Logical(Some(gequal && lequal)))
                            }
                        }
                        _ => Err(anyhow!(RuntimeError {
                            kind: RuntimeErrorKind::InvalidType,
                            line: *line,
                        })),
                    }
                }
                _ => Self::math_v2(
                    operator.clone(),
                    Self::evaluate_term(context.clone(), left.as_ref().unwrap())?,
                    Self::evaluate_term(context.clone(), right.as_ref())?,
                    *line,
                ),
            },
            Term::If {
                condition,
                if_true,
                otherwise,
                is_but,
                line,
            } => {
                let condition = Self::evaluate_term(context.clone(), condition.as_ref())?.as_bool();
                if let Some(condition) = condition {
                    if condition {
                        Self::evaluate_term(context.clone(), if_true.as_ref().unwrap())
                    } else if let Some(otherwise) = otherwise {
                        Self::evaluate_term(context.clone(), otherwise.as_ref())
                    } else {
                        Ok(Data::Integer(Some(1)))
                    }
                } else {
                    Err(anyhow!(RuntimeError {
                        kind: RuntimeErrorKind::InvalidType,
                        line: *line,
                    }))
                }
            }
            Term::While {
                condition,
                body,
                line,
            } => {
                while let Some(condition) =
                    Self::evaluate_term(context.clone(), condition.as_ref())?.as_bool()
                {
                    if !condition {
                        break;
                    }
                    Self::evaluate_term(context.clone(), body.as_ref().unwrap())?;
                }
                Ok(Data::Integer(Some(1)))
            }
            Term::Value { value, line } => match value.clone() {
                Data::String(Some(string)) => Ok(Data::String(Some(format_string(
                    context.clone(),
                    string.as_str(),
                    *line,
                )))),
                _ => Ok(value.clone()),
            },
            _ => Ok(Data::Integer(Some(0))),
        }
    }

    fn option_to_result<T>(opt: Option<T>, line: usize) -> anyhow::Result<T> {
        opt.ok_or(anyhow!(RuntimeError {
            kind: RuntimeErrorKind::InvalidOperator,
            line,
        }))
    }
    
    fn math_v2(operator: Operator, left: Data, right: Data, line: usize) -> anyhow::Result<Data>{
        match left {
            Data::Logical(Some(left)) => match operator {
                Operator::Equals => Self::option_to_result(right.as_bool().map(|right| Data::Logical(Some(left == right))), line),
                Operator::NotEquals => Self::option_to_result(right.as_bool().map(|right| Data::Logical(Some(left != right))), line),
                Operator::And => Self::option_to_result(right.as_bool().map(|right| Data::Logical(Some(left && right))), line),
                Operator::Or => Self::option_to_result(right.as_bool().map(|right| Data::Logical(Some(left || right))), line),
                _ => Err(anyhow!(RuntimeError {
                        kind: RuntimeErrorKind::InvalidOperator,
                        line,
                    })),
            }
            left => match operator {
                Operator::Equals => Ok(Data::Logical(Some(left == right))),
                Operator::NotEquals => Ok(Data::Logical(Some(left != right))),
                Operator::Less => Ok(Data::Logical(Some(left < right))),
                Operator::LessEqual => Ok(Data::Logical(Some(left <= right))),
                Operator::Greater => Ok(Data::Logical(Some(left > right))),
                Operator::GreaterEqual => Ok(Data::Logical(Some(left >= right))),
                Operator::Add => Self::option_to_result(left + right, line),
                Operator::Subtract => Self::option_to_result(left - right, line),
                Operator::Multiply => Self::option_to_result(left * right, line),
                Operator::Divide => Self::option_to_result(left / right, line),
                Operator::Remainder => Self::option_to_result(left % right, line),
                Operator::BitwiseAnd => Self::option_to_result(left & right, line),
                Operator::BitwiseOr => Self::option_to_result(left | right, line),
                Operator::BitwiseXor => Self::option_to_result(left ^ right, line),
                Operator::ShiftLeft => Self::option_to_result(left << right, line),
                Operator::ShiftRight => Self::option_to_result(left >> right, line),
                _ => Err(anyhow!(RuntimeError {
                        kind: RuntimeErrorKind::InvalidOperator,
                        line,
                    })),
            }
        }
    }

    /// Does math
    fn math(operator: Operator, left: Data, right: Data, line: usize) -> anyhow::Result<Data> {
        if let Some(right) = Data::try_cast(&left, &right) {
            match left {
                Data::String(Some(left)) => match operator {
                    Operator::Add => Ok(Data::String(Some(
                        left + &*Self::option_to_result(right.as_string(), line)?,
                    ))),
                    _ => Err(anyhow!(RuntimeError {
                        kind: RuntimeErrorKind::InvalidOperator,
                        line,
                    })),
                },
                Data::Integer(Some(left)) => match operator {
                    Operator::Equals => Ok(Data::Logical(Some(
                        left == Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::NotEquals => Ok(Data::Logical(Some(
                        left != Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::Less => Ok(Data::Logical(Some(
                        left < Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::LessEqual => Ok(Data::Logical(Some(
                        left <= Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::Greater => Ok(Data::Logical(Some(
                        left > Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::GreaterEqual => Ok(Data::Logical(Some(
                        left >= Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::Add => Ok(Data::Integer(Some(
                        left + Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::Subtract => Ok(Data::Integer(Some(
                        left - Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::Multiply => Ok(Data::Integer(Some(
                        left * Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::Divide => Ok(Data::Integer(Some(
                        left / Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::Remainder => Ok(Data::Integer(Some(
                        left % Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::BitwiseAnd => Ok(Data::Integer(Some(
                        left & Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::BitwiseOr => Ok(Data::Integer(Some(
                        left | Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::ShiftLeft => Ok(Data::Integer(Some(
                        left << Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::ShiftRight => Ok(Data::Integer(Some(
                        left >> Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    Operator::BitwiseXor => Ok(Data::Integer(Some(
                        left ^ Self::option_to_result(right.as_i64(), line)?,
                    ))),
                    _ => Err(anyhow!(RuntimeError {
                        kind: RuntimeErrorKind::InvalidOperator,
                        line,
                    })),
                },
                Data::Float(Some(left)) => match operator {
                    Operator::Equals => Ok(Data::Logical(Some(
                        left == Self::option_to_result(right.as_f64(), line)?,
                    ))),
                    Operator::NotEquals => Ok(Data::Logical(Some(
                        left != Self::option_to_result(right.as_f64(), line)?,
                    ))),
                    Operator::Less => Ok(Data::Logical(Some(
                        left < Self::option_to_result(right.as_f64(), line)?,
                    ))),
                    Operator::LessEqual => Ok(Data::Logical(Some(
                        left <= Self::option_to_result(right.as_f64(), line)?,
                    ))),
                    Operator::Greater => Ok(Data::Logical(Some(
                        left > Self::option_to_result(right.as_f64(), line)?,
                    ))),
                    Operator::GreaterEqual => Ok(Data::Logical(Some(
                        left >= Self::option_to_result(right.as_f64(), line)?,
                    ))),
                    Operator::Add => Ok(Data::Float(Some(
                        left + Self::option_to_result(right.as_f64(), line)?,
                    ))),
                    Operator::Subtract => Ok(Data::Float(Some(
                        left - Self::option_to_result(right.as_f64(), line)?,
                    ))),
                    Operator::Multiply => Ok(Data::Float(Some(
                        left * Self::option_to_result(right.as_f64(), line)?,
                    ))),
                    Operator::Divide => Ok(Data::Float(Some(
                        left / Self::option_to_result(right.as_f64(), line)?,
                    ))),
                    Operator::Remainder => Ok(Data::Float(Some(
                        left % Self::option_to_result(right.as_f64(), line)?,
                    ))),
                    _ => Err(anyhow!(RuntimeError {
                        kind: RuntimeErrorKind::InvalidOperator,
                        line,
                    })),
                },
                Data::Logical(Some(left)) => match operator {
                    Operator::Equals => Ok(Data::Logical(Some(
                        left == Self::option_to_result(right.as_bool(), line)?,
                    ))),
                    Operator::NotEquals => Ok(Data::Logical(Some(
                        left != Self::option_to_result(right.as_bool(), line)?,
                    ))),
                    Operator::And => Ok(Data::Logical(Some(
                        left && Self::option_to_result(right.as_bool(), line)?,
                    ))),
                    Operator::Or => Ok(Data::Logical(Some(
                        left || Self::option_to_result(right.as_bool(), line)?,
                    ))),
                    _ => Err(anyhow!(RuntimeError {
                        kind: RuntimeErrorKind::InvalidOperator,
                        line,
                    })),
                },
                _ => Err(anyhow!(RuntimeError {
                    kind: RuntimeErrorKind::InvalidType,
                    line,
                })),
            }
        } else {
            Err(anyhow!(RuntimeError {
                kind: RuntimeErrorKind::InvalidData,
                line,
            }))
        }
    }

    fn get_internal_procedure(
        command: &str,
    ) -> Option<&fn(Arc<Mutex<ProgramContext>>, &[Data]) -> anyhow::Result<Data>> {
        if let Some(command) = INTERNAL_COMMANDS.get(command) {
            if let ProgramType::Internal { name, procedure } = &command.command {
                Some(procedure)
            } else {
                panic!("The internal command is not an internal command, and pigs are flying.")
            }
        } else {
            None
        }
    }
}

/// Substitutes variables in strings with their Data.
/// Note that the syntax is: `command @var@`
pub fn format_string(context: Arc<Mutex<ProgramContext>>, command: &str, line: usize) -> String {
    lazy_static! {
        static ref VARIABLE: Regex =
            Regex::new("(?:(?<=\\\\\\\\|(?<!\\\\))(?<var>@[\\w\\d_%]+@))").unwrap();
    }
    String::from(VARIABLE.replace_all(command, |mat: &Captures| {
        let varname = mat.name("var").unwrap().as_str().to_string();
        let varname = &varname[1..varname.len() - 1];
        ProgramContext::get_var(context.clone(), varname, line)
            .map_or(String::from(""), |val| val.as_string().unwrap())
    }))
}

/// Runs a shell script from file path
pub fn run_query(context: Arc<Mutex<ProgramContext>>, query: &str) -> anyhow::Result<Data> {
    let code_tree = dismangle_script(query)?;
    let mut context_lock = context.lock().unwrap();
    context_lock.set_command(ProgramType::Script(code_tree));
    drop(context_lock);
    ProgramContext::evaluate(context.clone())
}

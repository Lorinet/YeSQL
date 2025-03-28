use crate::database;
use crate::database::{data_store, Data, Database, Variable};
use crate::script::commands;
use crate::script::dismangler::{dismangle_script, Operator, Term};
use anyhow::anyhow;
use fancy_regex::{Captures, Regex};
use lazy_static::lazy_static;
use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};
use std::sync::{Arc, Mutex};

lazy_static! {
    /// Internal commands supported by shell
    static ref INTERNAL_COMMANDS: BTreeMap<String, ProgramContext> = {
        let mut table = BTreeMap::default();
        table.insert(String::from("let"), ProgramContext::from_function(None, "let", commands::declare));
        table.insert(String::from("default"), ProgramContext::from_function(None, "default", commands::default));
        table.insert(String::from("get_databases"), ProgramContext::from_function(None, "get_databases", commands::get_databases));
        table.insert(String::from("get_tables"), ProgramContext::from_function(None, "get_tables", commands::get_tables));
        table.insert(String::from("inspect_table"), ProgramContext::from_function(None, "inspect_table", commands::inspect_table));
        table.insert(
            String::from("message"),
            ProgramContext::from_function(None, "message", commands::message),
        );
        table.insert(
            String::from("create_database"),
            ProgramContext::from_function(None, "create_database", commands::create_database),
        );
        table.insert(
            String::from("use_database"),
            ProgramContext::from_function(None, "use_database", commands::use_database),
        );
        table.insert(
            String::from("delete_database"),
            ProgramContext::from_function(None, "delete_database", commands::delete_database),
        );
        table.insert(
            String::from("create_table"),
            ProgramContext::from_function(None, "create_table", commands::create_table),
        );
        table.insert(
            String::from("delete_table"),
            ProgramContext::from_function(None, "delete_table", commands::delete_table),
        );
        table.insert(String::from("inspect_table"), ProgramContext::from_function(None, "inspect_table", commands::inspect_table));
        table.insert(String::from("insert"), ProgramContext::from_function(None, "insert", commands::insert));
        table.insert(String::from("select"), ProgramContext::from_function(None, "select", commands::select));
        table
    };
}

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
enum ProgramType {
    None,
    Internal {
        name: String,
        procedure: fn(Arc<Mutex<ProgramContext>>, &[Data]) -> anyhow::Result<Data>,
    },
    Script(Term),
}

/// Represents a shell program context and stores defined or inherited subcommands
#[derive(Clone, Debug)]
pub struct ProgramContext {
    parent_context: Option<Arc<Mutex<ProgramContext>>>,
    command: ProgramType,
    subcommands: BTreeMap<String, Arc<Mutex<ProgramContext>>>,
    pub(crate) variables: BTreeMap<String, Variable>,
    active_database: Option<String>,
}

impl Default for ProgramContext {
    /// Constructs an empty shell program context
    fn default() -> Self {
        ProgramContext {
            parent_context: None,
            command: ProgramType::None,
            subcommands: BTreeMap::default(),
            variables: BTreeMap::default(),
            active_database: None,
        }
    }
}

impl ProgramContext {
    /// Creates a shell program context from a script code tree
    pub fn from_dismangled_script(
        context: Option<Arc<Mutex<ProgramContext>>>,
        script: Term,
    ) -> Arc<Mutex<ProgramContext>> {
        Arc::new(Mutex::new(ProgramContext {
            parent_context: context,
            command: ProgramType::Script(script),
            subcommands: BTreeMap::default(),
            variables: BTreeMap::default(),
            active_database: None,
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
            subcommands: BTreeMap::default(),
            variables: BTreeMap::default(),
            active_database: None,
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

    pub fn get_subcommand(
        context: Arc<Mutex<ProgramContext>>,
        name: &str,
        line: usize,
    ) -> anyhow::Result<Arc<Mutex<ProgramContext>>> {
        let mut context_lock = context.lock().unwrap();
        if context_lock.subcommands.contains_key(name) {
            Ok((*context_lock.subcommands.get_mut(name).unwrap()).clone())
        } else if let Some(parent_context) = &context_lock.parent_context {
            Self::get_subcommand(parent_context.clone(), name, line)
        } else {
            Err(anyhow!(RuntimeError {
                kind: RuntimeErrorKind::InvalidVariable,
                line
            }))
        }
    }

    /// Evaluates the shell program contained within the context
    pub fn evaluate(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
        let mut context_lock = context.lock().unwrap();
        let cmd = context_lock.command.clone();
        drop(context_lock);
        match cmd {
            ProgramType::None => Ok(Data::Integer(Some(1))),
            ProgramType::Internal { .. } => Ok(Data::Integer(Some(1))),
            ProgramType::Script(term) => Self::evaluate_term(context.clone(), &term, args),
        }
    }

    /// Evaluates a shell script code tree recursively
    fn evaluate_term(
        context: Arc<Mutex<ProgramContext>>,
        term: &Term,
        args: &[Data],
    ) -> anyhow::Result<Data> {
        //println!("EVAL: {:#?}\n", term);
        match term {
            Term::Bracket { term, line } => Self::evaluate_term(context.clone(), &term, args),
            Term::Chain { term, next } => {
                Self::evaluate_term(context.clone(), term.as_ref(), args)?;
                Self::evaluate_term(context.clone(), next.as_ref(), args)
            }
            Term::Identifier { name, line } => {
                let var = Self::get_var(context.clone(), name.as_str(), *line);
                if var.is_ok() {
                    var
                } else {
                    Self::run_command(context.clone(), name.as_str(), &[], *line)
                }
            }
            Term::SingleOperatorExpression {
                operator,
                term,
                line,
            } => {
                let val = Self::evaluate_term(context.clone(), term.as_ref(), args)?;
                match operator {
                    Operator::Subtract => {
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
                        Data::Boolean(Some(bool)) => Ok(Data::Boolean(Some(!bool))),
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
                    }
                    _ => Err(anyhow!(RuntimeError {
                        kind: RuntimeErrorKind::InvalidOperator,
                        line: *line,
                    })),
                }
            }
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
                            match Self::evaluate_term(
                                context.clone(),
                                left.as_ref().unwrap(),
                                args,
                            )? {
                                Data::Signature(Some(variable)) => vec![variable.name.clone()],
                                Data::Array { prototype, value } => {
                                    if let Data::Signature(_) = prototype.as_ref() {
                                        value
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
                    let val = Self::evaluate_term(context.clone(), right.as_ref(), args)?;
                    let val = match &val {
                        Data::Array { prototype, value } => value
                            .as_ref()
                            .unwrap_or(&Box::new(vec![]))
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>(),
                        other => vec![other.clone()],
                    };
                    if (val.len() != names.len()) {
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
                        Ok(Data::Array {
                            prototype: Box::new(val[0].clone()),
                            value: Some(Box::new(val.into_iter().collect())),
                        })
                    }
                }
                Operator::Stream => {
                    let left = Self::evaluate_term(context.clone(), left.as_ref().unwrap(), args)?;
                    let proc_call = match right.as_ref() {
                        Term::ProcedureCall {
                            name,
                            parameters,
                            line,
                        } => {
                            let mut newargs = match Self::evaluate_term(
                                context.clone(),
                                parameters.as_ref(),
                                args,
                            )? {
                                Data::Array {
                                    prototype,
                                    value: Some(value),
                                } => value,
                                other => Box::new(vec![other.clone()]),
                            };
                            newargs.insert(0, left);
                            Term::ProcedureCall {
                                name: name.clone(),
                                parameters: Box::new(Term::Value {
                                    value: Data::Array {
                                        prototype: Box::new(newargs[0].clone()),
                                        value: Some(newargs),
                                    },
                                    line: *line,
                                }),
                                line: *line,
                            }
                        }
                        Term::Identifier { name, line } => Term::ProcedureCall {
                            name: name.clone(),
                            parameters: Box::new(Term::Value {
                                value: Data::Array {
                                    prototype: Box::new(left.clone()),
                                    value: Some(Box::new(vec![left.clone()])),
                                },
                                line: *line,
                            }),
                            line: *line,
                        },
                        _ => return Err(anyhow!("Invalid term")),
                    };
                    Self::evaluate_term(context.clone(), &proc_call, args)
                }
                _ => Self::operate(
                    operator.clone(),
                    Self::evaluate_term(context.clone(), left.as_ref().unwrap(), args)?,
                    Self::evaluate_term(context.clone(), right.as_ref(), args)?,
                    *line,
                ),
            },
            Term::ProcedureCall {
                name,
                parameters,
                line,
            } => {
                let val = Self::evaluate_term(context.clone(), parameters.as_ref(), args)?;
                let params = match val {
                    Data::Array { prototype, value } => value
                        .map(|val| val.iter().cloned().collect::<Vec<Data>>())
                        .unwrap_or_default(),
                    data => vec![data],
                };
                Self::run_command(context, name.as_str(), &params, *line)
            }
            Term::If {
                condition,
                if_true,
                otherwise,
                line,
            } => {
                let condition =
                    Self::evaluate_term(context.clone(), condition.as_ref(), args)?.as_bool();
                if let Some(condition) = condition {
                    if condition {
                        Self::evaluate_term(context.clone(), if_true.as_ref().unwrap(), args)
                    } else if let Some(otherwise) = otherwise {
                        Self::evaluate_term(context.clone(), otherwise.as_ref(), args)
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
                    Self::evaluate_term(context.clone(), condition.as_ref(), args)?.as_bool()
                {
                    if !condition {
                        break;
                    }
                    let _ = Self::evaluate_term(context.clone(), body.as_ref().unwrap(), args)?;
                }
                Ok(Data::Integer(Some(1)))
            }
            Term::Command { name, body, line } => {
                let program = ProgramContext::from_dismangled_script(
                    Some(context.clone()),
                    body.as_ref().unwrap().clone().as_ref().clone(),
                );
                context
                    .lock()
                    .unwrap()
                    .subcommands
                    .insert(name.clone(), program);
                Ok(Data::Integer(Some(1)))
            }
            Term::Value { value, line } => match value {
                Data::String(Some(string)) => Ok(Data::String(Some(format_string(
                    context.clone(),
                    string,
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

    fn flatten(what: &Data) -> Vec<Data> {
        match what {
            Data::Array { prototype, value } => value
                .as_ref()
                .map(|vec| vec.iter().cloned().collect::<Vec<_>>())
                .unwrap_or(vec![]),
            value => vec![value.clone()],
        }
    }

    /// Applies an operator over two Datas
    fn operate(operator: Operator, left: Data, right: Data, line: usize) -> anyhow::Result<Data> {
        match operator {
            Operator::Yield => {
                let add_to_left = if let Data::Array { prototype, .. } = &left {
                    println!("{:?} == {:?}", prototype.as_ref(), &right);
                    prototype.as_ref() == &right
                } else {
                    false
                };
                let add_to_right = if let Data::Array { prototype, .. } = &right {
                    println!("{:?} == {:?}", prototype.as_ref(), &left);
                    prototype.as_ref() == &left
                } else {
                    false
                };

                let res_vec = match (add_to_left, add_to_right) {
                    (true, false) => {
                        if let Data::Array { value, .. } = left {
                            let mut vec = value.unwrap_or_default();
                            vec.push(right);
                            vec
                        } else {
                            panic!()
                        }
                    }
                    (false, true) => {
                        if let Data::Array { value, .. } = right {
                            let mut vec = value.unwrap_or_default();
                            vec.insert(0, left);
                            vec
                        } else {
                            panic!()
                        }
                    }
                    (false, false) => Box::new(vec![left, right]),
                    (true, true) => {
                        return Err(anyhow!(
                            "Array yield operator tried concatenating two arrays"
                        ))
                    }
                };
                Ok(Data::Array {
                    prototype: Box::new(res_vec[0].clone()),
                    value: Some(res_vec),
                })
                // TODO: Handle arrays of arrays
            }
            _ => {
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
                            Operator::Equals => Ok(Data::Boolean(Some(
                                left == Self::option_to_result(right.as_i64(), line)?,
                            ))),
                            Operator::NotEquals => Ok(Data::Boolean(Some(
                                left != Self::option_to_result(right.as_i64(), line)?,
                            ))),
                            Operator::Less => Ok(Data::Boolean(Some(
                                left < Self::option_to_result(right.as_i64(), line)?,
                            ))),
                            Operator::LessEqual => Ok(Data::Boolean(Some(
                                left <= Self::option_to_result(right.as_i64(), line)?,
                            ))),
                            Operator::Greater => Ok(Data::Boolean(Some(
                                left > Self::option_to_result(right.as_i64(), line)?,
                            ))),
                            Operator::GreaterEqual => Ok(Data::Boolean(Some(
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
                            Operator::Equals => Ok(Data::Boolean(Some(
                                left == Self::option_to_result(right.as_f64(), line)?,
                            ))),
                            Operator::NotEquals => Ok(Data::Boolean(Some(
                                left != Self::option_to_result(right.as_f64(), line)?,
                            ))),
                            Operator::Less => Ok(Data::Boolean(Some(
                                left < Self::option_to_result(right.as_f64(), line)?,
                            ))),
                            Operator::LessEqual => Ok(Data::Boolean(Some(
                                left <= Self::option_to_result(right.as_f64(), line)?,
                            ))),
                            Operator::Greater => Ok(Data::Boolean(Some(
                                left > Self::option_to_result(right.as_f64(), line)?,
                            ))),
                            Operator::GreaterEqual => Ok(Data::Boolean(Some(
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
                        Data::Boolean(Some(left)) => match operator {
                            Operator::Equals => Ok(Data::Boolean(Some(
                                left == Self::option_to_result(right.as_bool(), line)?,
                            ))),
                            Operator::NotEquals => Ok(Data::Boolean(Some(
                                left != Self::option_to_result(right.as_bool(), line)?,
                            ))),
                            Operator::And => Ok(Data::Boolean(Some(
                                left && Self::option_to_result(right.as_bool(), line)?,
                            ))),
                            Operator::Or => Ok(Data::Boolean(Some(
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
        }
    }

    fn run_command(
        context: Arc<Mutex<ProgramContext>>,
        command: &str,
        parameters: &[Data],
        line: usize,
    ) -> anyhow::Result<Data> {
        if let Some(command) = INTERNAL_COMMANDS.get(command) {
            if let ProgramType::Internal { name, procedure } = &command.command {
                (procedure)(context.clone(), parameters)
            } else {
                Err(anyhow!(
                    "The internal command is not an internal command, and pigs are flying."
                ))
            }
        } else if let Ok(command) = ProgramContext::get_subcommand(context.clone(), command, line) {
            let program = command.clone();
            Self::evaluate(program, parameters)
        } else {
            Err(anyhow!("Invalid procedure {}", command))
        }
    }

    pub fn set_active_database(&mut self, dbname: Option<&str>) {
        self.active_database = dbname.map(|dbname| dbname.to_string());
    }

    pub fn get_active_database(&self) -> Option<&str> {
        self.active_database.as_deref()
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
pub fn run_script(script: &str) -> anyhow::Result<Data> {
    let code_tree = dismangle_script(script)?;
    let prog = ProgramContext::from_dismangled_script(None, code_tree);
    ProgramContext::evaluate(prog, &[])
}

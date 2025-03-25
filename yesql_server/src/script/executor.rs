use crate::database;
use crate::database::{data_store, Data, Database, Variable};
use crate::script::commands;
use crate::script::dismangler::{dismangle_script, Operator, Term};
use anyhow::anyhow;
use fancy_regex::{Captures, Regex};
use lazy_static::lazy_static;
use mongodb::bson;
use mongodb::bson::Bson::DateTime;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};
use std::fs::{File, OpenOptions};
use std::io::{stdin, stdout, BufReader, BufWriter, Read, Write};
use std::sync::{Arc, Mutex};
use std::{env, fs};

/// Internal commands supported by shell
lazy_static! {
    static ref INTERNAL_COMMANDS: BTreeMap<String, ProgramContext> = {
        let mut table = BTreeMap::default();
        table.insert(String::from("message"), ProgramContext::from_function(None, "message", commands::message));
        table.insert(String::from("create_database"), ProgramContext::from_function(None, "create_database", commands::create_database));
        table.insert(String::from("use_database"), ProgramContext::from_function(None, "use_database", commands::use_database));
        table.insert(String::from("delete_database"), ProgramContext::from_function(None, "delete_database", commands::delete_database));
        table.insert(String::from("delete_table"), ProgramContext::from_function(None, "delete_table", commands::delete_table));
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
    variables: BTreeMap<String, Variable>,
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
            Term::Identifier { name, line } => Self::get_var(context.clone(), name.as_str(), *line),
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
            } => {
                if let (Operator::Set, Term::Identifier { name, line }) =
                    (operator, left.as_ref().unwrap().as_ref())
                {
                    let val = Self::evaluate_term(context.clone(), right.as_ref(), args)?;
                    Self::set_var(context.clone(), name.as_str(), val, *line)
                } else {
                    Self::operate(
                        operator.clone(),
                        Self::evaluate_term(context.clone(), left.as_ref().unwrap(), args)?,
                        Self::evaluate_term(context.clone(), right.as_ref(), args)?,
                        *line,
                    )
                }
            }
            Term::ProcedureCall {
                name,
                parameters,
                line,
            } => {
                let val = Self::evaluate_term(context.clone(), parameters.as_ref(), args)?;
                let params = match val {
                    Data::Array { prototype, value } => value
                        .map(|val| {
                            val.iter()
                                .map(|bx| bx.as_ref().clone())
                                .collect::<Vec<Data>>()
                        })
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
            /*Term::CommandLine {
                command,
                captured,
                line,
            } => {
                let program = Arc::new(Mutex::new(ProgramContext::from_command_line(
                    context.clone(),
                    substitute_command_vars(context.clone(), command.as_str(), Some(args), *line).as_str(),
                    *captured,
                    *line,
                    Some(args),
                )));
                match Self::evaluate(program, args) {
                    Ok(code) => Ok(code),
                    Err(_) => Ok(Data::Integer(Some(1))),
                }
            }*/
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
            Term::Table { name, body, line } => {
                if let Some(dbname) = context.lock().unwrap().active_database.as_ref() {
                    let program = ProgramContext::from_dismangled_script(
                        Some(context.clone()),
                        body.as_ref().unwrap().clone().as_ref().clone(),
                    );
                    Self::evaluate(program.clone(), &[])?;
                    let columns = program.lock().unwrap().variables.values().cloned().map(|var| database::Column {
                        id: data_store::create_id(),
                        name: var.name,
                        data_type: var.data,
                        nullable: var.nullable,
                        foreign_key: None,
                    }).collect::<Vec<_>>();
                    let table = database::Table {
                        id: data_store::create_id(),
                        name: name.clone(),
                        primary_key: None,
                        columns
                    };
                    data_store::create_table(dbname, table)?;
                    Ok(Data::Integer(Some(1)))
                } else {
                    Err(anyhow!("No database selected"))
                }
            }
            Term::Value { value, line } => match value {
                Data::String(Some(string)) => Ok(Data::String(Some(format_string(
                    context.clone(),
                    string,
                    *line,
                )))),
                _ => Ok(value.clone()),
            },
            Term::Variable { variable, line } => {
                let mut context_lock = context.lock().unwrap();
                if let None = context_lock.variables.get(variable.name.as_str()) {
                    context_lock
                        .variables
                        .insert(variable.name.clone(), variable.clone());
                    Ok(Data::Integer(Some(1)))
                } else {
                    Err(anyhow!(RuntimeError {
                        kind: RuntimeErrorKind::VariableAlreadyDeclared,
                        line: *line,
                    }))
                }
            }
            _ => Ok(Data::Integer(Some(0))),
        }
    }

    fn option_to_result<T>(opt: Option<T>, line: usize) -> anyhow::Result<T> {
        opt.ok_or(anyhow!(RuntimeError {
            kind: RuntimeErrorKind::InvalidOperator,
            line,
        }))
    }

    /// Applies an operator over two Datas
    fn operate(operator: Operator, left: Data, right: Data, line: usize) -> anyhow::Result<Data> {
        if let Operator::Yield = operator {
            match left {
                Data::Array { prototype, value } => {
                    if let Some(mut vec) = value.clone() {
                        vec.push(Box::new(right));
                        Ok(Data::Array {
                            prototype,
                            value: Some(vec),
                        })
                    } else {
                        Ok(Data::Array {
                            prototype,
                            value: Some(vec![Box::new(right)]),
                        })
                    }
                }
                left => Ok(Data::Array {
                    prototype: Box::new(right.clone()),
                    value: Some(vec![Box::new(left), Box::new(right)]),
                }),
            }
        } else if let Some(right) = Data::try_cast(&left, &right) {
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
                Err(anyhow!("The internal command is not an internal command, and pigs are flying."))
            }
        } else if let Ok(command) = ProgramContext::get_subcommand(context.clone(), command, line) {
            let program = command.clone();
            Self::evaluate(program, parameters)
        } else {
            Err(anyhow!("Invalid procedure"))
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

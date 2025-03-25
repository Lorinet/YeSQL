use crate::database::{Data, Table, Variable};
use anyhow::anyhow;
use fancy_regex::Regex;
use lazy_static::lazy_static;
use std::fmt::{Display, Formatter};
use std::iter::Peekable;

/// The type of the syntax error
#[derive(Debug, Copy, Clone)]
pub enum SyntaxErrorKind {
    ExpectedEndBlock,
    InvalidTerm,
}

/// Contains type and line of syntax error
#[derive(Debug, Copy, Clone)]
pub struct SyntaxError {
    kind: SyntaxErrorKind,
    line: usize,
}

impl Display for SyntaxError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self.kind {
            SyntaxErrorKind::ExpectedEndBlock => write!(f, "Expected '}}' at line {}", self.line),
            SyntaxErrorKind::InvalidTerm => write!(f, "Invalid term at line {}", self.line),
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Associativity {
    Left,
    Right,
}

/// Represents an operator in the context of a shell script
#[derive(Debug, Copy, Clone)]
pub enum Operator {
    Set,
    Equals,
    NotEquals,
    And,
    Or,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    BitwiseAnd,
    BitwiseOr,
    BitwiseXor,
    ShiftLeft,
    ShiftRight,
    Not,
    BitwiseNot,
    Yield,
}

impl TryFrom<&str> for Operator {
    type Error = SyntaxErrorKind;

    /// Returns appropriate variant of operator string
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "=" => Ok(Self::Set),
            "==" => Ok(Self::Equals),
            "!=" => Ok(Self::NotEquals),
            "&&" => Ok(Self::And),
            "||" => Ok(Self::Or),
            "<" => Ok(Self::Less),
            "<=" => Ok(Self::LessEqual),
            ">" => Ok(Self::Greater),
            ">=" => Ok(Self::GreaterEqual),
            "+" => Ok(Self::Add),
            "-" => Ok(Self::Subtract),
            "*" => Ok(Self::Multiply),
            "/" => Ok(Self::Divide),
            "%" => Ok(Self::Remainder),
            "&" => Ok(Self::BitwiseAnd),
            "|" => Ok(Self::BitwiseOr),
            "^" => Ok(Self::BitwiseXor),
            "<<" => Ok(Self::ShiftLeft),
            ">>" => Ok(Self::ShiftRight),
            "!" => Ok(Self::Not),
            "~" => Ok(Self::BitwiseNot),
            "," => Ok(Self::Yield),
            _ => Err(SyntaxErrorKind::InvalidTerm),
        }
    }
}

impl Operator {
    pub fn precedence(&self) -> u8 {
        match &self {
            Operator::Set => 12,
            Operator::Equals => 5,
            Operator::NotEquals => 5,
            Operator::And => 9,
            Operator::Or => 10,
            Operator::Less => 4,
            Operator::LessEqual => 4,
            Operator::Greater => 4,
            Operator::GreaterEqual => 4,
            Operator::Add => 2,
            Operator::Subtract => 2,
            Operator::Multiply => 1,
            Operator::Divide => 1,
            Operator::Remainder => 1,
            Operator::BitwiseAnd => 7,
            Operator::BitwiseOr => 8,
            Operator::BitwiseXor => 6,
            Operator::ShiftLeft => 3,
            Operator::ShiftRight => 3,
            Operator::Not => 0,
            Operator::BitwiseNot => 0,
            Operator::Yield => 11,
        }
    }

    pub fn associativity(&self) -> Associativity {
        match &self {
            Operator::Not => Associativity::Right,
            Operator::Set => Associativity::Right,
            _ => Associativity::Left,
        }
    }
}

/// Represents a keyword in shell script
#[derive(Debug, Copy, Clone)]
pub enum Keyword {
    If,
    But,
    Otherwise,
    While,
    Every,
    Command,
    Table,
}

impl TryFrom<&str> for Keyword {
    type Error = SyntaxErrorKind;

    /// Returns appropriate variant for keyword string
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "if" => Ok(Self::If),
            "but" => Ok(Self::But),
            "otherwise" => Ok(Self::Otherwise),
            "while" => Ok(Self::While),
            "every" => Ok(Self::Every),
            "command" => Ok(Self::Command),
            "table" => Ok(Self::Table),
            _ => Err(SyntaxErrorKind::InvalidTerm),
        }
    }
}

/// This recursive multiple variant data structure represents a tree, subtree or node of a shell script's logical composition, control flow and syntax
#[derive(Debug, Clone)]
pub enum Term {
    /// Default, essentially no inherent functionality
    None,
    /// A sequence of terms following one another, representing a link in an execution path
    Chain {
        term: Box<Term>,
        next: Box<Term>,
    },
    /// A value
    Value {
        value: Data,
        line: usize,
    },
    /// A variable
    Identifier {
        name: String,
        line: usize,
    },
    /// A shell command line
    CommandLine {
        command: String,
        captured: bool,
        line: usize,
    },
    /// An operator
    Operator {
        operator: Operator,
        line: usize,
    },
    /// A keyword
    Keyword {
        keyword: Keyword,
        line: usize,
    },
    /// A datatype
    DataType {
        datatype: Data,
        nullable: bool,
        line: usize,
    },
    /// A single-parameter operator expression
    SingleOperatorExpression {
        operator: Operator,
        term: Box<Term>,
        line: usize,
    },
    /// A double-parameter operator expression
    DoubleOperatorExpression {
        operator: Operator,
        left: Option<Box<Term>>,
        right: Box<Term>,
        line: usize,
    },
    /// An `if` expression containing condition term (if it evaluates to true or 0 …), an if true branch and an if false branch to be evaluated in their respective cases
    If {
        condition: Box<Term>,
        if_true: Option<Box<Term>>,
        otherwise: Option<Box<Term>>,
        line: usize,
    },
    /// A `but` expression, identical in structure to `if`, but distinctly existing for semantic analysis purposes
    But {
        condition: Box<Term>,
        if_true: Option<Box<Term>>,
        otherwise: Option<Box<Term>>,
        line: usize,
    },
    /// An `otherwise` expression containing term to be evaluated as an `if` or `but`'s false branch
    Otherwise {
        otherwise: Box<Term>,
        line: usize,
    },
    /// A `while` expression containing condition term (if it evaluates to true or 0 …), and a body term to be evaluated over and over again until condition evaluates to false
    While {
        condition: Box<Term>,
        body: Option<Box<Term>>,
        line: usize,
    },
    /// A `command` term containing the name of a defined subcommand and the term it evaluates to
    Command {
        name: String,
        body: Option<Box<Term>>,
        line: usize,
    },
    Variable {
        variable: Variable,
        line: usize,
    },
    Table {
        name: String,
        body: Option<Box<Term>>,
        line: usize,
    },
    Bracket {
        term: Box<Term>,
        line: usize,
    },
    ProcedureCall {
        name: String,
        parameters: Box<Term>,
        line: usize,
    },
}

impl Term {
    /// Replaces this term with another
    pub fn replace(&mut self, term: Term) {
        *self = term;
    }

    /// Recursively chains together every term yielded by an iterator into a sequence of chained `Term::Chain`'s storing the elements
    pub fn chain(iter: &mut impl Iterator<Item = Term>) -> Term {
        let term = iter.next();
        if let Some(term) = term {
            let next = Self::chain(iter);
            if let Term::None = &next {
                term
            } else {
                Term::Chain {
                    term: Box::new(term),
                    next: Box::new(next),
                }
            }
        } else {
            Term::None
        }
    }

    /// Maps a function unto subterms
    pub fn map(&self, func: impl Fn(&Term) -> Term) -> Term {
        match self {
            Term::None => self.clone(),
            Term::Chain { term, next } => Term::Chain {
                term: Box::new(func(term.as_ref())),
                next: Box::new(func(next.as_ref())),
            },
            Term::Value { .. } => self.clone(),
            Term::Identifier { .. } => self.clone(),
            Term::CommandLine { .. } => self.clone(),
            Term::Operator { .. } => self.clone(),
            Term::Keyword { .. } => self.clone(),
            Term::DataType { .. } => self.clone(),
            Term::SingleOperatorExpression {
                operator,
                term,
                line,
            } => Term::SingleOperatorExpression {
                operator: *operator,
                term: Box::new(func(term.as_ref())),
                line: *line,
            },
            Term::DoubleOperatorExpression {
                operator,
                left,
                right,
                line,
            } => Term::DoubleOperatorExpression {
                operator: *operator,
                left: left.clone().map(|bod| Box::new(func(bod.as_ref()))),
                right: Box::new(func(right.as_ref())),
                line: *line,
            },
            Term::If {
                condition,
                if_true,
                otherwise,
                line,
            } => Term::If {
                condition: Box::new(func(condition.as_ref())),
                if_true: if_true.clone().map(|bod| Box::new(func(bod.as_ref()))),
                otherwise: otherwise.clone().map(|bod| Box::new(func(bod.as_ref()))),
                line: *line,
            },
            Term::But {
                condition,
                if_true,
                otherwise,
                line,
            } => Term::But {
                condition: Box::new(func(condition.as_ref())),
                if_true: if_true.clone().map(|bod| Box::new(func(bod.as_ref()))),
                otherwise: otherwise.clone().map(|bod| Box::new(func(bod.as_ref()))),
                line: *line,
            },
            Term::Otherwise { otherwise, line } => Term::Otherwise {
                otherwise: Box::new(func(otherwise.as_ref())),
                line: *line,
            },
            Term::While {
                condition,
                body,
                line,
            } => Term::While {
                condition: Box::new(func(condition.as_ref())),
                body: body.clone().map(|bod| Box::new(func(bod.as_ref()))),
                line: *line,
            },
            Term::Command { name, body, line } => Term::Command {
                name: name.clone(),
                body: body.clone().map(|bod| Box::new(func(bod.as_ref()))),
                line: *line,
            },
            Term::Variable { .. } => self.clone(),
            Term::Table { name, body, line } => Term::Table {
                name: name.clone(),
                body: body.clone().map(|bod| Box::new(func(bod.as_ref()))),
                line: *line,
            },
            Term::Bracket { term, line } => Term::Bracket {
                term: Box::new(func(term.as_ref())),
                line: *line,
            },
            Term::ProcedureCall {
                name,
                parameters,
                line,
            } => Term::ProcedureCall {
                name: name.clone(),
                parameters: Box::new(func(parameters.as_ref())),
                line: *line,
            },
        }
    }
}

/// A unit of shell script source code
#[derive(Debug, Clone)]
pub enum CodeUnit {
    /// A simple line of code
    Line { code: String, line_number: usize },
    /// A block of code delimited by curly parentheses and preceded by a token identifying it
    Block {
        code: Box<CodeUnit>,
        block: Vec<CodeUnit>,
    },
}

impl CodeUnit {
    /// Adds a line or block of code to the end of this block
    fn add(&mut self, unit: CodeUnit) -> Option<&mut CodeUnit> {
        if let CodeUnit::Block { code, block } = self {
            block.push(unit);
            block.last_mut()
        } else {
            None
        }
    }
}

/// Represents a recursive structure of tokens grouped together in a particular way using brackets
#[derive(Debug, Clone)]
enum Group {
    Item(String),
    Bracket(Vec<Group>),
}

impl Group {
    /// Adds token to this paranthesis
    fn add(&mut self, par: Group) -> Option<&mut Group> {
        if let Group::Bracket(parent) = self {
            parent.push(par);
            parent.last_mut()
        } else {
            None
        }
    }
}

/// Dismangles full source code of a script to a term that can be evaluated
pub fn dismangle_script(code: &str) -> anyhow::Result<Term> {
    let code = String::from(code) + "\n";
    let mut chars = code.chars().filter(|ch| *ch != '\r').peekable();
    let mut line = 1;
    let code_tree = process_block(&mut chars, &mut line)?;
    let term_chain = process_code_tree(&code_tree)?;
    println!("RAW CODE TREE:\n{:#?}", term_chain);
    let program_logic_tree = substitute_terms(&term_chain)?;
    println!("BEFORE CLEANUP: {:#?}", program_logic_tree);
    let optimized_tree = substitute_redundant_logic(&program_logic_tree);
    println!("BEFORE: {:#?}", optimized_tree);
    let correct_tree = reshuffle_operators(&optimized_tree);
    println!("AFORE: {:#?}", correct_tree);
    Ok(correct_tree)
}

/// Recursively decomposes source code into code blocks delineated by curly parentheses
fn process_block(
    code: &mut Peekable<impl Iterator<Item = char>>,
    line_number: &mut usize,
) -> anyhow::Result<CodeUnit> {
    let is_root_block = *line_number == 1;
    let mut root_block = CodeUnit::Block {
        code: Box::new(CodeUnit::Line {
            code: String::new(),
            line_number: *line_number,
        }),
        block: vec![],
    };
    let mut current_line = String::new();

    let mut escaped = false;
    let mut in_string = false;
    let mut is_comment = false;
    loop {
        let character = code.next();
        if let Some(character) = character {
            if !escaped {
                if character == '"' {
                    in_string = !in_string;
                } else if character == '\\' && in_string {
                    escaped = true;
                }
            } else {
                escaped = false;
            }
            match character {
                '\n' | ';' => {
                    if current_line.trim().is_empty() {
                        current_line = String::new();
                        *line_number += 1;
                        continue;
                    }
                    root_block.add(CodeUnit::Line {
                        code: current_line.trim().to_string(),
                        line_number: *line_number,
                    });
                    current_line = String::new();
                    *line_number += 1;
                }
                '{' => {
                    let mut new_block = process_block(code, line_number)?;
                    if let CodeUnit::Block { code, block } = &mut new_block {
                        if let CodeUnit::Line { code, line_number } = code.as_mut() {
                            *code = current_line.trim().to_string();
                            current_line = String::new();
                        }
                    }
                    root_block.add(new_block);
                }
                '}' => {
                    return Ok(root_block);
                }
                '#' => {
                    if !in_string {
                        while let Some(nextchar) = code.peek() {
                            if *nextchar == '\n' {
                                break;
                            }
                            code.next();
                        }
                    }
                }
                _ => {
                    current_line.push(character);
                }
            }
        } else {
            if is_root_block {
                return Ok(root_block);
            } else {
                return Err(anyhow!(SyntaxError {
                    kind: SyntaxErrorKind::ExpectedEndBlock,
                    line: *line_number
                }));
            }
        }
    }
}

/// Identifies syntax of each line and block of code and builds an initial term tree representation of the code
fn process_code_tree(code_tree: &CodeUnit) -> anyhow::Result<Term> {
    match code_tree {
        CodeUnit::Block { code, block } => {
            let mut chainende = Vec::new();
            chainende.push(process_code_tree(code.as_ref())?);
            for unit in block {
                chainende.push(process_code_tree(unit)?);
            }
            let mut iter = chainende.into_iter();
            let chain = Term::chain(&mut iter);
            Ok(chain)
        }
        CodeUnit::Line { code, line_number } => dismangle_term(code.as_str(), *line_number),
    }
}

/// Processes a single line of code into a term
pub fn dismangle_term(code: &str, line: usize) -> anyhow::Result<Term> {
    let code = code.trim();
    let mut chars = code.chars().peekable();
    let group = dismangle_brackets(&mut chars)?;
    identify_items(&group, line)
}

/// Untangles and represents term structures grouped together using brackets into a usable structure, returning a `Group`
fn dismangle_brackets(iter: &mut Peekable<impl Iterator<Item = char>>) -> anyhow::Result<Group> {
    let mut root_parenthesis = Group::Bracket(Vec::new());
    let mut current_item = String::new();
    let mut in_string = false;
    let mut in_command = false;
    let mut escape = false;
    loop {
        let character = iter.next();
        if let Some(character) = character {
            if !in_command {
                let needs_unescape = escape;
                if (character.is_whitespace() || character == ',') && !in_string {
                    // process current item
                    let new = current_item.trim().to_string();
                    if !new.is_empty() {
                        root_parenthesis.add(Group::Item(new));
                    }
                    if character == ',' {
                        root_parenthesis.add(Group::Item(String::from(character)));
                    }
                    current_item = String::new();
                } else if character == '(' {
                    let new_par = dismangle_brackets(iter)?;
                    root_parenthesis.add(new_par);
                } else if character == ')' {
                    let new = current_item.trim().to_string();
                    if !new.is_empty() {
                        root_parenthesis.add(Group::Item(new));
                    }
                    return Ok(root_parenthesis);
                } else {
                    if character == '"' {
                        if !in_string {
                            in_string = true;
                        } else {
                            if !escape {
                                in_string = false;
                            } else {
                                escape = false;
                            }
                        }
                    } else if character == '\\' && in_string && !escape {
                        escape = true;
                        continue;
                    } else if character == '$' && !in_string {
                        in_command = true;
                    } else if (character == '!' || character == '~') && !in_string {
                        if let Some(nextchar) = iter.peek() {
                            if *nextchar != '=' {
                                root_parenthesis.add(Group::Item(character.to_string()));
                                continue;
                            }
                        }
                    }
                    if needs_unescape {
                        escape = false;
                    }
                    current_item.push(character);
                }
            } else {
                if character == '$' {
                    in_command = false;
                }
                current_item.push(character);
            }
        } else {
            let new = current_item.trim().to_string();
            if !new.is_empty() {
                root_parenthesis.add(Group::Item(new));
            }
            return Ok(root_parenthesis);
        }
    }
}

/// Identifies all terms in a bracket structure and stores them in a hierarchically structured `Term`
fn identify_items(group: &Group, line: usize) -> anyhow::Result<Term> {
    lazy_static! {
        static ref INTEGER: Regex =
            Regex::new("(?:(?<![\\w_&%$])-?([0-9]+)(?![\\w_&%$,]))").unwrap();
        static ref FLOAT: Regex =
            Regex::new("(?:(?<![\\w_&%$])-?([0-9]+)\\.([0-9]+)(?![\\w_&%$]))").unwrap();
        static ref STRING: Regex = Regex::new("\"((?:\\\\\\\"|[^\"])*)\"").unwrap();
        static ref VARIABLE: Regex = Regex::new("(?:\\s*([\\w\\d_]+)\\s*)").unwrap();
        static ref OPERATOR: Regex = Regex::new(
            "(?:\\s*(==|=|&&|\\|\\||<<|>>|!=|<=|<|>=|>|\\+|\\-|\\*|\\/|%|&|\\||\\^|!|~|,)?\\s*)"
        )
        .unwrap();
        static ref KEYWORD: Regex =
            Regex::new("(?:(?<![\\w_&%$])(if|but|otherwise|while|table|command)(?![\\w_&%$]))")
                .unwrap();
        static ref DATATYPE: Regex = Regex::new(
            "(?:(?<![\\w_&%$])(integer|float|boolean|string|datetime)(\\(\\))?\\??(?![\\w_&%$]))"
        )
        .unwrap();
        static ref BOOLEAN: Regex =
            Regex::new("(?:(?<![\\w_&%$])(true|false)(?![\\w_&%$]))").unwrap();
        static ref COMMAND: Regex = Regex::new("\\s*\\$([^$]*)\\$*\\s*").unwrap();
    }
    match group {
        Group::Bracket(items) => {
            let mut chainende = Vec::new();
            for unit in items {
                chainende.push(identify_items(&unit, line)?);
            }
            let mut iter = chainende.into_iter();
            let chain = Term::chain(&mut iter);
            Ok(Term::Bracket {
                term: Box::new(chain),
                line,
            })
        }
        Group::Item(item) => {
            let float_match = FLOAT.captures(item.as_str())?;
            let integer_match = INTEGER.captures(item.as_str())?;
            let string_match = STRING.captures(item.as_str())?;
            let identifier_match = VARIABLE.captures(item.as_str())?;
            let operator_match = OPERATOR.captures(item.as_str())?;
            let keyword_match = KEYWORD.captures(item.as_str())?;
            let datatype_match = DATATYPE.captures(item.as_str())?;
            let boolean_match = BOOLEAN.captures(item.as_str())?;
            let command_match = COMMAND.captures(item.as_str())?;
            if let Some(command) = command_match {
                let command = command[0].strip_prefix("$").unwrap().to_string();
                let command = command
                    .strip_suffix("$")
                    .unwrap_or(command.as_str())
                    .trim()
                    .to_string();
                let mut captured = false;
                let command = if let Some(cmd) = command.strip_prefix("#") {
                    captured = true;
                    cmd.trim().to_string()
                } else {
                    command
                };
                Ok(Term::CommandLine {
                    command,
                    captured,
                    line,
                })
            } else if let Some(keyword) = keyword_match {
                Ok(Term::Keyword {
                    keyword: Keyword::try_from(&keyword[0])
                        .map_err(|err| anyhow!(SyntaxError { kind: err, line }))?,
                    line,
                })
            } else if let Some(datatype) = datatype_match {
                let mut nullable = false;
                let dtp = if datatype[0].ends_with('?') {
                    nullable = true;
                    &datatype[0][..datatype[0].len() - 1]
                } else {
                    &datatype[0]
                };
                Ok(Term::DataType {
                    datatype: Data::try_from(dtp)
                        .map_err(|err| anyhow!(SyntaxError { kind: err, line }))?,
                    nullable,
                    line,
                })
            } else if let Some(string) = string_match {
                Ok(Term::Value {
                    value: Data::String(Some((&string[0][1..string[0].len() - 1]).to_string())),
                    line,
                })
            } else if let Some(float) = float_match {
                Ok(Term::Value {
                    value: Data::Float(Some(float[0].parse::<f64>()?)),
                    line,
                })
            } else if let Some(integer) = integer_match {
                Ok(Term::Value {
                    value: Data::Integer(Some(integer[0].parse::<i64>()?)),
                    line,
                })
            } else if let Some(boolean) = boolean_match {
                Ok(Term::Value {
                    value: Data::Boolean(Some(boolean[0].trim().parse::<bool>()?)),
                    line,
                })
            } else if let Some(variable) = identifier_match {
                Ok(Term::Identifier {
                    name: variable[0].to_string(),
                    line,
                })
            } else if let Some(operator) = operator_match {
                Ok(Term::Operator {
                    operator: Operator::try_from(&operator[0])
                        .map_err(|err| anyhow!(SyntaxError { kind: err, line }))?,
                    line,
                })
            } else {
                Err(anyhow!(SyntaxError {
                    kind: SyntaxErrorKind::InvalidTerm,
                    line,
                }))
            }
        }
    }
}

fn unbracket_term(term: &Term) -> Term {
    let mut inner = term;
    while let Term::Bracket { term, .. } = inner {
        inner = term.as_ref();
    }
    inner.clone()
}

/// Recursively identifies relations between syntax unit terms and substitutes them with their combined functional equiuvalemts
fn substitute_terms(term: &Term) -> anyhow::Result<Term> {
    let mut output = Ok(Term::None);
    if let Term::Bracket { term, line } = term {
        output = Ok(Term::Bracket {
            term: Box::new(substitute_terms(term)?),
            line: *line,
        })
    } else if let Term::Chain { term, next } = term {
        let new_term = substitute_terms(term.as_ref())?;
        match &unbracket_term(&new_term) {
            Term::Operator { operator, line } => match operator {
                Operator::Not | Operator::BitwiseNot => {
                    output = Ok(Term::SingleOperatorExpression {
                        operator: *operator,
                        term: Box::new(substitute_terms(next)?),
                        line: *line,
                    })
                }
                _ => {
                    output = Ok(Term::DoubleOperatorExpression {
                        operator: *operator,
                        left: None,
                        right: Box::new(substitute_terms(next)?),
                        line: *line,
                    });
                }
            },
            Term::Keyword { keyword, line } => match keyword {
                Keyword::If => {
                    output = Ok(Term::If {
                        condition: Box::new(substitute_terms(next)?),
                        if_true: None,
                        otherwise: None,
                        line: *line,
                    });
                }
                Keyword::But => {
                    output = Ok(Term::But {
                        condition: Box::new(substitute_terms(next)?),
                        if_true: None,
                        otherwise: None,
                        line: *line,
                    });
                }
                Keyword::Otherwise => {
                    output = Ok(Term::Otherwise {
                        otherwise: Box::new(substitute_terms(next)?),
                        line: *line,
                    });
                }
                Keyword::Command => {
                    output = Ok(Term::Command {
                        name: match substitute_terms(next)? {
                            Term::Identifier { name, line } => name,
                            _ => {
                                return Err(anyhow!(SyntaxError {
                                    kind: SyntaxErrorKind::InvalidTerm,
                                    line: *line,
                                }))
                            }
                        },
                        body: None,
                        line: *line,
                    })
                }
                Keyword::While => {
                    output = Ok(Term::While {
                        condition: Box::new(substitute_terms(next)?),
                        body: None,
                        line: *line,
                    })
                }
                Keyword::Table => {
                    output = Ok(Term::Table {
                        name: match substitute_terms(next)? {
                            Term::Identifier { name, line } => name,
                            _ => {
                                return Err(anyhow!(SyntaxError {
                                    kind: SyntaxErrorKind::InvalidTerm,
                                    line: *line,
                                }))
                            }
                        },
                        body: None,
                        line: *line,
                    })
                    /*
                    if let Term::Chain { term, next } = substitute_terms(next)? {
                        if let Term::Identifier { name, line } = term.as_ref() {
                            Ok(Term::Table {
                                name: name.clone(),
                                body: next,
                                line: *line,
                            })
                        } else {
                            return Err(anyhow!(SyntaxError {
                                kind: SyntaxErrorKind::InvalidTerm,
                                line: *line,
                            }));
                        }
                    } else {
                        return Err(anyhow!(SyntaxError {
                            kind: SyntaxErrorKind::InvalidTerm,
                            line: *line,
                        }));
                    }
                    */
                }
                _ => {
                    output = Err(anyhow!(SyntaxError {
                        line: 0,
                        kind: SyntaxErrorKind::InvalidTerm,
                    }));
                }
            },
            Term::DataType {
                datatype,
                nullable,
                line,
            } => {
                output = Ok(match substitute_terms(next)? {
                    Term::Identifier {
                        name,
                        line: next_line,
                    } => Term::Variable {
                        variable: Variable {
                            name,
                            data: datatype.clone(),
                            nullable: *nullable,
                        },
                        line: *line,
                    },
                    Term::DoubleOperatorExpression {
                        operator,
                        left,
                        right,
                        line: op_line,
                    } => match left.unwrap().as_ref().clone() {
                        Term::Identifier {
                            name,
                            line: ident_line,
                        } => Term::Chain {
                            term: Box::new(Term::Variable {
                                variable: Variable {
                                    name: name.clone(),
                                    data: datatype.clone(),
                                    nullable: *nullable,
                                },
                                line: *line,
                            }),
                            next: Box::new(Term::DoubleOperatorExpression {
                                operator,
                                left: Some(Box::new(Term::Identifier {
                                    name: name.clone(),
                                    line: ident_line,
                                })),
                                right,
                                line: op_line,
                            }),
                        },
                        _ => {
                            return Err(anyhow!(SyntaxError {
                                kind: SyntaxErrorKind::InvalidTerm,
                                line: op_line,
                            }))
                        }
                    },
                    _ => {
                        return Err(anyhow!(SyntaxError {
                            kind: SyntaxErrorKind::InvalidTerm,
                            line: *line,
                        }))
                    }
                });
            }
            Term::If {
                condition,
                line,
                if_true: None,
                otherwise: None,
            } => {
                output = Ok(Term::If {
                    condition: condition.clone(),
                    if_true: Some(Box::new(substitute_terms(next.as_ref())?)),
                    otherwise: None,
                    line: *line,
                });
            }
            Term::But {
                condition,
                line,
                if_true: None,
                otherwise: None,
            } => {
                output = Ok(Term::But {
                    condition: condition.clone(),
                    if_true: Some(Box::new(substitute_terms(next.as_ref())?)),
                    otherwise: None,
                    line: *line,
                });
            }
            Term::While {
                condition,
                line,
                body: None,
            } => {
                output = Ok(Term::While {
                    condition: condition.clone(),
                    body: Some(Box::new(substitute_terms(next.as_ref())?)),
                    line: *line,
                });
            }
            Term::Command {
                name,
                line,
                body: None,
            } => {
                output = Ok(Term::Command {
                    name: name.clone(),
                    body: Some(Box::new(substitute_terms(next.as_ref())?)),
                    line: *line,
                });
            }
            Term::Table {
                name,
                line,
                body: None,
            } => {
                output = Ok(Term::Table {
                    name: name.clone(),
                    body: Some(Box::new(substitute_terms(next.as_ref())?)),
                    line: *line,
                })
            }
            new_term_unbracket => {
                if let Term::Identifier {
                    name: procedure_name,
                    line,
                } = new_term_unbracket
                {
                    let new_next = substitute_terms(next)?;
                    let call_or_not = match &new_next {
                        Term::Identifier { .. } | Term::Value { .. } | Term::Bracket { .. } => {
                            Some(Term::ProcedureCall {
                                name: procedure_name.clone(),
                                parameters: Box::new(new_next),
                                line: *line,
                            })
                        }
                        Term::DoubleOperatorExpression {
                            operator,
                            left: Some(left),
                            right,
                            line: op_line,
                        } => {
                            let op_left = left.as_ref().clone();
                            Some(match &op_left {
                                Term::Identifier { .. }
                                | Term::Value { .. }
                                | Term::Bracket { .. } => Term::DoubleOperatorExpression {
                                    left: Some(Box::new(Term::ProcedureCall {
                                        name: procedure_name.clone(),
                                        parameters: Box::new(op_left),
                                        line: *line,
                                    })),
                                    operator: operator.clone(),
                                    right: right.clone(),
                                    line: *op_line,
                                },
                                _ => {
                                    return Err(anyhow!(SyntaxError {
                                        kind: SyntaxErrorKind::InvalidTerm,
                                        line: *op_line,
                                    }))
                                }
                            })
                        }
                        _ => None,
                    };
                    if let Some(call_or_not) = call_or_not {
                        return Ok(call_or_not);
                    }
                }
                let new_next = substitute_terms(next.as_ref())?;
                match new_next {
                    Term::DoubleOperatorExpression {
                        operator,
                        right,
                        left: None,
                        line,
                    } => {
                        output = Ok(Term::DoubleOperatorExpression {
                            operator,
                            left: Some(Box::new(new_term)),
                            right,
                            line,
                        });
                    }
                    Term::But {
                        condition: cond_but,
                        if_true: but_true,
                        otherwise: but_other,
                        line: but_line,
                    } => {
                        if let Term::If {
                            condition: cond_if,
                            if_true,
                            otherwise: if_other,
                            line: if_line,
                        } = new_term
                        {
                            output = Ok(Term::If {
                                condition: cond_if,
                                if_true,
                                otherwise: Some(Box::new(Term::But {
                                    condition: cond_but,
                                    if_true: but_true,
                                    otherwise: but_other,
                                    line: but_line,
                                })),
                                line: if_line,
                            });
                        } else if let Term::But {
                            condition: prev_cond_but,
                            if_true: prev_but_true,
                            otherwise: prev_other,
                            line: prev_line,
                        } = new_term
                        {
                            output = Ok(Term::But {
                                condition: prev_cond_but,
                                if_true: prev_but_true,
                                otherwise: Some(Box::new(Term::But {
                                    condition: cond_but,
                                    if_true: but_true,
                                    otherwise: but_other,
                                    line: but_line,
                                })),
                                line: prev_line,
                            });
                        } else {
                            output = Err(anyhow!(SyntaxError {
                                line: 0,
                                kind: SyntaxErrorKind::InvalidTerm,
                            }));
                        }
                    }
                    Term::Otherwise { otherwise, line: _ } => {
                        if let Term::If {
                            condition,
                            if_true,
                            otherwise: _,
                            line: if_line,
                        } = new_term
                        {
                            output = Ok(Term::If {
                                condition,
                                if_true,
                                otherwise: Some(otherwise),
                                line: if_line,
                            });
                        } else if let Term::But {
                            condition,
                            if_true,
                            otherwise: _,
                            line,
                        } = new_term
                        {
                            output = Ok(Term::But {
                                condition,
                                if_true,
                                otherwise: Some(otherwise),
                                line,
                            });
                        } else {
                            output = Err(anyhow!(SyntaxError {
                                line: 0,
                                kind: SyntaxErrorKind::InvalidTerm,
                            }));
                        }
                    }
                    Term::Chain {
                        term: this,
                        next: after,
                    } => {
                        output = Ok(Term::Chain {
                            term: Box::new(substitute_terms(&Term::Chain {
                                term: Box::new(new_term),
                                next: this.clone(),
                            })?),
                            next: after,
                        });
                    }
                    _ => {
                        output = Ok(Term::Chain {
                            term: Box::new(new_term),
                            next: Box::new(new_next),
                        });
                    }
                }
            }
        }
    } else {
        output = Ok(term.clone());
    };
    output
}

/// Strips the code tree of `None` terms and redundant semantic equivalents used as markers in code structuring and term substitutuion
fn substitute_redundant_logic(term: &Term) -> Term {
    match term {
        Term::Bracket { term: inner, line } => {
            if let Term::DoubleOperatorExpression { .. } = inner.as_ref() {
                Term::Bracket {
                    term: Box::new(substitute_redundant_logic(inner)),
                    line: *line,
                }
            } else if let Term::None = inner.as_ref() {
                Term::None
            } else {
                substitute_redundant_logic(inner)
            }
        }
        Term::Chain { term, next } => {
            let new_term = substitute_redundant_logic(term.as_ref());
            let new_next = substitute_redundant_logic(next.as_ref());
            if let Term::None = new_term {
                new_next
            } else {
                Term::Chain {
                    term: Box::new(new_term),
                    next: Box::new(new_next),
                }
            }
        }
        Term::But {
            condition,
            if_true,
            otherwise,
            line,
        } => Term::If {
            condition: Box::new(substitute_redundant_logic(condition.as_ref())),
            if_true: if_true
                .clone()
                .map(|opt| Box::new(substitute_redundant_logic(opt.as_ref()))),
            otherwise: otherwise
                .as_ref()
                .map(|otherwise| Box::new(substitute_redundant_logic(otherwise.as_ref()))),
            line: *line,
        },
        term => term.map(|t| substitute_redundant_logic(t)),
    }
}

fn rotate_left(top: &Term, right: &Term) -> Term {
    if let Term::DoubleOperatorExpression {
        operator: top_operator,
        left: top_left,
        right: top_right,
        line: top_line,
    } = top
    {
        if let Term::DoubleOperatorExpression {
            operator: right_operator,
            left: right_left,
            right: right_right,
            line: right_line,
        } = right
        {
            return Term::DoubleOperatorExpression {
                operator: right_operator.clone(),
                left: Some(Box::new(Term::DoubleOperatorExpression {
                    operator: top_operator.clone(),
                    left: top_left.clone(),
                    right: right_left.as_ref().unwrap().clone(),
                    line: *top_line,
                })),
                right: Box::new(right_right.as_ref().clone()),
                line: *right_line,
            };
        }
    }
    top.clone()
}

fn reshuffle_operators(term: &Term) -> Term {
    match &term {
        Term::DoubleOperatorExpression { .. } => {
            let mut me_now = term.clone();
            loop {
                if let Term::DoubleOperatorExpression {
                    operator: my_op,
                    left: my_left,
                    right: my_right,
                    line: my_line,
                } = &me_now
                {
                    if let Term::DoubleOperatorExpression {
                        operator: my_right_op,
                        ..
                    } = my_right.as_ref()
                    {
                        if my_op.precedence() < my_right_op.precedence() {
                            me_now = rotate_left(&me_now, my_right.as_ref());
                        } else if my_op.precedence() == my_right_op.precedence()
                            && my_op.associativity() == Associativity::Left
                        {
                            me_now = rotate_left(&me_now, my_right.as_ref());
                        } else {
                            me_now = Term::DoubleOperatorExpression {
                                left: Some(Box::new(reshuffle_operators(
                                    my_left.as_ref().unwrap().as_ref(),
                                ))),
                                right: Box::new(reshuffle_operators(my_right.as_ref())),
                                operator: *my_op,
                                line: *my_line,
                            };
                            break;
                        }
                    } else {
                        me_now = Term::DoubleOperatorExpression {
                            left: Some(Box::new(reshuffle_operators(
                                my_left.as_ref().unwrap().as_ref(),
                            ))),
                            right: Box::new(reshuffle_operators(my_right.as_ref())),
                            operator: *my_op,
                            line: *my_line,
                        };
                        break;
                    }
                }
            }
            me_now
        }
        term => term.map(|term| reshuffle_operators(term)),
    }
}

use crate::database::data::Data::Procedure;
use crate::database::data::{Data, Attributes, Variable};
use anyhow::anyhow;
use fancy_regex::Regex;
use lazy_static::lazy_static;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::iter::Peekable;
use std::ops::{Index, IndexMut};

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
#[derive(Serialize, Deserialize, Debug, Copy, Clone)]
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
    Stream,
    Associate,
    Bind,
    Apply,
    Delegate,
    Checkpoint,
    Sequence,
    Glue,
}

impl PartialEq for Operator {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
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
            ">>=" => Ok(Self::Stream),
            ":" => Ok(Self::Associate),
            "->" => Ok(Self::Bind),
            "$" => Ok(Self::Apply),
            "\\$" => Ok(Self::Delegate),
            "/!\\" => Ok(Self::Checkpoint),
            ">>>" => Ok(Self::Sequence),
            "++" => Ok(Self::Glue),
            _ => Err(SyntaxErrorKind::InvalidTerm),
        }
    }
}

impl Operator {
    pub fn precedence(&self) -> u8 {
        match &self {
            Operator::Set => 14,
            Operator::Associate => 15,
            Operator::Stream => 16,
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
            Operator::Yield => 18,
            Operator::Bind => 13,
            Operator::Apply => 12,
            Operator::Delegate => 0,
            Operator::Checkpoint => 11,
            Operator::Sequence => 18,
            Operator::Glue => 17,
        }
    }

    pub fn associativity(&self) -> Associativity {
        match &self {
            Operator::Not => Associativity::Right,
            Operator::Delegate => Associativity::Right,
            Operator::Set => Associativity::Right,
            Operator::Yield => Associativity::Right,
            Operator::Glue => Associativity::Right,
            Operator::Associate => Associativity::Right,
            Operator::Bind => Associativity::Right,
            Operator::Apply => Associativity::Right,
            Operator::Sequence => Associativity::Right,
            _ => Associativity::Left,
        }
    }
}

/// Represents a keyword in shell script
#[derive(Serialize, Deserialize, Debug, Copy, Clone)]
pub enum Keyword {
    If,
    But,
    Otherwise,
    While,
    Every,
    Command,
}

impl PartialEq for Keyword {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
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
            _ => Err(SyntaxErrorKind::InvalidTerm),
        }
    }
}

/// This recursive multiple variant data structure represents a tree, subtree or node of a shell script's logical composition, control flow and syntax
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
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
        is_but: bool,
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
    Bracket {
        term: Box<Term>,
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
                is_but,
                line,
            } => Term::If {
                condition: Box::new(func(condition.as_ref())),
                if_true: if_true.clone().map(|bod| Box::new(func(bod.as_ref()))),
                otherwise: otherwise.clone().map(|bod| Box::new(func(bod.as_ref()))),
                is_but: *is_but,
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
            Term::Bracket { term, line } => Term::Bracket {
                term: Box::new(func(term.as_ref())),
                line: *line,
            },
        }
    }
}

/// A unit of shell script source code
#[derive(Debug, Clone)]
pub struct CodeWord {
    word: String,
    line_number: usize,
}

/// Represents a recursive structure of tokens grouped together in a particular way using brackets
#[derive(Debug, Clone)]
enum Group<T> {
    Item {
        processed: bool,
        item: T,
    },
    Bracket {
        processed: bool,
        items: Vec<Group<T>>,
    },
}

impl<T> Group<T>
where
    T: Clone,
{
    /// Adds token to this paranthesis
    fn add(&mut self, par: Group<T>) {
        match self {
            Group::Bracket { processed, items } => {
                items.push(par);
            }
            Group::Item { processed, item } => {
                *self = Group::Bracket {
                    processed: false,
                    items: vec![self.clone(), par],
                }
            }
        }
    }

    fn get(&self, index: usize) -> Option<&Group<T>> {
        match (self, index) {
            (Group::Item { .. }, 0) => Some(self),
            (Group::Bracket { processed, items }, index) => {
                if index < items.len() {
                    Some(&items[index])
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn is_processed(&self) -> bool {
        match self {
            Group::Item { processed, .. } | Group::Bracket { processed, .. } => *processed,
        }
    }

    fn set_processed(&mut self) {
        match self {
            Group::Item { processed, item } => *processed = true,
            Group::Bracket { processed, items } => *processed = true,
        }
    }
}

impl<T> Index<usize> for Group<T> {
    type Output = Group<T>;
    fn index(&self, index: usize) -> &Self::Output {
        match (self, index) {
            (Group::Item { .. }, 0) => self,
            (Group::Bracket { processed, items }, index) => &items[index],
            _ => panic!("Index out of bounds"),
        }
    }
}

impl<T> IndexMut<usize> for Group<T> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        let is_item = match (&*self, index) {
            (Group::Item { .. }, 0) => true,
            (Group::Bracket { processed, items }, index) => false,
            _ => panic!("Index out of bounds"),
        };
        if is_item {
            self
        } else {
            if let Self::Bracket { items, .. } = self {
                &mut items[index]
            } else {
                panic!("Go take a nap or something");
            }
        }
    }
}

/// Dismangles full source code of a script to a term that can be evaluated
pub fn dismangle_script(code: &str) -> anyhow::Result<Term> {
    let code = String::from(code) + "\n";
    let mut chars = code.chars().filter(|ch| *ch != '\r').peekable();
    let mut line = 1;
    let code_tree = process_lines(&mut chars, &mut line)?;
    //println!("BLOCKS: {:#?}", code_tree);
    /*println!(
        "RAW CODE: {}",
        code_tree
            .iter()
            .map(|word| word.word.clone())
            .collect::<Vec<String>>()
            .join(" ")
    );*/
    let mut term_chain = dismangle_term(&code_tree)?;
    let program_logic_tree = substitute_terms(&mut term_chain, 0)?.unwrap();
    //println!("RAW CODE TREE: {:#?}", program_logic_tree);
    //println!("PASS");
    let optimized_tree = substitute_redundant_logic(&program_logic_tree);
    //println!("OPTIMIZED");
    let correct_tree = reshuffle_operators(&optimized_tree);
    //println!("CONVERT");
    //println!("CODE: {:#?}", correct_tree);
    Ok(correct_tree)
}

/// Recursively decomposes source code into code blocks delineated by curly parentheses
fn process_lines(
    code: &mut Peekable<impl Iterator<Item = char>>,
    line_number: &mut usize,
) -> anyhow::Result<Vec<CodeWord>> {
    let mut result = vec![];
    let mut escaped = false;
    let mut in_string = false;
    let mut in_do = 0;
    let mut current_word = String::new();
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
            if !in_string {
                if character == '\n' || character.is_whitespace() {
                    if !current_word.trim().is_empty() {
                        result.push(CodeWord {
                            word: current_word.trim().to_string(),
                            line_number: *line_number,
                        });
                    }
                    if character == '\n' {
                        *line_number += 1;
                        if in_do > 0 {
                            result.push(CodeWord {
                                word: ")".to_string(),
                                line_number: *line_number,
                            });
                            result.push(CodeWord {
                                word: ">>>".to_string(),
                                line_number: *line_number,
                            });
                            result.push(CodeWord {
                                word: "(".to_string(),
                                line_number: *line_number,
                            });
                        }
                    }
                    current_word = String::new();
                    continue;
                } else if character == '#' {
                    while let Some(nextchar) = code.peek() {
                        if *nextchar == '\n' {
                            break;
                        }
                        code.next();
                    }
                    *line_number += 1;
                    continue;
                } else if character == '('
                    || character == ')'
                    || character == ','
                    || character == ':'
                    || (character == '!' && current_word.chars().last() != Some('/'))
                    || character == '~'
                {
                    if !current_word.trim().is_empty() {
                        result.push(CodeWord {
                            word: current_word.trim().to_string(),
                            line_number: *line_number,
                        });
                    }
                    current_word = String::new();
                    result.push(CodeWord {
                        word: character.to_string(),
                        line_number: *line_number,
                    });
                    continue;
                } else if character == '[' {
                    in_do += 1;
                    result.push(CodeWord {
                        word: "(".to_string(),
                        line_number: *line_number,
                    });
                    result.push(CodeWord {
                        word: "(".to_string(),
                        line_number: *line_number,
                    });
                    continue;
                } else if character == ']' {
                    if in_do > 0 {
                        in_do -= 1;
                        let last_3 = &result[result.len() - 2..];
                        if last_3[1].word == "(" && last_3[0].word == ">>>" {
                            result.pop();
                            result.pop();
                        }
                        result.push(CodeWord {
                            word: ")".to_string(),
                            line_number: *line_number,
                        });
                        continue;
                    }
                    return Err(anyhow!("Unexpected end of do block"));
                }
            }
            current_word.push(character);
        } else {
            return Ok(result);
        }
    }
}

/// Processes a single line of code into a term
pub fn dismangle_term(code: &[CodeWord]) -> anyhow::Result<Group<Term>> {
    let mut chars = code.into_iter().cloned().peekable();
    let group = dismangle_brackets(&mut chars)?;
    identify_items(&group)
}

/// Untangles and represents term structures grouped together using brackets into a usable structure, returning a `Group`
fn dismangle_brackets(
    iter: &mut Peekable<impl Iterator<Item = CodeWord>>,
) -> anyhow::Result<Group<CodeWord>> {
    let mut root_parenthesis = Group::Bracket {
        processed: false,
        items: Vec::new(),
    };
    while let Some(word) = iter.next() {
        if word.word == "(" {
            let new_par = dismangle_brackets(iter)?;
            root_parenthesis.add(new_par);
        } else if word.word == ")" {
            return Ok(root_parenthesis);
        } else {
            root_parenthesis.add(Group::Item {
                processed: false,
                item: word,
            });
        }
    }
    Ok(root_parenthesis)
}

/// Identifies all terms in a bracket structure and stores them in a hierarchically structured `Term`
fn identify_items(group: &Group<CodeWord>) -> anyhow::Result<Group<Term>> {
    lazy_static! {
        static ref INTEGER: Regex =
            Regex::new("(?:(?<![\\w_&%$])-?([0-9]+)(?![\\w_&%$,]))").unwrap();
        static ref FLOAT: Regex =
            Regex::new("(?:(?<![\\w_&%$])-?([0-9]+)\\.([0-9]+)(?![\\w_&%$]))").unwrap();
        static ref STRING: Regex = Regex::new("\"((?:\\\\\\\"|[^\"])*)\"").unwrap();
        static ref VARIABLE: Regex = Regex::new("(?:\\s*([\\w\\d_]+)\\s*)").unwrap();
        static ref OPERATOR: Regex = Regex::new(
            "(?:\\s*(\\+\\+|>>>|\\/!\\\\|\\\\\\$|\\$|->|:|>>=|==|=|&&|\\|\\||<<|>>|!=|<=|<|>=|>|\\+|\\-|\\*|\\/|%|&|\\||\\^|!|~|,)?\\s*)"
        )
        .unwrap();
        static ref KEYWORD: Regex =
            Regex::new("(?:(?<![\\w_&%$])(if|but|otherwise|while|table|command)(?![\\w_&%$]))")
                .unwrap();
        static ref DATATYPE: Regex = Regex::new(
            "(?:(?<![\\w_&%$])(integer|float|boolean|string|datetime|list|map|procedure)\\??(?![\\w_&%$]))"
        )
        .unwrap();
        static ref LOGICAL: Regex =
            Regex::new("(?:(?<![\\w_&%$])(yes|no)(?![\\w_&%$]))").unwrap();
    }
    match group {
        Group::Bracket { items, .. } => {
            let mut chainende = Vec::new();
            for unit in items {
                chainende.push(identify_items(&unit)?);
            }
            Ok(Group::Bracket {
                processed: false,
                items: chainende,
            })
        }
        Group::Item { item, .. } => {
            let line = item.line_number;
            let item = item.word.as_str();
            let float_match = FLOAT.captures(item)?;
            let integer_match = INTEGER.captures(item)?;
            let string_match = STRING.captures(item)?;
            let identifier_match = VARIABLE.captures(item)?;
            let operator_match = OPERATOR.captures(item)?;
            let keyword_match = KEYWORD.captures(item)?;
            let datatype_match = DATATYPE.captures(item)?;
            let boolean_match = LOGICAL.captures(item)?;

            let term = if let Some(keyword) = keyword_match {
                Term::Keyword {
                    keyword: Keyword::try_from(&keyword[0])
                        .map_err(|err| anyhow!(SyntaxError { kind: err, line }))?,
                    line,
                }
            } else if let Some(datatype) = datatype_match {
                let mut nullable = false;
                let dtp = if datatype[0].ends_with('?') {
                    nullable = true;
                    &datatype[0][..datatype[0].len() - 1]
                } else {
                    &datatype[0]
                };
                Term::DataType {
                    datatype: Data::try_from(dtp)
                        .map_err(|err| anyhow!(SyntaxError { kind: err, line }))?,
                    nullable,
                    line,
                }
            } else if let Some(string) = string_match {
                Term::Value {
                    value: Data::String(Some((&string[0][1..string[0].len() - 1]).to_string())),
                    line,
                }
            } else if let Some(float) = float_match {
                Term::Value {
                    value: Data::Float(Some(float[0].parse::<f64>()?)),
                    line,
                }
            } else if let Some(integer) = integer_match {
                Term::Value {
                    value: Data::Integer(Some(integer[0].parse::<i64>()?)),
                    line,
                }
            } else if let Some(boolean) = boolean_match {
                Term::Value {
                    value: Data::Logical(Some(
                        boolean[0]
                            .trim()
                            .replace("yes", "true")
                            .replace("no", "false")
                            .parse::<bool>()?,
                    )),
                    line,
                }
            } else if let Some(variable) = identifier_match {
                Term::Identifier {
                    name: variable[0].to_string(),
                    line,
                }
            } else if let Some(operator) = operator_match {
                Term::Operator {
                    operator: Operator::try_from(&operator[0])
                        .map_err(|err| anyhow!(SyntaxError { kind: err, line }))?,
                    line,
                }
            } else {
                return Err(anyhow!(SyntaxError {
                    kind: SyntaxErrorKind::InvalidTerm,
                    line,
                }));
            };
            Ok(Group::Item {
                processed: false,
                item: term,
            })
        }
    }
}

pub fn unbracket_term(term: &Term) -> Term {
    let mut inner = term;
    while let Term::Bracket { term, .. } = inner {
        inner = term.as_ref();
    }
    inner.clone()
}

fn substitute_terms(group: &mut Group<Term>, index: usize) -> anyhow::Result<Option<Term>> {
    // Take out first
    if group.get(index).is_none() || group[index].is_processed() {
        return Ok(None);
    }
    let first = match group[index].clone() {
        Group::Item { processed: false, item } => {
            group[index].set_processed();
            item
        },
        Group::Bracket { processed: false, items } => match substitute_terms(&mut group[index], 0)? {
            Some(term) => Term::Bracket {
                term: Box::new(term),
                line: 666,
            },
            None => Term::None,
        },
        _ => return Ok(None),
    };
    let second = substitute_terms(group, index + 1)?;
    let third = substitute_terms(group, index + 2)?;
    let fourth = substitute_terms(group, index + 3)?;
    //let third = substitute_terms_2(group, index + 2)?;
    let output = match &first {
        Term::Identifier { name, line } => match second {
            Some(Term::DoubleOperatorExpression {
                operator,
                left: None,
                right,
                line,
            }) => Term::DoubleOperatorExpression {
                operator,
                left: Some(Box::new(first)),
                right,
                line,
            },
            Some(Term::DoubleOperatorExpression {
                operator,
                left,
                right,
                line,
            }) => Term::DoubleOperatorExpression {
                operator,
                left: Some(Box::new(Term::DoubleOperatorExpression {
                    operator: Operator::Apply,
                    left: Some(Box::new(first)),
                    right: left.unwrap().clone(),
                    line,
                })),
                right,
                line,
            },
            Some(Term::Identifier { .. } | Term::Value { .. } | Term::Bracket { .. }) => {
                Term::Bracket {
                    term: Box::new(Term::DoubleOperatorExpression {
                        operator: Operator::Apply,
                        left: Some(Box::new(first.clone())),
                        right: Box::new(second.unwrap()),
                        line: *line,
                    }),
                    line: *line,
                }
            }
            None => first.clone(),
            bad => return Err(anyhow!("Invalid term {:#?} at line {}", bad, line)),
        },
        Term::Operator { operator, line } => match operator {
            Operator::Not | Operator::BitwiseNot | Operator::Delegate => match second {
                Some(Term::DoubleOperatorExpression {
                    operator: sub_op,
                    left: sub_left,
                    right: sub_right,
                    line: sub_line,
                }) => Term::DoubleOperatorExpression {
                    operator: sub_op,
                    left: Some(Box::new(Term::SingleOperatorExpression {
                        operator: *operator,
                        term: sub_left.unwrap(),
                        line: *line,
                    })),
                    right: sub_right,
                    line: sub_line,
                },
                Some(new_next) => Term::SingleOperatorExpression {
                    operator: *operator,
                    term: Box::new(new_next),
                    line: *line,
                },
                None => return Err(anyhow!("Expected term at X line {}", line)),
            },
            _ => Term::DoubleOperatorExpression {
                operator: *operator,
                left: None,
                right: Box::new(second.ok_or(anyhow!("Expected term at line {}", line))?),
                line: *line,
            },
        },
        Term::DataType {
            datatype,
            nullable,
            line,
        } => match second {
            Some(Term::Identifier {
                name,
                line: next_line,
            }) => Term::Value {
                value: Data::Signature(Some(Box::new(Variable {
                    name,
                    data: datatype.clone(),
                    nullable: *nullable,
                    attributes: Attributes::default(),
                }))),
                line: *line,
            },
            Some(Term::DoubleOperatorExpression {
                operator,
                left,
                right,
                line: op_line,
            }) => match left.unwrap().as_ref().clone() {
                Term::Identifier {
                    name,
                    line: ident_line,
                } => Term::DoubleOperatorExpression {
                    operator,
                    left: Some(Box::new(Term::Value {
                        value: Data::Signature(Some(Box::new(Variable {
                            name: name.clone(),
                            data: datatype.clone(),
                            nullable: *nullable,
                            attributes: Attributes::default(),
                        }))),
                        line: *line,
                    })),
                    right,
                    line: op_line,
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
        },
        Term::Keyword { keyword, line } => match keyword {
            Keyword::If | Keyword::But => match (&second, &third) {
                (Some(Term::Bracket { .. }), Some(Term::Bracket { .. })) => Term::If {
                    condition: Box::new(second.clone().unwrap()),
                    if_true: Some(Box::new(third.clone().unwrap())),
                    otherwise: match fourth {
                        Some(Term::If {
                            condition,
                            if_true,
                            otherwise,
                            is_but: true,
                            line,
                        }) => Some(Box::new(Term::If {
                            condition,
                            if_true,
                            otherwise,
                            is_but: true,
                            line,
                        })),
                        Some(Term::Otherwise { otherwise, line }) => Some(otherwise),
                        _ => None,
                    },
                    is_but: if let Keyword::But = keyword {
                        true
                    } else {
                        false
                    },
                    line: *line,
                },
                _ => return Err(anyhow!("Expected condition and branch after if")),
            },
            Keyword::Otherwise => Term::Otherwise {
                otherwise: Box::new(second.ok_or(anyhow!("Expected term after if"))?),
                line: *line,
            },
            Keyword::While => Term::While {
                condition: Box::new(second.ok_or(anyhow!("Expected term after if"))?),
                body: None,
                line: *line,
            },
            _ => {
                return Err(anyhow!(SyntaxError {
                    line: 0,
                    kind: SyntaxErrorKind::InvalidTerm,
                }));
            }
        },
        whatever => match second.clone() {
            Some(Term::DoubleOperatorExpression {
                operator,
                left,
                right,
                line,
            }) => Term::DoubleOperatorExpression {
                operator,
                left: Some(Box::new(first)),
                right,
                line,
            },
            _ => whatever.clone(),
        },
    };
    Ok(Some(output))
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
        /*Term::But {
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
        },*/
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
                    let my_right = reshuffle_operators(my_right);
                    if let Term::DoubleOperatorExpression {
                        operator: my_right_op,
                        ..
                    } = &my_right
                    {
                        if my_op.precedence() < my_right_op.precedence() {
                            me_now = rotate_left(&me_now, &my_right);
                        } else if my_op.precedence() == my_right_op.precedence()
                            && my_op.associativity() == Associativity::Left
                        {
                            me_now = rotate_left(&me_now, &my_right);
                        } else {
                            me_now = Term::DoubleOperatorExpression {
                                left: Some(Box::new(reshuffle_operators(
                                    my_left.as_ref().unwrap().as_ref(),
                                ))),
                                right: Box::new(my_right),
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
                            right: Box::new(my_right),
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

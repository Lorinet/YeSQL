use crate::engine::query::pipeline::QueryPipeline;
use crate::script::dismangler;
use anyhow::anyhow;
use chrono::{DateTime, NaiveDateTime};
use serde::{Deserialize, Serialize, Serializer};
use std::cmp::PartialEq;
use std::collections::BTreeMap;
use std::hash::Hash;
use std::ops::{Add, AddAssign, BitAnd, BitOr, BitXor, Div, Mul, Neg, Not, Rem, Shl, Shr, Sub};

pub type ID = u64;
pub type Row = Vec<Data>;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Data {
    #[serde(rename = "\u{0001}")]
    String(Option<String>),
    #[serde(rename = "\u{0002}")]
    Integer(Option<i64>),
    #[serde(rename = "\u{0003}")]
    Float(Option<f64>),
    #[serde(rename = "\u{0004}")]
    Logical(Option<bool>),
    #[serde(rename = "\u{0005}")]
    DateTime(Option<NaiveDateTime>),
    #[serde(rename = "\u{0006}")]
    Signature(Option<Box<Variable>>),
    #[serde(rename = "\u{0007}")]
    List(Option<Box<Vec<Data>>>),
    #[serde(rename = "\u{0008}")]
    Map(Option<Box<BTreeMap<Data, Data>>>),
    #[serde(rename = "\u{0009}")]
    Procedure(Option<Box<Procedure>>),
    #[serde(skip)]
    Opaque(Option<Opaque>),
}

impl Eq for Data {}

impl PartialEq for Data {
    fn eq(&self, other: &Self) -> bool {
        match self {
            Data::String(a) => a.clone() == other.as_string(),
            Data::Integer(a) => a.clone() == other.as_i64(),
            Data::Float(a) => a.clone() == other.as_f64(),
            Data::Logical(a) => a.clone() == other.as_bool(),
            Data::DateTime(a) => a.clone() == other.as_date_time(),
            Data::Signature(a) => a.clone().map(|bx| bx.as_ref().clone()) == other.as_signature(),
            Data::List(a) => a.clone().map(|bx| bx.as_ref().clone()) == other.as_array(),
            Data::Map(a) => a.clone().map(|bx| bx.as_ref().clone()) == other.as_map(),
            Data::Procedure(a) => a.clone().map(|bx| bx.as_ref().clone()) == other.as_procedure(),
            _ => false,
        }
    }
}

impl Add for Data {
    type Output = Option<Data>;

    fn add(self, rhs: Self) -> Self::Output {
        match self {
            Data::String(a) => a
                .and_then(|s| rhs.as_string().map(|t| s + &t))
                .map(|s| Data::String(Some(s))),
            Data::Integer(a) => a
                .and_then(|s| rhs.as_i64().map(|t| s + t))
                .map(|s| Data::Integer(Some(s))),
            Data::Float(a) => a
                .and_then(|s| rhs.as_f64().map(|t| s + t))
                .map(|s| Data::Float(Some(s))),
            Data::DateTime(a) => a
                .and_then(|s| {
                    rhs.as_date_time()
                        .map(|t| s.add(t - NaiveDateTime::from_timestamp(0, 0)))
                })
                .map(|s| Data::DateTime(Some(s))),
            Data::List(a) => a
                .and_then(|s| {
                    rhs.as_array().map(|t| {
                        let mut new = s.clone();
                        new.extend(t.into_iter());
                        new
                    })
                })
                .map(|s| Data::List(Some(s))),
            Data::Map(a) => a
                .and_then(|s| {
                    rhs.as_map().map(|t| {
                        let mut new = s.clone();
                        new.extend(t.into_iter());
                        new
                    })
                })
                .map(|s| Data::Map(Some(s))),
            _ => None,
        }
    }
}

impl Sub for Data {
    type Output = Option<Data>;

    fn sub(self, rhs: Self) -> Self::Output {
        match self {
            Data::Integer(a) => a
                .and_then(|s| rhs.as_i64().map(|t| s - t))
                .map(|s| Data::Integer(Some(s))),
            Data::Float(a) => a
                .and_then(|s| rhs.as_f64().map(|t| s - t))
                .map(|s| Data::Float(Some(s))),
            Data::DateTime(a) => a
                .and_then(|s| {
                    rhs.as_date_time()
                        .map(|t| s.sub(t - NaiveDateTime::from_timestamp(0, 0)))
                })
                .map(|s| Data::DateTime(Some(s))),
            _ => None,
        }
    }
}

impl Mul for Data {
    type Output = Option<Data>;

    fn mul(self, rhs: Self) -> Self::Output {
        match self {
            Data::Integer(a) => a
                .and_then(|s| rhs.as_i64().map(|t| s * t))
                .map(|s| Data::Integer(Some(s))),
            Data::Float(a) => a
                .and_then(|s| rhs.as_f64().map(|t| s * t))
                .map(|s| Data::Float(Some(s))),
            _ => None,
        }
    }
}

impl Div for Data {
    type Output = Option<Data>;

    fn div(self, rhs: Self) -> Self::Output {
        match self {
            Data::Integer(a) => a
                .and_then(|s| rhs.as_i64().map(|t| s / t))
                .map(|s| Data::Integer(Some(s))),
            Data::Float(a) => a
                .and_then(|s| rhs.as_f64().map(|t| s / t))
                .map(|s| Data::Float(Some(s))),
            _ => None,
        }
    }
}

impl Rem for Data {
    type Output = Option<Data>;

    fn rem(self, rhs: Self) -> Self::Output {
        match self {
            Data::Integer(a) => a
                .and_then(|s| rhs.as_i64().map(|t| s % t))
                .map(|s| Data::Integer(Some(s))),
            Data::Float(a) => a
                .and_then(|s| rhs.as_f64().map(|t| s % t))
                .map(|s| Data::Float(Some(s))),
            _ => None,
        }
    }
}

impl BitAnd for Data {
    type Output = Option<Data>;

    fn bitand(self, rhs: Self) -> Self::Output {
        match self {
            Data::Integer(a) => a
                .and_then(|s| rhs.as_i64().map(|t| s & t))
                .map(|s| Data::Integer(Some(s))),
            _ => None,
        }
    }
}

impl BitOr for Data {
    type Output = Option<Data>;

    fn bitor(self, rhs: Self) -> Self::Output {
        match self {
            Data::Integer(a) => a
                .and_then(|s| rhs.as_i64().map(|t| s | t))
                .map(|s| Data::Integer(Some(s))),
            _ => None,
        }
    }
}

impl BitXor for Data {
    type Output = Option<Data>;

    fn bitxor(self, rhs: Self) -> Self::Output {
        match self {
            Data::Integer(a) => a
                .and_then(|s| rhs.as_i64().map(|t| s ^ t))
                .map(|s| Data::Integer(Some(s))),
            _ => None,
        }
    }
}

impl Neg for Data {
    type Output = Option<Data>;

    fn neg(self) -> Self::Output {
        match self {
            Data::Integer(a) => Some(Data::Integer(a.map(|s| -s))),

            Data::Float(a) => Some(Data::Float(a.map(|s| -s))),
            _ => None,
        }
    }
}

impl Not for Data {
    type Output = Option<Data>;

    fn not(self) -> Self::Output {
        match self {
            Data::Integer(a) => Some(Data::Integer(a.map(|s| !s))),

            Data::Logical(a) => Some(Data::Logical(a.map(|s| !s))),
            _ => None,
        }
    }
}

impl Shl for Data {
    type Output = Option<Data>;

    fn shl(self, rhs: Self) -> Self::Output {
        match self {
            Data::Integer(a) => a
                .and_then(|s| rhs.as_i64().map(|t| s << t))
                .map(|s| Data::Integer(Some(s))),
            _ => None,
        }
    }
}

impl Shr for Data {
    type Output = Option<Data>;

    fn shr(self, rhs: Self) -> Self::Output {
        match self {
            Data::Integer(a) => a
                .and_then(|s| rhs.as_i64().map(|t| s >> t))
                .map(|s| Data::Integer(Some(s))),
            _ => None,
        }
    }
}

impl PartialOrd for Data {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        match self {
            Data::String(a) => a.clone().partial_cmp(&other.as_string()),
            Data::Integer(a) => a.clone().partial_cmp(&other.as_i64()),
            Data::Float(a) => a.clone().partial_cmp(&other.as_f64()),
            Data::Logical(a) => a.clone().partial_cmp(&other.as_bool()),
            Data::DateTime(a) => a.clone().partial_cmp(&other.as_date_time()),
            Data::Signature(a) => None,
            Data::List(a) => a
                .clone()
                .map(|bx| bx.as_ref().clone())
                .partial_cmp(&other.as_array()),
            _ => None,
        }
    }
}

impl Ord for Data {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.partial_cmp(other).unwrap_or(std::cmp::Ordering::Less)
    }
}

impl Hash for Data {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        serde_cbor::to_vec(self).unwrap().hash(state);
    }
}

impl TryFrom<&str> for Data {
    type Error = dismangler::SyntaxErrorKind;
    fn try_from(value: &str) -> Result<Self, dismangler::SyntaxErrorKind> {
        match value {
            "string" => Ok(Data::String(None)),
            "integer" => Ok(Data::Integer(None)),
            "float" => Ok(Data::Float(None)),
            "boolean" => Ok(Data::Logical(None)),
            "datetime" => Ok(Data::DateTime(None)),
            "list" => Ok(Data::List(None)),
            "map" => Ok(Data::Map(None)),
            "procedure" => Ok(Data::Procedure(None)),
            _ => Err(dismangler::SyntaxErrorKind::InvalidTerm),
        }
    }
}

impl Data {
    pub fn prototype(&self) -> Option<Data> {
        match self {
            Data::List(value) => value.as_ref().map(|vec| vec.first()).flatten().cloned(),
            _ => None,
        }
    }

    pub fn is(&self, what_is_it: &Data) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(what_is_it)
    }

    pub fn has_value(&self) -> bool {
        match self {
            Data::String(Some(_)) => true,
            Data::Integer(Some(_)) => true,
            Data::Float(Some(_)) => true,
            Data::Logical(Some(_)) => true,
            Data::DateTime(Some(_)) => true,
            Data::Signature(Some(_)) => true,
            Data::List(Some(_)) => true,
            Data::Map(Some(_)) => true,
            Data::Opaque(Some(_)) => true,
            _ => false,
        }
    }

    /// Tries to cast the value to the type of the reference, returns None if it fails
    pub fn try_cast(reference: &Data, value: &Data) -> Option<Data> {
        match reference {
            Self::String(_) => Some(Self::String(value.as_string())),
            Self::Integer(_) => value.as_i64().map(|val| Self::Integer(Some(val))),
            Self::Float(_) => value.as_f64().map(|val| Self::Float(Some(val))),
            Self::Logical(_) => value.as_bool().map(|val| Self::Logical(Some(val))),
            Self::DateTime(_) => value.as_date_time().map(|val| Self::DateTime(Some(val))),
            Self::Signature(_) => value
                .as_signature()
                .map(|val| Self::Signature(Some(Box::new(val)))),
            Self::List(to_value) => value.as_array().map(|val| Self::List(Some(Box::new(val)))),
            Self::Map(to_value) => value.as_map().map(|val| Self::Map(Some(Box::new(val)))),
            Data::Procedure(procedure) => value
                .as_procedure()
                .map(|val| Self::Procedure(Some(Box::new(val)))),
            _ => None,
        }
    }

    pub fn none_cast(reference: &Data) -> Data {
        match reference {
            Self::String(_) => Data::String(None),
            Self::Integer(_) => Data::Integer(None),
            Self::Float(_) => Data::Float(None),
            Self::Logical(_) => Data::Logical(None),
            Self::DateTime(_) => Data::DateTime(None),
            Self::Signature(_) => Data::Signature(None),
            Self::List(_) => Data::List(None),
            Self::Map(_) => Data::Map(None),
            Self::Procedure(_) => Data::Procedure(None),
            Self::Opaque(_) => Data::Opaque(None),
        }
    }

    /// Casts value to string
    pub fn as_string(&self) -> Option<String> {
        match self {
            Data::String(str) => str.clone(),
            Data::Integer(int) => int.map(|a| a.to_string()),
            Data::Float(flt) => flt.map(|a| a.to_string()),
            Data::Logical(bool) => bool.map(|a| a.to_string()),
            Data::DateTime(dtm) => dtm.map(|a| a.to_string()),
            Data::List(value) => Some(format!("{:?}", value.as_ref().unwrap())),
            Data::Map(value) => Some(format!("{:?}", value.as_ref().unwrap())),
            Data::Signature(signature) => {
                signature.as_ref().map(|sig| sig.data.as_string()).flatten()
            }
            _ => None,
        }
    }

    /// Tries to cast value to bool, returns None if fails
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Data::String(str) => str
                .clone()
                .map(|a| match a.trim().to_lowercase().as_str() {
                    "yes" => Some(true),
                    "no" => Some(false),
                    _ => None,
                })
                .flatten(),
            Data::Integer(int) => int.map(|a| a != 0),
            Data::Float(flt) => flt.map(|a| a != 0.0),
            Data::Logical(bool) => bool.clone(),
            Data::DateTime(_) => None,
            Data::List(_) => None,
            Data::Map(_) => None,
            Data::Signature(signature) => {
                signature.as_ref().map(|sig| sig.data.as_bool()).flatten()
            }
            _ => None,
        }
    }

    /// Tries to cast value to i64, returns None if fails
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Data::String(str) => str.clone().map(|a| a.parse::<i64>().ok()).flatten(),
            Data::Integer(int) => int.clone(),
            Data::Float(flt) => flt.map(|a| a as i64),
            Data::Logical(bool) => bool.map(|a| if a { 1 } else { 0 }),
            Data::DateTime(dtm) => dtm.map(|a| a.timestamp_millis()),
            Data::List { .. } => None,
            Data::Map { .. } => None,
            Data::Signature(signature) => signature.as_ref().map(|sig| sig.data.as_i64()).flatten(),
            _ => None,
        }
    }

    /// Tries to cast value to f64, returns None if fails
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Data::String(str) => str.clone().map(|a| a.parse::<f64>().ok()).flatten(),
            Data::Integer(int) => int.map(|a| f64::from(a as i32)),
            Data::Float(flt) => flt.clone(),
            Data::Logical(bool) => bool.map(|a| if a { 1.0 } else { 0.0 }),
            Data::DateTime(dtm) => dtm.map(|a| f64::from(a.timestamp_millis() as i32)),
            Data::List { .. } => None,
            Data::Map { .. } => None,
            Data::Signature(signature) => signature.as_ref().map(|sig| sig.data.as_f64()).flatten(),
            _ => None,
        }
    }

    /// Tries to cast value to datetime, returns None if fails
    pub fn as_date_time(&self) -> Option<NaiveDateTime> {
        match self {
            Data::String(str) => str
                .clone()
                .map(|a| {
                    let formats_datetime = vec![
                        "%Y-%m-%d %H:%M:%S",
                        "%Y-%m-%dT%H:%M:%S",
                        "%Y-%m-%dT%H:%M:%SZ",
                        "%Y-%m-%d %H:%M:%S %Z",
                        "%Y/%m/%d %H:%M:%S",
                        "%m/%d/%Y %H:%M:%S",
                        "%m-%d-%Y %H:%M:%S",
                        "%Y%m%d %H%M%S",
                        "%Y-%m-%d %H:%M:%S.%f",
                        "%Y-%m-%dT%H:%M:%S.%fZ",
                        "%Y.%m.%d. %H:%M:%S",
                        "%d.%m.%Y. %H:%M:%S",
                        "%Y.%m.%d. %H:%M",
                        "%d.%m.%Y. %H:%M",
                    ];
                    let formats_date = vec![
                        "%Y-%m-%d", "%m/%d/%Y", "%Y%m%d", "%m%d%Y", "%d-%m-%Y", "%d.%m.%Y",
                        "%Y.%m.%d", "%Y/%m/%d",
                    ];
                    let formats_time = vec!["%H:%M:%S.%f", "%H:%M:%S.%fZ", "%H:%M:%S", "%H:%M"];

                    for format in formats_datetime {
                        let res = chrono::NaiveDateTime::parse_from_str(a.as_str(), format);
                        if let Ok(datetime) = res {
                            return Some(datetime);
                        } else {
                            println!("{:?}", res);
                        }
                    }

                    for format in formats_date {
                        let res = chrono::NaiveDate::parse_from_str(a.as_str(), format);
                        if let Ok(datetime) = res {
                            return Some(
                                datetime.and_time(
                                    chrono::NaiveTime::from_num_seconds_from_midnight_opt(0, 0)
                                        .unwrap(),
                                ),
                            );
                        } else {
                            println!("{:?}", res);
                        }
                    }

                    for format in formats_time {
                        let res = chrono::NaiveTime::parse_from_str(a.as_str(), format);
                        if let Ok(datetime) = res {
                            return Some(
                                chrono::NaiveDate::from_ymd_opt(0, 0, 0)
                                    .unwrap()
                                    .and_time(datetime),
                            );
                        } else {
                            println!("{:?}", res);
                        }
                    }

                    None
                })
                .flatten(),
            Data::Integer(int) => int
                .map(|a| DateTime::from_timestamp_millis(a).map(|dt| dt.naive_local()))
                .flatten(),
            Data::Float(flt) => flt
                .map(|a| DateTime::from_timestamp_millis(a as i64).map(|dt| dt.naive_local()))
                .flatten(),
            Data::DateTime(dtm) => dtm.clone(),
            Data::List { .. } => None,
            Data::Map { .. } => None,
            Data::Signature(signature) => signature
                .as_ref()
                .map(|sig| sig.data.as_date_time())
                .flatten(),
            _ => None,
        }
    }

    /// Values cannot be cast to signature
    pub fn as_signature(&self) -> Option<Variable> {
        if let Data::Signature(Some(signature)) = self {
            Some(signature.as_ref().clone())
        } else {
            None
        }
    }

    pub fn as_array(&self) -> Option<Vec<Data>> {
        if let Data::List(array) = self {
            array.as_ref().map(|bx| bx.as_ref().clone())
        } else {
            Some(vec![self.clone()])
        }
    }

    pub fn as_map(&self) -> Option<BTreeMap<Data, Data>> {
        if let Data::Map(map) = self {
            map.as_ref().map(|bx| bx.as_ref().clone())
        } else if let Data::List(from_value) = self {
            let vals = from_value
                .as_ref()
                .map(|bx| bx.as_ref().clone())
                .unwrap_or_default();
            Some(
                vals.iter()
                    .cloned()
                    .enumerate()
                    .map(|(k, v)| (Data::Integer(Some(k as i64)), v))
                    .collect(),
            )
        } else {
            None
        }
    }

    pub fn as_procedure(&self) -> Option<Procedure> {
        if let Data::Procedure(procedure) = self {
            procedure.as_ref().map(|bx| bx.as_ref().clone())
        } else {
            None
        }
    }

    pub fn serialize(&self) -> anyhow::Result<Vec<u8>> {
        Ok(match self {
            Self::Float(Some(flt)) => {
                let mut ser: Vec<u8> = vec![0xA1, 0x61, 0x03, 0xFB, 0, 0, 0, 0, 0, 0, 0, 0];
                (&mut ser[4..]).copy_from_slice(&flt.to_bits().to_be_bytes());
                ser
            }
            other => serde_cbor::to_vec(other)?,
        })
    }
}

#[derive(Serialize, Deserialize, PartialEq, Clone, Debug)]
pub struct Variable {
    pub name: String,
    pub data: Data,
    pub attributes: Attributes,
}

#[derive(Serialize, Deserialize, PartialEq, Clone, Debug)]
pub enum Procedure {
    Code {
        signature: Vec<Variable>,
        term: dismangler::Term,
    },
    Internal(String),
}

#[derive(Serialize, Deserialize, PartialEq, Clone, Debug)]
pub struct Attributes {
    pub key: bool,
    pub nullable: bool,
    pub unique: bool,
    pub autoincrement: bool,
    pub reference: Option<(String, ID)>,
    pub default: Option<Data>,
}

impl Default for Attributes {
    fn default() -> Self {
        Attributes {
            key: false,
            nullable: false,
            unique: false,
            autoincrement: false,
            reference: None,
            default: None,
        }
    }
}

impl Attributes {
    pub fn default_nullable() -> Self {
        Attributes {
            key: false,
            nullable: true,
            unique: false,
            autoincrement: false,
            reference: None,
            default: None,
        }
    }
}

pub fn bytes_to_row(bytes: impl AsRef<[u8]>) -> Result<Row, serde_cbor::Error> {
    let row: Row = serde_cbor::from_slice(bytes.as_ref())?;
    Ok(row)
}

#[derive(Clone, Debug)]
pub enum Opaque {
    QueryPipeline(QueryPipeline),
}

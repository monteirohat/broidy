//! Reading what a tool was called with, and saying what's wrong with it
//! in words an agent can act on.

use broidy_engine::geom::{Point, pt};
use broidy_engine::model::ObjectId;
use serde_json::{Map, Value};

pub type Args = Map<String, Value>;

pub fn number(args: &Args, key: &str) -> Result<Option<f64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value.as_f64().map(Some).ok_or_else(|| format!("`{key}` is a number")),
    }
}

pub fn need_number(args: &Args, key: &str) -> Result<f64, String> {
    number(args, key)?.ok_or_else(|| format!("`{key}` is needed: a number"))
}

pub fn string<'a>(args: &'a Args, key: &str) -> Result<Option<&'a str>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value.as_str().map(Some).ok_or_else(|| format!("`{key}` is text")),
    }
}

pub fn need_string<'a>(args: &'a Args, key: &str) -> Result<&'a str, String> {
    string(args, key)?.ok_or_else(|| format!("`{key}` is needed: text"))
}

pub fn flag(args: &Args, key: &str) -> Result<bool, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(value) => value.as_bool().ok_or_else(|| format!("`{key}` is true or false")),
    }
}

/// A place or a step: `[x, y]`.
pub fn point_of(value: &Value, key: &str) -> Result<Point, String> {
    let pair = value.as_array().filter(|pair| pair.len() == 2);
    match pair.map(|pair| (pair[0].as_f64(), pair[1].as_f64())) {
        Some((Some(x), Some(y))) => Ok(pt(x, y)),
        _ => Err(format!("`{key}` is a pair of numbers: [x, y]")),
    }
}

pub fn point(args: &Args, key: &str) -> Result<Option<Point>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => point_of(value, key).map(Some),
    }
}

/// Objects' ids: `[3, 4]`.
pub fn ids(args: &Args, key: &str) -> Result<Vec<ObjectId>, String> {
    let wrong = || format!("`{key}` is a list of objects' ids: [1, 2]");
    match args.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(list)) => list
            .iter()
            .map(|id| id.as_u64().map(ObjectId).ok_or_else(wrong))
            .collect(),
        Some(_) => Err(wrong()),
    }
}

pub fn id(args: &Args, key: &str) -> Result<ObjectId, String> {
    let given = args.get(key).and_then(Value::as_u64);
    given
        .map(ObjectId)
        .ok_or_else(|| format!("`{key}` is needed: an object's id"))
}

/// A length to the hundredth of a millimetre: as fine as an agent needs
/// to be told.
pub fn mm(v: f64) -> Value {
    // (Adding nothing makes a minus nothing a plain one.)
    Value::from((v * 100.0).round() / 100.0 + 0.0)
}

//! Reading JSON as the patch format's other loaders do: a missing key has a default, a value of the
//! wrong type is an error that names both types.
use serde_json::Value;

fn type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn wrong_type(wanted: &str, value: &Value) -> String {
    let found = type_name(value);
    format!("[json.exception.type_error.302] type must be {wanted}, but is {found}")
}

pub fn text(value: &Value) -> Result<&str, String> {
    value.as_str().ok_or_else(|| wrong_type("string", value))
}

pub fn number(value: &Value) -> Result<f64, String> {
    value.as_f64().ok_or_else(|| wrong_type("number", value))
}

/// A whole number, a fraction cut off.
pub fn integer(value: &Value) -> Result<i64, String> {
    let whole = value.as_i64().or_else(|| value.as_u64().map(|x| x as i64));
    whole.or_else(|| value.as_f64().map(|x| x as i64)).ok_or_else(|| wrong_type("number", value))
}

pub fn text_or<'a>(object: &'a Value, key: &str, default: &'a str) -> Result<&'a str, String> {
    object.get(key).map_or(Ok(default), text)
}

pub fn number_or(object: &Value, key: &str, default: f64) -> Result<f64, String> {
    object.get(key).map_or(Ok(default), number)
}

pub fn integer_or(object: &Value, key: &str, default: i64) -> Result<i64, String> {
    object.get(key).map_or(Ok(default), integer)
}

/// A number or a switch as a param's value. Others (v1 track names) are not engine state.
pub fn param_value(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| value.as_bool().map(|on| f64::from(u8::from(on))))
}

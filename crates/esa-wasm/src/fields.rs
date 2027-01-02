//! # Fields
//!
//! Reading the JSON text of a request and the fields every kind of request spells the same way.
//! Pure: a value, or a message that names what is wrong with the request.

use serde_json::Value;

/// The JSON document a request's text holds.
pub fn parsed(request_text: &str) -> Result<Value, String> {
    serde_json::from_str(request_text).map_err(|error| format!("The request is not JSON: {error}"))
}

/// Refuse a request that is not an object or holds a key outside `known`, the keys its kind has.
///
/// invariant: an unknown key is an error, as an unknown switch and an unknown configuration key
/// are. A host that spells `disabled` as `disable` is told, and is not answered with a report
/// under the defaults.
pub fn check_shape(request: &Value, known: &[&str]) -> Result<(), String> {
    let Some(members) = request.as_object() else {
        return Err("The request must be a JSON object".to_owned());
    };
    match members.keys().find(|key| !known.contains(&key.as_str())) {
        Some(unknown) => Err(format!(
            "Unknown request key \"{unknown}\" (expected one of: {})",
            known.join(", ")
        )),
        None => Ok(()),
    }
}

/// A required text of a request, or of an object in one.
pub fn text_of<'a>(holder: &'a Value, key: &str) -> Result<&'a str, String> {
    holder
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{key} must be a string"))
}

/// An optional boolean, or `None` when it is absent or `null`.
pub fn boolean_of(request: &Value, key: &str) -> Result<Option<bool>, String> {
    match request.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(on)) => Ok(Some(*on)),
        Some(_) => Err(format!("{key} must be true or false")),
    }
}

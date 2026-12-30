//! JSON value equality with a numeric tolerance.
//!
//! The read-back of a write reports `verified` by comparing the stored value
//! with the sent one. `serde_json` compares numbers by variant, so a stored
//! `1` (integer) and a sent `1.0` (float) are not equal although they are the
//! same value; this comparison treats numbers as floats, objects key by key
//! and arrays element by element.

use serde_json::Value;

/// Whether two JSON values are the same value.
pub fn json_equal(current: &Value, wanted: &Value) -> bool {
    match (current, wanted) {
        (Value::Number(a), Value::Number(b)) => match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => (x - y).abs() < 1e-9,
            _ => false,
        },
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| json_equal(x, y))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, value)| b.get(key).is_some_and(|other| json_equal(value, other)))
        }
        _ => current == wanted,
    }
}

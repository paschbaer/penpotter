//! Argument validation shared by the tool layers: unknown keys are rejected
//! instead of being forwarded, and a `name` is limited to 1..=250 characters
//! (Penpot's own `:name` schema).

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{Map, Value};

/// Maximum length of a Penpot `name` field.
pub const NAME_MAX_CHARS: usize = 250;

/// One tool call's arguments, carrying the tool name for error messages.
pub struct Args {
    tool: String,
    map: Map<String, Value>,
}

impl Args {
    /// Wraps the arguments object of one call (`null` counts as empty).
    pub fn new(tool: &str, args: &Value) -> Result<Self, PenpotterError> {
        let map = match args {
            Value::Null => Map::new(),
            Value::Object(map) => map.clone(),
            _ => {
                return Err(PenpotterError::new(
                    ErrorCode::InvalidArguments,
                    format!("{tool}: arguments must be a JSON object"),
                    false,
                ))
            }
        };
        Ok(Self {
            tool: tool.to_string(),
            map,
        })
    }

    /// Rejects every key that is not in `allowed`.
    pub fn allow(&self, allowed: &[&str]) -> Result<(), PenpotterError> {
        for key in self.map.keys() {
            if !allowed.contains(&key.as_str()) {
                return Err(self.invalid(&format!("unknown argument {key}")));
            }
        }
        Ok(())
    }

    /// The typed invalid-arguments error of this tool.
    pub fn invalid(&self, message: &str) -> PenpotterError {
        PenpotterError::new(
            ErrorCode::InvalidArguments,
            format!("{}: {message}", self.tool),
            false,
        )
    }

    /// A required, non-empty string argument.
    pub fn required_string(&self, key: &str) -> Result<String, PenpotterError> {
        match self.map.get(key) {
            None | Some(Value::Null) => {
                Err(self.invalid(&format!("missing required argument {key}")))
            }
            Some(Value::String(value)) if !value.trim().is_empty() => Ok(value.clone()),
            Some(_) => Err(self.invalid(&format!("argument {key} must be a non-empty string"))),
        }
    }

    /// The required `name` argument, bounded to Penpot's `:name` schema.
    pub fn required_name(&self) -> Result<String, PenpotterError> {
        let name = self.required_string("name")?;
        if name.chars().count() > NAME_MAX_CHARS {
            return Err(self.invalid(&format!(
                "argument name must be at most {NAME_MAX_CHARS} characters"
            )));
        }
        Ok(name)
    }

    /// An optional string argument; blank values count as absent.
    pub fn optional_string(&self, key: &str) -> Result<Option<String>, PenpotterError> {
        match self.map.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(value)) if value.trim().is_empty() => Ok(None),
            Some(Value::String(value)) => Ok(Some(value.clone())),
            Some(_) => Err(self.invalid(&format!("argument {key} must be a string"))),
        }
    }

    /// An optional boolean argument.
    pub fn optional_bool(&self, key: &str) -> Result<Option<bool>, PenpotterError> {
        match self.map.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Bool(value)) => Ok(Some(*value)),
            Some(_) => Err(self.invalid(&format!("argument {key} must be a boolean"))),
        }
    }

    /// An optional list-of-strings argument: a JSON array of non-empty
    /// strings. An absent key, `null` and an empty array all count as absent.
    pub fn optional_string_list(&self, key: &str) -> Result<Option<Vec<String>>, PenpotterError> {
        match self.map.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Array(items)) if items.is_empty() => Ok(None),
            Some(Value::Array(items)) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    match item {
                        Value::String(text) if !text.trim().is_empty() => out.push(text.clone()),
                        _ => {
                            return Err(self.invalid(&format!(
                                "argument {key} must be a list of non-empty strings"
                            )))
                        }
                    }
                }
                Ok(Some(out))
            }
            Some(_) => Err(self.invalid(&format!("argument {key} must be a list of strings"))),
        }
    }

    /// A required finite number argument.
    pub fn required_number(&self, key: &str) -> Result<f64, PenpotterError> {
        match self.map.get(key) {
            None | Some(Value::Null) => {
                Err(self.invalid(&format!("missing required argument {key}")))
            }
            Some(Value::Number(number)) => number
                .as_f64()
                .filter(|value| value.is_finite())
                .ok_or_else(|| self.invalid(&format!("argument {key} must be a finite number"))),
            Some(_) => Err(self.invalid(&format!("argument {key} must be a number"))),
        }
    }

    /// An optional finite number argument.
    pub fn optional_number(&self, key: &str) -> Result<Option<f64>, PenpotterError> {
        match self.map.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Number(number)) => number
                .as_f64()
                .filter(|value| value.is_finite())
                .map(Some)
                .ok_or_else(|| self.invalid(&format!("argument {key} must be a finite number"))),
            Some(_) => Err(self.invalid(&format!("argument {key} must be a number"))),
        }
    }

    /// A bounded count argument: absent or `null` is `default`, `0` is
    /// rejected and a value above `max` is capped at `max`. The conversion
    /// saturates, so a huge number never wraps on a 32-bit target.
    pub fn optional_limit(
        &self,
        key: &str,
        default: usize,
        max: usize,
    ) -> Result<usize, PenpotterError> {
        match self.optional_u64(key)? {
            Some(0) => Err(self.invalid(&format!("argument {key} must be at least 1"))),
            Some(value) => Ok(usize::try_from(value).unwrap_or(usize::MAX).min(max)),
            None => Ok(default),
        }
    }

    /// An optional non-negative integer argument.
    pub fn optional_u64(&self, key: &str) -> Result<Option<u64>, PenpotterError> {
        match self.map.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Number(number)) => number.as_u64().map(Some).ok_or_else(|| {
                self.invalid(&format!("argument {key} must be a non-negative integer"))
            }),
            Some(_) => Err(self.invalid(&format!(
                "argument {key} must be a non-negative integer"
            ))),
        }
    }

    /// A required string argument that may be empty — text content is allowed
    /// to be the empty string (it clears the text of a shape).
    pub fn required_text(&self, key: &str) -> Result<String, PenpotterError> {
        match self.map.get(key) {
            None | Some(Value::Null) => {
                Err(self.invalid(&format!("missing required argument {key}")))
            }
            Some(Value::String(value)) => Ok(value.clone()),
            Some(_) => Err(self.invalid(&format!("argument {key} must be a string"))),
        }
    }

    /// A required argument of any JSON type; a missing key or `null` is
    /// rejected.
    pub fn required_value(&self, key: &str) -> Result<Value, PenpotterError> {
        match self.map.get(key) {
            None | Some(Value::Null) => {
                Err(self.invalid(&format!("missing required argument {key}")))
            }
            Some(value) => Ok(value.clone()),
        }
    }

    /// An optional JSON array argument whose items can be any JSON value; an
    /// empty array is a value of its own (clearing a list), not an absent key.
    pub fn optional_value_list(&self, key: &str) -> Result<Option<Vec<Value>>, PenpotterError> {
        match self.map.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Array(items)) => Ok(Some(items.clone())),
            Some(_) => Err(self.invalid(&format!("argument {key} must be a list"))),
        }
    }
}

use std::collections::BTreeMap;

use serde_json::Value;

/// Validation messages keyed by the JSON path of the offending input.
#[derive(Debug, Default, Clone, PartialEq, serde::Serialize)]
pub struct ValidationErrors(pub BTreeMap<String, Vec<String>>);

impl ValidationErrors {
    pub fn add(&mut self, path: impl Into<String>, msg: impl Into<String>) {
        let messages = self.0.entry(path.into()).or_default();
        let msg = msg.into();
        if !messages.contains(&msg) {
            messages.push(msg);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn into_result(self) -> Result<(), ValidationErrors> {
        if self.is_empty() { Ok(()) } else { Err(self) }
    }

    pub fn single(path: impl Into<String>, msg: impl Into<String>) -> Self {
        let mut errors = Self::default();
        errors.add(path, msg);
        errors
    }
}

/// Rejects text XML 1.0 cannot carry, not even escaped, such as control
/// characters pasted from other systems.
pub fn check_characters(input: &Value) -> Result<(), ValidationErrors> {
    let mut errors = ValidationErrors::default();
    collect_invalid_characters(input, "", &mut errors);
    errors.into_result()
}

fn collect_invalid_characters(value: &Value, path: &str, errors: &mut ValidationErrors) {
    match value {
        Value::String(text) if !text.chars().all(is_xml_char) => {
            errors.add(path, "The text contains characters that are not allowed.");
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                collect_invalid_characters(item, &format!("{path}[{index}]"), errors);
            }
        }
        Value::Object(fields) => {
            for (name, field) in fields {
                let path = if path.is_empty() {
                    name.clone()
                } else {
                    format!("{path}.{name}")
                };
                collect_invalid_characters(field, &path, errors);
            }
        }
        _ => {}
    }
}

/// The `Char` production of XML 1.0.
fn is_xml_char(character: char) -> bool {
    matches!(character, '\t' | '\n' | '\r' | ' '..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..)
}

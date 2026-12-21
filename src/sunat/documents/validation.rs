use std::collections::BTreeMap;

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

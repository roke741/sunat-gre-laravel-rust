//! Electronic document types and their input preparation.

pub mod catalogs;
mod decimal;
pub mod despatch_advice;
mod validation;

pub use decimal::parse_decimal;
pub use validation::{ValidationErrors, check_characters};

use serde::de::DeserializeOwned;
use serde_json::Value;

/// The company issuing documents, from configuration.
#[derive(Debug, Clone)]
pub struct Issuer {
    pub ruc: String,
    pub name: String,
}

/// A validated document ready to be rendered.
#[derive(Debug, Clone)]
pub struct PreparedDocument {
    pub type_code: &'static str,
    pub template: &'static str,
    pub series: String,
    pub number: u32,
    pub issue_date: jiff::civil::Date,
    /// `{series}-{number}`, without zero padding.
    pub id: String,
    pub context: Value,
}

pub trait DocumentType: Send + Sync + 'static {
    fn key(&self) -> &'static str;
    fn type_code(&self) -> &'static str;
    /// Validates the input and builds the template context. `now` is the
    /// current date and time in Lima, against which SUNAT checks the issue date.
    fn prepare(
        &self,
        input: &Value,
        issuer: &Issuer,
        now: jiff::civil::DateTime,
    ) -> Result<PreparedDocument, ValidationErrors>;
}

/// Document types this API can issue.
static DOCUMENT_TYPES: &[&dyn DocumentType] = &[&despatch_advice::sender::Sender];

/// Types that exist at SUNAT but are not implemented yet.
pub const KNOWN_UNSUPPORTED: &[&str] = &["carrier"];

pub fn find(key: &str) -> Option<&'static dyn DocumentType> {
    DOCUMENT_TYPES.iter().copied().find(|t| t.key() == key)
}

/// Deserializes input, reporting shape errors on their JSON path.
fn deserialize<T: DeserializeOwned>(input: &Value) -> Result<T, ValidationErrors> {
    serde_path_to_error::deserialize(input).map_err(|err| {
        let path = err.path().to_string();
        let message = err.into_inner().to_string();
        let (path, message) = shape_error(&path, &message);
        ValidationErrors::single(path, message)
    })
}

fn shape_error(path: &str, message: &str) -> (String, String) {
    let quoted = |prefix: &str| message.strip_prefix(prefix)?.split('`').next();

    if let Some(field) = quoted("missing field `") {
        return (
            join_path(path, field),
            format!("The {} field is required.", label(field)),
        );
    }
    if let Some(field) = quoted("unknown field `") {
        return (
            join_path(path, field),
            format!("The {} field is not allowed.", label(field)),
        );
    }
    if path == "." {
        return ("input".into(), "The input must be a JSON object.".into());
    }

    let field = last_segment(path);
    if message.starts_with("invalid type: null") {
        return (path.into(), format!("The {} field is required.", label(field)));
    }
    let expected = message
        .split_once(", expected ")
        .map(|(_, e)| match e {
            "u32" | "u16" | "u8" | "u64" => "a positive integer",
            "a sequence" => "a list",
            e if e.starts_with("struct ") => "an object",
            e => e,
        })
        .unwrap_or("another type");
    (
        path.into(),
        format!("The {} field has an invalid type: expected {expected}.", label(field)),
    )
}

fn join_path(parent: &str, field: &str) -> String {
    match parent {
        "." => field.to_string(),
        p if last_segment(p) == field => p.to_string(),
        p => format!("{p}.{field}"),
    }
}

fn last_segment(path: &str) -> &str {
    let tail = path.rsplit('.').next().unwrap_or(path);
    tail.split('[').next().unwrap_or(tail)
}

fn label(field: &str) -> String {
    field.replace('_', " ")
}

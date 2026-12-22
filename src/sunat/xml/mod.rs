//! XML rendering with MiniJinja templates, escaping every value for XML.

use std::path::Path;

use include_dir::{Dir, include_dir};
use minijinja::{AutoEscape, Environment, ErrorKind, UndefinedBehavior};
use serde_json::Value;

static TEMPLATES: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/resources/xml");

#[derive(Debug, thiserror::Error)]
pub enum XmlError {
    #[error("template {0} not found")]
    NotFound(String),
    #[error("render failed: {0}")]
    Render(String),
}

/// Escapes the five XML special characters.
pub fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

pub struct XmlRenderer {
    env: Environment<'static>,
}

impl XmlRenderer {
    /// Templates compiled into the binary from `resources/xml`.
    pub fn embedded() -> Self {
        let mut env = environment();
        env.set_loader(|name| {
            Ok(TEMPLATES
                .get_file(name)
                .and_then(|file| file.contents_utf8())
                .map(String::from))
        });
        Self { env }
    }

    /// Templates read from a directory at render time.
    pub fn from_dir(path: &Path) -> Self {
        let mut env = environment();
        env.set_loader(minijinja::path_loader(path));
        Self { env }
    }

    pub fn render(&self, template: &str, context: &Value) -> Result<String, XmlError> {
        let tmpl = self.env.get_template(template).map_err(|err| match err.kind() {
            ErrorKind::TemplateNotFound => XmlError::NotFound(template.to_string()),
            _ => XmlError::Render(format!("{err:#}")),
        })?;
        tmpl.render(context).map_err(|err| XmlError::Render(format!("{err:#}")))
    }
}

fn environment() -> Environment<'static> {
    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env.set_trim_blocks(true);
    env.set_lstrip_blocks(true);
    env.set_keep_trailing_newline(true);
    env.set_auto_escape_callback(|_| AutoEscape::Custom("xml"));
    env.set_formatter(|out, state, value| {
        if value.is_none() {
            return Err(minijinja::Error::new(
                ErrorKind::InvalidOperation,
                "null value printed; guard optional fields with {% if %}",
            ));
        }
        if state.auto_escape() == AutoEscape::Custom("xml") && !value.is_safe() {
            out.write_str(&escape_xml(&value.to_string()))?;
            Ok(())
        } else {
            minijinja::escape_formatter(out, state, value)
        }
    });
    env
}

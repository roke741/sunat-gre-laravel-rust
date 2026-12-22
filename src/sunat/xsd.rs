//! Checks documents against the UBL 2.1 schema with `xmllint`.

use std::io::{Error, Write};
use std::process::{Command, Stdio};

/// Read from the source tree: the check is for development and previews.
const SCHEMA: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/resources/xsd/maindoc/UBL-DespatchAdvice-2.1.xsd"
);

/// The schema violations of a signed despatch advice; empty when valid. Fails
/// if `xmllint` cannot run.
pub fn xsd_errors(xml: &str) -> std::io::Result<Vec<String>> {
    let mut child = Command::new("xmllint")
        .args(["--noout", "--schema", SCHEMA, "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| Error::new(error.kind(), format!("xmllint could not run: {error}")))?;
    child.stdin.take().expect("stdin is piped").write_all(xml.as_bytes())?;
    let output = child.wait_with_output()?;
    if output.status.success() {
        return Ok(Vec::new());
    }
    Ok(String::from_utf8_lossy(&output.stderr)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_string)
        .collect())
}

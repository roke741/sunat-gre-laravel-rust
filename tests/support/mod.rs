#![allow(dead_code)]

use app::sunat::documents::Issuer;
use serde_json::Value;

pub fn fixture_json(name: &str) -> Value {
    let path = format!(
        "{}/tests/fixtures/despatch_advice/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub fn issuer() -> Issuer {
    Issuer {
        ruc: "20123456786".into(),
        name: "Test Issuer S.A.C.".into(),
    }
}

/// The fixed "current" Lima time the fixtures are written against.
pub fn now() -> jiff::civil::DateTime {
    jiff::civil::date(2026, 12, 20).at(12, 0, 0, 0)
}

/// Every scenario in the despatch advice fixtures folder, by name.
pub fn fixture_names() -> Vec<String> {
    let dir = format!("{}/tests/fixtures/despatch_advice", env!("CARGO_MANIFEST_DIR"));
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{dir}: {e}"))
        .filter_map(|entry| {
            let path = entry.unwrap().path();
            (path.extension()? == "json").then(|| path.file_stem().unwrap().to_string_lossy().into_owned())
        })
        .collect();
    names.sort();
    names
}

/// Validates against the UBL 2.1 DespatchAdvice XSD with xmllint.
///
/// The schema requires a child in `ext:ExtensionContent`, which only the
/// signer fills, so an unsigned document gets a placeholder element first.
pub fn assert_xsd_valid(xml: &str) {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let xml = xml.replace(
        "<ext:ExtensionContent/>",
        r#"<ext:ExtensionContent><placeholder xmlns="urn:test:signature"/></ext:ExtensionContent>"#,
    );
    let schema = format!(
        "{}/tests/fixtures/xsd/maindoc/UBL-DespatchAdvice-2.1.xsd",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut child = Command::new("xmllint")
        .args(["--noout", "--schema", &schema, "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("xmllint must be installed");
    child.stdin.take().unwrap().write_all(xml.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "XSD validation failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

pub fn read_fixture(path: &str) -> Vec<u8> {
    let path = format!("{}/tests/fixtures/{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Verifies with bergshamra, an XMLDSig implementation independent of ours,
/// trusting only the key read from the test PKCS#12 file.
pub fn verify_independently(xml: &str) -> Result<(), String> {
    use bergshamra::{DsigContext, KeysManager};

    let key =
        bergshamra::keys::loader::load_pkcs12(&read_fixture("certs/test.pfx"), "test").map_err(|e| e.to_string())?;
    let mut keys = KeysManager::new();
    keys.add_key(key);
    let context = DsigContext::new(keys);
    match bergshamra::verify(&context, xml) {
        Ok(result) if result.is_valid() => Ok(()),
        Ok(result) => Err(format!("{result:?}")),
        Err(e) => Err(e.to_string()),
    }
}

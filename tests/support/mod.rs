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

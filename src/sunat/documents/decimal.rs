use std::str::FromStr;

use rust_decimal::Decimal;
use serde_json::Value;

/// Parses a non-negative decimal given as a JSON string or number.
///
/// Plain notation only (`12.5`, never `1e3`, `12,5` or `-1`), at most
/// `max_scale` decimals. Trailing zeros are dropped from the result.
pub fn parse_decimal(v: &Value, max_scale: u32) -> Result<Decimal, String> {
    let text = match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return Err("must be a decimal number.".into()),
    };

    let (int, frac) = match text.split_once('.') {
        Some((int, frac)) => (int, Some(frac)),
        None => (text.as_str(), None),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(int) || frac.is_some_and(|f| !digits(f)) {
        return Err("must be a non-negative decimal number such as 12.5.".into());
    }
    if frac.map_or(0, str::len) > max_scale as usize {
        return Err(format!("must have at most {max_scale} decimals."));
    }

    Decimal::from_str(&text)
        .map(|d| d.normalize())
        .map_err(|_| "is too large.".into())
}

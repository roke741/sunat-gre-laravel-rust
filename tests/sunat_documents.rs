mod support;

use app::sunat::documents::{KNOWN_UNSUPPORTED, ValidationErrors, find, parse_decimal};
use serde_json::json;
use support::{fixture_json, issuer};

#[laravel::test]
fn registry_finds_sender_only() {
    assert!(find("sender").is_some());
    assert!(find("carrier").is_none());
    assert!(find("unknown").is_none());
    assert_eq!(KNOWN_UNSUPPORTED, &["carrier"]);
}

#[laravel::test]
fn decimal_inputs_are_normalized_or_rejected() {
    assert_eq!(parse_decimal(&json!("12.5"), 3).unwrap().to_string(), "12.5");
    assert_eq!(parse_decimal(&json!(12.5), 3).unwrap().to_string(), "12.5");
    assert_eq!(parse_decimal(&json!("12.500"), 3).unwrap().to_string(), "12.5");
    assert_eq!(parse_decimal(&json!(7), 3).unwrap().to_string(), "7");
    assert_eq!(parse_decimal(&json!("0.125"), 3).unwrap().to_string(), "0.125");
    for bad in [
        json!("12,5"),
        json!("-1"),
        json!(-1),
        json!("1e3"),
        json!(1e30),
        json!("abc"),
        json!(""),
        json!(".5"),
        json!("5."),
        json!("+5"),
        json!(null),
        json!(true),
    ] {
        assert!(parse_decimal(&bad, 3).is_err(), "{bad} should be rejected");
    }
    assert!(parse_decimal(&json!("1.2345"), 3).is_err());
    assert!(parse_decimal(&json!(1.2345), 3).is_err());
}

#[laravel::test]
fn sender_prepares_id_and_type_code() {
    let doc = find("sender")
        .unwrap()
        .prepare(&fixture_json("private_sale"), &issuer())
        .unwrap();

    assert_eq!(
        (doc.type_code, doc.id.as_str(), doc.template),
        ("09", "T001-1", "despatch_advice/sender.xml")
    );
    assert_eq!((doc.series.as_str(), doc.number), ("T001", 1));
    assert_eq!(doc.issue_date.to_string(), "2026-12-20");
    assert_eq!(doc.context["issuer"]["ruc"], "20123456789");
    assert_eq!(doc.context["items"][1]["description"], "USB mouse");
}

#[laravel::test]
fn malformed_json_shape_reports_paths() {
    let mut input = fixture_json("private_sale");
    input.as_object_mut().unwrap().remove("recipient");

    let errors = prepare_errors(input);

    assert!(errors.0.contains_key("recipient"), "{errors:?}");
}

#[laravel::test]
fn nested_type_errors_report_the_full_path() {
    let mut input = fixture_json("private_sale");
    input["items"][1]["description"] = json!(42);

    let errors = prepare_errors(input);

    assert!(errors.0.contains_key("items[1].description"), "{errors:?}");
}

#[laravel::test]
fn invalid_issue_date_is_reported_on_its_path() {
    let mut input = fixture_json("private_sale");
    input["issue_date"] = json!("20/12/2026");

    let errors = prepare_errors(input);

    assert_eq!(
        errors.0["issue_date"],
        vec!["The issue date must be a valid date in YYYY-MM-DD format.".to_string()]
    );
}

#[laravel::test]
fn non_object_input_is_rejected() {
    let errors = prepare_errors(json!([1, 2]));

    assert!(!errors.is_empty());
}

#[laravel::test]
fn validation_errors_collect_messages_per_path() {
    let mut errors = ValidationErrors::default();
    assert!(errors.clone().into_result().is_ok());

    errors.add("series", "first.");
    errors.add("series", "second.");

    assert_eq!(errors.0["series"], vec!["first.", "second."]);
    assert_eq!(
        serde_json::to_value(errors.clone()).unwrap(),
        json!({ "series": ["first.", "second."] })
    );
    assert!(errors.into_result().is_err());
}

fn prepare_errors(input: serde_json::Value) -> ValidationErrors {
    match find("sender").unwrap().prepare(&input, &issuer()) {
        Ok(_) => panic!("expected validation errors"),
        Err(errors) => errors,
    }
}

#[laravel::test]
fn null_required_fields_are_reported_as_required() {
    let mut input = fixture_json("private_sale");
    input["recipient"]["name"] = serde_json::Value::Null;

    let errors = prepare_errors(input);

    assert_eq!(
        errors.0["recipient.name"],
        vec!["The name field is required.".to_string()]
    );
}

#[laravel::test]
fn unknown_fields_are_rejected_on_their_path() {
    let mut input = fixture_json("private_sale");
    input["transfer"]["weight"] = json!("1");

    let errors = prepare_errors(input);

    assert_eq!(
        errors.0["transfer.weight"],
        vec!["The weight field is not allowed.".to_string()]
    );
}

#[laravel::test]
fn wrong_types_get_a_plain_message() {
    let mut input = fixture_json("private_sale");
    input["number"] = json!("one");

    let errors = prepare_errors(input);

    assert_eq!(
        errors.0["number"],
        vec!["The number field has an invalid type: expected a positive integer.".to_string()]
    );
}

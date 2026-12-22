mod support;

use app::models::{DespatchAdvice, DespatchAdviceStatus};
use app::services::despatch_advices::{IssueError, IssueOutcome, build_signed, issue};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;
use support::{assert_xsd_valid, fixture_json, verify_independently};

const XML_PATH: &str = "despatch-advices/20123456786-09-T001-1.xml";

/// Noon in Lima on the day the fixtures are dated.
fn travel_to_fixture_day(app: &Application) {
    travel_to(app, "2026-12-20T17:00:00Z");
}

fn travel_to(app: &Application, time: &str) {
    app.travel_to(time.parse::<Timestamp>().unwrap());
}

fn created(outcome: IssueOutcome) -> DespatchAdvice {
    match outcome {
        IssueOutcome::Created(advice) => advice,
        other => panic!("expected Created, got {other:?}"),
    }
}

fn existing(outcome: IssueOutcome) -> DespatchAdvice {
    match outcome {
        IssueOutcome::Existing(advice) => advice,
        other => panic!("expected Existing, got {other:?}"),
    }
}

fn reverse_keys(value: &Value) -> Value {
    match value {
        Value::Object(map) => map.iter().rev().map(|(k, v)| (k.clone(), reverse_keys(v))).collect(),
        Value::Array(items) => items.iter().map(reverse_keys).collect(),
        other => other.clone(),
    }
}

#[laravel::test]
async fn issue_creates_signed_record(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let input = fixture_json("private_sale");

    let advice = created(issue(input.clone()).await.unwrap());

    let stored = DespatchAdvice::find_or_fail(advice.id).await?;
    assert_eq!(stored.document_type, "sender");
    assert_eq!(stored.type_code, "09");
    assert_eq!(stored.series, "T001");
    assert_eq!(stored.number, 1);
    assert_eq!(stored.issue_date.to_string(), "2026-12-20");
    assert_eq!(stored.status, DespatchAdviceStatus::Signed);
    assert_eq!(stored.input, input);
    assert_eq!(stored.input_hash.len(), 64);
    assert_eq!(stored.signed_xml_path, XML_PATH);
    assert_eq!(stored.sunat_notes, json!([]));
    assert_eq!(stored.sunat_ticket, None);

    let xml = String::from_utf8(disk.get(XML_PATH).await?.to_vec())?;
    assert!(xml.contains(&format!("<ds:DigestValue>{}</ds:DigestValue>", stored.digest_value)));
    verify_independently(&xml).unwrap();
    assert_xsd_valid(&xml);
    Ok(())
}

#[laravel::test]
async fn same_input_returns_existing(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let input = fixture_json("private_sale");
    let first = created(issue(input.clone()).await.unwrap());

    let second = existing(issue(input).await.unwrap());

    assert_eq!(second.id, first.id);
    assert_eq!(DespatchAdvice::query().count().await?, 1);
    Ok(())
}

#[laravel::test]
async fn key_order_does_not_change_the_input(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let input = fixture_json("private_sale");
    let reordered = reverse_keys(&input);
    assert_ne!(input.to_string(), reordered.to_string());
    let first = created(issue(input).await.unwrap());

    let second = existing(issue(reordered).await.unwrap());

    assert_eq!(second.id, first.id);
    Ok(())
}

/// A client may retry long after SUNAT's issue date window closed.
#[laravel::test]
async fn same_input_returns_existing_after_the_date_window(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let input = fixture_json("private_sale");
    let first = created(issue(input.clone()).await.unwrap());
    travel_to(&app, "2027-02-20T17:00:00Z");

    let second = existing(issue(input).await.unwrap());

    assert_eq!(second.id, first.id);
    Ok(())
}

#[laravel::test]
async fn different_input_same_number_conflicts(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let input = fixture_json("private_sale");
    issue(input.clone()).await.unwrap();
    let original = disk.get(XML_PATH).await?;
    let mut changed = input;
    changed["note"] = json!("Another note");

    let result = issue(changed).await;

    assert!(matches!(result, Err(IssueError::Conflict)), "{result:?}");
    assert_eq!(DespatchAdvice::query().count().await?, 1);
    assert_eq!(disk.get(XML_PATH).await?, original, "the signed XML was overwritten");
    Ok(())
}

#[laravel::test]
async fn concurrent_duplicates_create_one_record(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let input = fixture_json("private_sale");

    let (a, b) = tokio::join!(issue(input.clone()), issue(input));

    let outcomes = [a.unwrap(), b.unwrap()];
    let created = outcomes
        .iter()
        .filter(|o| matches!(o, IssueOutcome::Created(_)))
        .count();
    assert_eq!(created, 1, "{outcomes:?}");
    assert_eq!(DespatchAdvice::query().count().await?, 1);
    Ok(())
}

#[laravel::test]
async fn failed_storage_leaves_no_record(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let input = fixture_json("private_sale");
    // A folder where the XML should go makes the write fail.
    let blocker = format!("{XML_PATH}/blocker");
    disk.put(&blocker, b"x").await?;

    let result = issue(input).await;

    assert!(matches!(result, Err(IssueError::Internal(_))), "{result:?}");
    assert_eq!(DespatchAdvice::query().count().await?, 0);
    Ok(())
}

#[laravel::test]
async fn unsupported_type(app: Application) {
    travel_to_fixture_day(&app);
    let mut input = fixture_json("private_sale");
    input["type"] = json!("carrier");

    let result = issue(input).await;

    assert!(
        matches!(&result, Err(IssueError::UnsupportedType(t)) if t == "carrier"),
        "{result:?}"
    );
}

#[laravel::test]
async fn unknown_or_missing_type_is_a_validation_error(app: Application) {
    travel_to_fixture_day(&app);
    for value in [json!("invoice"), json!(null), json!(9)] {
        let mut input = fixture_json("private_sale");
        input["type"] = value;

        match build_signed(&input) {
            Err(IssueError::Validation(errors)) => assert!(errors.0.contains_key("type"), "{errors:?}"),
            other => panic!("{other:?}"),
        }
    }
}

#[laravel::test]
async fn invalid_input_stores_nothing(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let mut input = fixture_json("private_sale");
    input["series"] = json!("X001");

    let result = issue(input).await;

    assert!(
        matches!(&result, Err(IssueError::Validation(e)) if e.0.contains_key("series")),
        "{result:?}"
    );
    assert_eq!(DespatchAdvice::query().count().await?, 0);
    disk.assert_missing(XML_PATH).await;
    Ok(())
}

#[laravel::test]
async fn issue_date_is_checked_against_lima_time(app: Application) {
    // Already the 20th in UTC, still 22:00 on the 19th in Lima.
    travel_to(&app, "2026-12-20T03:00:00Z");

    let result = build_signed(&fixture_json("private_sale"));

    assert!(
        matches!(&result, Err(IssueError::Validation(e)) if e.0.contains_key("issue_date")),
        "{:?}",
        result.map(|(document, _)| document.id)
    );
}

fn app_without_certificate() -> Application {
    app::testing::configure()
        .with_env("SUNAT_CERTIFICATE_PATH", "/nonexistent/company.pfx")
        .create()
}

#[laravel::test(app = app_without_certificate)]
async fn unreadable_certificate_is_a_signing_error(app: Application) {
    travel_to_fixture_day(&app);

    let result = build_signed(&fixture_json("private_sale"));

    assert!(matches!(result, Err(IssueError::Signing(_))));
}

#[laravel::test]
async fn build_signed_has_no_side_effects(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    travel_to_fixture_day(&app);

    let (document, signed) = build_signed(&fixture_json("private_sale")).unwrap();

    assert_eq!(document.id, "T001-1");
    verify_independently(&signed.xml).unwrap();
    assert_eq!(DespatchAdvice::query().count().await?, 0);
    disk.assert_missing(XML_PATH).await;
    Ok(())
}

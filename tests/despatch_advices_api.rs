mod support;

use app::models::{DespatchAdvice, DespatchAdviceStatus};
use app::services::despatch_advices::{IssueError, IssueOutcome, build_signed, issue};
use app::workflows::issue_despatch_advice::IssueDespatchAdvice;
use laravel::model::update;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::workflow;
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

/// The connection can drop right after the insert, before the XML is written.
#[laravel::test]
async fn repeating_the_input_restores_a_missing_xml(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let input = fixture_json("private_sale");
    let mut advice = created(issue(input.clone()).await.unwrap());
    let original = disk.get(XML_PATH).await?;

    for status in [DespatchAdviceStatus::Signed, DespatchAdviceStatus::Failed] {
        update!(advice { status }).await?;
        disk.delete(XML_PATH).await?;

        let repeated = existing(issue(input.clone()).await.unwrap());

        assert_eq!(repeated.id, advice.id);
        assert_eq!(repeated.status, status);
        assert_eq!(disk.get(XML_PATH).await?, original);
    }
    Ok(())
}

#[laravel::test]
async fn a_missing_xml_is_not_restored_once_sent(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let input = fixture_json("private_sale");
    let mut advice = created(issue(input.clone()).await.unwrap());
    disk.delete(XML_PATH).await?;

    for (status, ticket) in [
        (DespatchAdviceStatus::Sent, Some("ticket-1".to_string())),
        (DespatchAdviceStatus::Failed, Some("ticket-1".to_string())),
        (DespatchAdviceStatus::Accepted, None),
    ] {
        update!(advice {
            status,
            sunat_ticket: ticket
        })
        .await?;

        existing(issue(input.clone()).await.unwrap());

        disk.assert_missing(XML_PATH).await;
    }
    Ok(())
}

/// The company data may have changed since: that would be another document.
#[laravel::test]
async fn a_missing_xml_is_not_replaced_by_a_different_one(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let input = fixture_json("private_sale");
    let mut advice = created(issue(input.clone()).await.unwrap());
    disk.delete(XML_PATH).await?;
    update!(advice {
        digest_value: "another digest"
    })
    .await?;

    existing(issue(input).await.unwrap());

    disk.assert_missing(XML_PATH).await;
    Ok(())
}

#[laravel::test]
async fn a_missing_xml_is_not_restored_after_the_date_window(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let input = fixture_json("private_sale");
    created(issue(input.clone()).await.unwrap());
    disk.delete(XML_PATH).await?;
    travel_to(&app, "2027-02-20T17:00:00Z");

    existing(issue(input).await.unwrap());

    disk.assert_missing(XML_PATH).await;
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

/// XML 1.0 cannot carry these, not even escaped.
#[laravel::test]
async fn characters_xml_cannot_carry_are_rejected(app: Application) {
    travel_to_fixture_day(&app);
    for character in ['\u{0}', '\u{1}', '\u{1f}', '\u{fffe}'] {
        let mut input = fixture_json("private_sale");
        input["recipient"]["name"] = json!(format!("Customer{character}Company"));
        input["items"][1]["description"] = json!(format!("Mouse{character}"));

        match build_signed(&input) {
            Err(IssueError::Validation(errors)) => {
                let paths: Vec<_> = errors.0.keys().map(String::as_str).collect();
                assert_eq!(paths, ["items[1].description", "recipient.name"]);
            }
            other => panic!("{character:?}: {other:?}"),
        }
    }
}

// HTTP API

const API_KEY: &str = "test-api-key";
const URL: &str = "/api/despatch-advices";

async fn issued(input: &str) -> DespatchAdvice {
    created(issue(fixture_json(input)).await.unwrap())
}

#[laravel::test]
async fn requires_api_key(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let workflows = workflow::fake();
    travel_to_fixture_day(&app);
    let id = issued("private_sale").await.id;
    let input = fixture_json("private_sale");

    for token in [None, Some(""), Some("wrong"), Some("test-api-key-and-more")] {
        for (method, url) in [
            ("GET", format!("{URL}/{id}")),
            ("GET", format!("{URL}/{id}/xml")),
            ("GET", format!("{URL}/{id}/cdr")),
            ("POST", format!("{URL}/{id}/retry")),
            ("POST", URL.to_string()),
        ] {
            let mut request = if method == "GET" {
                app.get(&url)
            } else {
                app.post(&url).json(&input)
            };
            if let Some(token) = token {
                request = request.token(token);
            }
            request
                .await
                .assert_status(401)
                .assert_exact_json(json!({ "message": "Unauthenticated." }));
        }
    }
    workflows.assert_nothing_started();
    Ok(())
}

#[laravel::test]
async fn store_returns_202(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let workflows = workflow::fake();
    travel_to_fixture_day(&app);

    let response = app.post(URL).token(API_KEY).json(fixture_json("private_sale")).await;

    let advice = DespatchAdvice::query().first().await?.unwrap();
    response.assert_status(202).assert_exact_json(json!({
        "id": advice.id,
        "type": "sender",
        "series": "T001",
        "number": 1,
        "status": "signed",
        "sunat": { "ticket": null, "response_code": null, "description": null, "notes": [] },
        "error": null,
    }));
    disk.assert_exists(XML_PATH).await;
    workflows.assert_started_where::<IssueDespatchAdvice>(|run| run.despatch_advice_id == advice.id);
    Ok(())
}

#[laravel::test]
async fn repeat_returns_200_same_id(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let workflows = workflow::fake();
    travel_to_fixture_day(&app);
    let mut advice = issued("private_sale").await;
    update!(advice {
        status: DespatchAdviceStatus::Accepted
    })
    .await?;

    let response = app.post(URL).token(API_KEY).json(fixture_json("private_sale")).await;

    response
        .assert_ok()
        .assert_json(json!({ "id": advice.id, "status": "accepted" }));
    workflows.assert_nothing_started();
    Ok(())
}

/// The first request may have died between storing the record and starting
/// its workflow; repeating it must not leave the document unsent.
#[laravel::test]
async fn repeat_starts_a_document_that_was_never_sent(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let workflows = workflow::fake();
    travel_to_fixture_day(&app);
    let id = issued("private_sale").await.id;

    let response = app.post(URL).token(API_KEY).json(fixture_json("private_sale")).await;

    response.assert_ok().assert_json(json!({ "id": id }));
    workflows.assert_started_where::<IssueDespatchAdvice>(|run| run.despatch_advice_id == id);
    Ok(())
}

/// A retry made while the previous run was still ending starts nothing.
#[laravel::test]
async fn repeat_resumes_a_sent_document(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let workflows = workflow::fake();
    travel_to_fixture_day(&app);
    let mut advice = issued("private_sale").await;
    update!(advice {
        status: DespatchAdviceStatus::Sent,
        sunat_ticket: "ticket-1"
    })
    .await?;

    let response = app.post(URL).token(API_KEY).json(fixture_json("private_sale")).await;

    response.assert_ok().assert_json(json!({ "status": "sent" }));
    workflows.assert_started_times::<IssueDespatchAdvice>(1);
    Ok(())
}

#[laravel::test]
async fn conflict_returns_409(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let workflows = workflow::fake();
    travel_to_fixture_day(&app);
    issued("private_sale").await;
    let mut changed = fixture_json("private_sale");
    changed["note"] = json!("Another note");

    let response = app.post(URL).token(API_KEY).json(changed).await;

    response.assert_status(409).assert_exact_json(json!({
        "message": "Another document with this series and number already exists.",
    }));
    workflows.assert_nothing_started();
    Ok(())
}

#[laravel::test]
async fn validation_errors_are_422_with_paths(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let workflows = workflow::fake();
    travel_to_fixture_day(&app);
    let mut input = fixture_json("private_sale");
    input["series"] = json!("X001");
    input["items"][0]["quantity"] = json!("-1");

    let response = app.post(URL).token(API_KEY).json(input).await;

    let response = response.assert_status(422);
    let body: Value = response.json();
    assert_eq!(body["message"], "The given data was invalid.");
    assert!(body["errors"]["series"][0].is_string(), "{body}");
    assert!(body["errors"]["items[0].quantity"][0].is_string(), "{body}");
    assert_eq!(DespatchAdvice::query().count().await?, 0);
    workflows.assert_nothing_started();
    Ok(())
}

#[laravel::test]
async fn carrier_type_is_422_not_supported(app: Application) {
    travel_to_fixture_day(&app);
    let mut input = fixture_json("private_sale");
    input["type"] = json!("carrier");

    let response = app.post(URL).token(API_KEY).json(input).await;

    response.assert_status(422).assert_exact_json(json!({
        "message": "The given data was invalid.",
        "errors": { "type": ["The document type \"carrier\" is not supported yet."] },
    }));
}

fn app_in_production() -> Application {
    app::testing::configure().with_env("APP_DEBUG", "false").create()
}

#[laravel::test(app = app_in_production)]
async fn internal_errors_do_not_leak_details(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    disk.put(&format!("{XML_PATH}/blocker"), b"x").await?;

    let response = app.post(URL).token(API_KEY).json(fixture_json("private_sale")).await;

    response
        .assert_status(500)
        .assert_exact_json(json!({ "message": "Server Error" }));
    Ok(())
}

fn app_with_expired_certificate() -> Application {
    app::testing::configure()
        .with_env("APP_DEBUG", "false")
        .with_env(
            "SUNAT_CERTIFICATE_PATH",
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/certs/expired.pfx"),
        )
        .create()
}

#[laravel::test(app = app_with_expired_certificate)]
async fn certificate_problems_are_explained(app: Application) {
    travel_to_fixture_day(&app);

    let response = app.post(URL).token(API_KEY).json(fixture_json("private_sale")).await;

    response.assert_status(500).assert_exact_json(json!({
        "message": "The certificate expired on 2020-01-02T00:00:00Z.",
    }));
}

#[laravel::test]
async fn show_returns_status(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let mut advice = issued("private_sale").await;
    let notes = json!(["4000 - Observation"]);
    update!(advice {
        status: DespatchAdviceStatus::AcceptedWithNotes,
        sunat_ticket: "ticket-1",
        sunat_response_code: "0",
        sunat_description: "Accepted",
        sunat_notes: notes,
    })
    .await?;

    let response = app.get(format!("{URL}/{}", advice.id)).token(API_KEY).await;

    response.assert_ok().assert_exact_json(json!({
        "id": advice.id,
        "type": "sender",
        "series": "T001",
        "number": 1,
        "status": "accepted_with_notes",
        "sunat": {
            "ticket": "ticket-1",
            "response_code": "0",
            "description": "Accepted",
            "notes": ["4000 - Observation"],
        },
        "error": null,
    }));
    app.get(format!("{URL}/999999")).token(API_KEY).await.assert_status(404);
    Ok(())
}

#[laravel::test]
async fn xml_download(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let id = issued("private_sale").await.id;

    let response = app.get(format!("{URL}/{id}/xml")).token(API_KEY).await;

    let response = response.assert_ok().assert_header("content-type", "application/xml");
    assert_eq!(response.text().as_bytes(), &disk.get(XML_PATH).await?[..]);
    Ok(())
}

#[laravel::test]
async fn cdr_404_until_available(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    travel_to_fixture_day(&app);
    let mut advice = issued("private_sale").await;
    let url = format!("{URL}/{}/cdr", advice.id);
    app.get(&url).token(API_KEY).await.assert_status(404);
    let path = "despatch-advices/20123456786-09-T001-1-cdr.xml";
    disk.put(path, b"<cdr/>").await?;
    update!(advice { cdr_path: path }).await?;

    let response = app.get(&url).token(API_KEY).await;

    let response = response.assert_ok().assert_header("content-type", "application/xml");
    assert_eq!(response.text(), "<cdr/>");
    Ok(())
}

#[laravel::test]
async fn retry_only_when_failed(app: Application) -> laravel::Result<()> {
    use DespatchAdviceStatus::*;
    let _disk = storage::fake("local")?;
    let workflows = workflow::fake();
    travel_to_fixture_day(&app);
    let mut advice = issued("private_sale").await;
    let url = format!("{URL}/{}/retry", advice.id);

    for status in [Signed, Sent, Accepted, AcceptedWithNotes, Rejected] {
        update!(advice { status }).await?;
        app.post(&url).token(API_KEY).await.assert_status(409);
        advice.refresh().await?;
        assert_eq!(advice.status, status);
    }
    workflows.assert_nothing_started();

    update!(advice {
        status: Failed,
        sunat_response_code: "0109",
        error: "SUNAT is unavailable"
    })
    .await?;
    app.post(&url)
        .token(API_KEY)
        .await
        .assert_status(202)
        .assert_json(json!({ "status": "signed", "sunat": { "response_code": null }, "error": null }));
    workflows.assert_started_times::<IssueDespatchAdvice>(1);

    // Already restarted: a second click must not start it again.
    app.post(&url).token(API_KEY).await.assert_status(409);
    workflows.assert_started_times::<IssueDespatchAdvice>(1);
    Ok(())
}

#[laravel::test]
async fn retry_with_a_ticket_goes_back_to_sent(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _workflows = workflow::fake();
    travel_to_fixture_day(&app);
    let mut advice = issued("private_sale").await;
    update!(advice {
        status: DespatchAdviceStatus::Failed,
        sunat_ticket: "ticket-1"
    })
    .await?;

    let response = app.post(format!("{URL}/{}/retry", advice.id)).token(API_KEY).await;

    response.assert_status(202).assert_json(json!({ "status": "sent" }));
    Ok(())
}

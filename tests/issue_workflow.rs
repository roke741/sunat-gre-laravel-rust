mod support;

use app::models::{DespatchAdvice, DespatchAdviceStatus};
use app::services::despatch_advices::{IssueOutcome, issue};
use app::services::sunat_token::sunat_token;
use app::sunat::packaging::package;
use app::workflows::issue_despatch_advice::IssueDespatchAdvice;
use laravel::http::Method;
use laravel::http::client::{self, HttpFake};
use laravel::model::update;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::Value;
use support::{fixture_json, read_fixture};

const CDR_PATH: &str = "despatch-advices/20123456786-09-T001-1-cdr.xml";
const TOKEN_URL: &str = "*/oauth2/token/";
const TICKET_URL: &str = "*/comprobantes/envios/*";
const SEND_URL: &str = "*/comprobantes/*";

async fn signed(app: &Application) -> DespatchAdvice {
    app.travel_to("2026-12-20T17:00:00Z".parse::<Timestamp>().unwrap());
    match issue(fixture_json("private_sale")).await.unwrap() {
        IssueOutcome::Created(advice) => advice,
        other => panic!("{other:?}"),
    }
}

fn workflow_for(advice: &DespatchAdvice) -> IssueDespatchAdvice {
    IssueDespatchAdvice {
        despatch_advice_id: advice.id,
    }
}

fn token() -> Value {
    json!({ "access_token": "token-1", "expires_in": 3600 })
}

fn ticket() -> Value {
    json!({ "numTicket": "ticket-1" })
}

fn in_process() -> Value {
    json!({ "codRespuesta": "98" })
}

fn cdr(name: &str) -> String {
    package("R-20123456786-09-T001-1", &read_fixture(&format!("cdr/{name}.xml")))
        .unwrap()
        .zip_base64
}

fn accepted() -> Value {
    json!({ "codRespuesta": "0", "arcCdr": cdr("accepted") })
}

fn sends(http: &HttpFake) -> usize {
    http.sent()
        .iter()
        .filter(|r| r.method() == Method::POST && r.url().contains("/comprobantes/"))
        .count()
}

#[laravel::test]
async fn accepted_path(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let http = client::fake()
        .with(TOKEN_URL, token())
        .with(TICKET_URL, accepted())
        .with(SEND_URL, ticket());
    let mut advice = signed(&app).await;

    let run = app.workflow(workflow_for(&advice)).await;
    run.assert_sleeping();
    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Sent);
    assert_eq!(advice.sunat_ticket.as_deref(), Some("ticket-1"));
    app.travel(10.seconds());
    run.advance().await;

    run.assert_completed();
    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Accepted);
    assert_eq!(advice.sunat_response_code.as_deref(), Some("0"));
    assert_eq!(
        advice.sunat_description.as_deref(),
        Some("El Comprobante numero T001-1, ha sido aceptado")
    );
    assert_eq!(advice.sunat_notes, json!([]));
    assert_eq!(advice.error, None);
    assert_eq!(advice.cdr_path.as_deref(), Some(CDR_PATH));
    disk.assert_contents(CDR_PATH, read_fixture("cdr/accepted.xml")).await;
    let sent = http.sent();
    let send = sent
        .iter()
        .find(|r| r.url().ends_with("/comprobantes/20123456786-09-T001-1"))
        .unwrap();
    let body: Value = send.json()?;
    let xml = disk.get(&advice.signed_xml_path).await?;
    assert_eq!(
        body["archivo"]["arcGreZip"],
        package("20123456786-09-T001-1", &xml).unwrap().zip_base64
    );
    Ok(())
}

#[laravel::test]
async fn in_process_then_accepted(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let http = client::fake()
        .with(TOKEN_URL, token())
        .with(
            TICKET_URL,
            client::sequence()
                .push(in_process())
                .push(in_process())
                .push(accepted()),
        )
        .with(SEND_URL, ticket());
    let mut advice = signed(&app).await;

    let run = app.workflow(workflow_for(&advice)).await;
    for _ in 0..3 {
        run.assert_sleeping();
        app.travel(10.seconds());
        run.advance().await;
    }

    run.assert_completed();
    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Accepted);
    assert_eq!(sends(&http), 1);
    Ok(())
}

#[laravel::test]
async fn accepted_with_notes(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _http = client::fake()
        .with(TOKEN_URL, token())
        .with(
            TICKET_URL,
            json!({ "codRespuesta": "0", "arcCdr": cdr("accepted_with_notes") }),
        )
        .with(SEND_URL, ticket());
    let mut advice = signed(&app).await;

    let run = app.workflow(workflow_for(&advice)).await;
    app.travel(10.seconds());
    run.advance().await;

    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::AcceptedWithNotes);
    assert_eq!(advice.sunat_notes.as_array().unwrap().len(), 2);
    Ok(())
}

#[laravel::test]
async fn rejected_path_stores_cdr(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let _http = client::fake()
        .with(TOKEN_URL, token())
        .with(
            TICKET_URL,
            json!({
                "codRespuesta": "99",
                "error": { "numError": "2335", "desError": "Documento alterado" },
                "arcCdr": cdr("rejected"),
            }),
        )
        .with(SEND_URL, ticket());
    let mut advice = signed(&app).await;

    let run = app.workflow(workflow_for(&advice)).await;
    app.travel(10.seconds());
    run.advance().await;

    run.assert_completed();
    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Rejected);
    assert_eq!(advice.sunat_response_code.as_deref(), Some("2335"));
    assert_eq!(advice.sunat_description.as_deref(), Some("Documento alterado"));
    assert_eq!(advice.cdr_path.as_deref(), Some(CDR_PATH));
    disk.assert_exists(CDR_PATH).await;
    Ok(())
}

/// The ticket can say `0` while the CDR carries an error code: the CDR is
/// SUNAT's signed answer, so it decides.
#[laravel::test]
async fn a_rejecting_cdr_is_never_accepted(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _http = client::fake()
        .with(TOKEN_URL, token())
        .with(TICKET_URL, json!({ "codRespuesta": "0", "arcCdr": cdr("rejected") }))
        .with(SEND_URL, ticket());
    let mut advice = signed(&app).await;

    let run = app.workflow(workflow_for(&advice)).await;
    app.travel(10.seconds());
    run.advance().await;

    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Rejected);
    assert_eq!(advice.sunat_response_code.as_deref(), Some("2335"));
    Ok(())
}

#[laravel::test]
async fn expired_token_is_refreshed_during_polling(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let http = client::fake()
        .with(
            TOKEN_URL,
            client::sequence()
                .push(token())
                .push(json!({ "access_token": "token-2", "expires_in": 3600 })),
        )
        .with(
            TICKET_URL,
            client::sequence().push(client::response().status(401)).push(accepted()),
        )
        .with(SEND_URL, ticket());
    let mut advice = signed(&app).await;

    let run = app.workflow(workflow_for(&advice)).await;
    app.travel(10.seconds());
    run.advance().await;

    run.assert_completed();
    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Accepted);
    http.assert_sent(|r| r.url().contains("/envios/") && r.has_header("authorization", "Bearer token-2"));
    Ok(())
}

#[laravel::test]
async fn bad_credentials_end_in_failed(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let http = client::fake().with(
        TOKEN_URL,
        client::response().status(400).json(json!({ "error": "invalid_grant" })),
    );
    let mut advice = signed(&app).await;

    let run = app.workflow(workflow_for(&advice)).await;

    run.assert_completed();
    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Failed);
    assert_eq!(
        advice.error.as_deref(),
        Some("SUNAT rejected the credentials: invalid_grant")
    );
    assert_eq!(sends(&http), 0);
    Ok(())
}

#[laravel::test]
async fn server_errors_end_in_failed_not_rejected(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let http = client::fake()
        .with(TOKEN_URL, token())
        .with(
            TICKET_URL,
            client::response().status(503).body("<html>maintenance</html>"),
        )
        .with(SEND_URL, ticket());
    let mut advice = signed(&app).await;

    let run = app.workflow(workflow_for(&advice)).await;
    for seconds in [10, 5, 10] {
        app.travel(seconds.seconds());
        run.advance().await;
    }

    run.assert_step_tries("check ticket 1", 3);
    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Failed);
    let error = advice.error.unwrap();
    assert!(error.starts_with("SUNAT is unavailable: HTTP 503"), "{error}");
    assert_eq!(advice.sunat_ticket.as_deref(), Some("ticket-1"));
    assert_eq!(sends(&http), 1);
    Ok(())
}

#[laravel::test]
async fn a_failed_send_is_retried(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let http = client::fake().with(TOKEN_URL, token()).with(
        SEND_URL,
        client::sequence().push(client::response().status(500)).push(ticket()),
    );
    let mut advice = signed(&app).await;

    let run = app.workflow(workflow_for(&advice)).await;
    run.assert_retrying("send");
    app.travel(5.seconds());
    run.advance().await;

    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Sent);
    assert_eq!(sends(&http), 2);
    Ok(())
}

#[laravel::test]
async fn max_checks_ends_in_failed(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let http = client::fake()
        .with(TOKEN_URL, token())
        .with(TICKET_URL, in_process())
        .with(SEND_URL, ticket());
    let mut advice = signed(&app).await;

    let run = app.workflow(workflow_for(&advice)).await;
    for _ in 0..30 {
        run.assert_sleeping();
        app.travel(10.seconds());
        run.advance().await;
    }

    run.assert_completed();
    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Failed);
    assert_eq!(
        advice.error.as_deref(),
        Some("SUNAT is still processing ticket ticket-1; retry later.")
    );
    assert_eq!(http.sent().iter().filter(|r| r.url().contains("/envios/")).count(), 30);
    Ok(())
}

#[laravel::test]
async fn retry_with_ticket_does_not_resend(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let http = client::fake()
        .with(TOKEN_URL, token())
        .with(TICKET_URL, accepted())
        .with(SEND_URL, ticket());
    let mut advice = signed(&app).await;
    update!(advice {
        status: DespatchAdviceStatus::Sent,
        sunat_ticket: "ticket-1"
    })
    .await?;

    let run = app.workflow(workflow_for(&advice)).await;
    app.travel(10.seconds());
    run.advance().await;

    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Accepted);
    assert_eq!(sends(&http), 0);
    Ok(())
}

#[laravel::test]
async fn already_registered_ends_in_failed_not_rejected(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let mut advice = signed(&app).await;
    let at_send = client::response().status(422).json(json!({
        "cod": "422", "msg": "Error", "errors": [{ "cod": "1033", "msg": "Registrado previamente" }],
    }));
    let at_ticket = json!({
        "codRespuesta": "99",
        "error": { "numError": "1033", "desError": "Registrado previamente" },
    });
    let _http = client::fake()
        .with(TOKEN_URL, token())
        .with(TICKET_URL, at_ticket)
        .with(SEND_URL, client::sequence().push(at_send).push(ticket()));

    for _ in ["at send", "at ticket"] {
        let run = app.workflow(workflow_for(&advice)).await;
        app.travel(10.seconds());
        run.advance().await;

        advice.refresh().await?;
        assert_eq!(advice.status, DespatchAdviceStatus::Failed);
        assert_eq!(advice.sunat_response_code.as_deref(), Some("1033"));
        assert!(
            advice.error.as_deref().unwrap().contains("already has a document"),
            "{advice:?}"
        );
        update!(advice {
            status: DespatchAdviceStatus::Signed,
            sunat_response_code: None::<String>,
            error: None::<String>
        })
        .await?;
    }
    Ok(())
}

#[laravel::test]
async fn refused_send_ends_in_failed_with_the_code(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let http = client::fake().with(TOKEN_URL, token()).with(
        SEND_URL,
        client::response()
            .status(422)
            .json(json!({ "cod": "422", "msg": "Error", "errors": [{ "cod": "0155", "msg": "ZIP vacio" }] })),
    );
    let mut advice = signed(&app).await;

    app.workflow(workflow_for(&advice)).await.assert_completed();

    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Failed);
    assert_eq!(advice.sunat_response_code.as_deref(), Some("0155"));
    assert_eq!(sends(&http), 1);
    Ok(())
}

/// A second identical request can start the workflow while the first one is
/// still writing the file.
#[laravel::test]
async fn waits_for_a_signed_xml_still_being_written(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let _http = client::fake().with(TOKEN_URL, token()).with(SEND_URL, ticket());
    let mut advice = signed(&app).await;
    let xml = disk.get(&advice.signed_xml_path).await?;
    disk.delete(&advice.signed_xml_path).await?;

    let run = app.workflow(workflow_for(&advice)).await;
    run.assert_retrying("send");
    disk.put(&advice.signed_xml_path, &xml[..]).await?;
    app.travel(5.seconds());
    run.advance().await;

    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Sent);
    Ok(())
}

#[laravel::test]
async fn missing_signed_xml_ends_in_failed(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let http = client::fake().with(TOKEN_URL, token()).with(SEND_URL, ticket());
    let mut advice = signed(&app).await;
    disk.delete(&advice.signed_xml_path).await?;

    let run = app.workflow(workflow_for(&advice)).await;
    for seconds in [5, 10] {
        app.travel(seconds.seconds());
        run.advance().await;
    }

    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Failed);
    let error = advice.error.unwrap();
    assert!(error.contains("signed XML is missing"), "{error}");
    assert!(error.contains("Send the same request again"), "{error}");
    http.assert_nothing_sent();
    Ok(())
}

fn cdr_with_code(code: &str) -> String {
    let xml = String::from_utf8(read_fixture("cdr/rejected.xml")).unwrap();
    package(
        "R-20123456786-09-T001-1",
        xml.replace(">2335<", &format!(">{code}<")).as_bytes(),
    )
    .unwrap()
    .zip_base64
}

/// Runs one document whose only ticket answer is `answer`.
async fn outcome_of(app: &Application, answer: Value) -> laravel::Result<DespatchAdvice> {
    let _http = client::fake()
        .with(TOKEN_URL, token())
        .with(TICKET_URL, answer)
        .with(SEND_URL, ticket());
    let mut advice = signed(app).await;
    let run = app.workflow(workflow_for(&advice)).await;
    app.travel(10.seconds());
    run.advance().await;
    run.assert_completed();
    advice.refresh().await?;
    Ok(advice)
}

/// SUNAT's 4000 codes are observations on an accepted document.
#[laravel::test]
async fn an_observation_code_is_accepted_with_notes(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;

    let advice = outcome_of(&app, json!({ "codRespuesta": "0", "arcCdr": cdr_with_code("4155") })).await?;

    assert_eq!(advice.status, DespatchAdviceStatus::AcceptedWithNotes);
    assert_eq!(advice.sunat_response_code.as_deref(), Some("4155"));
    assert!(advice.cdr_path.is_some());
    Ok(())
}

/// Codes under 2000 are processing exceptions, not a refusal of the document.
#[laravel::test]
async fn a_processing_exception_is_failed_and_can_be_sent_again(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;

    let advice = outcome_of(
        &app,
        json!({ "codRespuesta": "99", "error": { "numError": "0109", "desError": "Servicio no disponible" } }),
    )
    .await?;

    assert_eq!(advice.status, DespatchAdviceStatus::Failed);
    assert_eq!(advice.sunat_response_code.as_deref(), Some("0109"));
    // That ticket would answer the same forever: a retry must send again.
    assert_eq!(advice.sunat_ticket, None);
    let error = advice.error.unwrap();
    assert!(
        error.contains("0109 Servicio no disponible") && error.contains("ticket-1"),
        "{error}"
    );
    Ok(())
}

#[laravel::test]
async fn a_99_without_a_reason_is_not_a_rejection(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;

    let advice = outcome_of(&app, json!({ "codRespuesta": "99" })).await?;

    assert_eq!(advice.status, DespatchAdviceStatus::Failed);
    Ok(())
}

#[laravel::test]
async fn a_99_with_a_rejecting_cdr_is_a_rejection(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;

    let advice = outcome_of(&app, json!({ "codRespuesta": "99", "arcCdr": cdr("rejected") })).await?;

    assert_eq!(advice.status, DespatchAdviceStatus::Rejected);
    assert_eq!(advice.sunat_response_code.as_deref(), Some("2335"));
    assert_eq!(
        advice.sunat_description.as_deref(),
        Some("El documento electrónico ingresado ha sido alterado")
    );
    Ok(())
}

#[laravel::test]
async fn a_finished_document_is_left_alone(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let http = client::fake().with("*", client::response().status(500));
    let mut advice = signed(&app).await;
    update!(advice {
        status: DespatchAdviceStatus::Accepted,
        sunat_ticket: "ticket-1"
    })
    .await?;

    app.workflow(workflow_for(&advice)).await.assert_completed();

    advice.refresh().await?;
    assert_eq!(advice.status, DespatchAdviceStatus::Accepted);
    http.assert_nothing_sent();
    Ok(())
}

#[laravel::test]
async fn token_is_cached_between_calls(app: Application) {
    let http = client::fake().with(
        TOKEN_URL,
        client::sequence()
            .push(token())
            .push(json!({ "access_token": "token-2", "expires_in": 3600 }))
            .push(json!({ "access_token": "token-3", "expires_in": 3600 })),
    );

    assert_eq!(sunat_token(false).await.unwrap(), "token-1");
    assert_eq!(sunat_token(false).await.unwrap(), "token-1");
    http.assert_sent_count(1);
    assert_eq!(sunat_token(true).await.unwrap(), "token-2");
    assert_eq!(sunat_token(false).await.unwrap(), "token-2");
    // Dropped a minute before SUNAT expires it.
    app.travel(3541.seconds());
    assert_eq!(sunat_token(false).await.unwrap(), "token-3");
}

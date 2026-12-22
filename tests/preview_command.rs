mod support;

use std::path::PathBuf;

use app::models::DespatchAdvice;
use app::sunat::signing::{Certificate, SigningError, sign, verify};
use app::sunat::xsd::xsd_errors;
use laravel::http::client;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::{assert_xsd_valid, fixture_json, fixture_names, read_fixture, verify_independently};

fn travel_to_fixture_day(app: &Application) {
    app.travel_to("2026-12-20T17:00:00Z".parse::<Timestamp>().unwrap());
}

/// A new, empty folder for one test.
fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("preview-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn fixture_path(name: &str) -> String {
    format!(
        "{}/tests/fixtures/despatch_advice/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn files_in(dir: &PathBuf) -> usize {
    std::fs::read_dir(dir).unwrap().count()
}

#[laravel::test]
async fn preview_writes_signed_xml(app: Application) {
    travel_to_fixture_day(&app);
    let dir = temp_dir("writes");
    let out = dir.join("nested");

    app.command_args([
        "despatch-advice:preview",
        &fixture_path("private_sale"),
        "--out",
        out.to_str().unwrap(),
    ])
    .await
    .assert_successful()
    .assert_output_contains("OK 20123456786-09-T001-1.xml — signature verified, XSD valid");

    let xml = std::fs::read_to_string(out.join("20123456786-09-T001-1.xml")).unwrap();
    verify_independently(&xml).unwrap();
    assert_xsd_valid(&xml);
}

/// The offline gate: every scenario we support goes through the real command.
#[laravel::test]
async fn preview_accepts_every_golden_scenario(app: Application) {
    travel_to_fixture_day(&app);
    let dir = temp_dir("goldens");
    let names = fixture_names();
    assert!(names.len() >= 28);

    for name in names {
        app.command_args([
            "despatch-advice:preview",
            &fixture_path(&name),
            "--out",
            dir.to_str().unwrap(),
        ])
        .await
        .assert_successful();
    }
}

#[laravel::test]
async fn preview_reports_validation_errors_and_exits_non_zero(app: Application) {
    travel_to_fixture_day(&app);
    let dir = temp_dir("invalid");
    let mut input = fixture_json("private_sale");
    input["series"] = json!("X001");
    input["items"][0]["quantity"] = json!("-1");
    let path = dir.join("input.json");
    std::fs::write(&path, input.to_string()).unwrap();
    let out = dir.join("out");

    app.command_args([
        "despatch-advice:preview",
        path.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ])
    .await
    .assert_exit_code(1)
    .assert_error_output_contains("series: ")
    .assert_error_output_contains("items[0].quantity: ");

    assert!(!out.exists());
}

#[laravel::test]
async fn preview_reports_unreadable_input(app: Application) {
    let dir = temp_dir("unreadable");
    let broken = dir.join("broken.json");
    std::fs::write(&broken, "{ not json").unwrap();

    app.command_args(["despatch-advice:preview", broken.to_str().unwrap()])
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("is not valid JSON");
    app.command_args(["despatch-advice:preview", "/nonexistent/input.json"])
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("Could not read /nonexistent/input.json");
}

fn app_with_expired_certificate() -> Application {
    app::testing::configure()
        .with_env(
            "SUNAT_CERTIFICATE_PATH",
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/certs/expired.pfx"),
        )
        .create()
}

#[laravel::test(app = app_with_expired_certificate)]
async fn preview_reports_bad_certificate(app: Application) {
    travel_to_fixture_day(&app);
    let dir = temp_dir("certificate");

    app.command_args([
        "despatch-advice:preview",
        &fixture_path("private_sale"),
        "--out",
        dir.to_str().unwrap(),
    ])
    .await
    .assert_exit_code(1)
    .assert_error_output_contains("The certificate expired on 2020-01-02");

    assert_eq!(files_in(&dir), 0);
}

#[laravel::test]
async fn preview_has_no_side_effects(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let http = client::fake();
    travel_to_fixture_day(&app);
    let dir = temp_dir("side-effects");

    app.command_args([
        "despatch-advice:preview",
        &fixture_path("private_sale"),
        "--out",
        dir.to_str().unwrap(),
    ])
    .await
    .assert_successful();

    assert_eq!(files_in(&dir), 1);
    assert_eq!(DespatchAdvice::query().count().await?, 0);
    assert!(!disk.exists("despatch-advices/20123456786-09-T001-1.xml").await?);
    http.assert_nothing_sent();
    Ok(())
}

#[laravel::test]
fn verify_accepts_only_the_untouched_document() {
    let certificate = Certificate::from_pkcs12(&read_fixture("certs/test.pfx"), "test").unwrap();
    let golden = String::from_utf8(read_fixture("despatch_advice/special_characters.xml")).unwrap();
    let xml = sign(&golden, &certificate).unwrap().xml;
    let (start, end) = ("<ds:SignatureValue>", "</ds:SignatureValue>");
    let from = xml.find(start).unwrap() + start.len();
    let to = xml.find(end).unwrap();
    let forged = format!("{}{}{}", &xml[..from], "A".repeat(to - from), &xml[to..]);

    verify(&xml, &certificate).unwrap();
    for broken in [xml.replace(">T001-", ">T002-"), forged, golden] {
        let result = verify(&broken, &certificate);
        assert!(matches!(result, Err(SigningError::InvalidSignature(_))), "{result:?}");
    }
}

#[laravel::test]
fn xsd_errors_name_the_problem() {
    let certificate = Certificate::from_pkcs12(&read_fixture("certs/test.pfx"), "test").unwrap();
    let golden = String::from_utf8(read_fixture("despatch_advice/private_sale.xml")).unwrap();
    let xml = sign(&golden, &certificate).unwrap().xml;

    assert_eq!(xsd_errors(&xml).unwrap(), Vec::<String>::new());
    let errors = xsd_errors(&xml.replace("cbc:IssueDate>", "cbc:Bogus>")).unwrap();

    assert!(errors.iter().any(|e| e.contains("Bogus")), "{errors:?}");
}

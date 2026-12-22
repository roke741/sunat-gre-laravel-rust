use app::sunat::gre_api::{GreApiError, GreClient, GreCredentials, GreEndpoints, TicketStatus};
use app::sunat::packaging::{Package, package};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::http::Method;
use laravel::http::client;
use laravel::testing::prelude::*;

const SECURITY_URL: &str = "https://security.test";
const GRE_URL: &str = "https://gre.test/v1/contribuyente/gem";

fn gre_client() -> GreClient {
    GreClient {
        endpoints: GreEndpoints {
            security_url: SECURITY_URL.into(),
            gre_url: GRE_URL.into(),
        },
        credentials: GreCredentials {
            ruc: "20123456786".into(),
            sol_user: "TESTUSER".into(),
            sol_password: "test-password".into(),
            client_id: "test-client".into(),
            client_secret: "test-secret".into(),
        },
    }
}

fn test_package() -> Package {
    package("20123456786-09-T001-1", b"<DespatchAdvice/>").unwrap()
}

fn token_response() -> serde_json::Value {
    json!({ "access_token": "test-token", "token_type": "JWT", "expires_in": 3600 })
}

#[laravel::test]
async fn token_request_shape(_app: Application) {
    let http = client::fake().with("*/oauth2/token/", token_response());

    let token = gre_client().token().await.unwrap();

    assert_eq!(token.access_token, "test-token");
    assert_eq!(token.expires_in_seconds, 3600);
    http.assert_sent_count(1);
    http.assert_sent(|request| {
        let form = request.data();
        request.method() == Method::POST
            && request.url() == "https://security.test/v1/clientessol/test-client/oauth2/token/"
            && form["grant_type"] == "password"
            && form["scope"] == "https://api-cpe.sunat.gob.pe"
            && form["client_id"] == "test-client"
            && form["client_secret"] == "test-secret"
            && form["username"] == "20123456786TESTUSER"
            && form["password"] == "test-password"
    });
}

#[laravel::test]
async fn token_401_is_unauthorized(_app: Application) {
    let _http = client::fake().with(
        "*/oauth2/token/",
        client::response()
            .status(401)
            .json(json!({ "error": "invalid_client" })),
    );

    let result = gre_client().token().await;

    assert!(matches!(result, Err(GreApiError::Unauthorized(_))), "{result:?}");
}

#[laravel::test]
async fn token_400_is_unauthorized(_app: Application) {
    let _http = client::fake().with(
        "*/oauth2/token/",
        client::response()
            .status(400)
            .json(json!({ "error": "invalid_grant", "error_description": "Usuario o contraseña incorrectos" })),
    );

    let result = gre_client().token().await;

    match result {
        Err(GreApiError::Unauthorized(message)) => assert!(message.contains("incorrectos"), "{message}"),
        other => panic!("{other:?}"),
    }
}

#[laravel::test]
async fn send_returns_ticket(_app: Application) {
    let _http = client::fake().with(
        "*/comprobantes/*",
        json!({ "numTicket": "a7b3c1d2-0001", "fecRecepcion": "2026-12-20T12:00:00" }),
    );

    let ticket = gre_client().send("test-token", &test_package()).await.unwrap();

    assert_eq!(ticket, "a7b3c1d2-0001");
}

#[laravel::test]
async fn send_body_shape(_app: Application) {
    let http = client::fake().with("*/comprobantes/*", json!({ "numTicket": "a7b3c1d2-0001" }));
    let package = test_package();

    gre_client().send("test-token", &package).await.unwrap();

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == "https://gre.test/v1/contribuyente/gem/comprobantes/20123456786-09-T001-1"
            && request.has_header("authorization", "Bearer test-token")
    });
    let body: serde_json::Value = http.sent()[0].json().unwrap();
    assert_eq!(
        body,
        json!({ "archivo": {
            "nomArchivo": "20123456786-09-T001-1.zip",
            "arcGreZip": package.zip_base64,
            "hashZip": package.hash_sha256,
        }})
    );
}

#[laravel::test]
async fn send_422_is_refused_with_the_sunat_code(_app: Application) {
    let _http = client::fake().with(
        "*/comprobantes/*",
        client::response().status(422).json(json!({
            "cod": "422",
            "msg": "Unprocessable Entity",
            "errors": [{ "cod": "1033", "msg": "El comprobante fue registrado previamente" }],
        })),
    );

    let result = gre_client().send("test-token", &test_package()).await;

    match result {
        Err(GreApiError::Refused { code, message }) => {
            assert_eq!(code, "1033");
            assert_eq!(
                message,
                "Unprocessable Entity; 1033 - El comprobante fue registrado previamente"
            );
        }
        other => panic!("{other:?}"),
    }
}

#[laravel::test]
async fn send_401_is_unauthorized(_app: Application) {
    let _http = client::fake().with("*/comprobantes/*", client::response().status(401).body(""));

    let result = gre_client().send("expired-token", &test_package()).await;

    assert!(matches!(result, Err(GreApiError::Unauthorized(_))), "{result:?}");
}

#[laravel::test]
async fn ticket_98_in_process(_app: Application) {
    let http = client::fake().with("*/comprobantes/envios/*", json!({ "codRespuesta": "98" }));

    let status = gre_client().ticket_status("test-token", "a7b3c1d2-0001").await.unwrap();

    assert!(matches!(status, TicketStatus::InProcess), "{status:?}");
    http.assert_sent(|request| {
        request.method() == Method::GET
            && request.url() == "https://gre.test/v1/contribuyente/gem/comprobantes/envios/a7b3c1d2-0001"
            && request.has_header("authorization", "Bearer test-token")
    });
}

#[laravel::test]
async fn ticket_0_accepted_with_cdr(_app: Application) {
    let cdr = b"PK cdr zip bytes".to_vec();
    let _http = client::fake().with(
        "*/comprobantes/envios/*",
        json!({ "codRespuesta": "0", "arcCdr": STANDARD.encode(&cdr), "indCdrGenerado": "1" }),
    );

    let status = gre_client().ticket_status("test-token", "a7b3c1d2-0001").await.unwrap();

    match status {
        TicketStatus::Accepted { cdr_zip } => assert_eq!(cdr_zip, cdr),
        other => panic!("{other:?}"),
    }
}

#[laravel::test]
async fn ticket_0_without_cdr_is_transient(_app: Application) {
    let _http = client::fake().with(
        "*/comprobantes/envios/*",
        json!({ "codRespuesta": "0", "indCdrGenerado": "0" }),
    );

    let result = gre_client().ticket_status("test-token", "a7b3c1d2-0001").await;

    assert!(matches!(result, Err(GreApiError::Transient(_))), "{result:?}");
}

#[laravel::test]
async fn ticket_99_rejected_with_error(_app: Application) {
    let cdr = b"PK rejection cdr".to_vec();
    let _http = client::fake().with(
        "*/comprobantes/envios/*",
        json!({
            "codRespuesta": "99",
            "error": { "numError": "2335", "desError": "El documento electrónico ingresado ha sido alterado" },
            "arcCdr": STANDARD.encode(&cdr),
            "indCdrGenerado": "1",
        }),
    );

    let status = gre_client().ticket_status("test-token", "a7b3c1d2-0001").await.unwrap();

    match status {
        TicketStatus::Rejected { cdr_zip, code, message } => {
            assert_eq!(cdr_zip, Some(cdr));
            assert_eq!(code, "2335");
            assert_eq!(message, "El documento electrónico ingresado ha sido alterado");
        }
        other => panic!("{other:?}"),
    }
}

#[laravel::test]
async fn ticket_99_without_cdr(_app: Application) {
    let _http = client::fake().with(
        "*/comprobantes/envios/*",
        json!({ "codRespuesta": "99", "error": { "numError": 1034, "desError": "Nombre del archivo no coincide" }, "indCdrGenerado": "0" }),
    );

    let status = gre_client().ticket_status("test-token", "a7b3c1d2-0001").await.unwrap();

    match status {
        TicketStatus::Rejected { cdr_zip, code, .. } => {
            assert_eq!(cdr_zip, None);
            assert_eq!(code, "1034");
        }
        other => panic!("{other:?}"),
    }
}

#[laravel::test]
async fn unknown_ticket_code_is_transient(_app: Application) {
    let _http = client::fake().with("*/comprobantes/envios/*", json!({ "codRespuesta": "57" }));

    let result = gre_client().ticket_status("test-token", "a7b3c1d2-0001").await;

    assert!(matches!(result, Err(GreApiError::Transient(_))), "{result:?}");
}

#[laravel::test]
async fn html_or_empty_body_is_transient(_app: Application) {
    for response in [
        client::response()
            .status(200)
            .body("<html><body>Mantenimiento</body></html>"),
        client::response().status(200).body(""),
    ] {
        let _http = client::fake().with("*/comprobantes/envios/*", response);

        let result = gre_client().ticket_status("test-token", "a7b3c1d2-0001").await;

        assert!(matches!(result, Err(GreApiError::Transient(_))), "{result:?}");
    }
}

#[laravel::test]
async fn server_500_is_transient(_app: Application) {
    let _http = client::fake()
        .with(
            "*/oauth2/token/",
            client::response().status(503).body("<html>oops</html>"),
        )
        .with(
            "*/comprobantes/*",
            client::response()
                .status(500)
                .json(json!({ "cod": "500", "msg": "Internal Server Error" })),
        );
    let gre = gre_client();

    let token = gre.token().await;
    let send = gre.send("test-token", &test_package()).await;
    let status = gre.ticket_status("test-token", "a7b3c1d2-0001").await;

    assert!(matches!(token, Err(GreApiError::Transient(_))), "{token:?}");
    assert!(matches!(send, Err(GreApiError::Transient(_))), "{send:?}");
    assert!(matches!(status, Err(GreApiError::Transient(_))), "{status:?}");
}

#[laravel::test]
async fn connection_failure_is_transient(_app: Application) {
    let _http = client::fake()
        .with("*/oauth2/token/", client::failed_connection())
        .with("*/comprobantes/*", client::failed_connection());
    let gre = gre_client();

    let token = gre.token().await;
    let send = gre.send("test-token", &test_package()).await;

    assert!(matches!(token, Err(GreApiError::Transient(_))), "{token:?}");
    assert!(matches!(send, Err(GreApiError::Transient(_))), "{send:?}");
}

#[laravel::test]
async fn path_segments_are_percent_encoded(_app: Application) {
    let http = client::fake()
        .with("*/comprobantes/envios/*", json!({ "codRespuesta": "98" }))
        .with("*/oauth2/token/", token_response());
    let mut gre = gre_client();
    gre.credentials.client_id = "id/with space".into();

    gre.token().await.unwrap();
    gre.ticket_status("test-token", "../ticket?x").await.unwrap();

    http.assert_sent(|request| request.url() == "https://security.test/v1/clientessol/id%2Fwith%20space/oauth2/token/");
    http.assert_sent(|request| {
        request.url() == "https://gre.test/v1/contribuyente/gem/comprobantes/envios/..%2Fticket%3Fx"
    });
}

#[laravel::test]
async fn debug_output_hides_secrets(_app: Application) {
    let _http = client::fake().with("*/oauth2/token/", token_response());
    let gre = gre_client();
    let token = gre.token().await.unwrap();

    let debug = format!("{gre:?} {token:?}");

    for secret in ["test-password", "test-secret", "test-token"] {
        assert!(!debug.contains(secret), "{secret} leaked: {debug}");
    }
}

#[laravel::test]
async fn ticket_json_without_code_is_transient(_app: Application) {
    let _http = client::fake().with("*/comprobantes/envios/*", json!({}));

    let result = gre_client().ticket_status("test-token", "a7b3c1d2-0001").await;

    assert!(matches!(result, Err(GreApiError::Transient(_))), "{result:?}");
}

#[laravel::test]
async fn unknown_ticket_is_refused(_app: Application) {
    let _http = client::fake().with(
        "*/comprobantes/envios/*",
        client::response()
            .status(404)
            .json(json!({ "cod": "404", "msg": "No se encontro el ticket" })),
    );

    let result = gre_client().ticket_status("test-token", "a7b3c1d2-0001").await;

    match result {
        Err(GreApiError::Refused { code, message }) => {
            assert_eq!(code, "404");
            assert_eq!(message, "No se encontro el ticket");
        }
        other => panic!("{other:?}"),
    }
}

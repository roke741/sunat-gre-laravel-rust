//! Client for SUNAT's GRE REST API: token, send, ticket status.
//!
//! Wire format follows xhandler-rust's `xsender/rest.rs` (Apache-2.0), read
//! as a reference. No retries here: the workflow retries transient errors.

mod models;

pub use models::{GreApiError, GreCredentials, GreEndpoints, TicketStatus, Token};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::http::client::{self, PendingRequest, Response};
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::sunat::packaging::Package;

const TOKEN_SCOPE: &str = "https://api-cpe.sunat.gob.pe";
const DEFAULT_TOKEN_LIFETIME_SECONDS: u64 = 3600;

#[derive(Debug, Clone)]
pub struct GreClient {
    pub endpoints: GreEndpoints,
    pub credentials: GreCredentials,
}

impl GreClient {
    pub async fn token(&self) -> Result<Token, GreApiError> {
        let credentials = &self.credentials;
        let username = format!("{}{}", credentials.ruc, credentials.sol_user);
        let request = client::post("{+base}/v1/clientessol/{client_id}/oauth2/token/")
            .url_parameters([
                ("base", self.endpoints.security_url.as_str()),
                ("client_id", credentials.client_id.as_str()),
            ])
            .form([
                ("grant_type", "password"),
                ("scope", TOKEN_SCOPE),
                ("client_id", &credentials.client_id),
                ("client_secret", &credentials.client_secret),
                ("username", &username),
                ("password", &credentials.sol_password),
            ]);
        let response = send(request).await?;

        if matches!(response.status().as_u16(), 400 | 401) {
            let json = response.json::<Value>().unwrap_or_default();
            let reason = text(&json["error_description"])
                .or_else(|| text(&json["error"]))
                .unwrap_or_else(|| summary(&response));
            return Err(GreApiError::Unauthorized(reason));
        }
        let json = json_body(&response)?;
        let access_token = text(&json["access_token"])
            .ok_or_else(|| GreApiError::Transient(format!("no access token in {}", summary(&response))))?;

        Ok(Token {
            access_token,
            expires_in_seconds: json["expires_in"].as_u64().unwrap_or(DEFAULT_TOKEN_LIFETIME_SECONDS),
        })
    }

    /// Sends the package and returns SUNAT's ticket number.
    pub async fn send(&self, token: &str, package: &Package) -> Result<String, GreApiError> {
        let name = package.zip_name.strip_suffix(".zip").unwrap_or(&package.zip_name);
        let request = client::post("{+base}/comprobantes/{name}")
            .url_parameters([("base", self.endpoints.gre_url.as_str()), ("name", name)])
            .token(token)
            .json(json!({ "archivo": {
                "nomArchivo": package.zip_name,
                "arcGreZip": package.zip_base64,
                "hashZip": package.hash_sha256,
            }}));
        let response = authorized(send(request).await?)?;
        let json = json_body(&response)?;

        if let Some(ticket) = text(&json["numTicket"]) {
            return Ok(ticket);
        }
        Err(refusal(&json).unwrap_or_else(|| GreApiError::Transient(format!("no ticket in {}", summary(&response)))))
    }

    pub async fn ticket_status(&self, token: &str, ticket: &str) -> Result<TicketStatus, GreApiError> {
        let request = client::get("{+base}/comprobantes/envios/{ticket}")
            .url_parameters([("base", self.endpoints.gre_url.as_str()), ("ticket", ticket)])
            .token(token);
        let response = authorized(send(request).await?)?;
        let json = json_body(&response)?;

        match text(&json["codRespuesta"]).as_deref() {
            Some("98") => Ok(TicketStatus::InProcess),
            Some("0") => match cdr_zip(&json)? {
                Some(cdr_zip) => Ok(TicketStatus::Accepted { cdr_zip }),
                None => Err(GreApiError::Transient(
                    "accepted, but the CDR is not available yet".into(),
                )),
            },
            Some("99") => Ok(TicketStatus::Rejected {
                cdr_zip: cdr_zip(&json)?,
                code: text(&json["error"]["numError"]).unwrap_or_else(|| "99".into()),
                message: text(&json["error"]["desError"]).unwrap_or_default(),
            }),
            Some(other) => Err(GreApiError::Transient(format!("unknown codRespuesta {other}"))),
            None => Err(refusal(&json)
                .unwrap_or_else(|| GreApiError::Transient(format!("no codRespuesta in {}", summary(&response))))),
        }
    }
}

async fn send(request: PendingRequest) -> Result<Response, GreApiError> {
    request
        .timeout(30.seconds())
        .await
        .map_err(|error| GreApiError::Transient(error.to_string()))
}

fn authorized(response: Response) -> Result<Response, GreApiError> {
    if response.status().as_u16() == 401 {
        return Err(GreApiError::Unauthorized("SUNAT refused the access token".into()));
    }
    Ok(response)
}

/// Server errors and bodies that are not JSON (maintenance pages, empty
/// answers) are transient: the request may succeed if tried again.
fn json_body(response: &Response) -> Result<Value, GreApiError> {
    if response.status().is_server_error() {
        return Err(GreApiError::Transient(summary(response)));
    }
    response
        .json::<Value>()
        .map_err(|_| GreApiError::Transient(format!("not JSON: {}", summary(response))))
}

/// SUNAT's REST error body: `{"cod","msg","errors":[{"cod","msg"}]}`. The
/// first detailed code (such as 1033, already registered) is the one to act on.
fn refusal(json: &Value) -> Option<GreApiError> {
    let general = text(&json["cod"]).or_else(|| text(&json["status"]))?;
    let errors = json["errors"].as_array().map(Vec::as_slice).unwrap_or_default();
    let code = errors.first().and_then(|error| text(&error["cod"])).unwrap_or(general);
    let message = text(&json["msg"])
        .or_else(|| text(&json["message"]))
        .into_iter()
        .chain(errors.iter().map(|error| {
            format!(
                "{} - {}",
                text(&error["cod"]).unwrap_or_default(),
                text(&error["msg"]).unwrap_or_default()
            )
        }))
        .collect::<Vec<_>>()
        .join("; ");
    Some(GreApiError::Refused { code, message })
}

fn cdr_zip(json: &Value) -> Result<Option<Vec<u8>>, GreApiError> {
    text(&json["arcCdr"])
        .map(|encoded| {
            STANDARD
                .decode(encoded)
                .map_err(|error| GreApiError::Transient(format!("the CDR is not valid base64: {error}")))
        })
        .transpose()
}

/// SUNAT sends some codes as numbers and others as strings.
fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn summary(response: &Response) -> String {
    let body: String = response.text().chars().take(120).collect();
    format!("HTTP {} {}", response.status().as_u16(), body.trim())
}

//! Issues despatch advices: validate, render, sign and store.

use laravel::model::{FoundOrCreated, create};
use laravel::storage;
use laravel::time::civil::DateTime;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::config::sunat::Sunat;
use crate::models::{DespatchAdvice, DespatchAdviceStatus};
use crate::sunat::documents::{Issuer, KNOWN_UNSUPPORTED, PreparedDocument, ValidationErrors, check_characters, find};
use crate::sunat::packaging::file_name;
use crate::sunat::signing::{Certificate, SignedXml, SigningError, sign};
use crate::sunat::xml::XmlRenderer;

#[derive(Debug, thiserror::Error)]
pub enum IssueError {
    #[error("The given data was invalid.")]
    Validation(ValidationErrors),
    #[error("The document type \"{0}\" is not supported yet.")]
    UnsupportedType(String),
    #[error("Another document with this series and number already exists.")]
    Conflict,
    #[error(transparent)]
    Signing(#[from] SigningError),
    #[error("{0}")]
    Internal(String),
}

#[derive(Debug)]
pub enum IssueOutcome {
    Created(DespatchAdvice),
    Existing(DespatchAdvice),
}

/// Validates, renders and signs the input without touching the database, the
/// disk or the network.
pub fn build_signed(input: &Value) -> Result<(PreparedDocument, SignedXml), IssueError> {
    let sunat = laravel::config().section::<Sunat>().clone();
    let key = document_type(input)?;
    let document_type = find(key).ok_or_else(|| {
        if KNOWN_UNSUPPORTED.contains(&key) {
            IssueError::UnsupportedType(key.to_string())
        } else {
            invalid_type("The type is not valid.")
        }
    })?;
    check_characters(input).map_err(IssueError::Validation)?;
    let issuer = Issuer {
        ruc: sunat.ruc.clone(),
        name: sunat.company_name.clone(),
    };

    let document = document_type
        .prepare(input, &issuer, lima_now()?)
        .map_err(IssueError::Validation)?;
    let xml = XmlRenderer::embedded()
        .render(document.template, &document.context)
        .map_err(internal)?;
    let signed = sign(&xml, &load_certificate(&sunat)?)?;

    Ok((document, signed))
}

/// Signs and stores a document, without sending it. Repeating an input
/// returns its record; reusing its number for another input is a conflict.
pub async fn issue(input: Value) -> Result<IssueOutcome, IssueError> {
    let outcome = find_or_create(input).await?;
    if let IssueOutcome::Existing(advice) = &outcome {
        // The record is valid either way; without its XML the send flow
        // reports the problem.
        if let Err(error) = restore_missing_xml(advice).await {
            tracing::warn!("could not restore the XML of despatch advice {}: {error}", advice.id);
        }
    }
    Ok(outcome)
}

async fn find_or_create(input: Value) -> Result<IssueOutcome, IssueError> {
    let input_hash = hash(&input);
    // Before validating: a client may repeat a request after the issue date
    // window closed, and must still get its record.
    let repeated = DespatchAdvice::query()
        .filter(DespatchAdvice::input_hash.eq(&input_hash))
        .first()
        .await
        .map_err(internal)?;
    if let Some(advice) = repeated {
        return Ok(IssueOutcome::Existing(advice));
    }

    let (document, signed) = build_signed(&input)?;
    let number = i32::try_from(document.number).map_err(internal)?;
    let ruc = laravel::config().section::<Sunat>().ruc.clone();
    let name = file_name(&ruc, document.type_code, &document.series, document.number);
    let path = format!("despatch-advices/{name}.xml");
    let document_type = document_type(&input)?.to_string();

    let record = DespatchAdvice::first_or_create(
        DespatchAdvice::type_code.eq(document.type_code)
            & DespatchAdvice::series.eq(&document.series)
            & DespatchAdvice::number.eq(number),
        create!(DespatchAdvice {
            document_type,
            issue_date: document.issue_date,
            input,
            input_hash: &input_hash,
            status: DespatchAdviceStatus::Signed,
            signed_xml_path: &path,
            digest_value: signed.digest_value,
            ..
        }),
    )
    .found_or_created()
    .await
    .map_err(internal)?;

    match record {
        FoundOrCreated::Found(advice) if advice.input_hash == input_hash => Ok(IssueOutcome::Existing(advice)),
        FoundOrCreated::Found(_) => Err(IssueError::Conflict),
        // Only the request that won the number writes the file, so a
        // conflicting one can never replace a signed XML.
        FoundOrCreated::Created(advice) => match store(&path, &signed.xml).await {
            Ok(()) => Ok(IssueOutcome::Created(advice)),
            Err(error) => {
                advice.delete().await.map_err(internal)?;
                Err(internal(error))
            }
        },
    }
}

/// Writes the XML again when the request that created the record died, or lost
/// its database connection, before writing it. Only for a document SUNAT never
/// got, and only if it comes out identical.
async fn restore_missing_xml(advice: &DespatchAdvice) -> Result<(), IssueError> {
    let never_sent = advice.sunat_ticket.is_none()
        && matches!(
            advice.status,
            DespatchAdviceStatus::Signed | DespatchAdviceStatus::Failed
        );
    let path = &advice.signed_xml_path;
    let disk = storage::disk("local").map_err(internal)?;
    if !never_sent || disk.exists(path).await.map_err(internal)? {
        return Ok(());
    }

    let (_, signed) = build_signed(&advice.input)?;
    if signed.digest_value != advice.digest_value {
        return Err(internal("it would differ from the original"));
    }
    store(path, &signed.xml).await.map_err(internal)
}

async fn store(path: &str, xml: &str) -> laravel::Result<()> {
    storage::disk("local")?.put(path, xml.as_bytes()).await?;
    Ok(())
}

fn document_type(input: &Value) -> Result<&str, IssueError> {
    match &input["type"] {
        Value::String(key) => Ok(key),
        Value::Null => Err(invalid_type("The type field is required.")),
        _ => Err(invalid_type("The type field has an invalid type: expected a string.")),
    }
}

fn invalid_type(message: &str) -> IssueError {
    IssueError::Validation(ValidationErrors::single("type", message))
}

pub fn load_certificate(sunat: &Sunat) -> Result<Certificate, SigningError> {
    let path = &sunat.certificate_path;
    let file = std::fs::read(path).map_err(|error| {
        // The error reaches API clients; the server path stays in the log.
        tracing::error!("could not read the certificate {}: {error}", path.display());
        SigningError::InvalidCertificate("the file could not be read".into())
    })?;
    Certificate::from_pkcs12(&file, &sunat.certificate_password)
}

/// SUNAT checks issue dates against Peruvian time.
fn lima_now() -> Result<DateTime, IssueError> {
    let now = laravel::now().in_tz("America/Lima").map_err(internal)?;
    Ok(now.datetime())
}

/// SHA-256 of the input with its keys sorted, so key order is irrelevant.
fn hash(input: &Value) -> String {
    let mut canonical = input.clone();
    canonical.sort_all_objects();
    Sha256::digest(canonical.to_string())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn internal(error: impl ToString) -> IssueError {
    IssueError::Internal(error.to_string())
}

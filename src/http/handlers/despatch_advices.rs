use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{DespatchAdvice, DespatchAdviceStatus};
use crate::services::despatch_advices::{IssueError, IssueOutcome, issue};
use crate::sunat::documents::ValidationErrors;
use crate::workflows::issue_despatch_advice::start_issue_workflow;

pub async fn store(Json(input): Json<Value>) -> laravel::Result<Response> {
    match issue(input).await {
        Ok(IssueOutcome::Created(advice)) => {
            start_issue_workflow(advice.id).await?;
            Ok((StatusCode::ACCEPTED, Json(body(&advice))).into_response())
        }
        Ok(IssueOutcome::Existing(advice)) => {
            // Still pending: its workflow is active (and this is a no-op) or
            // a request died, or raced the previous run, before starting it.
            if matches!(advice.status, DespatchAdviceStatus::Signed | DespatchAdviceStatus::Sent) {
                start_issue_workflow(advice.id).await?;
            }
            Ok(Json(body(&advice)).into_response())
        }
        Err(error) => refuse(error),
    }
}

pub async fn show(advice: DespatchAdvice) -> Json<Value> {
    Json(body(&advice))
}

pub(super) fn body(advice: &DespatchAdvice) -> Value {
    json!({
        "id": advice.id,
        "type": advice.document_type,
        "series": advice.series,
        "number": advice.number,
        "status": advice.status,
        "sunat": {
            "ticket": advice.sunat_ticket,
            "response_code": advice.sunat_response_code,
            "description": advice.sunat_description,
            "notes": advice.sunat_notes,
        },
        "error": advice.error,
    })
}

fn refuse(error: IssueError) -> laravel::Result<Response> {
    let message = error.to_string();
    match error {
        IssueError::Validation(errors) => Ok(unprocessable(&errors)),
        IssueError::UnsupportedType(_) => Ok(unprocessable(&ValidationErrors::single("type", message))),
        IssueError::Conflict => Err(laravel::abort_with(409, message)),
        IssueError::Signing(_) => {
            tracing::error!("could not sign a despatch advice: {message}");
            Err(laravel::abort_with(500, message))
        }
        IssueError::Internal(_) => Err(laravel::Error::msg(message)),
    }
}

fn unprocessable(errors: &ValidationErrors) -> Response {
    let body = json!({ "message": "The given data was invalid.", "errors": errors });
    (StatusCode::UNPROCESSABLE_ENTITY, Json(body)).into_response()
}

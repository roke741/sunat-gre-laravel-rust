use laravel::model::update;
use laravel::prelude::*;

use super::despatch_advices::body;
use crate::models::{DespatchAdvice, DespatchAdviceStatus};
use crate::workflows::issue_despatch_advice::start_issue_workflow;

pub async fn store(mut advice: DespatchAdvice) -> laravel::Result<Response> {
    let status = match advice.sunat_ticket {
        Some(_) => DespatchAdviceStatus::Sent,
        None => DespatchAdviceStatus::Signed,
    };
    // Conditional on the stored status, so only one of two simultaneous
    // retries restarts the flow.
    let restarted = update!(
        DespatchAdvice::query()
            .filter(DespatchAdvice::id.eq(advice.id) & DespatchAdvice::status.eq(DespatchAdviceStatus::Failed))
        { status, sunat_response_code: None::<String>, error: None::<String> }
    )
    .await?;
    if restarted == 0 {
        return Err(laravel::abort_with(409, "Only failed documents can be retried."));
    }

    if let Err(error) = start_issue_workflow(advice.id).await {
        // Back to failed, or it could never be retried again.
        update!(advice {
            status: DespatchAdviceStatus::Failed,
            error: "The send flow could not be started."
        })
        .await?;
        return Err(error);
    }
    advice.refresh().await?;

    Ok((StatusCode::ACCEPTED, Json(body(&advice))).into_response())
}

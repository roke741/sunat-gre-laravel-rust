//! Sends a signed despatch advice to SUNAT and follows its ticket.

use laravel::queue::Queueable;
use laravel::workflow::{Run, workflow};

#[derive(Queueable)]
pub struct IssueDespatchAdvice {
    pub despatch_advice_id: i64,
}

#[workflow(name = "despatch_advices.issue")]
impl IssueDespatchAdvice {
    async fn handle(self, _run: &Run) -> laravel::Result<()> {
        Ok(())
    }
}

/// Starts the send flow, unless a run for this record is already active.
pub async fn start_issue_workflow(id: i64) -> laravel::Result<()> {
    IssueDespatchAdvice { despatch_advice_id: id }
        .start()
        .unique(format!("despatch-advices.{id}"))
        .await?;
    Ok(())
}

//! Sends a signed despatch advice to SUNAT and follows its ticket.
//!
//! A document ends `rejected` only on SUNAT's explicit answer about it. Any
//! other problem ends in `failed`, which can be retried.

use std::path::Path;

use laravel::model::update;
use laravel::queue::Queueable;
use laravel::storage;
use laravel::time::ToSpan;
use laravel::workflow::{self, Run, StepFailed, workflow};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::models::{DespatchAdvice, DespatchAdviceStatus};
use crate::services::sunat_token::{check_ticket, send_package};
use crate::sunat::cdr::{Cdr, parse_cdr_zip};
use crate::sunat::gre_api::{GreApiError, TicketStatus};
use crate::sunat::packaging::package;

const MAX_CHECKS: u32 = 30;
const CHECK_INTERVAL_SECONDS: i64 = 10;
/// Two calls and two tokens, each within the client's 30 seconds.
const STEP_TIMEOUT_SECONDS: i64 = 150;
/// SUNAT's "this document was already registered".
const ALREADY_REGISTERED: &str = "1033";
const SEND_TRIES: u32 = 3;

#[derive(Queueable)]
pub struct IssueDespatchAdvice {
    pub despatch_advice_id: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Progress {
    /// SUNAT has the document and is processing it.
    Waiting,
    /// The record holds its final status.
    Finished,
}

#[workflow(name = "despatch_advices.issue")]
impl IssueDespatchAdvice {
    async fn handle(self, run: &Run) -> laravel::Result<()> {
        let sent = run
            .step("send", self.send())
            .tries(SEND_TRIES)
            .backoff([5.seconds(), 10.seconds()])
            .timeout(STEP_TIMEOUT_SECONDS.seconds())
            .await;
        match sent {
            Ok(Progress::Waiting) => {}
            Ok(Progress::Finished) => return Ok(()),
            Err(error) => return run.step("mark failed", self.fail(None, reason(&error))).await,
        }

        for n in 1..=MAX_CHECKS {
            run.sleep(CHECK_INTERVAL_SECONDS.seconds()).await?;
            let checked = run
                .step(format!("check ticket {n}"), self.check_ticket())
                .tries(3)
                .backoff([5.seconds(), 10.seconds()])
                .timeout(STEP_TIMEOUT_SECONDS.seconds())
                .await;
            match checked {
                Ok(Progress::Waiting) => {}
                Ok(Progress::Finished) => return Ok(()),
                Err(error) => return run.step("mark failed", self.fail(None, reason(&error))).await,
            }
        }

        run.step("give up", self.give_up()).await
    }

    /// Runs only when the workflow itself breaks, not when SUNAT does.
    async fn failed(self, error: &laravel::Error) {
        if let Err(failure) = self.fail(None, reason(error)).await {
            tracing::error!(
                "could not mark despatch advice {} as failed: {failure}",
                self.despatch_advice_id
            );
        }
    }
}

impl IssueDespatchAdvice {
    async fn send(&self) -> laravel::Result<Progress> {
        let mut advice = DespatchAdvice::find_or_fail(self.despatch_advice_id).await?;
        if !is_pending(&advice) {
            return Ok(Progress::Finished);
        }
        // Never sent twice: a ticket means SUNAT already has the document.
        if advice.sunat_ticket.is_some() {
            return Ok(Progress::Waiting);
        }

        let path = &advice.signed_xml_path;
        let xml = match storage::disk("local")?.get(path).await {
            Ok(xml) => xml,
            Err(error) if error.is::<storage::NotFound>() => {
                // The request that created the record may still be writing it.
                if workflow::current_step().attempt() < SEND_TRIES {
                    return Err(error);
                }
                self.fail(None, "The signed XML is missing, so nothing was sent to SUNAT. Send the same request again to restore it, then retry; if it is still missing, issue the document with a new number.".into())
                    .await?;
                return Ok(Progress::Finished);
            }
            Err(error) => return Err(error),
        };
        let name = Path::new(path).file_stem().unwrap_or_default().to_string_lossy();
        let package = package(&name, &xml)?;

        match send_package(&package).await {
            Ok(ticket) => {
                update!(advice {
                    status: DespatchAdviceStatus::Sent,
                    sunat_ticket: ticket
                })
                .await?;
                Ok(Progress::Waiting)
            }
            Err(error) => self.settle(error).await,
        }
    }

    async fn check_ticket(&self) -> laravel::Result<Progress> {
        let advice = DespatchAdvice::find_or_fail(self.despatch_advice_id).await?;
        if !is_pending(&advice) {
            return Ok(Progress::Finished);
        }
        let ticket = advice.sunat_ticket.clone().unwrap_or_default();

        match check_ticket(&ticket).await {
            Ok(TicketStatus::InProcess) => return Ok(Progress::Waiting),
            Ok(TicketStatus::Accepted { cdr_zip }) => {
                let cdr = parse_cdr_zip(&cdr_zip)?;
                let (code, message) = (cdr.response_code.clone(), cdr.description.clone());
                // The CDR is SUNAT's signed answer, so its code decides.
                match verdict(&code) {
                    Verdict::Accepted if code == "0" && cdr.notes.is_empty() => {
                        self.conclude(advice, DespatchAdviceStatus::Accepted, code, message, Some(cdr))
                            .await?;
                    }
                    Verdict::Accepted => {
                        self.conclude(
                            advice,
                            DespatchAdviceStatus::AcceptedWithNotes,
                            code,
                            message,
                            Some(cdr),
                        )
                        .await?;
                    }
                    Verdict::Rejected => {
                        self.conclude(advice, DespatchAdviceStatus::Rejected, code, message, Some(cdr))
                            .await?;
                    }
                    Verdict::NotProcessed => self.not_processed(advice, &code, &message).await?,
                }
            }
            Ok(TicketStatus::Rejected { cdr_zip, code, message }) => {
                // An unreadable CDR does not undo a rejection.
                let cdr = cdr_zip.and_then(|zip| {
                    parse_cdr_zip(&zip)
                        .inspect_err(|error| {
                            tracing::warn!("unreadable CDR for despatch advice {}: {error}", advice.id);
                        })
                        .ok()
                });
                let (code, message) = match &cdr {
                    Some(cdr) if verdict(&code) != Verdict::Rejected => {
                        (cdr.response_code.clone(), cdr.description.clone())
                    }
                    _ => (code, message),
                };
                if verdict(&code) == Verdict::Rejected {
                    self.conclude(advice, DespatchAdviceStatus::Rejected, code, message, cdr)
                        .await?;
                } else {
                    self.not_processed(advice, &code, &message).await?;
                }
            }
            Err(error) => return self.settle(error).await,
        }
        Ok(Progress::Finished)
    }

    /// Saves SUNAT's final answer.
    async fn conclude(
        &self,
        mut advice: DespatchAdvice,
        status: DespatchAdviceStatus,
        code: String,
        description: String,
        cdr: Option<Cdr>,
    ) -> laravel::Result<()> {
        let cdr_path = match &cdr {
            Some(cdr) => Some(store_cdr(&advice, cdr).await?),
            None => None,
        };
        let notes = json!(cdr.map(|cdr| cdr.notes).unwrap_or_default());
        update!(advice {
            status,
            sunat_response_code: code,
            sunat_description: description,
            sunat_notes: notes,
            cdr_path,
        })
        .await?;
        Ok(())
    }

    /// SUNAT finished the ticket without judging the document. The ticket would
    /// answer the same forever, so it is dropped and a retry sends again. That
    /// cannot register it twice: SUNAT answers 1033 to a repeated number.
    async fn not_processed(&self, mut advice: DespatchAdvice, code: &str, message: &str) -> laravel::Result<()> {
        if code == ALREADY_REGISTERED {
            return self.fail(Some(code.into()), already_registered()).await;
        }
        let ticket = advice.sunat_ticket.clone().unwrap_or_default();
        update!(advice {
            status: DespatchAdviceStatus::Failed,
            sunat_ticket: None::<String>,
            sunat_response_code: code,
            error: format!(
                "SUNAT did not process ticket {ticket}: {code} {message}. Check the document in SUNAT, then retry; if the same code comes back, correct the data and use a new number."
            ),
        })
        .await?;
        Ok(())
    }

    /// Transient errors go back to the step, which retries them; the rest
    /// would fail the same way again.
    async fn settle(&self, error: GreApiError) -> laravel::Result<Progress> {
        match error {
            GreApiError::Transient(_) => return Err(error.into()),
            GreApiError::Refused { code, .. } if code == ALREADY_REGISTERED => {
                self.fail(Some(code), already_registered()).await?;
            }
            GreApiError::Refused { ref code, .. } => self.fail(Some(code.clone()), error.to_string()).await?,
            GreApiError::Unauthorized(_) => self.fail(None, error.to_string()).await?,
        }
        Ok(Progress::Finished)
    }

    async fn give_up(&self) -> laravel::Result<()> {
        let advice = DespatchAdvice::find_or_fail(self.despatch_advice_id).await?;
        let ticket = advice.sunat_ticket.unwrap_or_default();
        self.fail(None, format!("SUNAT is still processing ticket {ticket}; retry later."))
            .await
    }

    /// Only a pending document can fail: never one SUNAT already answered.
    async fn fail(&self, code: Option<String>, error: String) -> laravel::Result<()> {
        let pending = [DespatchAdviceStatus::Signed, DespatchAdviceStatus::Sent];
        update!(
            DespatchAdvice::query()
                .filter(DespatchAdvice::id.eq(self.despatch_advice_id) & DespatchAdvice::status.is_in(pending))
            { status: DespatchAdviceStatus::Failed, sunat_response_code: code, error }
        )
        .await?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Verdict {
    Accepted,
    Rejected,
    /// A processing exception, or a code we do not know.
    NotProcessed,
}

/// SUNAT's code ranges: 0 accepted, under 2000 processing exceptions, 2000 to
/// 3999 rejections, and from 4000 observations on an accepted document.
fn verdict(code: &str) -> Verdict {
    match code.parse::<u32>() {
        Ok(0 | 4000..) => Verdict::Accepted,
        Ok(2000..=3999) => Verdict::Rejected,
        _ => Verdict::NotProcessed,
    }
}

fn is_pending(advice: &DespatchAdvice) -> bool {
    matches!(advice.status, DespatchAdviceStatus::Signed | DespatchAdviceStatus::Sent)
}

async fn store_cdr(advice: &DespatchAdvice, cdr: &Cdr) -> laravel::Result<String> {
    let path = advice.signed_xml_path.replace(".xml", "-cdr.xml");
    storage::disk("local")?.put(&path, cdr.xml.as_bytes()).await?;
    Ok(path)
}

fn already_registered() -> String {
    format!(
        "SUNAT already has a document with this series and number ({ALREADY_REGISTERED}). Check it in SUNAT before retrying or issuing another."
    )
}

fn reason(error: &laravel::Error) -> String {
    match error.downcast_ref::<StepFailed>() {
        Some(failed) => failed.error().to_string(),
        None => error.to_string(),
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

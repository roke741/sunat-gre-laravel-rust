use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DespatchAdviceStatus {
    Signed,
    Sent,
    Accepted,
    AcceptedWithNotes,
    Rejected,
    Failed,
}

#[model(table = "despatch_advices")]
pub struct DespatchAdvice {
    pub id: i64,
    /// Key of the document type, such as `sender`.
    #[column("type")]
    pub document_type: String,
    /// SUNAT's catalog 01 code, such as `09`.
    pub type_code: String,
    pub series: String,
    pub number: i32,
    pub issue_date: Date,
    pub input: Value,
    pub input_hash: String,
    pub status: DespatchAdviceStatus,
    pub signed_xml_path: String,
    pub digest_value: String,
    pub sunat_ticket: Option<String>,
    pub sunat_response_code: Option<String>,
    pub sunat_description: Option<String>,
    #[default]
    pub sunat_notes: Value,
    pub cdr_path: Option<String>,
    pub error: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

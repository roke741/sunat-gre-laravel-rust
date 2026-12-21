//! Despatch advice input, shared by the sender GRE and the future carrier GRE.
//!
//! Dates, times and decimals stay as received here; the document rules parse
//! and report them with field-specific messages.

mod rules;
pub mod sender;

pub use rules::validate_sender;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DespatchAdviceInput {
    #[serde(rename = "type")]
    pub document_type: String,
    pub series: String,
    pub number: u32,
    pub issue_date: String,
    pub issue_time: Option<String>,
    pub note: Option<String>,
    pub issuer: Option<IssuerAuthorization>,
    pub recipient: Party,
    pub buyer: Option<Party>,
    pub supplier: Option<Party>,
    pub transfer: Transfer,
    pub origin: Location,
    pub destination: Location,
    pub port: Option<Port>,
    pub carrier: Option<Carrier>,
    #[serde(default)]
    pub vehicles: Vec<Vehicle>,
    #[serde(default)]
    pub drivers: Vec<Driver>,
    #[serde(default)]
    pub containers: Vec<Container>,
    #[serde(default)]
    pub items: Vec<Item>,
    #[serde(default)]
    pub related_documents: Vec<RelatedDocument>,
}

/// Optional special authorization of the issuer; RUC and name come from config.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IssuerAuthorization {
    pub authorization_number: Option<String>,
    pub authorization_entity: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Party {
    pub document_type: Option<String>,
    pub document_number: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Transfer {
    pub reason_code: Option<String>,
    pub reason_description: Option<String>,
    pub transport_mode: Option<String>,
    pub start_date: Option<String>,
    pub carrier_handover_date: Option<String>,
    pub gross_weight: Option<Value>,
    pub weight_unit: Option<String>,
    pub items_gross_weight: Option<Value>,
    pub weight_difference_reason: Option<String>,
    pub package_count: Option<u64>,
    #[serde(default)]
    pub indicators: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Location {
    pub ubigeo: Option<String>,
    pub address: Option<String>,
    pub establishment_code: Option<String>,
    pub establishment_ruc: Option<String>,
    pub latitude: Option<Value>,
    pub longitude: Option<Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Port {
    #[serde(rename = "type")]
    pub port_type: Option<String>,
    pub code: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Carrier {
    pub document_type: Option<String>,
    pub document_number: Option<String>,
    pub name: Option<String>,
    pub mtc_registration: Option<String>,
    pub authorization_number: Option<String>,
    pub authorization_entity: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Vehicle {
    pub plate: String,
    pub registration_certificate: Option<String>,
    pub authorization_number: Option<String>,
    pub authorization_entity: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Driver {
    pub document_type: Option<String>,
    pub document_number: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub license_number: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Container {
    pub number: String,
    pub seal: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub quantity: Option<Value>,
    pub unit_code: Option<String>,
    pub description: Option<String>,
    pub code: Option<String>,
    pub sunat_product_code: Option<String>,
    pub gtin: Option<String>,
    pub tariff_code: Option<String>,
    pub normalized_good: Option<bool>,
    pub dam_number: Option<String>,
    pub dam_series: Option<String>,
    pub manifest_transport_document: Option<String>,
    pub manifest_line: Option<String>,
    pub manifest_container: Option<String>,
    pub manifest_seal: Option<String>,
    pub empty_container: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RelatedDocument {
    #[serde(rename = "type")]
    pub document_type: Option<String>,
    pub series_number: Option<String>,
    pub issuer_ruc: Option<String>,
}

use jiff::civil::DateTime;
use serde_json::{Value, json};

use super::{DespatchAdviceInput, validate_sender};
use crate::sunat::documents::{
    DocumentType, Issuer, PreparedDocument, ValidationErrors, catalogs, deserialize, parse_decimal,
};

/// GRE Remitente (catalog 01 code 09).
pub struct Sender;

impl DocumentType for Sender {
    fn key(&self) -> &'static str {
        "sender"
    }

    fn type_code(&self) -> &'static str {
        catalogs::SENDER_DESPATCH_ADVICE
    }

    fn prepare(&self, input: &Value, issuer: &Issuer, now: DateTime) -> Result<PreparedDocument, ValidationErrors> {
        let input: DespatchAdviceInput = deserialize(input)?;
        validate_sender(&input, issuer, now)?;
        let issue_date = input.issue_date.parse().expect("validated issue date");

        Ok(PreparedDocument {
            type_code: self.type_code(),
            template: "despatch_advice/sender.xml",
            id: format!("{}-{}", input.series, input.number),
            series: input.series.clone(),
            number: input.number,
            issue_date,
            context: context(&input, issuer),
        })
    }
}

/// Template context: the validated input with decimals in canonical form,
/// related document descriptions, and the issuer from configuration.
fn context(input: &DespatchAdviceInput, issuer: &Issuer) -> Value {
    let mut context = serde_json::to_value(input).expect("input serializes");
    let canonical = |v: &Value| parse_decimal(v, 10).map(|d| d.to_string()).unwrap_or_default();

    let transfer = &mut context["transfer"];
    for field in ["gross_weight", "items_gross_weight"] {
        if !transfer[field].is_null() {
            transfer[field] = json!(canonical(&transfer[field]));
        }
    }
    if let Some(items) = context["items"].as_array_mut() {
        for item in items {
            if !item["quantity"].is_null() {
                item["quantity"] = json!(canonical(&item["quantity"]));
            }
        }
    }
    if let Some(docs) = context["related_documents"].as_array_mut() {
        for doc in docs {
            let description = doc["type"].as_str().and_then(catalogs::related_document_description);
            doc["description"] = json!(description);
        }
    }

    let authorization = input.issuer.as_ref();
    context["issuer"] = json!({
        "ruc": issuer.ruc,
        "name": issuer.name,
        "authorization_number": authorization.and_then(|a| a.authorization_number.clone()),
        "authorization_entity": authorization.and_then(|a| a.authorization_entity.clone()),
    });
    context
}

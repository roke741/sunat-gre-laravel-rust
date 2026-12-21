use serde_json::{Value, json};

use super::DespatchAdviceInput;
use crate::sunat::documents::{DocumentType, Issuer, PreparedDocument, ValidationErrors, catalogs, deserialize};

/// GRE Remitente (catalog 01 code 09).
pub struct Sender;

impl DocumentType for Sender {
    fn key(&self) -> &'static str {
        "sender"
    }

    fn type_code(&self) -> &'static str {
        catalogs::SENDER_DESPATCH_ADVICE
    }

    fn prepare(&self, input: &Value, issuer: &Issuer) -> Result<PreparedDocument, ValidationErrors> {
        let input: DespatchAdviceInput = deserialize(input)?;
        let issue_date = input.issue_date.parse::<jiff::civil::Date>().map_err(|_| {
            ValidationErrors::single(
                "issue_date",
                "The issue date must be a valid date in YYYY-MM-DD format.",
            )
        })?;

        let mut context = serde_json::to_value(&input).expect("input serializes");
        context["issuer"] = json!({
            "ruc": issuer.ruc,
            "name": issuer.name,
            "authorization_number": input.issuer.as_ref().and_then(|i| i.authorization_number.clone()),
            "authorization_entity": input.issuer.as_ref().and_then(|i| i.authorization_entity.clone()),
        });

        Ok(PreparedDocument {
            type_code: self.type_code(),
            template: "despatch_advice/sender.xml",
            id: format!("{}-{}", input.series, input.number),
            series: input.series,
            number: input.number,
            issue_date,
            context,
        })
    }
}

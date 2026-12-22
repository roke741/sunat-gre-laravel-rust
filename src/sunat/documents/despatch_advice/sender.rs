use jiff::civil::DateTime;
use serde_json::{Value, json};

use super::{DespatchAdviceInput, Item, validate_sender};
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
/// related document descriptions, item properties (catalog 55) and the
/// issuer from configuration.
fn context(input: &DespatchAdviceInput, issuer: &Issuer) -> Value {
    let mut context = serde_json::to_value(input).expect("input serializes");
    let canonical = |v: &Value| parse_decimal(v, 10).map(|d| d.to_string()).unwrap_or_default();

    let transfer = &mut context["transfer"];
    for field in ["gross_weight", "items_gross_weight"] {
        if !transfer[field].is_null() {
            transfer[field] = json!(canonical(&transfer[field]));
        }
    }
    for place in ["origin", "destination"] {
        for field in ["latitude", "longitude"] {
            let value = &mut context[place][field];
            if let Value::Number(n) = value {
                *value = json!(n.to_string());
            }
        }
    }
    if let Some(items) = context["items"].as_array_mut() {
        for (item, input) in items.iter_mut().zip(&input.items) {
            if !item["quantity"].is_null() {
                item["quantity"] = json!(canonical(&item["quantity"]));
            }
            item["gtin_scheme"] = json!(input.gtin.as_ref().map(|g| format!("GTIN-{}", g.len())));
            item["properties"] = json!(item_properties(input));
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

/// `cac:AdditionalItemProperty` entries, in catalog 55 code order.
fn item_properties(item: &Item) -> Vec<Value> {
    let flag = |b: bool| if b { "1" } else { "0" }.to_string();
    [
        ("7020", "Partida arancelaria", item.tariff_code.clone()),
        ("7021", "Numero de declaracion aduanera (DAM)", item.dam_number.clone()),
        ("7022", "Indicador de bien normalizado", item.normalized_good.map(flag)),
        ("7023", "Numero de serie en la DAM o DS", item.dam_series.clone()),
        (
            "7024",
            "Documento de transporte del Manifiesto de Carga (MC)",
            item.manifest_transport_document.clone(),
        ),
        ("7025", "Numero de detalle del MC", item.manifest_line.clone()),
        ("7026", "Contenedor del MC", item.manifest_container.clone()),
        ("7027", "Precinto", item.manifest_seal.clone()),
        ("7028", "Indicador de contenedor vacio", item.empty_container.map(flag)),
    ]
    .into_iter()
    .filter_map(|(code, name, value)| value.map(|value| json!({ "code": code, "name": name, "value": value })))
    .collect()
}

use laravel::prelude::*;
use laravel::storage;

use crate::models::DespatchAdvice;

pub async fn show(advice: DespatchAdvice) -> laravel::Result<Response> {
    let xml = storage::disk("local")?.get(&advice.signed_xml_path).await?;
    Ok(xml.with_header("content-type", "application/xml"))
}

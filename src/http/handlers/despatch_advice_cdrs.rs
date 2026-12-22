use laravel::prelude::*;
use laravel::storage;

use crate::models::DespatchAdvice;

pub async fn show(advice: DespatchAdvice) -> laravel::Result<Response> {
    let Some(path) = advice.cdr_path else {
        return Err(laravel::abort_with(404, "The CDR is not available."));
    };
    let xml = storage::disk("local")?.get(&path).await?;
    Ok(xml.with_header("content-type", "application/xml"))
}

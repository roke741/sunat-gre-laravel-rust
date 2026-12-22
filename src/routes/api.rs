use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{despatch_advice_cdrs, despatch_advice_retries, despatch_advice_xml, despatch_advices};
use crate::http::middleware::require_api_key;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.middleware(require_api_key).group(|route| {
        route.post("/despatch-advices", despatch_advices::store);
        route.get("/despatch-advices/{despatch_advice}", despatch_advices::show);
        route.get("/despatch-advices/{despatch_advice}/xml", despatch_advice_xml::show);
        route.get("/despatch-advices/{despatch_advice}/cdr", despatch_advice_cdrs::show);
        route.post(
            "/despatch-advices/{despatch_advice}/retry",
            despatch_advice_retries::store,
        );
    });
}

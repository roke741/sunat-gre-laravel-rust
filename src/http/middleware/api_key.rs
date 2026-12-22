use laravel::config::Section;
use laravel::http::{Next, Request, Response, middleware};
use subtle::ConstantTimeEq;

use crate::config::sunat::Api;

#[middleware]
pub async fn require_api_key(api: Section<Api>, request: Request, next: Next) -> laravel::Result<Response> {
    let authorized = !api.key.is_empty()
        && request
            .bearer_token()
            .is_some_and(|token| bool::from(token.as_bytes().ct_eq(api.key.as_bytes())));

    if !authorized {
        laravel::abort!(401, "Unauthenticated.");
    }

    Ok(next.run(request).await)
}

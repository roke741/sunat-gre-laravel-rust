//! SUNAT access, with the token cached between calls.

use laravel::cache;
use laravel::time::ToSpan;

use crate::config::sunat::Sunat;
use crate::sunat::gre_api::{GreApiError, GreClient, GreCredentials, GreEndpoints, TicketStatus};
use crate::sunat::packaging::Package;

const CACHE_KEY: &str = "sunat:gre:token";
/// Renewed this long before SUNAT expires it.
const MARGIN_SECONDS: u64 = 60;

fn gre_client() -> GreClient {
    let sunat = laravel::config().section::<Sunat>().clone();
    GreClient {
        endpoints: GreEndpoints {
            security_url: sunat.security_url,
            gre_url: sunat.gre_url,
        },
        credentials: GreCredentials {
            ruc: sunat.ruc,
            sol_user: sunat.sol_user,
            sol_password: sunat.sol_password,
            client_id: sunat.client_id,
            client_secret: sunat.client_secret,
        },
    }
}

pub async fn sunat_token(force_refresh: bool) -> Result<String, GreApiError> {
    if !force_refresh && let Some(token) = cache::get::<String>(CACHE_KEY).await.map_err(cache_error)? {
        return Ok(token);
    }

    let token = gre_client().token().await?;
    let lifetime = token.expires_in_seconds.saturating_sub(MARGIN_SECONDS);
    if lifetime > 0 {
        let lifetime = i64::try_from(lifetime).unwrap_or(i64::MAX).min(86_400);
        cache::put(CACHE_KEY, &token.access_token, lifetime.seconds())
            .await
            .map_err(cache_error)?;
    }
    Ok(token.access_token)
}

/// Sends the package, once more with a new token if SUNAT refuses the cached one.
pub async fn send_package(package: &Package) -> Result<String, GreApiError> {
    let client = gre_client();
    match client.send(&sunat_token(false).await?, package).await {
        Err(GreApiError::Unauthorized(_)) => client.send(&sunat_token(true).await?, package).await,
        result => result,
    }
}

/// Checks a ticket, once more with a new token if SUNAT refuses the cached one.
pub async fn check_ticket(ticket: &str) -> Result<TicketStatus, GreApiError> {
    let client = gre_client();
    match client.ticket_status(&sunat_token(false).await?, ticket).await {
        Err(GreApiError::Unauthorized(_)) => client.ticket_status(&sunat_token(true).await?, ticket).await,
        result => result,
    }
}

fn cache_error(error: laravel::Error) -> GreApiError {
    GreApiError::Transient(format!("the token cache failed: {error}"))
}

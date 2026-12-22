//! Configuration and results of the SUNAT GRE REST API.

#[derive(Debug, Clone)]
pub struct GreEndpoints {
    pub security_url: String,
    pub gre_url: String,
}

#[derive(Clone)]
pub struct GreCredentials {
    pub ruc: String,
    pub sol_user: String,
    pub sol_password: String,
    pub client_id: String,
    pub client_secret: String,
}

impl std::fmt::Debug for GreCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GreCredentials")
            .field("ruc", &self.ruc)
            .field("sol_user", &self.sol_user)
            .field("client_id", &self.client_id)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct Token {
    pub access_token: String,
    pub expires_in_seconds: u64,
}

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Token")
            .field("expires_in_seconds", &self.expires_in_seconds)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TicketStatus {
    InProcess,
    Accepted {
        cdr_zip: Vec<u8>,
    },
    Rejected {
        cdr_zip: Option<Vec<u8>>,
        code: String,
        message: String,
    },
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum GreApiError {
    #[error("SUNAT rejected the credentials: {0}")]
    Unauthorized(String),
    #[error("SUNAT refused the request: {code} {message}")]
    Refused { code: String, message: String },
    #[error("SUNAT is unavailable: {0}")]
    Transient(String),
}

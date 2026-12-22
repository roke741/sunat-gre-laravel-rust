use std::path::PathBuf;

use laravel::config::Section;

/// The issuing company and its SUNAT credentials. No `Debug`: it holds secrets.
#[derive(Clone, Section)]
pub struct Sunat {
    #[env("SUNAT_RUC", required)]
    pub ruc: String,
    #[env("SUNAT_COMPANY_NAME", required)]
    pub company_name: String,
    #[env("SUNAT_SOL_USER", required)]
    pub sol_user: String,
    #[env("SUNAT_SOL_PASSWORD", required)]
    pub sol_password: String,
    #[env("SUNAT_CLIENT_ID", required)]
    pub client_id: String,
    #[env("SUNAT_CLIENT_SECRET", required)]
    pub client_secret: String,
    #[env("SUNAT_CERTIFICATE_PATH", required)]
    pub certificate_path: PathBuf,
    #[env("SUNAT_CERTIFICATE_PASSWORD", required)]
    pub certificate_password: String,
    #[env("SUNAT_SECURITY_URL", default = "https://api-seguridad.sunat.gob.pe")]
    pub security_url: String,
    #[env("SUNAT_GRE_URL", default = "https://api-cpe.sunat.gob.pe/v1/contribuyente/gem")]
    pub gre_url: String,
}

/// Authentication of this API's own clients.
#[derive(Clone, Section)]
pub struct Api {
    #[env("API_KEY", required)]
    pub key: String,
}

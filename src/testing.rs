use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("API_KEY", "test-api-key"),
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            (
                "SUNAT_CERTIFICATE_PATH",
                concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/certs/test.pfx"),
            ),
            ("SUNAT_CERTIFICATE_PASSWORD", "test"),
            ("SUNAT_CLIENT_ID", "test-client"),
            ("SUNAT_CLIENT_SECRET", "test-secret"),
            ("SUNAT_COMPANY_NAME", "Test Issuer S.A.C."),
            ("SUNAT_GRE_URL", "https://gre.test/v1/contribuyente/gem"),
            ("SUNAT_RUC", "20123456786"),
            ("SUNAT_SECURITY_URL", "https://security.test"),
            ("SUNAT_SOL_PASSWORD", "test-password"),
            ("SUNAT_SOL_USER", "TESTUSER"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}

//! HTTP client for the few downloads the app makes (plugin store, Node.js runtime).

use std::time::Duration;

/// An agent that trusts what Windows trusts. With ureq's default (Mozilla's root list),
/// downloads fail with "invalid peer certificate: UnknownIssuer" on PCs whose antivirus or
/// company proxy inspects HTTPS with its own root certificate, while browsers work fine.
/// The Windows proxy settings are honoured for the same reason.
pub fn agent(global_timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_global(Some(global_timeout))
        .build()
        .into()
}

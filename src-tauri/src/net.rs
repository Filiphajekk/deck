//! HTTP client for the few downloads the app makes (plugin store, runtimes for plugins).

use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use anyhow::Context;

const USER_AGENT: &str = concat!("Deckless/", env!("CARGO_PKG_VERSION"));

/// Streams `url` into `dest` (at most `max` bytes) and reports `(done, total)`; `total`
/// falls back to `expected` when the server sends no length.
pub fn download(
    agent: &ureq::Agent,
    url: &str,
    dest: &Path,
    max: u64,
    expected: u64,
    progress: &dyn Fn(u64, u64),
) -> anyhow::Result<()> {
    let mut resp = agent
        .get(url)
        .header("User-Agent", USER_AGENT)
        .call()
        .with_context(|| format!("cannot download {url}"))?;
    let total = resp.body().content_length().unwrap_or(expected);
    let mut reader = resp.body_mut().with_config().limit(max).reader();
    let mut file = std::fs::File::create(dest)?;
    let mut buf = vec![0u8; 256 * 1024];
    let mut got = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .context("the download was interrupted")?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        got += n as u64;
        progress(got, total);
    }
    file.sync_all()?;
    Ok(())
}

/// Lower-case hex digest of a file.
pub fn file_digest<D: sha2::Digest + std::io::Write>(path: &Path) -> anyhow::Result<String> {
    let mut hasher = D::new();
    std::io::copy(&mut std::fs::File::open(path)?, &mut hasher)?;
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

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

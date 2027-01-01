/// Env var naming a PEM bundle that replaces the system trust store, as it does for curl.
const CA_FILE_ENV: &str = "SSL_CERT_FILE";

/// The roots the download trusts: `SSL_CERT_FILE` when set, else the platform's own store.
///
/// The platform verifier reads that variable only on Linux and the BSDs, so it is read here for every OS.
fn root_certs() -> ureq::tls::RootCerts {
    let Some(path) = std::env::var_os(CA_FILE_ENV).filter(|path| !path.is_empty()) else {
        return ureq::tls::RootCerts::PlatformVerifier;
    };
    let path = std::path::Path::new(&path);
    let pem = std::fs::read(path).unwrap_or_else(|e| panic!("{CA_FILE_ENV}: cannot read {}: {e}", path.display()));
    let certs: Vec<_> = ureq::tls::parse_pem(&pem)
        .filter_map(|item| match item {
            Ok(ureq::tls::PemItem::Certificate(cert)) => Some(cert),
            Ok(_) => None,
            Err(e) => panic!("{CA_FILE_ENV}: invalid PEM in {}: {e}", path.display()),
        })
        .collect();
    assert!(!certs.is_empty(), "{CA_FILE_ENV}: no certificate in {}", path.display());
    certs.into()
}

/// An HTTPS agent with an explicit TLS provider; ureq is built without a default one.
pub(crate) fn build_agent() -> ureq::Agent {
    #[expect(
        deprecated,
        reason = "ring has no post-quantum key exchange; aws-lc-rs raises the glibc floor, ADR 0016"
    )]
    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(root_certs())
        .unversioned_rustls_crypto_provider(provider)
        .build();
    ureq::Agent::config_builder().tls_config(tls).build().new_agent()
}

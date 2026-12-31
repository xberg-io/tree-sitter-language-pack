//! The build script's parser-source download must trust the CAs the machine trusts.
//!
//! Build-script modules are not part of the library, so the module is included by
//! path. The tests run in their own binary because they set process-wide env vars.
#![cfg(feature = "download")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../build_support/tls.rs"]
mod tls;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};

use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};

/// Serialises tests in this binary: each one rewrites process-wide env vars.
static ENV_GUARD: Mutex<()> = Mutex::new(());

const PROXY_ENVS: [&str; 6] = [
    "ALL_PROXY",
    "all_proxy",
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
];

fn set_ssl_cert_file(path: Option<&Path>) {
    // SAFETY: every test in this binary holds ENV_GUARD while it reads or writes the environment.
    unsafe {
        for name in PROXY_ENVS {
            std::env::remove_var(name);
        }
        match path {
            Some(path) => std::env::set_var("SSL_CERT_FILE", path),
            None => std::env::remove_var("SSL_CERT_FILE"),
        }
    }
}

fn new_ca() -> CertifiedIssuer<'static, KeyPair> {
    let mut params = CertificateParams::default();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap()
}

/// Serve one HTTPS request on localhost with a leaf certificate signed by `ca`.
fn serve_once(ca: &CertifiedIssuer<'static, KeyPair>) -> String {
    let key = KeyPair::generate().unwrap();
    let leaf = CertificateParams::new(vec!["localhost".to_string()])
        .unwrap()
        .signed_by(&key, ca)
        .unwrap();
    #[expect(deprecated, reason = "the same provider the code under test uses")]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![leaf.der().clone()],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
        )
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut connection = rustls::ServerConnection::new(Arc::new(config)).unwrap();
        let mut stream = rustls::Stream::new(&mut connection, &mut socket);
        // A client that rejects the certificate aborts the handshake, so errors end the thread.
        if stream.read(&mut [0; 1024]).is_ok() {
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
            let _ = stream.flush();
        }
    });
    format!("https://localhost:{port}/")
}

fn get(url: &str) -> Result<String, ureq::Error> {
    tls::build_agent().get(url).call()?.into_body().read_to_string()
}

#[test]
fn should_trust_a_ca_named_by_ssl_cert_file() {
    let _guard = ENV_GUARD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().unwrap();
    let ca = new_ca();
    let ca_file = dir.path().join("ca.pem");
    std::fs::write(&ca_file, ca.pem()).unwrap();
    set_ssl_cert_file(Some(&ca_file));

    let body = get(&serve_once(&ca));

    set_ssl_cert_file(None);
    assert_eq!(body.expect("the CA in SSL_CERT_FILE should be trusted"), "ok");
}

#[test]
fn should_reject_a_certificate_from_an_untrusted_ca() {
    let _guard = ENV_GUARD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().unwrap();
    let ca_file = dir.path().join("ca.pem");
    std::fs::write(&ca_file, new_ca().pem()).unwrap();

    for trusted in [None, Some(ca_file.as_path())] {
        set_ssl_cert_file(trusted);
        let result = get(&serve_once(&new_ca()));
        set_ssl_cert_file(None);

        let error = result.expect_err("an unknown issuer must be refused").to_string();
        assert!(error.to_lowercase().contains("certificate"), "{error}");
    }
}

#[test]
fn should_fail_loudly_when_ssl_cert_file_holds_no_certificate() {
    let _guard = ENV_GUARD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().unwrap();
    let empty = dir.path().join("empty.pem");
    std::fs::write(&empty, "").unwrap();

    for path in [empty.as_path(), &dir.path().join("missing.pem")] {
        set_ssl_cert_file(Some(path));
        let outcome = std::panic::catch_unwind(tls::build_agent);
        set_ssl_cert_file(None);

        assert!(outcome.is_err(), "{} must not be ignored", path.display());
    }
}

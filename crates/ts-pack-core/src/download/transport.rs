use std::fs;
use std::sync::Arc;

use super::{GITHUB_RELEASE_BASE, HTTP_TIMEOUT, MANIFEST_URL_ENV, TLS_ROOTS_ENV};
use crate::error::Error;
use crate::pack_config::TlsRootsMode;

/// Resolve the URL used to fetch the parser manifest.
///
/// Layered override: `TREE_SITTER_LANGUAGE_PACK_MANIFEST_URL` env var (if set
/// and non-empty) wins over the compile-time GitHub release URL. Allows tests,
/// air-gapped deployments, and private mirrors to redirect manifest fetches
/// without recompiling. Supports both `http(s)://` (over the ureq agent) and
/// `file://` (read straight from disk) schemes.
pub(super) fn resolve_manifest_url(version: &str) -> String {
    if let Ok(url) = std::env::var(MANIFEST_URL_ENV)
        && !url.trim().is_empty()
    {
        return url;
    }
    format!("{GITHUB_RELEASE_BASE}/v{version}/parsers.json")
}

/// Whether `TREE_SITTER_LANGUAGE_PACK_MANIFEST_URL` redirects the manifest away
/// from the release host.
///
/// The bundle hashes embedded in this crate describe the bundles published by the
/// release this version names; a custom manifest serves something those hashes
/// cannot speak for, so embedded verification must not be applied to it — and the
/// fact must be reported rather than silently dropping the check.
pub(super) fn custom_manifest_url() -> bool {
    std::env::var(MANIFEST_URL_ENV)
        .map(|url| !url.trim().is_empty())
        .unwrap_or(false)
}

/// Read a `file://` URL as a UTF-8 string.
///
/// Returns the body bytes decoded as UTF-8. Errors are wrapped in
/// `Error::Download` so callers see the same error variant whether the
/// manifest was fetched over HTTP or read from disk.
pub(super) fn read_file_url(url: &str) -> Result<String, Error> {
    let path = url
        .strip_prefix("file://")
        .ok_or_else(|| Error::download(format!("not a file:// URL: {url}")))?;
    fs::read_to_string(path).map_err(|e| Error::download(format!("Failed to read manifest from {url}: {e}")))
}

/// Resolve which CA root set the downloader's TLS client should trust.
///
/// Layered override: `tls_roots` struct field (if `Some`) > `TREE_SITTER_LANGUAGE_PACK_TLS_ROOTS`
/// environment variable (`platform` or `webpki`, case-insensitive) > compile-time default.
pub(super) fn resolve_tls_roots(override_mode: Option<TlsRootsMode>) -> TlsRootsMode {
    if let Some(mode) = override_mode {
        return mode;
    }
    match std::env::var(TLS_ROOTS_ENV)
        .ok()
        .as_deref()
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("webpki") => TlsRootsMode::WebPki,
        Some("platform") => TlsRootsMode::Platform,
        // ~keep Unknown env values are not hard errors because PackConfig is the supported override path.
        _ => TlsRootsMode::default(),
    }
}

/// Build a configured ureq `Agent` whose TLS root set follows the given mode.
pub(super) fn build_agent(mode: TlsRootsMode) -> ureq::Agent {
    let root_certs = match mode {
        TlsRootsMode::Platform => ureq::tls::RootCerts::PlatformVerifier,
        TlsRootsMode::WebPki => ureq::tls::RootCerts::WebPki,
    };
    // ~keep A provider the application installed wins, as with ureq's own default.
    #[expect(
        deprecated,
        reason = "ring has no post-quantum key exchange; aws-lc-rs raises the glibc floor, ADR 0016"
    )]
    let provider = rustls::crypto::CryptoProvider::get_default()
        .cloned()
        .unwrap_or_else(|| Arc::new(rustls::crypto::ring::default_provider()));
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(root_certs)
        .unversioned_rustls_crypto_provider(provider)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(HTTP_TIMEOUT))
        // ~keep Honor proxy env vars; otherwise proxy-only networks hang until the global download timeout.
        .proxy(ureq::Proxy::try_from_env())
        .build()
        .new_agent()
}

impl super::DownloadManager {
    /// Issue a GET that honours the manager's acquisition deadline.
    ///
    /// The deadline is recomputed for every request, so the manifest request and
    /// the bundle request share one budget instead of each receiving the full
    /// allowance. `timeout_global` covers DNS resolution, connect, redirects and
    /// the complete response body, exactly the phases the acquisition deadline is
    /// documented to bound. With no deadline the agent's 60-second default is
    /// left untouched.
    pub(super) fn http_get(&self, url: &str, context: &str) -> Result<ureq::http::Response<ureq::Body>, Error> {
        let request = self.agent.get(url);
        let request = match self.deadline {
            Some(deadline) => request.config().timeout_global(Some(deadline.remaining()?)).build(),
            None => request,
        };
        request
            .call()
            .map_err(|error| self.map_http_error(context, url, &error))
    }

    pub(super) fn map_http_error(&self, context: &str, url: &str, error: &ureq::Error) -> Error {
        if let Some(deadline) = self.deadline
            && (matches!(error, ureq::Error::Timeout(_)) || deadline.is_expired())
        {
            return deadline.timeout();
        }
        Error::download(format!("{context} {url}: {error}"))
    }

    pub(super) fn map_body_error(&self, context: &str, error: std::io::Error) -> Error {
        if let Some(deadline) = self.deadline
            && (matches!(
                error.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ) || deadline.is_expired())
        {
            return deadline.timeout();
        }
        Error::download(format!("{context}: {error}"))
    }

    pub(super) fn map_ureq_body_error(&self, context: &str, error: &ureq::Error) -> Error {
        if let Some(deadline) = self.deadline
            && (matches!(error, ureq::Error::Timeout(_)) || deadline.is_expired())
        {
            return deadline.timeout();
        }
        Error::download(format!("{context}: {error}"))
    }
}

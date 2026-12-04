//! End-to-end acquisition controls: per-call deadline and cache-only lookup.
//!
//! These run in their own test binary because they set the process-wide
//! `TREE_SITTER_LANGUAGE_PACK_*` environment variables; a dedicated binary keeps
//! that mutation away from the unit tests' shared process.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tree_sitter_language_pack::{Error, Pack};

/// Serialises tests in this binary: each one rewrites process-wide env vars.
static ENV_GUARD: Mutex<()> = Mutex::new(());

const MANIFEST_URL_ENV: &str = "TREE_SITTER_LANGUAGE_PACK_MANIFEST_URL";
const CACHE_DIR_ENV: &str = "TREE_SITTER_LANGUAGE_PACK_CACHE_DIR";
const LANGUAGE_NOT_IN_THIS_BUILD: &str = "elixir";

struct EnvVarGuard {
    key: &'static str,
    previous: Option<String>,
}

impl EnvVarGuard {
    fn set(key: &'static str, value: &str) -> Self {
        let previous = std::env::var(key).ok();
        // SAFETY: every test that touches these variables is serialised by ENV_GUARD.
        unsafe { std::env::set_var(key, value) };
        Self { key, previous }
    }
}

impl Drop for EnvVarGuard {
    fn drop(&mut self) {
        // SAFETY: see EnvVarGuard::set.
        unsafe {
            match &self.previous {
                Some(value) => std::env::set_var(self.key, value),
                None => std::env::remove_var(self.key),
            }
        }
    }
}

struct TestServer {
    addr: SocketAddr,
    hits: Arc<AtomicUsize>,
    shutdown: Arc<AtomicBool>,
}

impl TestServer {
    /// Serve `/parsers.json` immediately and `/bundle` after `bundle_delay`.
    fn spawn(bundle_delay: Duration) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("test server should bind");
        let addr = listener
            .local_addr()
            .expect("test server should expose a local address");
        let hits = Arc::new(AtomicUsize::new(0));
        let shutdown = Arc::new(AtomicBool::new(false));

        let thread_hits = Arc::clone(&hits);
        let thread_shutdown = Arc::clone(&shutdown);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if thread_shutdown.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(mut stream) = stream else { continue };
                let mut request = Vec::new();
                let mut buffer = [0u8; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    match stream.read(&mut buffer) {
                        Ok(0) | Err(_) => break,
                        Ok(read) => request.extend_from_slice(&buffer[..read]),
                    }
                }
                let path = String::from_utf8_lossy(&request)
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/")
                    .to_string();
                thread_hits.fetch_add(1, Ordering::SeqCst);

                if path == "/parsers.json" {
                    let body = manifest_for(addr);
                    respond(&mut stream, &body, false, Duration::ZERO);
                } else {
                    respond(&mut stream, b"not-a-bundle", true, bundle_delay);
                }
            }
        });

        Self { addr, hits, shutdown }
    }

    fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        // ~keep Wake the accept loop so the thread can observe the shutdown flag.
        let _ = std::net::TcpStream::connect(self.addr);
    }
}

fn respond(stream: &mut std::net::TcpStream, body: &[u8], slow_body: bool, delay: Duration) {
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    if stream.write_all(header.as_bytes()).is_err() {
        return;
    }
    if slow_body {
        // ~keep Announce the full length, flush one byte, then stall: this is the
        // ~keep reproduction from the issue, where a healthy transfer can outlive
        // ~keep the fixed global timeout.
        if !body.is_empty() {
            let _ = stream.write_all(&body[..1]);
            let _ = stream.flush();
        }
        std::thread::sleep(delay);
        let _ = stream.write_all(&body[1..]);
    } else {
        let _ = stream.write_all(body);
    }
    let _ = stream.flush();
}

fn platform_key() -> String {
    let os = if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "aarch64") {
        if cfg!(target_os = "macos") { "arm64" } else { "aarch64" }
    } else if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else {
        std::env::consts::ARCH
    };
    format!("{os}-{arch}")
}

fn manifest_for(addr: SocketAddr) -> Vec<u8> {
    format!(
        r#"{{"version":"acquisition-test","platforms":{{"{platform}":{{"url":"http://{addr}/bundle","sha256":"{}","size":12}}}},"languages":{{"{language}":{{"group":"all","size":1}}}},"groups":{{"all":["{language}"]}}}}"#,
        "0".repeat(64),
        platform = platform_key(),
        addr = addr,
        language = LANGUAGE_NOT_IN_THIS_BUILD,
    )
    .into_bytes()
}

fn start_temp_cache() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("tslp-acquisition-")
        .tempdir()
        .expect("temporary cache directory should be created")
}

#[test]
fn cache_only_returns_an_available_language_without_requesting_the_manifest() {
    let _guard = ENV_GUARD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let server = TestServer::spawn(Duration::ZERO);
    let cache = start_temp_cache();
    let _manifest = EnvVarGuard::set(MANIFEST_URL_ENV, &format!("http://{}/parsers.json", server.addr));
    let _cache_dir = EnvVarGuard::set(CACHE_DIR_ENV, cache.path().to_str().expect("utf-8 temp path"));

    let Some(available) = Pack::new()
        .available_languages()
        .into_iter()
        .find(|name| Pack::new().has_parser(name))
    else {
        // ~keep A build with no locally loadable grammar has nothing to assert here.
        return;
    };

    let language = Pack::new()
        .language_cache_only(&available)
        .expect("an already-available language must load cache-only");
    let _ = language;
    assert_eq!(
        server.hits(),
        0,
        "cache-only must not request the manifest, not even for an already-available language"
    );
}

#[test]
fn cache_only_empty_cache_reports_cache_miss_without_requesting_the_manifest() {
    let _guard = ENV_GUARD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let server = TestServer::spawn(Duration::ZERO);
    let cache = start_temp_cache();
    let _manifest = EnvVarGuard::set(MANIFEST_URL_ENV, &format!("http://{}/parsers.json", server.addr));
    let _cache_dir = EnvVarGuard::set(CACHE_DIR_ENV, cache.path().to_str().expect("utf-8 temp path"));

    if Pack::new()
        .available_languages()
        .iter()
        .any(|name| name == LANGUAGE_NOT_IN_THIS_BUILD)
    {
        // ~keep The chosen language is statically linked in this build; another
        // ~keep build compiles it out and exercises the miss path.
        return;
    }

    let error = Pack::new()
        .language_cache_only(LANGUAGE_NOT_IN_THIS_BUILD)
        .expect_err("an empty cache must not satisfy a cache-only lookup");
    assert!(
        matches!(error, Error::CacheMiss(_)),
        "expected CacheMiss, got {error:?}"
    );
    assert_eq!(server.hits(), 0, "a cache miss must not request the manifest");
}

#[test]
fn cache_only_after_clean_cache_does_not_fetch() {
    let _guard = ENV_GUARD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let server = TestServer::spawn(Duration::ZERO);
    let cache = start_temp_cache();
    let _manifest = EnvVarGuard::set(MANIFEST_URL_ENV, &format!("http://{}/parsers.json", server.addr));
    let _cache_dir = EnvVarGuard::set(CACHE_DIR_ENV, cache.path().to_str().expect("utf-8 temp path"));

    if Pack::new()
        .available_languages()
        .iter()
        .any(|name| name == LANGUAGE_NOT_IN_THIS_BUILD)
    {
        return;
    }

    assert!(matches!(
        Pack::new().language_cache_only(LANGUAGE_NOT_IN_THIS_BUILD),
        Err(Error::CacheMiss(_))
    ));
    Pack::new()
        .clean_cache()
        .expect("clean_cache should succeed on an empty cache");
    assert!(matches!(
        Pack::new().language_cache_only(LANGUAGE_NOT_IN_THIS_BUILD),
        Err(Error::CacheMiss(_))
    ));
    assert_eq!(
        server.hits(),
        0,
        "cache-only lookups around clean_cache must not fetch anything"
    );
}

#[test]
fn deadline_bounds_a_slow_bundle_download_end_to_end() {
    let _guard = ENV_GUARD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let server = TestServer::spawn(Duration::from_secs(5));
    let cache = start_temp_cache();
    let _manifest = EnvVarGuard::set(MANIFEST_URL_ENV, &format!("http://{}/parsers.json", server.addr));
    let _cache_dir = EnvVarGuard::set(CACHE_DIR_ENV, cache.path().to_str().expect("utf-8 temp path"));

    if Pack::new()
        .available_languages()
        .iter()
        .any(|name| name == LANGUAGE_NOT_IN_THIS_BUILD)
    {
        return;
    }

    let started = Instant::now();
    let error = Pack::new()
        .language_with_deadline(LANGUAGE_NOT_IN_THIS_BUILD, 0.5)
        .expect_err("a download slower than the deadline must fail");
    let elapsed = started.elapsed();

    assert!(
        matches!(error, Error::AcquisitionTimeout { .. }),
        "expected AcquisitionTimeout, got {error:?}"
    );
    assert!(
        elapsed < Duration::from_secs(4),
        "the 0.5 s deadline must end the call well before the 5 s body stall, took {elapsed:?}"
    );
    assert!(
        server.hits() >= 2,
        "the call should have fetched the manifest and started the bundle, saw {} request(s)",
        server.hits()
    );
}

#[test]
fn deadline_rejects_a_non_positive_value() {
    let error = Pack::new()
        .language_with_deadline("rust", 0.0)
        .expect_err("a zero deadline must be rejected");
    assert!(matches!(error, Error::Config(_)), "got {error:?}");
}

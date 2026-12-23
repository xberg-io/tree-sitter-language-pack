//! Acquisition-control tests: the 60-second default, lock-wait deadlines and
//! cache-only cache-file tracking.

use super::*;
use crate::acquisition::AcquisitionDeadline;
use std::time::Instant;

#[test]
fn default_http_timeout_remains_sixty_seconds() {
    // ~keep The per-call deadline is additive: a manager with no deadline must keep
    // ~keep issuing requests with the historical 60-second global timeout.
    assert_eq!(HTTP_TIMEOUT, Duration::from_secs(60));
    let agent = build_agent(TlsRootsMode::Platform);
    assert_eq!(
        agent.config().timeouts().global,
        Some(Duration::from_secs(60)),
        "the default agent must keep the 60-second global timeout"
    );
}

#[test]
fn acquisition_deadline_bounds_the_cross_process_lock_wait() {
    let temp_dir = temp_cache_dir();
    let cache_dir = temp_dir.path().join("libs");
    // ~keep `version_cache_dir()` is the parent of the libs directory and owns `.download.lock`.
    let version_dir = temp_dir.path().to_path_buf();
    let (started_tx, started_rx) = std::sync::mpsc::channel();

    let holder = std::thread::spawn(move || {
        let mut lock = DownloadCacheLock::open(&version_dir).expect("lock should open");
        let _guard = lock.lock_exclusive().expect("lock should be acquired");
        started_tx.send(()).expect("start signal should send");
        std::thread::sleep(Duration::from_secs(1));
    });

    started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the competing holder should acquire the lock");

    let deadline = AcquisitionDeadline::from_option(Some(0.2))
        .expect("valid deadline")
        .expect("some deadline");
    let dm = DownloadManager::with_cache_dir_and_deadline("test", cache_dir, Some(deadline));

    let started = Instant::now();
    let error = dm
        .ensure_languages(&["python"])
        .expect_err("a deadline shorter than the lock hold must fail");
    assert!(
        matches!(error, Error::AcquisitionTimeout { .. }),
        "expected AcquisitionTimeout, got {error:?}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "the 0.2 s deadline must not wait for the 1 s lock holder, took {:?}",
        started.elapsed()
    );

    holder.join().expect("lock holder should finish");
}

#[test]
fn cache_only_presence_tracks_cache_files_and_survives_cleanup() {
    let temp_dir = temp_cache_dir();
    let dm = manager_for_temp_dir(&temp_dir);
    let filename = dm
        .lib_path("python")
        .file_name()
        .expect("library path has a filename")
        .to_string_lossy()
        .into_owned();
    let archive = compressed_tar(&[(&filename, b"cached-library")]);
    dm.extract_languages(&archive, &["python"])
        .expect("requested library should extract");

    assert!(dm.is_cached("python"), "the installed library must count as cached");
    assert_eq!(dm.installed_languages(), vec!["python".to_string()]);

    dm.clean_cache().expect("clean_cache should succeed");
    assert!(
        !dm.is_cached("python"),
        "a cache-only probe after clean_cache must report the language gone"
    );
}

#[test]
fn should_build_a_tls_client_for_an_https_request_with_either_root_set() {
    // ~keep ureq is built without a default crypto provider, and panics on the first HTTPS
    // ~keep connection of an agent that was not handed one.
    for mode in [TlsRootsMode::Platform, TlsRootsMode::WebPki] {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("test listener should bind");
        let address = listener.local_addr().expect("listener address");
        let server = std::thread::spawn(move || drop(listener.accept()));

        let result = build_agent(mode).get(&format!("https://{address}/")).call();

        assert!(result.is_err(), "the peer closes before any handshake");
        server.join().expect("server thread should finish");
    }
}

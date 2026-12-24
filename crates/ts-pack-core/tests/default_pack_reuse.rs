//! The free functions must load a grammar once, not once per call (#267).
//!
//! The tests build a minimal grammar library with the system C compiler and install
//! it into a temporary cache the way the downloader does, so no network or parser
//! sources are needed. They run in their own binary because they set the
//! process-wide `TREE_SITTER_LANGUAGE_PACK_*` environment variables.
#![cfg(all(unix, feature = "download"))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sha2::{Digest, Sha256};
use tree_sitter_language_pack::{Error, Pack, PackConfig, get_language, library_file_name};

/// Serialises tests in this binary: each one rewrites process-wide env vars.
static ENV_GUARD: Mutex<()> = Mutex::new(());

const CACHE_DIR_ENV: &str = "TREE_SITTER_LANGUAGE_PACK_CACHE_DIR";
const LIBS_DIR_ENV: &str = "TREE_SITTER_LANGUAGE_PACK_LIBS_DIR";
const MANIFEST_URL_ENV: &str = "TREE_SITTER_LANGUAGE_PACK_MANIFEST_URL";
const LANGUAGE: &str = "python";

fn set_env(key: &str, value: &Path) {
    // SAFETY: every test in this binary holds ENV_GUARD while it runs.
    unsafe { std::env::set_var(key, value) };
}

/// Point every lookup at `cache`, with no parser directory and no reachable release host.
fn use_cache(cache: &Path) {
    set_env(CACHE_DIR_ENV, cache);
    set_env(LIBS_DIR_ENV, Path::new("/nonexistent/parser-libs"));
    // SAFETY: see set_env.
    unsafe { std::env::set_var(MANIFEST_URL_ENV, "file:///nonexistent/parsers.json") };
}

/// Compile a shared library exporting the Python grammar symbol. Only the ABI version, the
/// first field of `TSLanguage`, is ever read by a lookup.
fn build_grammar(directory: &Path) -> PathBuf {
    let source = directory.join("grammar.c");
    // ~keep Python's C symbol differs from its name, so take it from the library file name.
    let file = library_file_name(LANGUAGE);
    let symbol = file
        .strip_prefix("lib")
        .and_then(|name| name.split('.').next())
        .unwrap();
    std::fs::write(
        &source,
        format!(
            "static const unsigned int language[1024] = {{ {} }};\n\
             const void *{symbol}(void) {{ return language; }}\n",
            tree_sitter::LANGUAGE_VERSION
        ),
    )
    .expect("grammar source should be written");
    let library = directory.join("grammar.bin");
    let status = std::process::Command::new("cc")
        .args(["-shared", "-fPIC", "-o"])
        .arg(&library)
        .arg(&source)
        .status()
        .expect("a C compiler should be available");
    assert!(status.success(), "the stub grammar should compile");
    library
}

/// Install `bytes` as the cached parser, with the sidecar the downloader records for `recorded`.
fn install(cache: &Path, bytes: &[u8], recorded: &[u8]) -> PathBuf {
    let libs = cache.join(format!("tree-sitter-language-pack/v{}/libs", env!("CARGO_PKG_VERSION")));
    create_private_dirs(cache, &libs);
    let library = libs.join(library_file_name(LANGUAGE));
    // ~keep Rename into place: overwriting a mapped library in place can kill the process.
    let staged = libs.join("staged");
    std::fs::write(&staged, bytes).expect("parser should be staged");
    std::fs::rename(&staged, &library).expect("parser should be installed");
    let digest: String = Sha256::digest(recorded).iter().map(|b| format!("{b:02x}")).collect();
    let mut sidecar = library.clone().into_os_string();
    sidecar.push(".sha256");
    std::fs::write(sidecar, format!("{digest}\n")).expect("sidecar should be written");
    library
}

/// The cache is refused when group or others can write to any directory the crate owns.
fn create_private_dirs(cache: &Path, libs: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(libs).expect("cache directories should be created");
    for directory in libs.ancestors().take_while(|path| path.starts_with(cache)) {
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700))
            .expect("cache directory permissions should be set");
    }
}

/// A grammar built into this binary never goes through the cache, so these tests can observe
/// nothing. CI sets `TSLP_REQUIRE_CACHE_LOADING` on the run that must not skip them.
fn language_is_built_in(work: &Path) -> bool {
    use_cache(&work.join("no-parsers"));
    let built_in = get_language(LANGUAGE).is_ok();
    assert!(
        !(built_in && std::env::var_os("TSLP_REQUIRE_CACHE_LOADING").is_some()),
        "{LANGUAGE} is built into this run, which must load it from the cache"
    );
    built_in
}

#[test]
fn should_not_reload_a_grammar_on_every_call() {
    let _env = ENV_GUARD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let work = tempfile::tempdir().expect("temporary directory");
    if language_is_built_in(work.path()) {
        return;
    }
    let grammar = std::fs::read(build_grammar(work.path())).expect("grammar bytes");
    let cache = work.path().join("cache");
    use_cache(&cache);
    let library = install(&cache, &grammar, &grammar);

    get_language(LANGUAGE).expect("the first call loads the cached parser");
    // ~keep A call that goes back to the file would now find no parser at all.
    std::fs::remove_file(&library).expect("cached parser should be removed");

    get_language(LANGUAGE).expect("a later call must use the grammar already loaded");
}

#[test]
fn should_follow_a_change_of_cache_directory() {
    let _env = ENV_GUARD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let work = tempfile::tempdir().expect("temporary directory");
    if language_is_built_in(work.path()) {
        return;
    }
    let grammar = std::fs::read(build_grammar(work.path())).expect("grammar bytes");
    let first = work.path().join("first");
    use_cache(&first);
    install(&first, &grammar, &grammar);
    get_language(LANGUAGE).expect("the parser in the first cache should load");

    let empty = work.path().join("empty");
    use_cache(&empty);

    get_language(LANGUAGE).expect_err("a different, empty cache must not be served from the old one");
}

#[test]
fn should_verify_the_digest_before_the_first_load_from_a_cache() {
    let _env = ENV_GUARD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let work = tempfile::tempdir().expect("temporary directory");
    if language_is_built_in(work.path()) {
        return;
    }
    let grammar = std::fs::read(build_grammar(work.path())).expect("grammar bytes");
    let good = work.path().join("good");
    use_cache(&good);
    install(&good, &grammar, &grammar);
    get_language(LANGUAGE).expect("the intact parser should load");

    let tampered = work.path().join("tampered");
    use_cache(&tampered);
    let library = install(&tampered, &grammar, b"what was installed");

    let error = Pack::with_config(PackConfig::default())
        .expect("default pack")
        .language_cache_only(LANGUAGE)
        .expect_err("a fresh pack must refuse the tampered parser");
    assert!(matches!(error, Error::CacheMiss(_)), "got {error:?}");
    install(&tampered, &grammar, b"what was installed");
    get_language(LANGUAGE).expect_err("the free function must refuse the tampered parser too");
    assert!(!library.exists(), "the refused parser must be evicted");
}

#[test]
fn should_load_once_when_threads_race_on_the_first_call() {
    let _env = ENV_GUARD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let work = tempfile::tempdir().expect("temporary directory");
    if language_is_built_in(work.path()) {
        return;
    }
    let grammar = std::fs::read(build_grammar(work.path())).expect("grammar bytes");
    let cache = work.path().join("cache");
    use_cache(&cache);
    let library = install(&cache, &grammar, &grammar);

    let loaded = std::thread::scope(|scope| {
        let calls: Vec<_> = (0..16).map(|_| scope.spawn(|| get_language(LANGUAGE))).collect();
        calls
            .into_iter()
            .map(|call| call.join().expect("thread should not panic"))
            .filter(Result::is_ok)
            .count()
    });

    assert_eq!(loaded, 16);
    std::fs::remove_file(&library).expect("cached parser should be removed");
    get_language(LANGUAGE).expect("the raced load must be the one later calls use");
}

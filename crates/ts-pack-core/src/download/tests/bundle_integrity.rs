//! Tests for the embedded bundle-hash table, the integrity sidecars written at
//! unpack time, and the offline install-from-directory entry point.

use std::path::{Path, PathBuf};

use super::super::cache::{LibraryAnchor, sidecar_path, verify_cached_library};
use super::super::*;
use super::{EnvVarGuard, compressed_tar, manager_for_temp_dir, sha256_hex, temp_cache_dir};
use crate::download::bundle_hashes::BundleTrust;

fn manager_for_version(temp_dir: &tempfile::TempDir, version: &str) -> DownloadManager {
    DownloadManager::with_cache_dir_and_ledger(version, temp_dir.path().join("libs"), temp_dir.path().join("ledger"))
}

fn library_name(manager: &DownloadManager) -> String {
    manager
        .lib_path("python")
        .file_name()
        .expect("library path has a filename")
        .to_string_lossy()
        .into_owned()
}

/// Write a release-shaped directory: `parsers.json` and the archive it names.
fn write_release_dir(
    directory: &Path,
    version: &str,
    platform: &str,
    archive_name: &str,
    archive: &[u8],
    sha256: &str,
) -> PathBuf {
    let manifest = serde_json::json!({
        "version": version,
        "platforms": {
            platform: {
                "url": format!("https://github.com/xberg-io/tree-sitter-language-pack/releases/download/v{version}/{archive_name}"),
                "sha256": sha256,
                "size": archive.len(),
            }
        },
        "languages": {"python": {"group": "all", "size": 1}},
        "groups": {"all": ["python"]},
    });
    let manifest_path = directory.join("parsers.json");
    fs::write(&manifest_path, serde_json::to_vec(&manifest).expect("manifest json")).expect("write manifest");
    let archive_path = directory.join(archive_name);
    fs::write(&archive_path, archive).expect("write archive");
    archive_path
}

#[test]
fn should_refuse_a_bundle_that_matches_the_manifest_but_not_the_embedded_table() {
    let temp_dir = temp_cache_dir();
    let manager = manager_for_version(&temp_dir, env!("CARGO_PKG_VERSION"));
    if !matches!(manager.bundle_trust().expect("trust"), BundleTrust::Embedded { .. }) {
        // ~keep Between a version bump and the release that regenerates the table, there is no
        // ~keep embedded digest to disagree with; the table-level tests cover that state.
        tracing::warn!("skipping: the embedded table does not cover this build's version");
        return;
    }

    let data = b"a bundle the manifest vouches for and the crate does not";
    let bundle = PlatformBundle {
        url: "https://example.invalid/parsers-macos-arm64.tar.zst".to_string(),
        sha256: sha256_hex(data),
        size: data.len() as u64,
    };

    let error = manager
        .verify_bundle("macos-arm64", &bundle, data)
        .expect_err("a manifest-only match must not be accepted");
    assert!(
        matches!(error, Error::UntrustedBundle { .. }),
        "expected UntrustedBundle, got {error:?}"
    );
    assert!(
        error.to_string().contains("macos-arm64"),
        "error must name the platform"
    );
}

#[test]
fn should_report_a_custom_manifest_url_instead_of_claiming_embedded_trust() {
    let temp_dir = temp_cache_dir();
    let manager = manager_for_version(&temp_dir, env!("CARGO_PKG_VERSION"));
    let _env = EnvVarGuard::set(MANIFEST_URL_ENV, "https://mirror.example.com/parsers.json");

    assert_eq!(
        manager.bundle_trust().expect("trust"),
        BundleTrust::CustomManifest,
        "a redirected manifest cannot be covered by hashes embedded for the release host"
    );
}

#[test]
fn should_write_an_integrity_sidecar_when_extracting() {
    let temp_dir = temp_cache_dir();
    let manager = manager_for_temp_dir(&temp_dir);
    let filename = library_name(&manager);
    let contents = b"library-bytes";
    let archive = compressed_tar(&[(&filename, contents)]);

    manager
        .extract_languages(&archive, &["python"])
        .expect("requested library should extract");

    let library = manager.lib_path("python");
    let sidecar = sidecar_path(&library);
    let recorded = fs::read_to_string(&sidecar).expect("sidecar should be written");
    assert_eq!(recorded.trim(), sha256_hex(contents));
    verify_cached_library(&library, &manager.library_anchor().expect("anchor"))
        .expect("freshly extracted library should verify");
}

#[test]
fn should_key_ledger_entries_on_the_library_path_not_its_name() {
    // ~keep The record anchors a path this crate installed, so copying the same bytes and
    // ~keep sidecar to another directory must not carry the trust with them.
    let temp_dir = temp_cache_dir();
    let manager = manager_for_temp_dir(&temp_dir);
    let filename = library_name(&manager);
    let archive = compressed_tar(&[(&filename, b"library-bytes")]);
    manager
        .extract_languages(&archive, &["python"])
        .expect("requested library should extract");

    let ledger = temp_dir.path().join("ledger");
    let installed = manager.lib_path("python");
    assert!(
        has_ledger_entry(&ledger, &installed),
        "extraction must record the digest"
    );

    let copy_dir = temp_dir.path().join("copied");
    fs::create_dir_all(&copy_dir).expect("copy directory");
    let copy = copy_dir.join(installed.file_name().expect("library filename"));
    fs::copy(&installed, &copy).expect("copy the library");
    fs::copy(sidecar_path(&installed), sidecar_path(&copy)).expect("copy its sidecar");

    assert!(
        !has_ledger_entry(&ledger, &copy),
        "a copied library must not inherit the record of the path it was installed at"
    );
}

#[test]
fn should_anchor_the_default_cache_root_on_the_sidecar_and_every_other_directory_on_the_ledger() {
    let temp_dir = temp_cache_dir();

    // ~keep Reads the resolved default root; nothing is written there.
    let default_dir = DownloadManager::default_cache_dir("test").expect("default cache dir");
    let default_manager = DownloadManager::with_cache_dir("test", default_dir.clone());
    assert_eq!(
        default_manager.library_anchor().expect("anchor"),
        LibraryAnchor::Sidecar,
        "the default cache root is the one directory this crate owns end to end"
    );

    let custom_dir = temp_dir.path().join("libs");
    let custom_manager = manager_for_temp_dir(&temp_dir);
    assert_eq!(
        custom_manager.library_anchor().expect("anchor"),
        LibraryAnchor::Ledger {
            directory: temp_dir.path().join("ledger")
        },
        "a caller-supplied cache directory must be anchored outside itself"
    );
    assert_ne!(custom_dir, default_dir);
}

#[test]
fn should_refuse_a_planted_library_with_a_matching_sidecar_outside_the_default_root() {
    // ~keep GHSA-2r66-mx56-cpj6: whoever controls a cache directory writes the library
    // ~keep AND its sidecar, so an agreeing pair proves nothing. Only a digest this crate
    // ~keep recorded under the private default root may anchor a non-default directory.
    let temp_dir = temp_cache_dir();
    let manager = manager_for_temp_dir(&temp_dir);
    let library = manager.lib_path("python");
    fs::create_dir_all(library.parent().expect("cache dir")).expect("cache dir");
    let planted = b"planted-parser-bytes";
    fs::write(&library, planted).expect("planted library");
    fs::write(sidecar_path(&library), format!("{}\n", sha256_hex(planted))).expect("matching sidecar");

    let error = verify_cached_library(&library, &manager.library_anchor().expect("anchor"))
        .expect_err("a sidecar the planter wrote must not anchor a non-default cache directory");

    assert!(matches!(error, Error::UntrustedLibrary { .. }), "got {error:?}");
    assert!(
        error.to_string().contains("no digest for it is recorded"),
        "the error must name the missing record: {error}"
    );
    assert!(!library.exists(), "the unrecorded library must be removed");
    assert!(!sidecar_path(&library).exists(), "its sidecar must be removed with it");
}

#[test]
fn should_accept_a_library_this_crate_extracted_into_a_non_default_cache_dir() {
    // ~keep Negative control for the refusal above: the ledger anchor must accept a
    // ~keep library this crate installed, or the check would refuse everything.
    let temp_dir = temp_cache_dir();
    let manager = manager_for_temp_dir(&temp_dir);
    let filename = library_name(&manager);
    let archive = compressed_tar(&[(&filename, b"library-bytes")]);

    manager
        .extract_languages(&archive, &["python"])
        .expect("requested library should extract");

    let library = manager.lib_path("python");
    assert!(manager.is_cached("python"), "an extracted library is cached");
    verify_cached_library(&library, &manager.library_anchor().expect("anchor"))
        .expect("a library this crate recorded should verify");
}

#[test]
fn should_accept_a_matching_sidecar_under_the_default_root() {
    // ~keep Negative control for the whole gate: the default-root contract is unchanged,
    // ~keep so a matching sidecar is still trusted there. Without this, a test suite that
    // ~keep refuses every library would look green.
    let temp_dir = temp_cache_dir();
    let manager = manager_for_temp_dir(&temp_dir);
    let library = manager.lib_path("python");
    fs::create_dir_all(library.parent().expect("cache dir")).expect("cache dir");
    let contents = b"library-bytes";
    fs::write(&library, contents).expect("stub library");
    fs::write(sidecar_path(&library), format!("{}\n", sha256_hex(contents))).expect("sidecar");

    verify_cached_library(&library, &LibraryAnchor::Sidecar).expect("the default-root contract is the sidecar");
    assert!(library.exists(), "an accepted library must be left in place");
}

#[test]
fn should_report_a_library_without_a_sidecar_as_uncached_and_untrusted() {
    let temp_dir = temp_cache_dir();
    let manager = manager_for_temp_dir(&temp_dir);
    let library = manager.lib_path("python");
    fs::create_dir_all(library.parent().unwrap()).expect("cache dir");
    fs::write(&library, b"library-bytes").expect("stub library");

    assert!(
        !manager.is_cached("python"),
        "a bare library was not installed by this version and must be re-downloaded"
    );

    let error = verify_cached_library(&library, &manager.library_anchor().expect("anchor"))
        .expect_err("a library without the record this crate writes is untrusted");
    assert!(matches!(error, Error::UntrustedLibrary { .. }), "got {error:?}");
    assert!(!library.exists(), "the unchecked library must be removed");
}

#[test]
fn should_detect_a_library_modified_after_install() {
    let temp_dir = temp_cache_dir();
    let manager = manager_for_temp_dir(&temp_dir);
    let filename = library_name(&manager);
    let archive = compressed_tar(&[(&filename, b"library-bytes")]);
    manager
        .extract_languages(&archive, &["python"])
        .expect("requested library should extract");
    let library = manager.lib_path("python");
    let anchor = manager.library_anchor().expect("anchor");

    verify_cached_library(&library, &anchor).expect("the installed bytes should verify");

    fs::write(&library, b"different-bytes").expect("modify the installed library");
    let error = verify_cached_library(&library, &anchor).expect_err("a modified library must be refused");
    assert!(matches!(error, Error::UntrustedLibrary { .. }), "got {error:?}");
    assert!(
        error.to_string().contains("SHA-256 is"),
        "error should report the mismatch: {error}"
    );
    assert!(!library.exists(), "the modified library must be removed");
    assert!(
        !sidecar_path(&library).exists(),
        "its stale sidecar must be removed too"
    );
}

#[test]
fn should_install_from_a_release_directory_without_network_access() {
    let temp_dir = temp_cache_dir();
    // ~keep A version the embedded table does not cover: offline installation still verifies
    // ~keep against the manifest, and the table state is reported rather than assumed.
    let manager = manager_for_version(&temp_dir, "test");
    let filename = library_name(&manager);
    let archive = compressed_tar(&[(&filename, b"library-bytes")]);
    let digest = sha256_hex(&archive);
    let release_dir = tempfile::Builder::new()
        .prefix("tslp-release-")
        .tempdir()
        .expect("release dir");

    write_release_dir(
        release_dir.path(),
        "test",
        &DownloadManager::platform_key(),
        "parsers-test.tar.zst",
        &archive,
        &digest,
    );

    manager
        .install_from_dir(release_dir.path(), &["python"])
        .expect("a matching local release should install");

    assert_eq!(
        fs::read(manager.lib_path("python")).expect("installed library"),
        b"library-bytes"
    );
    verify_cached_library(&manager.lib_path("python"), &manager.library_anchor().expect("anchor"))
        .expect("installed library should verify");
}

#[test]
fn should_enforce_the_embedded_table_only_while_it_describes_this_version() {
    let temp_dir = temp_cache_dir();
    let manager = manager_for_version(&temp_dir, env!("CARGO_PKG_VERSION"));
    let filename = library_name(&manager);
    let archive = compressed_tar(&[(&filename, b"library-bytes")]);
    let digest = sha256_hex(&archive);
    let platform = DownloadManager::platform_key();
    let release_dir = tempfile::Builder::new()
        .prefix("tslp-release-")
        .tempdir()
        .expect("release dir");

    write_release_dir(
        release_dir.path(),
        env!("CARGO_PKG_VERSION"),
        &platform,
        "parsers-tampered.tar.zst",
        &archive,
        // ~keep The manifest vouches for exactly these bytes; only the embedded table disagrees.
        &digest,
    );

    match crate::download::bundle_hashes::lookup(env!("CARGO_PKG_VERSION"), &platform) {
        Ok(Some(expected)) => {
            let error = manager
                .install_from_dir(release_dir.path(), &["python"])
                .expect_err("an archive the embedded table does not know must be refused");
            assert!(
                matches!(error, Error::UntrustedBundle { .. }),
                "expected UntrustedBundle for a covered platform, got {error:?}"
            );
            assert_ne!(expected, digest);
            assert!(
                !manager.lib_path("python").exists(),
                "a refused archive must not leave a library in the cache"
            );
            assert!(
                !manager
                    .version_cache_dir()
                    .expect("version dir")
                    .join("bundles")
                    .read_dir()
                    .map(|mut entries| entries.any(|entry| entry.is_ok()))
                    .unwrap_or(false),
                "a refused archive must not be cached either"
            );
        }
        _ => {
            // ~keep Between a version bump and the publish job that refreshes the table, the
            // ~keep manifest is the only trust anchor. The install must still succeed.
            manager
                .install_from_dir(release_dir.path(), &["python"])
                .expect("without an embedded entry the manifest is the sole trust anchor");
            assert!(
                manager.lib_path("python").exists(),
                "an unanchored manifest should still install into the cache"
            );
        }
    }
}

#[test]
fn should_record_sidecars_for_every_library_when_extracting_the_whole_bundle() {
    let temp_dir = temp_cache_dir();
    let manager = manager_for_temp_dir(&temp_dir);
    let python = library_name(&manager);
    let rust = manager
        .lib_path("rust")
        .file_name()
        .expect("library path has a filename")
        .to_string_lossy()
        .into_owned();
    let archive = compressed_tar(&[(&python, b"python-bytes"), (&rust, b"rust-bytes")]);

    let count = manager.extract_all_libs(&archive).expect("whole-bundle extraction");

    assert_eq!(count, 2);
    let anchor = manager.library_anchor().expect("anchor");
    for (language, contents) in [("python", b"python-bytes".as_slice()), ("rust", b"rust-bytes")] {
        let library = manager.lib_path(language);
        assert_eq!(
            fs::read_to_string(sidecar_path(&library)).expect("sidecar").trim(),
            sha256_hex(contents),
            "{language} sidecar"
        );
        verify_cached_library(&library, &anchor).expect("extracted library should verify");
    }
}

use super::*;

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn pack_is_send_and_sync() {
    assert_send_sync::<Pack>();
}

#[test]
fn test_available_languages() {
    let pack = Pack::new();
    let langs = pack.available_languages();
    let _ = langs;
}

#[test]
fn test_has_language() {
    let pack = Pack::new();
    let langs = pack.available_languages();
    if !langs.is_empty() {
        assert!(pack.has_language(&langs[0]));
    }
    assert!(!pack.has_language("nonexistent_language_xyz"));
}

#[test]
fn test_get_language_invalid() {
    let result = Pack::new().language("nonexistent_language_xyz");
    assert!(result.is_err());
}

#[test]
#[ignore = "loads all 426 dynamic libraries — run with --ignored"]
fn test_get_language_and_parse() {
    let pack = Pack::new();
    let langs = pack.available_languages();
    for lang_name in &langs {
        let lang = pack
            .language(lang_name.as_str())
            .unwrap_or_else(|e| panic!("Failed to load language '{lang_name}': {e}"));
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&lang)
            .unwrap_or_else(|e| panic!("Failed to set language '{lang_name}': {e}"));
        let tree = parser.parse("x", None);
        assert!(tree.is_some(), "Parser for '{lang_name}' should parse a string");
    }
}

#[test]
fn test_get_parser() {
    let pack = Pack::new();
    let langs = pack.available_languages();
    if let Some(first) = langs.first() {
        let parser = pack.parser(first.as_str());
        assert!(parser.is_ok(), "parser should succeed for '{first}'");
    }
}

#[test]
fn test_pack_config_default() {
    let config = PackConfig::default();
    assert!(config.cache_dir.is_none());
    assert!(config.languages.is_none());
    assert!(config.groups.is_none());
}

#[test]
fn feature_default_is_structure_imports_exports() {
    let config = ProcessConfig::new("python");
    assert!(config.has(Feature::Structure));
    assert!(config.has(Feature::Imports));
    assert!(config.has(Feature::Exports));
    assert!(!config.has(Feature::Comments));
    assert!(!config.has(Feature::DataExtraction));
}

#[test]
fn feature_all_enables_every_feature_and_minimal_enables_none() {
    let all = ProcessConfig::new("python").all();
    assert_eq!(all.features.as_ref().map(Vec::len), Some(Feature::ALL.len()));
    for feature in Feature::ALL {
        assert!(all.has(feature), "{feature:?} should be enabled by all()");
    }

    let minimal = ProcessConfig::new("python").minimal();
    assert_eq!(minimal.features.as_deref(), Some(&[][..]));
    for feature in Feature::ALL {
        assert!(!minimal.has(feature), "{feature:?} should be disabled by minimal()");
    }
}

#[test]
fn unset_features_fall_back_to_the_default_set() {
    let config = ProcessConfig {
        features: None,
        ..ProcessConfig::new("python")
    };
    for feature in Feature::DEFAULT {
        assert!(config.has(feature), "{feature:?} should be enabled when unset");
    }
    assert!(!config.has(Feature::Symbols));
}

#[test]
fn with_feature_is_idempotent() {
    let config = ProcessConfig::new("python")
        .minimal()
        .with_feature(Feature::Symbols)
        .with_feature(Feature::Symbols);
    assert_eq!(config.features, Some(vec![Feature::Symbols]));
}

#[test]
fn typed_download_error_display_names_the_message() {
    let error = Error::download("manifest request failed");
    let Error::Download { message, url } = &error else {
        panic!("expected a Download error, got {error:?}");
    };
    assert_eq!(message, "manifest request failed");
    assert!(url.is_none());
    assert!(error.to_string().contains("manifest request failed"));
}

#[cfg(feature = "download")]
#[test]
fn two_packs_with_different_cache_dirs_report_different_cache_dir() {
    let first_base = tempfile::Builder::new()
        .prefix("tslp-pack-first-")
        .tempdir()
        .expect("first temp dir");
    let second_base = tempfile::Builder::new()
        .prefix("tslp-pack-second-")
        .tempdir()
        .expect("second temp dir");

    let first = Pack::with_config(PackConfig {
        cache_dir: Some(first_base.path().to_path_buf()),
        languages: None,
        groups: None,
    })
    .expect("first pack should be constructible");
    let second = Pack::with_config(PackConfig {
        cache_dir: Some(second_base.path().to_path_buf()),
        languages: None,
        groups: None,
    })
    .expect("second pack should be constructible");

    let first_dir = first.cache_dir().expect("first cache dir");
    let second_dir = second.cache_dir().expect("second cache dir");
    assert_ne!(first_dir, second_dir);
    assert!(first_dir.starts_with(first_base.path().to_str().expect("utf-8 path")));
    assert!(second_dir.starts_with(second_base.path().to_str().expect("utf-8 path")));
}

#[cfg(feature = "download")]
#[test]
fn cache_dir_is_rooted_under_the_configured_base() {
    let base = tempfile::Builder::new()
        .prefix("tslp-pack-base-")
        .tempdir()
        .expect("temp dir");

    let pack = Pack::with_config(PackConfig {
        cache_dir: Some(base.path().to_path_buf()),
        languages: None,
        groups: None,
    })
    .expect("pack should be constructible");

    let dir = std::path::PathBuf::from(pack.cache_dir().expect("cache dir should resolve"));
    assert!(dir.starts_with(base.path()));
    assert_eq!(
        dir,
        base.path()
            .join("tree-sitter-language-pack")
            .join(format!("v{}", env!("CARGO_PKG_VERSION")))
            .join("libs")
    );
}

#[cfg(feature = "download")]
#[test]
fn should_select_known_but_not_downloaded_languages_for_download() {
    // ~keep Regression for #201: a known language that is not on disk must be selected
    // ~keep for download even when `has_language` reports it present.
    let empty = tempfile::Builder::new()
        .prefix("tslp-201-empty-")
        .tempdir()
        .expect("temp dir");
    let pack = Pack::with_config(PackConfig {
        cache_dir: Some(empty.path().to_path_buf()),
        languages: None,
        groups: None,
    })
    .expect("pack should be constructible");
    let _ = pack.ensure_cache_registered();

    let is_static = |name: &str| crate::registry::STATIC_LANGUAGES.iter().any(|&(s, _)| s == name);
    if let Some(&(linked, _)) = crate::registry::STATIC_LANGUAGES.first() {
        assert!(
            crate::pack::languages_needing_download(pack.registry(), [linked]).is_empty(),
            "a statically linked language must never be selected for download"
        );
    }
    let Some(target) = crate::registry::KNOWN_LANGUAGES
        .iter()
        .copied()
        .find(|name| !is_static(name))
    else {
        return;
    };
    assert!(
        pack.has_language(target),
        "a download-enabled build must report canonical manifest languages as known"
    );
    let selected = crate::pack::languages_needing_download(pack.registry(), [target]);
    assert_eq!(
        selected,
        vec![target],
        "a known-but-not-on-disk language must be selected for download"
    );
}

#[cfg(feature = "download")]
#[test]
fn recover_poisoned_lock_recovers_an_unpoisoned_value() {
    // ~keep The per-pack download lock guards no data, so a panic while it is held must
    // ~keep not brick later downloads. This exercises the shared recovery helper.
    let lock = std::sync::Mutex::new(());
    let poison_result = std::panic::catch_unwind(|| {
        let _guard = lock.lock().expect("lock should not already be poisoned");
        panic!("intentional panic to poison the test lock");
    });
    assert!(poison_result.is_err());
    assert!(lock.is_poisoned());

    let guard = match lock.lock() {
        Ok(guard) => guard,
        Err(poisoned) => crate::recover_poisoned_lock("test", poisoned),
    };
    drop(guard);
}

#[cfg(all(feature = "download", feature = "dynamic-loading", not(target_arch = "wasm32")))]
#[test]
fn should_refuse_a_planted_library_in_a_repository_supplied_cache_dir() {
    // ~keep GHSA-2r66-mx56-cpj6, remaining vector: an application builds a Pack from a
    // ~keep cache_dir inside an untrusted checkout. The repository supplies the library
    // ~keep and its matching sidecar, so the sidecar cannot be the anchor there.
    let Some(language) = crate::registry::KNOWN_LANGUAGES
        .iter()
        .copied()
        .find(|name| !crate::registry::is_statically_compiled(name))
    else {
        tracing::warn!("every known grammar is statically compiled; skipping the repository cache test");
        return;
    };
    let checkout = tempfile::Builder::new()
        .prefix("tslp-untrusted-checkout-")
        .tempdir()
        .expect("temporary checkout should be created");
    let pack = Pack::with_config(PackConfig {
        cache_dir: Some(checkout.path().to_path_buf()),
        languages: None,
        groups: None,
    })
    .expect("pack should be constructible");

    let cache_dir = std::path::PathBuf::from(pack.cache_dir().expect("cache dir should resolve"));
    let library = crate::download::DownloadManager::with_cache_dir(env!("CARGO_PKG_VERSION"), cache_dir.clone())
        .lib_path(language);
    std::fs::create_dir_all(&cache_dir).expect("repository cache dir");
    let planted = b"planted-parser-bytes";
    std::fs::write(&library, planted).expect("planted library");
    std::fs::write(
        crate::download::sidecar_path(&library),
        format!("{}\n", crate::download::sha256_hex(planted)),
    )
    .expect("the planter writes a matching sidecar");

    let error = pack
        .language_cache_only(language)
        .expect_err("a planted library this crate never installed must not load");
    assert!(
        matches!(error, Error::CacheMiss(_)),
        "a refused library reads as an offline miss, got {error:?}"
    );
    assert!(
        !library.exists(),
        "the planted library must be removed by the verification, proving it ran before any dlopen"
    );
}

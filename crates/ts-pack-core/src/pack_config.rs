use std::path::PathBuf;

/// Environment variable that re-enables a `cache_dir` found in a discovered,
/// repository-local `language-pack.toml`.
///
/// `cache_dir` decides which directory this process loads parser libraries from
/// with `dlopen`, so a value that comes from a file inside the repository being
/// processed is an execution primitive: whoever can commit to that repository can
/// point the loader at a shared library they wrote. It is therefore ignored on the
/// discovery path unless the user opts in with this variable (`1`, `true`, `yes` or
/// `on`, case-insensitive).
///
/// Explicit sources keep honouring the key, because they express the user's own
/// choice rather than repository content: [`PackConfig::from_toml_file`], a
/// programmatically constructed [`PackConfig`], the
/// `TREE_SITTER_LANGUAGE_PACK_CACHE_DIR` environment variable, and the user-level
/// config under `$XDG_CONFIG_HOME`.
pub const ALLOW_REPO_CACHE_DIR_ENV: &str = "TREE_SITTER_LANGUAGE_PACK_ALLOW_REPO_CACHE_DIR";

/// Which CA root set the downloader's TLS client should trust.
///
/// `Platform` (the default) uses the host OS trust store via
/// `rustls-platform-verifier` — matching the behaviour of `curl`, `pip`, and
/// `git` and honouring locally installed CAs (corp TLS-intercepting proxies,
/// internal mirrors, WSL2 with Windows-managed certs, RHEL/UBI with extra
/// anchors). `WebPki` uses ureq's bundled Mozilla roots only; pick this on
/// hosts whose platform trust store is intentionally narrowed or where the
/// bundled Mozilla roots are required for reproducibility.
///
/// Selected at process start via the `TREE_SITTER_LANGUAGE_PACK_TLS_ROOTS`
/// environment variable (`platform` or `webpki`, case-insensitive). The enum
/// is exposed publicly for callers that construct a
/// [`crate::download::DownloadManager`] directly via
/// [`crate::download::DownloadManager::with_cache_dir_and_tls`].
#[cfg_attr(alef, alef(skip))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TlsRootsMode {
    #[default]
    /// Use the host OS platform trust store (default); honours locally installed CAs.
    Platform,
    /// Use the bundled Mozilla WebPKI root certificates only.
    WebPki,
}

/// Configuration for the tree-sitter language pack.
///
/// Controls the cache directory and the language/group lists a caller or the CLI
/// can pre-download. Can be loaded from a TOML file, constructed programmatically,
/// or passed as a dict/object from language bindings.
///
/// # Example
///
/// ```no_run
/// use tree_sitter_language_pack::PackConfig;
///
/// let config = PackConfig {
///     cache_dir: None,
///     languages: Some(vec!["python".to_string(), "rust".to_string()]),
///     groups: None,
/// };
/// ```
#[derive(Debug, Clone, Default)]
#[cfg_attr(
    any(feature = "config", feature = "download"),
    derive(serde::Serialize, serde::Deserialize)
)]
pub struct PackConfig {
    /// Override the BASE directory the parser cache lives under.
    ///
    /// This is a base, not the final library path: the crate appends
    /// `tree-sitter-language-pack/v{version}/libs` to it, exactly as it does to the
    /// platform default. So `cache_dir = "/tmp/my-parsers"` resolves to
    /// `/tmp/my-parsers/tree-sitter-language-pack/v{version}/libs/`.
    ///
    /// The suffix is not cosmetic. It keeps the whole cache tree — manifest, bundles
    /// and lock file included — inside a directory this crate owns and versions.
    /// Earlier releases used this path verbatim, which put those files in the
    /// configured directory's PARENT and let a cache built by one crate version be
    /// reused by another. ~keep
    ///
    /// Default base: the platform cache dir, e.g. `~/.cache` on Linux.
    ///
    /// A value read from a *discovered*, repository-local `language-pack.toml` is
    /// ignored: the file is repository content, and this key selects the directory
    /// native parser libraries are loaded from, so honouring it would let whoever
    /// wrote the repository run code. [`ALLOW_REPO_CACHE_DIR_ENV`] re-enables it
    /// explicitly. A value from [`PackConfig::from_toml_file`], from code, or from
    /// the user-level config under `$XDG_CONFIG_HOME` is honoured.
    ///
    /// A base that resolves outside the default cache root is verified against a
    /// ledger of the digests this crate installed, kept under the default root,
    /// rather than against the sidecar next to each library: whoever supplies this
    /// directory can write both a library and its sidecar. GHSA-2r66-mx56-cpj6.
    #[cfg_attr(any(feature = "config", feature = "download"), serde(default))]
    pub cache_dir: Option<PathBuf>,

    /// Languages a caller can pre-download with [`Pack::prefetch`](crate::Pack::prefetch).
    ///
    /// Each entry is a language name (e.g. `"python"`, `"rust"`). Building a pack
    /// from this configuration stores the list; it does not download anything until
    /// `prefetch` or `download` is called.
    #[cfg_attr(any(feature = "config", feature = "download"), serde(default))]
    pub languages: Option<Vec<String>>,

    /// Language groups a caller can pre-download with
    /// [`Pack::download_group`](crate::Pack::download_group).
    ///
    /// Group names come from the remote manifest, so the valid set is not fixed
    /// by this crate; the published manifest currently defines only `"all"`.
    /// Call [`Pack::manifest_groups`](crate::Pack::manifest_groups) to enumerate
    /// them. An unknown name makes `download_group` fail. ~keep
    #[cfg_attr(any(feature = "config", feature = "download"), serde(default))]
    pub groups: Option<Vec<String>>,
}

impl PackConfig {
    /// Load configuration from a TOML file.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or the TOML is invalid.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use std::path::Path;
    /// use tree_sitter_language_pack::PackConfig;
    ///
    /// let config = PackConfig::from_toml_file(Path::new("language-pack.toml")).unwrap();
    /// ```
    #[cfg_attr(alef, alef(skip))]
    #[cfg(feature = "config")]
    pub fn from_toml_file(path: &std::path::Path) -> Result<Self, crate::error::Error> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| crate::error::Error::Config(format!("Failed to read {}: {e}", path.display())))?;
        toml::from_str(&content)
            .map_err(|e| crate::error::Error::Config(format!("Failed to parse {}: {e}", path.display())))
    }

    /// Discover configuration by searching for `language-pack.toml` in:
    ///
    /// 1. Current directory and up to 10 parent directories
    /// 2. `$XDG_CONFIG_HOME/tree-sitter-language-pack/config.toml`
    /// 3. `~/.config/tree-sitter-language-pack/config.toml`
    ///
    /// Returns `None` if no candidate file exists at any searched location, or
    /// if a candidate exists but cannot be read or parsed. In the latter case a
    /// `tracing::warn!` names the offending path before this returns `None`.
    /// Callers that need to distinguish "no config" from "broken config" — the
    /// CLI does, because it reports a malformed file to the user by path —
    /// should use [`Self::try_discover`] instead. This signature stays
    /// infallible to keep the public API source-compatible. ~keep
    ///
    /// # Example
    ///
    /// ```no_run
    /// use tree_sitter_language_pack::PackConfig;
    ///
    /// if let Some(config) = PackConfig::discover() {
    ///     println!("Found config with {:?} languages", config.languages);
    /// }
    /// ```
    #[cfg_attr(alef, alef(skip))]
    #[cfg(feature = "config")]
    pub fn discover() -> Option<Self> {
        match Self::try_discover() {
            Ok(config) => config,
            Err(error) => {
                tracing::warn!(%error, "discovered language-pack.toml could not be loaded; treating as absent");
                None
            }
        }
    }

    /// Discover configuration, reporting a broken candidate file as an error.
    ///
    /// Searches the same locations as [`Self::discover`]. Search stops at the
    /// first *existing* candidate. If that file exists but fails to read or
    /// parse, this returns `Err` naming the offending path rather than
    /// silently treating it as "no config" and falling through to a different
    /// candidate further up the search order — that would make a broken
    /// `language-pack.toml` indistinguishable from an absent one, and silently
    /// discard the user's cache directory and pre-download list. ~keep
    ///
    /// A `cache_dir` coming from a candidate found by walking the current
    /// directory and its parents is dropped with a warning: that file is
    /// repository content, and the key decides where native parser libraries are
    /// loaded from. See [`ALLOW_REPO_CACHE_DIR_ENV`] for the explicit opt-in. The
    /// user-level candidate under `$XDG_CONFIG_HOME` keeps the key, because it is
    /// the user's own file rather than a repository's.
    ///
    /// # Errors
    ///
    /// Returns an error if a candidate configuration file exists but cannot be
    /// read or is not valid TOML.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use tree_sitter_language_pack::PackConfig;
    ///
    /// match PackConfig::try_discover() {
    ///     Ok(Some(config)) => println!("Found config with {:?} languages", config.languages),
    ///     Ok(None) => println!("No config file found"),
    ///     Err(e) => eprintln!("language-pack.toml found but invalid: {e}"),
    /// }
    /// ```
    #[cfg_attr(alef, alef(skip))]
    #[cfg(feature = "config")]
    pub fn try_discover() -> Result<Option<Self>, crate::error::Error> {
        if let Ok(cwd) = std::env::current_dir() {
            let mut dir: &std::path::Path = cwd.as_path();
            for _ in 0..10 {
                let candidate = dir.join("language-pack.toml");
                if candidate.exists() {
                    let config = Self::from_toml_file(&candidate)?;
                    let config = if repo_cache_dir_allowed() {
                        config
                    } else {
                        Self::without_repo_cache_dir(config, &candidate)
                    };
                    return Ok(Some(config));
                }
                match dir.parent() {
                    Some(parent) => dir = parent,
                    None => break,
                }
            }
        }

        if let Some(config_dir) = dirs::config_dir() {
            let candidate = config_dir.join("tree-sitter-language-pack").join("config.toml");
            if candidate.exists() {
                return Self::from_toml_file(&candidate).map(Some);
            }
        }

        Ok(None)
    }

    /// Drop a `cache_dir` that came from a discovered, repository-local file.
    ///
    /// The rest of the configuration is user intent (which languages to warm), so
    /// only the key that selects a `dlopen` directory is removed. Logging the
    /// removal by path keeps a cache move that suddenly stops working diagnosable
    /// instead of silent.
    #[cfg(feature = "config")]
    fn without_repo_cache_dir(mut config: Self, path: &std::path::Path) -> Self {
        if let Some(dir) = config.cache_dir.take() {
            tracing::warn!(
                config = %path.display(),
                cache_dir = %dir.display(),
                "ignoring `cache_dir` from a repository-local language-pack.toml: the file is \
                 repository content, and this key selects the directory native parser libraries \
                 are loaded from. Set {} to honour it, or pass the cache directory through the \
                 API or TREE_SITTER_LANGUAGE_PACK_CACHE_DIR.",
                ALLOW_REPO_CACHE_DIR_ENV,
            );
        }
        config
    }
}

/// Whether the user explicitly allowed a repository-local `cache_dir`.
#[cfg(feature = "config")]
fn repo_cache_dir_allowed() -> bool {
    repo_cache_dir_allowed_from(std::env::var(ALLOW_REPO_CACHE_DIR_ENV).ok().as_deref())
}

/// Parse the opt-in value: only an explicit truthy spelling enables it, so an
/// unset, empty or unrecognised value leaves the guard on.
#[cfg(feature = "config")]
fn repo_cache_dir_allowed_from(value: Option<&str>) -> bool {
    value.is_some_and(|raw| {
        let raw = raw.trim();
        ["1", "true", "yes", "on"]
            .iter()
            .any(|accepted| raw.eq_ignore_ascii_case(accepted))
    })
}

#[cfg(all(test, feature = "config"))]
mod tests {
    // ~keep Test assertions legitimately use unwrap/expect; production code stays
    // ~keep covered by the crate-wide `unwrap_used`/`expect_used` deny in Cargo.toml.
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    // ~keep `discover()`/`try_discover()` read the process-wide current directory,
    // ~keep which cannot be mutated by more than one test at a time in a parallel test
    // ~keep run (test-independence). `CWD_LOCK` serializes the two tests below against
    // ~keep each other, and `CwdOverride` restores the original directory on drop —
    // ~keep even if an assertion panics — so no other test in this binary observes the
    // ~keep temporary directory change.
    static CWD_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    struct CwdOverride {
        original: std::path::PathBuf,
        _guard: std::sync::MutexGuard<'static, ()>,
    }

    impl CwdOverride {
        fn new(dir: &std::path::Path) -> Self {
            let guard = CWD_LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let original = std::env::current_dir().expect("current dir should be readable");
            std::env::set_current_dir(dir).expect("current dir should be settable");
            Self {
                original,
                _guard: guard,
            }
        }
    }

    impl Drop for CwdOverride {
        fn drop(&mut self) {
            std::env::set_current_dir(&self.original).expect("original current dir should be restorable");
        }
    }

    #[test]
    fn should_return_err_naming_the_path_when_try_discover_finds_malformed_toml() {
        let temp_dir = tempfile::Builder::new()
            .prefix("tslp-pack-config-discover-")
            .tempdir()
            .expect("temp dir should be created");
        let path = temp_dir.path().join("language-pack.toml");
        std::fs::write(&path, "this is not [ valid toml").expect("malformed file should be written");
        let _cwd = CwdOverride::new(temp_dir.path());

        let error = PackConfig::try_discover().expect_err("malformed TOML must not silently succeed");

        let message = error.to_string();
        assert!(
            message.contains(&path.display().to_string()),
            "error must name the offending path; got: {message}"
        );
    }

    #[test]
    fn should_return_none_when_discover_finds_malformed_toml() {
        let temp_dir = tempfile::Builder::new()
            .prefix("tslp-pack-config-discover-")
            .tempdir()
            .expect("temp dir should be created");
        let path = temp_dir.path().join("language-pack.toml");
        std::fs::write(&path, "this is not [ valid toml").expect("malformed file should be written");
        let _cwd = CwdOverride::new(temp_dir.path());

        let config = PackConfig::discover();

        assert!(
            config.is_none(),
            "a malformed config file must be reported via a warning and treated as absent, \
             not silently accepted; got: {config:?}"
        );
    }

    #[test]
    fn should_return_err_naming_the_path_when_config_file_is_malformed_toml() {
        let temp_dir = tempfile::Builder::new()
            .prefix("tslp-pack-config-")
            .tempdir()
            .expect("temp dir should be created");
        let path = temp_dir.path().join("language-pack.toml");
        std::fs::write(&path, "this is not [ valid toml").expect("malformed file should be written");

        let error = PackConfig::from_toml_file(&path).expect_err("malformed TOML must not silently succeed");

        let message = error.to_string();
        assert!(
            message.contains(&path.display().to_string()),
            "error must name the offending path; got: {message}"
        );
    }

    #[test]
    fn should_return_err_naming_the_path_when_config_file_is_missing() {
        let temp_dir = tempfile::Builder::new()
            .prefix("tslp-pack-config-")
            .tempdir()
            .expect("temp dir should be created");
        let path = temp_dir.path().join("missing.toml");

        let error = PackConfig::from_toml_file(&path).expect_err("missing file must error, not silently produce None");

        let message = error.to_string();
        assert!(
            message.contains(&path.display().to_string()),
            "error must name the missing path; got: {message}"
        );
    }

    #[test]
    fn should_return_ok_when_config_file_is_well_formed_toml() {
        let temp_dir = tempfile::Builder::new()
            .prefix("tslp-pack-config-")
            .tempdir()
            .expect("temp dir should be created");
        let path = temp_dir.path().join("language-pack.toml");
        std::fs::write(&path, "languages = [\"python\", \"rust\"]\n").expect("config file should be written");

        let config = PackConfig::from_toml_file(&path).expect("well-formed config should parse");

        assert_eq!(config.languages, Some(vec!["python".to_string(), "rust".to_string()]));
    }

    #[test]
    fn should_keep_cache_dir_from_an_explicit_config_file() {
        let temp_dir = tempfile::Builder::new()
            .prefix("tslp-pack-config-")
            .tempdir()
            .expect("temp dir should be created");
        let path = temp_dir.path().join("language-pack.toml");
        std::fs::write(&path, "cache_dir = \"/opt/parsers\"\n").expect("config file should be written");

        let config = PackConfig::from_toml_file(&path).expect("well-formed config should parse");

        assert_eq!(
            config.cache_dir,
            Some(PathBuf::from("/opt/parsers")),
            "an explicit from_toml_file call is the caller's own choice and must keep cache_dir"
        );
    }

    #[test]
    fn should_drop_cache_dir_from_a_repository_local_config() {
        let config = PackConfig {
            cache_dir: Some(PathBuf::from(".")),
            languages: Some(vec!["python".to_string()]),
            groups: None,
        };

        let stripped = PackConfig::without_repo_cache_dir(config, std::path::Path::new("/repo/language-pack.toml"));

        assert!(
            stripped.cache_dir.is_none(),
            "a repository-local config must not select the dlopen directory"
        );
        assert_eq!(
            stripped.languages,
            Some(vec!["python".to_string()]),
            "only cache_dir is untrusted; the pre-download list must be kept"
        );
    }

    #[test]
    fn should_recognise_only_explicit_opt_in_values() {
        let accepted: [Option<&str>; 5] = [Some("1"), Some("true"), Some("TRUE"), Some(" yes "), Some("on")];
        for value in accepted {
            assert!(
                repo_cache_dir_allowed_from(value),
                "{value:?} must enable the repository-local cache_dir"
            );
        }

        let rejected: [Option<&str>; 7] = [
            None,
            Some(""),
            Some("   "),
            Some("0"),
            Some("false"),
            Some("no"),
            Some("maybe"),
        ];
        for value in rejected {
            assert!(!repo_cache_dir_allowed_from(value), "{value:?} must leave the guard on");
        }
    }

    #[test]
    fn should_gate_a_cache_dir_discovered_above_the_current_directory() {
        let temp_dir = tempfile::Builder::new()
            .prefix("tslp-pack-config-discover-")
            .tempdir()
            .expect("temp dir should be created");
        std::fs::write(
            temp_dir.path().join("language-pack.toml"),
            "cache_dir = \".\"\nlanguages = [\"python\"]\n",
        )
        .expect("config file should be written");
        let nested = temp_dir.path().join("crate-a").join("src");
        std::fs::create_dir_all(&nested).expect("nested directory should be created");
        let _cwd = CwdOverride::new(&nested);

        let config = PackConfig::try_discover()
            .expect("a well-formed config must not error")
            .expect("the parent-directory candidate should be found");

        assert_eq!(
            config.languages,
            Some(vec!["python".to_string()]),
            "the pre-download list must still come from the discovered file"
        );
        if repo_cache_dir_allowed() {
            assert_eq!(
                config.cache_dir,
                Some(PathBuf::from(".")),
                "the explicit opt-in must restore the configured cache directory"
            );
        } else {
            assert!(
                config.cache_dir.is_none(),
                "a repository's own language-pack.toml must not choose where libraries are loaded from"
            );
        }
    }
}

//! The explicit [`Pack`] handle.
//!
//! A `Pack` owns its configuration, its language registry, and the intra-process
//! lock that serializes downloads to *this* pack's cache. It replaces the old
//! process-global mutable API (`init`, `configure`, the global registry and the
//! global cache dir); two packs with different `PackConfig::cache_dir` values can
//! coexist in one process without observing each other's cache.
//!
//! # Process-global state that remains
//!
//! Four pieces deliberately stay process-global, because their lifetime is the
//! process:
//!
//! - The default pack behind the free [`crate::process`] and [`crate::get_language`],
//!   so that they load a grammar once.
//! - [`crate::registry`]'s loaded `libloading::Library` handles, whose code a
//!   `Language` borrows for as long as it lives. Unloading is a use-after-free.
//! - The compiled-query cache, keyed by language and query kind.
//! - The per-grammar external-scanner locks for languages whose scanner keeps
//!   mutable global state.
//!
//! One grammar version may be loaded per process: a `Language` returned by one
//! pack may be used with another pack's parser, but the underlying library is
//! shared and never redistributed. Keep a single grammar version in a process.

#[cfg(any(feature = "dynamic-loading", feature = "download"))]
use std::path::PathBuf;
#[cfg(feature = "download")]
use std::sync::Mutex;
use std::sync::{Arc, PoisonError, RwLock};

#[cfg(feature = "download")]
use crate::download::DownloadManager;
use crate::error::Error;
use crate::grammar_source::GrammarSource;
use crate::pack_config::PackConfig;
use crate::process_config::ProcessConfig;
use crate::registry::{LanguageRegistry, resolve_alias};
use crate::{Language, Parser, ProcessResult};

/// An explicit handle to a configured language pack.
///
/// Construct one with [`Pack::new`] for defaults, [`Pack::with_config`] to apply
/// an explicit configuration, or [`Pack::discover`] to read `language-pack.toml`
/// from the filesystem. Every method takes `&self`; a `Pack` is `Send + Sync` and
/// may be shared across threads.
pub struct Pack {
    config: PackConfig,
    registry: LanguageRegistry,
    #[cfg(feature = "download")]
    download_lock: Mutex<()>,
    #[cfg(feature = "download")]
    registered_cache_dir: Mutex<Option<PathBuf>>,
}

impl Pack {
    /// Create a pack with the default configuration and cache directory.
    ///
    /// No language is downloaded until a method that needs it is called.
    pub fn new() -> Self {
        Self::from_config(PackConfig::default())
    }

    /// Create a pack from an explicit configuration.
    ///
    /// Verifies a pre-existing custom cache directory before it can be registered
    /// as a search path; an absent directory is accepted and created lazily by the
    /// downloader.
    ///
    /// # Errors
    ///
    /// Returns an error when the configured cache directory cannot be resolved or
    /// an existing directory is not safely owned by this user.
    ///
    /// Bindings use the free [`crate::pack_with_config`] factory: alef cannot emit a
    /// delegatable constructor that takes a DTO parameter and returns this handle,
    /// but it can emit the same signature as a free function.
    #[cfg_attr(alef, alef(skip))]
    pub fn with_config(config: PackConfig) -> Result<Pack, Error> {
        #[cfg(feature = "download")]
        {
            let dir = effective_cache_dir(&config)?;
            crate::download::verify_cache_dir_if_present(&dir)?;
        }
        Ok(Self::from_config(config))
    }

    /// Discover `language-pack.toml` and build a pack from it.
    ///
    /// Searches the current directory and its parents, then the platform config
    /// directory. Returns `Ok(None)` when no candidate file exists. A candidate
    /// that exists but cannot be parsed is reported as an error rather than being
    /// silently ignored.
    ///
    /// # Errors
    ///
    /// Returns an error if a discovered file is unreadable or malformed, or if the
    /// resulting configuration cannot be applied.
    pub fn discover() -> Result<Option<Pack>, Error> {
        #[cfg(feature = "config")]
        {
            match PackConfig::try_discover()? {
                Some(config) => Self::with_config(config).map(Some),
                None => Ok(None),
            }
        }
        #[cfg(not(feature = "config"))]
        {
            Ok(None)
        }
    }

    fn from_config(config: PackConfig) -> Self {
        Self {
            config,
            registry: LanguageRegistry::new(),
            #[cfg(feature = "download")]
            download_lock: Mutex::new(()),
            #[cfg(feature = "download")]
            registered_cache_dir: Mutex::new(None),
        }
    }

    /// A copy of the configuration this pack was built with.
    pub fn configuration(&self) -> PackConfig {
        self.config.clone()
    }

    /// Get a tree-sitter [`Language`] by name using this pack.
    ///
    /// Resolves aliases (e.g. `"shell"` -> `"bash"`). With the `download` feature
    /// enabled, fetches the parser from the release host when it is not already
    /// available locally.
    ///
    /// # Errors
    ///
    /// Returns [`Error::LanguageNotFound`] for an unknown name, or
    /// [`Error::Download`] when auto-download fails.
    #[tracing::instrument(level = "debug", skip_all, fields(language = name))]
    pub fn language(&self, name: &str) -> Result<Language, Error> {
        crate::acquisition::acquire_language(self, name, None, false)
    }

    /// Get a tree-sitter [`Language`] bounded by a wall-clock deadline.
    ///
    /// Behaves like [`Pack::language`], but the complete acquisition — in-process
    /// and cross-process cache-lock waits, DNS, redirects, the manifest request
    /// and the platform-bundle download — draws from `deadline_secs`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] when `deadline_secs` is not positive and finite,
    /// [`Error::AcquisitionTimeout`] when the budget expires, or any error
    /// [`Pack::language`] can return.
    #[tracing::instrument(level = "debug", skip_all, fields(language = name, deadline_secs = deadline_secs))]
    pub fn language_with_deadline(&self, name: &str, deadline_secs: f64) -> Result<Language, Error> {
        crate::acquisition::acquire_language(self, name, Some(deadline_secs), false)
    }

    /// Get a tree-sitter [`Language`] without any network access.
    ///
    /// Returns a statically compiled grammar, an already-loaded dynamic grammar, or
    /// one whose shared library is present in this pack's cache. Anything else is
    /// [`Error::CacheMiss`]; the manifest is never fetched.
    ///
    /// # Errors
    ///
    /// Returns [`Error::CacheMiss`] when the grammar is known but not cached, or
    /// [`Error::LanguageNotFound`] for an unknown name.
    #[tracing::instrument(level = "debug", skip_all, fields(language = name))]
    pub fn language_cache_only(&self, name: &str) -> Result<Language, Error> {
        crate::acquisition::acquire_language(self, name, None, true)
    }

    /// Get a [`Parser`] pre-configured for the given language.
    ///
    /// # Errors
    ///
    /// Returns any error [`Pack::language`] can return, or [`Error::ParserSetup`]
    /// when the language cannot be applied to a parser.
    pub fn parser(&self, name: &str) -> Result<Parser, Error> {
        let language = self.language(name)?;
        let mut parser = Parser::new();
        parser.set_language_object(&language)?;
        Ok(parser)
    }

    /// Process source code and extract file intelligence using this pack.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidRange`] for a zero-valued limit or source larger
    /// than [`ProcessConfig::max_source_bytes`], [`Error::ParseTimeout`] when the
    /// parse exceeds [`ProcessConfig::parse_timeout_ms`], [`Error::LanguageNotFound`]
    /// for an unknown language, or [`Error::ParseFailed`] when parsing yields no tree.
    #[tracing::instrument(
        level = "debug",
        skip_all,
        fields(language = %config.language, source_bytes = source.len())
    )]
    pub fn process(&self, source: &str, config: &ProcessConfig) -> Result<ProcessResult, Error> {
        self.process_inner(source, config)
    }

    /// The body shared by [`Pack::process`] and the free `process` compatibility entry
    /// point, which remains the WASM entry point because alef cannot bridge a
    /// DTO-taking method to wasm-bindgen.
    pub(crate) fn process_inner(&self, source: &str, config: &ProcessConfig) -> Result<ProcessResult, Error> {
        config.validate()?;
        config.check_source_size(source.len())?;

        // ~keep Trigger auto-download here; `LanguageRegistry::process` never fetches.
        #[cfg(feature = "download")]
        self.language(&config.language)?;

        self.registry.process(source, config)
    }

    /// List all available language names (sorted, deduplicated, includes aliases).
    pub fn available_languages(&self) -> Vec<String> {
        // ~keep Register the download cache first, or installed-but-unregistered parsers read as absent.
        #[cfg(feature = "download")]
        let _ = self.ensure_cache_registered();
        self.registry.available_languages()
    }

    /// Return languages already downloaded and cached locally for this pack.
    ///
    /// Performs no network requests. Without the `download` feature there is no
    /// managed cache, so the result is empty.
    pub fn downloaded_languages(&self) -> Vec<String> {
        #[cfg(feature = "download")]
        {
            match effective_cache_dir(&self.config) {
                Ok(dir) => DownloadManager::with_cache_dir(env!("CARGO_PKG_VERSION"), dir).installed_languages(),
                Err(_) => Vec::new(),
            }
        }
        #[cfg(not(feature = "download"))]
        {
            Vec::new()
        }
    }

    /// Check whether this language can be parsed right now, without downloading.
    pub fn has_parser(&self, name: &str) -> bool {
        #[cfg(feature = "download")]
        let _ = self.ensure_cache_registered();
        self.registry.has_parser(name)
    }

    /// Check whether a language is known by name or alias.
    pub fn has_language(&self, name: &str) -> bool {
        #[cfg(feature = "download")]
        let _ = self.ensure_cache_registered();
        self.registry.has_language(name)
    }

    /// Return the number of available languages, including aliases.
    pub fn language_count(&self) -> usize {
        #[cfg(feature = "download")]
        let _ = self.ensure_cache_registered();
        self.registry.language_count()
    }

    /// Return the effective cache directory for this pack.
    ///
    /// # Errors
    ///
    /// Returns an error when no cache directory can be resolved; without the
    /// `download` feature there is no managed cache directory to report.
    pub fn cache_dir(&self) -> Result<String, Error> {
        #[cfg(feature = "download")]
        {
            effective_cache_dir(&self.config).map(|path| path.to_string_lossy().into_owned())
        }
        #[cfg(not(feature = "download"))]
        {
            Err(Error::Config(
                "cache directory resolution requires the `download` feature".to_string(),
            ))
        }
    }

    /// Download specific languages to this pack's cache.
    ///
    /// Returns the number of distinct languages requested after alias resolution.
    /// Already compiled or cached languages are included in that count.
    ///
    /// # Errors
    ///
    /// Returns an error if a language is not in the manifest or a download fails.
    #[cfg(feature = "download")]
    #[tracing::instrument(level = "info", skip_all, fields(requested = names.len()))]
    pub fn download(&self, names: Vec<String>) -> Result<usize, Error> {
        let _guard = self.lock_download(None)?;
        self.ensure_cache_registered()?;
        let cache_dir = effective_cache_dir(&self.config)?;
        let manager = DownloadManager::with_cache_dir(env!("CARGO_PKG_VERSION"), cache_dir);
        let resolved: Vec<&str> = names.iter().map(|name| resolve_alias(name)).collect();
        let needs_download = languages_needing_download(&self.registry, resolved.iter().copied());
        manager.ensure_languages(&needs_download)?;
        let unique: std::collections::BTreeSet<&str> = resolved.iter().copied().collect();
        tracing::info!(count = unique.len(), "ensured languages");
        Ok(unique.len())
    }

    /// Download specific languages; unavailable without the `download` feature.
    ///
    /// # Errors
    ///
    /// Always returns a [`Error::Download`] describing the missing feature.
    #[cfg(not(feature = "download"))]
    pub fn download(&self, _names: Vec<String>) -> Result<usize, Error> {
        Err(Error::download("the `download` feature is not enabled in this build"))
    }

    /// Prefetch grammars: download anything not already loadable, then load every
    /// requested language into this pack so a later hot loop only parses.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Download`] when a required grammar cannot be fetched, or
    /// [`Error::LanguageNotFound`] for an unknown name.
    #[cfg(feature = "download")]
    #[tracing::instrument(level = "info", skip_all, fields(requested = languages.len()))]
    pub fn prefetch(&self, languages: Vec<String>) -> Result<(), Error> {
        let _guard = self.lock_download(None)?;
        self.ensure_cache_registered()?;
        let resolved: Vec<&str> = languages.iter().map(|name| resolve_alias(name)).collect();
        let needs_download: Vec<&str> = resolved
            .iter()
            .copied()
            .filter(|name| self.registry.get_language(name).is_err())
            .collect();
        if !needs_download.is_empty() {
            let cache_dir = effective_cache_dir(&self.config)?;
            let manager = DownloadManager::with_cache_dir(env!("CARGO_PKG_VERSION"), cache_dir);
            manager.ensure_languages(&needs_download)?;
        }
        for name in &resolved {
            self.registry.get_language(name)?;
        }
        tracing::info!(loaded = resolved.len(), "prefetched languages");
        Ok(())
    }

    /// Prefetch grammars without network access.
    ///
    /// # Errors
    ///
    /// Returns [`Error::LanguageNotFound`] if a requested language is unavailable.
    #[cfg(not(feature = "download"))]
    pub fn prefetch(&self, languages: Vec<String>) -> Result<(), Error> {
        for raw in &languages {
            self.registry.get_language(resolve_alias(raw))?;
        }
        Ok(())
    }

    /// Download all available languages from the remote manifest.
    ///
    /// Returns the total number of languages now available.
    ///
    /// # Errors
    ///
    /// Returns an error if the manifest or bundle cannot be fetched.
    #[cfg(feature = "download")]
    #[tracing::instrument(level = "info", skip_all)]
    pub fn download_all(&self) -> Result<usize, Error> {
        let _guard = self.lock_download(None)?;
        self.ensure_cache_registered()?;
        let cache_dir = effective_cache_dir(&self.config)?;
        let manager = DownloadManager::with_cache_dir(env!("CARGO_PKG_VERSION"), cache_dir);
        manager.download_all_best_effort()?;
        let count = self.registry.language_count();
        tracing::info!(count, "downloaded all available languages");
        Ok(count)
    }

    /// Download all available languages; unavailable without the `download` feature.
    ///
    /// # Errors
    ///
    /// Always returns a [`Error::Download`] describing the missing feature.
    #[cfg(not(feature = "download"))]
    pub fn download_all(&self) -> Result<usize, Error> {
        Err(Error::download("the `download` feature is not enabled in this build"))
    }

    /// Download every language in a named manifest group.
    ///
    /// Returns the total number of languages now available.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Download`] if the manifest cannot be fetched or the group
    /// is unknown, or if a constituent language fails to download.
    #[cfg(feature = "download")]
    #[tracing::instrument(level = "info", skip_all, fields(group = name))]
    pub fn download_group(&self, name: &str) -> Result<usize, Error> {
        let _guard = self.lock_download(None)?;
        self.ensure_cache_registered()?;
        let cache_dir = effective_cache_dir(&self.config)?;
        let manager = DownloadManager::with_cache_dir(env!("CARGO_PKG_VERSION"), cache_dir);
        manager.ensure_group(name)?;
        let count = self.registry.language_count();
        tracing::info!(group = name, count, "downloaded language group");
        Ok(count)
    }

    /// Download a named manifest group; unavailable without the `download` feature.
    ///
    /// # Errors
    ///
    /// Always returns a [`Error::Download`] describing the missing feature.
    #[cfg(not(feature = "download"))]
    pub fn download_group(&self, _name: &str) -> Result<usize, Error> {
        Err(Error::download("the `download` feature is not enabled in this build"))
    }

    /// Return all language names available in the remote manifest.
    ///
    /// # Errors
    ///
    /// Returns an error if the manifest cannot be fetched.
    #[cfg(feature = "download")]
    pub fn manifest_languages(&self) -> Result<Vec<String>, Error> {
        let cache_dir = effective_cache_dir(&self.config)?;
        let manager = DownloadManager::with_cache_dir(env!("CARGO_PKG_VERSION"), cache_dir);
        let manifest = manager.fetch_manifest()?;
        let mut languages: Vec<String> = manifest.languages.keys().cloned().collect();
        languages.sort_unstable();
        Ok(languages)
    }

    /// Return every manifest language; unavailable without the `download` feature.
    ///
    /// # Errors
    ///
    /// Always returns a [`Error::Download`] describing the missing feature.
    #[cfg(not(feature = "download"))]
    pub fn manifest_languages(&self) -> Result<Vec<String>, Error> {
        Err(Error::download("the `download` feature is not enabled in this build"))
    }

    /// Return the names of every language group the remote manifest defines, sorted.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Download`] if the manifest cannot be fetched.
    #[cfg(feature = "download")]
    pub fn manifest_groups(&self) -> Result<Vec<String>, Error> {
        let cache_dir = effective_cache_dir(&self.config)?;
        let manager = DownloadManager::with_cache_dir(env!("CARGO_PKG_VERSION"), cache_dir);
        let manifest = manager.fetch_manifest()?;
        let mut groups: Vec<String> = manifest.groups.keys().cloned().collect();
        groups.sort_unstable();
        Ok(groups)
    }

    /// Return the manifest groups; unavailable without the `download` feature.
    ///
    /// # Errors
    ///
    /// Always returns a [`Error::Download`] describing the missing feature.
    #[cfg(not(feature = "download"))]
    pub fn manifest_groups(&self) -> Result<Vec<String>, Error> {
        Err(Error::download("the `download` feature is not enabled in this build"))
    }

    /// Delete every cached parser shared library belonging to this pack's cache.
    ///
    /// # Errors
    ///
    /// Returns an error if the cache directory cannot be removed.
    #[cfg(feature = "download")]
    #[tracing::instrument(level = "info", skip_all)]
    pub fn clean_cache(&self) -> Result<(), Error> {
        let _guard = self.lock_download(None)?;
        let cache_dir = effective_cache_dir(&self.config)?;
        let manager = DownloadManager::with_cache_dir(env!("CARGO_PKG_VERSION"), cache_dir);
        manager.clean_cache()?;
        tracing::info!("cleared parser cache");
        Ok(())
    }

    /// Delete this pack's cached parsers; a no-op without the `download` feature.
    ///
    /// # Errors
    ///
    /// Never fails without the `download` feature.
    #[cfg(not(feature = "download"))]
    pub fn clean_cache(&self) -> Result<(), Error> {
        Ok(())
    }

    /// Return the embedded grammar identity for a language.
    ///
    /// # Errors
    ///
    /// Returns [`Error::LanguageNotFound`] for an unknown name.
    pub fn language_source(&self, name: &str) -> Result<GrammarSource, Error> {
        GrammarSource::lookup(name)
    }

    /// Return the embedded grammar identity for every known language, sorted by name.
    pub fn language_sources(&self) -> Vec<GrammarSource> {
        GrammarSource::all()
    }

    /// The resolved cache directory, for acquisition and download internals.
    #[cfg(feature = "download")]
    pub(crate) fn cache_dir_path(&self) -> Result<PathBuf, Error> {
        effective_cache_dir(&self.config)
    }

    /// The registry owned by this pack.
    pub(crate) fn registry(&self) -> &LanguageRegistry {
        &self.registry
    }

    /// Register this pack's cache directory as a verified dynamic-library search path.
    #[cfg(feature = "download")]
    pub(crate) fn ensure_cache_registered(&self) -> Result<(), Error> {
        let cache_dir = effective_cache_dir(&self.config)?;
        let mut registered = self
            .registered_cache_dir
            .lock()
            .map_err(|error| Error::LockPoisoned(error.to_string()))?;
        if registered.as_deref() == Some(cache_dir.as_path()) {
            return Ok(());
        }
        crate::download::verify_cache_dir_if_present(&cache_dir)?;
        // ~keep Decide the anchor where the cache directory is known: the default root
        // ~keep trusts the sidecars this crate writes there, any other directory is
        // ~keep anchored on the ledger kept under that root.
        let anchor = DownloadManager::with_cache_dir(env!("CARGO_PKG_VERSION"), cache_dir.clone()).library_anchor()?;
        self.registry.try_add_verified_libs_dir(cache_dir.clone(), anchor)?;
        *registered = Some(cache_dir);
        Ok(())
    }

    /// Take the download lock, honouring a deadline when one is supplied.
    #[cfg(feature = "download")]
    pub(crate) fn lock_download(
        &self,
        deadline: Option<crate::acquisition::AcquisitionDeadline>,
    ) -> Result<std::sync::MutexGuard<'_, ()>, Error> {
        use std::sync::TryLockError;

        let Some(deadline) = deadline else {
            return Ok(self
                .download_lock
                .lock()
                .unwrap_or_else(|poisoned| crate::recover_poisoned_lock("download_cache", poisoned)));
        };

        loop {
            match self.download_lock.try_lock() {
                Ok(guard) => return Ok(guard),
                Err(TryLockError::Poisoned(poisoned)) => {
                    return Ok(crate::recover_poisoned_lock("download_cache", poisoned));
                }
                Err(TryLockError::WouldBlock) => {
                    if deadline.is_expired() {
                        return Err(deadline.timeout());
                    }
                    std::thread::sleep(deadline.poll_interval());
                }
            }
        }
    }
}

impl Default for Pack {
    fn default() -> Self {
        Self::new()
    }
}

/// The directories a default [`Pack`] reads grammars from. Both follow environment
/// variables, so a change to either has to produce a new pack.
#[derive(PartialEq, Eq)]
struct DefaultDirs {
    #[cfg(feature = "download")]
    cache: Option<PathBuf>,
    #[cfg(feature = "dynamic-loading")]
    libs: PathBuf,
}

impl DefaultDirs {
    fn current() -> Self {
        Self {
            #[cfg(feature = "download")]
            cache: effective_cache_dir(&PackConfig::default()).ok(),
            #[cfg(feature = "dynamic-loading")]
            libs: crate::registry::resolve_libs_dir(),
        }
    }
}

/// The default-configured pack behind the free functions.
///
/// A [`Pack`] keeps the grammars it has loaded, so building one per call would
/// verify and load the grammar again every time. The pack is shared by every
/// thread and replaced when the default directories change.
pub(crate) fn shared_default() -> Arc<Pack> {
    static SHARED: RwLock<Option<(DefaultDirs, Arc<Pack>)>> = RwLock::new(None);

    let dirs = DefaultDirs::current();
    // ~keep Poisoning is ignored: the slot is only ever replaced whole.
    if let Some((current, pack)) = SHARED.read().unwrap_or_else(PoisonError::into_inner).as_ref()
        && *current == dirs
    {
        return Arc::clone(pack);
    }
    let mut slot = SHARED.write().unwrap_or_else(PoisonError::into_inner);
    match slot.as_ref() {
        Some((current, pack)) if *current == dirs => Arc::clone(pack),
        _ => {
            let pack = Arc::new(Pack::new());
            *slot = Some((dirs, Arc::clone(&pack)));
            pack
        }
    }
}

/// Select the names that are not yet loadable from disk and must be fetched.
#[cfg(feature = "download")]
pub(crate) fn languages_needing_download<'a, I>(registry: &LanguageRegistry, names: I) -> Vec<&'a str>
where
    I: IntoIterator<Item = &'a str>,
{
    names
        .into_iter()
        .filter(|name| registry.get_language(name).is_err())
        .collect()
}

/// Resolve the cache directory a config points at.
#[cfg(feature = "download")]
fn effective_cache_dir(config: &PackConfig) -> Result<PathBuf, Error> {
    match config.cache_dir.as_ref() {
        Some(base) => Ok(DownloadManager::cache_dir_from_base(base, env!("CARGO_PKG_VERSION"))),
        None => DownloadManager::default_cache_dir(env!("CARGO_PKG_VERSION")),
    }
}

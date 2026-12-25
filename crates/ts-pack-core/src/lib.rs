//! # tree-sitter-language-pack
//!
//! Pre-compiled tree-sitter grammars for 424 programming languages with
//! a unified API for parsing, analysis, and intelligent code chunking.
//!
//! ## Quick Start
//!
//! ```no_run
//! use tree_sitter_language_pack::{Pack, ProcessConfig};
//!
//! let pack = Pack::new();
//! assert!(pack.has_language("python"));
//!
//! let config = ProcessConfig::new("python").all();
//! let result = pack.process("def hello(): pass", &config).unwrap();
//! println!("Language: {}", result.language);
//! println!("Functions: {}", result.structure.len());
//! ```
//!
//! ## Parser API
//!
//! ```no_run
//! use tree_sitter_language_pack::Pack;
//!
//! let pack = Pack::new();
//! let mut parser = pack.parser("python")?;
//! let tree = parser.parse("def foo(): pass").expect("parse failed");
//! assert_eq!(tree.root_node().kind(), "module");
//! # Ok::<(), tree_sitter_language_pack::Error>(())
//! ```
//!
//! ## Modules
//!
//! - [`pack`] - The explicit [`Pack`] handle: configuration, registry, cache and downloads
//! - [`parsing`] - Ownership-safe tree-sitter parser, tree, node, and cursor wrappers
//! - [`process_config`] - Configuration for the [`Pack::process`] pipeline
//! - [`pack_config`] - Configuration for the language pack (cache dir, languages to download)
//! - [`error`] - Error types
//!
//! Source-code intelligence and the syntax-aware text splitter are exposed via re-exports
//! from the crate root (for example [`Pack::process`] and [`StructureItem`]); their backing
//! modules are internal implementation details.

/// Options controlling one language acquisition (deadline and cache-only mode).
pub mod acquisition;
/// Error types for tree-sitter language pack operations.
pub mod error;
pub(crate) mod extensions;
pub mod grammar_source;
pub(crate) mod intel;
#[cfg(feature = "serde")]
#[doc(hidden)]
pub mod json_utils;
/// The explicit [`Pack`] handle that owns configuration, registry and cache state.
pub mod pack;
/// Configuration for the language pack (cache directory, languages to pre-download).
pub mod pack_config;
pub(crate) mod parse;
/// Ownership-safe tree-sitter parser, tree, node, and cursor wrappers for FFI.
pub mod parsing;
/// Configuration for the [`Pack::process`] pipeline (which analysis features to enable).
pub mod process_config;
pub(crate) mod queries;
/// Process-wide cache of compiled tree-sitter queries (`Arc<Query>`), keyed by language + kind.
pub mod query_cache;
/// Thread-safe language registry mapping names to compiled tree-sitter parsers (internal).
pub(crate) mod registry;
pub(crate) mod text_splitter;

#[cfg(feature = "config")]
pub(crate) mod definitions;
/// Download manager for fetching pre-built parser shared libraries from GitHub releases.
#[cfg(feature = "download")]
pub mod download;

pub use error::Error;
#[cfg(feature = "serde")]
pub use extensions::extension_ambiguity_json;
pub use extensions::{
    detect_language_from_content, detect_language_from_extension, detect_language_from_path, extension_ambiguity,
};
pub use grammar_source::GrammarSource;
pub use intel::types::{
    ChunkContext, CodeChunk, CommentInfo, CommentKind, DataAttribute, DataNode, DataNodeKind, Diagnostic,
    DiagnosticSeverity, DocSection, DocstringFormat, DocstringInfo, ExportInfo, ExportKind, FileMetrics, ImportInfo,
    ProcessResult, Span, StructureItem, StructureKind, SymbolInfo, SymbolKind,
};
pub use pack::Pack;
pub use pack_config::{PackConfig, TlsRootsMode};
pub use parsing::{ByteRange, InputEdit, Node, Parser, Point, Tree, TreeCursor};
pub use process_config::{Feature, ProcessConfig};
pub use queries::{
    get_folds_query, get_highlights_query, get_indents_query, get_injections_query, get_locals_query, get_tags_query,
};
pub use query_cache::{QueryKind, get_query};
pub(crate) use registry::LanguageRegistry;
pub use tree_sitter::Language;

#[cfg(feature = "download")]
pub use download::{BundleTrust, DownloadManager};

/// Recover a poisoned `Mutex<()>` guard, logging a WARN instead of propagating.
///
/// Restricted to locks proven to guard no data — the per-pack download lock and
/// the per-language locks in `parse::STATEFUL_SCANNER_LOCKS` (one `Mutex<()>` per
/// grammar whose external scanner keeps mutable process-global state, e.g.
/// `properties`; see `parse::lock_for_stateful_scanner`) all serialize side
/// effects only, so a panic while one is held can never leave protected state
/// half-written. Poisoning there buys nothing but an unrecoverable failure: every
/// later call through the same lock — including `clean_cache`, the natural recovery
/// path — would return `LockPoisoned` forever, requiring a process restart. The
/// `Mutex<()>` parameter type is deliberate: it is a compile error to reuse this on
/// a lock that guards real data. ~keep
pub(crate) fn recover_poisoned_lock<'a>(
    lock_name: &str,
    poisoned: std::sync::PoisonError<std::sync::MutexGuard<'a, ()>>,
) -> std::sync::MutexGuard<'a, ()> {
    tracing::warn!(
        lock = lock_name,
        "recovered a poisoned lock after a panicking critical section"
    );
    poisoned.into_inner()
}

/// Get a tree-sitter [`Language`] by name using a shared default [`Pack`].
///
/// A compatibility entry point required by the generated Python `Parser` capsule
/// constructor. Prefer [`Pack::language`] when you own a configured pack; the
/// WebAssembly target exposes only this free function.
///
/// A loaded grammar is kept for later calls. The shared pack is replaced when the
/// cache or parser directory named by the environment changes.
///
/// # Errors
///
/// Returns any error [`Pack::language`] can return.
#[tracing::instrument(level = "debug", skip_all, fields(language = name))]
pub fn get_language(name: &str) -> Result<Language, Error> {
    pack::shared_default().language(name)
}

/// Process source code with a shared default [`Pack`].
///
/// A compatibility entry point for the generated e2e harness and for callers that
/// do not need an explicit pack. A grammar is loaded once and kept for later
/// calls, as with [`get_language`]; prefer [`Pack::process`] when you own a
/// configured pack. Every other operation now requires a [`Pack`]. The WebAssembly
/// target exposes only this free function.
///
/// # Errors
///
/// Returns any error [`Pack::process`] can return.
#[tracing::instrument(
    level = "debug",
    skip_all,
    fields(language = %config.language, source_bytes = source.len())
)]
pub fn process(source: &str, config: &ProcessConfig) -> Result<ProcessResult, Error> {
    pack::shared_default().process_inner(source, config)
}

/// Build a [`Pack`] from an explicit [`PackConfig`].
///
/// Bindings expose this as a free factory because alef cannot generate a delegatable
/// constructor that takes a DTO parameter and returns the pack handle. Rust callers
/// may use [`Pack::with_config`] directly.
///
/// # Errors
///
/// Returns an error when the configured cache directory cannot be resolved or an
/// existing directory is not safely owned by this user.
pub fn pack_with_config(config: PackConfig) -> Result<Pack, Error> {
    Pack::with_config(config)
}

/// Detect language name from a file path or extension.
///
/// This compatibility alias matches the pre-Alef Python binding API.
pub fn detect_language(path: &str) -> Option<&'static str> {
    detect_language_from_path(path).or_else(|| detect_language_from_extension(path.trim_start_matches('.')))
}

/// Return the embedded grammar identity for a language.
///
/// The value is generated from `sources/grammars.lock.json` at build time, so it
/// is identical for a downloaded grammar and one served from cache, and costs
/// nothing at lookup. Use it as the grammar component of a cache key for syntax
/// trees, chunks or embeddings.
///
/// # Errors
///
/// Returns [`Error::LanguageNotFound`] for an unknown name.
///
/// # Example
///
/// ```
/// use tree_sitter_language_pack::language_source;
///
/// let source = language_source("rust")?;
/// assert_eq!(source.language, "rust");
/// assert!(source.source_hash.starts_with("blake3:"));
/// # Ok::<(), tree_sitter_language_pack::Error>(())
/// ```
pub fn language_source(name: &str) -> Result<GrammarSource, Error> {
    GrammarSource::lookup(name)
}

/// Return the embedded grammar identity for every known language, sorted by name.
///
/// # Example
///
/// ```
/// use tree_sitter_language_pack::language_sources;
///
/// let sources = language_sources();
/// assert!(sources.windows(2).all(|pair| pair[0].language <= pair[1].language));
/// ```
pub fn language_sources() -> Vec<GrammarSource> {
    GrammarSource::all()
}

/// Return all language names available in the remote manifest (424).
///
/// Delegates to a default [`Pack`]; use [`Pack::manifest_languages`] to respect a
/// custom cache directory.
///
/// # Errors
///
/// Returns an error if the manifest cannot be fetched.
#[cfg(feature = "download")]
pub fn manifest_languages() -> Result<Vec<String>, Error> {
    Pack::new().manifest_languages()
}

/// Return every manifest language; unavailable without the `download` feature.
///
/// # Errors
///
/// Always returns a [`Error::Download`] describing the missing feature.
#[cfg(not(feature = "download"))]
pub fn manifest_languages() -> Result<Vec<String>, Error> {
    Pack::new().manifest_languages()
}

/// Return the names of every language group the remote manifest defines, sorted.
///
/// Delegates to a default [`Pack`]; use [`Pack::manifest_groups`] to respect a
/// custom cache directory.
///
/// # Errors
///
/// Returns [`Error::Download`] if the manifest cannot be fetched.
#[cfg(feature = "download")]
pub fn manifest_groups() -> Result<Vec<String>, Error> {
    Pack::new().manifest_groups()
}

/// Return the manifest groups; unavailable without the `download` feature.
///
/// # Errors
///
/// Always returns a [`Error::Download`] describing the missing feature.
#[cfg(not(feature = "download"))]
pub fn manifest_groups() -> Result<Vec<String>, Error> {
    Pack::new().manifest_groups()
}

/// Platform-specific filename of a language's parser shared library.
///
/// Kept as a pure helper for the CLI and bindings; Rust-only.
#[cfg(any(feature = "dynamic-loading", feature = "download"))]
#[cfg_attr(alef, alef(skip))]
pub fn library_file_name(language: &str) -> String {
    registry::library_file_name(language)
}

#[cfg(test)]
mod tests;

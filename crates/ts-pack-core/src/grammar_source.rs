//! The embedded identity of the grammar behind a language.
//!
//! The values are generated from `sources/grammars.lock.json` at build time, so a
//! lookup never hashes anything and a downloaded grammar and a cached one report
//! the same identity by construction.

/// A language's grammar identity, safe to use as a cache key component.
///
/// `source_hash` changes when the compiled grammar source, its patch set, or the
/// generator's `parser.c` output changes. `queries_hash` changes independently
/// when the bundled queries change. Neither changes with the pack version or the
/// tree-sitter runtime version.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GrammarSource {
    /// Canonical language name this identity belongs to.
    pub language: String,
    /// Stable id of the grammar build unit, shared by languages compiled from the
    /// same source and patch set.
    pub grammar_id: String,
    /// `blake3:<64 hex>` over the compiled source after patches.
    ///
    /// Changes when the compiled bytes change: a source edit, a patch that changes
    /// them, or a generator update. A patch-file edit that leaves the compiled
    /// bytes unchanged changes [`Self::grammar_id`] but not this value.
    pub source_hash: String,
    /// `blake3:<64 hex>` over the effective query set.
    ///
    /// Changes when a bundled or overlay query changes, independently of the
    /// parser source.
    pub queries_hash: String,
    /// Upstream repository, absent for a local grammar.
    pub repo: Option<String>,
    /// Upstream commit, absent for a local grammar.
    pub rev: Option<String>,
    /// Subdirectory inside the upstream repository, when the grammar lives in one.
    pub directory: Option<String>,
    /// SPDX license identifier.
    pub license: Option<String>,
    /// Parser ABI version the vendored source declares.
    pub abi_version: Option<u32>,
}

/// Build-time metadata emitted into `registry_generated.rs`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LanguageMeta {
    pub(crate) language: &'static str,
    pub(crate) grammar_id: &'static str,
    pub(crate) source_hash: &'static str,
    pub(crate) queries_hash: &'static str,
    pub(crate) repo: Option<&'static str>,
    pub(crate) rev: Option<&'static str>,
    pub(crate) directory: Option<&'static str>,
    pub(crate) license: Option<&'static str>,
    pub(crate) abi: u32,
}

impl GrammarSource {
    /// Look up the embedded identity for a language name (aliases resolve).
    pub(crate) fn lookup(name: &str) -> Result<Self, crate::error::Error> {
        let name = crate::registry::resolve_alias(name);
        match crate::registry::LANGUAGE_META.binary_search_by(|meta| meta.language.cmp(name)) {
            Ok(index) => Ok(Self::from_meta(&crate::registry::LANGUAGE_META[index])),
            Err(_) => Err(crate::error::Error::LanguageNotFound(name.to_string())),
        }
    }

    /// Every embedded identity, sorted by language name.
    pub(crate) fn all() -> Vec<Self> {
        crate::registry::LANGUAGE_META.iter().map(Self::from_meta).collect()
    }

    pub(crate) fn from_meta(meta: &LanguageMeta) -> Self {
        Self {
            language: meta.language.to_string(),
            grammar_id: meta.grammar_id.to_string(),
            source_hash: meta.source_hash.to_string(),
            queries_hash: meta.queries_hash.to_string(),
            repo: meta.repo.map(ToOwned::to_owned),
            rev: meta.rev.map(ToOwned::to_owned),
            directory: meta.directory.map(ToOwned::to_owned),
            license: meta.license.map(ToOwned::to_owned),
            abi_version: Some(meta.abi),
        }
    }
}

use std::borrow::Cow;

/// One mebibyte, used to express the recommended source-size ceiling. ~keep
const BYTES_PER_MIB: usize = 1024 * 1024;

/// Suggested ceiling for [`ProcessConfig::max_source_bytes`] when parsing untrusted
/// input: 16 MiB.
///
/// This is a *suggestion*, not the default — see [`ProcessConfig::max_source_bytes`],
/// which is `None` (unbounded) so that existing callers are unaffected. ~keep
pub const RECOMMENDED_MAX_SOURCE_BYTES: usize = 16 * BYTES_PER_MIB;

/// Suggested value for [`ProcessConfig::parse_timeout_ms`] when parsing untrusted
/// input: 5000 ms.
///
/// This is a *suggestion*, not the default — see [`ProcessConfig::parse_timeout_ms`],
/// which is `None` (no timeout) so that existing callers are unaffected. ~keep
pub const RECOMMENDED_PARSE_TIMEOUT_MS: u64 = 5_000;

/// One analysis feature the [`crate::Pack::process`] pipeline can extract.
///
/// A [`ProcessConfig`] carries the enabled set in [`ProcessConfig::features`].
/// The default set is [`Feature::DEFAULT`]: [`Feature::Structure`],
/// [`Feature::Imports`], and [`Feature::Exports`].
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Feature {
    /// Structural items: functions, classes, structs, and so on.
    Structure,
    /// Import statements.
    Imports,
    /// Export statements.
    Exports,
    /// Comments.
    Comments,
    /// Docstrings and doc comments.
    Docstrings,
    /// Symbol definitions.
    Symbols,
    /// Parse diagnostics.
    Diagnostics,
    /// Hierarchical key/value data extraction for data-format files.
    DataExtraction,
}

impl Feature {
    /// The feature set used when [`ProcessConfig::features`] is `None`.
    pub const DEFAULT: [Feature; 3] = [Feature::Structure, Feature::Imports, Feature::Exports];

    /// Every feature, in pipeline order.
    pub const ALL: [Feature; 8] = [
        Feature::Structure,
        Feature::Imports,
        Feature::Exports,
        Feature::Comments,
        Feature::Docstrings,
        Feature::Symbols,
        Feature::Diagnostics,
        Feature::DataExtraction,
    ];
}

/// Configuration for [`crate::Pack::process`].
///
/// # Examples
///
/// ```
/// use tree_sitter_language_pack::ProcessConfig;
///
/// // Defaults: structure + imports + exports enabled
/// let config = ProcessConfig::new("python");
///
/// // With chunking
/// let config = ProcessConfig::new("python").with_chunking(1000);
///
/// // Everything enabled
/// let config = ProcessConfig::new("python").all();
/// ```
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
// ~keep Container-level default, not a field-level `default = "default_features"`: a field-level
// ~keep default carrying the list of enum variants is rendered into the C# and WASM constructors
// ~keep as bare/string literals, which does not compile. `#[serde(default)]` here still fills a
// ~keep missing `features` from `ProcessConfig::default()`, so JSON callers keep the defaults.
#[cfg_attr(feature = "serde", serde(default))]
// ~keep `#[non_exhaustive]` belongs here but cannot land yet: it also forbids functional-record
// ~keep update (`Self { .., ..Default::default() }`), which the Alef-generated bindings in
// ~keep ts-pack-core-{py,php,wasm} and packages/{ruby,dart} emit. The generator template must
// ~keep switch to `let mut x = Type::default();` first — see the ts-pack-core-node bindings,
// ~keep which are already written in that style.
pub struct ProcessConfig {
    /// Language name (required).
    pub language: Cow<'static, str>,
    /// Analysis features to extract.
    ///
    /// `None` (the default) uses [`Feature::DEFAULT`]: structure, imports, and exports.
    /// `Some(vec![])` disables every feature, which is what [`ProcessConfig::minimal`]
    /// produces. `Some(vec![...])` enables exactly the listed features.
    // ~keep `None` rather than a concrete default list: a field-level `serde(default =
    // ~keep "default_features")` carrying enum variants is emitted into the C# and WASM
    // ~keep constructors as string or bare literals, which does not compile.
    #[cfg_attr(feature = "serde", serde(default))]
    pub features: Option<Vec<Feature>>,
    /// Maximum chunk size in bytes. `None` disables chunking.
    ///
    /// `Some(0)` is rejected by [`ProcessConfig::validate`] with
    /// [`Error::InvalidRange`](crate::Error::InvalidRange). A zero-sized chunk
    /// limit previously produced an empty chunk list and silently discarded the
    /// whole source; use `None` to mean "do not chunk". ~keep
    #[cfg_attr(feature = "serde", serde(default))]
    pub chunk_max_size: Option<usize>,
    /// Reject source longer than this many bytes instead of parsing it.
    /// Default: `None` (unbounded).
    ///
    /// Tree-sitter allocates and walks proportionally to input size, so an
    /// unbounded parse of attacker-supplied input is a denial-of-service vector.
    /// The default stays unbounded for backward compatibility; services handling
    /// untrusted input should opt in, e.g. with
    /// [`RECOMMENDED_MAX_SOURCE_BYTES`]. ~keep
    ///
    /// Exceeding the limit fails the call with
    /// [`Error::InvalidRange`](crate::Error::InvalidRange) — the source is never
    /// silently truncated.
    #[cfg_attr(feature = "serde", serde(default))]
    pub max_source_bytes: Option<usize>,
    /// Wall-clock budget for the parse step, in milliseconds.
    /// Default: `None` (no timeout).
    ///
    /// Enforced through tree-sitter's parse progress callback, which the parser
    /// invokes periodically; cancellation is therefore granular to that callback
    /// interval rather than exact. A parse that exceeds the budget fails with
    /// [`Error::ParseTimeout`](crate::Error::ParseTimeout). ~keep
    #[cfg_attr(feature = "serde", serde(default))]
    pub parse_timeout_ms: Option<u64>,
}

impl Default for ProcessConfig {
    fn default() -> Self {
        Self {
            language: Cow::Borrowed(""),
            // `None` means `Feature::DEFAULT`, so a binding that omits the field and a
            // Rust caller that builds `Default` both get the same set without a concrete
            // enum-list default that C# and WASM cannot render. ~keep
            features: None,
            chunk_max_size: None,
            max_source_bytes: None,
            parse_timeout_ms: None,
        }
    }
}

impl ProcessConfig {
    /// Create a new config for the given language with the default feature set.
    pub fn new(language: impl Into<String>) -> Self {
        Self {
            language: Cow::Owned(language.into()),
            ..Default::default()
        }
    }

    /// Enable chunking with the given maximum chunk size in bytes.
    pub fn with_chunking(mut self, max_size: usize) -> Self {
        self.chunk_max_size = Some(max_size);
        self
    }

    /// Enable every analysis feature, including data extraction.
    ///
    /// Chunking is not an analysis feature and stays off; enable it with
    /// [`with_chunking`](Self::with_chunking).
    pub fn all(mut self) -> Self {
        self.features = Some(Feature::ALL.to_vec());
        self
    }

    /// Disable all analysis features (only metrics computed).
    pub fn minimal(mut self) -> Self {
        self.features = Some(Vec::new());
        self
    }

    /// Enable one analysis feature.
    ///
    /// Rust-only: alef cannot emit a delegatable method taking a fieldless enum by
    /// value for every backend (the Swift facade fails to convert it). Bindings set
    /// [`ProcessConfig::features`] directly or use [`ProcessConfig::with_features`].
    #[cfg_attr(alef, alef(skip))]
    pub fn with_feature(mut self, feature: Feature) -> Self {
        let features = self.features.get_or_insert_with(|| Feature::DEFAULT.to_vec());
        if !features.contains(&feature) {
            features.push(feature);
        }
        self
    }

    /// Replace the enabled feature set.
    ///
    /// Rust-only for the same reason as [`ProcessConfig::with_feature`]; bindings
    /// pass `features` to the generated constructor directly.
    #[cfg_attr(alef, alef(skip))]
    pub fn with_features(mut self, features: Vec<Feature>) -> Self {
        self.features = Some(features);
        self
    }

    /// Enable or disable hierarchical data extraction for data-format files.
    pub fn with_data_extraction(self, enabled: bool) -> Self {
        if enabled {
            self.with_feature(Feature::DataExtraction)
        } else {
            let mut features = self.features.unwrap_or_else(|| Feature::DEFAULT.to_vec());
            features.retain(|feature| *feature != Feature::DataExtraction);
            Self {
                features: Some(features),
                ..self
            }
        }
    }

    /// Reject source longer than `max_bytes` instead of parsing it.
    ///
    /// Pass `None` to restore the default unbounded behaviour. See
    /// [`RECOMMENDED_MAX_SOURCE_BYTES`] for a starting value.
    pub fn with_max_source_bytes(mut self, max_bytes: Option<usize>) -> Self {
        self.max_source_bytes = max_bytes;
        self
    }

    /// Cancel the parse if it exceeds `timeout_ms` milliseconds of wall clock.
    ///
    /// Pass `None` to restore the default (no timeout). See
    /// [`RECOMMENDED_PARSE_TIMEOUT_MS`] for a starting value.
    pub fn with_parse_timeout_ms(mut self, timeout_ms: Option<u64>) -> Self {
        self.parse_timeout_ms = timeout_ms;
        self
    }

    /// Whether `feature` is enabled.
    ///
    /// Rust-only for the same reason as [`ProcessConfig::with_feature`]; bindings
    /// inspect the [`ProcessConfig::features`] vector.
    #[cfg_attr(alef, alef(skip))]
    pub fn has(&self, feature: Feature) -> bool {
        match &self.features {
            Some(features) => features.contains(&feature),
            None => Feature::DEFAULT.contains(&feature),
        }
    }

    /// Check that the configured limits are usable before they drive a parse.
    ///
    /// Called by [`crate::Pack::process`]; call it directly to reject a bad
    /// configuration early.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidRange`](crate::Error::InvalidRange) when
    /// `chunk_max_size`, `max_source_bytes`, or `parse_timeout_ms` is `Some(0)`.
    /// Zero is always a configuration mistake: `None` is how each of these is
    /// disabled, so `Some(0)` could only mean "produce nothing". ~keep
    pub fn validate(&self) -> Result<(), crate::Error> {
        if self.chunk_max_size == Some(0) {
            return Err(crate::Error::InvalidRange(
                "chunk_max_size must be greater than 0; use None to disable chunking".to_string(),
            ));
        }
        if self.max_source_bytes == Some(0) {
            return Err(crate::Error::InvalidRange(
                "max_source_bytes must be greater than 0; use None for no source-size limit".to_string(),
            ));
        }
        if self.parse_timeout_ms == Some(0) {
            return Err(crate::Error::InvalidRange(
                "parse_timeout_ms must be greater than 0; use None for no parse timeout".to_string(),
            ));
        }
        Ok(())
    }

    /// Check the source against [`max_source_bytes`](Self::max_source_bytes).
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidRange`](crate::Error::InvalidRange) when a limit
    /// is configured and `source_bytes` exceeds it.
    pub(crate) fn check_source_size(&self, source_bytes: usize) -> Result<(), crate::Error> {
        let Some(limit) = self.max_source_bytes else {
            return Ok(());
        };
        if source_bytes <= limit {
            return Ok(());
        }
        tracing::warn!(
            language = %self.language,
            source_bytes,
            limit,
            "source exceeds the configured max_source_bytes; refusing to parse"
        );
        Err(crate::Error::InvalidRange(format!(
            "source is {source_bytes} bytes, which exceeds the configured max_source_bytes of {limit}"
        )))
    }
}

//! Bundle integrity: manifest and embedded-digest verification, and offline
//! installation from a release directory.
//!
//! Split from `download.rs` only to keep that module navigable; these are methods
//! on the same [`DownloadManager`] and share its cache lock and path helpers.

use std::path::Path;

use super::*;

impl DownloadManager {
    /// Check a bundle archive's digest against the manifest and, when the embedded
    /// table covers this version, against the digest compiled into this crate.
    ///
    /// The manifest is fetched from the same host as the bundle, so on its own it
    /// cannot distinguish "the publisher replaced both" from a normal release. The
    /// embedded table arrives through crates.io and is the independent anchor; a
    /// mismatch between the two is refused before anything is written to the cache.
    pub(super) fn verify_bundle(&self, platform_key: &str, bundle: &PlatformBundle, data: &[u8]) -> Result<(), Error> {
        let actual = sha256_hex(data);
        if actual != bundle.sha256 {
            return Err(Error::ChecksumMismatch {
                path: PathBuf::from(&bundle.url),
                expected: bundle.sha256.clone(),
                actual,
            });
        }

        match self.bundle_trust()? {
            BundleTrust::Embedded { .. } => {
                let embedded = bundle_hashes::lookup(&self.version, platform_key)?.ok_or_else(|| {
                    Error::download(format!(
                        "The parser-bundle hashes embedded in this build cover version {} but have no \
                         entry for platform '{platform_key}'. Downloads for this platform cannot be \
                         verified; this is a packaging defect in tree-sitter-language-pack.",
                        self.version
                    ))
                })?;
                if actual != embedded {
                    return Err(Error::UntrustedBundle {
                        path: PathBuf::from(&bundle.url),
                        reason: format!(
                            "the digest does not match the hash embedded in this build for platform \
                             '{platform_key}'"
                        ),
                        expected: Some(embedded.to_string()),
                        actual: Some(actual.clone()),
                    });
                }
            }
            trust => {
                // ~keep Report once per download attempt, not once per process: a caller that
                // ~keep switches cache or manifest still sees the current state.
                tracing::warn!(
                    version = %self.version,
                    ?trust,
                    "parser bundles are verified against the release manifest only; the embedded \
                     bundle-hash table does not cover this download"
                );
            }
        }
        Ok(())
    }

    /// How bundle hashes are anchored for this manager.
    ///
    /// [`BundleTrust::Embedded`] means a downloaded archive must match a digest
    /// compiled into this build as well as the manifest's. The other states mean
    /// only the manifest's digest is checked, and say why — an application can log
    /// or display this instead of assuming the stronger guarantee holds.
    #[cfg_attr(alef, alef(skip))]
    pub fn bundle_trust(&self) -> Result<BundleTrust, Error> {
        bundle_hashes::trust_for(&self.version, custom_manifest_url())
    }

    /// Install parsers from a local release directory, without any network access.
    ///
    /// `directory` must hold the release's `parsers.json` and the
    /// `parsers-<platform>.tar.zst` it names — exactly the assets attached to a
    /// GitHub release. The archive is checked against both the manifest and the
    /// bundle hashes compiled into this crate before anything is written, then the
    /// requested languages (all of them when `names` is empty) are extracted and
    /// their integrity sidecars recorded.
    ///
    /// This is the air-gapped and image-build entry point: an archive that a
    /// tampered manifest describes but the embedded table does not is refused,
    /// and nothing enters the cache.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Download`] when the directory lacks the manifest, lists
    /// another version, has no bundle for this platform, or names an archive that
    /// is absent or unreadable; [`Error::UntrustedBundle`] when the archive
    /// disagrees with the embedded table; [`Error::ChecksumMismatch`] when it
    /// disagrees with the manifest.
    #[cfg_attr(alef, alef(skip))]
    pub fn install_from_dir(&self, directory: &Path, names: &[&str]) -> Result<(), Error> {
        let manifest_path = directory.join("parsers.json");
        let text = fs::read_to_string(&manifest_path).map_err(|e| {
            Error::download(format!(
                "Failed to read the parser manifest {} for an offline install: {e}",
                manifest_path.display()
            ))
        })?;
        let manifest: ParserManifest = serde_json::from_str(&text)?;
        if manifest.version != self.version {
            return Err(Error::download(format!(
                "The parser manifest in {} is for version {}, but this build installs {}; use the \
                 release directory that matches this crate",
                directory.display(),
                manifest.version,
                self.version
            )));
        }

        let platform_key = Self::platform_key();
        let bundle = manifest.platforms.get(&platform_key).ok_or_else(|| {
            Error::download(format!(
                "No pre-built parsers for platform '{platform_key}' in {}; available: {:?}",
                manifest_path.display(),
                manifest.platforms.keys().collect::<Vec<_>>()
            ))
        })?;

        let archive_name = bundle
            .url
            .rsplit('/')
            .next()
            .filter(|name| !name.is_empty() && Path::new(name).file_name().is_some_and(|base| base == *name))
            .ok_or_else(|| {
                Error::download(format!(
                    "The manifest names bundle '{}', which does not end in a plain filename",
                    bundle.url
                ))
            })?;
        let archive_path = directory.join(archive_name);
        let archive_data = fs::read(&archive_path).map_err(|e| {
            Error::download(format!(
                "Failed to read the parser bundle {} for an offline install: {e}",
                archive_path.display()
            ))
        })?;
        if archive_data.len() as u64 > bundle_read_cap(bundle.size) {
            return Err(Error::download(format!(
                "{} is larger than the {} bytes the manifest declares",
                archive_path.display(),
                bundle.size
            )));
        }
        self.verify_bundle(&platform_key, bundle, &archive_data)?;

        let resolved: Vec<&str> = names.iter().map(|name| crate::registry::resolve_alias(name)).collect();
        self.with_cache_lock(|| {
            let cache_path = self.bundle_cache_path(&platform_key, &bundle.sha256)?;
            atomic_write(&cache_path, &archive_data)?;
            if resolved.is_empty() {
                let count = self.extract_all_libs(&archive_data)?;
                tracing::info!(count, directory = %directory.display(), "installed every parser from a local bundle");
            } else {
                self.extract_languages(&archive_data, &resolved)?;
                tracing::info!(count = resolved.len(), directory = %directory.display(), "installed parsers from a local bundle");
            }
            Ok(())
        })
    }
}

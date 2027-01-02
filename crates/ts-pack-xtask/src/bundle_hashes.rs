//! Embed and verify the published parser-bundle hashes.
//!
//! The runtime trusts a manifest's `sha256` only because it is served over TLS by
//! the same host that serves the bundle, so a host that replaces both passes every
//! check. `crates/ts-pack-core/bundle-hashes.json` carries the same digests inside
//! the crate: crates.io checksums the crate and `Cargo.lock` pins it, so trust
//! travels through the package registry rather than resting on the release host.
//!
//! The table can only be known once the release assets exist, so the release
//! workflow generates it from the published `parsers.json` and refreshes `main`
//! afterwards. A checkout whose crate version is ahead of the table still builds;
//! the runtime reports that embedded verification is unavailable instead of
//! pretending the manifest is anchored.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

/// Repository-relative path of the table embedded into `ts-pack-core`.
pub const TABLE_PATH: &str = "crates/ts-pack-core/bundle-hashes.json";

/// Every platform the release matrix publishes parsers for.
pub const RELEASE_PLATFORMS: [&str; 5] = [
    "linux-aarch64",
    "linux-x86_64",
    "macos-arm64",
    "windows-aarch64",
    "windows-x86_64",
];

/// Bundle hashes embedded in the crate, for one version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Table {
    /// Crate version whose release assets these digests describe.
    pub version: String,
    /// Platform label (`linux-x86_64`, `macos-arm64`, ...) to bundle digest.
    pub platforms: BTreeMap<String, BundleEntry>,
}

/// One platform's published bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleEntry {
    /// SHA-256 hex digest of the published `parsers-<label>.tar.zst`.
    pub sha256: String,
    /// Bundle size in bytes.
    pub size: u64,
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    platforms: BTreeMap<String, ManifestBundle>,
}

#[derive(Deserialize)]
struct ManifestBundle {
    sha256: String,
    size: u64,
}

/// The workspace crate version, which is what `include_str!` embeds alongside the table.
pub fn crate_version(root: &Path) -> Result<String> {
    let path = root.join("Cargo.toml");
    let text = std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let manifest: toml::Value = toml::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
    manifest
        .get("workspace")
        .and_then(|workspace| workspace.get("package"))
        .and_then(|package| package.get("version"))
        .and_then(toml::Value::as_str)
        .map(str::to_string)
        .with_context(|| format!("{} has no [workspace.package] version", path.display()))
}

/// Read a release `parsers.json` and build the table it describes.
pub fn from_manifest(manifest_path: &Path) -> Result<Table> {
    let text = std::fs::read_to_string(manifest_path).with_context(|| format!("read {}", manifest_path.display()))?;
    let manifest: Manifest =
        serde_json::from_str(&text).with_context(|| format!("parse {}", manifest_path.display()))?;

    if manifest.platforms.is_empty() {
        bail!("{} lists no platforms", manifest_path.display());
    }

    let mut platforms = BTreeMap::new();
    for (label, bundle) in manifest.platforms {
        validate_platform(&label)?;
        validate_sha256(&label, &bundle.sha256)?;
        platforms.insert(
            label,
            BundleEntry {
                sha256: bundle.sha256,
                size: bundle.size,
            },
        );
    }

    Ok(Table {
        version: manifest.version,
        platforms,
    })
}

/// Render the table exactly as it is committed: sorted keys, two-space indent, trailing newline.
pub fn render(table: &Table) -> Result<String> {
    let mut text = serde_json::to_string_pretty(table)?;
    text.push('\n');
    Ok(text)
}

/// Load and parse the committed table.
pub fn load(path: &Path) -> Result<Table> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
}

/// Validate a table on its own: digests, known platform labels, version ordering
/// against the crate, and non-empty coverage.
pub fn validate(table: &Table, crate_version: &str) -> Result<()> {
    if table.version.trim().is_empty() {
        bail!("bundle-hashes.json has an empty version");
    }
    if table.platforms.is_empty() {
        bail!("bundle-hashes.json lists no platforms; embedded verification would be vacuous");
    }
    for (label, bundle) in &table.platforms {
        validate_platform(label)?;
        validate_sha256(label, &bundle.sha256)?;
    }

    let embedded = version_key(&table.version)
        .with_context(|| format!("bundle-hashes.json version '{}' is not x.y.z", table.version))?;
    let current =
        version_key(crate_version).with_context(|| format!("workspace version '{crate_version}' is not x.y.z"))?;
    if embedded > current {
        bail!(
            "bundle-hashes.json is for {}, ahead of workspace version {}; a table must describe an \
             already released version",
            table.version,
            crate_version
        );
    }
    Ok(())
}

/// Compare a freshly generated table with the committed one, byte for byte.
pub fn check_current(table: &Table, committed: &Path) -> Result<()> {
    let expected = render(table)?;
    let actual = std::fs::read_to_string(committed).with_context(|| format!("read {}", committed.display()))?;
    if expected != actual {
        bail!(
            "{} is stale for version {}; run `cargo run -p ts-pack-xtask -- bundle-hashes \
             --manifest <parsers.json> --update`",
            committed.display(),
            table.version
        );
    }
    Ok(())
}

/// Write the table, creating the parent directory when needed.
pub fn write(path: &Path, table: &Table) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    std::fs::write(path, render(table)?).with_context(|| format!("write {}", path.display()))
}

fn validate_platform(label: &str) -> Result<()> {
    if !RELEASE_PLATFORMS.contains(&label) {
        bail!(
            "unknown platform '{label}'; the release matrix publishes {:?}",
            RELEASE_PLATFORMS
        );
    }
    Ok(())
}

fn validate_sha256(label: &str, sha256: &str) -> Result<()> {
    if sha256.len() != 64 || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        bail!("'{label}' sha256 '{sha256}' is not a 64-character hex digest");
    }
    Ok(())
}

/// Parse the numeric `x.y.z` prefix of a version; a prerelease suffix does not
/// change ordering for this comparison, because a release table is written at
/// release time and the crate is bumped only past a published version.
fn version_key(version: &str) -> Option<[u64; 3]> {
    let core = version.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some([major, minor, patch])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(version: &str) -> Table {
        let mut platforms = BTreeMap::new();
        platforms.insert(
            "linux-x86_64".to_string(),
            BundleEntry {
                sha256: "a".repeat(64),
                size: 1,
            },
        );
        Table {
            version: version.to_string(),
            platforms,
        }
    }

    #[test]
    fn should_render_a_stable_trailing_newline_document() {
        let text = render(&table("1.2.3")).expect("render");
        assert!(text.ends_with("}\n"));
        let parsed: Table = serde_json::from_str(&text).expect("round trip");
        assert_eq!(parsed, table("1.2.3"));
    }

    #[test]
    fn should_reject_a_table_ahead_of_the_workspace_version() {
        let error = validate(&table("2.0.0"), "1.29.0").expect_err("a future table must be refused");
        assert!(error.to_string().contains("ahead of workspace version"), "{error}");
    }

    #[test]
    fn should_accept_the_current_or_an_earlier_version() {
        validate(&table("1.29.0"), "1.29.0").expect("same version");
        validate(&table("1.28.0"), "1.29.0").expect("a table for the previous release is the normal stale state");
    }

    #[test]
    fn should_reject_a_digest_that_is_not_hex() {
        let mut table = table("1.2.3");
        table.platforms.get_mut("linux-x86_64").expect("platform").sha256 = "z".repeat(64);
        let error = validate(&table, "1.2.3").expect_err("a non-hex digest must be refused");
        assert!(error.to_string().contains("not a 64-character hex digest"), "{error}");
    }

    #[test]
    fn should_reject_a_platform_the_release_does_not_publish() {
        let mut table = table("1.2.3");
        table.platforms.insert(
            "freebsd-x86_64".to_string(),
            BundleEntry {
                sha256: "b".repeat(64),
                size: 1,
            },
        );
        let error = validate(&table, "1.2.3").expect_err("an unknown platform must be refused");
        assert!(error.to_string().contains("unknown platform"), "{error}");
    }

    #[test]
    fn should_reject_intel_macos() {
        let mut table = table("1.2.3");
        table.platforms.insert(
            "macos-x86_64".to_string(),
            BundleEntry {
                sha256: "b".repeat(64),
                size: 1,
            },
        );
        let error = validate(&table, "1.2.3").expect_err("no Intel macOS bundle is published");
        assert!(error.to_string().contains("unknown platform 'macos-x86_64'"), "{error}");
    }
}

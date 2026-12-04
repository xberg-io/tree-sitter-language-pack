//! The hand-edited grammar manifest.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
pub struct ManifestEntry {
    pub repo: Option<String>,
    pub rev: Option<String>,
    #[allow(dead_code)]
    pub branch: Option<String>,
    pub directory: Option<String>,
    pub local: Option<String>,
    #[allow(dead_code)]
    pub generate: Option<bool>,
    #[allow(dead_code)]
    pub abi_version: Option<u32>,
    #[allow(dead_code)]
    #[serde(default)]
    pub extensions: Vec<String>,
    #[allow(dead_code)]
    #[serde(default)]
    pub aliases: Vec<String>,
    #[allow(dead_code)]
    pub c_symbol: Option<String>,
    pub license: Option<String>,
}

pub type Manifest = BTreeMap<String, ManifestEntry>;

/// Normalize a repository URL to the identity shared by its clone spellings.
///
/// The vendor allowlist accepts a `.git` suffix and both `https://` and `http://`; a
/// removed grammar must not slip back in through a different spelling of the same
/// repository. `git@host:owner/repo` is folded to the same `host/owner/repo` form.
pub fn repo_identity(repo: &str) -> String {
    let repo = repo.trim();
    let scp = repo.strip_prefix("git@").and_then(|rest| {
        let (host, path) = rest.split_once(':')?;
        Some(format!("{host}/{path}"))
    });
    let repo = scp.as_deref().unwrap_or(repo);
    let repo = repo
        .strip_prefix("https://")
        .or_else(|| repo.strip_prefix("http://"))
        .unwrap_or(repo)
        .trim_end_matches('/');
    repo.strip_suffix(".git").unwrap_or(repo).to_string()
}

pub fn load(path: &Path) -> Result<Manifest> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
}

impl ManifestEntry {
    /// The pinned commit, for a git-backed entry.
    pub fn rev(&self) -> Result<&str> {
        self.rev.as_deref().with_context(|| "git-backed grammar has no `rev`")
    }

    /// The repository path without its scheme, e.g. `github.com/owner/repo`.
    pub fn repo_key(&self) -> Result<String> {
        let repo = self
            .repo
            .as_deref()
            .with_context(|| "git-backed grammar has no `repo`")?;
        Ok(repo_identity(repo))
    }

    /// The catalog key for an `owner/repo` license-cache lookup.
    pub fn repo_slug(&self) -> Result<String> {
        let key = self.repo_key()?;
        let (_, path) = key
            .split_once('/')
            .with_context(|| format!("repo URL {key} has no host"))?;
        let mut parts = path.split('/');
        let owner = parts.next().context("repo URL has no owner")?;
        let name = parts.next().context("repo URL has no repository name")?;
        if owner.is_empty() || name.is_empty() {
            anyhow::bail!("repo URL {key} is not an owner/name pair");
        }
        Ok(format!("{owner}/{name}"))
    }
}

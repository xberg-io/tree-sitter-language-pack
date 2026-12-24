//! Generate and verify `sources/grammars.lock.json`.
//!
//! The manifest is authored; the lock is resolved state. A lock entry records the
//! bytes the build will compile, the effective query set, the SPDX license and the
//! parser ABI.

use anyhow::{Context, Result, bail};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::hash::{hash_query_files, hash_source_files};
use crate::manifest::{Manifest, ManifestEntry};
use crate::project;

pub const SCHEMA: &str = "tree-sitter-language-pack/grammar-lock/v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lock {
    pub schema: String,
    pub tree_sitter: String,
    pub grammars: BTreeMap<String, GrammarLock>,
    pub languages: BTreeMap<String, LanguageLock>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrammarLock {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rev: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub directory: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local: Option<String>,
    pub source_hash: String,
    pub license: String,
    pub abi: u32,
    /// Always empty: grammar fixes are committed in the grammar repositories. The field
    /// stays because `grammar-lock/v1` and the catalog's v1 schema require it.
    pub patches: Vec<PatchLock>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct PatchLock {
    pub path: String,
    pub blake3: String,
    pub base_rev: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanguageLock {
    pub grammar: String,
    pub queries_hash: String,
}

/// Read the generator version from the committed toolchain lock.
fn tree_sitter_version(root: &Path) -> Result<String> {
    let path = root.join("mise.lock");
    let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let value: toml::Value = toml::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
    value
        .get("tools")
        .and_then(|tools| tools.get("tree-sitter"))
        .and_then(|tree_sitter| tree_sitter.as_array())
        .and_then(|entries| entries.first())
        .and_then(|entry| entry.get("version"))
        .and_then(|version| version.as_str())
        .map(ToOwned::to_owned)
        .with_context(|| format!("{} has no pinned tree-sitter version", path.display()))
}

fn license_cache(root: &Path) -> Result<BTreeMap<String, String>> {
    let path = root.join("sources/license_cache.json");
    let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
}

fn license_for(entry: &ManifestEntry, cache: &BTreeMap<String, String>) -> Result<String> {
    if let Some(license) = &entry.license {
        return Ok(license.clone());
    }
    if entry.local.is_some() {
        bail!("local grammar has no `license` in the manifest");
    }
    let host = entry.repo_key()?.split('/').next().unwrap_or_default().to_string();
    if !matches!(host.as_str(), "github.com" | "gitlab.com") {
        bail!(
            "{host} grammar has no explicit `license` in the manifest; cached lookups are only safe for GitHub and GitLab"
        );
    }
    let slug = entry.repo_slug()?;
    cache
        .get(&slug)
        .cloned()
        .with_context(|| format!("no SPDX license for {slug} in sources/license_cache.json"))
}

fn grammar_id(entry: &ManifestEntry) -> Result<String> {
    Ok(if let Some(local) = &entry.local {
        format!("local:{local}")
    } else if let Some(directory) = entry.directory.as_deref() {
        format!("{}/{directory}@{}", entry.repo_key()?, entry.rev()?)
    } else {
        format!("{}@{}", entry.repo_key()?, entry.rev()?)
    })
}

pub(crate) fn abi_from_parser(root: &Path) -> Option<u32> {
    let text = fs::read_to_string(root.join("src/parser.c")).ok()?;
    text.lines().find_map(|line| {
        line.trim()
            .strip_prefix("#define LANGUAGE_VERSION")
            .and_then(|rest| rest.trim().parse().ok())
    })
}

fn copy_directory(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination).with_context(|| format!("create {}", destination.display()))?;
    for entry in fs::read_dir(source).with_context(|| format!("read {}", source.display()))? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        if file_type.is_dir() {
            copy_directory(&from, &to)?;
        } else if file_type.is_file() {
            fs::copy(&from, &to).with_context(|| format!("copy {} to {}", from.display(), to.display()))?;
        }
    }
    Ok(())
}

struct LanguageHashes {
    source_hash: String,
    queries_hash: String,
    abi: u32,
}

fn hash_language(root: &Path, language: &str) -> Result<LanguageHashes> {
    let source_root = project::parsers_dir(root).join(language);
    if !source_root.is_dir() {
        bail!("parsers/{language} is missing; run the vendor clone before generating the lock");
    }

    // ~keep The MSVC substitutions are applied by build.rs to the vendored tree in place,
    // ~keep so hashing the tree directly makes the lock depend on whether a build ran
    // ~keep before `lock`. Apply them to the copy instead, so a fresh CI clone and an
    // ~keep already-built workspace produce the same hash.
    let needs_msvc_patch = crate::patches::msvc_compat_patches(language).is_some();
    if !needs_msvc_patch {
        let abi = abi_from_parser(&source_root)
            .with_context(|| format!("parsers/{language}/src/parser.c has no LANGUAGE_VERSION"))?;
        return Ok(LanguageHashes {
            source_hash: hash_source_files(&source_root)?,
            queries_hash: hash_query_files(&source_root, &project::overlays_dir(root), language)?,
            abi,
        });
    }

    let temp = root
        .join("target/xtask-tmp")
        .join(format!("{}-{language}", std::process::id()));
    let _ = fs::remove_dir_all(&temp);
    let result = (|| -> Result<LanguageHashes> {
        copy_directory(&source_root, &temp)?;
        crate::patches::apply_msvc_compat_patch_for(&temp, language).map_err(|error| anyhow::anyhow!(error))?;
        let abi =
            abi_from_parser(&temp).with_context(|| format!("patched {language} parser.c has no LANGUAGE_VERSION"))?;
        Ok(LanguageHashes {
            source_hash: hash_source_files(&temp)?,
            queries_hash: hash_query_files(&temp, &project::overlays_dir(root), language)?,
            abi,
        })
    })();
    let _ = fs::remove_dir_all(&temp);
    result
}

/// Compute the lock from the manifest and the vendored parsers.
pub fn generate(root: &Path, manifest: &Manifest) -> Result<Lock> {
    let removed = crate::removed::load(root)?;
    crate::removed::validate(manifest, &removed)?;
    let tree_sitter = tree_sitter_version(root)?;
    let licenses = license_cache(root)?;
    let mut grammars: BTreeMap<String, GrammarLock> = BTreeMap::new();
    let mut languages: BTreeMap<String, LanguageLock> = BTreeMap::new();

    for (language, entry) in manifest {
        let id = grammar_id(entry)?;
        let hashes = hash_language(root, language)?;
        let license = license_for(entry, &licenses)?;

        let grammar = GrammarLock {
            kind: if entry.local.is_some() {
                "local".to_string()
            } else {
                "git".to_string()
            },
            repo: entry.repo.clone(),
            rev: entry.rev.clone(),
            directory: entry.directory.clone(),
            local: entry.local.clone(),
            source_hash: hashes.source_hash,
            license,
            abi: hashes.abi,
            patches: Vec::new(),
        };

        if let Some(existing) = grammars.get(&id) {
            if existing != &grammar {
                bail!("grammar {id} is described differently by two languages; split it or align the manifest");
            }
        } else {
            grammars.insert(id.clone(), grammar);
        }
        languages.insert(
            language.clone(),
            LanguageLock {
                grammar: id,
                queries_hash: hashes.queries_hash,
            },
        );
    }

    Ok(Lock {
        schema: SCHEMA.to_string(),
        tree_sitter,
        grammars,
        languages,
    })
}

/// Read the committed lock.
pub fn load(root: &Path) -> Result<Lock> {
    let path = project::lock_path(root);
    let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
}

/// Serialize deterministically, with a trailing newline.
pub fn render(lock: &Lock) -> Result<String> {
    let mut text = serde_json::to_string_pretty(lock).context("serialize the grammar lock")?;
    text.push('\n');
    Ok(text)
}

pub fn write(root: &Path, lock: &Lock) -> Result<()> {
    let rendered = render(lock)?;
    for path in [project::lock_path(root), project::crate_lock_path(root)] {
        fs::write(&path, &rendered).with_context(|| format!("write {}", path.display()))?;
    }
    Ok(())
}

pub fn check(root: &Path, lock: &Lock) -> Result<()> {
    let expected = render(lock)?;
    for path in [project::lock_path(root), project::crate_lock_path(root)] {
        let actual = fs::read_to_string(&path).unwrap_or_default();
        if actual != expected {
            bail!(
                "{} is stale; run `cargo run -p ts-pack-xtask -- lock --update`",
                path.display()
            );
        }
    }
    Ok(())
}

//! Generate the read-only grammar and language catalog.
//!
//! The catalog is a projection of the manifest, the lock, the status file and the
//! vendored query files. It never becomes a runtime dependency: the pack reads its
//! embedded metadata, and external tools read the published JSON.

use anyhow::{Context, Result, bail};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::lock::{Lock, PatchLock};
use crate::manifest::Manifest;
use crate::project;

pub const SCHEMA: &str = "tree-sitter-language-pack/catalog/v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Maintained,
    Archived,
    PinnedOnly,
    ReplacedBy,
}

#[derive(Debug, Clone, Deserialize)]
struct StatusEntry {
    status: Status,
    #[serde(default)]
    replaced_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Catalog {
    pub schema: String,
    pub pack: PackInfo,
    pub grammars: BTreeMap<String, GrammarEntry>,
    pub languages: BTreeMap<String, LanguageEntry>,
    /// Grammars withdrawn from the curated set, with the source and replacement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<RemovedRecord>,
    /// Provenance of the release assets this catalog describes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attestation: Option<Attestation>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RemovedRecord {
    pub language: String,
    pub repo: String,
    pub rev: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directory: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
    pub reason: String,
    pub since: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Attestation {
    /// Release asset the attestation was produced for.
    pub subject: String,
    /// SHA-256 of that asset, as recorded in the attestation.
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PackInfo {
    pub version: String,
    pub lock_schema: String,
    pub tree_sitter: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GrammarEntry {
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
    pub patches: Vec<PatchLock>,
    pub languages: Vec<String>,
    pub status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LanguageEntry {
    pub name: String,
    pub aliases: Vec<String>,
    pub extensions: Vec<String>,
    /// Default grammar used when a caller asks for this language.
    pub grammar: String,
    /// Every grammar that can serve this language, including the default. More
    /// than one entry represents competing grammars for the same language.
    pub grammars: Vec<String>,
    pub queries_hash: String,
    pub query_kinds: Vec<String>,
    pub tags_status: TagsStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags_reason: Option<String>,
    pub tags_kinds: Vec<String>,
    pub status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum TagsStatus {
    Tags,
    NotApplicable,
    GrammarBlocked,
    NotProvided,
    Missing,
}

#[derive(Debug, Clone, Deserialize)]
struct TagsCoverage {
    #[serde(default)]
    not_applicable: BTreeMap<String, String>,
    #[serde(default)]
    grammar_blocked: BTreeMap<String, String>,
    #[serde(default)]
    not_provided: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
struct Index {
    schema: String,
    pack: PackInfo,
    counts: Counts,
    catalog: String,
    grammars: BTreeMap<String, String>,
    languages: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
struct Counts {
    grammars: usize,
    languages: usize,
}

fn pack_version(root: &Path) -> Result<String> {
    let path = root.join("Cargo.toml");
    let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let value: toml::Value = toml::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
    value
        .get("workspace")
        .and_then(|workspace| workspace.get("package"))
        .and_then(|package| package.get("version"))
        .and_then(|version| version.as_str())
        .map(ToOwned::to_owned)
        .with_context(|| format!("{} has no [workspace.package].version", path.display()))
}

fn statuses(root: &Path, manifest: &Manifest) -> Result<BTreeMap<String, StatusEntry>> {
    let path = root.join("sources/grammar_status.json");
    let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let statuses: BTreeMap<String, StatusEntry> =
        serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))?;

    for name in manifest.keys() {
        if !statuses.contains_key(name) {
            bail!("sources/grammar_status.json has no entry for '{name}'");
        }
    }
    for (name, entry) in &statuses {
        if !manifest.contains_key(name) {
            bail!("sources/grammar_status.json names unknown language '{name}'");
        }
        match (entry.status, &entry.replaced_by) {
            (Status::ReplacedBy, None) => bail!("'{name}' is replaced-by but has no replaced_by"),
            (Status::ReplacedBy, Some(target)) if !manifest.contains_key(target) => {
                bail!("'{name}' is replaced by unknown language '{target}'")
            }
            (Status::ReplacedBy, Some(target)) if target == name => {
                bail!("'{name}' cannot be replaced by itself")
            }
            (status, Some(_)) if status != Status::ReplacedBy => {
                bail!("'{name}' has replaced_by but status {status:?} is not replaced-by")
            }
            _ => {}
        }
    }
    Ok(statuses)
}

fn query_kinds(root: &Path, language: &str) -> Result<Vec<String>> {
    let mut kinds = BTreeSet::new();
    for directory in [
        project::parsers_dir(root).join(language).join("queries"),
        project::overlays_dir(root).join(language),
    ] {
        if !directory.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&directory).with_context(|| format!("read {}", directory.display()))? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name.ends_with(".scm") {
                kinds.insert(name.to_string());
            }
        }
    }
    Ok(kinds.into_iter().collect())
}

fn tags_coverage(root: &Path) -> Result<TagsCoverage> {
    let path = root.join("sources/tags_coverage.json");
    let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
}

fn tags_query(root: &Path, language: &str) -> Option<PathBuf> {
    [
        project::overlays_dir(root).join(language).join("tags.scm"),
        project::parsers_dir(root).join(language).join("queries/tags.scm"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

fn tags_kinds(path: Option<&Path>) -> Result<Vec<String>> {
    let Some(path) = path else {
        return Ok(Vec::new());
    };
    let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let mut kinds = BTreeSet::new();
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or_default();
        let mut rest = line;
        while let Some(index) = rest.find("@definition.") {
            let name = &rest[index + "@definition.".len()..];
            let kind: String = name
                .chars()
                .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
                .collect();
            let kind_len = kind.len();
            if !kind.is_empty() {
                kinds.insert(kind);
            }
            rest = &name[kind_len..];
        }
    }
    Ok(kinds.into_iter().collect())
}

fn tag_status(language: &str, coverage: &TagsCoverage, bundles_tags: bool) -> Result<(TagsStatus, Option<String>)> {
    if let Some(reason) = coverage.not_applicable.get(language) {
        if bundles_tags {
            bail!("'{language}' is not-applicable for tags but bundles a tags.scm");
        }
        return Ok((TagsStatus::NotApplicable, Some(reason.clone())));
    }
    if let Some(reason) = coverage.grammar_blocked.get(language) {
        if bundles_tags {
            bail!("'{language}' is grammar-blocked for tags but bundles a tags.scm");
        }
        return Ok((TagsStatus::GrammarBlocked, Some(reason.clone())));
    }
    if let Some(reason) = coverage.not_provided.get(language) {
        if bundles_tags {
            bail!("'{language}' is not-provided for tags but bundles a tags.scm");
        }
        return Ok((TagsStatus::NotProvided, Some(reason.clone())));
    }
    if bundles_tags {
        return Ok((TagsStatus::Tags, None));
    }
    Ok((TagsStatus::Missing, None))
}

fn file_stem(id: &str) -> String {
    id.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect()
}

fn language_entry(
    root: &Path,
    name: &str,
    entry: &crate::manifest::ManifestEntry,
    language_lock: &crate::lock::LanguageLock,
    status: &StatusEntry,
    coverage: &TagsCoverage,
) -> Result<LanguageEntry> {
    let kinds = query_kinds(root, name)?;
    let (tags_status, tags_reason) = tag_status(name, coverage, kinds.iter().any(|kind| kind == "tags.scm"))?;
    let tags_kinds = if tags_status == TagsStatus::Tags {
        tags_kinds(tags_query(root, name).as_deref())?
    } else {
        Vec::new()
    };
    Ok(LanguageEntry {
        name: name.to_string(),
        aliases: entry.aliases.clone(),
        extensions: entry.extensions.clone(),
        grammar: language_lock.grammar.clone(),
        grammars: vec![language_lock.grammar.clone()],
        queries_hash: language_lock.queries_hash.clone(),
        query_kinds: kinds,
        tags_status,
        tags_reason,
        tags_kinds,
        status: status.status,
        replaced_by: status.replaced_by.clone(),
    })
}

fn grammar_entries(
    lock: &Lock,
    mut grammar_languages: BTreeMap<String, Vec<String>>,
    statuses: &BTreeMap<String, StatusEntry>,
) -> Result<BTreeMap<String, GrammarEntry>> {
    let mut grammars = BTreeMap::new();
    for (id, grammar) in &lock.grammars {
        let mut names = grammar_languages.remove(id).unwrap_or_default();
        names.sort();
        let first = names
            .first()
            .with_context(|| format!("grammar '{id}' is not referenced by any language"))?;
        let status = statuses.get(first).expect("statuses covers every manifest language");
        for name in &names {
            let other = statuses.get(name).expect("statuses covers every manifest language");
            if other.status != status.status || other.replaced_by != status.replaced_by {
                bail!("languages sharing grammar '{id}' must share a status");
            }
        }
        grammars.insert(
            id.clone(),
            GrammarEntry {
                kind: grammar.kind.clone(),
                repo: grammar.repo.clone(),
                rev: grammar.rev.clone(),
                directory: grammar.directory.clone(),
                local: grammar.local.clone(),
                source_hash: grammar.source_hash.clone(),
                license: grammar.license.clone(),
                abi: grammar.abi,
                patches: grammar.patches.clone(),
                languages: names,
                status: status.status,
                replaced_by: status.replaced_by.clone(),
            },
        );
    }
    if let Some((id, _)) = grammar_languages.into_iter().next() {
        bail!("grammar '{id}' is referenced by a language but missing from the lock");
    }
    Ok(grammars)
}

pub fn build(root: &Path, manifest: &Manifest, lock: &Lock, attestation: Option<Attestation>) -> Result<Catalog> {
    let removed = crate::removed::load(root)?;
    crate::removed::validate(manifest, &removed)?;
    let statuses = statuses(root, manifest)?;
    let coverage = tags_coverage(root)?;
    let mut languages = BTreeMap::new();
    let mut grammar_languages: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for (name, entry) in manifest {
        let language_lock = lock
            .languages
            .get(name)
            .with_context(|| format!("grammars.lock.json has no entry for '{name}'"))?;
        let status = statuses.get(name).expect("statuses covers every manifest language");
        let language = language_entry(root, name, entry, language_lock, status, &coverage)?;
        if language.grammars.is_empty() || !language.grammars.contains(&language.grammar) {
            bail!("'{name}' must list its default grammar in `grammars`");
        }
        for grammar in &language.grammars {
            grammar_languages.entry(grammar.clone()).or_default().push(name.clone());
        }
        languages.insert(name.clone(), language);
    }
    let grammars = grammar_entries(lock, grammar_languages, &statuses)?;

    Ok(Catalog {
        schema: SCHEMA.to_string(),
        pack: PackInfo {
            version: pack_version(root)?,
            lock_schema: lock.schema.clone(),
            tree_sitter: lock.tree_sitter.clone(),
        },
        grammars,
        languages,
        removed: removed
            .into_iter()
            .map(|(language, entry)| RemovedRecord {
                language,
                repo: entry.repo,
                rev: entry.rev,
                directory: entry
                    .directory
                    .as_deref()
                    .map(|directory| crate::removed::normalize_directory(Some(directory)))
                    .filter(|directory| !directory.is_empty()),
                replaced_by: entry.replaced_by,
                reason: entry.reason,
                since: entry.since,
            })
            .collect(),
        attestation,
    })
}

/// Digest a release asset for the catalog's attestation record.
pub fn attestation(subject: &Path) -> Result<Attestation> {
    use sha2::{Digest, Sha256};

    let data = fs::read(subject).with_context(|| format!("read {}", subject.display()))?;
    let digest = Sha256::digest(&data);
    let sha256 = digest
        .iter()
        .fold(String::with_capacity(digest.len() * 2), |mut text, byte| {
            use std::fmt::Write as _;
            let _ = write!(text, "{byte:02x}");
            text
        });
    let name = subject
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| anyhow::anyhow!("{} has no file name", subject.display()))?;
    Ok(Attestation {
        subject: name.to_string(),
        sha256,
    })
}

pub fn render(catalog: &Catalog) -> Result<BTreeMap<String, String>> {
    let base = "docs-site/public/catalog/v1";
    let mut files = BTreeMap::new();
    let mut grammar_links = BTreeMap::new();
    let mut language_links = BTreeMap::new();
    let mut grammar_stems = BTreeSet::new();

    for (id, grammar) in &catalog.grammars {
        let stem = file_stem(id);
        if !grammar_stems.insert(stem.clone()) {
            bail!("grammar id '{id}' maps to a filename collision");
        }
        let path = format!("grammars/{stem}.json");
        files.insert(
            format!("{base}/{path}"),
            pretty(grammar).with_context(|| format!("serialize grammar '{id}'"))?,
        );
        grammar_links.insert(id.clone(), path);
    }
    for (name, language) in &catalog.languages {
        let path = format!("languages/{name}.json");
        files.insert(
            format!("{base}/{path}"),
            pretty(language).with_context(|| format!("serialize language '{name}'"))?,
        );
        language_links.insert(name.clone(), path);
    }

    let index = Index {
        schema: catalog.schema.clone(),
        pack: catalog.pack.clone(),
        counts: Counts {
            grammars: catalog.grammars.len(),
            languages: catalog.languages.len(),
        },
        catalog: "catalog.json".to_string(),
        grammars: grammar_links,
        languages: language_links,
    };
    files.insert(format!("{base}/index.json"), pretty(&index)?);
    files.insert(format!("{base}/catalog.json"), pretty(catalog)?);
    for (name, schema) in [
        ("schema.json", serde_json::to_value(schemars::schema_for!(Catalog))?),
        ("index.schema.json", serde_json::to_value(schemars::schema_for!(Index))?),
        (
            "grammar.schema.json",
            serde_json::to_value(schemars::schema_for!(GrammarEntry))?,
        ),
        (
            "language.schema.json",
            serde_json::to_value(schemars::schema_for!(LanguageEntry))?,
        ),
    ] {
        files.insert(
            format!("{base}/{name}"),
            serde_json::to_string_pretty(&schema).context("serialize catalog schema")? + "\n",
        );
    }
    Ok(files)
}

fn pretty<T: Serialize>(value: &T) -> Result<String> {
    Ok(serde_json::to_string_pretty(value)? + "\n")
}

fn catalog_root(root: &Path) -> PathBuf {
    root.join("docs-site/public/catalog/v1")
}

pub fn write(root: &Path, files: &BTreeMap<String, String>) -> Result<()> {
    let directory = catalog_root(root);
    if directory.exists() {
        fs::remove_dir_all(&directory).with_context(|| format!("clear {}", directory.display()))?;
    }
    for (relative, contents) in files {
        let path = root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
        }
        fs::write(&path, contents).with_context(|| format!("write {}", path.display()))?;
    }
    Ok(())
}

pub fn check(root: &Path, files: &BTreeMap<String, String>) -> Result<()> {
    let directory = catalog_root(root);
    let expected: BTreeSet<String> = files.keys().cloned().collect();
    let mut actual: BTreeSet<String> = BTreeSet::new();
    for entry in walk(&directory)? {
        let relative = entry
            .strip_prefix(root)
            .with_context(|| format!("{} is outside {}", entry.display(), root.display()))?
            .to_string_lossy()
            .replace('\\', "/");
        actual.insert(relative);
    }
    if actual != expected {
        let missing: Vec<&String> = expected.difference(&actual).collect();
        let extra: Vec<&String> = actual.difference(&expected).collect();
        bail!(
            "catalog is stale; run `cargo run -p ts-pack-xtask -- catalog --update` (missing: {missing:?}, extra: {extra:?})"
        );
    }
    for (relative, contents) in files {
        let path = root.join(relative);
        let actual = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
        if &actual != contents {
            bail!("{relative} is stale; run `cargo run -p ts-pack-xtask -- catalog --update`");
        }
    }
    Ok(())
}

fn walk(directory: &Path) -> Result<Vec<PathBuf>> {
    if !directory.is_dir() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(directory).with_context(|| format!("read {}", directory.display()))? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            files.extend(walk(&path)?);
        } else if entry.file_type()?.is_file() {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

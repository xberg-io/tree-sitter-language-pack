//! Grammars removed from the curated set.
//!
//! A removed grammar is gone from the manifest, so the pin updater cannot see it
//! and reintroduce it. The record keeps the repository, revision and replacement
//! so the catalog can say what happened, and so a later submission that pins the
//! same source is refused rather than silently re-adding it under a new name.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::manifest::{Manifest, repo_identity};

pub const PATH: &str = "sources/removed_grammars.json";

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct RemovedEntry {
    pub repo: String,
    pub rev: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directory: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
    pub reason: String,
    pub since: String,
}

pub type Removed = BTreeMap<String, RemovedEntry>;

pub fn load(root: &Path) -> Result<Removed> {
    let path = root.join(PATH);
    let text = fs_read(&path)?;
    serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
}

fn fs_read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).with_context(|| {
        format!(
            "read {}; the file is required, use an empty object when nothing is removed",
            path.display()
        )
    })
}

/// Reject a removal record that could not be acted on, and a manifest that
/// reintroduces a removed source.
pub fn validate(manifest: &Manifest, removed: &Removed) -> Result<()> {
    for (language, entry) in removed {
        if manifest.contains_key(language) {
            bail!("'{language}' is listed in {PATH} but is still in the manifest; remove it from one of them");
        }
        if entry.repo.trim().is_empty() || entry.rev.trim().is_empty() {
            bail!("removed grammar '{language}' must record the repository and revision");
        }
        if entry.reason.trim().is_empty() {
            bail!("removed grammar '{language}' must record a reason");
        }
        if entry
            .directory
            .as_deref()
            .is_some_and(|directory| normalize_directory(Some(directory)).split('/').any(|part| part == ".."))
        {
            bail!("removed grammar '{language}' has a directory that escapes its repository");
        }
        if !is_date(&entry.since) {
            bail!(
                "removed grammar '{language}' has since '{}'; expected YYYY-MM-DD",
                entry.since
            );
        }
        if let Some(replacement) = &entry.replaced_by {
            if replacement == language {
                bail!("removed grammar '{language}' cannot be replaced by itself");
            }
            if !manifest.contains_key(replacement) {
                bail!("removed grammar '{language}' names unknown replacement '{replacement}'");
            }
        }
    }

    let removed_sources: BTreeMap<(String, &str, String), &str> = removed
        .iter()
        .map(|(language, entry)| {
            (
                (
                    repo_identity(&entry.repo),
                    entry.rev.as_str(),
                    normalize_directory(entry.directory.as_deref()),
                ),
                language.as_str(),
            )
        })
        .collect();
    for (language, entry) in manifest {
        let Some(repo) = entry.repo.as_deref() else {
            continue;
        };
        let Some(rev) = entry.rev.as_deref() else {
            continue;
        };
        let repo = repo_identity(repo);
        let directory = normalize_directory(entry.directory.as_deref());
        if let Some(removed_language) = removed_sources.get(&(repo, rev, directory)) {
            bail!(
                "'{language}' pins the same source as removed grammar '{removed_language}'; \
                 a removal may only be reversed by deleting its entry from {PATH} deliberately"
            );
        }
    }
    Ok(())
}

/// Normalize a repository-relative directory for source comparison.
///
/// `.` and empty segments carry no identity: `main`, `main/`, `./main` and `main/.`
/// all name the same tree and must not let a removed grammar slip back in under a
/// different spelling. `..` is preserved so the caller can reject it.
pub fn normalize_directory(directory: Option<&str>) -> String {
    directory
        .unwrap_or_default()
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect::<Vec<_>>()
        .join("/")
}

fn is_date(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    if parts.len() != 3 || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2 {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        parts[0].parse::<u32>(),
        parts[1].parse::<u32>(),
        parts[2].parse::<u32>(),
    ) else {
        return false;
    };
    if year == 0 {
        return false;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(json: &str) -> Manifest {
        serde_json::from_str(json).expect("manifest")
    }

    fn removed(json: &str) -> Removed {
        serde_json::from_str(json).expect("removals")
    }

    #[test]
    fn should_accept_an_empty_record() {
        validate(&manifest("{}"), &removed("{}")).expect("empty");
    }

    #[test]
    fn should_refuse_a_removed_language_that_is_still_in_the_manifest() {
        let manifest = manifest(
            r#"{"example": {"repo": "https://github.com/a/b", "rev": "0123456789abcdef0123456789abcdef01234567"}}"#,
        );
        let record = removed(
            r#"{"example": {"repo": "https://github.com/a/b", "rev": "0123456789abcdef0123456789abcdef01234567", "reason": "archived", "since": "2026-12-04"}}"#,
        );
        let error = validate(&manifest, &record).expect_err("still present");
        assert!(error.to_string().contains("still in the manifest"), "{error}");
    }

    #[test]
    fn should_refuse_reintroducing_the_same_source_under_another_name() {
        let manifest = manifest(
            r#"{"fork": {"repo": "https://github.com/a/b", "rev": "0123456789abcdef0123456789abcdef01234567", "directory": "main"}}"#,
        );
        let record = removed(
            r#"{"example": {"repo": "https://github.com/a/b", "rev": "0123456789abcdef0123456789abcdef01234567", "directory": "main", "reason": "archived", "since": "2026-12-04"}}"#,
        );
        let error = validate(&manifest, &record).expect_err("source reuse");
        assert!(error.to_string().contains("removed grammar 'example'"), "{error}");
    }

    #[test]
    fn should_refuse_the_same_source_through_an_equivalent_directory() {
        let manifest = manifest(
            r#"{"fork": {"repo": "https://github.com/a/b", "rev": "0123456789abcdef0123456789abcdef01234567", "directory": "main"}}"#,
        );
        let record = removed(
            r#"{"example": {"repo": "https://github.com/a/b", "rev": "0123456789abcdef0123456789abcdef01234567", "directory": "./main/.", "reason": "archived", "since": "2026-12-04"}}"#,
        );
        let error = validate(&manifest, &record).expect_err("source reuse");
        assert!(error.to_string().contains("removed grammar 'example'"), "{error}");
    }

    #[test]
    fn should_normalize_directory_segments() {
        assert_eq!(normalize_directory(None), "");
        assert_eq!(normalize_directory(Some("main")), "main");
        assert_eq!(normalize_directory(Some("main/")), "main");
        assert_eq!(normalize_directory(Some("./main/.//parser")), "main/parser");
        assert_eq!(normalize_directory(Some("../escape")), "../escape");
    }

    #[test]
    fn should_accept_a_real_calendar_date() {
        assert!(is_date("2024-02-29"));
        assert!(is_date("2026-12-04"));
    }

    #[test]
    fn should_refuse_an_impossible_calendar_date() {
        for value in ["2026-13-45", "2026-02-29", "2026-04-31", "0000-01-01", "2026-00-10"] {
            assert!(!is_date(value), "{value} should be rejected");
        }
    }

    #[test]
    fn should_refuse_a_removed_directory_that_escapes_the_repository() {
        let record = removed(
            r#"{"example": {"repo": "https://github.com/a/b", "rev": "0123456789abcdef0123456789abcdef01234567", "directory": "../escape", "reason": "archived", "since": "2026-12-04"}}"#,
        );
        let error = validate(&manifest("{}"), &record).expect_err("escaping directory");
        assert!(error.to_string().contains("escapes its repository"), "{error}");
    }

    #[test]
    fn should_refuse_the_same_source_through_a_dot_git_url() {
        let manifest = manifest(
            r#"{"fork": {"repo": "https://github.com/a/b.git", "rev": "0123456789abcdef0123456789abcdef01234567"}}"#,
        );
        let record = removed(
            r#"{"example": {"repo": "https://github.com/a/b", "rev": "0123456789abcdef0123456789abcdef01234567", "reason": "archived", "since": "2026-12-04"}}"#,
        );
        let error = validate(&manifest, &record).expect_err("source reuse");
        assert!(error.to_string().contains("removed grammar 'example'"), "{error}");
    }

    #[test]
    fn should_refuse_an_unknown_replacement() {
        let record = removed(
            r#"{"example": {"repo": "https://github.com/a/b", "rev": "0123456789abcdef0123456789abcdef01234567", "replaced_by": "missing", "reason": "archived", "since": "2026-12-04"}}"#,
        );
        let error = validate(&manifest("{}"), &record).expect_err("unknown replacement");
        assert!(error.to_string().contains("unknown replacement 'missing'"), "{error}");
    }

    #[test]
    fn should_refuse_a_malformed_date() {
        let record = removed(
            r#"{"example": {"repo": "https://github.com/a/b", "rev": "0123456789abcdef0123456789abcdef01234567", "reason": "archived", "since": "December 2026"}}"#,
        );
        let error = validate(&manifest("{}"), &record).expect_err("bad date");
        assert!(error.to_string().contains("YYYY-MM-DD"), "{error}");
    }
}

//! Workspace layout discovery for maintainer tasks.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// Walk up from the current directory to the checkout that owns `sources/` and `patches/`.
pub fn find_project_root() -> Result<PathBuf> {
    let mut directory = std::env::current_dir().context("resolve the current directory")?;
    loop {
        if directory.join("sources/language_definitions.json").is_file() && directory.join("patches").is_dir() {
            return Ok(directory);
        }
        if !directory.pop() {
            anyhow::bail!(
                "could not find the repository root from {}; expected sources/language_definitions.json and patches/",
                std::env::current_dir().unwrap_or_default().display()
            );
        }
    }
}

pub fn parsers_dir(root: &Path) -> PathBuf {
    root.join("parsers")
}

pub fn patches_dir(root: &Path) -> PathBuf {
    root.join("patches")
}

pub fn overlays_dir(root: &Path) -> PathBuf {
    root.join("query-overlays")
}

pub fn lock_path(root: &Path) -> PathBuf {
    root.join("sources/grammars.lock.json")
}

/// The crate-local copy shipped in the published package.
pub fn crate_lock_path(root: &Path) -> PathBuf {
    root.join("crates/ts-pack-core/grammars.lock.json")
}

//! Deterministic hashing of the source and query bytes that define a grammar.
//!
//! Every byte sequence is framed with its name and length, so two files can never
//! concatenate into the same digest as one differently split file. CRLF is
//! normalized to LF because the lock must be identical on Windows, macOS and Linux.

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

/// Source and header extensions that participate in the compiled parser.
const SOURCE_EXTENSIONS: &[&str] = &["c", "cc", "cpp", "h", "hpp"];

/// Query kinds bundled by the pack, in hash order.
const QUERY_KINDS: &[&str] = &[
    "folds.scm",
    "highlights.scm",
    "indents.scm",
    "injections.scm",
    "locals.scm",
    "tags.scm",
];

/// Hash the source files under `src/` and `common/`, sorted by relative path.
pub fn hash_source_files(root: &Path) -> Result<String> {
    let files = collect_source_files(root)?;
    let mut entries = Vec::with_capacity(files.len());
    for file in files {
        let relative = file
            .strip_prefix(root)
            .with_context(|| format!("{} is outside {}", file.display(), root.display()))?
            .to_string_lossy()
            .replace('\\', "/");
        let data = fs::read(&file).with_context(|| format!("read {}", file.display()))?;
        entries.push((relative, normalize(&data)));
    }
    Ok(hash_framed(&entries))
}

/// Hash the effective query set: an overlay wins over the vendored file.
pub fn hash_query_files(root: &Path, overlays: &Path, language: &str) -> Result<String> {
    let mut entries = Vec::with_capacity(QUERY_KINDS.len());
    for kind in QUERY_KINDS {
        let overlay = overlays.join(language).join(kind);
        let vendored = root.join("queries").join(kind);
        let path = if overlay.is_file() {
            overlay
        } else if vendored.is_file() {
            vendored
        } else {
            continue;
        };
        let data = fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        entries.push(((*kind).to_string(), normalize(&data)));
    }
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(hash_framed(&entries))
}

/// Hash a named byte sequence, used by the lock's patch digests.
pub fn hash_bytes(data: &[u8]) -> String {
    format!("blake3:{}", blake3::hash(data).to_hex())
}

/// Hash a text file after newline normalization.
pub fn hash_text(data: &[u8]) -> String {
    hash_bytes(&normalize(data))
}

/// Frame and hash `(name, bytes)` pairs. Inputs are assumed already sorted.
pub fn hash_framed(entries: &[(String, Vec<u8>)]) -> String {
    let mut hasher = blake3::Hasher::new();
    for (name, data) in entries {
        let name_len = u64::try_from(name.len()).unwrap_or(u64::MAX);
        let data_len = u64::try_from(data.len()).unwrap_or(u64::MAX);
        hasher.update(&name_len.to_le_bytes());
        hasher.update(name.as_bytes());
        hasher.update(&data_len.to_le_bytes());
        hasher.update(data);
    }
    format!("blake3:{}", hasher.finalize().to_hex())
}

fn collect_source_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for subdirectory in ["src", "common"] {
        let directory = root.join(subdirectory);
        if directory.is_dir() {
            walk(&directory, &mut files)?;
        }
    }
    files.sort();
    Ok(files)
}

fn walk(directory: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    let entries = fs::read_dir(directory).with_context(|| format!("read {}", directory.display()))?;
    for entry in entries {
        let entry = entry.with_context(|| format!("read an entry in {}", directory.display()))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .with_context(|| format!("read the type of {}", path.display()))?;
        if file_type.is_dir() {
            walk(&path, files)?;
        } else if file_type.is_file() && is_source_file(&path) {
            files.push(path);
        }
    }
    Ok(())
}

fn is_source_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| SOURCE_EXTENSIONS.contains(&extension))
}

fn normalize(data: &[u8]) -> Vec<u8> {
    if !data.windows(2).any(|window| window == b"\r\n") {
        return data.to_vec();
    }
    let mut normalized = Vec::with_capacity(data.len());
    let mut index = 0;
    while index < data.len() {
        if data[index] == b'\r' && data.get(index + 1) == Some(&b'\n') {
            normalized.push(b'\n');
            index += 2;
        } else {
            normalized.push(data[index]);
            index += 1;
        }
    }
    normalized
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_normalize_crlf_before_hashing() {
        let lf = hash_bytes(b"a\nb\n");
        let crlf = hash_bytes(&normalize(b"a\r\nb\r\n"));
        assert_eq!(lf, crlf);
    }

    #[test]
    fn should_not_confuse_split_and_joined_inputs() {
        let split = hash_framed(&[("a".to_string(), b"bc".to_vec())]);
        let joined = hash_framed(&[("ab".to_string(), b"c".to_vec())]);
        assert_ne!(split, joined);
    }

    #[test]
    fn should_frame_names_and_lengths() {
        let first = hash_framed(&[("a".to_string(), b"".to_vec())]);
        let second = hash_framed(&[("b".to_string(), b"".to_vec())]);
        assert_ne!(first, second);
    }
}

//! The embedded grammar identity agrees with the lock and the manifest.

use std::path::Path;

use tree_sitter_language_pack::{Error, language_source, language_sources};

fn definition_names() -> Option<Vec<String>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sources/language_definitions.json");
    let text = std::fs::read_to_string(path).ok()?;
    let definitions: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&text).ok()?;
    Some(definitions.keys().cloned().collect())
}

#[test]
fn should_report_a_git_grammar_identity() {
    let source = language_source("rust").expect("rust is a known language");
    assert_eq!(source.language, "rust");
    assert!(source.source_hash.starts_with("blake3:"));
    assert!(source.queries_hash.starts_with("blake3:"));
    assert!(
        source
            .repo
            .as_deref()
            .is_some_and(|repo| repo.contains("tree-sitter-rust"))
    );
    assert!(source.rev.as_deref().is_some_and(|rev| rev.len() == 40));
    assert!(source.directory.is_none());
    assert!(source.license.is_some());
    assert!(source.abi_version.is_some());
    assert!(source.grammar_id.contains("@"));
}

#[test]
fn should_report_a_grammar_grove_fork_identity() {
    let source = language_source("graphql").expect("graphql is a known language");
    assert_eq!(
        source.repo.as_deref(),
        Some("https://github.com/grammar-grove/tree-sitter-graphql")
    );
    assert!(source.rev.as_deref().is_some_and(|rev| rev.len() == 40));
    assert!(
        source
            .grammar_id
            .starts_with("github.com/grammar-grove/tree-sitter-graphql@")
    );
}

#[test]
fn should_resolve_an_alias_to_the_canonical_language() {
    let source = language_source("shell").expect("shell is an alias for bash");
    assert_eq!(source.language, "bash");
}

#[test]
fn should_reject_an_unknown_language() {
    assert!(matches!(
        language_source("nonexistent_xyz"),
        Err(Error::LanguageNotFound(name)) if name == "nonexistent_xyz"
    ));
}

#[test]
fn should_list_every_manifest_language_in_order() {
    let sources = language_sources();
    assert!(sources.windows(2).all(|pair| pair[0].language <= pair[1].language));
    assert!(sources.iter().all(|source| source.source_hash.starts_with("blake3:")));
    assert!(sources.iter().all(|source| source.queries_hash.starts_with("blake3:")));

    if let Some(names) = definition_names() {
        let listed: Vec<&str> = sources.iter().map(|source| source.language.as_str()).collect();
        let mut expected: Vec<&str> = names.iter().map(String::as_str).collect();
        expected.sort_unstable();
        assert_eq!(listed, expected);
    }
}

#[test]
fn should_report_the_same_identity_on_repeat_lookups() {
    let first = language_source("python").expect("python is a known language");
    let second = language_source("python").expect("python is a known language");
    assert_eq!(first, second);
}

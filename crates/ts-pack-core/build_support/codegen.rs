use crate::definitions::{GrammarLockFile, LanguageDefinition};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

fn c_symbol<'a>(definitions: &'a BTreeMap<String, LanguageDefinition>, name: &'a str) -> &'a str {
    definitions
        .get(name)
        .and_then(|d| d.c_symbol.as_deref())
        .unwrap_or(name)
}

fn write_static_languages(
    f: &mut fs::File,
    static_langs: &[String],
    definitions: &BTreeMap<String, LanguageDefinition>,
) {
    if !static_langs.is_empty() {
        for name in static_langs {
            let sym = c_symbol(definitions, name);
            writeln!(f, "unsafe extern \"C\" {{").unwrap();
            writeln!(f, "    fn tree_sitter_{sym}() -> *const tree_sitter::ffi::TSLanguage;").unwrap();
            writeln!(f, "}}").unwrap();
        }
        writeln!(f).unwrap();
    }

    writeln!(
        f,
        "#[allow(unused, clippy::type_complexity)]\npub(crate) static STATIC_LANGUAGES: &[(&str, fn() -> Language)] = &["
    )
    .unwrap();
    for name in static_langs {
        let sym = c_symbol(definitions, name);
        writeln!(
            f,
            "    (\"{name}\", || unsafe {{ Language::from_raw(tree_sitter_{sym}()) }}),",
        )
        .unwrap();
    }
    writeln!(f, "];").unwrap();
    writeln!(f).unwrap();
}

fn write_dynamic_language_names(f: &mut fs::File, dynamic_langs: &[String]) {
    writeln!(
        f,
        "#[allow(unused)]\npub(crate) static DYNAMIC_LANGUAGE_NAMES: &[&str] = &["
    )
    .unwrap();
    for name in dynamic_langs {
        writeln!(f, "    \"{name}\",").unwrap();
    }
    writeln!(f, "];").unwrap();
    writeln!(f).unwrap();
}

const LIBS_DIR_DOC: [&str; 8] = [
    "/// Directory this build wrote dynamically loadable parsers to.",
    "///",
    "/// An absolute path on the build host, and therefore only valid where the",
    "/// crate was built. A relocated artifact must point the registry elsewhere:",
    "/// `LanguageRegistry::with_libs_dir` replaces this directory, and",
    "/// `LanguageRegistry::add_extra_libs_dir` adds another one to search — the",
    "/// download cache registers itself that way. Empty unless the build actually",
    "/// produced dynamic libraries (`TSLP_LINK_MODE` + `TSLP_LANGUAGES`).",
];

fn write_libs_dir(f: &mut fs::File, libs_dir: &Path) {
    // ~keep `libs_dir` is this build host's `OUT_DIR/libs`, so baking it in makes a
    // ~keep `dynamic-loading` build non-relocatable: move or copy the artifact and the
    // ~keep static points at a directory that no longer exists. It cannot be fixed here —
    // ~keep a `static &str` is a compile-time constant and nothing in build.rs knows where
    // ~keep the artifact will end up — so it is emitted as a documented last-resort
    // ~keep fallback and the runtime search order is `registry.rs`'s responsibility.
    for line in LIBS_DIR_DOC {
        writeln!(f, "{line}").unwrap();
    }
    writeln!(f, "#[allow(unused)]").unwrap();
    writeln!(
        f,
        "pub(crate) static LIBS_DIR: &str = {:?};",
        libs_dir.display().to_string()
    )
    .unwrap();
    writeln!(f).unwrap();
}

fn write_definition_tables(f: &mut fs::File, definitions: &BTreeMap<String, LanguageDefinition>) {
    // ~keep Download/runtime paths need C symbols for all definitions, not just compiled languages.
    writeln!(
        f,
        "#[allow(unused)]\npub(crate) static C_SYMBOL_OVERRIDES: &[(&str, &str)] = &["
    )
    .unwrap();
    for (name, def) in definitions.iter() {
        if let Some(c_sym) = &def.c_symbol {
            writeln!(f, "    (\"{name}\", \"{c_sym}\"),").unwrap();
        }
    }
    writeln!(f, "];").unwrap();
    writeln!(f).unwrap();

    // ~keep This is the canonical known-language list, independent of static or dynamic compilation.
    // ~keep Download callers use it to probe a language before triggering on-demand download.
    writeln!(f, "#[allow(unused)]\npub(crate) static KNOWN_LANGUAGES: &[&str] = &[").unwrap();
    for name in definitions.keys() {
        writeln!(f, "    \"{name}\",").unwrap();
    }
    writeln!(f, "];").unwrap();
    writeln!(f).unwrap();

    let mut aliases: BTreeMap<&str, &str> = BTreeMap::new();
    for (name, definition) in definitions {
        for alias in &definition.aliases {
            assert!(
                !definitions.contains_key(alias.as_str()),
                "Alias '{alias}' for language '{name}' is also a language name; an alias must not shadow a grammar"
            );
            if let Some(existing) = aliases.insert(alias.as_str(), name.as_str()) {
                panic!("Alias '{alias}' is declared by both '{existing}' and '{name}'");
            }
        }
    }
    writeln!(
        f,
        "#[allow(unused)]\npub(crate) static LANGUAGE_ALIASES: &[(&str, &str)] = &["
    )
    .unwrap();
    for (alias, name) in aliases {
        writeln!(f, "    (\"{alias}\", \"{name}\"),").unwrap();
    }
    writeln!(f, "];").unwrap();
}

pub(crate) fn generate_registry(
    static_langs: &[String],
    dynamic_langs: &[String],
    definitions: &BTreeMap<String, LanguageDefinition>,
    grammar_lock: &GrammarLockFile,
    libs_dir: &Path,
    out_dir: &Path,
) {
    let path = out_dir.join("registry_generated.rs");
    let mut f = fs::File::create(&path).expect("Failed to create registry_generated.rs");

    writeln!(f, "// Auto-generated by build.rs — do not edit").unwrap();
    writeln!(
        f,
        "// This file is include!()'d into registry.rs which imports tree_sitter::Language"
    )
    .unwrap();
    writeln!(f).unwrap();

    write_static_languages(&mut f, static_langs, definitions);
    write_dynamic_language_names(&mut f, dynamic_langs);
    write_libs_dir(&mut f, libs_dir);
    write_definition_tables(&mut f, definitions);
    write_language_meta(&mut f, definitions, grammar_lock);
}

fn write_language_meta(
    f: &mut fs::File,
    definitions: &BTreeMap<String, LanguageDefinition>,
    grammar_lock: &GrammarLockFile,
) {
    if grammar_lock.languages.len() != definitions.len() {
        panic!(
            "grammars.lock.json describes {} language(s) but language_definitions.json describes {}; regenerate the lock",
            grammar_lock.languages.len(),
            definitions.len()
        );
    }

    writeln!(
        f,
        "// Grammar identity compiled in from sources/grammars.lock.json. Never computed at load time."
    )
    .unwrap();
    writeln!(f, "#[allow(unused)]").unwrap();
    writeln!(f, "pub(crate) static LANGUAGE_META: &[LanguageMeta] = &[").unwrap();
    for language in definitions.keys() {
        let language_lock = grammar_lock
            .languages
            .get(language)
            .unwrap_or_else(|| panic!("grammars.lock.json has no language entry for '{language}'"));
        let grammar = grammar_lock.grammars.get(&language_lock.grammar).unwrap_or_else(|| {
            panic!(
                "grammars.lock.json references unknown grammar '{}'",
                language_lock.grammar
            )
        });
        writeln!(f, "    LanguageMeta {{").unwrap();
        writeln!(f, "        language: {language:?},").unwrap();
        writeln!(f, "        grammar_id: {:?},", language_lock.grammar).unwrap();
        writeln!(f, "        source_hash: {:?},", grammar.source_hash).unwrap();
        writeln!(f, "        queries_hash: {:?},", language_lock.queries_hash).unwrap();
        writeln!(f, "        repo: {},", rust_option(&grammar.repo)).unwrap();
        writeln!(f, "        rev: {},", rust_option(&grammar.rev)).unwrap();
        writeln!(f, "        directory: {},", rust_option(&grammar.directory)).unwrap();
        writeln!(f, "        license: Some({:?}),", grammar.license).unwrap();
        writeln!(f, "        abi: {},", grammar.abi).unwrap();
        writeln!(f, "    }},").unwrap();
    }
    writeln!(f, "];").unwrap();
}

fn rust_option(value: &Option<String>) -> String {
    value
        .as_ref()
        .map_or_else(|| "None".to_string(), |value| format!("Some({value:?})"))
}

fn validate_extension(lang_name: &str, ext: &str) {
    if ext.is_empty() {
        panic!("Empty extension for language '{lang_name}' in language_definitions.json");
    }
    if !ext.is_ascii() {
        panic!("Non-ASCII extension '{ext}' for language '{lang_name}' in language_definitions.json");
    }
    if ext != ext.to_ascii_lowercase() {
        panic!("Extension '{ext}' for language '{lang_name}' must be lowercase in language_definitions.json");
    }
    if ext.contains('.') {
        panic!(
            "Extension '{ext}' for language '{lang_name}' must not contain dots (use 'py' not '.py') in language_definitions.json"
        );
    }
    if !ext.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        panic!(
            "Extension '{ext}' for language '{lang_name}' contains invalid characters in language_definitions.json. Only alphanumeric and underscore allowed."
        );
    }
}

fn collect_extension_map(definitions: &BTreeMap<String, LanguageDefinition>) -> BTreeMap<String, String> {
    let mut ext_to_lang: BTreeMap<String, String> = BTreeMap::new();

    for (lang_name, def) in definitions {
        for ext in &def.extensions {
            validate_extension(lang_name, ext);
            if let Some(existing) = ext_to_lang.get(ext) {
                panic!(
                    "Duplicate extension '{ext}' in language_definitions.json: mapped to both '{existing}' and '{lang_name}'"
                );
            }
            ext_to_lang.insert(ext.clone(), lang_name.clone());
        }
    }
    ext_to_lang
}

fn write_extension_lookup(ext_to_lang: &BTreeMap<String, String>, out_dir: &Path) {
    let mut lang_to_exts: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (ext, lang) in ext_to_lang {
        lang_to_exts.entry(lang.as_str()).or_default().push(ext.as_str());
    }

    let path = out_dir.join("extensions_generated.rs");
    let mut f = fs::File::create(&path).expect("Failed to create extensions_generated.rs");

    writeln!(
        f,
        "// Auto-generated by build.rs from sources/language_definitions.json — do not edit"
    )
    .unwrap();
    writeln!(f, "{{").unwrap();
    writeln!(f, "    let mut buf = [0u8; 32];").unwrap();
    writeln!(f, "    let ext_lower = if ext.len() <= buf.len() && ext.is_ascii() {{").unwrap();
    writeln!(f, "        for (i, b) in ext.bytes().enumerate() {{").unwrap();
    writeln!(f, "            buf[i] = b.to_ascii_lowercase();").unwrap();
    writeln!(f, "        }}").unwrap();
    writeln!(f, "        match std::str::from_utf8(&buf[..ext.len()]) {{").unwrap();
    writeln!(f, "            Ok(s) => s,").unwrap();
    writeln!(f, "            Err(_) => return None,").unwrap();
    writeln!(f, "        }}").unwrap();
    writeln!(f, "    }} else {{").unwrap();
    writeln!(f, "        return None;").unwrap();
    writeln!(f, "    }};").unwrap();
    writeln!(f).unwrap();
    writeln!(f, "    match ext_lower {{").unwrap();

    for (lang, exts) in &lang_to_exts {
        let patterns: Vec<String> = exts.iter().map(|e| format!("\"{e}\"")).collect();
        writeln!(f, "        {} => Some(\"{lang}\"),", patterns.join(" | ")).unwrap();
    }

    writeln!(f, "        _ => None,").unwrap();
    writeln!(f, "    }}").unwrap();
    writeln!(f, "}}").unwrap();
}

fn collect_ambiguities(definitions: &BTreeMap<String, LanguageDefinition>) -> BTreeMap<String, (String, Vec<String>)> {
    let mut ambiguities: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    for (lang_name, def) in definitions {
        for (ext, alternatives) in &def.ambiguous {
            if !def.extensions.contains(ext) {
                panic!("Ambiguous extension '{ext}' for language '{lang_name}' is not in its extensions list");
            }
            for alt in alternatives {
                if !definitions.contains_key(alt) {
                    panic!(
                        "Ambiguous alternative '{alt}' for extension '{ext}' (language '{lang_name}') does not exist in language_definitions.json"
                    );
                }
            }
            ambiguities.insert(ext.clone(), (lang_name.clone(), alternatives.clone()));
        }
    }
    ambiguities
}

fn write_ambiguity_lookup(ambiguities: &BTreeMap<String, (String, Vec<String>)>, out_dir: &Path) {
    let ambig_path = out_dir.join("ambiguities_generated.rs");
    let mut af = fs::File::create(&ambig_path).expect("Failed to create ambiguities_generated.rs");

    writeln!(
        af,
        "// Auto-generated by build.rs from sources/language_definitions.json — do not edit"
    )
    .unwrap();
    writeln!(af, "match ext_lower {{").unwrap();
    for (ext, (assigned, alternatives)) in ambiguities {
        let alt_strs: Vec<String> = alternatives.iter().map(|a| format!("\"{a}\"")).collect();
        writeln!(
            af,
            "    \"{ext}\" => Some((\"{assigned}\", &[{}])),",
            alt_strs.join(", ")
        )
        .unwrap();
    }
    writeln!(af, "    _ => None,").unwrap();
    writeln!(af, "}}").unwrap();
}

/// Generate extension-to-language lookup code from language_definitions.json.
///
/// Reads extensions from the JSON definitions and generates a match expression
/// that maps file extensions to language names. Validates strictly:
/// - No duplicate extensions across languages
/// - Extensions must be ASCII, lowercase, non-empty
/// - Extensions must not contain dots, whitespace, or special characters
pub(crate) fn generate_extensions_lookup(definitions: &BTreeMap<String, LanguageDefinition>, out_dir: &Path) {
    let ext_to_lang = collect_extension_map(definitions);
    write_extension_lookup(&ext_to_lang, out_dir);
    let ambiguities = collect_ambiguities(definitions);
    write_ambiguity_lookup(&ambiguities, out_dir);
}

const QUERY_KINDS: [(&str, &str); 6] = [
    ("get_highlights_query_impl", "highlights.scm"),
    ("get_injections_query_impl", "injections.scm"),
    ("get_locals_query_impl", "locals.scm"),
    ("get_tags_query_impl", "tags.scm"),
    ("get_indents_query_impl", "indents.scm"),
    ("get_folds_query_impl", "folds.scm"),
];

fn find_overlays_dir() -> PathBuf {
    // ~keep Resolve project root for `query-overlays`, which is a sibling of `crates/`.
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    // ~keep Walk up to the directory containing `query-overlays` or `sources/language_definitions.json`.
    let mut candidate = manifest_dir.as_path();
    loop {
        if candidate.join("query-overlays").exists() || candidate.join("sources/language_definitions.json").exists() {
            break;
        }
        match candidate.parent() {
            Some(p) => candidate = p,
            None => {
                candidate = &manifest_dir;
                break;
            }
        }
    }
    candidate.join("query-overlays")
}

fn effective_query_path(overlays_dir: &Path, parsers_dir: &Path, lang: &str, file: &str) -> Option<PathBuf> {
    // ~keep Query overlay files intentionally win over vendored query files.
    let overlay = overlays_dir.join(lang).join(file);
    if overlay.exists() {
        return Some(overlay);
    }
    let vendored = parsers_dir.join(lang).join("queries").join(file);
    if vendored.exists() {
        return Some(vendored);
    }
    None
}

// ~keep Embed query contents instead of include_str! because packaged crates break parser-relative paths.
fn write_query_fn(
    f: &mut fs::File,
    overlays_dir: &Path,
    parsers_dir: &Path,
    name: &str,
    langs: &[String],
    query_file: &str,
) {
    writeln!(f, "pub(crate) fn {name}(lang: &str) -> Option<&'static str> {{").unwrap();
    if langs.is_empty() {
        writeln!(f, "    let _ = lang;").unwrap();
        writeln!(f, "    None").unwrap();
    } else {
        writeln!(f, "    match lang {{").unwrap();
        for lang in langs {
            let query_path = effective_query_path(overlays_dir, parsers_dir, lang, query_file)
                .unwrap_or_else(|| panic!("query file {query_file} for {lang} disappeared between scan and codegen"));
            let contents = fs::read_to_string(&query_path)
                .unwrap_or_else(|e| panic!("Failed to read {}: {e}", query_path.display()));
            let escaped = contents
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\r', "")
                .replace('\n', "\\n");
            writeln!(f, "        \"{lang}\" => Some(\"{escaped}\"),",).unwrap();
        }
        writeln!(f, "        _ => None,").unwrap();
        writeln!(f, "    }}").unwrap();
    }
    writeln!(f, "}}").unwrap();
    writeln!(f).unwrap();
}

/// Generate bundled highlight/injection/locals/tags/indents/folds query functions from
/// parsers/{lang}/queries/*.scm.
///
/// Scans the parsers directory for query files and generates a Rust source file with six
/// match functions: `get_highlights_query_impl`, `get_injections_query_impl`,
/// `get_locals_query_impl`, `get_tags_query_impl`, `get_indents_query_impl`, and
/// `get_folds_query_impl`. Only languages that actually have the relevant .scm file on disk
/// at build time are included.
///
/// Query overlay files in `query-overlays/{lang}/{file}` (relative to the project root) take
/// precedence over the vendored `parsers/{lang}/queries/{file}` files. This allows adding or
/// replacing queries for upstream grammars without modifying the gitignored `parsers/` tree.
pub(crate) fn generate_queries_registry(
    definitions: &BTreeMap<String, LanguageDefinition>,
    parsers_dir: &Path,
    out_dir: &Path,
) {
    let path = out_dir.join("queries_generated.rs");
    let mut f = fs::File::create(&path).expect("Failed to create queries_generated.rs");

    writeln!(f, "// Auto-generated by build.rs — do not edit").unwrap();
    writeln!(f).unwrap();

    let overlays_dir = find_overlays_dir();

    let mut langs_by_kind: Vec<Vec<String>> = vec![Vec::new(); QUERY_KINDS.len()];
    for lang in definitions.keys() {
        for (langs, (_, query_file)) in langs_by_kind.iter_mut().zip(QUERY_KINDS) {
            if let Some(p) = effective_query_path(&overlays_dir, parsers_dir, lang, query_file) {
                langs.push(lang.clone());
                if !p.starts_with(out_dir) {
                    println!("cargo:rerun-if-changed={}", p.display());
                }
            }
        }
    }

    // ~keep Rerun on overlay directory changes so newly added overlay files rebuild immediately.
    if overlays_dir.exists() {
        println!("cargo:rerun-if-changed={}", overlays_dir.display());
    }

    for (langs, (name, query_file)) in langs_by_kind.iter().zip(QUERY_KINDS) {
        write_query_fn(&mut f, &overlays_dir, parsers_dir, name, langs, query_file);
    }
}

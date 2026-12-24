//! Maintainer tasks for the generated grammar registry.
//!
//! This crate is not published. It shares the build script's MSVC substitutions so the
//! lock hashes exactly the source the build compiles.

// ~keep This is a maintainer command-line tool; stdout/stderr are its output channel.
#![allow(clippy::print_stdout, clippy::print_stderr)]

// ~keep The build-support modules are included for their MSVC substitutions; their
// ~keep other entry points are intentionally unused here.
#[allow(dead_code)]
#[path = "../../ts-pack-core/build_support/definitions.rs"]
mod definitions;
#[allow(dead_code)]
#[path = "../../ts-pack-core/build_support/patches.rs"]
mod patches;

mod bundle_hashes;
mod catalog;
mod hash;
mod lock;
mod manifest;
mod project;
mod removed;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "ts-pack-xtask", about = "Generate and verify the grammar lock")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Generate or verify sources/grammars.lock.json.
    Lock {
        /// Rewrite the lock instead of checking it.
        #[arg(long)]
        update: bool,
    },
    /// Generate or verify the published catalog.
    Catalog {
        /// Rewrite the catalog instead of checking it.
        #[arg(long)]
        update: bool,
        /// Release asset the catalog's provenance attestation covers (its digest is recorded).
        #[arg(long)]
        attestation_subject: Option<PathBuf>,
    },
    /// Print the lock algorithm's source/query hashes for a grammar tree.
    Hash {
        /// Root of the grammar checkout (the directory holding `src/` and `queries/`).
        #[arg(long)]
        directory: PathBuf,
        /// Language id used for a query overlay lookup.
        #[arg(long)]
        language: String,
        /// Optional overlay directory (submissions have none).
        #[arg(long)]
        overlays: Option<PathBuf>,
    },
    /// Load a compiled grammar and parse a fixture, for the submission verifier.
    Smoke {
        /// Shared library built from the submitted grammar.
        #[arg(long)]
        library: PathBuf,
        /// Exported language function, e.g. tree_sitter_example.
        #[arg(long)]
        symbol: String,
        /// Input file to parse.
        #[arg(long)]
        fixture: PathBuf,
    },
    /// Generate or verify the embedded parser-bundle hash table.
    BundleHashes {
        /// The release `parsers.json` to read (required with `--update`, optional with `--check`).
        #[arg(long)]
        manifest: Option<PathBuf>,
        /// Rewrite `crates/ts-pack-core/bundle-hashes.json` instead of checking it.
        #[arg(long)]
        update: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Lock { update } => {
            let root = project::find_project_root()?;
            let manifest = manifest::load(&root.join("sources/language_definitions.json"))?;
            let generated = lock::generate(&root, &manifest)?;
            if update {
                lock::write(&root, &generated)?;
                println!(
                    "wrote sources/grammars.lock.json: {} language(s), {} grammar(s)",
                    generated.languages.len(),
                    generated.grammars.len()
                );
            } else {
                lock::check(&root, &generated)?;
                println!(
                    "lock is current: {} language(s), {} grammar(s)",
                    generated.languages.len(),
                    generated.grammars.len()
                );
            }
        }
        Command::Catalog {
            update,
            attestation_subject,
        } => {
            let root = project::find_project_root()?;
            let manifest = manifest::load(&root.join("sources/language_definitions.json"))?;
            let lock = lock::load(&root)?;
            let attestation = attestation_subject
                .map(|path| catalog::attestation(&path))
                .transpose()?;
            let generated = catalog::build(&root, &manifest, &lock, attestation)?;
            let files = catalog::render(&generated)?;
            if update {
                catalog::write(&root, &files)?;
                println!(
                    "wrote catalog: {} language(s), {} grammar(s), {} file(s)",
                    generated.languages.len(),
                    generated.grammars.len(),
                    files.len()
                );
            } else {
                catalog::check(&root, &files)?;
                println!(
                    "catalog is current: {} language(s), {} grammar(s)",
                    generated.languages.len(),
                    generated.grammars.len()
                );
            }
        }
        Command::BundleHashes { manifest, update } => run_bundle_hashes(manifest, update)?,
        Command::Hash {
            directory,
            language,
            overlays,
        } => run_hash(&directory, &language, overlays.as_deref())?,
        Command::Smoke {
            library,
            symbol,
            fixture,
        } => run_smoke(&library, &symbol, &fixture)?,
    }
    Ok(())
}

fn run_bundle_hashes(manifest: Option<PathBuf>, update: bool) -> Result<()> {
    let root = project::find_project_root()?;
    let path = root.join(bundle_hashes::TABLE_PATH);
    let version = bundle_hashes::crate_version(&root)?;

    if update {
        let manifest = manifest.context("--update requires --manifest <parsers.json>")?;
        let table = bundle_hashes::from_manifest(&manifest)?;
        if table.version != version {
            anyhow::bail!(
                "{} describes version {}, but the workspace is {}; generate the table from the release \
                 assets of the version being published",
                manifest.display(),
                table.version,
                version
            );
        }
        bundle_hashes::write(&path, &table)?;
        println!(
            "wrote {}: version {}, {} platform(s)",
            bundle_hashes::TABLE_PATH,
            table.version,
            table.platforms.len()
        );
        return Ok(());
    }

    let table = bundle_hashes::load(&path)?;
    bundle_hashes::validate(&table, &version)?;
    match manifest {
        Some(manifest) => {
            let generated = bundle_hashes::from_manifest(&manifest)?;
            bundle_hashes::check_current(&generated, &path)?;
            println!(
                "bundle hashes are current: version {}, {} platform(s)",
                generated.version,
                generated.platforms.len()
            );
        }
        None => println!(
            "bundle hashes are valid: version {}, {} platform(s)",
            table.version,
            table.platforms.len()
        ),
    }
    Ok(())
}

#[allow(unsafe_code)]
fn run_smoke(library: &Path, symbol: &str, fixture: &Path) -> Result<()> {
    let source = std::fs::read(fixture).with_context(|| format!("read {}", fixture.display()))?;

    // SAFETY: the verifier compiled this library from the submitted grammar in the same
    // process tree; it is kept alive for the duration of the parse.
    let library =
        unsafe { libloading::Library::new(library) }.with_context(|| format!("load {}", library.display()))?;
    let function: libloading::Symbol<unsafe extern "C" fn() -> *const tree_sitter::ffi::TSLanguage> =
        unsafe { library.get(symbol.as_bytes()) }
            .with_context(|| format!("resolve {symbol} in the submitted library"))?;
    // SAFETY: the grammar exports `tree_sitter_<name>()` returning its language pointer.
    let pointer = unsafe { function() };
    if pointer.is_null() {
        anyhow::bail!("{symbol} returned a null language pointer");
    }
    // SAFETY: a non-null pointer from the grammar's own constructor is a valid TSLanguage.
    let language = unsafe { tree_sitter::Language::from_raw(pointer) };

    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&language)
        .map_err(|error| anyhow::anyhow!("the linked runtime rejected the grammar: {error}"))?;
    let tree = parser
        .parse(&source, None)
        .ok_or_else(|| anyhow::anyhow!("the grammar returned no tree"))?;
    let root = tree.root_node();
    anyhow::ensure!(
        !root.has_error(),
        "the grammar produced a tree with errors for {} (root kind {})",
        fixture.display(),
        root.kind()
    );
    println!(
        "smoke ok: parsed {} byte(s) from {} with root kind '{}'",
        source.len(),
        fixture.display(),
        root.kind()
    );
    Ok(())
}

fn run_hash(directory: &Path, language: &str, overlays: Option<&Path>) -> Result<()> {
    let overlays = overlays.unwrap_or_else(|| Path::new("/nonexistent/query-overlays"));
    let source_hash = crate::hash::hash_source_files(directory)?;
    let queries_hash = crate::hash::hash_query_files(directory, overlays, language)?;
    let abi = lock::abi_from_parser(directory)
        .with_context(|| format!("{} has no LANGUAGE_VERSION in src/parser.c", directory.display()))?;
    println!(
        "{}",
        serde_json::json!({
            "source_hash": source_hash,
            "queries_hash": queries_hash,
            "abi": abi,
        })
    );
    Ok(())
}

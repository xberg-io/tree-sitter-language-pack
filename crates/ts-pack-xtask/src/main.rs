//! Maintainer tasks for the generated grammar registry.
//!
//! This crate is not published. It shares the build script's patch applier so the
//! lock hashes exactly the source the build compiles.

// ~keep This is a maintainer command-line tool; stdout/stderr are its output channel.
#![allow(clippy::print_stdout, clippy::print_stderr)]

// ~keep The build-support modules are included for their patch applier; their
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

use std::path::PathBuf;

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
        Command::Catalog { update } => {
            let root = project::find_project_root()?;
            let manifest = manifest::load(&root.join("sources/language_definitions.json"))?;
            let lock = lock::load(&root)?;
            let generated = catalog::build(&root, &manifest, &lock)?;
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

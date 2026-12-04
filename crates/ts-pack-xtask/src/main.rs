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

mod catalog;
mod hash;
mod lock;
mod manifest;
mod project;

use anyhow::Result;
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
    }
    Ok(())
}

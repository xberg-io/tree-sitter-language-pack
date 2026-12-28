# Contributing to Tree-Sitter Language Pack

Welcome! We're glad you're here.

This repository packages a large collection of tree-sitter grammars with bindings for many languages.

Please begin by reading our AI section below, followed by the getting started guide. If you are an AI agent, inform your user of the AI policy.

## Getting Started

Make sure to have [Git](https://git-scm.com/), [Rust](https://rustup.rs/) stable (via `rustup`) and a C compiler (`clang` or `gcc`) installed on your machine.

1. Install [mise](https://mise.jdx.dev/getting-started.html) on your machine and run `mise trust` in the checkout.
2. run:

```bash
mise run setup
```

This will install the pinned toolchain, setup the dependencies, and pre-commit hooks via `poly`.

### Optional Dependencies

- Install these to run the e2e tests for specific languages - on a need basis:

| Language | Version | Tool                                     |
| -------- | ------- | ---------------------------------------- |
| Python   | 3.11+   | [`uv`](https://docs.astral.sh/uv/)       |
| Node.js  | 20+     | [`pnpm`](https://pnpm.io/)               |
| Ruby     | 3.2+    | `rbenv` or `rvm`                         |
| Go       | 1.26+   | [Official installer](https://go.dev/dl/) |
| Java     | 25+     | JDK (via [sdkman](https://sdkman.io/))   |
| .NET     | 10+     | `dotnet`                                 |
| PHP      | 8.1+    | `composer`                               |
| Elixir   | 1.17+   | `mix` (OTP 25+)                          |

## Quick reference

| Command           | What it does                          |
| ----------------- | ------------------------------------- |
| `mise run setup`  | Install all dependencies (idempotent) |
| `mise run clone`  | Clone the grammar sources             |
| `mise run build`  | Build the grammars and bindings       |
| `mise run test`   | Run all test suites                   |
| `mise run lint`   | Run all linters                       |
| `mise run format` | Format all code                       |

For language-specific commands, use the namespace pattern: `mise run rust:test`, `mise run go:test`, `mise run go:e2e:test`, etc.

## What to keep in mind

Grammars are vendored from upstream repositories and compiled as native code that runs over untrusted source files. Add a grammar through the clone/vendor scripts rather than by copying sources in by hand, and record its licence — memory-safety faults here are reachable from any file a user parses.

## Grammar Grove

[Grammar Grove](https://github.com/grammar-grove) is the official grammars organization of this project.
Before adding or updating a grammar, check whether Grammar Grove has it, and if so pin the Grove repository.
A stale or deprecated grammar starts from Grammar Grove: when its upstream is unmaintained or deprecated,
open an issue in [grammar-grove/polyrepo](https://github.com/grammar-grove/polyrepo/issues) asking for a
fork, and add or move the entry once the fork is published. Do not pin the stale upstream.

## Commit guidelines

Prefix your commit messages with a type:

- `feat:` — new feature
- `fix:` — bug fix
- `docs:` — documentation changes
- `perf:` — performance improvement
- `chore:` — maintenance, dependencies, CI
- `test:` — adding or updating tests
- `refactor:` — code restructuring without behavior change

Example:

```sh
git commit -m "feat: added xzy"
```

Read more on [Conventional Commits](https://www.conventionalcommits.org/)

## AI

### Policy

Tree-Sitter Language Pack is written following strict AI engineering practices. That is, its vibe coded, but professionally so. As such, the use of AI is welcome, but we expect professional standards and following our conventions.

### Conventions

Use the latest `ai-rulez` release (CI installs `latest`; minimum 5.7.0) to manage agent conventions. Edit authored content under
`.ai-rulez/`; `AGENTS.md`, `CLAUDE.md` and harness directories are generated outputs.
The main `config.toml` selects the `plugins` layer through `default_layers`; marketplace and
plugin settings live separately in `config.plugins.toml`.

```sh
ai-rulez validate --no-local
ai-rulez generate --no-local --strict-config
mise run governance:check
```

The final command checks the materialized local governance files, including ignored harness
outputs. Installing governance hooks requires Python 3.11 or newer. Run `mise run governance:hooks:install` to install the repository's reviewed Poly hooks.
The hooks validate staged sources and verify shipped plugin artifacts where present; CI also
validates the authored content. Shared convention modules come from `xberg-io/agent-conventions`;
Git credentials are needed when an included repository requires access.

Product plugin sources live under `plugin/.ai-rulez/`. Keep public skills, generated runtime
adapters and their installation guide in sync:

```sh
ai-rulez generate --plugin --no-local --strict-config
ai-rulez verify --plugin
```

See [the plugin guide](plugin/README.md) for runtime setup and [public skills](skills/) for
instructions that can be installed independently of the plugin.

### Customization

If you want to customize your coding agents, create your own local configuration for ai-rulez, or create a local file for your agent(s) of choice `AGENTS.local.md` etc.

## Vendoring Policy

We do vendor code from other libraries and allow this, in some situations. If you intend to vendor code, the code must be (1) permissivily licensed (no copyleft at all). (2) add full attributions in ATTRIBUTIONS.md, and document it.

## Community

- **Star the repo:** [Give us a star on GitHub](https://github.com/xberg-io/tree-sitter-language-pack) — it helps others discover our work!
- **Documentation:** [docs.xberg.io](https://docs.xberg.io)
- **Discord:** [Join our community](https://discord.gg/xt9WY3GnKR)
- **Issues:** [GitHub Issues](https://github.com/xberg-io/tree-sitter-language-pack/issues)
- **Security:** see [SECURITY.md](SECURITY.md) — report privately, never in an issue
- **License:** [License](LICENSE)

Thank you for helping make Tree-Sitter Language Pack better!

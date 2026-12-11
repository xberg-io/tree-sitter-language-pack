---
description: Use when parsing source, extracting code structure, or detecting a language through the tree-sitter-language-pack MCP server's tools, rather than shelling out to the ts-pack CLI. Covers the tool surface, the auto-installing launcher, and when MCP beats the CLI or SDK.
name: tree-sitter-language-pack-using-the-mcp-server
---

<!--
AI-RULEZ :: GENERATED FILE — DO NOT EDIT
Content-Hash: blake3:b658cd3a2823b6fbe772c13ea4e37c11da49ea6641f8f1ac293b95fbc8143ff2
Source-Hash: blake3:17ee4e09030420dc748d4b07dab81ec20b5bc03c80d70a8aefa370436a6f9b36
Schema-Version: v1
-->

# Using the MCP Server

The `tree-sitter-language-pack` MCP server exposes `ts-pack`'s parsing and
code-intelligence capabilities as MCP tools, so an MCP-compatible client (Claude
Code, Claude Desktop) can parse source, extract structure, and detect languages
directly, with no CLI invocation or glue code.

## Standalone skill installation

Installing this skill alone does not register an MCP server or include the plugin launcher.
Install the CLI (for example, `brew install xberg-io/tap/ts-pack`), then configure your MCP client with
`ts-pack mcp` as its stdio command. The full product plugin supplies registration where
the runtime supports MCP.

## How it runs in this plugin

The plugin auto-registers the server. Its command is the bundled launcher
`scripts/mcp-launch.sh`, which execs `ts-pack mcp`. On first run the launcher
resolves a `ts-pack` binary: it reuses one already on `PATH` or cached in the
plugin's `bin/`, provided it is at least the release this plugin ships with,
then runs the exact pinned `@xberg-io/ts-pack-cli` release through `npx` when Node is
available, then downloads that release from GitHub. Homebrew is used only when you
select it. Override the channel with `TS_PACK_LAUNCHER=auto|npx|brew|download`.

The `mcp` subcommand ships in a recent release of the tool. If an older
`ts-pack` is already on `PATH`, it may not expose `mcp` yet — upgrade the binary
(`brew upgrade`, re-download, or rebuild) to pick it up.

To run it manually:

```bash
ts-pack mcp        # for Claude Code / Claude Desktop (stdio)
```

## The tools

**Parsing and code intelligence:**

- **parse** — syntax tree from `source`; requires an explicit `language`, with
  optional `format` (`sexp` or `json`). It does not detect language from a path —
  use `detect_language` first if you only have a path.
- **process** — code intelligence: structure, imports, exports, comments, docstrings, symbols, diagnostics, chunks. Pass `features` as a list of names, or `all: true` for every feature. With neither, it extracts structure, imports, and exports.
- **detect_language** — identify language by `path` or `content` (those are
  the only two parameters; extension detection is implicit in `path`).

**Language and cache management:**

- **list_languages** — available, downloaded, or manifest languages; optional filter by name.
- **info** — show language availability and cache status.
- **language_source** — embedded grammar identity (grammar id, hashes, repo, rev, license).
- **download** — prefetch parsers: specific languages, language groups, all, or fresh updates. Gated behind `--allow-mutations`.
- **cache_dir** — return the cache directory path.
- **clean_cache** — remove all cached parsers. Gated behind `--allow-mutations`.

## Resources

- `ts-pack://languages` — catalog of all known languages.
- `ts-pack://languages/downloaded` — currently cached languages.
- `ts-pack://language/{name}` — per-language metadata template.

## Prompt and completions

- **analyze-code** — code-analysis prompt (args: `language`, optional `focus`).
- **Language-name autocomplete** — available language names in completions.

## When to prefer MCP over the CLI or SDK

- **Prefer MCP** inside an agent session: the agent calls parsing directly as a
  tool, with no shell-out and no process management.
- **Prefer the CLI** for one-shot parsing/extraction and shell/CI pipelines.
- **Prefer the SDK** when embedding parsing in application code or running custom
  tree-sitter queries.

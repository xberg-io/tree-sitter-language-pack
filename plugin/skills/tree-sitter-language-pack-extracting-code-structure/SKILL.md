---
description: Use when the user wants structured code metadata from a source file — functions, classes, imports, exports, symbols, docstrings, comments, or syntax diagnostics. Covers `ts-pack process` feature flags, the JSON result shape, and the default feature set.
name: tree-sitter-language-pack-extracting-code-structure
---

<!--
AI-RULEZ :: GENERATED FILE — DO NOT EDIT
Content-Hash: blake3:43904bfdc4fef8abea9e3594e6619661e26a271039c7b2f362ec88ac701a8900
Source-Hash: blake3:1e68fd6b6fdcec24e69908f64a932ab114dd20744def9884497e804860afa997
Schema-Version: v1
-->

# Extracting code structure

`ts-pack process <file>` runs the code-intelligence pipeline over a source
file and prints JSON. Use it when the user wants _structured metadata_ —
"list the functions", "what does this file import", "find the exported
symbols", "pull the docstrings" — rather than a raw syntax tree.

## Quick recipe

```bash
# Default features: structure + imports + exports
ts-pack process src/app.ts

# Pick features explicitly (only what you ask for is computed)
ts-pack process src/app.ts --features structure,imports,symbols,docstrings

# Everything
ts-pack process src/app.ts --all
```

When neither `--features` nor `--all` is given, `process` defaults to
structure, imports, and exports. Passing `--features` replaces that default
set, so list every feature you want. `--chunk-size` and `--language` are
modifiers, not features: they do not change the default set (e.g.
`--chunk-size 500` alone still emits structure+imports+exports and adds
chunks).

## Feature flags

| Flag                         | Extracts                                                                 |
| ---------------------------- | ------------------------------------------------------------------------ |
| `--features structure`       | Functions, classes, methods, modules (spans, nesting, visibility).       |
| `--features imports`         | Import statements and their sources.                                     |
| `--features exports`         | Exported symbols and their kinds.                                        |
| `--features comments`        | Inline and block comments.                                               |
| `--features docstrings`      | Docstrings attached to definitions.                                      |
| `--features symbols`         | All identifiers (for search/indexing).                                   |
| `--features diagnostics`     | Syntax errors and error nodes with positions.                            |
| `--features data_extraction` | Hierarchical key/value tree for data-format files.                       |
| `--all`                      | Enable every feature above.                                              |
| `--chunk-size <bytes>`       | Syntax-aware chunks — see `tree-sitter-language-pack-chunking-for-llms`. |
| `--language <name>` (`-l`)   | Override language (auto-detected from extension otherwise).              |

`--features` takes a comma-separated list; the same names work in every
binding's `ProcessConfig.features`.

## Result shape

`process` always prints JSON. Top-level keys:

```json
{
  "language": "python",
  "metrics": {
    "total_lines": 0,
    "code_lines": 0,
    "comment_lines": 0,
    "blank_lines": 0,
    "total_bytes": 0,
    "node_count": 0,
    "error_count": 0,
    "max_depth": 0
  },
  "structure": [],
  "imports": [],
  "exports": [],
  "comments": [],
  "docstrings": [],
  "symbols": [],
  "diagnostics": [],
  "chunks": []
}
```

`metrics` is populated whenever any processing runs. `chunks` appears only
when `--chunk-size` is set. Empty collections are omitted from the JSON
(the `skip_serializing_if` wire contract), so absent keys mean "nothing
found", not an error.

### Structure items

Each `structure` entry has `kind` (a capitalized string —
`"Function"`, `"Class"`, `"Method"`, `"Module"`, `"Struct"`, `"Trait"`,
…; language-specific kinds serialize as `{"Other": "<kind>"}`), `name`,
`visibility`, and a nested `span` object with `start_byte`/`end_byte` and
**zero-indexed** `start_line`/`start_column`/`end_line`/`end_column`.
Nesting is expressed via `children` (e.g. methods inside a class), not a
`parent` pointer. Optional fields: `decorators`, `doc_comment` (the
attached doc comment), `signature`, and `body_span`.

## Examples

```bash
# Function and class names with line numbers
ts-pack process src/service.py --features structure \
  | jq '.structure[] | {kind, name, line: .span.start_line}'

# Import sources only
ts-pack process src/app.ts --features imports \
  | jq '.imports[].source'

# Syntax error count (also available via metrics.error_count)
ts-pack process broken.go --features diagnostics \
  | jq '.diagnostics | length'

# Build a symbol index across a tree of files
for f in $(git ls-files '*.rs'); do
  ts-pack process "$f" --features symbols | jq -c --arg f "$f" '{file: $f, symbols: .symbols}'
done
```

## SDK equivalent

```python
from tree_sitter_language_pack import Feature, Pack, ProcessConfig

# features = None means structure + imports + exports; list them to be explicit.
config = ProcessConfig(
    language="python",
    features=[Feature.STRUCTURE, Feature.SYMBOLS, Feature.DOCSTRINGS],
)
result = Pack.new().process(source_code, config)
for item in result.structure:                 # ProcessResult is an object, not a dict
    print(item.kind, item.name, item.span.start_line)
```

The SDK also exposes the parsed tree (`pack.parser(...)` → `Parser`/`Tree`/
`Node`) for running your own tree-sitter queries, and the
`Feature.DATA_EXTRACTION` feature that pulls a hierarchical key/value tree from
data-format files (JSON, YAML, TOML, …) into the result's `data` field — neither
is exposed on the CLI.

## When to reach for parse instead

If the user wants the raw syntax tree rather than extracted metadata, use
`ts-pack parse` — see the `tree-sitter-language-pack-parsing-source` skill.

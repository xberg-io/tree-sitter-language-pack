#!/usr/bin/env python3
"""Fail on documentation that no longer matches the packages it describes.

Three checks, each of which fails when it finds nothing to examine:

- every ``[[workspace.sync.text_replacements]]`` rule in ``alef.toml`` matches its file, and rules for the
  hand-written docs leave it unchanged at the current version (alef only warns on a rule that matches nothing);
- major-only version pins name the current major;
- Python blocks in the guides import only names the package exports.
"""

from __future__ import annotations

import ast
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs-site/src/content/docs"
PACKAGE = "tree_sitter_language_pack"

# ~keep (file, pattern, expected number of matches); group 1 is the major version.
MAJOR_PINS = (
    ("docs-site/src/content/docs/getting-started/installation.mdx", r'^tree-sitter-language-pack = "(\d+)"', 1),
    ("docs-site/src/content/docs/getting-started/installation.mdx", r'language_pack"?, "~> (\d+)\.0"', 2),
    (
        "docs-site/src/content/docs/getting-started/installation.mdx",
        r'"xberg-io/tree-sitter-language-pack": "\^(\d+)\.0"',
        1,
    ),
    ("docs-site/src/content/docs/index.mdx", r':tree_sitter_language_pack, "~> (\d+)\.0"', 1),
    ("templates/readme/root.md", r':tree_sitter_language_pack, "~> (\d+)\.0"', 1),
    ("README.md", r':tree_sitter_language_pack, "~> (\d+)\.0"', 1),
    (
        "plugin/.ai-rulez/skills/tree-sitter-language-pack/SKILL.md",
        r'^tree-sitter-language-pack = \{ version = "(\d+)"',
        1,
    ),
    ("skills/tree-sitter-language-pack/SKILL.md", r'^tree-sitter-language-pack = \{ version = "(\d+)"', 1),
)


def sync_rules(version: str) -> list[str]:
    rules = tomllib.loads((ROOT / "alef.toml").read_text(encoding="utf-8"))["workspace"]["sync"]["text_replacements"]
    errors = [] if rules else ["alef.toml declares no sync rules"]
    for rule in rules:
        paths = sorted(ROOT.glob(rule["path"]))
        if not paths:
            errors.append(f"sync rule path matches no file: {rule['path']}")
        for path in paths:
            text = path.read_text(encoding="utf-8")
            search = re.compile(rule["search"])
            if not search.search(text):
                errors.append(f"{rule['path']}: sync rule matches nothing: {rule['search']}")
            elif path.is_relative_to(DOCS):
                replace = rule["replace"].replace("{version}", version).replace("${1}", r"\g<1>")
                if search.sub(replace, text) != text:
                    errors.append(f"{rule['path']}: stale version for sync rule: {rule['search']}")
    return errors


def major_pins(version: str) -> list[str]:
    major = version.partition(".")[0]
    errors = []
    for name, pattern, count in MAJOR_PINS:
        found = re.findall(pattern, (ROOT / name).read_text(encoding="utf-8"), re.MULTILINE)
        if found != [major] * count:
            errors.append(f"{name}: expected {count} pin(s) on major {major}, found {found}: {pattern}")
    return errors


def imported_names(text: str) -> list[str]:
    """Names that the Python blocks in ``text`` import from the package."""
    names = []
    for block in re.findall(r"^[ \t]*```python[^\n]*\n(.*?)^[ \t]*```", text, re.MULTILINE | re.DOTALL):
        for statement in re.findall(rf"^[ \t]*from {PACKAGE} import (\([^)]*\)|[^\n]*)", block, re.MULTILINE):
            listed = re.sub(r"#[^\n]*", "", statement).strip("()")
            names += [item.split()[0] for item in listed.split(",") if item.strip()]
    return names


def guide_imports() -> list[str]:
    init = ast.parse((ROOT / "packages/python" / PACKAGE / "__init__.py").read_text(encoding="utf-8"))
    exported = next(
        set(ast.literal_eval(node.value))
        for node in init.body
        if isinstance(node, ast.Assign) and any(getattr(t, "id", None) == "__all__" for t in node.targets)
    )
    errors = []
    checked = 0
    for path in sorted([*DOCS.rglob("*.md"), *DOCS.rglob("*.mdx")]):
        # ~keep The reference is generated from the API, and the changelog and
        # ~keep migration guides show removed names on purpose.
        if path.is_relative_to(DOCS / "reference") or path.name == "changelog.md" or path.name.startswith("migrating-"):
            continue
        names = imported_names(path.read_text(encoding="utf-8"))
        checked += len(names)
        errors += [
            f"{path.relative_to(ROOT)}: {PACKAGE} does not export {name}" for name in names if name not in exported
        ]
    if not checked:
        errors.append("no Python imports found in the guides")
    return errors


def main() -> int:
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    version = manifest["workspace"]["package"]["version"]
    errors = sync_rules(version) + major_pins(version) + guide_imports()
    for error in errors:
        print(error, file=sys.stderr)
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())

---
status: accepted
date: 2026-12-03
decision-makers: ["Na'aman Hirschfeld"]
amends: ["0006"]
---

# Grammar sources may come from Codeberg and Sourcehut

## Context and Problem Statement

[ADR-0006](0006-grammar-pins-validated-as-commit-shas-on-allowlisted-forges.md) restricts grammar
`repo` URLs to `github.com` and `gitlab.com`, because every value is passed to git verbatim and a forged value could reach an
unexpected host or inject git options. That allowlist also excludes permissively licensed grammars that only
publish on Codeberg (`codeberg.org`) and Sourcehut (`git.sr.ht`), so the pack cannot ship them without a policy change.

## Considered Options

* Keep the two-host allowlist and leave those grammars out
* Extend the allowlist with `codeberg.org` and `git.sr.ht`, keeping the same URL and full-SHA validation

## Decision Outcome

Chosen option: "Extend the allowlist with `codeberg.org` and `git.sr.ht`, keeping the same URL and full-SHA
validation", because the validation is what bounds the trust boundary, not the number of forges: a pinned 40-hex SHA
fetched over HTTPS from a named host is exactly as reproducible on Codeberg or Sourcehut as on GitHub. The alternative
excludes maintained, permissively licensed grammars for no security gain.

`scripts/_vendor_sources.py` gains the two hosts in `ALLOWED_REPO_HOSTS`. The URL pattern keeps requiring exactly
`https://<host>/<owner>/<name>`, with `~` added to the allowed path characters because Sourcehut names repositories
`~user/name`.

### Consequences

* Good, because the pack can ship the permissive Codeberg and Sourcehut grammars it previously had to omit.
* Good, because the trust boundary is unchanged: still HTTPS, a named host, one owner segment and one repository
  segment.
* Bad, because each new forge is another service whose availability can interrupt a vendor refresh or a CI check.
* Bad, because the license gate does not query Codeberg or Sourcehut APIs, so those entries must record their SPDX id
  in the `license` field by hand and be reviewed.

### Confirmation

* `scripts/_vendor_sources.py` defines `ALLOWED_REPO_HOSTS` with the four hosts and the `~`-aware URL pattern.
* `scripts/lint_grammar_licenses.py` accepts the recorded `license` values for these entries.
* `scripts/clone_vendors.py` validates the URL and rev before every clone, unchanged.

## Pros and Cons of the Options

### Keep the two-host allowlist

* Good, because no new forge dependency is introduced.
* Bad, because permissively licensed, maintained grammars stay unavailable and the coverage gap remains.

### Extend the allowlist with Codeberg and Sourcehut

* Good, because it closes those gaps without weakening the URL or revision validators.
* Bad, because two more forges can fail or change their URL shape.

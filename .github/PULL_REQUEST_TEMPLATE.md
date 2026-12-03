## Related

<!-- Link issues or discussions if applicable -->

## Description

<!-- What does this PR do, and why? -->

## Verification

Actions does not run on pull requests. CI runs on `main` and is the release gate, so
the checks that cover this change must pass locally before merging. Tick every item
that applies, or say why it does not.

- [ ] CodeRabbit review addressed
- [ ] `poly lint <changed paths>`
- [ ] `poly fmt <changed paths>`
- [ ] Targeted tests for the changed crate/package
- [ ] `alef verify` (generated bindings or manifests changed)
- [ ] `xtask lock --check` / `xtask catalog --check` (registry data changed)
- [ ] `adrlint` (ADRs changed)
- [ ] Release-gate impact considered (workflow paths, sealed inputs, tagging)

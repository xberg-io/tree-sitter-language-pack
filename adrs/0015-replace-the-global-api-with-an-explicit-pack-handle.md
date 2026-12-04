---
status: accepted
date: 2026-12-04
decision-makers: ["Na'aman Hirschfeld"]
consulted: []
informed: []
---

# Replace the global API with an explicit Pack handle

## Context and Problem Statement

Every lookup, download, cache operation and parser construction went through one process-global
registry, one process-global cache path and `init`/`configure` calls that mutated them. A process
could therefore serve only one cache directory, tests that needed isolated caches could not run
in parallel, and the mutable entry points made the binding surface stateful. At the same time
`ProcessConfig` was a set of independent booleans whose combinations were not validated, and
error variants carried formatted strings instead of structured payloads.

## Decision Drivers

* Two independent configurations must coexist in one process, each with its own cache directory.
* The public surface must make ownership explicit instead of hiding mutable process state.
* The design must survive code generation for every binding without hand-written glue.
* Removing the global state must not unload grammar libraries that live for the process.
* The migration must be a deliberate v2 break, not an accidental one.

## Considered Options

* Keep the globals and add a `configure`-style escape hatch per operation.
* Use thread-local pack state, so each thread appears isolated.
* Add an explicit `Pack` handle that owns configuration, registry and the download lock.

## Decision Outcome

Chosen option: "Add an explicit `Pack` handle", because it is the only option that makes two
caches coexist without hidden thread or process state. `Pack::new`, `Pack::with_config` and
`Pack::discover` construct it; every stateful operation is a `&self` method. Pure helpers — file
extension and content detection, query getters, grammar source identity and the manifest listing —
remain free functions.

`ProcessConfig` carries `features: Option<Vec<Feature>>` instead of seven booleans. `None` means
`Feature::DEFAULT` (structure, imports, exports), `Some(vec![])` means no analysis and
`Some(vec![...])` selects exactly those features. `Feature` is a fieldless enum so every binding
can expose it as a native enum.

`Error::Download` carries structured `message`/`url` fields, and `ChecksumMismatch`,
`UntrustedBundle`, `UntrustedLibrary` and `AcquisitionTimeout` carry their path, digest, reason
and phase data instead of pre-formatted strings.

Three pieces stay process-global because their lifetime is the process: the loaded
`libloading::Library` handles (unloading is a use-after-free), the compiled-query cache and the
per-grammar external-scanner locks. The download lock moves into `Pack`, so it serializes only
operations on the same cache. One grammar version may be loaded per process; the rule is
documented on `Pack`.

WASM keeps the free `process` entry point and does not expose `Pack`: alef cannot yet bridge a
`Pack` method that takes a DTO by reference, and a method that always returns "not implemented"
is worse than an honest free function. This exception is confined to the wasm target.

### Consequences

* Good, because packs with different cache directories no longer observe each other's cache.
* Good, because the mutable `init`/`configure`/global-lookup surface is gone; `Pack` is
  `Send + Sync` and every method takes `&self`.
* Good, because bindings expose a class handle with methods rather than a set of global calls.
* Good, because typed error payloads are machine-readable and binding-friendly.
* Bad, because every downstream caller migrates: free stateful functions and the boolean
  `ProcessConfig` fields are removed.
* Bad, because a `Language` still borrows a process-global library, so the process may load only
  one version of a grammar.
* Bad, because the wasm target keeps a separate entry point until alef bridges DTO methods.

### Confirmation

The crate tests cover per-pack cache directories, the `Feature` default/all/minimal sets, typed
download errors and `Pack: Send + Sync`. `alef verify` confirms every binding is regenerated from
the new surface, and the migration guide documents each removed entry point and its replacement.

## Pros and Cons of the Options

### Keep the globals and add a per-operation escape hatch

* Good, because no existing call site changes.
* Bad, because two cache directories still cannot coexist, and the escape hatch becomes another
  mutable global by another name.

### Thread-local pack state

* Good, because the common single-threaded caller needs no new argument.
* Bad, because work-stealing runtimes migrate tasks between threads, so the cache silently changes
  under an operation; isolation would be apparent, not real.

### Explicit Pack handle

* Good, because ownership, cache isolation and the download lock have one obvious home.
* Bad, because it is a breaking change across every language binding.

## More Information

* [MADR](https://adr.github.io/madr/)

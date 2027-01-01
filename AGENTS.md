# Nitropod development

The crate is a pure Rust library and CLI. The scripts, Nix packaging and
appliance integration live outside the crate sources. Use the Cargo commands
and devenv workflow in [README.md](README.md).

## Crate structure

The crate lives at the repository root: `Cargo.toml`, `Cargo.lock`, `src/`,
`tests/` and `schemas/`.

Each engine plugin (`retroarch`, `generic`, `ioquake3`, `yquake2`, `re3`) owns one
directory in every tree that has plugin content:

- `src/plugins/<plugin>/`
- `schemas/plugins/<plugin>/`
- `tools/plugins/<plugin>/`
- `tests/plugins/<plugin>/`
- `nix/lib/plugins/<plugin>.nix`, `nix/tools/plugins/<plugin>/` and
  `nix/checks/plugins/<plugin>/`
- `docs/plugins/<plugin>.md`

- `src/lib.rs` is the library facade. `src/main.rs` is a thin binary that parses
  process arguments, calls `nitropod::run_cli` and exits with its result.
- Modules form six layers. A module may import only modules in a lower layer
  or its own submodules; do not add a cycle between modules.
  1. `json` and `core_schema`: the JSON model and the engine-neutral validator
     with the core schema table.
  2. `document` and `game`: core documents (catalog references, aliases,
     system files, tools, rules, system indexes, presets, presentation) and
     game manifests. `document` also defines the engine-neutral selection
     path, which is parsed against a grammar the caller supplies, and the
     document and catalog reference kinds that plugins fill in.
  3. `plugin`: the engine-neutral contract that plugins implement and the core
     consumes. It holds `CatalogView` (catalog lookups, alias resolution,
     system files and tools; `Root` implements it and plugins never see
     `Root`), the path grammar and kind types that layer 2 defines, the
     evaluation model
     (`EffectiveConfig`, `Problem`, `ProblemKind`, `Fix`, `ResolvedSelection`),
     the option row types and the handler types (`Handler`, `LaunchPlan`,
     `LaunchFile`, `LaunchLink`, `HandlerError`).
  4. `plugins::<engine>` submodules: each engine plugin (`retroarch`,
     `generic`, `ioquake3`, `yquake2`, `re3`) imports only layers 1-3.
  5. `plugins` (`src/plugins/mod.rs`): the registry. It holds the `Plugin`
     enum, the path grammar and catalog kinds the plugins declare, schema and
     document kind lookup and the handler dispatch. It is the only
     engine-neutral file that names engines.
  6. `root`, `evaluation`, `repair`, `protocol`, `launch`, `display_client` and
     `cli`:
     orchestration through the registry only.
- A plugin importing a sibling plugin or a layer 6 module, and a layer 6
  module importing a plugin directly, is a review rejection.
- `hack/check-plugin-boundary.sh` enforces the naming side of the rule: an
  engine or RetroArch core specialization token outside its plugin directory
  fails. The only exempt files are the registry (`src/plugins/mod.rs`),
  `src/lib.rs`, `nix/lib/default.nix`, `tests/support`, `tests/fixtures` and
  the top-level `tests/*.rs` cross-plugin tests. Nothing else is
  exempt: move the code into the plugin directory or make it engine-neutral.
  Its own test is `hack/check-plugin-boundary-test.sh`.
- There is no `utils` or `helpers` module. A helper belongs in the module that
  uses it; a helper used by several modules moves to the lowest module all of
  them may import.

## Schemas and documents

The files under `schemas/` are the JSON schemas for core catalog objects,
templates, presentations, presets, system indexes, protocol outputs and errors.
Each engine plugin keeps its schemas under `schemas/plugins/<plugin>/`. Keep the
Rust serializers and schemas in sync. Document changes are backward compatible
within a protocol version; a breaking change needs a new version.

Fixtures under `tests/fixtures/` are byte-level golden contracts. They are
intentionally ignored by Prettier and must remain byte-identical unless the
change explicitly updates the contract.

## Tests

- `devenv test` runs the repository checks (including `check-plugin-boundary`
  and its own test), `cargo test` and `cargo build --release`.
- Engine-only integration tests live in one crate per plugin at
  `tests/plugins/<plugin>/main.rs`, declared as a `[[test]]` target in
  `Cargo.toml`. Plugin crates reuse `tests/support` through a `#[path]` module.
  Cross-plugin tests stay in `tests/`.
- The Nix checks follow the same pattern: `nix/checks/lib.nix`,
  `alias-ref.nix` and `overlay.nix` and their Python scripts are
  engine-neutral aggregators. Each plugin adds its fixtures and assertions
  in `nix/checks/plugins/<plugin>/` and the flake lists the plugins. Do not
  put an engine's assertions in a core check file.
- Keep tests deterministic and offline. Use the support helpers in `tests/`
  for temporary directories and JSON fixtures.
- Test-only code stays behind `#[cfg(test)]` or under `tests/` and must never
  be reachable from a shipped build.
- Keep test names stable when moving code. A move changes no behaviour unless
  the commit says otherwise.
- The crate targets Unix and is developed on macOS and Linux through devenv.

## Nix-free source

The crate sources, tests, schemas and manual pages must contain no Nix
references. `check-nix-boundary` enforces this with:

```sh
git grep -inE '(^|[^[:alnum:]_])(nix|nixos)([^[:alnum:]_]|$)|/nix/' -- \
  src tests schemas
```

Include `man`, `tools` and `docs` in the paths when those directories exist;
plugin documentation under `docs/plugins/` is covered by both boundary checks
and must not mention Nix. Packaging, flake
definitions and appliance wiring belong outside `src/`, `tests/` and
`schemas/`.

## Visibility and size

- Use the smallest visibility that works: `pub(crate)` by default, and
  `pub` only for items the binary, integration tests or the library facade
  need. Re-export exactly what callers use from `lib.rs`; no glob re-exports.
- Aim for at most about 800 production lines per file and functions under
  about 120 lines. New code goes into a focused module rather than growing a
  large one.
- When a test module grows beyond about 300 lines, move it to a sibling test
  module under `tests/` or a dedicated `tests.rs` file.
- Recorded exceptions should be short and local; if a rule would make the code
  worse, explain the exception in the module documentation and commit message.

## Hygiene

Public commits, source, schemas and documentation must not contain local
machine paths, hostnames or internal issue identifiers. Keep generated build
output out of Git (`target/` and `result*` are ignored).

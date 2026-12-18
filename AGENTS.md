# Nitropod development

The crate is a pure Rust library and CLI. The scripts, Nix packaging and
appliance integration live outside the crate sources. Use the Cargo commands
and devenv workflow in [README.md](README.md).

## Crate structure

The crate lives at the repository root: `Cargo.toml`, `Cargo.lock`, `src/`,
`tests/` and `schemas/`.

- `src/lib.rs` is the library facade. `src/main.rs` is a thin binary that parses
  process arguments, calls `nitropod::run_cli` and exits with its result.
- Top-level modules are `cli`, `document`, `evaluation`, `generic`, `handler`,
  `json`, `launch`, `protocol`, `repair`, `retroarch`, `root` and `schema`.
  They form an acyclic dependency graph: `json`, `schema` and `document` are
  the bottom layer; `root` loads documents; `evaluation`, `repair` and the
  generic/RetroArch handlers consume them; `protocol`, `launch` and `cli`
  compose the outward interfaces.
- A module may import only modules below it or its own submodules. Do not add
  a cycle between top-level modules or between sibling submodules.
- There is no `utils` or `helpers` module. A helper belongs in the module that
  uses it; a helper used by several modules moves to the lowest module all of
  them may import.

## Schemas and documents

The files under `schemas/` are the JSON schemas for catalog objects, templates,
presentations, presets, system indexes, protocol outputs and errors. Keep the
Rust serializers and schemas in sync. Document changes are backward compatible
within a protocol version; a breaking change needs a new version.

Fixtures under `tests/fixtures/` are byte-level golden contracts. They are
intentionally ignored by Prettier and must remain byte-identical unless the
change explicitly updates the contract.

## Tests

- `devenv test` runs the repository checks, `cargo test` and
  `cargo build --release`.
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

Include `man` in the paths if a manual page is added. Packaging, flake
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

# nitropod

nitropod is the launch option configurator for the Nitropie retro-gaming
appliance. It loads a generated root of catalog, template, presentation,
system and preset documents, evaluates sparse presets against the available
options, validates and repairs them, and composes launch plans for RetroArch
and generic executables.

The crate has no third-party runtime dependencies. Its JSON representation,
schema validation and protocol documents are implemented in Rust so that
output is deterministic on every supported platform.

## Command line

Every invocation takes a global `--root <directory>` pointing at the generated
root directory. Errors are printed to stderr as a `nitropod.error` JSON
document and exit with status 78.

```sh
nitropod --root <root> presets --system <system>
nitropod --root <root> options --system <system> [--config <preset.json>]
nitropod --root <root> validate --system <system> --config <preset.json>
nitropod --root <root> repair --system <system> --config <preset.json>
nitropod --root <root> run --system <system> --config <preset.json> -- <rom>
```

- `presets` lists the system's templates, presets and default.
- `options` returns the system's option rows, optionally with an existing
  preset loaded.
- `validate` evaluates a preset against the system's templates, catalog and
  rules and reports compatibility problems.
- `repair` returns a repaired preset document.
- `run` validates and evaluates a preset, prepares the per-launch runtime and
  executes the selected handler.

The JSON schemas shipped with the crate are under `schemas/`.

## Development

Development uses [devenv](https://devenv.sh). On macOS and Linux:

```sh
devenv shell
devenv test
```

`devenv test` runs the repository checks, `cargo test` and a release build.
Direct Cargo commands also work from the devenv shell:

```sh
cargo test
cargo build --release
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Pre-commit hooks run rustfmt, clippy, Nix formatting and the repository's
comment, issue-reference and Nix-free boundary checks. The crate source,
tests, schemas and any manual pages must stay free of Nix references.

## Planned flake outputs

A later change will expose this repository as a flake with:

- `packages.<system>.nitropod` and `packages.<system>.default` for supported
  Linux systems;
- `overlays.default` providing `nitropod` and `nitropodLib`;
- `lib.mkLib { pkgs, nitropod }`, the constructor library for catalog,
  template, presentation, preset, system-index and root documents, validation
  script helpers and UUID helpers.

## License

GNU General Public License, version 3
([GPL-3.0-only](LICENSE)).

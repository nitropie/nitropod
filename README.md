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
nitropod retroarch merge-core --spec <spec.json> --probe <probe.json> [--output <core.json>]
```

- `presets` lists the system's templates, presets and default.
- `options` returns the system's option rows, optionally with an existing
  preset loaded.
- `validate` evaluates a preset against the system's templates, catalog and
  rules and reports compatibility problems.
- `repair` returns a repaired preset document.
- `run` validates and evaluates a preset, prepares the per-launch runtime and
  executes the selected handler.

The JSON schemas shipped with the crate are under `schemas/`; each engine
plugin keeps its own under `schemas/plugins/<plugin>/`.

## RetroArch config placement

A `nitropod.retroarch.distribution` document may set an optional
`configPlacement` object with a required `postIncludeKeys` array:

```json
"configPlacement": {
  "postIncludeKeys": ["savefile_directory", "savestate_directory"]
}
```

When `configPlacement` is absent, RetroArch configuration composition is
unchanged from earlier nitropod releases. When it is present, including with
an empty `postIncludeKeys` array, launcher fixed and exposed settings,
`setKey` actions targeting `retroarch`, `system_directory`, and
`core_options_path` are written before the first active `#include`, while keys
listed in `postIncludeKeys` are written after the last active `#include`.
Include directives are preserved verbatim and are never opened or flattened.
The schema engine has no `uniqueItems` check, so duplicate, empty, or invalid
`postIncludeKeys` entries are rejected by the Rust parser and the Nix
constructor. A newer nitropod accepts old documents without the field and
composes them byte-for-byte as before; an older strict nitropod rejects
documents carrying `configPlacement` because distribution documents reject
additional properties, so the root and configurator must move together.

## Template launch stdin

A `nitropod.retroarch.template` document may set an optional `launch` object
with a required `stdin` field:

```json
"launch": {
  "stdin": "null"
}
```

`stdin` is either `"inherit"` or `"null"`. When `launch` is absent or
`stdin` is `"inherit"`, launch stdin is inherited and canonical output omits
`launch`. `"null"` makes `nitropod run` redirect stdin (fd 0) to `/dev/null`
before executing the emulator on Unix; the emulator keeps the PID and stdout
and stderr are untouched. Once `/dev/null` setup succeeds, the calling
process's fd 0 stays replaced even if the exec subsequently fails. Inherit
performs no fd setup, and non-Unix targets ignore the policy. The `launch`
object is strict and rejects unknown keys, unknown values and an empty object.
A newer nitropod accepts old documents without the field and emits them
byte-for-byte as before; an older strict nitropod rejects documents carrying
`launch` because template documents reject additional properties, so the root
and configurator must move together.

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

## Flake outputs

The flake has one input, `nixpkgs`, and exposes:

- `packages.<system>.nitropod` and `packages.<system>.default` for
  `x86_64-linux` and `aarch64-linux`, built with
  `rustPlatform.buildRustPackage` from the crate paths and running `cargo test`,
  `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`.
- `packages.<system>.nitropod-libretro-probe` on both Linux systems, the
  standalone C probe for libretro core option declarations.
- `overlays.default`, adding `nitropod`, `nitropod-libretro-probe` and
  `nitropodLib`; `nitropodLib` is `mkLib` applied to `final` with
  `final.nitropod` and `final.nitropod-libretro-probe` threaded as the default
  packages.
- `lib.mkLib { pkgs, nitropod ?, probe ? }`, returning the constructor
  library: the eleven document constructors plus `presetUuid`,
  `presetNamespaceUuid` and `mkValidateScript`. `nitropod` and `probe`
  default to the flake packages for the pkgs system.
  `mkRetroarchCore` supports manual definitions and opt-in build-time probing
  with `add` and `patch` overrides. It takes `pkgs` and the packages as
  arguments and reads no host or appliance data. `mkRoot` accepts an explicit
  `configurator` override and otherwise uses the supplied package.
- `checks.<system>.{package,probe,overlay,lib}` for both Linux systems: the
  package derivation, the synthetic probe check, an overlay evaluation check,
  and a library integration check.

There is no NixOS module output.

## License

GNU General Public License, version 3
([GPL-3.0-only](LICENSE)).

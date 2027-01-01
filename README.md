# nitropod

nitropod is the launch option configurator for the Nitropie retro-gaming
appliance. It loads a generated root of catalog, template, presentation,
system and preset documents, evaluates sparse presets against the available
options, validates and repairs them, and composes launch plans for RetroArch
generic executables and standalone ports.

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
nitropod retroarch merge-core [--output <core.json>] <spec.json> \
  <core-options.json>...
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

## Display mode

A template of any plugin opts in to a display mode selection with a `display`
section:

```json
{
  "display": {
    "accept": ["1920x1080", "1280x720"],
    "default": "default",
    "presets": [{ "value": "max:1280x720", "label": "Up to 720p" }]
  }
}
```

`accept` is `"any"` or the list of `WxH` sizes the engine can use, `default` is
the preference a preset gets when it selects none and `presets` are extra
choices with their labels. The selection lives at the path `display` and holds
a preference:

- `default`: the device mode.
- `WxH@R`: an exact mode with `R` the refresh rate in whole hertz, a positive
  integer without sign, leading zeros or decimals, for example `1920x1080@60`
  (also the id of a 59.94 Hz mode). Decimal rates (`@60.00`, `@59.94`) and
  interlaced ids (`@50i`) are refused.
- `max:WxH`: the largest mode within `W`x`H`.

Width and height are 1 to 65535. Only the syntax is checked: an exact mode
that the current display does not offer is valid, because presets are portable
across displays and resolve at launch. A malformed value (`fast`, `1920x1080`,
`max:0x720`, an empty string) is a `value-not-allowed` problem that `repair`
removes. Presets never store output names.

The device display service is the catalog tool `nitropiectl`, which `nitropod`
looks up like any other tool. `options` lists the `display` row as `default`,
the template presets and the modes from `nitropiectl display status --json`
(`device.validModes`). `run` asks `nitropiectl display resolve --prefer
<preference> --accept <accept> --json` and hands the answer to the engine
handler as `EffectiveConfig::display` (`ResolvedDisplay`: `output`, `mode`,
`reason`). When the tool is missing, fails, finds no connected output or
answers something unreadable, `options` lists only `default` and the presets,
and `run` launches without display settings after printing a note to stderr.

## Plugins

Engine support is split into plugins. Each plugin's documents, options and
launch behaviour are described in its own page:

- [RetroArch](docs/plugins/retroarch.md): distributions, libretro cores,
  config placement, launch stdin and `nitropod retroarch merge-core`.
- [Generic executables](docs/plugins/generic.md): catalog executables with
  tool wrapping.
- [ioquake3](docs/plugins/ioquake3.md): standalone Quake III Arena.
- [Yamagi Quake II](docs/plugins/yquake2.md): standalone Quake II.
- [re3](docs/plugins/re3.md): standalone GTA III and Vice City.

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
- `checks.<system>.{package,probe,overlay,lib,alias-ref,lib-api}` for both
  Linux systems: the package derivation, the synthetic probe check, an overlay
  evaluation check, library integration and alias reference checks, and a
  check that `nitropodLib` keeps its recorded public API.

There is no NixOS module output.

## License

[MIT](LICENSE).

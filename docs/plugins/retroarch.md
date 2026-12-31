# RetroArch plugin

The RetroArch plugin composes launches for RetroArch distributions and
libretro cores. Its schemas are under `schemas/plugins/retroarch/`:
`distribution`, `core`, `core-probe` and `template`.

## Documents

- `nitropod.retroarch.distribution` describes a RetroArch build: executable,
  base configuration, option definitions and optional `configPlacement`.
- `nitropod.retroarch.core` describes a libretro core: library, supported
  extensions and option declarations. Options are either `manual` or taken
  from a probe of the core library. An optional `engine` and `flavors` map
  selects a core specialization.
- `nitropod.retroarch.template` selects distribution choices, core choices and
  the fixed and exposed settings per distribution and per core, plus rules and
  an optional `launch` policy.

## Core merging

```sh
nitropod retroarch merge-core --spec <spec.json> --probe <probe.json> \
  [--output <core.json>]
```

`merge-core` combines a core specification, including its `add` and `patch`
overrides, with the output of the libretro probe and writes the resulting core
document. Stale or redundant overrides are errors.

## Core specializations

Cores that need extra launch handling register a specialization keyed by the
core's `engine` id. The registry lives in the plugin's `cores` module and
currently covers `vice` and `prboom`. Specializations may use `flavors` to
select a library and libretro directory per core variant.

## Config placement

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
`postIncludeKeys` entries are rejected by the Rust parser. A newer nitropod
accepts old documents without the field and composes them byte-for-byte as
before; an older strict nitropod rejects documents carrying `configPlacement`
because distribution documents reject additional properties, so the root and
configurator must move together.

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

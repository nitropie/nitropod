# RetroArch plugin

The RetroArch plugin composes launches for RetroArch distributions and
libretro cores. Its schemas are under `schemas/plugins/retroarch/`:
`distribution`, `core`, `core-options` and `template`.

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
nitropod retroarch merge-core [--output <core.json>] <spec.json> \
  <core-options.json>...
```

`merge-core` combines a core specification, including its `add` and `patch`
overrides, with one or more core-options documents and writes the resulting
core document. It reads files only, rejects `--root` and writes to stdout
without `--output`. At least one core-options file is required.

`nitropod.retroarch.core-options` carries the options a core declares:
`metadata`, `categories` and `options`. `metadata` is an object of string
values. `extraction` is required and must be `probe`; the libretro probe also
writes `callback` and `phase`. `phase` is optional; when present it is one of
`retro_set_environment`, `retro_init`, `retro_load_game` or `none`, naming the
phase that declared the captured options. Other keys are free-form and are
not interpreted.

Several core-options files are unioned in input order. A key declared by more
than one file must have an identical definition in all of them, otherwise
`merge-core` fails with `conflicting_option`, naming the key and the inputs.
Categories follow the same rule by category key. Stale or redundant overrides
(`stale_patch`, `redundant_add`, `redundant_patch_value`) are errors and are
evaluated against the union.

The probe records each declared default as declared. `merge-core` keeps a
default that is one of the option's values. A default that is `null`, empty or
not among the values becomes the first value, and `merge-core` writes one note
to stderr per such option, naming the core, the key, the declared default and
the chosen value. An option with no values is an error.

Cores normally declare their options in `retro_set_environment` or `retro_init`.
A content-gated core declares them only during `retro_load_game`; probing such a
core requires a content file. With content, the probe runs the environment
setup, initialization, system information lookup, content load, unload after a
successful load, and deinitialization phases, and never calls `retro_run`.
Options declared during the load phase have `phase` set to `retro_load_game`.
A failed content load is a probe failure and produces no core-options document.
The probe answers the load-phase environment queries, including a temporary
system, save and core-assets directory that exists only for the probe run and is
removed afterwards. Without a content file the probe keeps its earlier
environment and optional init phases.

## Core option exposure

`cores.perCore.<core>` lists the core options a template exposes in
`exposed` and pins others in `fixed`. Two optional fields extend it; documents
without them are unchanged.

- `exposeAll` (boolean, default `false`): when `true`, every option of the
  selected core that has no `apply` map, is not in `fixed` and is not already
  in `exposed` is exposed as well, in catalog order. An option with an `apply`
  map, even an empty one, is exposed only when it is listed in `exposed`.
  `origin` plays no part.
- `defaults` (object of option key to value): the template default of an
  exposed option. It replaces the catalog default.

A `defaults` key must name an option of the core, must be exposed (listed in
`exposed`, or covered by `exposeAll`), must not be in `fixed`, must not contain
a dot and must carry a value from the option's enum. Loading a root rejects a
template that breaks one of these rules. Both fields belong to `perCore`
entries only, not to the top-level `config` section.

Evaluation, option rows, repair and the launch writer all use the same
resolved list. An option exposed through `exposeAll` is an ordinary option row
that carries the catalog label, value labels and category, and its row default
is the template default when one is set. Out-of-enum values reset to that
default. The launch writer puts a core option into `core_options.cfg` when it
is fixed, listed in `exposed`, has a template default, or is exposed through
`exposeAll` and its value differs from the catalog default. Lines are
written in three groups: fixed keys together with implicit options that have a
template default, in key order; then `exposed` keys in list order; then changed
implicit options without a template default, in catalog order. An untouched
preset therefore writes the same keys as before `exposeAll` was set. Options
with an `apply` map run their actions and are never written to
`core_options.cfg`.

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

## Display

A template with a `display` section gets the resolved output and mode written
into the launch `retroarch.cfg`, for every video driver:

| Key                   | Value                           |
| --------------------- | ------------------------------- |
| `video_fullscreen`    | `true`                          |
| `video_fullscreen_x`  | mode width                      |
| `video_fullscreen_y`  | mode height                     |
| `video_refresh_rate`  | mode refresh in whole hertz     |
| `video_monitor_index` | output index plus one (1-based) |

`video_windowed_fullscreen` is not written. Without a resolved display, because
the template has no `display` section or the display service is unavailable,
none of these keys is written.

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

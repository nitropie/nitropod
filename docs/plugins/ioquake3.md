# ioquake3 plugin

The ioquake3 plugin launches a standalone ioquake3 executable for Quake III
Arena content. Its schema is `schemas/plugins/ioquake3/template.schema.json`.

## Template

`nitropod.ioquake3.template` has a system, one `executable` reference, a
`saveDir` that must start with `~/`, an optional `homePath` (default
`ioquake3`, a relative subdirectory), enum `options` and rules.

## Options and tools

Each option has an enum type, a default and display metadata. An option value
may map to a `wrapWith` action naming a catalog tool. The launch then runs the
tool with the executable and its arguments as the tool's arguments. Rules can
require a tool to be present when an option has a given value; the loader
rejects a strict `wrapWith` option whose rules do not cover its values.

A `wrapWith` action may set `"optional": true` for a best-effort wrapper. An
optional wrapper stays compatible in `validate` and `options` whether or not
its tool is in the catalog, and the loader rejects an unconditional matching
`requires-tool` rule on it. When the tool is present the launch wraps exactly
like a strict action; when it is missing the launch runs unwrapped and prints a
note on stderr. Strict actions, the default when `optional` is omitted, refuse
to launch without their tool.

## Launch

The content path is a game directory such as `baseq3`. The handler sets
`fs_basepath` to its parent directory and `com_homepath` to `homePath`, adds
`fs_game` when the game directory is not `baseq3`, and prefers OpenGL ES.
Options named `renderer` and `vsync` map to `cl_renderer` and `r_swapInterval`.
The save directory is created and exposed to the process through its
environment. Stdin is inherited.

## Display

A template with a `display` section gets the resolved mode as cvars:
`r_fullscreen 1`, `r_mode -1`, `r_customwidth`, `r_customheight` and
`r_displayRefresh` (whole hertz). ioquake3 has no cvar that selects an output,
so the output index of the resolved display is not passed and the engine opens
on its default output. Without a resolved display, because the template has no
`display` section or the display service is unavailable, none of them is
passed.

A `resolution` option has no effect. `repair` turns a stored `options.resolution`
of the form `WxH` into `display` = `max:WxH` when the template has a `display`
section and the preset selects no display yet, and drops it otherwise.

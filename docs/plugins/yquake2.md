# Yamagi Quake II plugin

The yquake2 plugin launches a standalone Yamagi Quake II executable. Its schema
is `schemas/plugins/yquake2/template.schema.json`.

## Template

`nitropod.yquake2.template` has a system, an `executables` map from extension
name (for example `baseq2`) to an executable reference, a `defaultExtension`
that must be a key of that map, a `saveDir` that must start with `~/`, an
optional `cfgDir` (default `yquake2`, a relative subdirectory), enum `options`
and rules.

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

The content path is a game directory such as `baseq2`. The extension is taken
from the game manifest or defaults to `defaultExtension`; an unknown extension
is an error that lists the known ones. The handler passes `-datadir` with the
content's parent directory and `-cfgdir` with `cfgDir`. Options named
`vsync` and `renderer` map to `r_vsync` and `vid_renderer`. The save directory
is created and exposed to the process through its environment. Stdin is
inherited.

## Display

A template with a `display` section gets the resolved output and mode as
cvars: `vid_fullscreen 1`, `r_mode -1`, `r_customwidth`, `r_customheight`,
`vid_rate` (whole hertz) and `vid_displayindex` (the 0-based output index).
Without a resolved display, because the template has no `display` section or
the display service is unavailable, none of them is passed.

A `resolution` option has no effect. `repair` turns a stored `options.resolution`
of the form `WxH` into `display` = `max:WxH` when the template has a `display`
section and the preset selects no display yet, and drops it otherwise.

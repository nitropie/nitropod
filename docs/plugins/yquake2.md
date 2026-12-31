# Yamagi Quake II plugin

The yquake2 plugin launches a standalone Yamagi Quake II executable. Its schema
is `schemas/plugins/yquake2/template.schema.json`.

## Template

`nitropod.yquake2.template` has a system, an `executables` map from extension
name (for example `baseq2`) to an executable reference, a `defaultExtension`
that must be a key of that map, a `saveDir` that must start with `~/`, an
optional `cfgDir` (default `yquake2`, a relative subdirectory), enum `options`
and rules.

## Launch

The content path is a game directory such as `baseq2`. The extension is taken
from the game manifest or defaults to `defaultExtension`; an unknown extension
is an error that lists the known ones. The handler passes `-datadir` with the
content's parent directory and `-cfgdir` with `cfgDir`. Options named
`resolution`, `vsync` and `renderer` map to `r_mode`, `r_customwidth`,
`r_customheight`, `r_vsync` and `vid_renderer`. The save directory is created
and exposed to the process through its environment. Stdin is inherited.

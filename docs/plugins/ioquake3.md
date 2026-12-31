# ioquake3 plugin

The ioquake3 plugin launches a standalone ioquake3 executable for Quake III
Arena content. Its schema is `schemas/plugins/ioquake3/template.schema.json`.

## Template

`nitropod.ioquake3.template` has a system, one `executable` reference, a
`saveDir` that must start with `~/`, an optional `homePath` (default
`ioquake3`, a relative subdirectory), enum `options` and rules.

## Launch

The content path is a game directory such as `baseq3`. The handler sets
`fs_basepath` to its parent directory and `com_homepath` to `homePath`, adds
`fs_game` when the game directory is not `baseq3`, and prefers OpenGL ES.
Options named `renderer`, `resolution` and `vsync` map to `cl_renderer`,
`r_customwidth`, `r_customheight` and `r_swapInterval`. The save directory is
created and exposed to the process through its environment. Stdin is
inherited.

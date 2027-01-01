# re3 plugin

The re3 plugin launches a standalone re3 or reVC port. Its schema is
`schemas/plugins/re3/template.schema.json`.

## Template

`nitropod.re3.template` has a system, an `executable` choice set (`choices` and
`default`), a `saveDir`, `configDir` and `cacheDir` that must start with `~/` or
`/`, optional `iniFile` (default `re3.ini`) and `setFile` (default `gta3.set`)
file names, enum `options` and rules. Every strict `wrapWith` action needs an
unconditional requires-tool rule for the same option value and tool.

A `wrapWith` action may set `"optional": true` for a best-effort wrapper. An
optional wrapper has no unconditional matching `requires-tool` rule (the loader
rejects one), stays compatible in `validate` and `options` whether or not its
tool is in the catalog, and wraps the launch when the tool is present. When the
tool is missing the engine launches unwrapped and a note is printed on stderr.

Each executable catalog entry referenced by an re3 template must declare
`dataDir` (an absolute directory path other than `/`) pointing to its bundled
gamefiles payload. Selecting another installed executable release switches both
the engine binary and its matching `dataDir`.

## Launch

The content is the game's data directory, holding the game executable, `models`
and `data`, exactly like the content directories of quake. The handler runs the
engine in the launch directory with the content directory and the selected
executable's `dataDir` payload merged into it. Names are compared
case-insensitively, like the engine resolves them: a payload file hides the game
file of the same name, and directories of the same name combine under the
payload's spelling. Per game entry, named after the content directory, the
engine receives:

- `RE3_USERFILES` — save games only, under `saveDir`
- `RE3_INI`, `RE3_SET` — engine settings (`iniFile` and `setFile`), under
  `configDir`
- `RE3_TXD_IMG`, `RE3_TXD_DIR`, `RE3_CAPS_DAT` — the converted texture
  archive, its directory file and the video card caps, under `cacheDir`.
  The engine writes the directory file to `RE3_TXD_DIR` but reads it from
  the image path with a `.dir` extension, so both stay in one directory

All three directories are created before the engine starts, so the game
directory in the roms tree stays read-only and the launch directory stays
disposable. Stdin is inherited.

## Display

A template with a `display` section gets the resolved mode as
`RE3_WIDTH` and `RE3_HEIGHT`. The engine has no way to select an output, so
the output of the resolved display is not passed and the engine opens on its
default output. Without a resolved display, because the template has no
`display` section or the display service is unavailable, neither variable is
set and the engine settings decide.

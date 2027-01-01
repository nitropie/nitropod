# Generic plugin

The generic plugin launches a catalog executable with fixed arguments and the
content path. Its schemas are under `schemas/plugins/generic/`: `executable`
and `template`.

## Documents

- `nitropod.generic.executable` is a catalog entry with a name, release,
  `exec` path and `displayName` metadata. Aliases such as `latest` resolve to a
  release.
- `nitropod.generic.template` names a system, a choice of executables with a
  default, a fixed `args` list, enum `options` and rules.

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

The handler resolves the selected executable, applies the option actions in
option order, appends the template `args` and the content path, and inherits
stdin.

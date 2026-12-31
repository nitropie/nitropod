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
rejects a `wrapWith` option whose rules do not cover its values.

## Launch

The handler resolves the selected executable, applies the option actions in
option order, appends the template `args` and the content path, and inherits
stdin.

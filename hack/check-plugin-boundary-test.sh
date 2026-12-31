#!/usr/bin/env bash
set -euo pipefail

script=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/check-plugin-boundary.sh
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

repo="$work/repo"
mkdir "$repo"
git -C "$repo" init -q
export PLUGIN_BOUNDARY_REPO="$repo"
export PLUGIN_BOUNDARY_ALLOWLIST="$work/allowlist.txt"
: >"$PLUGIN_BOUNDARY_ALLOWLIST"

failures=0

write() {
  mkdir -p "$repo/$(dirname "$1")"
  printf '%s\n' "$2" >"$repo/$1"
}

run_check() {
  "$script" >"$work/out" 2>"$work/err"
}

expect_pass() {
  if run_check; then
    echo "ok: $1"
  else
    echo "FAIL: $1 (expected pass)" >&2
    cat "$work/err" >&2
    failures=$((failures + 1))
  fi
}

expect_fail() {
  local name=$1 needle=$2
  if run_check; then
    echo "FAIL: $name (expected failure)" >&2
    failures=$((failures + 1))
  elif grep -q -- "$needle" "$work/err"; then
    echo "ok: $name"
  else
    echo "FAIL: $name (failure did not mention $needle)" >&2
    cat "$work/err" >&2
    failures=$((failures + 1))
  fi
}

write src/core.rs 'pub fn neutral() {}'
expect_pass "neutral file passes"

write src/core.rs 'struct RetroarchTemplate;'
expect_fail "new violation outside the allowlist fails" "src/core.rs"

echo src/core.rs >"$PLUGIN_BOUNDARY_ALLOWLIST"
expect_pass "allowlisted violation passes"

write src/core.rs 'pub fn neutral() {}'
expect_fail "stale allowlist entry fails" "stale allowlist entry src/core.rs"
: >"$PLUGIN_BOUNDARY_ALLOWLIST"

write src/plugins/retroarch/mod.rs 'struct RetroarchTemplate;'
expect_pass "plugin directory may name its own engine"

write src/plugins/generic/mod.rs 'struct RetroarchTemplate;'
expect_fail "sibling plugin directory naming another engine fails" "src/plugins/generic/mod.rs"
rm "$repo/src/plugins/generic/mod.rs"

write src/plugins/retroarch/mod.rs 'fn vice() {}'
expect_fail "core specialization outside the cores directory fails" "src/plugins/retroarch/mod.rs"
write src/plugins/retroarch/mod.rs 'struct RetroarchTemplate;'

write src/plugins/retroarch/cores/vice.rs 'fn vice() {}'
expect_pass "core specialization inside the cores directory passes"

write src/plugins/retroarch/cores/prboom.rs 'fn vice() {}'
expect_fail "one core specialization naming another fails" "src/plugins/retroarch/cores/prboom.rs"
rm "$repo/src/plugins/retroarch/cores/prboom.rs"

write src/plugins/retroarch/cores/mod.rs 'mod vice; mod prboom;'
expect_pass "cores module may name every core specialization"

write src/plugins/retroarch/cores/vice.rs 'struct Flavor;'
expect_pass "shared flavor token passes inside the cores directory"

write src/plugins/retroarch/core_document.rs 'struct CoreFlavor;'
expect_pass "flavor token passes inside the retroarch plugin"
rm "$repo/src/plugins/retroarch/core_document.rs"

write src/core.rs 'struct Flavor;'
expect_fail "flavor token outside the retroarch plugin fails" "src/core.rs"
rm "$repo/src/core.rs"

write src/plugins/generic/mod.rs 'struct Flavor;'
expect_fail "flavor token in another plugin fails" "src/plugins/generic/mod.rs"
rm "$repo/src/plugins/generic/mod.rs"

write src/core.rs 'struct CoreMetadata;'
expect_fail "retroarch document type names are matched" "src/core.rs"
rm "$repo/src/core.rs"

write src/plugins/mod.rs 'enum Plugin { Retroarch, Generic, Ioquake3, Yquake2 }'
write src/lib.rs 'pub use plugins::RetroarchHandler;'
write tests/cross.rs 'fn ioquake3_and_yquake2() {}'
write tests/fixtures/root/retroarch.json '{"schema": "nitropod.retroarch.core"}'
expect_pass "exempt files may name every engine"

write src/words.rs 'let device = notretroarch + retroarchive + services + advice;'
expect_pass "tokens are not matched as substrings"

write src/words.rs 'let value = nitropod_retroarch_version;'
expect_fail "snake case identifiers are matched" "src/words.rs"
write src/words.rs 'let value = isRetroarchCore;'
expect_fail "camel case identifiers are matched" "src/words.rs"
write src/words.rs 'const X: &str = "nitropod.generic.template";'
expect_fail "generic schema ids are matched" "src/words.rs"
rm "$repo/src/words.rs"

write nix/lib/plugins/retroarch.nix 'retroarch = 1;'
write nix/checks/plugins/retroarch/probe.nix 'retroarch = 1;'
write docs/plugins/retroarch.md 'retroarch'
write schemas/plugins/retroarch/core.schema.json '{"retroarch": 1}'
write tools/plugins/retroarch/probe.c 'retroarch'
expect_pass "plugin directories outside src may name their own engine"

write nix/lib/other.nix 'retroarch = 1;'
expect_fail "core nix file naming an engine fails" "nix/lib/other.nix"
rm "$repo/nix/lib/other.nix"

write nix/checks/plugins/retroarch/lib.nix 'vice = 1; prboom = 1;'
expect_pass "retroarch check fixtures may name core specializations"

write nix/lib/plugins/retroarch.nix 'vice = 1;'
expect_fail "core specialization in the retroarch nix library fails" "nix/lib/plugins/retroarch.nix"

if [ "$failures" -ne 0 ]; then
  echo "check-plugin-boundary-test: $failures case(s) failed" >&2
  exit 1
fi

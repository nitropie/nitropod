#!/usr/bin/env bash
set -euo pipefail

repo=${PLUGIN_BOUNDARY_REPO:-$(git rev-parse --show-toplevel)}
cd "$repo"
allowlist=${PLUGIN_BOUNDARY_ALLOWLIST:-hack/plugin-boundary-allowlist.txt}

scan=(src tests schemas probe tools nix docs)
exempt=(
  ":(exclude)src/plugins/mod.rs"
  ":(exclude)src/lib.rs"
  ":(exclude)nix/lib/default.nix"
  ":(exclude)tests/support"
  ":(exclude)tests/fixtures"
  ":(exclude,glob)tests/*.rs"
)

word_regex() {
  local word=$1 capitalized upper
  capitalized="$(tr '[:lower:]' '[:upper:]' <<<"${word:0:1}")${word:1}"
  upper=$(tr '[:lower:]' '[:upper:]' <<<"$word")
  printf '(^|[^[:alnum:]])%s([^[:lower:]]|$)' "$word"
  printf '|(^|[^[:alpha:]]|[[:lower:]])%s([^[:lower:]]|$)' "$capitalized"
  printf '|(^|[^[:alnum:]])%s([^[:upper:]]|$)' "$upper"
}

words_regex() {
  local separator="" word
  for word in "$@"; do
    printf '%s%s' "$separator" "$(word_regex "$word")"
    separator='|'
  done
}

identifier_regex() {
  local alternatives
  alternatives=$(IFS='|'; echo "$*")
  printf '(^|[^[:alnum:]])(%s)([^[:lower:]]|$)' "$alternatives"
}

plugin_excludes() {
  local plugin=$1
  printf '%s\n' \
    ":(exclude)src/plugins/$plugin" \
    ":(exclude)tests/plugins/$plugin" \
    ":(exclude)schemas/plugins/$plugin" \
    ":(exclude)tools/plugins/$plugin" \
    ":(exclude,glob)nix/*/plugins/$plugin" \
    ":(exclude,glob)nix/*/plugins/$plugin/**" \
    ":(exclude,glob)nix/*/plugins/$plugin.nix" \
    ":(exclude)docs/plugins/$plugin.md"
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
: >"$work/findings"

scan_tokens() {
  local label=$1 regex=$2
  shift 2
  local files status=0
  files=$(git grep --untracked -lE "$regex" -- "${scan[@]}" "${exempt[@]}" "$@") || status=$?
  if [ "$status" -gt 1 ]; then
    echo "check-plugin-boundary: git grep failed with status $status" >&2
    exit "$status"
  fi
  local file
  while IFS= read -r file; do
    if [ -n "$file" ]; then
      printf '%s\t%s\n' "$file" "$label" >>"$work/findings"
    fi
  done <<<"$files"
}

mapfile -t retroarch_excludes < <(plugin_excludes retroarch)
mapfile -t generic_excludes < <(plugin_excludes generic)
mapfile -t ioquake3_excludes < <(plugin_excludes ioquake3)
mapfile -t yquake2_excludes < <(plugin_excludes yquake2)

scan_tokens retroarch "$(words_regex retroarch libretro coreOptions core_options)" "${retroarch_excludes[@]}"
scan_tokens generic "$(identifier_regex GenericTemplate GenericExecutable GenericHandler GENERIC_TEMPLATE GENERIC_EXECUTABLE 'nitropod\.generic' generic-template generic-executable 'crate::generic')" "${generic_excludes[@]}"
scan_tokens ioquake3 "$(words_regex ioquake3)" "${ioquake3_excludes[@]}"
scan_tokens yquake2 "$(words_regex yquake2)" "${yquake2_excludes[@]}"
scan_tokens retroarch "$(identifier_regex DistributionMetadata CoreMetadata CoreChoices)" "${retroarch_excludes[@]}"
scan_tokens core-specialization-vice "$(words_regex vice)" \
  ":(exclude)src/plugins/retroarch/cores/mod.rs" \
  ":(exclude,glob)src/plugins/retroarch/cores/vice*" \
  ":(exclude,glob)src/plugins/retroarch/cores/vice*/**" \
  ":(exclude)tests/plugins/retroarch"
scan_tokens core-specialization-prboom "$(words_regex prboom)" \
  ":(exclude)src/plugins/retroarch/cores/mod.rs" \
  ":(exclude,glob)src/plugins/retroarch/cores/prboom*" \
  ":(exclude,glob)src/plugins/retroarch/cores/prboom*/**" \
  ":(exclude)tests/plugins/retroarch"
scan_tokens core-specialization-flavor "$(words_regex flavor)" \
  ":(exclude)src/plugins/retroarch/cores" \
  ":(exclude)tests/plugins/retroarch"

cut -f1 "$work/findings" | sort -u >"$work/violations"
if [ -f "$allowlist" ]; then
  grep -v '^[[:space:]]*$' "$allowlist" | sort -u >"$work/allowed" || true
else
  : >"$work/allowed"
fi

status=0
while IFS= read -r file; do
  labels=$(awk -F'\t' -v file="$file" '$1 == file { print $2 }' "$work/findings" | sort -u | paste -sd, -)
  echo "check-plugin-boundary: $file names $labels outside its plugin directory" >&2
  status=1
done < <(comm -23 "$work/violations" "$work/allowed")

while IFS= read -r file; do
  echo "check-plugin-boundary: stale allowlist entry $file no longer violates the boundary" >&2
  status=1
done < <(comm -13 "$work/violations" "$work/allowed")

exit "$status"

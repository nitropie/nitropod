{ pkgs }:
let
  inherit (pkgs.lib) escapeShellArg;
in
{
  mkValidateScript =
    { nitropod }:
    let
      nitropodBin = "${nitropod}/bin/nitropod";
      jqBin = "${pkgs.jq}/bin/jq";
    in
    pkgs.writeShellScript "nitropod-validate-root" ''
      set -euo pipefail
      root="$1"
      shopt -s nullglob dotglob
      systems=("$root"/systems/*.json)
      presets=("$root"/presets/*/*.json)
      if [ "''${#systems[@]}" -eq 0 ]; then
        echo "nitropod-root: root has no system index" >&2
        exit 1
      fi
      if [ "''${#presets[@]}" -eq 0 ]; then
        echo "nitropod-root: root has no presets" >&2
        exit 1
      fi
      for system_file in "''${systems[@]}"; do
        system="$(basename "$system_file" .json)"
        if ! result=$(${escapeShellArg nitropodBin} --root "$root" presets --system "$system" 2>&1); then
          echo "nitropod-root: system index validation failed:" >&2
          printf '%s\n' "$result" >&2
          exit 1
        fi
      done
      for preset in "''${presets[@]}"; do
        system="$(basename "$(dirname "$preset")")"
        uuid="$(basename "$preset" .json)"
        if ! result=$(${escapeShellArg nitropodBin} --root "$root" validate --system "$system" --config "$preset" 2>&1); then
          echo "nitropod-root: preset $system/$uuid validation failed:" >&2
          printf '%s\n' "$result" >&2
          exit 1
        fi
        if ! printf '%s\n' "$result" | ${escapeShellArg jqBin} -e '.status == "compatible"' >/dev/null; then
          echo "nitropod-root: preset $system/$uuid is incompatible:" >&2
          printf '%s\n' "$result" >&2
          exit 1
        fi
      done
    '';
}

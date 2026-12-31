{
  pkgs,
  probe,
  nitropod,
  fixtures ? import ./probe-fixtures.nix { inherit pkgs; },
}:
let
  scripts = import ../../scripts.nix { inherit pkgs; };
in
pkgs.runCommand "nitropod-libretro-probe-check"
  {
    nativeBuildInputs = [ pkgs.python3 ];
  }
  ''
    set -euo pipefail
    export TMPDIR="$NIX_BUILD_TOP/tmp"
    export HOME="$TMPDIR/home"
    export XDG_RUNTIME_DIR="$TMPDIR/runtime"
    export XDG_CONFIG_HOME="$TMPDIR/config"
    export XDG_DATA_HOME="$TMPDIR/data"
    mkdir -p "$TMPDIR" "$HOME" "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME"
    chmod 700 "$XDG_RUNTIME_DIR"
    PYTHONPATH=${scripts} python3 ${scripts}/plugins/retroarch/probe.py \
      ${probe}/bin/nitropod-libretro-probe \
      ${nitropod}/bin/nitropod \
      ${fixtures} \
      "$out"
  ''

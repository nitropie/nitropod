{
  pkgs,
  probe,
  nitropod,
}:
let
  fixtures =
    pkgs.runCommand "nitropod-libretro-probe-fixtures"
      {
        nativeBuildInputs = [ pkgs.stdenv.cc ];
      }
      ''
        set -euo pipefail
        mkdir -p "$out"
        compile() {
          name="$1"
          kind="$2"
          "$CC" -std=c11 -O2 -Wall -Wextra -Werror -fPIC -shared \
            "-DPROBE_FIXTURE_KIND=$kind" \
            ${./probe-fixture.c} \
            -o "$out/$name.so"
        }
        compile v2_intl 1
        compile v2 2
        compile v1_intl 3
        compile v1 4
        compile variables 5
        compile env_contract 6
        compile zero 7
        compile zero_callback 8
        compile init_only 9
        compile skip_init 10
        compile init_partial 11
        compile noisy 12
        compile no_symbol 13
        compile crash_ctor 14
        compile crash_setenv 15
        compile abort_setenv 16
        compile hang_ctor 17
        compile hang_setenv 18
        compile hang_init 19
        compile hang_deinit 20
        compile stack_lifetime 21
        compile invalid_utf8_v1 22
        compile invalid_utf8_v2 23
        compile invalid_utf8_legacy 24
        compile hang_destructor 25
      '';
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
    python3 ${./probe.py} \
      ${probe}/bin/nitropod-libretro-probe \
      ${nitropod}/bin/nitropod \
      ${fixtures} \
      "$out"
  ''

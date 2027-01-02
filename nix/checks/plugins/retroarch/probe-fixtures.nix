{ pkgs }:
pkgs.runCommand "nitropod-libretro-probe-fixtures"
  {
    nativeBuildInputs = [
      pkgs.stdenv.cc
      pkgs.binutils
    ];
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
    compile padded_v1 26
    compile padded_v2 27
    compile empty_default 28
    compile all_empty_values 29
    compile default_missing 30
    compile libm_only 31
    compile load_options 32
    compile load_fullpath 33
    compile load_env 34
    compile load_failure 35
    compile hang_load 36
    compile load_missing 37
    nm -D --undefined-only "$out/libm_only.so" | grep -q 'log10l'
    if readelf -d "$out/libm_only.so" | grep -q 'libm\.so'; then
      echo "libm_only.so must not list libm as a needed library" >&2
      exit 1
    fi
  ''

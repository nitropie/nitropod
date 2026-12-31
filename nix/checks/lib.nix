{
  pkgs,
  nitropod,
  mkLib,
  probe,
  fixtures,
  plugins,
}:
let
  inherit (pkgs) lib;
  scripts = import ./scripts.nix { inherit pkgs; };
  nitropodLib = mkLib {
    inherit pkgs nitropod probe;
  };
  inherit (nitropodLib) mkSystemIndex mkRoot;

  placementRejects = expression: !(builtins.tryEval (builtins.deepSeq expression true)).success;

  fixtureArgs = {
    inherit
      pkgs
      nitropod
      nitropodLib
      mkLib
      probe
      fixtures
      placementRejects
      ;
  };
  modules = map (
    path:
    let
      module = import path;
    in
    module (builtins.intersectAttrs (builtins.functionArgs module) fixtureArgs)
  ) plugins;
  collect = field: lib.concatMap (module: module.${field}) modules;

  templates = collect "templates";
  presets = collect "presets";
  defaultPresets = lib.filter (preset: preset != null) (map (module: module.systemDefault) modules);

  systemIndex = mkSystemIndex {
    system = "test";
    inherit templates presets;
    systemDefault = lib.head defaultPresets;
  };

  root = mkRoot {
    catalog = collect "catalog";
    inherit templates presets;
    presentations = collect "presentations";
    systems = [ systemIndex ];
  };

  expectedFailures = collect "expectedFailures";

  expectedFailureChecks = map (
    case:
    pkgs.testers.testBuildFailure' {
      name = "nitropod-expected-failure-${case.name}";
      drv = case.drv;
      expectedBuilderExitCode = case.exitCode;
      expectedBuilderLogEntries = case.entries;
    }
  ) expectedFailures;

  expectedFailureCaseNames = map (case: case.name) expectedFailures;

  pluginContext = pkgs.writeText "nitropod-lib-check-plugin-context.json" (
    builtins.toJSON (
      map (module: { inherit (module) name context; }) (
        lib.filter (module: module.context != null) modules
      )
    )
  );
in
assert lib.length defaultPresets == 1;
builtins.deepSeq (collect "assertions") (
  pkgs.runCommand "nitropod-lib-check"
    {
      nativeBuildInputs = [ pkgs.python3 ] ++ expectedFailureChecks;
      NITROPOD_EXPECTED_FAILURE_CASES = lib.concatStringsSep "," expectedFailureCaseNames;
    }
    ''
      set -euo pipefail
      export HOME="$TMPDIR/home"
      export XDG_RUNTIME_DIR="$TMPDIR/runtime"
      mkdir -p "$HOME" "$XDG_RUNTIME_DIR"
      chmod 700 "$XDG_RUNTIME_DIR"
      ${lib.concatMapStringsSep "\n" (module: module.shellChecks) modules}
      PYTHONPATH=${scripts} python3 ${scripts}/lib.py ${nitropod}/bin/nitropod ${root} "$out" \
        ${pluginContext}
    ''
)

{
  pkgs,
  nitropod,
  mkLib,
  probe,
  plugins,
}:
let
  inherit (pkgs) lib;
  scripts = import ./scripts.nix { inherit pkgs; };
  nitropodLib = mkLib {
    inherit pkgs nitropod probe;
  };
  inherit (nitropodLib) mkRoot;

  modules = map (
    path:
    import path {
      inherit pkgs nitropodLib;
    }
  ) plugins;
  collect = field: lib.concatMap (module: module.${field}) modules;

  aliasRoot = mkRoot {
    catalog = collect "catalog";
    templates = collect "templates";
    systems = collect "systems";
    presets = collect "presets";
  };
in
builtins.deepSeq (collect "assertions") (
  pkgs.runCommand "nitropod-alias-ref-check"
    {
      nativeBuildInputs = [ pkgs.python3 ];
    }
    ''
      set -euo pipefail
      PYTHONPATH=${scripts} python3 ${scripts}/alias_ref.py ${nitropod}/bin/nitropod ${aliasRoot} "$out" \
        ${lib.escapeShellArgs (map (module: module.name) modules)}
    ''
)

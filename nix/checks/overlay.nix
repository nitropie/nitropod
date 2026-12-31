{
  pkgs,
  lib,
  overlay,
  plugins,
}:
let
  overlayPkgs = import pkgs.path {
    system = pkgs.stdenv.hostPlatform.system;
    overlays = [ overlay ];
  };

  checks = [
    {
      name = "overlay provides nitropod";
      ok = overlayPkgs ? nitropod;
    }
    {
      name = "overlay provides nitropodLib";
      ok = overlayPkgs ? nitropodLib;
    }
    {
      name = "nitropodLib.mkRoot is a function";
      ok = overlayPkgs ? nitropodLib && builtins.isFunction overlayPkgs.nitropodLib.mkRoot;
    }
  ]
  ++ lib.concatMap (path: import path { inherit overlayPkgs; }) plugins;
  failed = lib.filter (check: !check.ok) checks;
in
if failed != [ ] then
  throw "nitropod-overlay-check: failed: ${
    lib.concatStringsSep ", " (map (check: check.name) failed)
  }"
else
  pkgs.runCommand "nitropod-overlay-check" { } ''
    echo "nitropod overlay check passed" > "$out"
  ''

{
  pkgs,
  lib,
  overlay,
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
      name = "overlay provides nitropod-libretro-probe";
      ok = overlayPkgs ? nitropod-libretro-probe;
    }
    {
      name = "overlay provides nitropodLib";
      ok = overlayPkgs ? nitropodLib;
    }
    {
      name = "overlay nitropodLib.mkRetroarchCore is a function";
      ok = overlayPkgs ? nitropodLib && builtins.isFunction overlayPkgs.nitropodLib.mkRetroarchCore;
    }
    {
      name = "nitropodLib.mkRoot is a function";
      ok = overlayPkgs ? nitropodLib && builtins.isFunction overlayPkgs.nitropodLib.mkRoot;
    }
  ];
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

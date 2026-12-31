{ overlayPkgs }:
[
  {
    name = "overlay provides nitropod-libretro-probe";
    ok = overlayPkgs ? nitropod-libretro-probe;
  }
  {
    name = "overlay nitropodLib.mkRetroarchCore is a function";
    ok = overlayPkgs ? nitropodLib && builtins.isFunction overlayPkgs.nitropodLib.mkRetroarchCore;
  }
]

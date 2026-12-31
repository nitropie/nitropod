{
  lib,
  stdenv,
}:
stdenv.mkDerivation {
  pname = "nitropod-libretro-probe";
  version = "0.1.0";

  src = ../../../../tools/plugins/retroarch/libretro-probe;
  dontUnpack = true;
  strictDeps = true;

  buildPhase = ''
    runHook preBuild
    $CC -std=c11 -O2 -Wall -Wextra -Werror ${../../../../tools/plugins/retroarch/libretro-probe}/nitropod-libretro-probe.c -o nitropod-libretro-probe -ldl -Wl,--no-as-needed -lm
    runHook postBuild
  '';

  installPhase = ''
    runHook preInstall
    install -Dm755 nitropod-libretro-probe "$out/bin/nitropod-libretro-probe"
    runHook postInstall
  '';

  meta = {
    description = "Standalone libretro core option probe for nitropod";
    license = lib.licenses.gpl3Only;
    platforms = lib.platforms.linux;
    mainProgram = "nitropod-libretro-probe";
  };
}

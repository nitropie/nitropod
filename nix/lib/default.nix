{
  pkgs,
  nitropod,
  probe ? pkgs.callPackage ../tools/plugins/retroarch/probe.nix { },
}:
let
  inherit (pkgs) lib;
  helpers = import ./helpers.nix { inherit pkgs lib; };
  generic = import ./generic.nix { inherit helpers; };
  standalone = import ./standalone.nix { inherit helpers; };
  yquake2 = import ./yquake2.nix { inherit helpers standalone; };
  ioquake3 = import ./ioquake3.nix { inherit helpers standalone; };
  retroarch = import ./retroarch.nix { inherit helpers nitropod probe; };
  presets = import ./presets.nix { inherit helpers; };
  root = import ./root.nix { inherit helpers nitropod; };
  uuid = import ./uuid.nix;
  validate = import ./validate.nix { inherit pkgs; };
in
{
  inherit (generic)
    mkSystemFile
    mkTool
    mkGenericExecutable
    mkGenericTemplate
    ;
  inherit (yquake2)
    mkYquake2Template
    ;
  inherit (ioquake3)
    mkIoquake3Template
    ;
  inherit (retroarch)
    mkRetroarchDistribution
    mkRetroarchCore
    mkRetroarchTemplate
    ;
  inherit (presets)
    mkPreset
    mkSystemIndex
    mkPresentation
    ;
  inherit (root) mkRoot;
  inherit (uuid) presetUuid presetNamespaceUuid;
  inherit (validate) mkValidateScript;
}

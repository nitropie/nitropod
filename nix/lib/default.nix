{
  pkgs,
  nitropod,
  probe ? pkgs.callPackage ../tools/plugins/retroarch/probe.nix { },
}:
let
  inherit (pkgs) lib;
  helpers = import ./helpers.nix { inherit pkgs lib; };
  catalog = import ./catalog.nix { inherit helpers; };
  generic = import ./plugins/generic.nix { inherit helpers; };
  standalone = import ./standalone.nix { inherit helpers; };
  yquake2 = import ./plugins/yquake2.nix { inherit helpers standalone; };
  ioquake3 = import ./plugins/ioquake3.nix { inherit helpers standalone; };
  re3 = import ./plugins/re3.nix { inherit helpers standalone; };
  retroarch = import ./plugins/retroarch.nix { inherit helpers nitropod probe; };
  presets = import ./presets.nix {
    inherit helpers;
    templateSchemas = map (plugin: plugin.templateSchema) [
      retroarch
      generic
      yquake2
      ioquake3
      re3
    ];
  };
  root = import ./root.nix { inherit helpers nitropod; };
  uuid = import ./uuid.nix;
  validate = import ./validate.nix { inherit pkgs; };
in
{
  inherit (catalog)
    mkSystemFile
    mkTool
    ;
  inherit (generic)
    mkGenericExecutable
    mkGenericTemplate
    ;
  inherit (yquake2)
    mkYquake2Template
    ;
  inherit (ioquake3)
    mkIoquake3Template
    ;
  inherit (re3)
    mkRe3Template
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

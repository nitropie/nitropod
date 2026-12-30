{
  pkgs,
  nitropod,
  mkLib,
  probe ? pkgs.callPackage ../tools/plugins/retroarch/probe.nix { },
}:
let
  scripts = import ./scripts.nix { inherit pkgs; };
  nitropodLib = mkLib {
    inherit pkgs nitropod probe;
  };
  inherit (nitropodLib)
    mkTool
    mkGenericExecutable
    mkRetroarchDistribution
    mkRetroarchCore
    mkRetroarchTemplate
    mkGenericTemplate
    mkYquake2Template
    mkIoquake3Template
    mkPreset
    mkSystemIndex
    mkRoot
    ;

  launchExec = pkgs.writeShellScript "nitropod-alias-ref-launch" "exit 0";
  baseConfig = pkgs.writeText "nitropod-alias-ref-retroarch.cfg" ''
    video_driver = "null"
  '';
  coreLibrary = pkgs.writeText "nitropod-alias-ref-core.so" "fixture core\n";

  aliasDistribution = mkRetroarchDistribution {
    name = "retroarch";
    release = "1.21.0";
    metadata = {
      distributionName = "RetroArch";
      semver = "1.21.0";
    };
    exec = "${launchExec}";
    baseConfig = "${baseConfig}";
  };

  gameGenieOption = {
    key = "game_genie";
    type = {
      enum = [
        "disabled"
        "enabled"
      ];
    };
    default = "disabled";
    metadata = {
      label = "Game Genie Add-On";
      category = "System";
    };
  };

  aliasFceumm = mkRetroarchCore {
    name = "fceumm";
    release = "fb919fb";
    metadata = {
      displayName = "FCEUmm";
    };
    library = "${coreLibrary}";
    supportedExtensions = [ "nes" ];
    optionDefs = [ gameGenieOption ];
    aliases = [
      "latest"
      "stable"
      "dev"
    ];
  };

  aliasNestopia = mkRetroarchCore {
    name = "nestopia";
    release = "1.4.0";
    metadata = {
      displayName = "Nestopia";
    };
    library = "${coreLibrary}";
    supportedExtensions = [ "nes" ];
    optionDefs = [ ];
  };

  aliasTool = mkTool {
    name = "gamemode";
    release = "1.8.2";
    exec = "${launchExec}";
  };

  aliasExecutable = mkGenericExecutable {
    name = "mupen64plus";
    release = "2.6.0";
    metadata = {
      displayName = "Mupen64Plus (standalone)";
    };
    exec = "${launchExec}";
  };

  aliasYquake2Exe = mkGenericExecutable {
    name = "yquake2";
    release = "1.0";
    metadata = {
      displayName = "Yamagi Quake II";
    };
    exec = "${launchExec}";
  };

  aliasIoquake3Exe = mkGenericExecutable {
    name = "ioquake3";
    release = "1.0";
    metadata = {
      displayName = "ioquake3";
    };
    exec = "${launchExec}";
  };

  aliasRetroarchTemplate = mkRetroarchTemplate {
    id = "alias-retroarch";
    system = "alias-retroarch";
    distribution = {
      choices = [ (aliasDistribution.aliasRef "latest") ];
      default = aliasDistribution.aliasRef "latest";
    };
    config = {
      exposed = [ ];
      fixed = { };
    };
    cores = {
      choices = [ (aliasFceumm.aliasRef "latest") ];
      default = aliasFceumm.aliasRef "latest";
      perCore = [
        {
          core = aliasFceumm.aliasRef "latest";
          exposed = [ (aliasFceumm.optionRef "game_genie") ];
          fixed = { };
        }
      ];
    };
  };

  aliasRetroarchPreset = mkPreset aliasRetroarchTemplate {
    name = "alias-default";
    selection = {
      distribution = (aliasDistribution.aliasRef "latest").value;
      core = (aliasFceumm.aliasRef "latest").value;
      "coreOptions.fceumm.game_genie" = "enabled";
    };
  };

  aliasGenericTemplate = mkGenericTemplate {
    id = "alias-generic";
    system = "alias-generic";
    executable = {
      choices = [ (aliasExecutable.aliasRef "latest") ];
      default = aliasExecutable.aliasRef "latest";
    };
    args = [ "%ROM%" ];
    options = {
      gamemode = {
        type = {
          enum = [
            "off"
            "on"
          ];
        };
        default = "off";
        metadata = {
          label = "Game mode";
        };
        apply = {
          on = [
            {
              action = "wrapWith";
              tool = aliasTool.aliasRef "latest";
            }
          ];
          off = [ ];
        };
      };
    };
    rules = [
      {
        id = "alias_gamemode_required";
        "if" = {
          path = "options.gamemode";
          equals = "on";
        };
        requires = {
          tool = aliasTool.aliasRef "latest";
        };
      }
    ];
  };

  aliasGenericPreset = mkPreset aliasGenericTemplate {
    name = "alias-generic-default";
    selection = {
      executable = (aliasExecutable.aliasRef "latest").value;
      "options.gamemode" = "on";
    };
  };

  aliasYquake2Template = mkYquake2Template {
    id = "alias-quake2";
    system = "alias-quake2";
    executables = {
      baseq2 = aliasYquake2Exe.aliasRef "latest";
    };
    defaultExtension = "baseq2";
    saveDir = "~/saves/alias-quake2";
  };

  aliasYquake2Preset = mkPreset aliasYquake2Template {
    name = "alias-quake2-default";
    selection = { };
  };

  aliasIoquake3Template = mkIoquake3Template {
    id = "alias-quake3";
    system = "alias-quake3";
    executable = aliasIoquake3Exe.aliasRef "latest";
    saveDir = "~/saves/alias-quake3";
  };

  aliasIoquake3Preset = mkPreset aliasIoquake3Template {
    name = "alias-quake3-default";
    selection = { };
  };

  aliasSystems = [
    (mkSystemIndex {
      system = "alias-retroarch";
      templates = [ aliasRetroarchTemplate ];
      presets = [ aliasRetroarchPreset ];
      systemDefault = aliasRetroarchPreset;
    })
    (mkSystemIndex {
      system = "alias-generic";
      templates = [ aliasGenericTemplate ];
      presets = [ aliasGenericPreset ];
      systemDefault = aliasGenericPreset;
    })
    (mkSystemIndex {
      system = "alias-quake2";
      templates = [ aliasYquake2Template ];
      presets = [ aliasYquake2Preset ];
      systemDefault = aliasYquake2Preset;
    })
    (mkSystemIndex {
      system = "alias-quake3";
      templates = [ aliasIoquake3Template ];
      presets = [ aliasIoquake3Preset ];
      systemDefault = aliasIoquake3Preset;
    })
  ];

  aliasRoot = mkRoot {
    catalog = [
      aliasDistribution
      aliasFceumm
      aliasNestopia
      aliasTool
      aliasExecutable
      aliasYquake2Exe
      aliasIoquake3Exe
    ];
    templates = [
      aliasRetroarchTemplate
      aliasGenericTemplate
      aliasYquake2Template
      aliasIoquake3Template
    ];
    systems = aliasSystems;
    presets = [
      aliasRetroarchPreset
      aliasGenericPreset
      aliasYquake2Preset
      aliasIoquake3Preset
    ];
  };

  rejects = expression: !(builtins.tryEval (builtins.deepSeq expression true)).success;

  aliasRefAssertion =
    let
      expected = kind: name: alias: {
        inherit kind name;
        release = alias;
        value = "${name}@${alias}";
      };
      shapeOk =
        aliasDistribution.aliasRef "latest" == expected "distribution" "retroarch" "latest"
        && aliasFceumm.aliasRef "latest" == expected "core" "fceumm" "latest"
        && aliasFceumm.aliasRef "stable" == expected "core" "fceumm" "stable"
        && aliasFceumm.aliasRef "dev" == expected "core" "fceumm" "dev"
        && aliasTool.aliasRef "latest" == expected "tool" "gamemode" "latest"
        && aliasExecutable.aliasRef "latest" == expected "executable" "mupen64plus" "latest"
        && aliasYquake2Exe.aliasRef "latest" == expected "executable" "yquake2" "latest";
      rejected = [
        (rejects (aliasDistribution.aliasRef "stable"))
        (rejects (aliasDistribution.aliasRef "unknown"))
        (rejects (aliasTool.aliasRef "stable"))
        (rejects (aliasExecutable.aliasRef "stable"))
        (rejects (aliasYquake2Exe.aliasRef "unknown"))
        (rejects (aliasFceumm.aliasRef "unknown"))
        (rejects (aliasFceumm.aliasRef "previous"))
        (rejects (aliasFceumm.aliasRef ""))
        (rejects (aliasFceumm.aliasRef 1))
      ];
      allRejected = pkgs.lib.all (item: item) rejected;
    in
    if shapeOk && allRejected then
      true
    else
      throw "nitropod-alias-ref-check: aliasRef assertions failed: shape=${builtins.toString shapeOk} rejected=${builtins.toJSON rejected}";

  coreChoicesMismatchRejection =
    rejects
      (mkRetroarchTemplate {
        id = "alias-mismatch";
        system = "alias-mismatch";
        distribution = {
          choices = [ (aliasDistribution.aliasRef "latest") ];
          default = aliasDistribution.aliasRef "latest";
        };
        config = {
          exposed = [ ];
          fixed = { };
        };
        cores = {
          choices = [
            (aliasFceumm.aliasRef "latest")
            (aliasNestopia.aliasRef "latest")
          ];
          default = aliasFceumm.aliasRef "latest";
          perCore = [
            {
              core = aliasNestopia.aliasRef "latest";
              exposed = [ (aliasFceumm.optionRef "game_genie") ];
              fixed = { };
            }
          ];
        };
      }).document;

  aliasRefMismatchAssertion =
    if coreChoicesMismatchRejection then
      true
    else
      throw "nitropod-alias-ref-check: perCore exposed option from a different core was accepted";
in
builtins.deepSeq aliasRefAssertion (
  builtins.deepSeq aliasRefMismatchAssertion (
    pkgs.runCommand "nitropod-alias-ref-check"
      {
        nativeBuildInputs = [ pkgs.python3 ];
      }
      ''
        set -euo pipefail
        PYTHONPATH=${scripts} python3 ${scripts}/alias_ref.py ${nitropod}/bin/nitropod ${aliasRoot} "$out"
      ''
  )
)

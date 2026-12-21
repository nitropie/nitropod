{
  pkgs,
  nitropod,
  mkLib,
}:
let
  nitropodLib = mkLib {
    inherit pkgs nitropod;
  };
  inherit (nitropodLib)
    mkSystemFile
    mkTool
    mkGenericExecutable
    mkRetroarchDistribution
    mkRetroarchCore
    mkRetroarchTemplate
    mkGenericTemplate
    mkPreset
    mkSystemIndex
    mkPresentation
    mkRoot
    ;

  retroarchExec = pkgs.writeText "nitropod-lib-check-retroarch" "#!/bin/sh\nexit 97\n";
  retroarchBaseConfig = pkgs.writeText "nitropod-lib-check-retroarch.cfg" ''
    video_driver = "null"
  '';
  fceummLibrary = pkgs.writeText "nitropod-lib-check-fceumm.so" "fixture fceumm core\n";
  nestopiaLibrary = pkgs.writeText "nitropod-lib-check-nestopia.so" "fixture nestopia core\n";
  systemFileFixture = pkgs.writeText "nitropod-lib-check-gamegenie.nes" "fixture gamegenie\n";
  toolExec = pkgs.writeText "nitropod-lib-check-gamemoderun" "#!/bin/sh\nexit 98\n";
  executableExec = pkgs.writeText "nitropod-lib-check-mupen64plus" "#!/bin/sh\nexit 99\n";

  distributionArgs = {
    name = "retroarch";
    release = "1.21.0";
    metadata = {
      distributionName = "RetroArch";
      semver = "1.21.0";
      releasedAt = "2025-04-29";
      gitRepo = "https://github.com/libretro/RetroArch";
      gitCommitSha1 = "0000000000000000000000000000000000000000";
    };
    exec = "${retroarchExec}";
    baseConfig = "${retroarchBaseConfig}";
    optionDefs = [
      {
        key = "video_threaded";
        type = {
          enum = [
            "true"
            "false"
          ];
        };
        default = "false";
        metadata = {
          label = "Threaded Video";
          category = "video";
        };
      }
      {
        key = "video_hard_sync";
        type = {
          enum = [
            "true"
            "false"
          ];
        };
        default = "false";
        metadata = {
          label = "Hard Sync";
          category = "video";
        };
      }
    ];
  };

  distribution = mkRetroarchDistribution distributionArgs;

  placementRejects = expression: !(builtins.tryEval (builtins.deepSeq expression true)).success;

  placementDocument =
    (mkRetroarchDistribution (
      distributionArgs
      // {
        configPlacement = {
          postIncludeKeys = [
            "savefile_directory"
            "savestate_directory"
          ];
        };
      }
    )).document;

  emptyPlacementDocument =
    (mkRetroarchDistribution (
      distributionArgs
      // {
        configPlacement = {
          postIncludeKeys = [ ];
        };
      }
    )).document;

  placementAssertion =
    let
      absentOk = !(distribution.document ? configPlacement);
      presentOk =
        placementDocument.configPlacement.postIncludeKeys == [
          "savefile_directory"
          "savestate_directory"
        ];
      emptyOk =
        emptyPlacementDocument ? configPlacement
        && emptyPlacementDocument.configPlacement.postIncludeKeys == [ ];
      invalidCases = [
        (distributionArgs // { configPlacement = { }; })
        (
          distributionArgs
          // {
            configPlacement = {
              postIncludeKeys = [ "" ];
            };
          }
        )
        (
          distributionArgs
          // {
            configPlacement = {
              postIncludeKeys = [ "   " ];
            };
          }
        )
        (
          distributionArgs
          // {
            configPlacement = {
              postIncludeKeys = [ "bad=key" ];
            };
          }
        )
        (
          distributionArgs
          // {
            configPlacement = {
              postIncludeKeys = [
                "savefile_directory"
                "savefile_directory"
              ];
            };
          }
        )
        (
          distributionArgs
          // {
            configPlacement = {
              postIncludeKeys = [ "savefile_directory" ];
              unknown = true;
            };
          }
        )
        (
          distributionArgs
          // {
            configPlacement = {
              postIncludeKeys = [ 1 ];
            };
          }
        )
      ];
      invalidOk = pkgs.lib.all (
        args: placementRejects (mkRetroarchDistribution args).document
      ) invalidCases;
    in
    if absentOk && presentOk && emptyOk && invalidOk then
      true
    else
      throw "nitropod-lib-check: configPlacement assertions failed: absent=${builtins.toString absentOk} present=${builtins.toString presentOk} empty=${builtins.toString emptyOk} invalid=${builtins.toString invalidOk}";

  nullLaunchTemplate = mkRetroarchTemplate (
    retroarchTemplateArgs
    // {
      launch = {
        stdin = "null";
      };
    }
  );

  inheritLaunchTemplate = mkRetroarchTemplate (
    retroarchTemplateArgs
    // {
      launch = {
        stdin = "inherit";
      };
    }
  );

  launchAssertion =
    let
      baselineJson = builtins.toJSON retroarchTemplate.document;
      nullOk = nullLaunchTemplate.document.launch == { stdin = "null"; };
      absentOk = !(retroarchTemplate.document ? launch);
      nullOptOk =
        builtins.toJSON (mkRetroarchTemplate (retroarchTemplateArgs // { launch = null; })).document
        == baselineJson;
      inheritOk =
        !(inheritLaunchTemplate.document ? launch)
        && builtins.toJSON inheritLaunchTemplate.document == baselineJson;
      invalidCases = [
        (retroarchTemplateArgs // { launch = { }; })
        (
          retroarchTemplateArgs
          // {
            launch = {
              stdin = "bogus";
            };
          }
        )
        (
          retroarchTemplateArgs
          // {
            launch = {
              stdin = "null";
              extra = true;
            };
          }
        )
        (
          retroarchTemplateArgs
          // {
            launch = {
              stdin = 1;
            };
          }
        )
        (retroarchTemplateArgs // { launch = "null"; })
      ];
      invalidOk = pkgs.lib.all (args: placementRejects (mkRetroarchTemplate args).document) invalidCases;
    in
    if nullOk && absentOk && nullOptOk && inheritOk && invalidOk then
      true
    else
      throw "nitropod-lib-check: launch assertions failed: null=${builtins.toString nullOk} absent=${builtins.toString absentOk} nullOpt=${builtins.toString nullOptOk} inherit=${builtins.toString inheritOk} invalid=${builtins.toString invalidOk}";

  fceummOptionDef = {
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
      category = "system";
    };
  };

  fceumm = mkRetroarchCore {
    name = "fceumm";
    release = "fb919fb";
    metadata = {
      displayName = "Nintendo - NES / Famicom (FCEUmm)";
      corename = "FCEUmm";
      license = "GPL-2.0-or-later";
      authors = [
        "FCEU Team"
        "CaH4e3"
      ];
      gitRepo = "https://github.com/libretro/libretro-fceumm";
      gitCommitSha1 = "fb919fb6fa881aaa6279b765d480220579e5c606";
    };
    library = "${fceummLibrary}";
    supportedExtensions = [
      "nes"
      "zip"
    ];
    optionDefs = [ fceummOptionDef ];
    aliases = [
      "latest"
      "stable"
      "dev"
    ];
  };

  nestopia = mkRetroarchCore {
    name = "nestopia";
    release = "1.4.0";
    metadata = {
      displayName = "Nintendo - NES / Famicom (Nestopia)";
    };
    library = "${nestopiaLibrary}";
    supportedExtensions = [ "nes" ];
    optionDefs = [ ];
  };

  systemFile = mkSystemFile {
    id = "gamegenie-rom";
    path = "${systemFileFixture}";
    metadata = {
      name = "Game Genie add-on cartridge";
    };
  };

  tool = mkTool {
    name = "gamemode";
    release = "1.8.2";
    exec = "${toolExec}";
  };

  executable = mkGenericExecutable {
    name = "mupen64plus";
    release = "2.6.0";
    metadata = {
      displayName = "Mupen64Plus (standalone)";
    };
    exec = "${executableExec}";
  };

  fceummOptionRef = fceumm.optionRef "game_genie";

  retroarchTemplateArgs = {
    id = "test-retroarch";
    system = "test";
    distribution = {
      choices = [ distribution.ref ];
      default = distribution.ref;
    };
    config = {
      exposed = [
        "video_threaded"
        "video_hard_sync"
      ];
      fixed = {
        run_ahead_enabled = "true";
      };
    };
    cores = {
      choices = [
        fceumm.ref
        nestopia.ref
      ];
      default = fceumm.ref;
      perCore = [
        {
          core = fceumm.ref;
          exposed = [ fceummOptionRef ];
          fixed = { };
        }
        {
          core = nestopia.ref;
          exposed = [ ];
          fixed = { };
        }
      ];
    };
    systemFiles = [
      {
        slot = "gamegenie";
        linkName = "gamegenie.nes";
        required = false;
        choices = [ systemFile.ref ];
        default = null;
      }
    ];
    rules = [
      {
        id = "game_genie_rom_required";
        "if" = {
          path = "coreOptions.fceumm.game_genie";
          equals = "enabled";
        };
        requires = {
          path = "systemFiles.gamegenie";
        };
      }
      {
        id = "threaded_requires_hard_sync_off";
        "if" = {
          path = "config.video_threaded";
          equals = "true";
        };
        implies = {
          path = "config.video_hard_sync";
          equals = "false";
        };
      }
    ];
  };

  retroarchTemplate = mkRetroarchTemplate retroarchTemplateArgs;

  genericTemplateArgs = {
    id = "test-generic";
    system = "test";
    executable = {
      choices = [ executable.ref ];
      default = executable.ref;
    };
    args = [
      "--fullscreen"
      "%ROM%"
    ];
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
              tool = tool.ref;
            }
          ];
          off = [ ];
        };
      };
    };
    rules = [
      {
        id = "gamemode_required";
        "if" = {
          path = "options.gamemode";
          equals = "on";
        };
        requires = {
          tool = tool.ref;
        };
      }
    ];
  };

  genericTemplate = mkGenericTemplate genericTemplateArgs;

  presentationRetroarch = mkPresentation retroarchTemplate {
    rows = [
      {
        path = "distribution";
        label = "Distribution";
      }
      {
        path = "config.video_threaded";
        label = "Threaded video";
        widget = "switch";
        on = "true";
        off = "false";
        group = "Video";
      }
      {
        path = "config.video_hard_sync";
        label = "Hard sync";
        widget = "switch";
        on = "true";
        off = "false";
        group = "Video";
      }
      {
        path = "core";
        label = "Emulator core";
      }
      {
        path = "coreOptions.fceumm.game_genie";
        label = "Lock-on Game Genie";
        widget = "switch";
        on = "enabled";
        off = "disabled";
        group = "Cheats";
      }
      {
        path = "systemFiles.gamegenie";
        label = "Game Genie ROM";
        values = {
          "gamegenie-rom" = "Game Genie (1990)";
          "null" = "None";
        };
      }
    ];
    errors = {
      game_genie_rom_required = "Lock-on Game Genie needs the Game Genie ROM.";
      threaded_requires_hard_sync_off = "Threaded video needs hard sync off.";
    };
  };

  presentationGeneric = mkPresentation genericTemplate {
    rows = [
      {
        path = "executable";
        label = "Emulator";
      }
      {
        path = "options.gamemode";
        label = "Game mode";
        widget = "switch";
        on = "on";
        off = "off";
        group = "General";
      }
    ];
    errors = {
      gamemode_required = "Game mode needs gamemode.";
    };
  };

  defaultPreset = mkPreset retroarchTemplate {
    name = "test-default";
    aliases = [ "lr-test-default" ];
    selection = {
      "config.video_threaded" = "true";
      "config.video_hard_sync" = "false";
    };
  };
  gamegeniePreset = mkPreset retroarchTemplate {
    name = "test-gamegenie";
    aliases = [ "lr-test-gamegenie" ];
    selection = {
      "coreOptions.fceumm.game_genie" = "enabled";
      "systemFiles.gamegenie" = "gamegenie-rom";
    };
  };
  genericPreset = mkPreset genericTemplate {
    name = "test-generic";
    aliases = [ ];
    selection = {
      "options.gamemode" = "on";
    };
  };

  systemIndex = mkSystemIndex {
    system = "test";
    templates = [
      retroarchTemplate
      genericTemplate
    ];
    presets = [
      defaultPreset
      gamegeniePreset
      genericPreset
    ];
    systemDefault = defaultPreset;
  };

  root = mkRoot {
    catalog = [
      distribution
      fceumm
      nestopia
      systemFile
      tool
      executable
    ];
    templates = [
      retroarchTemplate
      genericTemplate
    ];
    presentations = [
      presentationRetroarch
      presentationGeneric
    ];
    systems = [ systemIndex ];
    presets = [
      defaultPreset
      gamegeniePreset
      genericPreset
    ];
  };

  evalFailureAssertion =
    let
      result = builtins.tryEval (
        builtins.deepSeq
          (mkRetroarchTemplate (
            retroarchTemplateArgs
            // {
              distribution = retroarchTemplateArgs.distribution // {
                choices = [ "retroarch@1.21.0" ];
              };
            }
          )).document
          true
      );
    in
    if result.success then
      throw "nitropod-lib-check: raw string where a ref is expected unexpectedly evaluated"
    else
      true;
in
builtins.deepSeq evalFailureAssertion (
  builtins.deepSeq placementAssertion (
    builtins.deepSeq launchAssertion (
      pkgs.runCommand "nitropod-lib-check"
        {
          nativeBuildInputs = [ pkgs.python3 ];
        }
        ''
          set -euo pipefail
          export HOME="$TMPDIR/home"
          export XDG_RUNTIME_DIR="$TMPDIR/runtime"
          mkdir -p "$HOME" "$XDG_RUNTIME_DIR"
          chmod 700 "$XDG_RUNTIME_DIR"
          python3 ${./lib.py} ${nitropod}/bin/nitropod ${root} "$out" \
            ${nullLaunchTemplate.file} ${inheritLaunchTemplate.file}
        ''
    )
  )
)

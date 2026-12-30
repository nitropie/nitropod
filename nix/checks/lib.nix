{
  pkgs,
  nitropod,
  mkLib,
  probe ? pkgs.callPackage ../tools/plugins/retroarch/probe.nix { },
  fixtures ? import ./probe-fixtures.nix { inherit pkgs; },
}:
let
  scripts = import ./scripts.nix { inherit pkgs; };
  nitropodLib = mkLib {
    inherit pkgs nitropod probe;
  };
  inherit (nitropodLib)
    mkSystemFile
    mkTool
    mkGenericExecutable
    mkYquake2Template
    mkIoquake3Template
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

  yquake2Exe = mkGenericExecutable {
    name = "yquake2";
    release = "1.0";
    metadata = {
      displayName = "Yamagi Quake II";
    };
    exec = "${executableExec}";
  };

  yquake2Template = mkYquake2Template {
    id = "quake2-yquake2";
    system = "quake2";
    executables = {
      baseq2 = yquake2Exe.ref;
    };
    defaultExtension = "baseq2";
    saveDir = "~/saves/ports/quake2";
    options = {
      resolution = {
        type = {
          enum = [
            "1280x720"
            "640x480"
          ];
        };
        default = "1280x720";
        metadata = {
          label = "Resolution";
          category = "Video";
          valueLabels = {
            "1280x720" = "720p";
            "640x480" = "480p";
          };
        };
      };
    };
  };

  yquake2Preset = mkPreset yquake2Template {
    name = "Default";
    selection = { };
  };

  yquake2Presentation = mkPresentation yquake2Template {
    rows = [ ];
    errors = { };
  };

  ioquake3Exe = mkGenericExecutable {
    name = "ioquake3";
    release = "1.0";
    metadata = {
      displayName = "ioquake3";
    };
    exec = "${executableExec}";
  };

  ioquake3Template = mkIoquake3Template {
    id = "quake3-ioquake3";
    system = "quake3";
    executable = ioquake3Exe.ref;
    saveDir = "~/saves/ports/quake3";
    options = {
      renderer = {
        type = {
          enum = [
            "opengl2"
            "opengl1"
          ];
        };
        default = "opengl2";
        metadata = {
          label = "Renderer";
          category = "Video";
        };
      };
    };
  };

  ioquake3Preset = mkPreset ioquake3Template {
    name = "Default";
    selection = { };
  };

  ioquake3Presentation = mkPresentation ioquake3Template {
    rows = [ ];
    errors = { };
  };

  standaloneRoot = mkRoot {
    catalog = [
      yquake2Exe
      ioquake3Exe
    ];
    templates = [
      yquake2Template
      ioquake3Template
    ];
    presets = [
      yquake2Preset
      ioquake3Preset
    ];
    presentations = [
      yquake2Presentation
      ioquake3Presentation
    ];
    systems = [
      (mkSystemIndex {
        system = "quake2";
        templates = [ yquake2Template ];
        presets = [ yquake2Preset ];
        systemDefault = yquake2Preset;
      })
      (mkSystemIndex {
        system = "quake3";
        templates = [ ioquake3Template ];
        presets = [ ioquake3Preset ];
        systemDefault = ioquake3Preset;
      })
    ];
  };

  ioquake3Assertion =
    let
      validOk =
        ioquake3Template.document.schema == "nitropod.ioquake3.template"
        && ioquake3Template.document.homePath == "ioquake3"
        && ioquake3Preset.document.template == "quake3-ioquake3"
        && ioquake3Presentation.document.template == "quake3-ioquake3";
      invalidCases = [
        {
          id = "q3";
          system = "quake3";
          executable = ioquake3Exe.ref;
          saveDir = "relative/saves";
        }
        {
          id = "q3";
          system = "quake3";
          executable = ioquake3Exe.ref;
          saveDir = "~/saves";
          homePath = "../bad";
        }
        {
          id = "q3";
          system = "quake3";
          executable = ioquake3Exe.ref;
          saveDir = "~/saves";
          homePath = "a/b";
        }
      ];
      invalidOk = pkgs.lib.all (args: placementRejects (mkIoquake3Template args).document) invalidCases;
    in
    if validOk && invalidOk then
      true
    else
      throw "nitropod-lib-check: ioquake3 assertions failed: valid=${builtins.toString validOk} invalid=${builtins.toString invalidOk}";

  yquake2Assertion =
    let
      validOk =
        yquake2Template.document.schema == "nitropod.yquake2.template"
        && yquake2Template.document.cfgDir == "yquake2"
        && yquake2Preset.document.template == "quake2-yquake2"
        && yquake2Presentation.document.template == "quake2-yquake2";
      invalidCases = [
        {
          id = "q2";
          system = "quake2";
          executables = { };
          defaultExtension = "baseq2";
          saveDir = "~/saves";
        }
        {
          id = "q2";
          system = "quake2";
          executables = {
            baseq2 = yquake2Exe.ref;
          };
          defaultExtension = "rogue";
          saveDir = "~/saves";
        }
        {
          id = "q2";
          system = "quake2";
          executables = {
            baseq2 = yquake2Exe.ref;
          };
          defaultExtension = "baseq2";
          saveDir = "relative/saves";
        }
        {
          id = "q2";
          system = "quake2";
          executables = {
            baseq2 = yquake2Exe.ref;
          };
          defaultExtension = "baseq2";
          saveDir = "~/saves";
          cfgDir = "../bad";
        }
      ];
      invalidOk = pkgs.lib.all (args: placementRejects (mkYquake2Template args).document) invalidCases;
    in
    if validOk && invalidOk then
      true
    else
      throw "nitropod-lib-check: yquake2 assertions failed: valid=${builtins.toString validOk} invalid=${builtins.toString invalidOk}";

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

  probeFixture = name: "${fixtures}/${name}.so";

  probedCore = mkRetroarchCore {
    name = "probed";
    release = "1.0";
    metadata = {
      displayName = "Probed Fixture Core";
      corename = "ProbedCore";
      license = "MIT";
      authors = [ "Fixture Author" ];
      description = "Probed fixture core";
    };
    library = probeFixture "v2_intl";
    supportedExtensions = [
      "bin"
      "rom"
    ];
    probe = {
      enable = true;
      timeout = 7;
    };
    add = [
      {
        key = "manual_only";
        type = {
          enum = [
            "off"
            "on"
          ];
        };
        default = "off";
        metadata = {
          label = "Manual Only";
          description = "Manual add option";
          valueLabels = {
            off = "Off Manual";
            on = "On Manual";
          };
        };
        apply = {
          on = [
            {
              action = "addArgs";
              args = [
                "--manual"
                "value"
              ];
            }
          ];
        };
      }
    ];
    patch = {
      audio_latency = {
        addValues = [ "medium" ];
        default = "medium";
        metadata = {
          label = "Patched latency";
          description = "Patched description";
          category = "Patched category";
          valueLabels.medium = "Medium Patched";
        };
        apply = {
          medium = [
            {
              action = "contentSuffix";
              suffix = ".medium";
            }
          ];
        };
      };
      no_category = {
        metadata.valueLabels.manual = "Manual Choice";
      };
    };
    aliases = [
      "latest"
      "stable"
    ];
  };

  initCore = mkRetroarchCore {
    name = "init_core";
    release = "1.0";
    metadata = {
      displayName = "Init Fixture Core";
    };
    library = probeFixture "init_only";
    supportedExtensions = [ ];
    probe = {
      enable = true;
      allowInit = true;
      timeout = 6;
    };
  };

  zeroCore = mkRetroarchCore {
    name = "zero_core";
    release = "1.0";
    metadata = {
      displayName = "Zero Fixture Core";
    };
    library = probeFixture "init_only";
    supportedExtensions = [ ];
    probe = true;
  };

  noisyCore = mkRetroarchCore {
    name = "noisy_core";
    release = "1.0";
    metadata = {
      displayName = "Noisy Fixture Core";
    };
    library = probeFixture "noisy";
    supportedExtensions = [ ];
    probe = true;
  };

  legacyCore = mkRetroarchCore {
    name = "legacy_core";
    release = "1.0";
    metadata = {
      displayName = "Legacy Fixture Core";
    };
    library = probeFixture "variables";
    supportedExtensions = [ ];
    probe = true;
  };

  engineFlavorsCore = mkRetroarchCore {
    name = "flavors-fixture";
    release = "1.0";
    metadata = {
      displayName = "Flavors Fixture Core";
    };
    library = "${fceummLibrary}";
    engine = "vice";
    flavors = {
      x64 = {
        library = "${fceummLibrary}";
      };
      xvic = {
        library = "${nestopiaLibrary}";
        libretroDirectory = "/opt/cores/xvic";
      };
    };
    supportedExtensions = [
      "pak"
      "game"
    ];
    optionDefs = [ ];
  };

  probedTemplateArgs = {
    id = "test-probed";
    system = "test";
    distribution = {
      choices = [ distribution.ref ];
      default = distribution.ref;
    };
    config = {
      exposed = [ ];
      fixed = { };
    };
    cores = {
      choices = [ probedCore.ref ];
      default = probedCore.ref;
      perCore = [
        {
          core = probedCore.ref;
          exposed = [
            (probedCore.optionRef "audio_latency")
            (probedCore.optionRef "no_category")
            (probedCore.optionRef "manual_only")
          ];
          fixed = {
            video_driver = "vk";
          };
        }
      ];
    };
    systemFiles = [ ];
    rules = [
      {
        id = "probed_high_audio_implies_special";
        "if" = {
          path = "coreOptions.probed.audio_latency";
          equals = "high";
        };
        implies = {
          path = "coreOptions.probed.video_driver";
          equals = "special";
        };
      }
      {
        id = "probed_manual_choice_when";
        when = [
          {
            path = "coreOptions.probed.no_category";
            equals = "manual";
          }
        ];
        "if" = {
          path = "coreOptions.probed.audio_latency";
          equals = "high";
        };
        requires = {
          path = "coreOptions.probed.video_driver";
        };
      }
    ];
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

  probedTemplate = mkRetroarchTemplate probedTemplateArgs;

  probedPresentation = mkPresentation probedTemplate {
    rows = [
      {
        path = "distribution";
        label = "Distribution";
      }
      {
        path = "core";
        label = "Emulator core";
      }
      {
        path = "coreOptions.probed.audio_latency";
        label = "Audio latency";
        widget = "choice";
      }
      {
        path = "coreOptions.probed.no_category";
        label = "No category";
        widget = "choice";
        values = {
          manual = "Presentation Manual";
        };
      }
      {
        path = "coreOptions.probed.manual_only";
        label = "Manual add";
        widget = "choice";
      }
    ];
    errors = {
      probed_high_audio_implies_special = "High audio needs special driver.";
      probed_manual_choice_when = "Manual choice needs audio.";
    };
  };

  probedPreset = mkPreset probedTemplate {
    name = "probed-default";
    aliases = [ ];
    selection = { };
  };
  probedSystemIndex = mkSystemIndex {
    system = "test";
    templates = [ probedTemplate ];
    presets = [ probedPreset ];
    systemDefault = probedPreset;
  };
  probedRoot = mkRoot {
    catalog = [
      distribution
      probedCore
      initCore
      zeroCore
      noisyCore
      legacyCore
    ];
    templates = [ probedTemplate ];
    presentations = [ probedPresentation ];
    systems = [ probedSystemIndex ];
    presets = [ probedPreset ];
  };

  failureProbedBase = {
    name = "failure_probed";
    release = "1.0";
    metadata.displayName = "Failure Probed Core";
    library = probeFixture "v2_intl";
    probe = {
      enable = true;
      timeout = 2;
    };
  };

  stalePatchCore = mkRetroarchCore (
    failureProbedBase
    // {
      patch = {
        missing_option = {
          default = "gl";
        };
      };
    }
  );

  redundantAddCore = mkRetroarchCore (
    failureProbedBase
    // {
      add = [
        {
          key = "video_driver";
          type.enum = [
            "gl"
            "vk"
          ];
          default = "gl";
          metadata.label = "Duplicate";
        }
      ];
    }
  );

  redundantAddValuesCore = mkRetroarchCore (
    failureProbedBase
    // {
      patch = {
        video_driver.addValues = [ "gl" ];
      };
    }
  );

  crashProbeCore = mkRetroarchCore {
    name = "crash_probe";
    release = "1.0";
    metadata.displayName = "Crash Probe Core";
    library = probeFixture "crash_setenv";
    probe = {
      enable = true;
      timeout = 2;
    };
  };

  timeoutProbeCore = mkRetroarchCore {
    name = "timeout_probe";
    release = "1.0";
    metadata.displayName = "Timeout Probe Core";
    library = probeFixture "hang_setenv";
    probe = {
      enable = true;
      timeout = 1;
    };
  };

  failureTemplateBase = core: {
    id = "failure-template";
    system = "test";
    distribution = {
      choices = [ distribution.ref ];
      default = distribution.ref;
    };
    config = {
      exposed = [ ];
      fixed = { };
    };
    cores = {
      choices = [ core.ref ];
      default = core.ref;
      perCore = [ ];
    };
    rules = [ ];
  };

  failureTemplate =
    core: extra:
    let
      base = failureTemplateBase core;
    in
    base
    // {
      cores = base.cores // (extra.cores or { });
    }
    // builtins.removeAttrs extra [ "cores" ];

  failureRoot =
    {
      core,
      templateArgs,
    }:
    let
      template = mkRetroarchTemplate templateArgs;
      preset = mkPreset template {
        name = "failure-default";
        aliases = [ ];
        selection = { };
      };
      index = mkSystemIndex {
        system = "test";
        templates = [ template ];
        presets = [ preset ];
        systemDefault = preset;
      };
    in
    mkRoot {
      catalog = [
        distribution
        core
      ];
      templates = [ template ];
      systems = [ index ];
      presets = [ preset ];
    };

  failureRuleTemplate = core: rules: failureTemplate core { inherit rules; };

  manualMissingExposedRef = {
    kind = "core-option";
    core = fceumm.ref;
    key = "missing_exposed";
    value = "${fceumm.ref.value}#missing_exposed";
  };

  manualMissingExposedRoot = failureRoot {
    core = fceumm;
    templateArgs = failureTemplate fceumm {
      cores = {
        choices = [ fceumm.ref ];
        default = fceumm.ref;
        perCore = [
          {
            core = fceumm.ref;
            exposed = [ manualMissingExposedRef ];
            fixed = { };
          }
        ];
      };
    };
  };

  probedMissingExposedRoot = failureRoot {
    core = probedCore;
    templateArgs = failureTemplate probedCore {
      cores = {
        choices = [ probedCore.ref ];
        default = probedCore.ref;
        perCore = [
          {
            core = probedCore.ref;
            exposed = [ (probedCore.optionRef "missing_exposed") ];
            fixed = { };
          }
        ];
      };
    };
  };

  manualUnknownFixedRoot = failureRoot {
    core = fceumm;
    templateArgs = failureTemplate fceumm {
      cores = {
        choices = [ fceumm.ref ];
        default = fceumm.ref;
        perCore = [
          {
            core = fceumm.ref;
            exposed = [ ];
            fixed = {
              missing_fixed = "on";
            };
          }
        ];
      };
    };
  };

  probedUnknownFixedRoot = failureRoot {
    core = probedCore;
    templateArgs = failureTemplate probedCore {
      cores = {
        choices = [ probedCore.ref ];
        default = probedCore.ref;
        perCore = [
          {
            core = probedCore.ref;
            exposed = [ ];
            fixed = {
              missing_fixed = "on";
            };
          }
        ];
      };
    };
  };

  manualInvalidFixedValueRoot = failureRoot {
    core = fceumm;
    templateArgs = failureTemplate fceumm {
      cores = {
        choices = [ fceumm.ref ];
        default = fceumm.ref;
        perCore = [
          {
            core = fceumm.ref;
            exposed = [ ];
            fixed = {
              game_genie = "invalid";
            };
          }
        ];
      };
    };
  };

  probedInvalidFixedValueRoot = failureRoot {
    core = probedCore;
    templateArgs = failureTemplate probedCore {
      cores = {
        choices = [ probedCore.ref ];
        default = probedCore.ref;
        perCore = [
          {
            core = probedCore.ref;
            exposed = [ ];
            fixed = {
              video_driver = "invalid";
            };
          }
        ];
      };
    };
  };

  manualRuleUnknownOptionRoot = failureRoot {
    core = fceumm;
    templateArgs = failureRuleTemplate fceumm [
      {
        id = "manual_rule";
        "if" = {
          path = "coreOptions.fceumm.missing_option";
          equals = "enabled";
        };
        implies = {
          path = "coreOptions.fceumm.game_genie";
          equals = "disabled";
        };
      }
    ];
  };

  probedRuleUnknownOptionRoot = failureRoot {
    core = probedCore;
    templateArgs = failureRuleTemplate probedCore [
      {
        id = "probed_rule";
        "if" = {
          path = "coreOptions.probed.missing_option";
          equals = "high";
        };
        implies = {
          path = "coreOptions.probed.video_driver";
          equals = "special";
        };
      }
    ];
  };

  manualRuleInvalidValueRoot = failureRoot {
    core = fceumm;
    templateArgs = failureRuleTemplate fceumm [
      {
        id = "manual_rule";
        "if" = {
          path = "coreOptions.fceumm.game_genie";
          equals = "invalid";
        };
        implies = {
          path = "coreOptions.fceumm.game_genie";
          equals = "disabled";
        };
      }
    ];
  };

  probedRuleInvalidValueRoot = failureRoot {
    core = probedCore;
    templateArgs = failureRuleTemplate probedCore [
      {
        id = "probed_rule";
        "if" = {
          path = "coreOptions.probed.audio_latency";
          equals = "invalid";
        };
        implies = {
          path = "coreOptions.probed.video_driver";
          equals = "special";
        };
      }
    ];
  };

  manualRuleRequiresUnknownRoot = failureRoot {
    core = fceumm;
    templateArgs = failureRuleTemplate fceumm [
      {
        id = "manual_core_requires_missing";
        "if" = {
          path = "config.video_threaded";
          equals = "true";
        };
        requires = {
          path = "coreOptions.fceumm.missing_requires";
        };
      }
    ];
  };

  probedRuleImpliesUnknownRoot = failureRoot {
    core = probedCore;
    templateArgs = failureRuleTemplate probedCore [
      {
        id = "probed_high_audio_implies_special";
        "if" = {
          path = "coreOptions.probed.audio_latency";
          equals = "high";
        };
        implies = {
          path = "coreOptions.probed.missing_implies";
          equals = "special";
        };
      }
    ];
  };

  probedRuleWhenUnknownRoot = failureRoot {
    core = probedCore;
    templateArgs = failureRuleTemplate probedCore [
      {
        id = "probed_manual_choice_when";
        when = [
          {
            path = "coreOptions.probed.missing_when";
            equals = "manual";
          }
        ];
        "if" = {
          path = "coreOptions.probed.audio_latency";
          equals = "high";
        };
        requires = {
          path = "coreOptions.probed.video_driver";
        };
      }
    ];
  };

  probedRuleRequiresUnknownRoot = failureRoot {
    core = probedCore;
    templateArgs = failureRuleTemplate probedCore [
      {
        id = "probed_manual_choice_when";
        when = [
          {
            path = "coreOptions.probed.no_category";
            equals = "manual";
          }
        ];
        "if" = {
          path = "coreOptions.probed.audio_latency";
          equals = "high";
        };
        requires = {
          path = "coreOptions.probed.missing_requires";
        };
      }
    ];
  };

  rootFailureBase = [
    "nitropod-root: system index validation failed:"
    "\"code\": \"invalid_document\""
    "nitropod.retroarch.template"
    "templates/test/failure-template.json"
  ];

  expectedFailures = [
    {
      name = "stale_patch";
      drv = stalePatchCore.file;
      exitCode = 78;
      entries = [
        "\"code\": \"stale_patch\""
        "patch references unknown probed option"
        "missing_option"
      ];
    }
    {
      name = "redundant_add";
      drv = redundantAddCore.file;
      exitCode = 78;
      entries = [
        "\"code\": \"redundant_add\""
        "add option"
        "video_driver"
        "already reported by the probe"
      ];
    }
    {
      name = "redundant_patch_value";
      drv = redundantAddValuesCore.file;
      exitCode = 78;
      entries = [
        "\"code\": \"redundant_patch_value\""
        "patch for option"
        "video_driver"
        "adds value"
        "gl"
        "already in the probed enum"
      ];
    }
    {
      name = "probe_crash";
      drv = crashProbeCore.file;
      exitCode = 139;
      entries = [
        "Segmentation fault"
        "crash_setenv.so"
        "--timeout 2"
      ];
    }
    {
      name = "probe_timeout";
      drv = timeoutProbeCore.file;
      exitCode = 124;
      entries = [
        "nitropod-libretro-probe: timed out"
      ];
    }
    {
      name = "manual_missing_exposed";
      drv = manualMissingExposedRoot;
      exitCode = 1;
      entries = rootFailureBase ++ [
        "fceumm@fb919fb"
        "exposes unknown option"
        "missing_exposed"
      ];
    }
    {
      name = "probed_missing_exposed";
      drv = probedMissingExposedRoot;
      exitCode = 1;
      entries = rootFailureBase ++ [
        "probed@1.0"
        "exposes unknown option"
        "missing_exposed"
      ];
    }
    {
      name = "manual_unknown_fixed";
      drv = manualUnknownFixedRoot;
      exitCode = 1;
      entries = rootFailureBase ++ [
        "fceumm@fb919fb"
        "fixes unknown option"
        "missing_fixed"
        "to value"
      ];
    }
    {
      name = "probed_unknown_fixed";
      drv = probedUnknownFixedRoot;
      exitCode = 1;
      entries = rootFailureBase ++ [
        "probed@1.0"
        "fixes unknown option"
        "missing_fixed"
        "to value"
      ];
    }
    {
      name = "manual_invalid_fixed_value";
      drv = manualInvalidFixedValueRoot;
      exitCode = 1;
      entries = rootFailureBase ++ [
        "fceumm@fb919fb"
        "fixes option"
        "game_genie"
        "to unknown value"
        "invalid"
      ];
    }
    {
      name = "probed_invalid_fixed_value";
      drv = probedInvalidFixedValueRoot;
      exitCode = 1;
      entries = rootFailureBase ++ [
        "probed@1.0"
        "fixes option"
        "video_driver"
        "to unknown value"
        "invalid"
      ];
    }
    {
      name = "manual_rule_unknown_option";
      drv = manualRuleUnknownOptionRoot;
      exitCode = 1;
      entries = rootFailureBase ++ [
        "manual_rule"
        "references unknown option"
        "missing_option"
        "fceumm@fb919fb"
        "with value"
        "enabled"
      ];
    }
    {
      name = "probed_rule_unknown_option";
      drv = probedRuleUnknownOptionRoot;
      exitCode = 1;
      entries = rootFailureBase ++ [
        "probed_rule"
        "references unknown option"
        "missing_option"
        "probed@1.0"
        "with value"
        "high"
      ];
    }
    {
      name = "manual_rule_invalid_value";
      drv = manualRuleInvalidValueRoot;
      exitCode = 1;
      entries = rootFailureBase ++ [
        "manual_rule"
        "compares option"
        "game_genie"
        "fceumm@fb919fb"
        "to unknown value"
        "invalid"
      ];
    }
    {
      name = "probed_rule_invalid_value";
      drv = probedRuleInvalidValueRoot;
      exitCode = 1;
      entries = rootFailureBase ++ [
        "probed_rule"
        "compares option"
        "audio_latency"
        "probed@1.0"
        "to unknown value"
        "invalid"
      ];
    }
    {
      name = "manual_rule_requires_unknown_option";
      drv = manualRuleRequiresUnknownRoot;
      exitCode = 1;
      entries = rootFailureBase ++ [
        "manual_core_requires_missing"
        "references unknown option"
        "missing_requires"
        "fceumm@fb919fb"
      ];
    }
    {
      name = "probed_rule_implies_unknown_option";
      drv = probedRuleImpliesUnknownRoot;
      exitCode = 1;
      entries = rootFailureBase ++ [
        "probed_high_audio_implies_special"
        "references unknown option"
        "missing_implies"
        "probed@1.0"
        "with value"
        "special"
      ];
    }
    {
      name = "probed_rule_when_unknown_option";
      drv = probedRuleWhenUnknownRoot;
      exitCode = 1;
      entries = rootFailureBase ++ [
        "probed_manual_choice_when"
        "references unknown option"
        "missing_when"
        "probed@1.0"
        "with value"
        "manual"
      ];
    }
    {
      name = "probed_rule_requires_unknown_option";
      drv = probedRuleRequiresUnknownRoot;
      exitCode = 1;
      entries = rootFailureBase ++ [
        "probed_manual_choice_when"
        "references unknown option"
        "missing_requires"
        "probed@1.0"
      ];
    }
  ];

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

  coreArgsBase = {
    name = "eval_sample";
    release = "1.0";
    metadata = {
      displayName = "Eval Sample";
    };
    library = "/cores/eval-sample.so";
  };

  fullOption = key: {
    inherit key;
    type = {
      enum = [
        "a"
        "b"
      ];
    };
    default = "a";
    metadata = {
      label = "Full Option";
    };
  };

  crossPkgs = pkgs // {
    stdenv = pkgs.stdenv // {
      buildPlatform = pkgs.stdenv.hostPlatform // {
        system =
          if pkgs.stdenv.hostPlatform.system == "x86_64-linux" then "aarch64-linux" else "x86_64-linux";
      };
    };
  };
  crossNitropodLib = mkLib {
    pkgs = crossPkgs;
    inherit nitropod probe;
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

  evalRejectionCases = [
    {
      name = "patch without probe";
      args = {
        patch = {
          mode = {
            default = "a";
          };
        };
      };
    }
    {
      name = "optionDefs with probe";
      args = {
        probe = true;
        optionDefs = [ ];
      };
    }
    {
      name = "optionDefs with non-empty add";
      args = {
        optionDefs = [ (fullOption "mode") ];
        add = [ (fullOption "other") ];
      };
    }
    {
      name = "probe unknown field";
      args = {
        probe = {
          enable = true;
          bogus = true;
        };
      };
    }
    {
      name = "probe enable not bool";
      args = {
        probe = {
          enable = "yes";
        };
      };
    }
    {
      name = "probe allowInit not bool";
      args = {
        probe = {
          enable = true;
          allowInit = 1;
        };
      };
    }
    {
      name = "probe timeout zero";
      args = {
        probe = {
          enable = true;
          timeout = 0;
        };
      };
    }
    {
      name = "probe timeout negative";
      args = {
        probe = {
          timeout = -1;
        };
      };
    }
    {
      name = "probe timeout non-integer";
      args = {
        probe = {
          enable = true;
          timeout = "10";
        };
      };
    }
    {
      name = "probe scalar";
      args = {
        probe = "true";
      };
    }
    {
      name = "patch key with dot";
      args = {
        probe = true;
        patch = {
          "bad.key" = {
            default = "a";
          };
        };
      };
    }
    {
      name = "patch entry empty";
      args = {
        probe = true;
        patch = {
          mode = { };
        };
      };
    }
    {
      name = "patch entry unknown field";
      args = {
        probe = true;
        patch = {
          mode = {
            bogus = "x";
          };
        };
      };
    }
    {
      name = "patch type and addValues";
      args = {
        probe = true;
        patch = {
          mode = {
            type.enum = [ "a" ];
            addValues = [ "b" ];
          };
        };
      };
    }
    {
      name = "patch addValues empty";
      args = {
        probe = true;
        patch = {
          mode = {
            addValues = [ ];
          };
        };
      };
    }
    {
      name = "patch addValues duplicate";
      args = {
        probe = true;
        patch = {
          mode = {
            addValues = [
              "b"
              "b"
            ];
          };
        };
      };
    }
    {
      name = "patch addValues empty value";
      args = {
        probe = true;
        patch = {
          mode = {
            addValues = [ "" ];
          };
        };
      };
    }
    {
      name = "patch type empty enum";
      args = {
        probe = true;
        patch = {
          mode = {
            type.enum = [ ];
          };
        };
      };
    }
    {
      name = "patch metadata empty label";
      args = {
        probe = true;
        patch = {
          mode = {
            metadata.label = "";
          };
        };
      };
    }
    {
      name = "patch metadata unknown field";
      args = {
        probe = true;
        patch = {
          mode = {
            metadata = {
              bogus = "x";
            };
          };
        };
      };
    }
    {
      name = "patch metadata value labels key outside type";
      args = {
        probe = true;
        patch = {
          mode = {
            type.enum = [ "a" ];
            metadata.valueLabels.b = "B";
          };
        };
      };
    }
    {
      name = "patch default outside type";
      args = {
        probe = true;
        patch = {
          mode = {
            type.enum = [ "a" ];
            default = "b";
          };
        };
      };
    }
    {
      name = "patch metadata value label empty";
      args = {
        probe = true;
        patch = {
          mode = {
            metadata.valueLabels.a = "";
          };
        };
      };
    }
    {
      name = "patch apply action shape";
      args = {
        probe = true;
        patch = {
          mode = {
            type.enum = [ "a" ];
            apply.a = [
              {
                action = "wrapWith";
                tool = "x";
              }
            ];
          };
        };
      };
    }
    {
      name = "empty engine";
      args = {
        engine = "";
      };
    }
    {
      name = "empty flavor key";
      args = {
        flavors = {
          "" = {
            library = "${fceummLibrary}";
          };
        };
      };
    }
    {
      name = "flavor missing library";
      args = {
        flavors = {
          baseq2 = { };
        };
      };
    }
    {
      name = "flavor unknown key";
      args = {
        flavors = {
          baseq2 = {
            library = "${fceummLibrary}";
            extra = true;
          };
        };
      };
    }
    {
      name = "patch apply value outside type";
      args = {
        probe = true;
        patch = {
          mode = {
            type.enum = [ "a" ];
            apply.b = [ ];
          };
        };
      };
    }
    {
      name = "patch apply empty value key";
      args = {
        probe = true;
        patch = {
          mode = {
            apply."" = [ ];
          };
        };
      };
    }
    {
      name = "add value label key outside enum";
      args = {
        probe = true;
        add = [
          (
            fullOption "mode"
            // {
              metadata.valueLabels.unknown = "Unknown";
            }
          )
        ];
      };
    }
    {
      name = "add invalid default";
      args = {
        probe = true;
        add = [
          (
            fullOption "mode"
            // {
              default = "missing";
            }
          )
        ];
      };
    }
    {
      name = "add duplicate keys";
      args = {
        probe = true;
        add = [
          (fullOption "mode")
          (fullOption "mode")
        ];
      };
    }
    {
      name = "add key with dot";
      args = {
        probe = true;
        add = [ (fullOption "bad.key") ];
      };
    }
    {
      name = "add invalid action";
      args = {
        probe = true;
        add = [
          (
            fullOption "mode"
            // {
              apply.a = [
                {
                  action = "setKey";
                  target = "invalid";
                  key = "k";
                  value = "v";
                }
              ];
            }
          )
        ];
      };
    }
  ];

  evalRejections = map (
    case:
    let
      failed = builtins.tryEval (
        builtins.deepSeq (nitropodLib.mkRetroarchCore (coreArgsBase // case.args)).path true
      );
    in
    if failed.success then
      throw "nitropod-lib-check: expected evaluation failure: ${case.name}"
    else
      true
  ) evalRejectionCases;

  crossCompileRejection =
    let
      failed = builtins.tryEval (
        builtins.deepSeq
          (crossNitropodLib.mkRetroarchCore (
            coreArgsBase
            // {
              probe = true;
            }
          )).path
          true
      );
    in
    if failed.success then
      throw "nitropod-lib-check: expected cross-compilation probe rejection"
    else
      true;

  probedShapeAssertion =
    let
      missingDocument = !(probedCore ? document);
      engineAbsentWhenUnset = !(fceumm.document ? engine) && !(fceumm.document ? flavors);
      engineFlavorsOk =
        engineFlavorsCore.document.engine == "vice"
        && engineFlavorsCore.document.flavors.x64.library == "${fceummLibrary}"
        && !(engineFlavorsCore.document.flavors.x64 ? libretroDirectory)
        && engineFlavorsCore.document.flavors.xvic.library == "${nestopiaLibrary}"
        && engineFlavorsCore.document.flavors.xvic.libretroDirectory == "/opt/cores/xvic";
      invalidRef = builtins.tryEval (probedCore.optionRef "bad.key");
      emptyRef = builtins.tryEval (probedCore.optionRef "");
      manualMissingRef = builtins.tryEval (fceumm.optionRef "missing");
      probedRef = probedCore.optionRef "some_key";
      probedAliasRefOk =
        probedCore.aliasRef "latest" == {
          kind = "core";
          name = "probed";
          release = "latest";
          value = "probed@latest";
        }
        &&
          probedCore.aliasRef "stable" == {
            kind = "core";
            name = "probed";
            release = "stable";
            value = "probed@stable";
          };
      probedAliasRejected =
        !(builtins.tryEval (builtins.deepSeq (probedCore.aliasRef "dev") true)).success;
    in
    if !missingDocument then
      throw "nitropod-lib-check: probed core unexpectedly exposes document"
    else if !engineAbsentWhenUnset then
      throw "nitropod-lib-check: core unexpectedly emitted engine or flavors when unset"
    else if !engineFlavorsOk then
      throw "nitropod-lib-check: core engine/flavors serialization mismatch"
    else if invalidRef.success || emptyRef.success then
      throw "nitropod-lib-check: probed optionRef accepted a dot or empty key"
    else if manualMissingRef.success then
      throw "nitropod-lib-check: manual optionRef accepted a missing key"
    else if probedRef.kind != "core-option" || probedRef.value != "probed@1.0#some_key" then
      throw "nitropod-lib-check: probed optionRef returned an unexpected reference"
    else if !probedAliasRefOk || !probedAliasRejected then
      throw "nitropod-lib-check: probed aliasRef assertions failed"
    else
      true;

  allEvalChecks = builtins.deepSeq evalFailureAssertion (
    builtins.deepSeq evalRejections (builtins.deepSeq crossCompileRejection probedShapeAssertion)
  );
in
builtins.deepSeq allEvalChecks (
  builtins.deepSeq placementAssertion (
    builtins.deepSeq yquake2Assertion (
      builtins.deepSeq ioquake3Assertion (
        builtins.deepSeq launchAssertion (
          pkgs.runCommand "nitropod-lib-check"
            {
              nativeBuildInputs = [ pkgs.python3 ] ++ expectedFailureChecks;
              NITROPOD_EXPECTED_FAILURE_CASES = pkgs.lib.concatStringsSep "," expectedFailureCaseNames;
            }
            ''
              set -euo pipefail
              export HOME="$TMPDIR/home"
              export XDG_RUNTIME_DIR="$TMPDIR/runtime"
              mkdir -p "$HOME" "$XDG_RUNTIME_DIR"
              chmod 700 "$XDG_RUNTIME_DIR"
              test -d ${standaloneRoot}/templates/quake2
              test -d ${standaloneRoot}/templates/quake3
              PYTHONPATH=${scripts} python3 ${scripts}/lib.py ${nitropod}/bin/nitropod ${root} "$out" \
                ${nullLaunchTemplate.file} ${inheritLaunchTemplate.file} ${probedRoot}
            ''
        )
      )
    )
  )
)

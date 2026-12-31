{
  pkgs,
  nitropodLib,
  placementRejects,
}:
let
  inherit (nitropodLib)
    mkGenericExecutable
    mkYquake2Template
    mkPreset
    mkSystemIndex
    mkPresentation
    mkRoot
    ;

  executableExec = pkgs.writeText "nitropod-lib-check-mupen64plus" "#!/bin/sh\nexit 99\n";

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

  standaloneRoot = mkRoot {
    catalog = [ yquake2Exe ];
    templates = [ yquake2Template ];
    presets = [ yquake2Preset ];
    presentations = [ yquake2Presentation ];
    systems = [
      (mkSystemIndex {
        system = "quake2";
        templates = [ yquake2Template ];
        presets = [ yquake2Preset ];
        systemDefault = yquake2Preset;
      })
    ];
  };
in
{
  name = "yquake2";
  catalog = [ ];
  templates = [ ];
  presentations = [ ];
  presets = [ ];
  systemDefault = null;
  assertions = [ yquake2Assertion ];
  expectedFailures = [ ];
  shellChecks = "test -d ${standaloneRoot}/templates/quake2";
  context = null;
}

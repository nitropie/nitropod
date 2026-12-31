{
  pkgs,
  nitropodLib,
  placementRejects,
}:
let
  inherit (nitropodLib)
    mkGenericExecutable
    mkIoquake3Template
    mkPreset
    mkSystemIndex
    mkPresentation
    mkRoot
    ;

  executableExec = pkgs.writeText "nitropod-lib-check-mupen64plus" "#!/bin/sh\nexit 99\n";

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

  standaloneRoot = mkRoot {
    catalog = [ ioquake3Exe ];
    templates = [ ioquake3Template ];
    presets = [ ioquake3Preset ];
    presentations = [ ioquake3Presentation ];
    systems = [
      (mkSystemIndex {
        system = "quake3";
        templates = [ ioquake3Template ];
        presets = [ ioquake3Preset ];
        systemDefault = ioquake3Preset;
      })
    ];
  };
in
{
  name = "ioquake3";
  catalog = [ ];
  templates = [ ];
  presentations = [ ];
  presets = [ ];
  systemDefault = null;
  assertions = [ ioquake3Assertion ];
  expectedFailures = [ ];
  shellChecks = "test -d ${standaloneRoot}/templates/quake3";
  context = null;
}

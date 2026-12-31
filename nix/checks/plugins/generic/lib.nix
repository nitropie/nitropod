{
  pkgs,
  nitropodLib,
}:
let
  inherit (nitropodLib)
    mkTool
    mkGenericExecutable
    mkGenericTemplate
    mkPreset
    mkPresentation
    ;

  toolExec = pkgs.writeText "nitropod-lib-check-gamemoderun" "#!/bin/sh\nexit 98\n";

  executableExec = pkgs.writeText "nitropod-lib-check-mupen64plus" "#!/bin/sh\nexit 99\n";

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

  genericPreset = mkPreset genericTemplate {
    name = "test-generic";
    aliases = [ ];
    selection = {
      "options.gamemode" = "on";
    };
  };
in
{
  name = "generic";
  catalog = [
    tool
    executable
  ];
  templates = [ genericTemplate ];
  presentations = [ presentationGeneric ];
  presets = [ genericPreset ];
  systemDefault = null;
  assertions = [ ];
  expectedFailures = [ ];
  shellChecks = "";
  context = { };
}

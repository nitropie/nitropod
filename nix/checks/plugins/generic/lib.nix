{
  pkgs,
  nitropod,
  nitropodLib,
  placementRejects,
}:
let
  inherit (nitropodLib)
    mkTool
    mkGenericExecutable
    mkGenericTemplate
    mkPreset
    mkPresentation
    mkSystemIndex
    mkRoot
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

  templateArgs = {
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

  genericTemplate = mkGenericTemplate templateArgs;

  displaySection = {
    accept = "any";
    default = "max:1280x720";
    presets = [
      {
        value = "max:640x480";
        label = "Up to 480p";
      }
    ];
  };

  displayTemplate = mkGenericTemplate (
    templateArgs
    // {
      id = "test-generic-display";
      display = displaySection;
    }
  );

  displayPreset = mkPreset displayTemplate {
    name = "Display";
    aliases = [ ];
    selection = { };
  };

  displayRoot = mkRoot {
    catalog = [
      tool
      executable
    ];
    templates = [ displayTemplate ];
    presets = [ displayPreset ];
    systems = [
      (mkSystemIndex {
        system = "test";
        templates = [ displayTemplate ];
        presets = [ displayPreset ];
        systemDefault = displayPreset;
      })
    ];
  };

  displayAssertion =
    let
      withDisplay = mkGenericTemplate (templateArgs // { display = displaySection; });
      without = mkGenericTemplate templateArgs;
      nullOpt = mkGenericTemplate (templateArgs // { display = null; });
      emitsOk = withDisplay.document.display == displaySection;
      onlyDisplayDiffers = builtins.removeAttrs withDisplay.document [ "display" ] == without.document;
      absentOk = !(without.document ? display) && !(nullOpt.document ? display);
      identicalOk =
        builtins.toJSON nullOpt.document == builtins.toJSON without.document
        && nullOpt.file.drvPath == without.file.drvPath;
      noPresetsOk =
        !(
          (mkGenericTemplate (
            templateArgs
            // {
              display = {
                accept = [ "1920x1080" ];
                default = "default";
              };
            }
          )).document.display
            ? presets
        );
      invalidCases = [
        (
          templateArgs
          // {
            display = {
              default = "default";
            };
          }
        )
        (
          templateArgs
          // {
            display = {
              accept = "any";
            };
          }
        )
        (
          templateArgs
          // {
            display = {
              accept = [ ];
              default = "default";
            };
          }
        )
        (
          templateArgs
          // {
            display = {
              accept = "any";
              default = "";
            };
          }
        )
        (
          templateArgs
          // {
            display = {
              accept = "any";
              default = "default";
              extra = 1;
            };
          }
        )
        (
          templateArgs
          // {
            display = {
              accept = "any";
              default = "default";
              presets = [ { value = "max:1280x720"; } ];
            };
          }
        )
        (templateArgs // { display = "any"; })
      ];
      invalidOk = pkgs.lib.all (args: placementRejects (mkGenericTemplate args).document) invalidCases;
    in
    if emitsOk && onlyDisplayDiffers && absentOk && identicalOk && noPresetsOk && invalidOk then
      true
    else
      throw "nitropod-lib-check: generic display assertions failed: emits=${builtins.toString emitsOk} onlyDisplay=${builtins.toString onlyDisplayDiffers} absent=${builtins.toString absentOk} identical=${builtins.toString identicalOk} noPresets=${builtins.toString noPresetsOk} invalid=${builtins.toString invalidOk}";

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

  dataDirAssertion =
    let
      withDataDir = mkGenericExecutable {
        name = "mupen64plus";
        release = "2.6.0";
        metadata = {
          displayName = "Mupen64Plus (standalone)";
        };
        exec = "${executableExec}";
        dataDir = "/opt/mupen64plus-data";
      };
      emitsOk = withDataDir.document.dataDir == "/opt/mupen64plus-data";
      absentOk = !(executable.document ? dataDir);
      invalidOk =
        pkgs.lib.all
          (
            bad:
            placementRejects
              (mkGenericExecutable {
                name = "mupen64plus";
                release = "2.6.0";
                metadata = {
                  displayName = "Mupen64Plus (standalone)";
                };
                exec = "${executableExec}";
                dataDir = bad;
              }).document
          )
          [
            "relative/dir"
            "/"
            "/bad\\dir"
            ""
          ];
    in
    if emitsOk && absentOk && invalidOk then
      true
    else
      throw "nitropod-lib-check: generic executable dataDir assertions failed: emits=${builtins.toString emitsOk} absent=${builtins.toString absentOk} invalid=${builtins.toString invalidOk}";

  wrapOptionalAssertion =
    let
      templateWithAction =
        action:
        mkGenericTemplate (
          templateArgs
          // {
            id = "test-generic-optional-wrap";
            rules = [ ];
            options = {
              gamemode = templateArgs.options.gamemode // {
                apply = {
                  on = [ action ];
                };
              };
            };
          }
        );
      optionalAction = {
        action = "wrapWith";
        tool = tool.ref;
        optional = true;
      };
      falseAction = {
        action = "wrapWith";
        tool = tool.ref;
        optional = false;
      };
      absentAction = {
        action = "wrapWith";
        tool = tool.ref;
      };
      emitsOk =
        (templateWithAction optionalAction).document.options.gamemode.apply.on == [
          {
            action = "wrapWith";
            tool = "gamemode@1.8.2";
            optional = true;
          }
        ];
      falseOmittedOk =
        (templateWithAction falseAction).document.options.gamemode.apply.on == [
          {
            action = "wrapWith";
            tool = "gamemode@1.8.2";
          }
        ];
      absentOmittedOk =
        (templateWithAction absentAction).document.options.gamemode.apply.on == [
          {
            action = "wrapWith";
            tool = "gamemode@1.8.2";
          }
        ];
      nonBoolRejectedOk =
        placementRejects
          (templateWithAction (absentAction // { optional = "yes"; })).document;
    in
    if emitsOk && falseOmittedOk && absentOmittedOk && nonBoolRejectedOk then
      true
    else
      throw "nitropod-lib-check: generic optional wrap assertions failed: emits=${builtins.toString emitsOk} falseOmitted=${builtins.toString falseOmittedOk} absentOmitted=${builtins.toString absentOmittedOk} nonBoolRejected=${builtins.toString nonBoolRejectedOk}";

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
  assertions = [
    displayAssertion
    dataDirAssertion
    wrapOptionalAssertion
  ];
  expectedFailures = [ ];
  shellChecks = ''
    display_rows="$(${nitropod}/bin/nitropod --root ${displayRoot} options --system test)"
    case "$display_rows" in
      *'"path": "display"'*) ;;
      *)
        echo "no display row: $display_rows" >&2
        exit 1
        ;;
    esac
  '';
  context = { };
}

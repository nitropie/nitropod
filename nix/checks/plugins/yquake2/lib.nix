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

  gamemodeTool = mkTool {
    name = "gamemode";
    release = "1.8.2";
    exec = "${executableExec}";
  };

  templateArgs = {
    id = "quake2-yquake2";
    system = "quake2";
    executables = {
      baseq2 = yquake2Exe.ref;
    };
    defaultExtension = "baseq2";
    saveDir = "~/saves/ports/quake2";
  };

  yquake2Template = mkYquake2Template templateArgs;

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

  displayTemplate = mkYquake2Template (
    templateArgs
    // {
      id = "quake2-yquake2-display";
      display = displaySection;
    }
  );

  displayPreset = mkPreset displayTemplate {
    name = "Display";
    selection = { };
  };

  displayRoot = mkRoot {
    catalog = [ yquake2Exe ];
    templates = [ displayTemplate ];
    presets = [ displayPreset ];
    presentations = [
      (mkPresentation displayTemplate {
        rows = [ ];
        errors = { };
      })
    ];
    systems = [
      (mkSystemIndex {
        system = "quake2";
        templates = [ displayTemplate ];
        presets = [ displayPreset ];
        systemDefault = displayPreset;
      })
    ];
  };

  displayAssertion =
    let
      withDisplay = mkYquake2Template (templateArgs // { display = displaySection; });
      without = mkYquake2Template templateArgs;
      nullOpt = mkYquake2Template (templateArgs // { display = null; });
      emitsOk = withDisplay.document.display == displaySection;
      onlyDisplayDiffers = builtins.removeAttrs withDisplay.document [ "display" ] == without.document;
      absentOk = !(without.document ? display) && !(nullOpt.document ? display);
      identicalOk =
        builtins.toJSON nullOpt.document == builtins.toJSON without.document
        && nullOpt.file.drvPath == without.file.drvPath;
      noPresetsOk =
        !(
          (mkYquake2Template (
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
      invalidOk = pkgs.lib.all (args: placementRejects (mkYquake2Template args).document) invalidCases;
    in
    if emitsOk && onlyDisplayDiffers && absentOk && identicalOk && noPresetsOk && invalidOk then
      true
    else
      throw "nitropod-lib-check: yquake2 display assertions failed: emits=${builtins.toString emitsOk} onlyDisplay=${builtins.toString onlyDisplayDiffers} absent=${builtins.toString absentOk} identical=${builtins.toString identicalOk} noPresets=${builtins.toString noPresetsOk} invalid=${builtins.toString invalidOk}";

  wrapWithAssertion =
    let
      templateWithAction =
        action:
        mkYquake2Template (
          templateArgs
          // {
            id = "quake2-yquake2-wrap";
            rules = [ ];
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
                  on = [ action ];
                  off = [ ];
                };
              };
            };
          }
        );
      strictAction = {
        action = "wrapWith";
        tool = gamemodeTool.ref;
      };
      optionalAction = strictAction // {
        optional = true;
      };
      falseAction = strictAction // {
        optional = false;
      };
      strictOk =
        (templateWithAction strictAction).document.options.gamemode.apply.on == [
          {
            action = "wrapWith";
            tool = "gamemode@1.8.2";
          }
        ];
      optionalOk =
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
      invalidRejectedOk = placementRejects (templateWithAction { action = "setKey"; }).document;
    in
    if strictOk && optionalOk && falseOmittedOk && invalidRejectedOk then
      true
    else
      throw "nitropod-lib-check: yquake2 wrapWith assertions failed: strict=${builtins.toString strictOk} optional=${builtins.toString optionalOk} falseOmitted=${builtins.toString falseOmittedOk} invalidRejected=${builtins.toString invalidRejectedOk}";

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
  assertions = [
    yquake2Assertion
    displayAssertion
    wrapWithAssertion
  ];
  expectedFailures = [ ];
  shellChecks = ''
    test -d ${standaloneRoot}/templates/quake2
    display_rows="$(${nitropod}/bin/nitropod --root ${displayRoot} options --system quake2)"
    case "$display_rows" in
      *'"path": "display"'*) ;;
      *)
        echo "no display row: $display_rows" >&2
        exit 1
        ;;
    esac
  '';
  context = null;
}

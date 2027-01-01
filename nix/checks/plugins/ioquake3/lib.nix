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

  gamemodeTool = mkTool {
    name = "gamemode";
    release = "1.8.2";
    exec = "${executableExec}";
  };

  templateArgs = {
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

  ioquake3Template = mkIoquake3Template templateArgs;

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

  displayTemplate = mkIoquake3Template (
    templateArgs
    // {
      id = "quake3-ioquake3-display";
      display = displaySection;
    }
  );

  displayPreset = mkPreset displayTemplate {
    name = "Display";
    selection = { };
  };

  displayRoot = mkRoot {
    catalog = [ ioquake3Exe ];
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
        system = "quake3";
        templates = [ displayTemplate ];
        presets = [ displayPreset ];
        systemDefault = displayPreset;
      })
    ];
  };

  displayAssertion =
    let
      withDisplay = mkIoquake3Template (templateArgs // { display = displaySection; });
      without = mkIoquake3Template templateArgs;
      nullOpt = mkIoquake3Template (templateArgs // { display = null; });
      emitsOk = withDisplay.document.display == displaySection;
      onlyDisplayDiffers = builtins.removeAttrs withDisplay.document [ "display" ] == without.document;
      absentOk = !(without.document ? display) && !(nullOpt.document ? display);
      identicalOk =
        builtins.toJSON nullOpt.document == builtins.toJSON without.document
        && nullOpt.file.drvPath == without.file.drvPath;
      noPresetsOk =
        !(
          (mkIoquake3Template (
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
      invalidOk = pkgs.lib.all (args: placementRejects (mkIoquake3Template args).document) invalidCases;
    in
    if emitsOk && onlyDisplayDiffers && absentOk && identicalOk && noPresetsOk && invalidOk then
      true
    else
      throw "nitropod-lib-check: ioquake3 display assertions failed: emits=${builtins.toString emitsOk} onlyDisplay=${builtins.toString onlyDisplayDiffers} absent=${builtins.toString absentOk} identical=${builtins.toString identicalOk} noPresets=${builtins.toString noPresetsOk} invalid=${builtins.toString invalidOk}";

  wrapWithAssertion =
    let
      templateWithAction =
        action:
        mkIoquake3Template (
          templateArgs
          // {
            id = "quake3-ioquake3-wrap";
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
      throw "nitropod-lib-check: ioquake3 wrapWith assertions failed: strict=${builtins.toString strictOk} optional=${builtins.toString optionalOk} falseOmitted=${builtins.toString falseOmittedOk} invalidRejected=${builtins.toString invalidRejectedOk}";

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
  assertions = [
    ioquake3Assertion
    displayAssertion
    wrapWithAssertion
  ];
  expectedFailures = [ ];
  shellChecks = ''
    test -d ${standaloneRoot}/templates/quake3
    display_rows="$(${nitropod}/bin/nitropod --root ${displayRoot} options --system quake3)"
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

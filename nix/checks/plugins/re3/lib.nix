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
    mkRe3Template
    mkPreset
    mkSystemIndex
    mkPresentation
    mkRoot
    ;

  executableExec = pkgs.writeText "nitropod-lib-check-re3" "#!/bin/sh\nexit 99\n";
  re3Gamefiles = "${pkgs.runCommand "nitropod-lib-check-re3-gamefiles" { } ''mkdir -p "$out"''}";

  re3Exe = mkGenericExecutable {
    name = "re3";
    release = "1.0";
    metadata = {
      displayName = "re3";
    };
    exec = "${executableExec}";
    dataDir = re3Gamefiles;
  };

  gamemodeTool = mkTool {
    name = "gamemode";
    release = "1.8.2";
    exec = "${executableExec}";
  };

  templateArgs = {
    id = "gta3-re3";
    system = "gta3";
    executable = {
      choices = [ re3Exe.ref ];
      default = re3Exe.ref;
    };
    saveDir = "~/saves/gta3/re3";
    configDir = "~/config/gta3/re3";
    cacheDir = "~/cache/gta3/re3";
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
              tool = gamemodeTool.ref;
            }
          ];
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
          tool = gamemodeTool.ref;
        };
      }
    ];
  };

  re3Template = mkRe3Template templateArgs;

  revcTemplate = mkRe3Template (
    templateArgs
    // {
      id = "gtavc-revc";
      system = "gtavc";
      iniFile = "reVC.ini";
      setFile = "gta_vc.set";
    }
  );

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

  displayTemplate = mkRe3Template (
    templateArgs
    // {
      id = "gta3-re3-display";
      display = displaySection;
    }
  );

  displayPreset = mkPreset displayTemplate {
    name = "Display";
    selection = { };
  };

  displayRoot = mkRoot {
    catalog = [
      gamemodeTool
      re3Exe
    ];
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
        system = "gta3";
        templates = [ displayTemplate ];
        presets = [ displayPreset ];
        systemDefault = displayPreset;
      })
    ];
  };

  displayAssertion =
    let
      withDisplay = mkRe3Template (templateArgs // { display = displaySection; });
      without = mkRe3Template templateArgs;
      nullOpt = mkRe3Template (templateArgs // { display = null; });
      emitsOk = withDisplay.document.display == displaySection;
      onlyDisplayDiffers = builtins.removeAttrs withDisplay.document [ "display" ] == without.document;
      absentOk = !(without.document ? display) && !(nullOpt.document ? display);
      identicalOk =
        builtins.toJSON nullOpt.document == builtins.toJSON without.document
        && nullOpt.file.drvPath == without.file.drvPath;
      noPresetsOk =
        !(
          (mkRe3Template (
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
      invalidOk = pkgs.lib.all (args: placementRejects (mkRe3Template args).document) invalidCases;
    in
    if emitsOk && onlyDisplayDiffers && absentOk && identicalOk && noPresetsOk && invalidOk then
      true
    else
      throw "nitropod-lib-check: re3 display assertions failed: emits=${builtins.toString emitsOk} onlyDisplay=${builtins.toString onlyDisplayDiffers} absent=${builtins.toString absentOk} identical=${builtins.toString identicalOk} noPresets=${builtins.toString noPresetsOk} invalid=${builtins.toString invalidOk}";

  re3Preset = mkPreset re3Template {
    name = "Default";
    selection = { };
  };

  re3Presentation = mkPresentation re3Template {
    rows = [
      {
        path = "executable";
        label = "Emulator";
      }
    ];
    errors = { };
  };

  re3Assertion =
    let
      validOk =
        re3Template.document.schema == "nitropod.re3.template"
        &&
          re3Template.document.executable == {
            choices = [ "re3@1.0" ];
            default = "re3@1.0";
          }
        && re3Template.document.saveDir == "~/saves/gta3/re3"
        && re3Template.document.configDir == "~/config/gta3/re3"
        && re3Template.document.cacheDir == "~/cache/gta3/re3"
        && !(re3Template.document ? iniFile)
        && !(re3Template.document ? setFile)
        && revcTemplate.document.iniFile == "reVC.ini"
        && revcTemplate.document.setFile == "gta_vc.set"
        &&
          re3Template.document.options.gamemode.apply.on == [
            {
              action = "wrapWith";
              tool = "gamemode@1.8.2";
            }
          ]
        && re3Preset.document.template == "gta3-re3"
        && re3Presentation.document.template == "gta3-re3";
      invalidCases = [
        {
          id = "gta3";
          system = "gta3";
          executable = {
            choices = [ re3Exe.ref ];
            default = re3Exe.ref;
          };
          saveDir = "relative/saves";
          configDir = "~/config/gta3/re3";
          cacheDir = "~/cache/gta3/re3";
        }
        {
          id = "gta3";
          system = "gta3";
          executable = {
            choices = [ re3Exe.ref ];
            default = re3Exe.ref;
          };
          saveDir = "~/saves";
          configDir = "~/config/../evil";
          cacheDir = "~/cache/gta3/re3";
        }
        {
          id = "gta3";
          system = "gta3";
          executable = {
            choices = [ re3Exe.ref ];
            default = re3Exe.ref;
          };
          saveDir = "~/saves";
          configDir = "~/config";
          cacheDir = "~/cache/../evil";
        }
        {
          id = "gta3";
          system = "gta3";
          executable = re3Exe.ref;
          saveDir = "~/saves";
          configDir = "~/config";
          cacheDir = "~/cache";
        }
        {
          id = "gta3";
          system = "gta3";
          executable = {
            choices = [ re3Exe.ref ];
            default = re3Exe.ref;
          };
          saveDir = "~/saves";
          configDir = "~/config";
          cacheDir = "~/cache";
          iniFile = "sub/re3.ini";
        }
        {
          id = "gta3";
          system = "gta3";
          executable = {
            choices = [ re3Exe.ref ];
            default = re3Exe.ref;
          };
          saveDir = "~/saves";
          configDir = "~/config";
          cacheDir = "~/cache";
          setFile = "..";
        }
      ];
      invalidOk = pkgs.lib.all (args: placementRejects (mkRe3Template args).document) invalidCases;
    in
    if validOk && invalidOk then
      true
    else
      throw "nitropod-lib-check: re3 assertions failed: valid=${builtins.toString validOk} invalid=${builtins.toString invalidOk}";

  wrapOptionalAssertion =
    let
      optionalTemplate = mkRe3Template (
        templateArgs
        // {
          id = "gta3-re3-optional-wrap";
          rules = [ ];
          options = {
            gamemode = templateArgs.options.gamemode // {
              apply = {
                on = [
                  {
                    action = "wrapWith";
                    tool = gamemodeTool.ref;
                    optional = true;
                  }
                ];
              };
            };
          };
        }
      );
      falseTemplate = mkRe3Template (
        templateArgs
        // {
          id = "gta3-re3-optional-wrap-false";
          rules = [ ];
          options = {
            gamemode = templateArgs.options.gamemode // {
              apply = {
                on = [
                  {
                    action = "wrapWith";
                    tool = gamemodeTool.ref;
                    optional = false;
                  }
                ];
              };
            };
          };
        }
      );
      emitsOk =
        optionalTemplate.document.options.gamemode.apply.on == [
          {
            action = "wrapWith";
            tool = "gamemode@1.8.2";
            optional = true;
          }
        ];
      falseOmittedOk =
        falseTemplate.document.options.gamemode.apply.on == [
          {
            action = "wrapWith";
            tool = "gamemode@1.8.2";
          }
        ];
    in
    if emitsOk && falseOmittedOk then
      true
    else
      throw "nitropod-lib-check: re3 optional wrap assertions failed: emits=${builtins.toString emitsOk} falseOmitted=${builtins.toString falseOmittedOk}";

  standaloneRoot = mkRoot {
    catalog = [
      gamemodeTool
      re3Exe
    ];
    templates = [ re3Template ];
    presets = [ re3Preset ];
    presentations = [ re3Presentation ];
    systems = [
      (mkSystemIndex {
        system = "gta3";
        templates = [ re3Template ];
        presets = [ re3Preset ];
        systemDefault = re3Preset;
      })
    ];
  };
in
{
  name = "re3";
  catalog = [ ];
  templates = [ ];
  presentations = [ ];
  presets = [ ];
  systemDefault = null;
  assertions = [
    re3Assertion
    displayAssertion
    wrapOptionalAssertion
  ];
  expectedFailures = [ ];
  shellChecks = ''
    test -d ${standaloneRoot}/templates/gta3
    display_rows="$(${nitropod}/bin/nitropod --root ${displayRoot} options --system gta3)"
    case "$display_rows" in
      *'"path": "display"'*) ;;
      *)
        echo "no display row: $display_rows" >&2
        exit 1
        ;;
    esac
    case "$display_rows" in
      *'"path": "executable"'*) ;;
      *)
        echo "no executable row: $display_rows" >&2
        exit 1
        ;;
    esac
  '';
  context = null;
}

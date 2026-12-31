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
    mkSystemIndex
    ;

  launchExec = pkgs.writeShellScript "nitropod-alias-ref-launch" "exit 0";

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

  rejects = expression: !(builtins.tryEval (builtins.deepSeq expression true)).success;

  aliasRefAssertion =
    let
      expected = kind: name: alias: {
        inherit kind name;
        release = alias;
        value = "${name}@${alias}";
      };
      shapeOk =
        aliasTool.aliasRef "latest" == expected "tool" "gamemode" "latest"
        && aliasExecutable.aliasRef "latest" == expected "executable" "mupen64plus" "latest";
      rejected = [
        (rejects (aliasTool.aliasRef "stable"))
        (rejects (aliasExecutable.aliasRef "stable"))
      ];
      allRejected = pkgs.lib.all (item: item) rejected;
    in
    if shapeOk && allRejected then
      true
    else
      throw "nitropod-alias-ref-check: aliasRef assertions failed: shape=${builtins.toString shapeOk} rejected=${builtins.toJSON rejected}";
in
{
  name = "generic";
  catalog = [
    aliasTool
    aliasExecutable
  ];
  templates = [ aliasGenericTemplate ];
  presets = [ aliasGenericPreset ];
  systems = [
    (mkSystemIndex {
      system = "alias-generic";
      templates = [ aliasGenericTemplate ];
      presets = [ aliasGenericPreset ];
      systemDefault = aliasGenericPreset;
    })
  ];
  assertions = [ aliasRefAssertion ];
}

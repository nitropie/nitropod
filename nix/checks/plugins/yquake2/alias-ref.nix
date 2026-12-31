{
  pkgs,
  nitropodLib,
}:
let
  inherit (nitropodLib)
    mkGenericExecutable
    mkYquake2Template
    mkPreset
    mkSystemIndex
    ;

  launchExec = pkgs.writeShellScript "nitropod-alias-ref-launch" "exit 0";

  aliasYquake2Exe = mkGenericExecutable {
    name = "yquake2";
    release = "1.0";
    metadata = {
      displayName = "Yamagi Quake II";
    };
    exec = "${launchExec}";
  };

  aliasYquake2Template = mkYquake2Template {
    id = "alias-quake2";
    system = "alias-quake2";
    executables = {
      baseq2 = aliasYquake2Exe.aliasRef "latest";
    };
    defaultExtension = "baseq2";
    saveDir = "~/saves/alias-quake2";
  };

  aliasYquake2Preset = mkPreset aliasYquake2Template {
    name = "alias-quake2-default";
    selection = { };
  };

  rejects = expression: !(builtins.tryEval (builtins.deepSeq expression true)).success;

  aliasRefAssertion =
    let
      shapeOk =
        aliasYquake2Exe.aliasRef "latest" == {
          kind = "executable";
          name = "yquake2";
          release = "latest";
          value = "yquake2@latest";
        };
      rejectedOk = rejects (aliasYquake2Exe.aliasRef "unknown");
    in
    if shapeOk && rejectedOk then
      true
    else
      throw "nitropod-alias-ref-check: aliasRef assertions failed: shape=${builtins.toString shapeOk} rejected=${builtins.toString rejectedOk}";
in
{
  name = "yquake2";
  catalog = [ aliasYquake2Exe ];
  templates = [ aliasYquake2Template ];
  presets = [ aliasYquake2Preset ];
  systems = [
    (mkSystemIndex {
      system = "alias-quake2";
      templates = [ aliasYquake2Template ];
      presets = [ aliasYquake2Preset ];
      systemDefault = aliasYquake2Preset;
    })
  ];
  assertions = [ aliasRefAssertion ];
}

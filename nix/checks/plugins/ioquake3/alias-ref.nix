{
  pkgs,
  nitropodLib,
}:
let
  inherit (nitropodLib)
    mkGenericExecutable
    mkIoquake3Template
    mkPreset
    mkSystemIndex
    ;

  launchExec = pkgs.writeShellScript "nitropod-alias-ref-launch" "exit 0";

  aliasIoquake3Exe = mkGenericExecutable {
    name = "ioquake3";
    release = "1.0";
    metadata = {
      displayName = "ioquake3";
    };
    exec = "${launchExec}";
  };

  aliasIoquake3Template = mkIoquake3Template {
    id = "alias-quake3";
    system = "alias-quake3";
    executable = aliasIoquake3Exe.aliasRef "latest";
    saveDir = "~/saves/alias-quake3";
  };

  aliasIoquake3Preset = mkPreset aliasIoquake3Template {
    name = "alias-quake3-default";
    selection = { };
  };
in
{
  name = "ioquake3";
  catalog = [ aliasIoquake3Exe ];
  templates = [ aliasIoquake3Template ];
  presets = [ aliasIoquake3Preset ];
  systems = [
    (mkSystemIndex {
      system = "alias-quake3";
      templates = [ aliasIoquake3Template ];
      presets = [ aliasIoquake3Preset ];
      systemDefault = aliasIoquake3Preset;
    })
  ];
  assertions = [ ];
}

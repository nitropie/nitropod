{
  pkgs,
  nitropodLib,
}:
let
  inherit (nitropodLib)
    mkGenericExecutable
    mkRe3Template
    mkPreset
    mkSystemIndex
    ;

  launchExec = pkgs.writeShellScript "nitropod-alias-ref-launch" "exit 0";

  aliasRe3Exe = mkGenericExecutable {
    name = "re3";
    release = "1.0";
    metadata = {
      displayName = "re3";
    };
    exec = "${launchExec}";
    dataDir = "${pkgs.runCommand "nitropod-alias-ref-re3-gamefiles" { } ''mkdir -p "$out"''}";
  };

  aliasRe3Template = mkRe3Template {
    id = "alias-gta3";
    system = "alias-gta3";
    executable = {
      choices = [ (aliasRe3Exe.aliasRef "latest") ];
      default = aliasRe3Exe.aliasRef "latest";
    };
    saveDir = "~/saves/alias-gta3";
    configDir = "~/config/alias-gta3";
    cacheDir = "~/cache/alias-gta3";
  };

  aliasRe3Preset = mkPreset aliasRe3Template {
    name = "alias-gta3-default";
    selection = { };
  };
in
{
  name = "re3";
  catalog = [ aliasRe3Exe ];
  templates = [ aliasRe3Template ];
  presets = [ aliasRe3Preset ];
  systems = [
    (mkSystemIndex {
      system = "alias-gta3";
      templates = [ aliasRe3Template ];
      presets = [ aliasRe3Preset ];
      systemDefault = aliasRe3Preset;
    })
  ];
  assertions = [ ];
}

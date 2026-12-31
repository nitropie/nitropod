{
  pkgs,
  nitropodLib,
}:
let
  inherit (nitropodLib)
    mkRetroarchDistribution
    mkRetroarchCore
    mkRetroarchTemplate
    mkPreset
    mkSystemIndex
    ;

  launchExec = pkgs.writeShellScript "nitropod-alias-ref-launch" "exit 0";

  baseConfig = pkgs.writeText "nitropod-alias-ref-retroarch.cfg" ''
    video_driver = "null"
  '';

  coreLibrary = pkgs.writeText "nitropod-alias-ref-core.so" "fixture core\n";

  aliasDistribution = mkRetroarchDistribution {
    name = "retroarch";
    release = "1.21.0";
    metadata = {
      distributionName = "RetroArch";
      semver = "1.21.0";
    };
    exec = "${launchExec}";
    baseConfig = "${baseConfig}";
  };

  gameGenieOption = {
    key = "game_genie";
    type = {
      enum = [
        "disabled"
        "enabled"
      ];
    };
    default = "disabled";
    metadata = {
      label = "Game Genie Add-On";
      category = "System";
    };
  };

  aliasFceumm = mkRetroarchCore {
    name = "fceumm";
    release = "fb919fb";
    metadata = {
      displayName = "FCEUmm";
    };
    library = "${coreLibrary}";
    supportedExtensions = [ "nes" ];
    optionDefs = [ gameGenieOption ];
    aliases = [
      "latest"
      "stable"
      "dev"
    ];
  };

  aliasNestopia = mkRetroarchCore {
    name = "nestopia";
    release = "1.4.0";
    metadata = {
      displayName = "Nestopia";
    };
    library = "${coreLibrary}";
    supportedExtensions = [ "nes" ];
    optionDefs = [ ];
  };

  aliasRetroarchTemplate = mkRetroarchTemplate {
    id = "alias-retroarch";
    system = "alias-retroarch";
    distribution = {
      choices = [ (aliasDistribution.aliasRef "latest") ];
      default = aliasDistribution.aliasRef "latest";
    };
    config = {
      exposed = [ ];
      fixed = { };
    };
    cores = {
      choices = [ (aliasFceumm.aliasRef "latest") ];
      default = aliasFceumm.aliasRef "latest";
      perCore = [
        {
          core = aliasFceumm.aliasRef "latest";
          exposed = [ (aliasFceumm.optionRef "game_genie") ];
          fixed = { };
        }
      ];
    };
  };

  aliasRetroarchPreset = mkPreset aliasRetroarchTemplate {
    name = "alias-default";
    selection = {
      distribution = (aliasDistribution.aliasRef "latest").value;
      core = (aliasFceumm.aliasRef "latest").value;
      "coreOptions.fceumm.game_genie" = "enabled";
    };
  };

  rejects = expression: !(builtins.tryEval (builtins.deepSeq expression true)).success;

  coreChoicesMismatchRejection =
    rejects
      (mkRetroarchTemplate {
        id = "alias-mismatch";
        system = "alias-mismatch";
        distribution = {
          choices = [ (aliasDistribution.aliasRef "latest") ];
          default = aliasDistribution.aliasRef "latest";
        };
        config = {
          exposed = [ ];
          fixed = { };
        };
        cores = {
          choices = [
            (aliasFceumm.aliasRef "latest")
            (aliasNestopia.aliasRef "latest")
          ];
          default = aliasFceumm.aliasRef "latest";
          perCore = [
            {
              core = aliasNestopia.aliasRef "latest";
              exposed = [ (aliasFceumm.optionRef "game_genie") ];
              fixed = { };
            }
          ];
        };
      }).document;

  aliasRefMismatchAssertion =
    if coreChoicesMismatchRejection then
      true
    else
      throw "nitropod-alias-ref-check: perCore exposed option from a different core was accepted";

  aliasRefAssertion =
    let
      expected = kind: name: alias: {
        inherit kind name;
        release = alias;
        value = "${name}@${alias}";
      };
      shapeOk =
        aliasDistribution.aliasRef "latest" == expected "distribution" "retroarch" "latest"
        && aliasFceumm.aliasRef "latest" == expected "core" "fceumm" "latest"
        && aliasFceumm.aliasRef "stable" == expected "core" "fceumm" "stable"
        && aliasFceumm.aliasRef "dev" == expected "core" "fceumm" "dev";
      rejected = [
        (rejects (aliasDistribution.aliasRef "stable"))
        (rejects (aliasDistribution.aliasRef "unknown"))
        (rejects (aliasFceumm.aliasRef "unknown"))
        (rejects (aliasFceumm.aliasRef "previous"))
        (rejects (aliasFceumm.aliasRef ""))
        (rejects (aliasFceumm.aliasRef 1))
      ];
      allRejected = pkgs.lib.all (item: item) rejected;
    in
    if shapeOk && allRejected then
      true
    else
      throw "nitropod-alias-ref-check: aliasRef assertions failed: shape=${builtins.toString shapeOk} rejected=${builtins.toJSON rejected}";
in
{
  name = "retroarch";
  catalog = [
    aliasDistribution
    aliasFceumm
    aliasNestopia
  ];
  templates = [ aliasRetroarchTemplate ];
  presets = [ aliasRetroarchPreset ];
  systems = [
    (mkSystemIndex {
      system = "alias-retroarch";
      templates = [ aliasRetroarchTemplate ];
      presets = [ aliasRetroarchPreset ];
      systemDefault = aliasRetroarchPreset;
    })
  ];
  assertions = [
    aliasRefAssertion
    aliasRefMismatchAssertion
  ];
}

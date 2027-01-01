{ helpers, standalone }:
let
  inherit (helpers)
    lib
    requireName
    requireRefComponent
    normalizeChoiceSet
    normalizeRules
    displayAttrs
    writeJson
    ;
  inherit (lib) optionalAttrs;
  inherit (standalone)
    normalizeRelativeSubdir
    normalizeSaveDir
    normalizeStandaloneOptionsWith
    ;
in
{
  templateSchema = "nitropod.re3.template";

  mkRe3Template =
    {
      id,
      system,
      executable,
      saveDir,
      configDir,
      cacheDir,
      iniFile ? null,
      setFile ? null,
      options ? { },
      rules ? [ ],
      display ? null,
    }:
    let
      context = "mkRe3Template";
      id' = requireRefComponent "${context}.id" id;
      system' = requireName "${context}.system" system;
      executable' = normalizeChoiceSet {
        kind = "executable";
        context = "${context}.executable";
        value = executable;
      };
      saveDir' = normalizeSaveDir "${context}.saveDir" saveDir;
      configDir' = normalizeSaveDir "${context}.configDir" configDir;
      cacheDir' = normalizeSaveDir "${context}.cacheDir" cacheDir;
      iniFile' = if iniFile == null then null else normalizeRelativeSubdir "${context}.iniFile" iniFile;
      setFile' = if setFile == null then null else normalizeRelativeSubdir "${context}.setFile" setFile;
      options' = normalizeStandaloneOptionsWith { allowApply = true; } "${context}.options" options;
      rules' = normalizeRules "${context}.rules" rules;
      document = {
        schema = "nitropod.re3.template";
        version = 1;
        id = id';
        system = system';
        executable = executable';
        saveDir = saveDir';
        configDir = configDir';
        cacheDir = cacheDir';
        options = options';
        rules = rules';
      }
      // optionalAttrs (iniFile' != null) { iniFile = iniFile'; }
      // optionalAttrs (setFile' != null) { setFile = setFile'; }
      // displayAttrs context display;
      file = writeJson "nitropod-re3-template-${id'}.json" document;
      path = "templates/${system'}/${id'}.json";
    in
    builtins.deepSeq document {
      id = id';
      system = system';
      inherit document file path;
    };
}

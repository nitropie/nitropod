{ helpers, standalone }:
let
  inherit (helpers)
    requireName
    requireRefComponent
    requireRef
    normalizeRules
    displayAttrs
    writeJson
    ;
  inherit (standalone)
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
      gamefiles,
      options ? { },
      rules ? [ ],
      display ? null,
    }:
    let
      context = "mkRe3Template";
      id' = requireRefComponent "${context}.id" id;
      system' = requireName "${context}.system" system;
      executable' = (requireRef "executable" "${context}.executable" executable).value;
      saveDir' = normalizeSaveDir "${context}.saveDir" saveDir;
      configDir' = normalizeSaveDir "${context}.configDir" configDir;
      cacheDir' = normalizeSaveDir "${context}.cacheDir" cacheDir;
      gamefiles' = normalizeSaveDir "${context}.gamefiles" gamefiles;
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
        gamefiles = gamefiles';
        options = options';
        rules = rules';
      }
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

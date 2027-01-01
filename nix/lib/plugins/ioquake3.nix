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
    normalizeRelativeSubdir
    normalizeSaveDir
    normalizeStandaloneOptionsWith
    ;
in
{
  templateSchema = "nitropod.ioquake3.template";

  mkIoquake3Template =
    {
      id,
      system,
      executable,
      saveDir,
      homePath ? "ioquake3",
      options ? { },
      rules ? [ ],
      display ? null,
    }:
    let
      context = "mkIoquake3Template";
      id' = requireRefComponent "${context}.id" id;
      system' = requireName "${context}.system" system;
      executable' = (requireRef "executable" "${context}.executable" executable).value;
      saveDir' = normalizeSaveDir "${context}.saveDir" saveDir;
      homePath' = normalizeRelativeSubdir "${context}.homePath" homePath;
      options' = normalizeStandaloneOptionsWith { allowApply = true; } "${context}.options" options;
      rules' = normalizeRules "${context}.rules" rules;
      document = {
        schema = "nitropod.ioquake3.template";
        version = 1;
        id = id';
        system = system';
        executable = executable';
        saveDir = saveDir';
        homePath = homePath';
        options = options';
        rules = rules';
      }
      // displayAttrs context display;
      file = writeJson "nitropod-ioquake3-template-${id'}.json" document;
      path = "templates/${system'}/${id'}.json";
    in
    builtins.deepSeq document {
      id = id';
      system = system';
      inherit document file path;
    };
}

{ helpers, standalone }:
let
  inherit (helpers)
    fail
    requireAttrs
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
  templateSchema = "nitropod.yquake2.template";

  mkYquake2Template =
    {
      id,
      system,
      executables,
      defaultExtension,
      saveDir,
      cfgDir ? "yquake2",
      options ? { },
      rules ? [ ],
      display ? null,
    }:
    let
      context = "mkYquake2Template";
      id' = requireRefComponent "${context}.id" id;
      system' = requireName "${context}.system" system;
      executablesObject = requireAttrs "${context}.executables" executables;
      extensionNames = builtins.attrNames executablesObject;
      executables' = builtins.listToAttrs (
        map (
          rawName:
          let
            ext = normalizeRelativeSubdir "${context}.executables key" rawName;
            exeRef = requireRef "executable" "${context}.executables.${ext}" executablesObject.${rawName};
          in
          {
            name = ext;
            value = exeRef.value;
          }
        ) extensionNames
      );
      defaultExtension' = normalizeRelativeSubdir "${context}.defaultExtension" defaultExtension;
      saveDir' = normalizeSaveDir "${context}.saveDir" saveDir;
      cfgDir' = normalizeRelativeSubdir "${context}.cfgDir" cfgDir;
      options' = normalizeStandaloneOptionsWith { allowApply = true; } "${context}.options" options;
      rules' = normalizeRules "${context}.rules" rules;
      document = {
        schema = "nitropod.yquake2.template";
        version = 1;
        id = id';
        system = system';
        executables = executables';
        defaultExtension = defaultExtension';
        saveDir = saveDir';
        cfgDir = cfgDir';
        options = options';
        rules = rules';
      }
      // displayAttrs context display;
      file = writeJson "nitropod-yquake2-template-${id'}.json" document;
      path = "templates/${system'}/${id'}.json";
    in
    if extensionNames == [ ] then
      fail "${context}.executables must not be empty"
    else if !(builtins.hasAttr defaultExtension' executables') then
      fail "${context}.defaultExtension \"${defaultExtension'}\" is not listed in executables"
    else
      builtins.deepSeq document {
        id = id';
        system = system';
        inherit document file path;
      };
}

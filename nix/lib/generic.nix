{ helpers }:
let
  inherit (helpers)
    lib
    fail
    requireAttrs
    requireList
    requireString
    requireNonEmptyString
    requirePathString
    requireName
    requireRefComponent
    ensureKeys
    refValue
    mkCatalogRef
    requireAliasRef
    mkSystemFileRef
    normalizeAliases
    mkAliasEntries
    normalizeEnumType
    normalizeOptionMetadata
    normalizeChoiceSet
    normalizeRules
    writeJson
    ;
  inherit (lib)
    elem
    hasInfix
    length
    optionalAttrs
    unique
    ;

  normalizeWrapActions =
    context: enum: value:
    let
      actions = requireList context value;
    in
    map (
      actionValue:
      let
        action = ensureKeys context [ "action" "tool" ] (requireAttrs "${context} entry" actionValue);
        kind = requireNonEmptyString "${context}.action" (
          action.action or (fail "${context} is missing action")
        );
      in
      if kind != "wrapWith" then
        fail "${context} action \"${kind}\" is not supported by a generic template"
      else
        {
          action = "wrapWith";
          tool = refValue "tool" "${context}.tool" (action.tool or (fail "${context} is missing tool"));
        }
    ) actions;

  normalizeGenericApply =
    context: enum: value:
    let
      object = requireAttrs context value;
      names = builtins.attrNames object;
      entries = map (
        name:
        if !(elem name enum) then
          fail "${context} value \"${name}\" is not one of the option values"
        else
          {
            inherit name;
            value = normalizeWrapActions "${context}.${name}" enum object.${name};
          }
      ) names;
    in
    builtins.listToAttrs entries;

  normalizeGenericOption =
    context: value:
    let
      object = ensureKeys context [ "type" "default" "metadata" "apply" ] (requireAttrs context value);
      optionType = normalizeEnumType "${context}.type" (
        object.type or (fail "${context} is missing type")
      );
      default = requireString "${context}.default" (
        object.default or (fail "${context} is missing default")
      );
      metadata = normalizeOptionMetadata "${context}.metadata" (
        object.metadata or (fail "${context} is missing metadata")
      );
      apply =
        if object ? apply then
          normalizeGenericApply "${context}.apply" optionType.enum object.apply
        else
          null;
    in
    if !(elem default optionType.enum) then
      fail "${context}.default \"${default}\" is not one of its values"
    else
      {
        type = optionType;
        inherit default metadata;
      }
      // optionalAttrs (apply != null) { inherit apply; };

  normalizeGenericOptions =
    context: value:
    let
      object = requireAttrs context value;
    in
    builtins.mapAttrs (
      name: optionValue:
      let
        optionName = requireNonEmptyString "${context} option name" name;
      in
      if hasInfix "." optionName then
        fail "${context} option \"${optionName}\" must not contain dots"
      else
        normalizeGenericOption "${context}.${optionName}" optionValue
    ) object;

  normalizeGenericExecutableMetadata =
    context: value:
    let
      object = ensureKeys context [ "displayName" ] (requireAttrs context value);
    in
    {
      displayName = requireNonEmptyString "${context}.displayName" (
        object.displayName or (fail "${context} is missing displayName")
      );
    };
in
{
  mkSystemFile =
    {
      id,
      path,
      metadata,
    }:
    let
      id' = requireName "mkSystemFile.id" id;
      path' = requirePathString "mkSystemFile.path" path;
      metadataObject = ensureKeys "mkSystemFile.metadata" [ "name" "gitRepo" "gitCommitSha1" ] (
        requireAttrs "mkSystemFile.metadata" metadata
      );
      metadata' = {
        name = requireNonEmptyString "mkSystemFile.metadata.name" (
          metadataObject.name or (fail "mkSystemFile.metadata is missing name")
        );
      }
      // optionalAttrs (metadataObject ? gitRepo) {
        gitRepo = requireNonEmptyString "mkSystemFile.metadata.gitRepo" metadataObject.gitRepo;
      }
      // optionalAttrs (metadataObject ? gitCommitSha1) {
        gitCommitSha1 = requireNonEmptyString "mkSystemFile.metadata.gitCommitSha1" metadataObject.gitCommitSha1;
      };
      entry = {
        id = id';
        path = path';
        metadata = metadata';
      };
      ref = mkSystemFileRef id';
    in
    builtins.deepSeq entry { inherit ref entry; };

  mkTool =
    {
      name,
      release,
      exec,
      aliases ? [ "latest" ],
    }:
    let
      name' = requireRefComponent "mkTool.name" name;
      release' = requireRefComponent "mkTool.release" release;
      exec' = requirePathString "mkTool.exec" exec;
      aliases' = normalizeAliases "mkTool.aliases" aliases;
      document = {
        schema = "nitropod.tool";
        version = 1;
        name = name';
        release = release';
        exec = exec';
      };
      aliasesTable = builtins.listToAttrs (
        map (alias: {
          name = alias;
          value = release';
        }) aliases'
      );
      ref = mkCatalogRef "tool" name' release';
      aliasRef = requireAliasRef "mkTool" "tool" name' aliases';
      file = writeJson "nitropod-tool-${name'}-${release'}.json" document;
      path = "catalog/tools/${name'}-${release'}.json";
    in
    builtins.deepSeq aliases' (
      builtins.deepSeq document {
        inherit
          ref
          aliasRef
          document
          file
          path
          ;
        aliases = aliasesTable;
        aliasEntries = mkAliasEntries "generic" "tools" name' release' aliases';
      }
    );

  mkGenericExecutable =
    {
      name,
      release,
      metadata,
      exec,
      aliases ? [ "latest" ],
    }:
    let
      name' = requireRefComponent "mkGenericExecutable.name" name;
      release' = requireRefComponent "mkGenericExecutable.release" release;
      metadata' = normalizeGenericExecutableMetadata "mkGenericExecutable.metadata" metadata;
      exec' = requirePathString "mkGenericExecutable.exec" exec;
      aliases' = normalizeAliases "mkGenericExecutable.aliases" aliases;
      document = {
        schema = "nitropod.generic.executable";
        version = 1;
        name = name';
        release = release';
        metadata = metadata';
        exec = exec';
      };
      aliasesTable = builtins.listToAttrs (
        map (alias: {
          name = alias;
          value = release';
        }) aliases'
      );
      ref = mkCatalogRef "executable" name' release';
      aliasRef = requireAliasRef "mkGenericExecutable" "executable" name' aliases';
      file = writeJson "nitropod-generic-executable-${name'}-${release'}.json" document;
      path = "catalog/generic/executables/${name'}-${release'}.json";
    in
    builtins.deepSeq aliases' (
      builtins.deepSeq document {
        inherit
          ref
          aliasRef
          document
          file
          path
          ;
        aliases = aliasesTable;
        aliasEntries = mkAliasEntries "generic" "executables" name' release' aliases';
      }
    );

  mkGenericTemplate =
    {
      id,
      system,
      executable,
      args ? [ ],
      options ? { },
      rules ? [ ],
    }:
    let
      id' = requireRefComponent "mkGenericTemplate.id" id;
      system' = requireName "mkGenericTemplate.system" system;
      executable' = normalizeChoiceSet {
        kind = "executable";
        context = "mkGenericTemplate.executable";
        value = executable;
      };
      args' = map (arg: requireString "mkGenericTemplate.args entry" arg) (
        requireList "mkGenericTemplate.args" args
      );
      options' = normalizeGenericOptions "mkGenericTemplate.options" options;
      rules' = normalizeRules "mkGenericTemplate.rules" rules;
      document = {
        schema = "nitropod.generic.template";
        version = 1;
        id = id';
        system = system';
        executable = executable';
        args = args';
        options = options';
        rules = rules';
      };
      file = writeJson "nitropod-generic-template-${id'}.json" document;
      path = "templates/${system'}/${id'}.json";
    in
    builtins.deepSeq document {
      id = id';
      system = system';
      inherit document file path;
    };
}

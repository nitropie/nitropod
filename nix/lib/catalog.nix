{ helpers }:
let
  inherit (helpers)
    fail
    requireAttrs
    requireNonEmptyString
    requirePathString
    requireName
    requireRefComponent
    ensureKeys
    mkCatalogRef
    requireAliasRef
    mkSystemFileRef
    normalizeAliases
    mkAliasEntries
    writeJson
    ;
  inherit (helpers.lib) optionalAttrs;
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
}

{ helpers, nitropod }:
let
  inherit (helpers)
    pkgs
    lib
    fail
    requireList
    requireNonEmptyString
    ;
  inherit (lib)
    concatStrings
    concatMap
    elem
    escapeShellArg
    filter
    foldl'
    hasInfix
    length
    splitString
    unique
    ;
  inherit (builtins)
    attrNames
    dirOf
    isAttrs
    isString
    ;

  validation = import ./validate.nix { inherit pkgs; };

  safeName = lib.replaceStrings [ "/" " " ":" ] [ "-" "-" "-" ];

  requireRelativePath =
    context: value:
    let
      text = requireNonEmptyString context value;
      segments = splitString "/" text;
    in
    if
      hasInfix "\\" text
      || elem "" segments
      || lib.any (segment: segment == "." || segment == "..") segments
    then
      fail "${context} must be a canonical relative path without empty, . or .. segments"
    else
      text;

  objectFiles =
    context: schema: objects:
    map (
      object:
      if
        isAttrs object
        && isAttrs (object.document or null)
        && (object.document.schema or null) == schema
        && isString (object.path or null)
        && object.path != ""
        && isAttrs (object.file or null)
      then
        {
          path = requireRelativePath "${context}.path" object.path;
          file = object.file;
        }
      else
        fail "${context} entries must be ${schema} constructor results"
    ) (requireList context objects);

  mergeAlias =
    accumulated: entry:
    let
      group = accumulated.${entry.group} or { };
      section = group.${entry.section} or { };
      name = section.${entry.name} or { };
    in
    if builtins.hasAttr entry.alias name then
      fail "mkRoot: duplicate alias \"${entry.name}@${entry.alias}\""
    else
      accumulated
      // {
        ${entry.group} = group // {
          ${entry.section} = section // {
            ${entry.name} = name // {
              ${entry.alias} = entry.release;
            };
          };
        };
      };
in
{
  mkRoot =
    {
      catalog ? [ ],
      templates ? [ ],
      presentations ? [ ],
      systems ? [ ],
      presets ? [ ],
      configurator ? nitropod,
    }:
    let
      catalogObjects = requireList "mkRoot.catalog" catalog;
      catalogFiles = filter (entry: entry != null) (
        map (
          object:
          let
            ref =
              if isAttrs object && isAttrs (object.ref or null) then
                object.ref
              else
                fail "mkRoot.catalog entries must be catalog constructor results";
            kind = ref.kind or null;
          in
          if kind == "system-file" then
            null
          else
            {
              path = requireRelativePath "mkRoot.catalog path" object.path;
              file = object.file;
            }
        ) catalogObjects
      );
      systemFileEntries =
        map
          (
            object:
            if isAttrs object && isAttrs (object.entry or null) then
              object.entry
            else
              fail "mkRoot.catalog system file entries must be mkSystemFile results"
          )
          (
            filter (
              object: isAttrs object && isAttrs (object.ref or null) && (object.ref.kind or null) == "system-file"
            ) catalogObjects
          );
      systemFilesDocument = {
        schema = "nitropod.system-files";
        version = 1;
        files = systemFileEntries;
      };
      systemFilesEntry = {
        path = "catalog/system-files.json";
        file = pkgs.writeText "nitropod-system-files.json" (builtins.toJSON systemFilesDocument);
      };
      aliasEntries = concatMap (
        object:
        if isAttrs object && isAttrs (object.ref or null) && (object.ref.kind or null) != "system-file" then
          if isAttrs object && builtins.isList (object.aliasEntries or null) then
            object.aliasEntries
          else
            fail "mkRoot.catalog constructor result is missing aliasEntries"
        else
          [ ]
      ) catalogObjects;
      mergedAliases = foldl' mergeAlias { } aliasEntries;
      aliasFiles = map (group: {
        path = "catalog/${group}/aliases.json";
        file = pkgs.writeText "nitropod-aliases-${safeName group}.json" (
          builtins.toJSON (
            {
              schema = "nitropod.aliases";
              version = 1;
            }
            // mergedAliases.${group}
          )
        );
      }) (attrNames mergedAliases);
      templateObjects = requireList "mkRoot.templates" templates;
      templateFiles = map (
        object:
        if isAttrs object && isAttrs (object.document or null) then
          {
            path = requireRelativePath "mkRoot.templates.path" object.path;
            file = object.file;
          }
        else
          fail "mkRoot.templates entries must be template constructor results"
      ) templateObjects;
      presentationFiles = objectFiles "mkRoot.presentations" "nitropod.presentation" presentations;
      systemObjects = requireList "mkRoot.systems" systems;
      systemIndexFiles = objectFiles "mkRoot.systems" "nitropod.system" systems;
      presetObjects = requireList "mkRoot.presets" presets;
      presetFiles = objectFiles "mkRoot.presets" "nitropod.preset" presets;
      presetExists =
        system: uuid: builtins.any (preset: preset.system == system && preset.uuid == uuid) presetObjects;
      validateSystem =
        object:
        let
          document = object.document;
          system = document.system or "<missing>";
          listedPresets = document.presets or [ ];
          systemDefault = document.systemDefault or null;
          missingPresets = filter (uuid: !(presetExists system uuid)) listedPresets;
        in
        if !(isString systemDefault) || systemDefault == "" then
          fail "mkRoot: system \"${toString system}\" has an invalid systemDefault"
        else if !(elem systemDefault listedPresets) then
          fail "mkRoot: system \"${toString system}\" systemDefault \"${systemDefault}\" is not listed in presets"
        else if !(presetExists system systemDefault) then
          fail "mkRoot: system \"${toString system}\" systemDefault preset \"${systemDefault}\" is missing"
        else if missingPresets != [ ] then
          fail "mkRoot: system \"${toString system}\" references missing preset \"${builtins.head missingPresets}\""
        else
          true;
      systemValidations = map validateSystem systemObjects;
      allEntries =
        catalogFiles
        ++ [ systemFilesEntry ]
        ++ aliasFiles
        ++ templateFiles
        ++ presentationFiles
        ++ systemIndexFiles
        ++ presetFiles;
      outputPaths = map (entry: entry.path) allEntries;
      uniqueOutputPaths = unique outputPaths;
      validationScript = validation.mkValidateScript { nitropod = configurator; };
      linkEntry =
        entry:
        let
          parent = dirOf entry.path;
        in
        ''
          mkdir -p "$out"/${escapeShellArg parent}
          ln -s ${escapeShellArg (toString entry.file)} "$out"/${escapeShellArg entry.path}
        '';
    in
    builtins.deepSeq systemValidations (
      if length outputPaths != length uniqueOutputPaths then
        fail "mkRoot: duplicate output path"
      else if elem "" outputPaths then
        fail "mkRoot: output path must not be empty"
      else
        pkgs.runCommand "nitropod-root" { } (
          ''
            set -euo pipefail
            mkdir -p $out/catalog $out/templates $out/systems $out/presets $out/presentation
          ''
          + concatStrings (map linkEntry allEntries)
          + ''
            ${escapeShellArg "${validationScript}"} "$out"
          ''
        )
    );
}

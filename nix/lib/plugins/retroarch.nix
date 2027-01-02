{
  helpers,
  nitropod ? helpers.pkgs.callPackage ../../package.nix { },
  probe ? helpers.pkgs.callPackage ../../tools/plugins/retroarch/probe.nix { },
}:
let
  inherit (helpers)
    pkgs
    lib
    fail
    requireAttrs
    requireList
    requireBool
    requireString
    requireNonEmptyString
    requirePathString
    requirePositiveInt
    requireName
    requireRefComponent
    ensureKeys
    requireRef
    mkCatalogRef
    requireAliasRef
    mkCoreOptionRef
    normalizeAliases
    mkAliasEntries
    normalizeEnumType
    normalizeOptionMetadata
    normalizeOptionMetadataOptional
    normalizeValueLabels
    normalizeChoiceSet
    normalizeRules
    displayAttrs
    writeJson
    ;
  inherit (lib)
    elem
    escapeShellArg
    filter
    hasInfix
    isDerivation
    length
    optionalAttrs
    optionalString
    unique
    ;
  inherit (builtins)
    isAttrs
    isBool
    isPath
    typeOf
    ;

  normalizeDistributionMetadata =
    context: value:
    let
      object = ensureKeys context [
        "distributionName"
        "semver"
        "releasedAt"
        "gitRepo"
        "gitCommitSha1"
      ] (requireAttrs context value);
      distributionName = requireNonEmptyString "${context}.distributionName" (
        object.distributionName or (fail "${context} is missing distributionName")
      );
    in
    {
      inherit distributionName;
    }
    // optionalAttrs (object ? semver) {
      semver = requireNonEmptyString "${context}.semver" object.semver;
    }
    // optionalAttrs (object ? releasedAt) {
      releasedAt = requireNonEmptyString "${context}.releasedAt" object.releasedAt;
    }
    // optionalAttrs (object ? gitRepo) {
      gitRepo = requireNonEmptyString "${context}.gitRepo" object.gitRepo;
    }
    // optionalAttrs (object ? gitCommitSha1) {
      gitCommitSha1 = requireNonEmptyString "${context}.gitCommitSha1" object.gitCommitSha1;
    };

  normalizeCoreMetadata =
    context: value:
    let
      object = ensureKeys context [
        "displayName"
        "corename"
        "license"
        "authors"
        "description"
        "gitRepo"
        "gitCommitSha1"
      ] (requireAttrs context value);
      displayName = requireNonEmptyString "${context}.displayName" (
        object.displayName or (fail "${context} is missing displayName")
      );
    in
    {
      inherit displayName;
    }
    // optionalAttrs (object ? corename) {
      corename = requireNonEmptyString "${context}.corename" object.corename;
    }
    // optionalAttrs (object ? license) {
      license = requireNonEmptyString "${context}.license" object.license;
    }
    // optionalAttrs (object ? authors) {
      authors = map (author: requireNonEmptyString "${context}.authors entry" author) (
        requireList "${context}.authors" object.authors
      );
    }
    // optionalAttrs (object ? description) {
      description = requireString "${context}.description" object.description;
    }
    // optionalAttrs (object ? gitRepo) {
      gitRepo = requireNonEmptyString "${context}.gitRepo" object.gitRepo;
    }
    // optionalAttrs (object ? gitCommitSha1) {
      gitCommitSha1 = requireNonEmptyString "${context}.gitCommitSha1" object.gitCommitSha1;
    };

  normalizeOptionAction =
    context: value:
    let
      object = requireAttrs context value;
      action = requireNonEmptyString "${context}.action" (
        object.action or (fail "${context} is missing action")
      );
    in
    if action == "contentSuffix" then
      let
        checked = ensureKeys context [ "action" "suffix" ] object;
      in
      {
        action = "contentSuffix";
        suffix = requireNonEmptyString "${context}.suffix" (
          checked.suffix or (fail "${context} is missing suffix")
        );
      }
    else if action == "addArgs" then
      let
        checked = ensureKeys context [ "action" "args" ] object;
      in
      {
        action = "addArgs";
        args = map (item: requireString "${context}.args entry" item) (
          requireList "${context}.args" (checked.args or (fail "${context} is missing args"))
        );
      }
    else if action == "linkContent" then
      let
        checked = ensureKeys context [ "action" "name" ] object;
      in
      {
        action = "linkContent";
        name = requireNonEmptyString "${context}.name" (
          checked.name or (fail "${context} is missing name")
        );
      }
    else if action == "writeFile" then
      let
        checked = ensureKeys context [ "action" "name" "template" ] object;
      in
      {
        action = "writeFile";
        name = requireNonEmptyString "${context}.name" (
          checked.name or (fail "${context} is missing name")
        );
        template = requireString "${context}.template" (
          checked.template or (fail "${context} is missing template")
        );
      }
    else if action == "setKey" then
      let
        checked = ensureKeys context [ "action" "target" "key" "value" ] object;
        target = requireNonEmptyString "${context}.target" (
          checked.target or (fail "${context} is missing target")
        );
      in
      if
        !(elem target [
          "retroarch"
          "core"
        ])
      then
        fail "${context}.target must be \"retroarch\" or \"core\""
      else
        {
          action = "setKey";
          inherit target;
          key = requireNonEmptyString "${context}.key" (checked.key or (fail "${context} is missing key"));
          value = requireString "${context}.value" (checked.value or (fail "${context} is missing value"));
        }
    else
      fail "${context} has unknown action \"${action}\"";

  normalizeOptionKey =
    context: value:
    let
      key = requireName context value;
    in
    if hasInfix "." key then fail "${context} \"${key}\" must not contain dots" else key;

  normalizeOptionApplyEntries =
    context: value:
    let
      object = requireAttrs context value;
      names = builtins.attrNames object;
    in
    builtins.listToAttrs (
      map (name: {
        inherit name;
        value = map (normalizeOptionAction "${context}.${name}") (
          requireList "${context}.${name}" object.${name}
        );
      }) names
    );

  normalizeOptionApply =
    context: enum: value:
    let
      normalized = normalizeOptionApplyEntries context value;
      invalid = filter (name: !(elem name enum)) (builtins.attrNames normalized);
    in
    if invalid != [ ] then
      fail "${context} value \"${builtins.head invalid}\" is not one of the option values"
    else
      normalized;

  normalizeOptionApplyShape =
    context: value:
    let
      normalized = normalizeOptionApplyEntries context value;
      checks = map (name: requireNonEmptyString "${context} option value key" name) (
        builtins.attrNames normalized
      );
    in
    builtins.deepSeq checks normalized;

  normalizeCoreOptionMetadata =
    context: enum: value:
    let
      object = requireAttrs context value;
      hasLabels = object ? valueLabels;
      labels =
        if hasLabels then normalizeValueLabels "${context}.valueLabels" enum object.valueLabels else null;
      baseObject = if hasLabels then builtins.removeAttrs object [ "valueLabels" ] else object;
      base = normalizeOptionMetadata context baseObject;
    in
    base // optionalAttrs (labels != null) { valueLabels = labels; };

  normalizePatchOptionMetadata =
    context: enum: value:
    let
      object = requireAttrs context value;
      hasLabels = object ? valueLabels;
      labels =
        if hasLabels then normalizeValueLabels "${context}.valueLabels" enum object.valueLabels else null;
      baseObject = if hasLabels then builtins.removeAttrs object [ "valueLabels" ] else object;
      base = normalizeOptionMetadataOptional context baseObject;
    in
    base // optionalAttrs (labels != null) { valueLabels = labels; };

  normalizeUniqueStrings =
    context: value:
    let
      items = requireList context value;
      strings = map (item: requireNonEmptyString "${context} entry" item) items;
    in
    if strings == [ ] then
      fail "${context} must not be empty"
    else if length strings != length (unique strings) then
      fail "${context} has duplicate values"
    else
      strings;

  normalizeOptionDefs =
    context: value:
    let
      items = requireList context value;
      normalized = lib.imap0 (
        index:
        let
          optionContext = "${context}[${toString index}]";
        in
        optionValue:
        let
          option = ensureKeys optionContext [ "key" "type" "default" "metadata" "apply" ] (
            requireAttrs optionContext optionValue
          );
          key = normalizeOptionKey "${optionContext}.key" (
            option.key or (fail "${optionContext} is missing key")
          );
          optionType = normalizeEnumType "${optionContext}.type" (
            option.type or (fail "${optionContext} is missing type")
          );
          default = requireString "${optionContext}.default" (
            option.default or (fail "${optionContext} is missing default")
          );
          metadata = normalizeCoreOptionMetadata "${optionContext}.metadata" optionType.enum (
            option.metadata or (fail "${optionContext} is missing metadata")
          );
          apply =
            if option ? apply then
              normalizeOptionApply "${optionContext}.apply" optionType.enum option.apply
            else
              null;
        in
        if !(elem default optionType.enum) then
          fail "${optionContext}.default \"${default}\" is not one of its values"
        else
          {
            inherit key;
            origin = "manual";
            type = optionType;
            inherit default metadata;
          }
          // optionalAttrs (apply != null) { inherit apply; }
      ) items;
      keys = map (option: option.key) normalized;
    in
    if length keys != length (unique keys) then
      fail "${context} has duplicate option keys"
    else
      normalized;

  normalizePatchEntry =
    context: key: value:
    let
      what = "${context} patch entry for option \"${key}\"";
      entry = ensureKeys what [ "type" "addValues" "default" "metadata" "apply" ] (
        requireAttrs what value
      );
      hasType = entry ? type;
      hasAddValues = entry ? addValues;
      optionType = if hasType then normalizeEnumType "${what}.type" entry.type else null;
      addValues =
        if hasAddValues then normalizeUniqueStrings "${what}.addValues" entry.addValues else null;
    in
    if entry == { } then
      fail "${what} must not be empty"
    else if hasType && hasAddValues then
      fail "${what} cannot set both type and addValues"
    else
      let
        default = if entry ? default then requireString "${what}.default" entry.default else null;
        metadataEnum = if optionType != null then optionType.enum else null;
        metadata =
          if entry ? metadata then
            normalizePatchOptionMetadata "${what}.metadata" metadataEnum entry.metadata
          else
            null;
        apply =
          if entry ? apply then
            if optionType != null then
              normalizeOptionApply "${what}.apply" optionType.enum entry.apply
            else
              normalizeOptionApplyShape "${what}.apply" entry.apply
          else
            null;
      in
      if default != null && optionType != null && !(elem default optionType.enum) then
        fail "${what}.default \"${default}\" is not one of its values"
      else
        optionalAttrs (optionType != null) { type = optionType; }
        // optionalAttrs (addValues != null) { inherit addValues; }
        // optionalAttrs (default != null) { inherit default; }
        // optionalAttrs (metadata != null) { inherit metadata; }
        // optionalAttrs (apply != null) { inherit apply; };

  normalizeOptionPatch =
    context: value:
    let
      object = requireAttrs context value;
      names = builtins.attrNames object;
      entries = map (
        rawKey:
        let
          key = normalizeOptionKey "${context} key" rawKey;
        in
        {
          name = key;
          value = normalizePatchEntry context key object.${rawKey};
        }
      ) names;
    in
    builtins.listToAttrs entries;

  normalizeProbe =
    context: value:
    if isBool value then
      builtins.deepSeq value {
        enable = value;
        allowInit = false;
        timeout = 10;
        content = null;
      }
    else if isAttrs value then
      let
        object = ensureKeys context [ "enable" "allowInit" "timeout" "content" ] (
          requireAttrs context value
        );
        enable = if object ? enable then requireBool "${context}.enable" object.enable else false;
        allowInit =
          if object ? allowInit then requireBool "${context}.allowInit" object.allowInit else false;
        timeout = if object ? timeout then requirePositiveInt "${context}.timeout" object.timeout else 10;
        rawContent = if object ? content then object.content else null;
        content =
          if rawContent == null then
            null
          else if isPath rawContent || isDerivation rawContent then
            "${rawContent}"
          else
            fail "${context}.content must be a path or derivation, got ${typeOf rawContent}";
      in
      if allowInit && content != null then
        fail "${context}.content cannot be combined with allowInit = true"
      else
        builtins.deepSeq [ enable allowInit timeout content ] {
          inherit
            enable
            allowInit
            timeout
            content
            ;
        }
    else
      fail "${context} must be a boolean or attribute set, got ${typeOf value}";

  normalizeFixed =
    context: value:
    let
      object = requireAttrs context value;
      names = builtins.attrNames object;
    in
    builtins.listToAttrs (
      map (
        key:
        let
          key' = requireNonEmptyString "${context} key" key;
        in
        if hasInfix "." key' then
          fail "${context} key \"${key'}\" must not contain dots"
        else
          {
            name = key';
            value = requireString "${context}.${key'}" object.${key};
          }
      ) names
    );

  validConfigKey =
    key:
    key != ""
    && !(hasInfix "\n" key)
    && !(hasInfix "\r" key)
    && !(hasInfix "=" key)
    && builtins.match "[[:space:]]*" key == null;

  normalizeConfigPlacement =
    context: value:
    let
      object = ensureKeys context [ "postIncludeKeys" ] (requireAttrs context value);
      rawKeys = requireList "${context}.postIncludeKeys" (
        object.postIncludeKeys or (fail "${context} is missing postIncludeKeys")
      );
      keys = map (
        key:
        let
          key' = requireNonEmptyString "${context}.postIncludeKeys entry" key;
        in
        if validConfigKey key' then key' else fail "config key \"${key'}\" is invalid"
      ) rawKeys;
    in
    if length keys != length (unique keys) then
      fail "${context}.postIncludeKeys has duplicate entries"
    else
      { postIncludeKeys = keys; };

  normalizeLaunch =
    context: value:
    let
      object = ensureKeys context [ "stdin" ] (requireAttrs context value);
      stdinValue = requireNonEmptyString "${context}.stdin" (
        object.stdin or (fail "${context} is missing stdin")
      );
    in
    if
      !(elem stdinValue [
        "inherit"
        "null"
      ])
    then
      fail "${context}.stdin must be \"inherit\" or \"null\""
    else if stdinValue == "null" then
      { stdin = stdinValue; }
    else
      null;

  normalizeExposure =
    {
      context,
      value,
      exposed,
    }:
    let
      object = ensureKeys context [ "exposed" "fixed" ] (requireAttrs context value);
      rawExposed = requireList "${context}.exposed" (
        object.exposed or (fail "${context} is missing exposed")
      );
      exposedKeys = map exposed rawExposed;
      fixed = normalizeFixed "${context}.fixed" (object.fixed or (fail "${context} is missing fixed"));
    in
    if length exposedKeys != length (unique exposedKeys) then
      fail "${context}.exposed has duplicate entries"
    else if filter (key: builtins.hasAttr key fixed) exposedKeys != [ ] then
      fail "${context}.exposed and fixed must not overlap"
    else
      {
        exposed = exposedKeys;
        inherit fixed;
      };

  normalizeCoreChoices =
    context: value:
    let
      object = ensureKeys context [ "choices" "default" "perCore" ] (requireAttrs context value);
      rawChoices = requireList "${context}.choices" (
        object.choices or (fail "${context} is missing choices")
      );
      choices = map (item: requireRef "core" "${context}.choices entry" item) rawChoices;
      choiceValues = map (item: item.value) choices;
      default = requireRef "core" "${context}.default" (
        object.default or (fail "${context} is missing default")
      );
      rawPerCore = if object ? perCore then requireList "${context}.perCore" object.perCore else [ ];
      perCoreEntries = lib.imap0 (
        index: value:
        let
          entryContext = "${context}.perCore[${toString index}]";
          entry = ensureKeys entryContext [ "core" "exposed" "fixed" "exposeAll" "defaults" ] (
            requireAttrs entryContext value
          );
          core = requireRef "core" "${entryContext}.core" (
            entry.core or (fail "${entryContext} is missing core")
          );
          coreName = requireName "${entryContext}.core name" (
            core.name or (fail "${entryContext}.core is missing name")
          );
          exposed =
            if entry ? exposed then
              map (
                optionValue:
                let
                  optionRef = requireRef "core-option" "${entryContext}.exposed entry" optionValue;
                  optionCoreName =
                    if builtins.isAttrs (optionRef.core or null) && builtins.isString (optionRef.core.name or null) then
                      optionRef.core.name
                    else
                      fail "${entryContext}.exposed entry must carry a core ref";
                in
                if optionCoreName != coreName then
                  fail "${entryContext}.exposed entry belongs to core \"${optionCoreName}\", not \"${coreName}\""
                else
                  requireNonEmptyString "${entryContext}.exposed key" (
                    optionRef.key or (fail "${entryContext}.exposed entry is missing key")
                  )
              ) (requireList "${entryContext}.exposed" entry.exposed)
            else
              [ ];
          exposure = normalizeExposure {
            context = entryContext;
            value = {
              inherit exposed;
              fixed = entry.fixed or { };
            };
            exposed = key: requireNonEmptyString "${entryContext}.exposed entry" key;
          };
          exposeAll =
            if entry ? exposeAll then requireBool "${entryContext}.exposeAll" entry.exposeAll else false;
          defaults = normalizeFixed "${entryContext}.defaults" (entry.defaults or { });
          overlap = filter (key: builtins.hasAttr key exposure.fixed) (builtins.attrNames defaults);
        in
        if !(elem core.value choiceValues) then
          fail "${entryContext}.core must be listed in ${context}.choices"
        else if overlap != [ ] then
          fail "${entryContext}.defaults and fixed must not overlap: ${builtins.concatStringsSep ", " overlap}"
        else
          {
            name = coreName;
            value =
              exposure
              // lib.optionalAttrs exposeAll { inherit exposeAll; }
              // lib.optionalAttrs (defaults != { }) { inherit defaults; };
          }
      ) rawPerCore;
      perCoreNames = map (entry: entry.name) perCoreEntries;
    in
    if choices == [ ] then
      fail "${context}.choices must not be empty"
    else if length choiceValues != length (unique choiceValues) then
      fail "${context}.choices contains duplicate refs"
    else if !(elem default.value choiceValues) then
      fail "${context}.default must be listed in choices"
    else if length perCoreNames != length (unique perCoreNames) then
      fail "${context}.perCore has duplicate core names"
    else
      {
        choices = choiceValues;
        default = default.value;
        perCore = builtins.listToAttrs perCoreEntries;
      };

  normalizeSystemFiles =
    context: value:
    let
      items = requireList context value;
      normalized = lib.imap0 (
        index: value:
        let
          slotContext = "${context}[${toString index}]";
          object = ensureKeys slotContext [ "slot" "linkName" "required" "choices" "default" ] (
            requireAttrs slotContext value
          );
          slot = requireNonEmptyString "${slotContext}.slot" (
            object.slot or (fail "${slotContext} is missing slot")
          );
          linkName = requireNonEmptyString "${slotContext}.linkName" (
            object.linkName or (fail "${slotContext} is missing linkName")
          );
          required =
            if object ? required then requireBool "${slotContext}.required" object.required else false;
          rawChoices = requireList "${slotContext}.choices" (
            object.choices or (fail "${slotContext} is missing choices")
          );
          choiceRefs = map (item: requireRef "system-file" "${slotContext}.choices entry" item) rawChoices;
          choiceValues = map (item: item.value) choiceRefs;
          defaultRef =
            if object ? default && object.default != null then
              requireRef "system-file" "${slotContext}.default" object.default
            else
              null;
          defaultValue = if defaultRef == null then null else defaultRef.value;
        in
        if hasInfix "." slot then
          fail "${slotContext}.slot \"${slot}\" must not contain dots"
        else if choiceValues == [ ] then
          fail "${slotContext}.choices must not be empty"
        else if length choiceValues != length (unique choiceValues) then
          fail "${slotContext}.choices contains duplicate refs"
        else if required && defaultValue == null then
          fail "${slotContext} requires a non-null default"
        else if defaultValue != null && !(elem defaultValue choiceValues) then
          fail "${slotContext}.default must be listed in choices"
        else
          {
            inherit
              slot
              linkName
              required
              ;
            choices = choiceValues;
            default = defaultValue;
          }
      ) items;
      slots = map (item: item.slot) normalized;
    in
    if length slots != length (unique slots) then fail "${context} has duplicate slots" else normalized;

  mkDistribution =
    {
      name,
      release,
      metadata,
      exec,
      baseConfig,
      optionDefs,
      aliases,
      configPlacement,
      context,
    }:
    let
      name' = requireRefComponent "${context}.name" name;
      release' = requireRefComponent "${context}.release" release;
      metadata' = normalizeDistributionMetadata "${context}.metadata" metadata;
      exec' = requirePathString "${context}.exec" exec;
      baseConfig' = requirePathString "${context}.baseConfig" baseConfig;
      config' = normalizeOptionDefs "${context}.optionDefs" optionDefs;
      aliases' = normalizeAliases "${context}.aliases" aliases;
      configPlacement' =
        if configPlacement == null then
          null
        else
          normalizeConfigPlacement "${context}.configPlacement" configPlacement;
      document = {
        schema = "nitropod.retroarch.distribution";
        version = 1;
        name = name';
        release = release';
        metadata = metadata';
        exec = exec';
        baseConfig = baseConfig';
        config = config';
      }
      // optionalAttrs (configPlacement' != null) {
        configPlacement = configPlacement';
      };
      aliasesTable = builtins.listToAttrs (
        map (alias: {
          name = alias;
          value = release';
        }) aliases'
      );
      ref = mkCatalogRef "distribution" name' release';
      aliasRef = requireAliasRef context "distribution" name' aliases';
      file = writeJson "nitropod-retroarch-distribution-${name'}-${release'}.json" document;
      path = "catalog/retroarch/distributions/${name'}-${release'}.json";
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
        aliasEntries = mkAliasEntries "retroarch" "distributions" name' release' aliases';
      }
    );

  normalizeCoreFlavors =
    context: value:
    let
      object = requireAttrs context value;
      names = builtins.attrNames object;
      entries = map (
        rawKey:
        let
          key = requireNonEmptyString "${context} key" rawKey;
          flavorContext = "${context}.${key}";
          flavor = ensureKeys flavorContext [ "library" "libretroDirectory" ] (
            requireAttrs flavorContext object.${rawKey}
          );
          library = requirePathString "${flavorContext}.library" (
            flavor.library or (fail "${flavorContext} is missing library")
          );
          libretroDirectory =
            if flavor ? libretroDirectory then
              requirePathString "${flavorContext}.libretroDirectory" flavor.libretroDirectory
            else
              null;
        in
        {
          name = key;
          value = {
            inherit library;
          }
          // optionalAttrs (libretroDirectory != null) {
            inherit libretroDirectory;
          };
        }
      ) names;
    in
    builtins.listToAttrs entries;

  normalizeCoreBase =
    {
      context,
      name,
      release,
      metadata,
      library,
      engine,
      flavors,
      supportedExtensions,
      aliases,
    }:
    let
      name' = requireRefComponent "${context}.name" name;
      release' = requireRefComponent "${context}.release" release;
      metadata' = normalizeCoreMetadata "${context}.metadata" metadata;
      library' = requirePathString "${context}.library" library;
      engine' = if engine == null then null else requireNonEmptyString "${context}.engine" engine;
      flavors' = if flavors == null then null else normalizeCoreFlavors "${context}.flavors" flavors;
      supportedExtensions' = map (
        extension: requireNonEmptyString "${context}.supportedExtensions entry" extension
      ) (requireList "${context}.supportedExtensions" supportedExtensions);
      aliases' = normalizeAliases "${context}.aliases" aliases;
      aliasesTable = builtins.listToAttrs (
        map (alias: {
          name = alias;
          value = release';
        }) aliases'
      );
      ref = mkCatalogRef "core" name' release';
      aliasRef = requireAliasRef context "core" name' aliases';
      path = "catalog/retroarch/cores/${name'}-${release'}.json";
    in
    {
      inherit
        name'
        release'
        metadata'
        library'
        engine'
        flavors'
        supportedExtensions'
        aliases'
        aliasesTable
        ref
        aliasRef
        path
        ;
    };

  mkCoreManual =
    {
      base,
      options,
    }:
    let
      optionKeys = map (option: option.key) options;
      optionRef =
        key:
        if !(elem key optionKeys) then
          fail "mkRetroarchCore: core \"${base.name'}\" has no option \"${key}\""
        else
          mkCoreOptionRef base.ref key;
      document = {
        schema = "nitropod.retroarch.core";
        version = 1;
        name = base.name';
        release = base.release';
        metadata = base.metadata';
        library = base.library';
        supportedExtensions = base.supportedExtensions';
        options = options;
      }
      // optionalAttrs (base.engine' != null) { engine = base.engine'; }
      // optionalAttrs (base.flavors' != null) { flavors = base.flavors'; };
      file = writeJson "nitropod-retroarch-core-${base.name'}-${base.release'}.json" document;
    in
    builtins.deepSeq base.aliases' (
      builtins.deepSeq document {
        inherit
          document
          file
          optionRef
          ;
        ref = base.ref;
        aliasRef = base.aliasRef;
        path = base.path;
        aliases = base.aliasesTable;
        aliasEntries = mkAliasEntries "retroarch" "cores" base.name' base.release' base.aliases';
      }
    );

  mkCoreProbed =
    {
      base,
      addOptions,
      patchOptions,
      probeOptions,
    }:
    let
      spec = {
        name = base.name';
        release = base.release';
        metadata = base.metadata';
        library = base.library';
        supportedExtensions = base.supportedExtensions';
        add = addOptions;
        patch = patchOptions;
      }
      // optionalAttrs (base.engine' != null) { engine = base.engine'; }
      // optionalAttrs (base.flavors' != null) { flavors = base.flavors'; };
      specFile = writeJson "nitropod-retroarch-core-${base.name'}-${base.release'}-spec.json" spec;
      probeBinary = "${probe}/bin/nitropod-libretro-probe";
      nitropodBinary = "${nitropod}/bin/nitropod";
      contentArgument = optionalString (
        probeOptions.content != null
      ) " --content ${escapeShellArg probeOptions.content}";
      probedFile = pkgs.runCommand "nitropod-retroarch-core-${base.name'}-${base.release'}.json" { } ''
        set -euo pipefail
        export TMPDIR="$NIX_BUILD_TOP/tmp"
        mkdir -p "$TMPDIR/home" "$TMPDIR/config" "$TMPDIR/data" "$TMPDIR/cache" "$TMPDIR/state" "$TMPDIR/runtime"
        chmod 700 "$TMPDIR/runtime"
        HOME="$TMPDIR/home" XDG_CONFIG_HOME="$TMPDIR/config" XDG_DATA_HOME="$TMPDIR/data" XDG_CACHE_HOME="$TMPDIR/cache" XDG_STATE_HOME="$TMPDIR/state" XDG_RUNTIME_DIR="$TMPDIR/runtime" ${escapeShellArg probeBinary} --timeout ${toString probeOptions.timeout}${optionalString probeOptions.allowInit " --allow-init"}${contentArgument} --output "$TMPDIR/probe.json" ${escapeShellArg base.library'}
        HOME="$TMPDIR/home" XDG_CONFIG_HOME="$TMPDIR/config" XDG_DATA_HOME="$TMPDIR/data" XDG_CACHE_HOME="$TMPDIR/cache" XDG_STATE_HOME="$TMPDIR/state" XDG_RUNTIME_DIR="$TMPDIR/runtime" ${escapeShellArg nitropodBinary} retroarch merge-core --output "$out" ${escapeShellArg "${specFile}"} "$TMPDIR/probe.json"
      '';
      optionRef =
        key:
        let
          optionKey = requireNonEmptyString "mkRetroarchCore.optionRef key" key;
        in
        if hasInfix "." optionKey then
          fail "mkRetroarchCore: core \"${base.name'}\" option key \"${optionKey}\" must not contain dots"
        else
          mkCoreOptionRef base.ref optionKey;
      validated = {
        inherit
          addOptions
          patchOptions
          probeOptions
          spec
          ;
        inherit (base)
          name'
          release'
          metadata'
          library'
          engine'
          flavors'
          supportedExtensions'
          aliases'
          ;
      };
    in
    builtins.deepSeq validated {
      ref = base.ref;
      aliasRef = base.aliasRef;
      file = probedFile;
      path = base.path;
      inherit optionRef;
      aliases = base.aliasesTable;
      aliasEntries = mkAliasEntries "retroarch" "cores" base.name' base.release' base.aliases';
    };
in
{
  templateSchema = "nitropod.retroarch.template";

  mkRetroarchDistribution =
    {
      name ? "retroarch",
      release,
      metadata,
      exec,
      baseConfig,
      optionDefs ? [ ],
      aliases ? [ "latest" ],
      configPlacement ? null,
    }:
    mkDistribution {
      inherit
        name
        release
        metadata
        exec
        baseConfig
        optionDefs
        aliases
        configPlacement
        ;
      context = "mkRetroarchDistribution";
    };

  mkRetroarchCore =
    {
      name,
      release,
      metadata,
      library,
      engine ? null,
      flavors ? null,
      supportedExtensions ? [ ],
      optionDefs ? null,
      probe ? false,
      add ? [ ],
      patch ? { },
      aliases ? [ "latest" ],
    }:
    let
      context = "mkRetroarchCore";
      probeOptions = normalizeProbe "${context}.probe" probe;
      addList = requireList "${context}.add" add;
      patchObject = requireAttrs "${context}.patch" patch;
      checks =
        if probeOptions.enable then
          if optionDefs != null then
            fail "${context}: optionDefs cannot be combined with probe"
          else if pkgs.stdenv.buildPlatform != pkgs.stdenv.hostPlatform then
            fail "${context}: probe cannot be used when cross-compiling"
          else
            true
        else if patchObject != { } then
          fail "${context}: patch requires probe to be enabled"
        else if optionDefs != null && addList != [ ] then
          fail "${context}: optionDefs cannot be combined with non-empty add"
        else
          true;
      base = normalizeCoreBase {
        inherit
          context
          name
          release
          metadata
          library
          engine
          flavors
          supportedExtensions
          aliases
          ;
      };
      result =
        if probeOptions.enable then
          let
            addOptions = normalizeOptionDefs "${context}.add" addList;
            patchOptions = normalizeOptionPatch "${context}.patch" patchObject;
          in
          mkCoreProbed {
            inherit
              base
              addOptions
              patchOptions
              probeOptions
              ;
          }
        else
          let
            normalizedOptions = normalizeOptionDefs "${context}.optionDefs" (
              if optionDefs != null then optionDefs else addList
            );
          in
          mkCoreManual {
            inherit base;
            options = normalizedOptions;
          };
    in
    builtins.deepSeq checks (builtins.deepSeq probeOptions result);

  mkRetroarchTemplate =
    {
      id,
      system,
      distribution,
      config ? {
        exposed = [ ];
        fixed = { };
      },
      cores,
      systemFiles ? [ ],
      rules ? [ ],
      launch ? null,
      display ? null,
    }:
    let
      object =
        ensureKeys "mkRetroarchTemplate"
          [
            "id"
            "system"
            "distribution"
            "config"
            "cores"
            "systemFiles"
            "rules"
            "launch"
            "display"
          ]
          (
            requireAttrs "mkRetroarchTemplate" {
              inherit
                id
                system
                distribution
                config
                cores
                systemFiles
                rules
                launch
                display
                ;
            }
          );
      id' = requireRefComponent "mkRetroarchTemplate.id" id;
      system' = requireName "mkRetroarchTemplate.system" system;
      distribution' = normalizeChoiceSet {
        kind = "distribution";
        context = "mkRetroarchTemplate.distribution";
        value = distribution;
      };
      config' = normalizeExposure {
        context = "mkRetroarchTemplate.config";
        value = config;
        exposed =
          key:
          let
            exposedKey = requireNonEmptyString "mkRetroarchTemplate.config.exposed entry" key;
          in
          if hasInfix "." exposedKey then
            fail "mkRetroarchTemplate.config.exposed key \"${exposedKey}\" must not contain dots"
          else
            exposedKey;
      };
      cores' = normalizeCoreChoices "mkRetroarchTemplate.cores" cores;
      systemFiles' = normalizeSystemFiles "mkRetroarchTemplate.systemFiles" systemFiles;
      rules' = normalizeRules "mkRetroarchTemplate.rules" rules;
      launch' = if launch == null then null else normalizeLaunch "mkRetroarchTemplate.launch" launch;
      document = {
        schema = "nitropod.retroarch.template";
        version = 1;
        id = id';
        system = system';
        distribution = distribution';
        config = config';
        cores = cores';
        systemFiles = systemFiles';
        rules = rules';
      }
      // optionalAttrs (launch' != null) {
        launch = launch';
      }
      // displayAttrs "mkRetroarchTemplate" display;
      file = writeJson "nitropod-retroarch-template-${id'}.json" document;
      path = "templates/${system'}/${id'}.json";
    in
    builtins.deepSeq object (
      builtins.deepSeq document {
        id = id';
        system = system';
        inherit document file path;
      }
    );
}

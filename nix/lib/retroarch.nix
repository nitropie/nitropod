{ helpers }:
let
  inherit (helpers)
    lib
    fail
    requireAttrs
    requireList
    requireBool
    requireString
    requireNonEmptyString
    requirePathString
    requireName
    requireRefComponent
    ensureKeys
    requireRef
    mkCatalogRef
    mkCoreOptionRef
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
    filter
    hasInfix
    length
    optionalAttrs
    unique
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

  normalizeOptionApply =
    context: enum: value:
    let
      object = requireAttrs context value;
      names = builtins.attrNames object;
    in
    builtins.listToAttrs (
      map (
        name:
        if !(elem name enum) then
          fail "${context} value \"${name}\" is not one of the option values"
        else
          {
            inherit name;
            value = map (normalizeOptionAction "${context}.${name}") (
              requireList "${context}.${name}" object.${name}
            );
          }
      ) names
    );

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
          key = requireName "${optionContext}.key" (option.key or (fail "${optionContext} is missing key"));
          optionType = normalizeEnumType "${optionContext}.type" (
            option.type or (fail "${optionContext} is missing type")
          );
          default = requireString "${optionContext}.default" (
            option.default or (fail "${optionContext} is missing default")
          );
          metadata = normalizeOptionMetadata "${optionContext}.metadata" (
            option.metadata or (fail "${optionContext} is missing metadata")
          );
          apply =
            if option ? apply then
              normalizeOptionApply "${optionContext}.apply" optionType.enum option.apply
            else
              null;
        in
        if hasInfix "." key then
          fail "${optionContext}.key \"${key}\" must not contain dots"
        else if !(elem default optionType.enum) then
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
          entry = ensureKeys entryContext [ "core" "exposed" "fixed" ] (requireAttrs entryContext value);
          core = requireRef "core" "${entryContext}.core" (
            entry.core or (fail "${entryContext} is missing core")
          );
          exposed =
            if entry ? exposed then
              map (
                optionValue:
                let
                  optionRef = requireRef "core-option" "${entryContext}.exposed entry" optionValue;
                  optionCore =
                    if
                      builtins.isAttrs (optionRef.core or null) && builtins.isString (optionRef.core.value or null)
                    then
                      optionRef.core.value
                    else
                      fail "${entryContext}.exposed entry must carry a core ref";
                in
                if optionCore != core.value then
                  fail "${entryContext}.exposed entry belongs to core \"${optionCore}\", not \"${core.value}\""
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
        in
        if !(elem core.value choiceValues) then
          fail "${entryContext}.core must be listed in ${context}.choices"
        else
          {
            name = requireName "${entryContext}.core name" core.name;
            value = exposure;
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
      file = writeJson "nitropod-retroarch-distribution-${name'}-${release'}.json" document;
      path = "catalog/retroarch/distributions/${name'}-${release'}.json";
    in
    builtins.deepSeq aliases' (
      builtins.deepSeq document {
        inherit
          ref
          document
          file
          path
          ;
        aliases = aliasesTable;
        aliasEntries = mkAliasEntries "retroarch" "distributions" name' release' aliases';
      }
    );

  mkCore =
    {
      name,
      release,
      metadata,
      library,
      supportedExtensions,
      optionDefs,
      aliases,
      context,
    }:
    let
      name' = requireRefComponent "${context}.name" name;
      release' = requireRefComponent "${context}.release" release;
      metadata' = normalizeCoreMetadata "${context}.metadata" metadata;
      library' = requirePathString "${context}.library" library;
      supportedExtensions' = map (
        extension: requireNonEmptyString "${context}.supportedExtensions entry" extension
      ) (requireList "${context}.supportedExtensions" supportedExtensions);
      options = normalizeOptionDefs "${context}.optionDefs" optionDefs;
      aliases' = normalizeAliases "${context}.aliases" aliases;
      document = {
        schema = "nitropod.retroarch.core";
        version = 1;
        name = name';
        release = release';
        metadata = metadata';
        library = library';
        supportedExtensions = supportedExtensions';
        options = options;
      };
      aliasesTable = builtins.listToAttrs (
        map (alias: {
          name = alias;
          value = release';
        }) aliases'
      );
      ref = mkCatalogRef "core" name' release';
      optionKeys = map (option: option.key) options;
      optionRef =
        key:
        if !(elem key optionKeys) then
          fail "mkRetroarchCore: core \"${name'}\" has no option \"${key}\""
        else
          mkCoreOptionRef ref key;
      file = writeJson "nitropod-retroarch-core-${name'}-${release'}.json" document;
      path = "catalog/retroarch/cores/${name'}-${release'}.json";
    in
    builtins.deepSeq aliases' (
      builtins.deepSeq document {
        inherit
          ref
          document
          file
          path
          optionRef
          ;
        aliases = aliasesTable;
        aliasEntries = mkAliasEntries "retroarch" "cores" name' release' aliases';
      }
    );
in
{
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
      supportedExtensions ? [ ],
      optionDefs ? [ ],
      aliases ? [ "latest" ],
    }:
    mkCore {
      inherit
        name
        release
        metadata
        library
        supportedExtensions
        optionDefs
        aliases
        ;
      context = "mkRetroarchCore";
    };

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
      };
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

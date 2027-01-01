{
  pkgs,
  lib,
}:
let
  inherit (lib)
    concatStringsSep
    elem
    filter
    hasInfix
    length
    optionalAttrs
    unique
    ;
  inherit (builtins)
    attrNames
    isAttrs
    isBool
    isInt
    isList
    isPath
    isString
    ;

  fail = message: throw "nitropodLib: ${message}";

  requireAttrs =
    context: value:
    if isAttrs value then
      value
    else
      fail "${context} must be an attribute set, got ${builtins.typeOf value}";

  requireList =
    context: value:
    if isList value then value else fail "${context} must be a list, got ${builtins.typeOf value}";

  requireBool =
    context: value:
    if isBool value then value else fail "${context} must be a boolean, got ${builtins.typeOf value}";

  requireString =
    context: value:
    if isString value then value else fail "${context} must be a string, got ${builtins.typeOf value}";

  requireNonEmptyString =
    context: value:
    if isString value && value != "" then value else fail "${context} must be a non-empty string";

  requirePathString =
    context: value:
    if isPath value then
      "${value}"
    else if isString value && value != "" then
      value
    else
      fail "${context} must be a path or non-empty string";

  requireInt =
    context: value:
    if isInt value then value else fail "${context} must be an integer, got ${builtins.typeOf value}";

  requirePositiveInt =
    context: value:
    let
      number = requireInt context value;
    in
    if number > 0 then number else fail "${context} must be a positive integer";

  requireName =
    context: value:
    let
      text = requireNonEmptyString context value;
    in
    if hasInfix "/" text || hasInfix "\\" text || hasInfix ".." text then
      fail "${context} must be a single path segment"
    else
      text;

  requireRefComponent =
    context: value:
    let
      text = requireName context value;
    in
    if hasInfix "@" text then fail "${context} must not contain @" else text;

  ensureKeys =
    context: allowed: value:
    let
      unknown = filter (key: !(elem key allowed)) (attrNames value);
    in
    if unknown != [ ] then
      fail "${context} has unknown field(s): ${concatStringsSep ", " unknown}"
    else
      value;

  requireRef =
    expectedKind: context: value:
    if
      isAttrs value
      && (value.kind or null) == expectedKind
      && isString (value.value or null)
      && value.value != ""
    then
      value
    else
      fail "${context} must be a typed ${expectedKind} ref";

  refValue =
    expectedKind: context: value:
    (requireRef expectedKind context value).value;

  mkCatalogRef =
    kind: name: release:
    if hasInfix "@" name || hasInfix "@" release then
      fail "catalog ref name and release must not contain @"
    else
      {
        inherit kind name release;
        value = "${name}@${release}";
      };

  requireAliasRef =
    context: kind: name: aliases: alias:
    let
      alias' = requireNonEmptyString "${context}.aliasRef" alias;
    in
    if elem alias' aliases then
      mkCatalogRef kind name alias'
    else
      fail "${context}.aliasRef \"${alias'}\" is not a declared alias (declared aliases: ${concatStringsSep ", " aliases})";

  mkSystemFileRef = id: {
    kind = "system-file";
    inherit id;
    value = id;
  };

  mkCoreOptionRef = coreRef: key: {
    kind = "core-option";
    core = coreRef;
    inherit key;
    value = "${coreRef.value}#${key}";
  };

  allowedAliases = [
    "latest"
    "previous"
    "stable"
    "dev"
  ];

  normalizeAliases =
    context: aliases:
    let
      items = requireList context aliases;
      checked = map (
        alias:
        let
          text = requireNonEmptyString "${context} entry" alias;
        in
        if elem text allowedAliases then text else fail "${context} has unknown alias \"${text}\""
      ) items;
    in
    if length checked != length (unique checked) then
      fail "${context} has duplicate aliases"
    else
      checked;

  mkAliasEntries =
    group: section: name: release: aliases:
    map (alias: {
      inherit
        group
        section
        name
        release
        alias
        ;
    }) aliases;

  normalizeEnumType =
    context: value:
    let
      object = ensureKeys context [ "enum" ] (requireAttrs context value);
      rawValues = requireList "${context}.enum" (object.enum or (fail "${context} is missing enum"));
      values = map (item: requireNonEmptyString "${context}.enum entry" item) rawValues;
    in
    if values == [ ] then
      fail "${context}.enum must not be empty"
    else if length values != length (unique values) then
      fail "${context}.enum has duplicate values"
    else
      { enum = values; };

  normalizeWrapActions =
    context: _enum: value:
    let
      actions = requireList context value;
    in
    map (
      actionValue:
      let
        action = ensureKeys context [ "action" "tool" "optional" ] (
          requireAttrs "${context} entry" actionValue
        );
        kind = requireNonEmptyString "${context}.action" (
          action.action or (fail "${context} is missing action")
        );
        optional = if action ? optional then requireBool "${context}.optional" action.optional else false;
      in
      if kind != "wrapWith" then
        fail "${context} action \"${kind}\" is not supported"
      else
        {
          action = "wrapWith";
          tool = refValue "tool" "${context}.tool" (action.tool or (fail "${context} is missing tool"));
        }
        // optionalAttrs optional { optional = true; }
    ) actions;

  normalizeOptionMetadataOptional =
    context: value:
    let
      object = ensureKeys context [ "label" "description" "category" ] (requireAttrs context value);
    in
    optionalAttrs (object ? label) {
      label = requireNonEmptyString "${context}.label" object.label;
    }
    // optionalAttrs (object ? description) {
      description = requireNonEmptyString "${context}.description" object.description;
    }
    // optionalAttrs (object ? category) {
      category = requireNonEmptyString "${context}.category" object.category;
    };

  normalizeOptionMetadata =
    context: value:
    let
      checked = normalizeOptionMetadataOptional context value;
    in
    if checked ? label then checked else fail "${context} is missing label";

  normalizeValueLabels =
    context: enum: value:
    let
      object = requireAttrs context value;
    in
    builtins.mapAttrs (
      rawValue: rawLabel:
      let
        key = requireNonEmptyString "${context} key" rawValue;
        label = requireNonEmptyString "${context} label for \"${key}\"" rawLabel;
      in
      if enum != null && !(elem key enum) then
        fail "${context} key \"${key}\" is not one of its values"
      else
        label
    ) object;

  normalizeChoiceSet =
    {
      kind,
      context,
      value,
    }:
    let
      set = ensureKeys context [ "choices" "default" ] (requireAttrs context value);
      rawChoices = requireList "${context}.choices" (
        set.choices or (fail "${context} is missing choices")
      );
      choices = map (item: requireRef kind "${context} choice" item) rawChoices;
      default = requireRef kind "${context}.default" (
        set.default or (fail "${context} is missing default")
      );
      values = map (item: item.value) choices;
    in
    if choices == [ ] then
      fail "${context}.choices must not be empty"
    else if length values != length (unique values) then
      fail "${context}.choices contains duplicate refs"
    else if !(elem default.value values) then
      fail "${context}.default must be listed in choices"
    else
      {
        choices = values;
        default = default.value;
      };

  normalizeCondition =
    context: value:
    let
      object = ensureKeys context [ "path" "equals" ] (requireAttrs context value);
      path = requireNonEmptyString "${context}.path" (object.path or (fail "${context} is missing path"));
      equals = requireString "${context}.equals" (object.equals or (fail "${context} is missing equals"));
    in
    {
      inherit path equals;
    };

  normalizeRule =
    context: value:
    let
      object = ensureKeys context [ "id" "if" "when" "requires" "implies" ] (requireAttrs context value);
      id = requireNonEmptyString "${context}.id" (object.id or (fail "${context} is missing id"));
      trigger = normalizeCondition "${context}.if" (
        if builtins.hasAttr "if" object then
          builtins.getAttr "if" object
        else
          fail "${context} is missing if"
      );
      when =
        if object ? when then
          map (normalizeCondition "${context}.when") (requireList "${context}.when" object.when)
        else
          null;
      hasRequires = object ? requires;
      hasImplies = object ? implies;
      consequence =
        if hasRequires == hasImplies then
          fail "${context} must have exactly one of requires or implies"
        else if hasImplies then
          { implies = normalizeCondition "${context}.implies" object.implies; }
        else
          let
            requires = requireAttrs "${context}.requires" object.requires;
            hasPath = requires ? path;
            hasTool = requires ? tool;
          in
          if hasPath == hasTool then
            fail "${context}.requires must name exactly one of path or tool"
          else if hasTool then
            {
              requires = {
                tool = refValue "tool" "${context}.requires.tool" requires.tool;
              };
            }
          else
            {
              requires = {
                path = requireNonEmptyString "${context}.requires.path" requires.path;
              };
            };
    in
    {
      inherit id;
      "if" = trigger;
    }
    // optionalAttrs (when != null) { inherit when; }
    // consequence;

  normalizeRules =
    context: rules:
    let
      items = requireList context rules;
      normalized = lib.imap0 (index: item: normalizeRule "${context}[${toString index}]" item) items;
      ids = map (rule: rule.id) normalized;
    in
    if length ids != length (unique ids) then fail "${context} has duplicate rule ids" else normalized;

  normalizeDisplayPreset =
    context: value:
    let
      object = ensureKeys context [ "value" "label" ] (requireAttrs context value);
    in
    {
      value = requireNonEmptyString "${context}.value" (
        object.value or (fail "${context} is missing value")
      );
      label = requireNonEmptyString "${context}.label" (
        object.label or (fail "${context} is missing label")
      );
    };

  normalizeDisplay =
    context: value:
    let
      object = ensureKeys context [ "accept" "default" "presets" ] (requireAttrs context value);
      accept = object.accept or (fail "${context} is missing accept");
      accept' =
        if accept == "any" then
          "any"
        else
          let
            sizes = map (size: requireNonEmptyString "${context}.accept entry" size) (
              requireList "${context}.accept" accept
            );
          in
          if sizes == [ ] then fail "${context}.accept must not be an empty list" else sizes;
      presets = object.presets or null;
    in
    {
      accept = accept';
      default = requireNonEmptyString "${context}.default" (
        object.default or (fail "${context} is missing default")
      );
    }
    // optionalAttrs (presets != null) {
      presets = lib.imap0 (
        index: preset: normalizeDisplayPreset "${context}.presets[${toString index}]" preset
      ) (requireList "${context}.presets" presets);
    };

  displayAttrs =
    context: display:
    optionalAttrs (display != null) { display = normalizeDisplay "${context}.display" display; };

  writeJson = name: document: pkgs.writeText name (builtins.toJSON document);
in
{
  inherit
    pkgs
    lib
    fail
    requireAttrs
    requireList
    requireBool
    requireString
    requireNonEmptyString
    requirePathString
    requireInt
    requirePositiveInt
    requireName
    requireRefComponent
    ensureKeys
    requireRef
    refValue
    mkCatalogRef
    requireAliasRef
    mkSystemFileRef
    mkCoreOptionRef
    normalizeAliases
    mkAliasEntries
    normalizeEnumType
    normalizeOptionMetadataOptional
    normalizeOptionMetadata
    normalizeWrapActions
    normalizeValueLabels
    normalizeChoiceSet
    normalizeCondition
    normalizeRule
    normalizeRules
    displayAttrs
    writeJson
    ;
}

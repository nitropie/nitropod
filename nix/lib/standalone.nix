{ helpers }:
let
  inherit (helpers)
    lib
    fail
    requireAttrs
    requireString
    requireNonEmptyString
    ensureKeys
    normalizeEnumType
    normalizeOptionMetadata
    normalizeWrapActions
    normalizeValueLabels
    ;
  inherit (lib)
    elem
    hasInfix
    hasPrefix
    optionalAttrs
    splitString
    ;

  normalizeRelativeSubdir =
    context: value:
    let
      text = requireNonEmptyString context value;
    in
    if hasInfix "/" text || hasInfix "\\" text || text == "." || text == ".." then
      fail "${context} must be a single relative path segment"
    else
      text;

  normalizeSaveDir =
    context: value:
    let
      text = requireNonEmptyString context value;
      remainder =
        if text == "~" then
          ""
        else if hasPrefix "~/" text then
          lib.removePrefix "~/" text
        else if hasPrefix "/" text then
          lib.removePrefix "/" text
        else
          fail "${context} must be an absolute path or start with ~/";
      segments = if remainder == "" then [ ] else splitString "/" remainder;
    in
    if hasInfix "\\" text || elem "." segments || elem ".." segments then
      fail "${context} must not contain backslashes, NUL, . or .. segments"
    else
      text;

  normalizeStandaloneOptionMetadata =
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

  normalizeApply =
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

  normalizeStandaloneOption =
    {
      allowApply ? false,
    }:
    context: value:
    let
      object = ensureKeys context (
        if allowApply then
          [
            "type"
            "default"
            "metadata"
            "apply"
          ]
        else
          [
            "type"
            "default"
            "metadata"
          ]
      ) (requireAttrs context value);
      optionType = normalizeEnumType "${context}.type" (
        object.type or (fail "${context} is missing type")
      );
      default = requireString "${context}.default" (
        object.default or (fail "${context} is missing default")
      );
      metadata = normalizeStandaloneOptionMetadata "${context}.metadata" optionType.enum (
        object.metadata or (fail "${context} is missing metadata")
      );
      apply =
        if allowApply && object ? apply then
          normalizeApply "${context}.apply" optionType.enum object.apply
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

  normalizeStandaloneOptionsWith =
    {
      allowApply ? false,
    }:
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
        normalizeStandaloneOption { inherit allowApply; } "${context}.${optionName}" optionValue
    ) object;

  normalizeStandaloneOptions = normalizeStandaloneOptionsWith { allowApply = false; };
in
{
  inherit
    normalizeRelativeSubdir
    normalizeSaveDir
    normalizeStandaloneOptions
    normalizeStandaloneOptionsWith
    ;
}

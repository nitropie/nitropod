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

  normalizeStandaloneOption =
    context: value:
    let
      object = ensureKeys context [ "type" "default" "metadata" ] (requireAttrs context value);
      optionType = normalizeEnumType "${context}.type" (
        object.type or (fail "${context} is missing type")
      );
      default = requireString "${context}.default" (
        object.default or (fail "${context} is missing default")
      );
      metadata = normalizeStandaloneOptionMetadata "${context}.metadata" optionType.enum (
        object.metadata or (fail "${context} is missing metadata")
      );
    in
    if !(elem default optionType.enum) then
      fail "${context}.default \"${default}\" is not one of its values"
    else
      {
        type = optionType;
        inherit default metadata;
      };

  normalizeStandaloneOptions =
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
        normalizeStandaloneOption "${context}.${optionName}" optionValue
    ) object;
in
{
  inherit
    normalizeRelativeSubdir
    normalizeSaveDir
    normalizeStandaloneOptions
    ;
}

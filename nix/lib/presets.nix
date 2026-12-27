{ helpers }:
let
  inherit (helpers)
    lib
    fail
    requireAttrs
    requireList
    requireString
    requireNonEmptyString
    requireName
    ensureKeys
    writeJson
    ;
  inherit (lib)
    elem
    length
    optionalAttrs
    unique
    ;
  inherit (builtins)
    attrNames
    isAttrs
    isString
    ;

  uuid = import ./uuid.nix;

  safeName = lib.replaceStrings [ "/" " " ":" "@" ] [ "-" "-" "-" "-" ];

  requireTemplate =
    context: value:
    if
      isAttrs value
      && isAttrs (value.document or null)
      && isString (value.id or null)
      && value.id != ""
      && isString (value.system or null)
      && value.system != ""
      && elem (value.document.schema or null) [
        "nitropod.retroarch.template"
        "nitropod.generic.template"
        "nitropod.yquake2.template"
        "nitropod.ioquake3.template"
      ]
      && (value.document.id or null) == value.id
      && (value.document.system or null) == value.system
    then
      value
    else
      fail "${context} must be a template constructor result";

  requirePreset =
    context: value:
    if
      isAttrs value
      && isAttrs (value.document or null)
      && isString (value.uuid or null)
      && value.uuid != ""
      && isString (value.system or null)
      && value.system != ""
      && (value.document.schema or null) == "nitropod.preset"
      && (value.document.uuid or null) == value.uuid
      && isString (value.document.template or null)
      && value.document.template != ""
    then
      value
    else
      fail "${context} must be a mkPreset result";

  normalizeSelection =
    context: value:
    let
      object = requireAttrs context value;
    in
    builtins.mapAttrs (
      path: selectionValue:
      let
        path' = requireNonEmptyString "${context} path" path;
      in
      if selectionValue == null then
        null
      else if isString selectionValue then
        selectionValue
      else
        fail "${context}.${path'} must be a string or null"
    ) object;

  normalizeAliases =
    context: value:
    let
      aliases = map (alias: requireNonEmptyString "${context} entry" alias) (requireList context value);
    in
    if length aliases != length (unique aliases) then
      fail "${context} has duplicate entries"
    else
      aliases;

  normalizePresentationRow =
    context: value:
    let
      object = ensureKeys context [
        "path"
        "label"
        "widget"
        "on"
        "off"
        "group"
        "values"
      ] (requireAttrs context value);
      path = requireNonEmptyString "${context}.path" (object.path or (fail "${context} is missing path"));
      label = requireNonEmptyString "${context}.label" (
        object.label or (fail "${context} is missing label")
      );
      values =
        if object ? values then
          let
            rawValues = requireAttrs "${context}.values" object.values;
          in
          builtins.mapAttrs (
            key: item:
            let
              key' = requireNonEmptyString "${context}.values key" key;
            in
            requireNonEmptyString "${context}.values.${key'}" item
          ) rawValues
        else
          null;
    in
    {
      inherit path label;
    }
    // optionalAttrs (object ? widget) {
      widget = requireNonEmptyString "${context}.widget" object.widget;
    }
    // optionalAttrs (object ? on) {
      on = requireString "${context}.on" object.on;
    }
    // optionalAttrs (object ? off) {
      off = requireString "${context}.off" object.off;
    }
    // optionalAttrs (object ? group) {
      group = requireNonEmptyString "${context}.group" object.group;
    }
    // optionalAttrs (values != null) { values = values; };

  normalizePresentationRows =
    context: value:
    let
      rows = requireList context value;
    in
    lib.imap0 (index: row: normalizePresentationRow "${context}[${toString index}]" row) rows;

  normalizePresentationErrors =
    context: value:
    let
      object = requireAttrs context value;
    in
    builtins.mapAttrs (
      key: item:
      let
        key' = requireNonEmptyString "${context} key" key;
      in
      requireNonEmptyString "${context}.${key'}" item
    ) object;
in
{
  mkPreset =
    template: args:
    let
      template' = requireTemplate "mkPreset.template" template;
      object = ensureKeys "mkPreset" [ "name" "aliases" "selection" ] (requireAttrs "mkPreset" args);
      name = requireNonEmptyString "mkPreset.name" (object.name or (fail "mkPreset is missing name"));
      aliases = normalizeAliases "mkPreset.aliases" (object.aliases or [ ]);
      selection = normalizeSelection "mkPreset.selection" (
        object.selection or (fail "mkPreset is missing selection")
      );
      uuid' = uuid.presetUuid template'.system name;
      document = {
        schema = "nitropod.preset";
        version = 1;
        uuid = uuid';
        name = name;
        origin = "device";
        template = template'.id;
        selection = selection;
      }
      // optionalAttrs (aliases != [ ]) { aliases = aliases; };
      file = writeJson "nitropod-preset-${safeName template'.system}-${safeName name}.json" document;
      path = "presets/${template'.system}/${uuid'}.json";
    in
    builtins.deepSeq document {
      inherit
        document
        file
        path
        ;
      uuid = uuid';
      inherit (template') id;
      name = name;
      system = template'.system;
      template = template'.id;
      ref = {
        kind = "preset";
        uuid = uuid';
        value = uuid';
      };
    };

  mkPresentation =
    template: args:
    let
      template' = requireTemplate "mkPresentation.template" template;
      object = ensureKeys "mkPresentation" [ "rows" "errors" ] (requireAttrs "mkPresentation" args);
      rows = normalizePresentationRows "mkPresentation.rows" (object.rows or [ ]);
      errors = normalizePresentationErrors "mkPresentation.errors" (object.errors or { });
      document = {
        schema = "nitropod.presentation";
        version = 1;
        template = template'.id;
        inherit rows errors;
      };
      file = writeJson "nitropod-presentation-${safeName template'.system}-${safeName template'.id}.json" document;
      path = "presentation/${template'.system}/${template'.id}.json";
    in
    builtins.deepSeq document {
      inherit
        document
        file
        path
        ;
      id = template'.id;
      system = template'.system;
      template = template'.id;
    };

  mkSystemIndex =
    {
      system,
      templates,
      presets,
      systemDefault,
    }:
    let
      system' = requireName "mkSystemIndex.system" system;
      templateObjects = map (item: requireTemplate "mkSystemIndex.templates entry" item) (
        requireList "mkSystemIndex.templates" templates
      );
      templateIds = map (
        item:
        if item.system != system' then
          fail "mkSystemIndex.templates entry \"${item.id}\" belongs to system \"${item.system}\", not \"${system'}\""
        else
          item.id
      ) templateObjects;
      presetObjects = map (item: requirePreset "mkSystemIndex.presets entry" item) (
        requireList "mkSystemIndex.presets" presets
      );
      presetUuids = map (
        item:
        if item.system != system' then
          fail "mkSystemIndex.presets entry \"${item.uuid}\" belongs to system \"${item.system}\", not \"${system'}\""
        else
          item.uuid
      ) presetObjects;
      defaultPreset = requirePreset "mkSystemIndex.systemDefault" systemDefault;
      document = {
        schema = "nitropod.system";
        version = 1;
        system = system';
        templates = templateIds;
        presets = presetUuids;
        systemDefault = defaultPreset.uuid;
      };
      file = writeJson "nitropod-system-${safeName system'}.json" document;
      path = "systems/${system'}.json";
    in
    if templateIds == [ ] then
      fail "mkSystemIndex.templates must not be empty"
    else if length templateIds != length (unique templateIds) then
      fail "mkSystemIndex.templates has duplicate entries"
    else if presetUuids == [ ] then
      fail "mkSystemIndex.presets must not be empty"
    else if length presetUuids != length (unique presetUuids) then
      fail "mkSystemIndex.presets has duplicate entries"
    else if defaultPreset.system != system' then
      fail "mkSystemIndex.systemDefault belongs to system \"${defaultPreset.system}\", not \"${system'}\""
    else if !(elem defaultPreset.uuid presetUuids) then
      fail "mkSystemIndex.systemDefault \"${defaultPreset.uuid}\" is not listed in presets"
    else
      builtins.deepSeq document {
        inherit
          document
          file
          path
          ;
        system = system';
        templates = templateIds;
        presets = presetUuids;
        systemDefault = defaultPreset.uuid;
      };
}

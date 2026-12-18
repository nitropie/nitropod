let
  inherit (builtins)
    hashString
    substring
    ;
  concatStringsSep = builtins.concatStringsSep;

  presetNamespace = "nitropie-preset1";
  presetNamespaceUuid = "6e697472-6f70-6965-2d70-726573657431";

  variantNibble =
    character:
    {
      "0" = "8";
      "1" = "9";
      "2" = "a";
      "3" = "b";
      "4" = "8";
      "5" = "9";
      "6" = "a";
      "7" = "b";
      "8" = "8";
      "9" = "9";
      "a" = "a";
      "b" = "b";
      "c" = "8";
      "d" = "9";
      "e" = "a";
      "f" = "b";
    }
    .${character};

  uuidV5 =
    namespace: name:
    let
      sha = hashString "sha1" "${namespace}${name}";
      variant = variantNibble (substring 16 1 sha);
      hex32 = "${substring 0 12 sha}5${substring 13 3 sha}${variant}${substring 17 15 sha}";
    in
    concatStringsSep "-" [
      (substring 0 8 hex32)
      (substring 8 4 hex32)
      (substring 12 4 hex32)
      (substring 16 4 hex32)
      (substring 20 12 hex32)
    ];

  presetUuid = system: name: uuidV5 presetNamespace "${system}/${name}";
in
{
  inherit
    presetNamespace
    presetNamespaceUuid
    uuidV5
    presetUuid
    ;
}

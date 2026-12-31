{
  pkgs,
  nitropod,
  probe,
  mkLib,
}:
let
  nitropodLib = mkLib { inherit pkgs nitropod probe; };
  expected = builtins.fromJSON (builtins.readFile ../../tests/fixtures/nitropod-lib-api.json);
  actual = builtins.mapAttrs (
    _: value:
    if builtins.isFunction value then
      { function = builtins.functionArgs value; }
    else
      { value = builtins.typeOf value; }
  ) nitropodLib;
in
if actual != expected then
  throw "nitropod-lib-api-check: nitropodLib public API changed: missing=${
    builtins.toJSON (builtins.filter (name: !(actual ? ${name})) (builtins.attrNames expected))
  } unexpected=${
    builtins.toJSON (builtins.filter (name: !(expected ? ${name})) (builtins.attrNames actual))
  } changed=${
    builtins.toJSON (
      builtins.filter (
        name: actual ? ${name} && expected ? ${name} && actual.${name} != expected.${name}
      ) (builtins.attrNames expected)
    )
  }"
else
  pkgs.runCommand "nitropod-lib-api-check" { } ''
    echo "nitropodLib public API matches the recorded attribute set" > "$out"
  ''

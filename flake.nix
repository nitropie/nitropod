{
  description = "Nitropie launch option configurator";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      checkPlugins = [
        "retroarch"
        "generic"
        "yquake2"
        "ioquake3"
        "re3"
      ];
      mkLib =
        {
          pkgs,
          nitropod ? self.packages.${pkgs.stdenv.hostPlatform.system}.nitropod,
          probe ? self.packages.${pkgs.stdenv.hostPlatform.system}.nitropod-libretro-probe,
        }:
        import ./nix/lib {
          inherit pkgs nitropod probe;
        };
    in
    {
      packages = nixpkgs.lib.genAttrs systems (
        system:
        let
          pkgs = import nixpkgs { inherit system; };
          nitropod = pkgs.callPackage ./nix/package.nix { };
        in
        {
          inherit nitropod;
          nitropod-libretro-probe = pkgs.callPackage ./nix/tools/plugins/retroarch/probe.nix { };
          default = nitropod;
        }
      );

      checks = nixpkgs.lib.genAttrs systems (
        system:
        let
          pkgs = import nixpkgs { inherit system; };
          package = self.packages.${system}.nitropod;
          probe = self.packages.${system}.nitropod-libretro-probe;
          fixtures = import ./nix/checks/plugins/retroarch/probe-fixtures.nix { inherit pkgs; };
          pluginChecks = name: map (plugin: ./nix/checks/plugins + "/${plugin}/${name}.nix") checkPlugins;
        in
        {
          package = package;
          probe = import ./nix/checks/plugins/retroarch/probe.nix {
            inherit pkgs probe fixtures;
            nitropod = package;
          };
          overlay = import ./nix/checks/overlay.nix {
            inherit pkgs;
            lib = nixpkgs.lib;
            overlay = self.overlays.default;
            plugins = [ ./nix/checks/plugins/retroarch/overlay.nix ];
          };
          lib = import ./nix/checks/lib.nix {
            inherit pkgs probe fixtures;
            plugins = pluginChecks "lib";
            nitropod = package;
            mkLib = self.lib.mkLib;
          };
          lib-api = import ./nix/checks/lib-api.nix {
            inherit pkgs probe;
            nitropod = package;
            mkLib = self.lib.mkLib;
          };
          alias-ref = import ./nix/checks/alias-ref.nix {
            inherit pkgs probe;
            plugins = pluginChecks "alias-ref";
            nitropod = package;
            mkLib = self.lib.mkLib;
          };
        }
      );

      overlays.default = final: prev: {
        nitropod = final.callPackage ./nix/package.nix { };
        nitropod-libretro-probe = final.callPackage ./nix/tools/plugins/retroarch/probe.nix { };
        nitropodLib = mkLib {
          pkgs = final;
          nitropod = final.nitropod;
          probe = final.nitropod-libretro-probe;
        };
      };

      lib = {
        inherit mkLib;
      };
    };
}

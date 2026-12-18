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
      mkLib =
        {
          pkgs,
          nitropod ? self.packages.${pkgs.stdenv.hostPlatform.system}.nitropod,
        }:
        import ./nix/lib {
          inherit pkgs nitropod;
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
          default = nitropod;
        }
      );

      checks = nixpkgs.lib.genAttrs systems (
        system:
        let
          pkgs = import nixpkgs { inherit system; };
          package = self.packages.${system}.nitropod;
        in
        {
          package = package;
          overlay = import ./nix/checks/overlay.nix {
            inherit pkgs;
            lib = nixpkgs.lib;
            overlay = self.overlays.default;
          };
          lib = import ./nix/checks/lib.nix {
            inherit pkgs;
            nitropod = package;
            mkLib = self.lib.mkLib;
          };
        }
      );

      overlays.default = final: prev: {
        nitropod = final.callPackage ./nix/package.nix { };
        nitropodLib = mkLib {
          pkgs = final;
          nitropod = final.nitropod;
        };
      };

      lib = {
        inherit mkLib;
      };
    };
}

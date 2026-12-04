{
  description = "SongNotes drummachine";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      # The prebuilt release (packaging/nix/release.json): `drummachine` with the desktop entry and icons,
      # `drummachine-standalone` with only the binary.
      packages = forAll (pkgs: rec {
        drummachine = pkgs.callPackage ./packaging/nix/package.nix { };
        drummachine-standalone = pkgs.callPackage ./packaging/nix/package.nix { desktop = false; };
        default = drummachine;
      });

      apps = forAll (pkgs: {
        default = {
          type = "app";
          program = "${self.packages.${pkgs.stdenv.hostPlatform.system}.drummachine}/bin/drummachine";
          meta.description = "SongNotes drummachine, the desktop app";
        };
      });
    };
}

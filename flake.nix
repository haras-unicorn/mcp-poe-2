{
  description = "Path of Exile 2 builds, planned with tools instead of memory.";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-26.11";

    haraspkgs.url = "github:haras-unicorn/haraspkgs/v2.0.0";
    haraspkgs.inputs.nixpkgs.follows = "nixpkgs";

    # NOTE: the game data and the calculation engine. The PoE 2 releases are
    # the v0.* tags. The v2.* tags are Path of Exile 1 leftovers from the fork.
    pob-poe2 = {
      url = "github:PathOfBuildingCommunity/PathOfBuilding-PoE2/v0.26.0";
      flake = false;
    };
  };

  outputs =
    { haraspkgs, ... }@inputs:
    haraspkgs.lib.makeFlake {
      inherit inputs;
      modules = [ ./src/nix ];
    };

  nixConfig = {
    extra-substituters = [
      "https://haras.cachix.org"
      "https://haras-releases.cachix.org"
    ];
    extra-trusted-public-keys = [
      "haras.cachix.org-1:/HIo1JYqOIH1Nwk1EGXhuPPvDW0WekxIbY5CiXUZbYw="
      "haras-releases.cachix.org-1:DK1D4cU3v6GUkdjynBsjk0cCMtLaueSUCD7wJBPxyMM="
    ];
  };
}

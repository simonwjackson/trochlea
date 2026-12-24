{
  description = "Trochlea: twelve videos a day, and then it ends";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    crane.url = "github:ipetkov/crane";
  };

  outputs =
    {
      self,
      nixpkgs,
      crane,
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      each = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      build =
        pkgs:
        let
          craneLib = crane.mkLib pkgs;
          lib = pkgs.lib;
          common = {
            pname = "trochlea";
            version = "0.0.1";
            strictDeps = true;
            # Tests read the invented answers and pictures beside the code.
            src = lib.fileset.toSource {
              root = ./.;
              fileset = lib.fileset.unions [
                (craneLib.fileset.commonCargoSources ./.)
                (lib.fileset.maybeMissing ./tests/material)
                (lib.fileset.maybeMissing ./material)
                # pictures: its two models, and what its tests compare with.
                (lib.fileset.fileFilter (file: file.hasExt "onnx" || file.hasExt "json") ./crates)
              ];
            };
          };
          # The dependencies are built once, apart from our own code.
          cargoArtifacts = craneLib.buildDepsOnly common;
        in
        {
          inherit craneLib;
          checks = {
            test = craneLib.cargoTest (
              common
              // {
                inherit cargoArtifacts;
                # One run shows every failure, also those of the crates behind the first one.
                cargoTestExtraArgs = "--no-fail-fast";
              }
            );
            clippy = craneLib.cargoClippy (
              common
              // {
                inherit cargoArtifacts;
                cargoClippyExtraArgs = "--workspace --all-targets -- --deny warnings";
              }
            );
            format = craneLib.cargoFmt { inherit (common) src pname version; };
          };
        };
    in
    {
      checks = each (pkgs: (build pkgs).checks);
      devShells = each (pkgs: {
        default = (build pkgs).craneLib.devShell { packages = [ pkgs.rust-analyzer ]; };
      });
      formatter = each (pkgs: pkgs.nixfmt-rfc-style);
    };
}

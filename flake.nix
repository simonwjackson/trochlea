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
          gst = pkgs.gst_all_1;
          # The window: Slint finds these when it starts.
          window = [
            pkgs.fontconfig
            pkgs.freetype
            pkgs.libGL
            pkgs.libxkbcommon
            pkgs.wayland
          ];
          common = {
            pname = "trochlea";
            version = "0.0.1";
            strictDeps = true;
            nativeBuildInputs = [ pkgs.pkg-config ];
            # player: GStreamer decodes. Its example has a window.
            buildInputs = [
              gst.gstreamer
              gst.gst-plugins-base
            ]
            ++ window;
            # Tests read the invented answers and pictures beside the code.
            src = lib.fileset.toSource {
              root = ./.;
              fileset = lib.fileset.unions [
                (craneLib.fileset.commonCargoSources ./.)
                (lib.fileset.maybeMissing ./tests/material)
                (lib.fileset.maybeMissing ./material)
                # pictures: its two models. layout: its fonts. Both: what their tests compare with.
                (lib.fileset.fileFilter (file: file.hasExt "onnx" || file.hasExt "ttf" || file.hasExt "json") ./crates)
                # library: files that earlier versions wrote.
                (lib.fileset.fileFilter (file: file.hasExt "db") ./crates/library/tests)
              ];
            };
          };
          # The dependencies are built once, apart from our own code.
          cargoArtifacts = craneLib.buildDepsOnly common;
        in
        {
          inherit craneLib;
          # Small programs for checks by hand: ask YouTube once for everything, run a night, prepare pictures.
          tools = craneLib.mkCargoDerivation (
            common
            // {
              inherit cargoArtifacts;
              pname = "trochlea-tools";
              buildPhaseCargoCommand = "cargo build --release --locked --examples";
              installPhaseCommand = ''
                mkdir -p $out/bin
                for program in ask replay night person prepare pages; do cp target/release/examples/$program $out/bin/; done
              '';
              doInstallCargoArtifacts = false;
            }
          );
          checks = {
            test = craneLib.cargoTest (
              common
              // {
                inherit cargoArtifacts;
                # One run shows every failure, also those of the crates behind the first one.
                cargoTestExtraArgs = "--no-fail-fast";
                # library: its tests kill the program at every write, and fill the disk.
                nativeBuildInputs = [ pkgs.strace ];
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
      packages = each (pkgs: { inherit (build pkgs) tools; });
      devShells = each (pkgs: {
        default = (build pkgs).craneLib.devShell {
          packages = [
            pkgs.rust-analyzer
            pkgs.strace # for the tests of library, see above
          ];
        };
      });
      formatter = each (pkgs: pkgs.nixfmt-rfc-style);
    };
}

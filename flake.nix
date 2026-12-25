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
                (lib.fileset.fileFilter (
                  file: file.hasExt "onnx" || file.hasExt "ttf" || file.hasExt "json"
                ) ./crates)
                # screens: what is drawn.
                (lib.fileset.fileFilter (file: file.hasExt "slint") ./crates)
                # library: files that earlier versions wrote.
                (lib.fileset.fileFilter (file: file.hasExt "db") ./crates/library/tests)
                # stream: how it starts yt-dlp, whose key it trusts, and one real signed list.
                ./crates/stream/src
                ./crates/stream/tests
              ];
            };
          };
          # stream: the version of yt-dlp that comes with the app. The file names it for Nix and for Rust.
          yt-dlp = lib.importJSON ./crates/stream/yt-dlp.json;
          yt-dlp-file = pkgs.fetchurl {
            url = "https://github.com/yt-dlp/yt-dlp/releases/download/${yt-dlp.version}/yt-dlp";
            inherit (yt-dlp) sha256;
          };
          # player: every decoder and parser it names. dav1d alone, because the whole package has 200 MB.
          plugins = [
            gst.gstreamer.out
            gst.gst-plugins-base
            gst.gst-plugins-good
            gst.gst-plugins-bad
            gst.gst-libav
            (gst.gst-plugins-rs.override { plugins = [ "dav1d" ]; })
          ];
          # What the programs find through their environment, in the checks, in the shell and in the tools.
          runtime = {
            GST_PLUGIN_SYSTEM_PATH_1_0 = lib.makeSearchPath "lib/gstreamer-1.0" plugins;
            GST_PLUGIN_SCANNER = "${gst.gstreamer.out}/libexec/gstreamer-1.0/gst-plugin-scanner";
            # NixOS cannot start the Python that the app ships elsewhere.
            TROCHLEA_PYTHON = "${pkgs.python3}/bin/python3";
            TROCHLEA_QUICKJS = lib.getExe pkgs.quickjs-ng;
            TROCHLEA_YT_DLP = "${yt-dlp-file}";
          };
          # Only for tests. None of it is in the repository, because Nix can make it at any time.
          material = {
            # stream: releases of a small program in place of yt-dlp, good ones and bad ones.
            TROCHLEA_RELEASES =
              let
                source = lib.fileset.toSource {
                  root = ./crates/stream/tests;
                  fileset = lib.fileset.unions [
                    ./crates/stream/tests/make-releases
                    ./crates/stream/tests/invented
                  ];
                };
              in
              pkgs.runCommand "trochlea-releases" {
                nativeBuildInputs = [
                  pkgs.gnupg
                  pkgs.python3
                ];
              } "bash ${source}/make-releases $out";
            # player: a minute of video in every codec, cut as YouTube cuts it.
            TROCHLEA_VIDEOS = pkgs.runCommand "trochlea-videos" {
              nativeBuildInputs = [
                pkgs.ffmpeg-headless
                pkgs.python3
              ];
            } "bash ${./crates/player/tests/make-videos} $out";
            # player: a clean system has no home where GStreamer could write what it found.
            GST_REGISTRY = "/tmp/trochlea-gstreamer-registry";
            # frame: a graphics driver without a chip and without a screen.
            LD_LIBRARY_PATH = lib.makeLibraryPath [ pkgs.libGL ];
            __EGL_VENDOR_LIBRARY_FILENAMES = "${pkgs.mesa}/share/glvnd/egl_vendor.d/50_mesa.json";
            EGL_PLATFORM = "surfaceless";
            LIBGL_ALWAYS_SOFTWARE = "1";
          };
          # The dependencies are built once, apart from our own code.
          cargoArtifacts = craneLib.buildDepsOnly common;
          program = craneLib.buildPackage (
            common
            // {
              inherit cargoArtifacts;
              cargoExtraArgs = "--locked --package trochlea-app";
              doCheck = false; # The checks below have the tests of every crate.
            }
          );
          media = pkgs.callPackage ./packaging/media.nix { };
        in
        {
          package = pkgs.callPackage ./packaging/package.nix {
            inherit media program window;
            environment = {
              inherit (runtime) TROCHLEA_PYTHON TROCHLEA_QUICKJS TROCHLEA_YT_DLP;
            };
          };
          shell = craneLib.devShell (
            runtime
            // material
            // {
              inherit (common) buildInputs;
              # A program that opens a window starts here too, such as the example `watch` of screens.
              LD_LIBRARY_PATH = lib.makeLibraryPath window;
              # The shell of crane drops nativeBuildInputs, and without pkg-config nothing links.
              packages = common.nativeBuildInputs ++ [
                pkgs.rust-analyzer
                # For the tests, see below.
                pkgs.strace
                pkgs.dbus
              ];
            }
          );
          # Small programs for checks by hand: ask YouTube once for everything, run a night, prepare pictures, find a
          # stream, show a video in a plain window.
          tools = craneLib.mkCargoDerivation (
            common
            // {
              inherit cargoArtifacts;
              pname = "trochlea-tools";
              nativeBuildInputs = common.nativeBuildInputs ++ [ pkgs.makeWrapper ];
              buildPhaseCargoCommand = "cargo build --release --locked --examples";
              installPhaseCommand = ''
                mkdir -p $out/bin
                for program in ask replay night person prepare pages find show; do cp target/release/examples/$program $out/bin/; done
                for program in find show; do
                  wrapProgram $out/bin/$program \
                    --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath window} \
                    --set-default SSL_CERT_FILE ${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt \
                    ${lib.concatStringsSep " " (
                      lib.mapAttrsToList (name: value: "--set-default ${name} ${value}") runtime
                    )}
                done
              '';
              doInstallCargoArtifacts = false;
            }
          );
          checks = {
            test = craneLib.cargoTest (
              common
              // runtime
              // material
              // {
                inherit cargoArtifacts;
                # One run shows every failure, also those of the crates behind the first one.
                cargoTestExtraArgs = "--no-fail-fast";
                # library: its tests kill the program at every write, and fill the disk. app: a bus for its media keys.
                nativeBuildInputs = common.nativeBuildInputs ++ [
                  pkgs.strace
                  pkgs.dbus
                ];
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
      packages = each (pkgs: {
        inherit (build pkgs) tools;
        default = (build pkgs).package;
      });
      devShells = each (pkgs: {
        default = (build pkgs).shell;
      });
      formatter = each (pkgs: pkgs.nixfmt-rfc-style);
    };
}

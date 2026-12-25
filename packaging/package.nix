# The app as somebody installs it: the program with everything that it starts, a desktop entry, an icon, and the timer for
# the night's work.
{
  lib,
  cacert,
  desktop-file-utils,
  gst_all_1,
  makeWrapper,
  patchelf,
  removeReferencesTo,
  runCommand,
  # How it finds yt-dlp, Python and QuickJS.
  environment,
  media,
  program,
  # The libraries that Slint opens when the window appears.
  window,
}:
runCommand "trochlea-${program.version}"
  {
    inherit (program) version;
    pname = "trochlea";
    nativeBuildInputs = [
      desktop-file-utils
      makeWrapper
      patchelf
      removeReferencesTo
    ];
    # See media.nix. One path to them brings back 900 MB.
    disallowedRequisites = media.whole;
    meta = {
      description = "Twelve videos a day, and then it ends";
      homepage = "https://github.com/simonwjackson/trochlea";
      license = lib.licenses.gpl3Plus;
      mainProgram = "trochlea";
      platforms = lib.platforms.linux;
    };
  }
  ''
    mkdir -p $out/bin $out/libexec $out/share/{applications,icons/hicolor/scalable/apps,systemd/user} $out/lib/systemd

    install -m 755 ${program}/bin/trochlea $out/libexec/trochlea
    path="${media}/lib"
    for old in $(patchelf --print-rpath $out/libexec/trochlea | tr : ' '); do
      case "$old" in ${
        lib.concatMapStringsSep "|" (package: "${package}/*") media.whole
      }) ;; *) path="$path:$old" ;; esac
    done
    # Not in the environment: the programs that this one starts have their own.
    patchelf --set-rpath "$path:${lib.makeLibraryPath window}" $out/libexec/trochlea
    remove-references-to ${
      lib.concatMapStringsSep " " (package: "-t ${package}") media.whole
    } $out/libexec/trochlea

    # GStreamer writes down what it found, for the next start. Without a file of its own it would share one with every other
    # program, and each of them would look at its plugins again.
    makeWrapper $out/libexec/trochlea $out/bin/trochlea \
      --set GST_PLUGIN_SYSTEM_PATH_1_0 ${media}/lib/gstreamer-1.0 \
      --set GST_PLUGIN_PATH_1_0 "" \
      --set GST_PLUGIN_SCANNER ${gst_all_1.gstreamer.out}/libexec/gstreamer-1.0/gst-plugin-scanner \
      --run 'export GST_REGISTRY="''${XDG_CACHE_HOME:-$HOME/.cache}/trochlea/gstreamer.bin"' \
      --set TROCHLEA_CERTIFICATES ${cacert}/etc/ssl/certs/ca-bundle.crt \
      ${lib.concatStringsSep " " (
        lib.mapAttrsToList (name: value: "--set ${name} ${value}") environment
      )}

    install -m 644 ${./trochlea.desktop} $out/share/applications/trochlea.desktop
    desktop-file-validate $out/share/applications/trochlea.desktop
    install -m 644 ${./trochlea.svg} $out/share/icons/hicolor/scalable/apps/trochlea.svg

    # systemd looks into `share` of a profile, and NixOS into `lib` of a package.
    for unit in ${./trochlea-night.service} ${./trochlea-night.timer}; do
      name="$(basename "$unit" | sed 's/^[^-]*-//')"
      substitute "$unit" "$out/share/systemd/user/$name" --replace-quiet @out@ $out
    done
    ln -s $out/share/systemd/user $out/lib/systemd/user
  ''

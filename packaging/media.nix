# GStreamer with only the plugins that the player names. The whole packages have 900 MB, because every plugin in them
# brings its own libraries, and a package counts as one. So these are copied, with the libraries of GStreamer that they
# share, and none of the rest is needed any more.
{
  lib,
  gst_all_1,
  patchelf,
  removeReferencesTo,
  runCommand,
}:
let
  gst = gst_all_1;
  # As docs/player.md lists them.
  plugins = [
    [
      gst.gstreamer.out
      "coreelements typefindfunctions"
    ]
    [
      gst.gst-plugins-base
      "alsa app audioconvert audioresample opus playback typefindfunctions videoconvertscale volume vorbis"
    ]
    [
      gst.gst-plugins-good
      "audiofx isomp4 matroska pulseaudio video4linux2"
    ]
    [
      gst.gst-plugins-bad
      "va videoparsersbad"
    ]
    [
      gst.gst-libav
      "libav"
    ]
    [
      (gst.gst-plugins-rs.override { plugins = [ "dav1d" ]; })
      "dav1d"
    ]
  ];
  whole = [
    gst.gst-plugins-base
    gst.gst-plugins-good
    gst.gst-plugins-bad
    gst.gst-libav
  ];
in
runCommand "trochlea-media"
  {
    nativeBuildInputs = [
      patchelf
      removeReferencesTo
    ];
    # The point of all this.
    disallowedReferences = whole;
    passthru = { inherit whole; };
  }
  ''
    mkdir -p $out/lib/gstreamer-1.0
    ${lib.concatMapStringsSep "\n" (
      of:
      let
        package = builtins.elemAt of 0;
      in
      ''
        for name in ${builtins.elemAt of 1}; do
          file=${package}/lib/gstreamer-1.0/libgst$name.so
          if [ -e "$file" ]; then cp -L "$file" $out/lib/gstreamer-1.0/; else echo "not here: $file"; fi
        done
      ''
    ) plugins}
    chmod -R u+w $out

    # The libraries of these packages that somebody needs, and those that they need themselves.
    more=1
    while [ "$more" = 1 ]; do
      more=0
      for file in $out/lib/*.so.* $out/lib/gstreamer-1.0/*.so; do
        [ -e "$file" ] || continue
        for name in $(patchelf --print-needed "$file"); do
          [ ! -e "$out/lib/$name" ] || continue
          for package in ${toString whole}; do
            if [ -e "$package/lib/$name" ]; then
              cp -L "$package/lib/$name" "$out/lib/$name"; chmod u+w "$out/lib/$name"; more=1; break
            fi
          done
        done
      done
    done

    for file in $out/lib/*.so.* $out/lib/gstreamer-1.0/*.so; do
      path="$out/lib"
      for old in $(patchelf --print-rpath "$file" | tr : ' '); do
        for package in ${toString whole}; do
          case "$old" in "$package"/*) continue 2 ;; esac
        done
        path="$path:$old"
      done
      patchelf --set-rpath "$path" "$file"
      remove-references-to ${lib.concatMapStringsSep " " (package: "-t ${package}") whole} "$file"
    done

    for name in coreelements typefindfunctions alsa app audioconvert audioresample opus playback videoconvertscale volume \
      vorbis audiofx isomp4 matroska pulseaudio video4linux2 va videoparsersbad libav dav1d; do
      [ -e "$out/lib/gstreamer-1.0/libgst$name.so" ] || { echo "the plugin $name is missing" >&2; exit 1; }
    done
  ''

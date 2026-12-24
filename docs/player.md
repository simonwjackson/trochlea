# Player: how a video gets on the screen

This is the reference for the crates `player` and `frame`. It says which parts to use, in which order, and what goes wrong without them. The [measurements](#measurements) come from a throwaway program, made with the parts named here. [What is not checked](#what-is-not-checked) lists the gaps. How a stream is found stands in [youtube.md](youtube.md#streams-yt-dlp).

## The short version

- **GStreamer decodes, Slint draws.** The chip writes each frame into a buffer. The app draws that same buffer under Slint's items. No frame is copied through main memory.
- **Picture and sound are two streams** in one pipeline. The sound is the clock.
- **The app reads the streams itself**, in pieces of 2 MiB. GStreamer pulls the bytes from a source element of ours.
- **The player and the screen do not know each other.** The crate `frame` lies between them: `Frames` holds the newest frame, and `Painter` draws it.
- **Ask for 1080p in AV1**, then VP9, then H.264: the first that the chip decodes.
- Leave out mpv.

| Part | Version tried |
|---|---|
| GStreamer | 1.28.6. AV1 through V4L2 needs 1.28.2 or newer; 1.26 has no such decoder |
| Slint | 1.19.1, `backend-winit`, `renderer-femtovg` |
| Rust crates | `gstreamer`, `gstreamer-app`, `gstreamer-video`, `gstreamer-allocators` 0.25; `glow` 0.16; `ureq` 3.6 |
| Mesa | 26.2.3 |

## Nix packages

All from `gst_all_1`, together with `mesa`'s driver from the system and `libGL`, `wayland`, `libxkbcommon`, `fontconfig`, `freetype` for the window.

| Package | Gives |
|---|---|
| `gstreamer` | the core, `queue` |
| `gst-plugins-base` | `appsink`, `parsebin`, `opusdec`, `audioconvert`, `audioresample`, `volume`, `videoconvert`, `alsasink` |
| `gst-plugins-good` | `v4l2h264dec`, `v4l2vp9dec`, `v4l2av1dec`, `qtdemux`, `matroskademux`, `scaletempo`, `pulsesink` |
| `gst-plugins-bad` | `h264parse`, `vp9parse`, `av1parse`, `vah264dec`, `vavp9dec`, `vaav1dec` |
| `gst-libav` | `avdec_h264`, `avdec_vp9`, and AAC for old videos without Opus |
| `gst-plugins-rs` | `dav1ddec`, AV1 on the processor. The whole package is large; `override { plugins = [ "dav1d" ]; }` is the way to try, but then Nix builds it |

- Wrap the program with `GST_PLUGIN_SYSTEM_PATH_1_0` and `GST_PLUGIN_SCANNER`, as nixpkgs does for other apps.
- Set `GST_REGISTRY` to a file in the app's own cache folder.
- The six packages and all they need have 1.07 GiB, and 0.88 GiB without `gst-plugins-rs`. That is too much for an AppImage. Ship only the plugins from the table and their libraries. This was not tried.

## The pipeline, in order

```
picture  Source ! parsebin ! queue ! av1parse  ! v4l2av1dec capture-io-mode=dmabuf ! queue ! appsink
                                     vp9parse  ! v4l2vp9dec
                                     h264parse ! v4l2h264dec

sound    Source ! parsebin ! opusdec ! audioconvert ! scaletempo ! audioconvert ! audioresample ! volume ! queue ! pulsesink
```

Both lines are in one `gst::Pipeline`. So they have one clock and one start time.

| Element | Setting | Why |
|---|---|---|
| `Source` | a `GstBaseSrc` of ours: seekable, `format=bytes`, its size | The demuxer reads where it likes, so it can jump. `unlock` wakes a read that waits for the network |
| `scaletempo` | before the second `audioconvert` | Keeps the pitch at every speed |
| `queue` before the parser | 120 buffers, no limit in bytes or time | Two seconds at 60 frames |
| `queue` after the decoder | 2 buffers | More would hold back the decoder's buffers |
| `appsink` | `max-buffers=1`, `enable-last-sample=false`, `sync=true` | Gives each frame at its time |
| `queue` before the sound | 2 s, no limit in buffers or bytes | |
| `volume` | in front of the sink | The app's own volume. The system's setting stays as it is |

`parsebin` gives its pads late. Link them in `pad-added`. The sound's decoder is made there, by its caps: `opusdec`, `avdec_aac` or `vorbisdec`.

**A file with picture and sound in one** (format 18, in old videos) is read twice, once for each line. Each line drops the other half with a pad probe. A `fakesink` for it stops everything: it holds its first buffer until the pipeline plays, one thread reads both halves, and so the pipeline never gets ready to play.

**Choose the decoder by hand**, not with `decodebin3`: look in the registry for the V4L2 element, then for the VA-API element, then take the one for the processor. An element exists only when the chip has the format, so the registry is the test.

| Computer | Decoder | What the app gets |
|---|---|---|
| ARM phone (Qualcomm Iris) | `v4l2…dec` | `video/x-raw(memory:DMABuf)`, `DMA_DRM`, `NV12`, linear |
| Desktop with VA-API | `va…dec` | the same, with the chip's tiling as a DRM modifier |
| No decoder for the format | `dav1ddec`, `avdec_…` | main memory. See [Decoding with the processor](#decoding-with-the-processor) |

## How a frame reaches Slint without a copy

1. The `appsink` accepts two kinds of caps, both with the feature `memory:DMABuf`: `format=DMA_DRM`, and `format=NV12`.
2. Answer its allocation query with `VideoMeta` and **four extra buffers**. The app keeps three frames, and the decoder must have that many more. Without them it would run out, or GStreamer would copy: that is read from its source, not tried.
3. `new_sample` puts the frame into `Frames`, a place for one, and that asks Slint to redraw. It asks once until the redraw has come. `new_preroll` does the same, or a jump in a pause would show nothing.
4. Slint calls the rendering notifier. In `BeforeRendering`, `Painter::follow` takes the frame and makes an `EGLImage` from it. `Painter::draw` binds that to an external texture and draws it. The example `show` of the crate `player` has the whole pattern.
5. Keep the frame on the screen and the two before it. The graphics chip may still read them.

Choose the window with `BackendSelector::require_opengl_es_with_version(3, 0)`. Load the EGL functions through the `get_proc_address` that Slint hands to the notifier.

`eglCreateImageKHR(display, NO_CONTEXT, EGL_LINUX_DMA_BUF_EXT, NULL, list)` gets this list:

| Key | Value |
|---|---|
| `EGL_WIDTH`, `EGL_HEIGHT` | from `VideoInfoDmaDrm::from_caps`, not the size of the buffer (1088 lines for 1080) |
| `EGL_LINUX_DRM_FOURCC_EXT` | the same source: `NV12` |
| `EGL_DMA_BUF_PLANE0_FD_EXT`, `_OFFSET_`, `_PITCH_`, and the same for plane 1 | the descriptor from `DmaBufMemory`; offset and stride from the buffer's `VideoMeta`. Never calculate them |
| `EGL_DMA_BUF_PLANEn_MODIFIER_LO_EXT`, `_HI_` | only when the caps name a modifier |
| `EGL_YUV_COLOR_SPACE_HINT_EXT` | `EGL_ITU_REC709_EXT` for HD. Take it from `colorimetry` in the caps |
| `EGL_SAMPLE_RANGE_HINT_EXT` | `EGL_YUV_NARROW_RANGE_EXT` |

Then `glEGLImageTargetTexture2DOES(GL_TEXTURE_EXTERNAL_OES, image)`, and a fragment shader with `samplerExternalOES` (`GL_OES_EGL_image_external_essl3`). The driver turns YUV into RGB. Making the image took 0.06 ms for each frame on the phone, so a cache of images is not needed.

Before the draw: switch off blending, scissor, stencil and culling, and set the viewport. After it: unbind the texture, the buffer, the vertex array and the program. FemtoVG sets its own state again.

The second way is in Slint's example `gstreamer-player`: `glsinkbin` makes an RGBA texture, and Slint shows it as an `Image`. It also makes no copy in main memory, and it kept the marks. But it draws each frame once more, and took 0.41 ms of processor time for each frame instead of 0.09 ms. Use it only for frames that come from the processor.

## How the drawing on top is composed

Slint draws in this order: it clears the window with the colour of `Window.background`, it calls `BeforeRendering`, and it draws its items. So:

- `background: black` stays, and gives the bars beside the picture.
- **No item over the video may be opaque.** A black `Rectangle` in full size hides it.
- Every new frame redraws the whole window, with everything on it. There is no partial redraw with OpenGL. Keep the overlay cheap, and take it out of the tree with `if` when it is not shown.

Slint has no slanted clip. **Cut the pictures of the strip in advance**, as images with transparent edges at the size of the screen. The dark layer is a `@linear-gradient`, the soft light a `@radial-gradient` in a `Rectangle` that moves. Shapes such as the handle are `Path` elements. A `Path` cannot hold a `Text`: put both into a `Rectangle`.

**A video across an upright window.** The Wayland desktop that was tried has no way for an app to ask for a turn. The app can draw everything turned: the video with other texture corners, Slint's items in a `Rectangle` with `transform-rotation: 90deg`. Clockwise, the window's corners (top left, top right, bottom left, bottom right) get the texture's (0,1), (0,0), (1,1), (1,0).

**While a video plays,** the window must hold an idle inhibitor (`zwp_idle_inhibit_manager_v1`), or the screen goes dark. Slint has none. Take Slint's `wl_display` and `wl_surface` through the feature `raw-window-handle-06`, with a queue of your own. Give the inhibitor back on pause, at the end, and for sound only. Slint owns the connection: stop using it before the window goes.

## How sound and picture stay together

- The sound's sink is the clock of the pipeline. `appsink` gives each frame when the sound has reached it. No correction was needed: a frame was on the panel 5 ms after its sound at 144 Hz, and 9 ms on the desktop.
- **Jump with `FLUSH | ACCURATE`, always.** With `KEY_UNIT` the picture would land on a key frame some seconds earlier (the parts of these streams are 3 to 5 s long), and the sound, a stream of its own, where it was sent. This follows from how the streams are cut; it was not tried.
- Send the jump to the pipeline, not to one line. Do it from another thread: it waits until both streams have let go.
- **When a stream runs dry, pause the whole pipeline.** See below.
- At the end comes one `EOS` on the bus. The last frame stays. An exact jump to 0 plays again, without a new pipeline.

**Sound with a dark screen.** Take the picture's line out of the running pipeline: lock its state, set it to `NULL`, remove it. The sound goes on without a gap. Then nothing decodes, and nothing asks for a redraw. A window that is not shown gets no frame callbacks, so an app that goes on drawing could wait in the swap for ever. That was not tried.

## The reader

YouTube slows down one long request, and answers short ranges at line speed: 0.86 MB/s against 32 MB/s, measured for one stream. GStreamer's own HTTP sources ask openly. So the reader is ours.

- Two threads fetch pieces of 2 MiB with `Range`, first the piece under the reader, then those in front of it. 24 MiB ahead bridged a loss of 60 s without a stop. Better count the lead in seconds than in bytes, and keep it short on mobile data: each jump fetches it anew.
- **Follow redirects, and keep the last address.** Otherwise every piece pays for them again.
- A piece fails when nothing comes for 8 s. Try again after 0.25 s, then up to every 3 s, for ever.
- **403, 404 or 410:** ask `stream` for a new address of the same format. Compare the size and the first 64 KiB, then go on at the same byte. Go on reading what is in hand while the lookup runs.
- When GStreamer has waited for bytes for 1.2 s, set the pipeline to `PAUSED`. The queues still hold sound then. When two pieces are there again, set `PLAYING`. Sound and picture go on together.
- A jump must wake a read that waits. GStreamer calls `unlock` on the source for that, and `unlock_stop` when it reads again. With an `appsrc` the reader hears nothing of a jump, and a piece that comes late could land behind it.
- An answer counts only with status 206, the place that was asked for, and the full length. The page of a hotel network has none of these.
- A `Range` answer of another length is another file, and counts as a refusal.
- Never write an address to a log. It holds the public address of the user's network.

### The index

**Without this, a jump in MP4 (H.264, AV1) walks through the whole file.** YouTube's MP4 has its index in front, in the box `sidx`. `qtdemux` reads that box only for the length. For jumps it looks for the box `mfra` at the end of the file. A jump over 7:46 of an H.264 film at 60 frames took 3.8 s and fetched 207 MB. With the index it took 0.54 s and 34 MB, most of it the new lead.

So the reader makes `mfra` out of `sidx`, and shows it behind the last byte. The size that `Source` names includes it.

| Box | Content, big-endian |
|---|---|
| `mfra` | `tfra`, then `mfro` |
| `tfra` | version 1 and flags (`0x01000000`); track number from `tkhd`; `0`; number of entries; then for each entry: time (8 bytes), place of its `moof` (8 bytes), and three bytes `1 1 1` |
| `mfro` | `0`, and the size of the whole `mfra` |

- The first place is the end of `sidx` plus its `first_offset`. Each part adds its size, which is the lower 31 bits.
- Times are in the scale of `mdhd`. Those of `sidx` have a scale of their own.
- The front of the file with its index fits into 64 KiB.
- WebM (VP9, Opus) needs nothing: `matroskademux` finds its own index.

## Which format to ask for

| | AV1 | VP9 | H.264 |
|---|---|---|---|
| Format, 1080p, with 30 / 60 frames | 399 / 399 | 248 / 303 | 137 / 299 |
| Film of 10:35, 60 frames | **136 MB** | 261 MB | 282 MB |
| Lecture of 45:38, 30 frames | **297 MB** | 319 MB | 526 MB |
| Decoded by the phone's chip | yes | yes | yes |
| File | MP4, needs the index | WebM | MP4, needs the index |

1. **AV1, when the chip decodes it.** It is the smallest, so the radio works least. All three cost the app the same processor time on the phone: 8 % of one core. A difference in battery is not measured.
2. **VP9**, then **H.264**, when the chip has no AV1 or the video has none.
3. When the chip has none of them: AV1 with `dav1d`.

- **Sound:** Opus, format 251. With several tracks take the one with `language_preference` 10. The others are machine dubs.
- **Size:** 1080 lines. A 16:9 picture across a panel of 1216 lines needs no more, and 1440p has 2.4 times the bytes. Upright, 720 lines are enough.
- Leave out `-sr` and `-drc`. Take only SDR: 10-bit video was not tried.

## Decoding with the processor

The frames are in main memory then: three planes, `I420`. `Painter` copies them into three textures, and a shader turns them into RGB with the matrix that the caps name. So nothing of GStreamer has to share a context with Slint, and `gstreamer-gl` is not needed. A test draws such a frame with a graphics driver without a chip and looks at the pixels. How much processor time this takes on a real one is not measured. The numbers above for "the extra texture" are from `glsinkbin`.

`videoconvert` stands before the `appsink` and does nothing when the decoder gives `I420` already. A processor that is too slow leaves frames out (`qos`, 20 ms), so that the picture stays with the sound. Jumps take longer, because the processor decodes from the last key frame.

When a chip's decoder fails or hangs, or the screen cannot draw its frames (`Frames::cannot_paint`), the player takes the next decoder and goes on at the same place. That lasts until the app ends.

## What the player does by itself

`crates/player/src/director.rs` has one thread. It takes orders and looks at the video five times a second, and at the very moment when a part or a caption begins.

- **A pipeline gets ready at the start of the video**, also when it has to begin somewhere else. It cannot jump before that. Its frames stay back until the first jump, or the start would flash by.
- **One jump at a time.** While GStreamer gets ready, only the last place that was asked for counts, and nothing of the places before it is shown.
- **No frame of a place that he has left.** A frame can wait for the screen, or be between the decoder and the screen, while he jumps. Each jump has a number (`seqnum`). GStreamer writes it on the segment that follows the jump, and only frames of the last number go on. The store before the screen is emptied under the same lock. This holds for every jump, "Go back", a change of speed, a replay, another quality, and a decoder that was replaced. What is on the screen stays until the next frame comes.
- **Another quality** opens its stream beside the one that plays. Then the pipeline is put together again at the same place, with the same sound reader. Sound and picture are gone for the time of a jump.
- **Speed** is a jump to the same place with another rate.
- **A part is skipped only when the video plays into it.** A jump by hand into a part plays it to its end.
- **A lookup is dear.** A refused address costs one for picture and sound together. A fresh address that brings nothing is not replaced again.
- **Errors:** a sound output that fails is left out, and the picture goes on. Anything else is put together again once in 30 s, and then it is `Trouble`.

## Traps

| Trap | What happens | What to do |
|---|---|---|
| mpv through VA-API on the phone | No picture, and it hangs. The phone's VA-API driver needs the decoder to hand back pictures in the order of decoding. The kernel there does not offer that, so the driver waits for ever (the reason is read from its log and the kernel's source, not traced) | V4L2 directly, without VA-API and without mpv |
| That VA-API driver, also where it works | copies every frame with the processor by default | the same |
| A jump to a key frame with two streams | sound and picture stay apart | `ACCURATE` |
| An old frame after a jump | The place before flashes up for one frame. It happens when the screen is slow, and a test that jumps finds it only now and then | The number of the jump, see [What the player does by itself](#what-the-player-does-by-itself) |
| A jump in MP4 without the index | seconds of waiting, hundreds of megabytes | [The index](#the-index) |
| One long HTTP request | slowed down to 7 Mbit/s | pieces |
| Too few buffers for the decoder | it runs out, or GStreamer copies (read, not tried) | `propose_allocation` with four more |
| WebM rounds times to whole milliseconds | frames of 60 Hz are 16 or 17 ms apart | never derive the frame rate from two frames |
| The first size of the window is not the last | full screen comes a moment later | read the size at each draw |
| A desktop scale such as 2.5 | the window has 1215 columns, not 1216 | never expect the panel's exact size |
| A decoder that hangs | the pipeline gives no error | the player's own time limit: no first frame after some seconds is `Trouble` |

## Measurements

The marks: under 0.5 % dropped frames, sound within 40 ms, no copy in main memory. A frame counts as shown when the compositor reported it on the panel (`wp_presentation`). The distance to the sound is calculated from the clock of the sound's sink. It does not hold the way from there to the ear.

**On an ARM phone** (Snapdragon 8 Elite Gen 5, Iris decoder, Adreno 840, panel 1216 x 2688 at 144 Hz), 1080p with 60 frames, from files, with **nothing drawn on top**. Each run took 20 s; the first 2 s are not counted.

| Way | Dropped | Picture after sound, mean / worst | App, of one core | First frame after "play" |
|---|---|---|---|---|
| Buffer straight into Slint, H.264 | 0 of 1065 | 4.8 / 14.9 ms | 8.3 % | 54 ms |
| The same, VP9 | 1 of 1073 | 5.1 / 17.0 ms | 8.1 % | 84 ms |
| The same, AV1 | 1 of 1071 | 4.9 / 17.1 ms | 7.8 % | 131 ms |
| With the extra texture, H.264 | 1 of 1070 | 5.5 / 36.5 ms | 10.8 % | 109 ms |

**On a desktop** (Intel UHD 630, VA-API without AV1; a compositor without a screen, 1216 x 2688 at 144 Hz), from files. Other work ran on the machine. "On top" is the strip of ten pictures, the words, the dark layer and a light that moves all the time.

| Run | Dropped | Picture after sound, mean / worst | App, of one core |
|---|---|---|---|
| H.264, 60 frames, on top, 30 s | 2 of 1669 | 9.5 / 22.3 ms | 23 % |
| The same, everything drawn turned | 1 of 1668 | 9.5 / 24.3 ms | 44 % |
| H.264, 30 frames, on top, 30 s | 0 of 833 | 9.3 / 25.1 ms | 21 % |
| Ten jumps in H.264 / VP9 | 0 of 2663 / 3 of 2671 | 1.1 / 1.0 ms mean | 9 / 8 % |
| Ten jumps in AV1 on the processor | 1 of 2579 | 1.9 / 54.1 ms | 58 % |

From "play" to the first frame: 49 to 92 ms in nine starts. A jump in a file: 35 to 346 ms with the chip, 18 to 1160 ms with the processor.

**From the network**, with the real YouTube, 1080p with 60 frames, on that desktop. The address was known already; a lookup comes on top.

| What | H.264 | VP9 | AV1 on the processor |
|---|---|---|---|
| First frame | 0.50 s | 0.41 s | 0.36 s |
| Jump to three quarters | 0.54 s | 0.41 s | 1.35 s |
| Two more jumps | 0.32, 0.30 s | 0.27, 0.37 s | 0.69, 1.30 s |

- The connection lost for 30 s, with only 4 MiB ahead: 23 s of standstill, then it went on with no frame lost and sound and picture together.
- With 24 MiB ahead: lost for 6 s and for 60 s, and nothing stopped.
- The address refused on the way: a new address after 0.09 s (a stand-in for the lookup), the same byte, no stop.
- The end: one message, the last frame stays, and a jump to 0 plays again.

The last three were measured with a version of the reader that did not yet add the index.

## What is not checked

- On the phone: the drawing on top, ten minutes in one piece, 30 frames, jumps, sound with a dark screen, a stream from the network, and what playing costs in battery.
- **How many frames the crates `player` and `frame` drop.** All measurements above are from the throwaway program. The crates showed H.264, VP9 and AV1 with an AMD desktop chip (VA-API) in a window of a compositor without a screen, and the pictures were right. That machine was overloaded, and 15 to 54 % of the frames were replaced before the window took them. It has to be measured on a quiet one.
- The crates on the phone, on a real screen and with a real speaker. Their tests use the processor's decoders, and none of the three.
- The crates with YouTube's stream servers: the one real lookup was refused.
- 10-bit video.
- An address after a change to another network.
- The whole chain in a Flatpak or an AppImage. A Flatpak probably needs access to `/dev/video*` for V4L2, not only to `/dev/dri`.
- The way of the sound from the sink to the ear.

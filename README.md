# Trochlea

Trochlea is a YouTube app for Linux phones and desktops. Every day it chooses twelve videos for you, on your own device and without an account.

It isn't finished, so you can't install it yet. The pictures are drawings of the app we're building.

<p align="center">
  <a href="docs/readme/film.svg" title="Play it again">
    <picture>
      <source media="(prefers-reduced-motion: reduce) and (max-width: 767px)" srcset="docs/readme/film-phone-still.webp">
      <source media="(prefers-reduced-motion: reduce)" srcset="docs/readme/film-still.webp">
      <source media="(max-width: 767px)" srcset="docs/readme/film-phone.svg">
      <img src="docs/readme/film.svg" width="100%" alt="A short, silent film. A feed of video pictures runs past, until a slanted line falls through it and it stops. The page goes dark, and twelve videos move into place along the line. The first one lights up: How to Draw a Mountain You've Never Seen, with Play beside it.">
    </picture>
  </a>
</p>

You decide if the page ends there. It goes on after the twelve until you switch that off.

<br>

On an upright screen, tap a video and it opens over the full width, with Play below it.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (max-width: 767px)" srcset="docs/readme/tap-phone-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/readme/tap-still.webp">
    <source media="(max-width: 767px)" srcset="docs/readme/tap-phone.svg">
    <img src="docs/readme/tap.svg" width="100%" alt="A finger taps a small, dark picture in a row of three. The page above it slides up, and the picture opens over the full width. Where it waited stand its title, The Women Who Built Dive Bombers, its channel, the words Because you follow Lopsided Aircraft, and Play.">
  </picture>
</p>

<br>

Trochlea skips the sponsor, and **Go back** plays it after all.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (max-width: 767px)" srcset="docs/readme/skip-phone-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/readme/skip-still.webp">
    <source media="(max-width: 767px)" srcset="docs/readme/skip-phone.svg">
    <img src="docs/readme/skip.svg" width="100%" alt="A video with its controls. Under it runs a strip of moments from the same video, with a dark gap where the sponsor is. The time jumps from 16:12 over the gap to 17:56, and beside it stands: Sponsor skipped. Go back.">
  </picture>
</p>

<br>

The page fits a desktop too.

<p align="center">
  <picture>
    <source media="(max-width: 767px)" srcset="docs/readme/pair-phone.webp">
    <img src="docs/readme/pair.webp" width="100%" alt="The same twelve videos in a desktop window and on a phone. In both, the light is on a picture of a melon seller in Samarkand.">
  </picture>
</p>

<br>

What you follow and what you watch stay on your device, and Trochlea reports nothing to us. YouTube still sees what you search for and play.

The first version will come as a Flatpak and an AppImage, for x86-64 and ARM64. You'll find it under [releases](https://github.com/simonwjackson/trochlea/releases).

<br>

<details>
<summary><b>What the first version does</b></summary>
<br>

| | |
| --- | --- |
| First page | Twelve videos a day, chosen from the videos that YouTube places beside the ones you watched and the channels you follow. At least four come from channels you don't follow |
| Endless mode | The page goes on after the twelve. It starts switched on, and you can switch it off |
| Channels | Bring them from a YouTube export, or follow them in the app |
| New | Everything your channels published in the last 14 days, one click away |
| More like this | Twelve related videos, and then that page ends |
| Search | By words, date and length |
| Watching | Speed, quality, captions, fullscreen, and sound with the screen off |
| Sponsors | Skipped with the help of [SponsorBlock](https://sponsor.ajay.app) |
| History | On your device, with half-watched videos on top |
| Links | YouTube links open in Trochlea |

Later come topics that you write down, honest titles, a queue, playlists and Watch Later.

</details>

<details>
<summary><b>What it never does</b></summary>
<br>

Trochlea never shows ads, Shorts or games, and it never plays the next video by itself. It sends no notifications, counts nothing you haven't watched, and never asks you to sign in.

A setting for one of these would be turned down too. [The decisions](docs/product/decisions.md) say why.

</details>

<details>
<summary><b>For developers</b></summary>
<br>

The app is being written in Rust with [Slint](https://slint.dev). The parts that choose the videos and keep your library exist, but there is no app to start yet. Start with [what the app is and why](docs/product/README.md), [how it looks](docs/design/README.md) and [the rules for this repository](AGENTS.md).

Please open an issue before you write a feature. A feature that the decisions turn down won't be added. The code is licensed under [GPL-3.0-or-later](LICENSE), and there is no support promise.

</details>

<br>

<sub>Trochlea is not connected to YouTube or Google. The videos in the pictures are invented, and the photographs come from [public collections](material/README.md). The trochlea is a small pulley in the eye socket that helps the eye turn.</sub>

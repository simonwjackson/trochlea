<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/readme/masthead-dark.webp">
    <source media="(prefers-color-scheme: light)" srcset="docs/readme/masthead-light.webp">
    <img src="docs/readme/masthead-dark.webp" width="100%" alt="Trochlea. Twelve videos a day, and then it ends. A phone and a desktop window show the same day: one large picture in full light, and the other videos waiting in the dark.">
  </picture>
</p>

YouTube's front page never ends. Trochlea gives you one with twelve videos a
day, chosen on your own computer, and when you reach the bottom you're done.
It's a native app for your Linux phone and your desktop.

**It isn't finished, and there is nothing to install yet.** The pictures show
the design we're building.

<br>

## One page a day

Every morning, Trochlea lays out a new page. The video it recommends most gets
the most room, and you can see where the page ends.

<p align="center">
  <img src="docs/readme/first-page.webp" width="100%" alt="The first page on a desktop. Twelve videos in different sizes fill one screen, cut by a single slanted line. The largest one is lit.">
</p>

## Light where you look

The videos wait in the dark until you look at one. Then it lights up, and tells
you its channel, its length and why it was chosen.

<p align="center">
  <img src="docs/readme/light.webp" width="351" alt="The first page on a phone. The light rests on the first video, moves to a lighthouse, a cook and a cyclist, and comes back. The rows make room for the words of the video that is lit.">
</p>

## Nothing but the video

A video fills the screen. Tap once, and a strip of moments from the video shows
where you are. Trochlea skips the sponsor for you, and **Go back** plays it
after all.

<p align="center">
  <img src="docs/readme/watching.webp" width="100%" alt="A video about rebuilding an old radio, with the controls after a tap. Below the picture, a strip of small moments from the video has a gap where the sponsor was, marked Go back.">
</p>

## It's yours

There is no account and no server. What you follow and what you watched stay on
your device, and Trochlea reports nothing to us. YouTube still sees what you
search for and play, as it does in any browser.

## Get it

The first version will come as a Flatpak and an AppImage, for x86-64 and ARM64.
Watch the [releases](https://github.com/simonwjackson/trochlea/releases) to
hear when it's there.

<details>
<summary><b>What the first version does</b></summary>
<br>

| | |
| --- | --- |
| First page | Twelve videos a day. If you like a page that goes on, that's a setting |
| Channels | Bring them from a YouTube export, or follow them in the app |
| New | Everything your channels published in the last 14 days, one click away |
| More like this | Twelve related videos, and then that page ends too |
| Search | By words, date and length |
| Watching | Speed, quality, captions, fullscreen, and sound with the screen off |
| Sponsors | Skipped with the help of [SponsorBlock](https://sponsor.ajay.app) |
| History | On your device, with half-watched videos on top |
| Links | YouTube links open in Trochlea |

</details>

<details>
<summary><b>What it will never do</b></summary>
<br>

Show ads, Shorts or games. Play the next video by itself. Send notifications.
Count what you haven't watched. Ask you to sign in.

A setting for one of these would be turned down too.
[The decisions](docs/product/decisions.md) say why.

</details>

<details>
<summary><b>How a day is chosen</b></summary>
<br>

Trochlea looks at the videos YouTube places beside the ones you watched and the
channels you follow. It counts which channels keep coming up, and leaves out
those that YouTube shows beside everything. At least four of the twelve come
from channels you don't follow, and no channel appears twice.

It remembers what you watched and what you refused. It keeps no record of what
you ignored. Every pick can tell you in plain words why it's there.

</details>

## Where it's going

These parts come after the first version. Each one is a plan today.

- **Your topics.** Write down what you care about, and it shapes your picks.
- **Is it worth it?** Three lines on what a video really says, before you play
  it. This needs an AI service that you choose, and it's off until you do.
- **Honest titles.** Plain ones in place of the shouting ones.
- **Queue, playlists and Watch Later.**
- **Comments,** if you switch them on.

<details>
<summary><b>For developers</b></summary>
<br>

The app will be written in Rust with [Slint](https://slint.dev). Nothing can be
built yet. Start with these:

- [What the app is and why](docs/product/README.md), with every decision and
  what was turned down
- [The rules for this repository](AGENTS.md)

Please open an issue before you write a feature. A feature that the decisions
turn down won't be added.

</details>

<details>
<summary><b>Notes</b></summary>
<br>

- Trochlea talks to YouTube without an official interface. Playback can break on
  any day, and then the app says so and offers to open the video in your browser.
- There is no support promise.
- The code is licensed under [GPL-3.0-or-later](LICENSE).
- The trochlea is a small pulley in the eye socket. It helps the eye turn.
- The videos and channels in these pictures are invented, and the pictures were
  made by a computer. New ones, from [real photographs](material/README.md),
  replace them soon.
- Trochlea is not connected to YouTube or Google.

</details>

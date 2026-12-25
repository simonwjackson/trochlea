# Design guide

One page, one cut, one light. The pictures wait in the dark, a thin leaning line parts them, and one video at a time is in the light.

![A phone: the page as he finds it, the light on the seventh and on the twelfth video, and watching](pictures/phone.jpg)
![A desktop: the page as he finds it, and the light on the seventh video](pictures/desktop.jpg)
![Watching on a desktop, after a tap](pictures/watching.jpg)

The pictures show the invented day from [/material](../../material/README.md), which also names their sources.

| Read | For |
|---|---|
| This page | Every screen: colours, type, room, light, movement, input, words |
| [layout.md](layout.md) | The port of the layout rule, and how to make the crop search fast |
| `layout/` | The rule itself, as pure functions with their reasons. Where a text and the code differ, the code is right |
| `draw/` | How the drawings use it. `base.css` holds every colour and time |
| `golden.json` | The invented day at five sizes, with a tablet upright and across, and at 486 x 1075 with text at 1.5: what goes in, and what the port must give back |

## Five rules

1. **The content comes first.** Every word on a screen must be needed. When in doubt it goes.
2. **Light is the only accent.** No colour of the app's own, no boxes, no rules, no shadows, no round corners. What can be done now stands on bone.
3. **What belongs together stands together.** The words of a video and Play are always on the side of its picture.
4. **What does not have to move stands still.** One movement at a time, and it explains itself.
5. **Letters have room.** The distance from text to any edge is at least the height of its capitals, and never under 10 px.

## Colour

Contrast is the lowest value measured on the drawings, on the coloured light too. Text needs 4.5.

| Name | Value | For | Contrast |
|---|---|---|---|
| night | `#000000` | The ground, everywhere | |
| bone | `#f4f0e7` | The title in the light, what is chosen, plates, icons of the player | 12.3 |
| second | `#c2bcb0` | The channel, words that can be pressed | 7.8 |
| wait | `#a8a296` | Titles of waiting pictures | 5.9 |
| third | `#a09a8e` | The reason, "Not for me", dates, hints, the four tools | 5.3 |
| gone | `#928c80` | Titles of watched videos | 4.6 |
| cut | `#6b655a` | The line of the cut | a line, not text |
| on bone | `#000000` | Letters on a plate | 18.4 |
| Play without network | `#2b2824`, letters second | It cannot be pressed | 7.7 |

## Type

Asap, cut to three files in `fonts/`: Text (500), Strong (700), and Tight, a narrower Text that is used before a title loses a word.

Sizes lie on a line between two windows: `step = clamp(0, min((w - 450) / 830, (h - 400) / 400), 1.7)`. The text size of the system (`large`, 1 to 1.6) multiplies them. The lit title grows by at most 1.35.

| Text | Step 0 (450 x 995) | Step 1 (1280 x 800) | Weight | Line |
|---|---|---|---|---|
| Lit title, name of a page | 18 | 27 | Strong | 1.13 of its size |
| Channel, reason, "Not for me" | 14 | 16 | Text | 1.25 |
| Waiting title | 13.5 | 15.5 | Text, then Tight | 1.155 |
| Rows of lists, settings | 14.8 | 16.8 | Text, the name in Settings Strong | 1.26, 1.36 |
| On Play | 16 | 17 | Strong | |

- A name such as Yoshiki Ohshima (大島芳樹) needs letters that Asap does not have. Fall back to the fonts of the system.
- A title is shortened at the first " | ", " - " or " (" when at least three words stand before it, then to a second line, then to Tight, then to a whole sentence. "…" is the last way out.

## Room

| What | Step 0 | Step 1 |
|---|---|---|
| Edge of the window to text. With large text it grows to the height of the capitals of the lit title | 13 | 20 |
| Between two pictures | 3 | 4 |
| The dark around the cut, with its line in the middle | 6 | 7 |
| Lit picture to its title | 15 | 22 |
| Last word to the next row | 26 (tall form 18) | 30 |
| Play, height | 40 | 44 |
| The strip with the tools | 48 | 48 |

Words inside a picture keep 10.5 px to an edge that we cut, or they are not there. At the picture's own edge they stand as its maker put them.

A picture gets painted room beside its words only where nobody can see it: the edge must be calm, one colour or a soft gradient (nothing in it further than 10 of 255 levels from that), and without a frame. Else it is shown as it is. A word in a waiting picture is whole or gone, never cut in the middle: where no crop can do that and keep the main person, the picture is shown whole and smaller, on black, standing on its title. A lit picture that would lose a person, or more than a third of its words, to the cut is shown whole and a little smaller, with the dark of the cut beside it.

Two edges either touch, or stand clearly apart.

## The cut

It leans back like `\`, 8 degrees from upright: x moves by `tan(8°) = 0.1405` for every px down. The lean is written once, as `CUT` in `layout/type.mjs`. The page, Play, the strip, its handle, the pause sign, plates and the focus frame all take it from there.

- One line, 1.5 px, unbroken through pictures and titles. It begins under a first video that stands alone, else at the top, and ends with the last title.
- It catches light, in bone, only where the lit picture touches it.
- It stands still. When a page of words rolls, what stands across it slides along it.

## The light

`pictures` makes four copies of every picture, once.

| Copy | What it is |
|---|---|
| `night.jpg` | Waiting. Mean lightness (L*) 15 to 21, faces brought to one level, a quarter less colour |
| `lit.jpg` | In the light. A picture that is mostly white goes down to 92 %, so that it never outshines Play |
| `gone.jpg` | Watched. No colour, mean lightness at most 5.5 |
| `glow.jpg` | 32 x 18 px: the colours that it throws on the ground |

The white: from a mean light of 0.35 to 0.60 the factor goes from 1 to 0.92. At 86 % white begins to look grey.

| Layer, from below | Value |
|---|---|
| The glow around the lit picture | `glow.jpg` at 0.46, watched 0.12. It reaches 104 to 168 px and falls off with the square. Behind words its light stays under 0.030, or quiet text cannot be read |
| Waiting pictures | `night.jpg`. Those that the light does not reach sink by 10 % |
| Neighbours within half the reach | `glow.jpg` over them at 0.30 |

## Movement

| What | Time | Curve | What moves |
|---|---|---|---|
| The light, tall form | 360 ms | `cubic-bezier(.32, 0, .16, 1)` | Everything above the row slides up as one, and the picture is lying there. The row stays, unless the picture or its words would be out of sight: then the page rolls that much farther |
| Its words, tall form | 160 ms, after 120 ms | linear | They come where the picture waited, which goes out at once, and ride with their row from the first moment. The words that go do the same |
| Its glow, tall form | 200 ms, after 160 ms | linear | The old one goes in 110 ms |
| The light, wide form | 320 ms | `cubic-bezier(.3, 0, .1, 1)` | The row opens: downwards, or upwards when the light comes from above. The tapped picture stays |
| The light over a picture, wide form | 260 ms | `cubic-bezier(.3, 0, .2, 1)` | It enters from the side where it was |
| Words change | 80 ms out, 120 ms in | linear | |
| A waiting picture that gets narrower | with its row | | It slides sideways until the main person is whole and no word is cut in the middle. No zoom |

With reduced motion everything changes at once. The page never moves by itself, except to follow the light.

## Input

| With | Does |
|---|---|
| A tap on a picture | Moves the light. Play plays |
| **A second tap within 700 ms and 24 px** | **Nothing. It is caught before Play and "Not for me", which may have come to lie under the finger** |
| A swipe sideways on a picture or a row | Puts it away. It learns nothing from that |
| The mouse, wide form | Moves the light. Not while the pointer is on its way to the words of the lit video: `draw/intent.js` |
| The mouse, tall form | Only a click moves the light, or the page would jump under every pointer that passes |
| Arrow keys | Move the light, on pages and in lists. In the player left and right jump 10 s |
| Enter | Plays what is in the light |
| Tab | Goes to what can be pressed: Play, the words beside it, the way back, the tools |
| Esc, Space, F | Back, pause, full screen |

- Everything that can be pressed answers on at least 44 x 44 px, also where it looks smaller. Rows of a list share the space between them.
- Focus: on pages and in lists it is the light. Elsewhere a frame of bone, 2 px, that leans like the cut, 4 px outside a plate. It shows only while he uses the keyboard.
- "Remove" in the history has no undo. The first press turns it into "Remove for good" for five seconds.

## Icons

Lines of 1.6 px in a field of 24, from Lucide. Each has one meaning.

| Icon | Means | Icon | Means |
|---|---|---|---|
| glass | Search | sliders | Speed, quality, captions |
| stack with play | New | corners | Full screen |
| clock with arrow | History | arrow left | Back |
| wheel | Settings | arrow out of a box | Opens in the browser |
| closed eye | Not for me | arrow around 10 | Jump 10 s |

The four tools stand at the bottom right of every page, in this order. The one where he is, is bone. The way back stands at the bottom left.

## Screens

| Screen | Form |
|---|---|
| First page, "More like this" | The layout rule. A large upright window, such as a tablet, is always full, and a lit video opens over three quarters of the width. "More like this" has a line above it and a way back |
| A day with fewer than twelve | The same rule. The page ends where its videos end. One video alone has no cut |
| Endless mode | After the twelve the next page follows, without light (`layout/asleep.mjs`), 34 px lower. At the end one line |
| New, Search, a channel | `layout/shelf.mjs`: every video with its picture, all of one size. Twenty, then "More" |
| History, and in quiet mode New, Search and a channel too | `layout/list.mjs`: words wait, and one picture comes with the light. Twenty rows, then "More" |
| Settings ("Quiet mode" stands under "Endless mode", off at first), channels, refusals, import, first start, first night, damaged library | `layout/say.mjs`: what it is on the left, what he can do across the cut |
| Player | `layout/watch.mjs`. Nothing on the picture until a tap. Speeds from 0.5× to 2×, as far as the player goes. The strip shows true time: what was skipped stays dark in it |

"Not for me" on the first page: the picture goes out, the row closes, and "Undo" stands where Play was, until the light moves on.

### Which list uses which form

New, Search and channel pages show every video with its picture (D69). With "Quiet mode" on they show words, and one picture in the light. History is always words. An empty list looks the same in both forms: what is empty, and one sentence.

A list of pictures is no ranking. So all pictures that wait have the same size, two in a row at 486 px and four at 1280, and they are read from left to right.

**The first video is lit when the page opens.** The light says "you are here", not "this is the best". Without it the whole page is dim, the eye has no place to begin, and Enter and the arrow keys have nothing to act on. Quiet mode does the same, so the light stays on its video when he turns the switch. The cost: on a phone he sees six whole pictures at first, not eight. At 1280 px it is eight both ways. When he comes back to a list, the light is where he left it.

Under each title stands one quiet line, because here he looks for something:

| List | Quiet line | In the light |
|---|---|---|
| New | The channel. **The first video of a day says its day before that, in bone and Strong**: "**Yesterday** LastWeekTonight". So a new day shows where it begins, without a heading that would break the rows | Channel and day, "Following" with a check, Play, "Put away" |
| Search | Channel and age: "Spark, 2 years" | The same, Play, "Follow" or "Following" |
| A channel | Age | Age, Play. "Following" stands once, beside the name of the page |

- When the line is too long, the channel loses its end. Day and age stay.
- What is watched is dark, with its title in the quietest grey. What opens in the browser has the arrow after its title, and in the light the arrow on its plate and "Opens in the browser", which in New takes the place of "Following".
- "Put away" takes the video out of New. Its picture goes, "Put away" and "Undo" stand there until the light moves on, and the next video of that day says the day.
- "More" stands after the last row. A new sheet follows, and nothing above it moves. While there is more, only full rows are shown, and what is left over comes with the next twenty.
- The lengths to choose from are YouTube's own: "Under 3 min", "3 to 20 min", "Over 20 min".
- The filters and the line to type in are the same in both forms, and stay in place while the list rolls.

Lists of channels get a line to type in when they hold more than twenty. A row that was taken back or unfollowed stays, quiet, with "Undo", until he leaves the page.

## Words

Plain sentences. What it is, then what happens next. No blame, no apology, no exclamation mark.

The reason is always "Because you follow …", with the name that led to the video. For a followed channel it is "Because you follow it".

| `Trouble` | Where | Text | He can |
|---|---|---|---|
| `Offline` | Line above the page | No network. Videos play when it is back | |
| `NotAnswering` | Player | YouTube does not answer. It is down or very slow. The app tries again by itself | Open in the browser |
| `Refused` | Player | YouTube refuses at the moment. It is not about this video, and nothing is broken. The app tries again by itself at 19:24 | Open in the browser. Try once, one time for each pause |
| `Changed` | Player | YouTube changed something, and videos do not play. There is no repair yet. The app looks for one by itself, and videos play again as soon as it is there | Open in the browser |
| `NotFound` | Player | This video is gone. It was deleted, or made private | |
| `OnlyInBrowser` | Player, and the reason on the page | This video only plays in the browser. YouTube asks for an account here, and this app has none | Open in the browser |
| `DoesNotPlay` | Player | This video does not play here, and then why | Open in the browser |
| `HelperMissing` | Small line in the player | SponsorBlock does not answer, so nothing is skipped | |
| `LibraryRestored` | Line above the page | Your library was damaged. The copy from yesterday evening is in use | |
| All copies damaged | A page of its own | Your library cannot be read. All three copies are damaged | Open the folder. Begin again |
| `LibraryInUse` | A page of its own | Trochlea is open already. Only one of them may write to your library | |
| `LibraryNewer` | A page of its own | This library belongs to a newer Trochlea. This version cannot read it, and has not touched it | |
| `NoExport` | Import | This is not an export from YouTube. It holds no channels and no history | Choose another |
| `Disk` | Line above the page | The disk refuses, and then why. What you do now is not kept | |

The texts of the other pages are in the drawings.

## How it is checked

```sh
node tools/golden.mjs --check golden.json       # does the golden file come out of its own input. The same for golden-lists
node tools/try-lists.mjs                       # every light of the lists as pictures, from golden-lists.json
node tools/stand-in.mjs /tmp/day/material      # the invented day from /material
tools/prepare.py /tmp/day/material             # the four copies, faces and words
node tools/build.mjs /tmp/day/material /tmp/day
```

| Tool | Asks |
|---|---|
| `try.mjs`, `try-tall.mjs` | Is any lit picture cut, does anything stand across the cut, do the ranks hold, over all days and lights |
| `check.py` | Has every letter its room, measured on the drawing |
| `contrast.py` | Can every word be read on what lies behind it |
| `touch-test.py` | Does everything answer on 44 px |
| `tap-test.py`, `intent-test.py` | Does a second tap do no harm, and does the mouse reach Play |
| `move-test.py` | Do words stay on their row while the light moves |
| `open-test.py` | Does every page open, and does it stop rolling at its end |

## What is known to be weak

- At 360 x 780 empty places are up to 45 px higher than the picture beside them, and a page with a lit video is 1.8 windows long.
- At 640 x 800 it is 2.2 windows long.
- In a large upright window a place stays dark beside a lit picture, and under the words of number 2 and 3.
- On a waiting picture a face may still be cut where the page rests, and a word while another video is lit. Of 66 pictures with a face, 14 cut one at 486 x 1075 and 13 at 1280 x 800.
- The rule knows faces and words, but no arrows or other marks in a picture. Handwriting is not always found as words, so it may be cut.
- The movements were judged in still frames, not on a phone.

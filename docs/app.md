# The app: how the parts work together

This is the reference for the crate `app`: the program `trochlea`. It starts the parts, passes their messages, and does the night's work. It holds no rule of its own. What each part does stands in [contract.md](contract.md).

## The middle

One thread owns everything that a page knows. It takes a word, acts on it, and waits for the next one. It never waits for anything else, and neither does the screen.

| Work | Where it runs |
|---|---|
| A question to YouTube, a link, a repair, the import, the night | on a thread of its own |
| Everything that asks the library | one after the other on one thread, in the order in which he asked. So a page that is read after a deed knows of it |
| Pictures | two threads. The light goes first, then the page he opened last |
| The video | the player's own threads |

- **A part that breaks off** gives the trouble that fits it: `Changed` for a reader of YouTube, `Disk` for the library.
- **A part that hangs** gives `NotAnswering` after 45 s, and the library `Disk` after 15 s. The work goes on, and a late answer is still shown.
- **An answer to an older question is dropped.**
- What came from YouTube stays in memory for 30 minutes, so going back to a page asks nobody.

## The files

By the XDG rules, each in a folder `trochlea` that only he can read.

| Folder | File | Holds |
|---|---|---|
| data | `library.db` and its copies | What he did |
| data | `yt-dlp/` | The part that finds streams, and the pause after a refusal |
| state | `today.json` | The page of the day |
| state | `new.json` | The New page of the last night, and what the next night has to know |
| state | `night/` | The answers of a night that is not done yet |
| state | `tended.json` | The day on which yt-dlp was looked after |
| state | `timer.json` | Whether the app is woken at night, once somebody decided it |
| state | `restored.json` | The night found the library damaged, and he does not know it yet |
| state | `visitor.json` | The visitor id, and the pauses after a refusal |
| cache | `pictures/ID/` | The four copies of a picture. Only those of the page of the day and of New stay |
| cache | `watching/` | The moments of the video that is open. It goes when he leaves the video, and at the next start |
| the folder of the session | `trochlea-….sock` | The door, see below |

## The night's work

```
look for new videos    New can be shown
choose                 the set
prepare twelve         their pictures
today.json             the new page is there, in one step
new.json               what the next night starts from
night/ goes            the night is over
more pictures          for New, and for the next twelve in endless mode
yt-dlp                 a new version when there is one, and YouTube's player for the first lookup of the day
```

It may be killed anywhere. The next one goes on from there: every answer is in `night/`, every picture has a folder that appears in one step, and `new.json` changes only after `today.json`.

**When.** Once for each day, after four in the morning (D48).

| | It begins |
|---|---|
| The app is closed | when the device is charging. A systemd timer looks every half hour |
| The app is open, and he did nothing since four | when the device is charging |
| He opens the app, or presses anything | at once, on the battery too: he wants to see the new day |
| There was no night yet | right after the import, or a minute after his last new follow |

- **The timer** is switched on by the app itself, once: when there is a first channel to choose from. After that it is his. `trochlea night off`, or `systemctl --user disable --now trochlea-night.timer`, is final: the app never switches it on again. Without the package or without systemd there is no timer, and the work waits until he opens the app.
- **Whom he follows during the first night** counts too. That page stays all day, so the night chooses again before it is placed. The answers it has are not asked for again.
- A page that is ready while the app is open waits until he wants to see it. A new start of the app shows it.
- Off the cable, a night without a window stops, and goes on another time.
- After `Offline` it tries again after a minute, then after 2, 4, 8 and 15, and as soon as anything reaches the network. After `Refused` it waits for the end of the pause. After `Changed` it waits an hour, and yesterday's page stays.

## The door

Only one program can have the library. Whoever has it listens at a socket, and every other start knocks first.

| Who knocks | At a window | At the night's work |
|---|---|---|
| A window | It hands over its link and the token of the desktop, and ends. The first window comes to the front | The night ends at once. The window takes the library and goes on with the work |
| The night's work | It says that it is time, and ends | It ends |

The page of the day is shown before the library is open, so the app opens at once in any case. `LibraryInUse` is only told when somebody has the library for ten seconds and does not answer.

## Watching

1. The lookup goes first. The page of the video follows it, for captions and the strip. Without a visitor id the page goes first, because it brings one.
2. A video whose page already said that it does not play here is not looked up.
3. When it does not play, the app tries again by itself: at the end of the pause after `Refused`, after 5 s to a minute without a network, after half a minute to five when the server is down. "Try once" works once for each pause.
4. `Changed` looks for a new yt-dlp, at most every 30 minutes, and tries again when there is one.
5. While it plays, the app has a name on the session bus for media keys (MPRIS), and holds off sleep, so that the sound goes on with a dark screen.
6. When he goes to another page, the window pauses the video first. The app waits until the player has saved the place, and then answers with that page, so it knows the place already.
7. A video that he paused, left for a page, or opened in the browser never begins to play by itself. When the app tries it again, it gets ready and stands still until he presses Play.
8. "Open in the browser" is there for a video that only plays there, and for one that YouTube refuses or that does not play here. Everything else plays in the app.

## The desktop

| He wants | First | Otherwise |
|---|---|---|
| An address in the browser | the portal `OpenURI` | `xdg-open` |
| The folder of a file | `org.freedesktop.FileManager1` | `xdg-open` |
| To choose a file | the portal `FileChooser` | the page of the import says that this desktop has none |

The app first asks whether the portal is awake, for 3 s at most. Only then it hands over the address, so that no video opens twice. A program that it starts goes on without the app, and does not get the plugins of the package.

## Forgetting

`Forget` ends the video when it is open, and then goes through the parts in this order: `player`, `library`, what an undo would bring back, the night and the reasons of the page (`picks`), its picture, and `new.json`. A video that the page of the day or New offers stays there as an offer, with its picture. That says nothing about him (D11, D31).

## Starting it

| Command | Does |
|---|---|
| `trochlea` | Opens the window |
| `trochlea LINK` | Opens the link in it (D46) |
| `trochlea night` | The night's work without a window, when it is due |
| `trochlea night on`, `trochlea night off` | Lets the timer do that every night, or not any more |

A Linux desktop knows an app for a kind of address, such as `https`, and not for one website. So the package takes `youtube:` and `vnd.youtube:`, and never `https`: it would become the browser. For ordinary links the browser has to hand them over.

## The package

`nix build` makes it: the program, yt-dlp, QuickJS, Python, the plugins of GStreamer that the player names, a desktop entry, an icon, and `trochlea-night.timer`, which the app switches on.

The parts of GStreamer are copied out of their packages, with the libraries that they share (`packaging/media.nix`). Whole, they bring 900 MB, because a package counts as one.

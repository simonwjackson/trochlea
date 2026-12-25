# The contract between the parts

One owner: the coordinator. A change starts with an example that fails, and lands before the code that needs it.

The shared words are code: [`crates/core`](../crates/core). It has no network, no disk and no toolkit. Everything below uses its types.

## Who owns what

| Crate | Owner | Does | May use |
|---|---|---|---|
| `core` | coordinator | Shared words and the rules of a day | nothing of ours |
| `library` | library | What he did: followed, watched, stopped at, refused, swiped away, saved. Import, undo, settings | core |
| `youtube` | picks (player adds moments and captions) | Asks YouTube, reads the answers. One queue for all requests | core |
| `picks` | picks | Chooses the twelve and the rest of the day | core, library, youtube |
| `pictures` | picks | Finds faces and words, prepares the night copy and the lit copy | core |
| `layout` | picks | Twelve videos and a window give one page. Pure | core |
| `frame` | player | One frame of a video, and a painter that draws it without a copy | nothing of ours |
| `stream` | player | Finds a stream with yt-dlp, updates it, goes back when it fails | core |
| `player` | player | Plays, jumps, skips, keeps the place. Reads a stream in pieces | core, frame, stream, youtube, library |
| `screens` | screens | Everything seen and touched, in Slint | core, frame, layout, and the messages below |
| `app` | joiner | Starts the parts, passes messages, does the night's work | everything |

Nobody imports a crate that is not in the last column. A part that needs something new asks for a change here.

## How the parts work together

- **No async runtime.** Each part that waits has a thread of its own. Calls block, and `app` moves them off the screen's thread.
- **Screens send a command and get events back.** They never call another part. They show what the last event said.
- **Time and place come in from outside:** `now` as a `jiff::ZonedDateTime`, folders as paths, the network as a trait with one method. So every rule can be tested without a clock, a home folder or YouTube.
- **Errors are `Trouble`.** Nobody writes a sentence for the user outside `screens`.
- **A server that is down is `Trouble::NotAnswering`.** It is neither a missing network nor a change at YouTube: waiting helps, and an update does not.
- **Logs** go through `tracing`, without titles, names or ids above the level `debug`. Nothing is sent anywhere (R5).

## library

One SQLite file, `library.db`, in the data folder of the app, with two copies beside it. It has a version, and each new version brings its own step forward.

Every call below can meet a full disk or a damaged file. So each one gives `Result<_, Trouble>`, and the list shows only what is in it. All of them take `&self`, and several threads may share one `Library`.

```rust
Library::open(folder: &Path, now: Timestamp) -> Result<(Library, Option<Trouble>), Trouble>
Library::begin_again(folder: &Path, now) -> (Library, Option<PathBuf>)   // after Trouble::LibraryDamaged

// what he did
follow(&Channel, now) -> Undo            unfollow(&ChannelId) -> Undo
refuse_video(&Video, now) -> Undo        refuse_channel(&Channel, now) -> Undo
take_back(&Refusal) -> Undo              // he refuses it no longer
swipe_away(&VideoId) -> Undo             undo(Undo)
played_to(&Video, seconds: u32, now)     // 80 % makes it watched (D47)
do_not_skip(&VideoId, from_ms, to_ms)    // R3, after "Go back"
forget(&VideoId)                         // leaves no trace (D31)

// what the parts ask
followed() -> Vec<Followed { channel, since }>
is_watched(&VideoId) -> bool             place(&VideoId) -> Option<u32>
seen(&VideoId) -> Option<Seen>           // one video as the history has it, for the rows of other lists
is_refused(&VideoId, &ChannelId) -> bool is_swiped(&VideoId) -> bool
refused(page: u32) -> Page<Refused { refusal, at }>       // newest first, 20 at a time, from page 0
history(page: u32) -> Page<Seen>         // half-watched on top (D56), 20 at a time, from page 0
seeds(limit: u32) -> Vec<Seen>           // the latest watched, for the picks
kept_parts(&VideoId) -> Vec<(u32, u32)>
settings() -> Settings                   change(Setting)

import(files: &Path, now) -> Imported { channels, watched, left_out }
```

- What is saved survives a killed app and a full disk. A damaged file is replaced by the last good copy, and `open` says so.
- A second start gets `Trouble::LibraryInUse`. The app has one `Library`, also for the night's work.
- An `Undo` works once, and any time before the app closes. The screen shows it for a few seconds.
- It never stores what he ignored. No table holds picks that were shown.
- When every file is damaged, `open` gives `Trouble::LibraryDamaged` and touches nothing. `begin_again` then moves the files into a folder with the date beside them, and begins an empty library. The path it gives is that folder. It deletes nothing, and it never moves a library that opens: then the path is missing. The folder holds what he did, also what he deletes later, so the screen says where it is.
- A channel is followed, or refused, or neither. Doing one ends the other, and an `Undo` never leaves both.
- A `Refusal` is a channel with its name, or a video with its title and channel. `take_back` ends it and does nothing else: a channel is not followed by it.
- `Refused::at` is missing for what he refused before the library kept the time. Those come last, by name.
- A `Seen` from an export may have no channel, no length and no time.
- An export gives a channel at most one place in `seeds`, however many of its videos it holds.
- `played_to` writes to the disk. Call it about every ten seconds and when he stops, not with every `Playing`.

## youtube

[youtube.md](youtube.md) describes every request.

```rust
trait Net { fn send(&self, request: Request) -> Result<Answer, NetTrouble>; }

YouTube::new(net, clock, visitor_file)           for_the_night() -> YouTube
search(words, when, length, next) -> Listed      channel(&ChannelId, next) -> ChannelPage
new_videos(&ChannelId) -> Vec<Card>              finished_streams(&ChannelId) -> Vec<Card>
feed(&ChannelId) -> Vec<Card>                    newest_in_list(&ChannelId) -> Vec<Card>
stream_feed(&ChannelId) -> Vec<Signal>           // also what runs or is still to come
related(&VideoId, next) -> Listed                playlist(&ListId, next) -> Listed
playlist_with_name(&ListId, next) -> (Listed, Option<String>)            // the page of a link needs its name (D46)
video(&VideoId) -> Known { video, playable, chapters, moments, captions, related }
meaning(link) -> Meaning                         is_short(&VideoId) -> bool
parts_to_skip(&VideoId) -> Vec<Part>             // SponsorBlock, by hash prefix
usable_parts(&[Part], seconds) -> Vec<Part>      // joined, and only those of this cut of the video
thumbnail(&VideoId) -> Vec<u8>                   picture(address) -> Vec<u8>
captions(&CaptionTrack) -> Vec<CaptionLine>      captions_for(&[CaptionTrack], language) -> Option<&CaptionTrack>
turn_for_streams(&mut dyn FnMut())               visitor() -> Option<String>

Moments::read(description, seconds) -> Option<Moments>
moments.strip(count, height) -> Vec<Moment { at_ms, sheet }>        moment.area(size of the sheet)
```

- Every call gives `Result<_, Trouble>`, except `usable_parts`. All take `&self`, and a clone shares the queue.
- A `Card` is a `Video` with what a list adds: whether it surely plays or not, and between which moments it came out. A card says "2 weeks ago", which is a week long. Only the feed has the second, and the feed is down at times.
- `Listed` with no cards means that YouTube said there are none. Cards that cannot be read are `Trouble::Changed`.
- A next page that is too old is `Trouble::NotFound`: start again from page 1.
- `Known::moments` is as YouTube sent it, and `Moments::read` reads it. Each moment names its sheet and its place there. `picture` gets the sheet.
- yt-dlp is a program of its own that asks YouTube too. It runs inside `turn_for_streams`, so that nobody of this app asks beside it. It uses the visitor id that is kept here, and the first watch page brings one.
- All requests go through one queue: one at a time, 2 seconds apart, captions 20 seconds apart. What he waits for goes before the work of `for_the_night()`.
- A refusal stops that kind of request for 15 minutes for everybody, also after a new start of the app, and gives `Trouble::Refused`.
- Thumbnails and moments come from picture servers and need no queue, at most four at a time.

## picks

```rust
choose(&Night { day, now, reads, before }, &impl Past, &YouTube, progress: &Path) -> DailySet
look_for_new(&Night, &impl Past, &YouTube, progress: &Path) -> Tonight
new_page(before: &NewPage, &Tonight, &impl Past, now) -> NewPage                 // D43, D52
more_like_this(&VideoId, &Reads, &impl Past, &YouTube) -> Vec<Video>             // D54, at most twelve
forget(&VideoId, progress: &Path, Option<&mut DailySet>)                         // D31, after that of library
```

- Every call gives `Result<_, Trouble>`. `Past` is what the picks ask of the library, five questions, and `Library` answers them.
- `Reads::of_language("de_DE.UTF-8")` says which scripts he reads (D15). The app takes it from the system.
- D11, D12, D15, D16, D30, D43 and D49 are its rules. The same day, library and answers always give the same set, at whatever hour.
- `progress` is a folder for this night. It writes there after each step, so a killed night goes on where it stopped. The folder names videos he watched: the app deletes it when the page is in place.
- When he deletes a video from his history, call `forget` of `player`, then `forget` of `library`, and then `forget` of `picks`, also while a night runs. The last one cleans the folder of the night and the finished set, and may be called again. The app saves the set. A pick that he watched and deleted stays on the page: it is an offer, and the page stays the same all day (D11, D31).
- The feed of every followed channel is asked every night, so that a new video has its one chance the next morning (D30). That is one small request for each, up to 300 channels, with a limit of its own. More than 300 take turns.
- All other requests of a night are fewer than 150. A night takes about 5 minutes, and with 300 followed channels about 20.
- A night starts from up to 68 videos. With few channels it takes more videos of each, 40 together when they have so many, so that one followed channel is enough for twelve (D44).
- When feeds do not answer, up to 36 of their channels are asked for their lists, in turns, within the limit of the others. The log says how many.
- `Night::before` is the `NewPage` of the night before. The app keeps it as one file, and replaces it only when the set of the night is in place. Beside its cards it holds what the next night must know about streams: which followed channels never stream, and which streams are not over. Without it a night asks more and finds the same.
- When he watches a video or unfollows a channel, `new_page` with an empty `Tonight` gives the page as it is then, without anything about them. The app saves it.
- The feed of the streams of every followed channel is asked every night too, and of those that never stream once a week. A list is asked only when that feed shows something unknown, up to 44 a night within the limit of the others.
- Nobody followed and nothing watched gives `Trouble::NotFound`: there is nothing to start from (D44).
- `look_for_new` is the first step of `choose` and shares its progress, so the New page can be shown before the picks are ready.
- If YouTube refuses half-way, it finishes with what it has. Fewer than twelve is allowed, none is `Trouble`. `Trouble::Offline` ends it at once, and the next call goes on from there. `Trouble::Changed` means that yesterday's page is better.

## pictures and layout

```rust
Finder::new()                                     // loads two small models, once for a night
finder.prepare(picture: &Path, out: &Path) -> Known { size, faces, words, middle, own, matters }
finder.prepare_moment(picture: &Path, night_copy: &Path) -> MomentKnown { face, contrast, look }

Day::new(Vec<Shape>)                              // up to twelve videos, the best first
day.page(&Window) -> Option<Page>                 // up to 0.1 s, so not on the screen's thread
day.quick(&Window, last: Option<&Page>) -> Option<Page>   // some milliseconds, while a window changes its size
page.rest() -> &Stand                             // as he sees it first, the light on the best video
page.lit(video, Side) -> Option<&Stand>           // the light on another one, its words below or above
page.opens(before: &Stand, video, scroll, height) -> Option<Opening { side, scroll, beyond }>
page.asleep() -> &Asleep { length, rows, panels, cut }   // in endless mode, while the light is on another page

List::default()    list.add(Vec<Listed>)    list.change(at, Listed)      // New, Search and channel pages (D69)
list.shelf(&Window, goes_on: bool, last: Option<Shelf>) -> Shelf         // where everything waits
list.quick(&Window, goes_on) -> Shelf                                    // while a window changes its size
list.light(&mut Shelf, video, Side) -> Option<Lit { sheet, stand }>      // the light on one video
list.opens(&mut Shelf, before: &Lit, video, scroll, height) -> Option<(Lit, Opening)>
shelf.sheets() -> &[Sheet]    sheet.videos()    sheet.asleep()    shelf.tops(Option<&Lit>) -> Vec<f64>    shelf.length(Option<&Lit>)

crop(&Picture, (width, height), Leans { left, right }, lit: bool) -> Pictured   // one panel with nothing around it
shorten(title) -> &str    lines(text, n, wide) -> Option<Lines { lines, width }>
room(size) -> f64    CAP    DOWN    SLOPE    scale.plate()               // distances to letters, the lean, and how high Play is
```

- `prepare` writes `night.jpg`, `lit.jpg`, `gone.jpg` and `glow.jpg` into the folder `out`. All places are parts of `size`. `own` is where the picture lies without the margin that its words got. Few pictures have one: only an edge that is calm is continued.
- `layout` is a port of `docs/design/layout`, which the design guide owns, and gives the same pages. The guide's JavaScript wrote what its test compares with.
- A `Page` is plain data with every light in it, so a tap calculates nothing. A `Stand` gives every place in px: pictures, titles, the words in the light, and the cut.
- A picture need not fill its panel. `Pictured.inside` says that all of it is in sight and smaller than the panel, and the rest of the panel is black. That can be so in the light, and also while a picture waits: a word in a waiting picture is whole or gone, and where no crop keeps that and the main person, the picture is shown whole. Light and shade begin at the picture then, not at its panel.
- In a tall window the lit picture need not begin at `x` 0, nor be as wide as the page. On a tablet it takes three quarters of the width, at the edge of its own side of the cut. `x` and `width` of its panel say where, and its opening begins as a line there: from `x` to `x + width`, on top of its row. No other value is needed for that. The same is true for lists.
- A `Day` keeps what no window changes, so its second page is faster. It can go to another thread, but two threads need a clone each.
- `Shape` has the words as they are drawn: "Nothing more from ..." and "Undo" for a refused video, "Opens in the browser" for one that does. The layout only finds room for them.
- In endless mode every twelve videos are a `Day` of their own. One page has the light, and the others show `page.asleep`. All of its places begin at the top of that page.
- A list is made of sheets, 34 px apart, each with its own cut. Only the sheet with the light changes: a `Lit` has that sheet, and all others stay as `sheet.asleep` says, moved to `shelf.tops`. Places and numbers in a sheet begin at that sheet.
- With `goes_on` a list shows only full rows, so nothing moves when more videos come. Give the last `Shelf` back, and only the new sheets are worked out. After `change`, too.
- `Listed` is a `Shape` and what the quiet line under its title says: day, channel, age. The first video of a day says the day. In a list `refuse` is "Put away" or "Follow", or an empty text where nothing stands; the room is the same.
- `crop` is for a picture outside of a page, such as the one beside a list of words. `width` is that at half the height. A lit panel gets what the guide gives it there, and over the full width what a lit picture has on a phone. A waiting panel that does not touch the cut gets what it has on a page. At the cut it gets what it would have if the cut never moved, so on a page it may lie a little differently.
- `lines` breaks a text into just so many lines, the widest as narrow as it can be. It gives nothing when there are fewer words than lines. `wide` is mostly `measure`.
- The screens draw with the three font files of `layout` (`PAGE`, `PAGE_STRONG`, `PAGE_TIGHT`). Its widths are sums of letters without kerning. With kerning none of 251 real texts was wider, and some were up to 1.8 % narrower. All leaning lines use its `CUT`.

## stream and player

```rust
Streams::open(folder, Tools { python, quickjs, certificates }, Shipped, Outside { now, turn, visitor }) -> Streams
find(&VideoId) -> Stream { pictures, sound, found, expires }
find_by_hand(&VideoId) -> Stream                  // "try once more" after a refusal: once for each pause
find_again(&VideoId, &Stream) -> Stream           // the stream server refuses the addresses of this one
update(&GitHub, Daily | LookupsFail, trial: &VideoId) -> Updated     // checks, tries, keeps or goes back
prepare()                                         // reads YouTube's player in the night. Asks for no stream
go_back() -> Version

Player::new(Setup, sources, kept, Frames, tell) -> Player
player.open(Open { video, from_ms, skip, once_more })                player.send(Command)
player.forget(&VideoId)                           // D31, before that of library. It waits a moment
player.finish()                                   // waits until everything before it is done, and saved
```

- Every call of `Streams` gives `Result<_, Trouble>`. A `Stream` has all pictures, because another quality must not cost another lookup. It is kept in memory until its addresses end, and never on the disk (D31).
- After a refusal every lookup gives `Trouble::Refused` for 15 minutes, then for 30 and 60 when YouTube goes on refusing. This survives a new start of the app. No part of the app asks in another way.
- `Trouble::Changed` from a lookup means that yt-dlp finds nothing: call `update(.., LookupsFail, ..)` once, and `find` again.
- The player takes `Play`, `Pause`, `Jump { to_ms }`, `Speed`, `Quality { lines }`, `Captions(track or none)`, `GoBack`, `SoundOnly(bool)` and `Stop`. No call waits, except `forget` and `finish`.
- It sends `Opened { length_ms, lines, now }` when something new is on the screen, `Playing { at_ms }` once a second and after every change, `Paused { at_ms }`, `Waiting { at_ms }`, `WillSkip(parts)` once it knows them and after `GoBack`, `Skipped { from_ms, to_ms, kind }`, `Caption(text or none)` and `Ended`.
- `Trouble` ends the video, and `Play` tries again from the same place. `Without { what, why }` is one small line: the video goes on without skipping, without captions, without the other quality, or without being saved (R4).
- `sources` is `Web { streams, youtube }`, and `kept` is `InLibrary { library, clock }`. The player calls `played_to` every ten seconds and at every stop.
- A jump by hand into a part plays that part (R1). Only playing into it skips it.
- `Quality` and `Speed` stay for the next video. Captions are off for each new one (R7).

## frame

```rust
Frames::new(wake) -> Frames                       // `wake` asks the screen for a redraw, once until it has come
Painter::new(get_proc_address) -> Painter         // with the window's context current
painter.follow(&Frames)                           // takes the newest frame
painter.draw(window, Area, Turn)                  // under the items of the screen
```

- `screens` makes the one `Frames`, because only it can wake its window, and the app gives it to the player. Neither knows the other. The example `show` of `player` is the pattern.
- `follow` and `draw` belong into Slint's `BeforeRendering`, and `close` into `RenderingTeardown`. `screens` needs no `unsafe` for them.
- While a video plays, the window has to keep the screen on. That is the work of `screens`: the events say when.

## screens

```rust
Screens::new(Setup { now, ask }) -> Result<Screens, slint::PlatformError>
screens.teller() -> Teller                        // Clone and Send. teller.tell(Tell), from any thread
screens.frames() -> Frames                        // give it to the player: a new frame wakes this window
teller.to_the_front(token)                        // the window comes to the front, with the token of the desktop when there is one
screens.run()                                     // until he closes the window

enum Ask {                                        // what he asks for: one press gives one, or two when he leaves a video
    Show(Page), More(Page),                       // New, History, Search(Search), Channel(id), MoreLikeThis(id), Playlist,
                                                  // Settings, Followed, Refused
    Picture(VideoId),                             // the light is on a video whose picture is not there yet
    ShowToday, Watch(Video), Control(Control),
    Do(Deed), Undo(Deed),                         // Follow, Unfollow, Refuse, TakeBack, PutAway
    Forget(VideoId), Change(Setting),
    ChooseExport, BeginAgain, Open(Outside),      // the file chooser, the browser and the folder belong to the app
}

enum Tell {                                       // what a screen is told
    Around(Around), Today(Today),
    New(Listing), History(Listing), Found(Search, Listing), Channel { channel, follows, videos: Listing },
    MoreLikeThis { video, offers }, Link(Link), Playlist(Listing),
    Settings(SettingsNow), Followed(Result<Vec<FollowedChannel>, Trouble>), Refused { things, more },
    Import(Import), Library(Trouble), BeganAgain { folder },
    Follows(ChannelId, bool), Picture(VideoId, Picture),
    About(About), Playback(Playback),
    NotDone(Trouble),
}
```

The types stand in [`crates/screens/src/messages`](../crates/screens/src/messages), each with its reason.

- A `Tell` replaces the last one of its kind. Nothing has to be added up: a `Listing` holds the whole list as far as he went, also after "More".
- The app answers every `Show` at once, with `Listing::Looking` when the answer takes a moment. Without an answer the screen shows the name of the page and nothing else.
- The app tells `Around`, `Settings` and `Today` by itself, at the start and whenever they change. Every other page waits for its `Show`.
- An answer to an older search is dropped. `Found` names the search it belongs to.
- **No sentence is in a message.** The screens turn times, lengths, reasons and troubles into words. Times are moments, and `now` comes from outside.
- After a deed the app tells the page again as it is then. The screen keeps what he removed in its place, with "Undo", until he goes on (R2), and `Ask::Undo` names the same deed. The app keeps the `Undo` of the library for it.
- When he goes from a video to another page, `Control(Pause)` comes before the `Show` of that page, and the video waits at its place. When he comes back to a video that is no longer the open one, `Watch` comes again, and it goes on where he stopped (D47).
- `Link(Playlist)` opens the page of a playlist. More of it, and the same again after a deed, come with `Playlist`, which never moves him.
- A pick is `Waiting`, `Watched`, `Refused`, or `PutAway` when he swiped it off the New page. Such a pick stays dark on the first page and still plays, because he put away the news and not the video.
- A video from an export may have no channel. Then its channel has an empty name, and the screens show none and offer nothing that needs one.
- `Import::NoChooser` is for a desktop that opens no window to choose a file. It is no trouble with the disk.
- `Forget` cannot be undone (D31). The screen asks twice before it sends it.
- `NotDone` is for something that he pressed and that could not be saved. It becomes one small line.
- A `Picture` is a folder as `pictures` writes it, with what it found. A row or a pick without one is shown without a picture, and the light asks for it with `Ask::Picture`.
- `Control` and `Playback` have the names of `player`. The app translates, because the screens never import another part.
- `Tell::Library` is the end of everything else, until a new start. Only after `Trouble::LibraryDamaged` the screen offers `BeginAgain`, and `BeganAgain` then says where the damaged files are.

## The night's work

[app.md](app.md) says when it begins, which files it writes, and what happens when it is cut off.

Once after 04:00, in the background only while charging, and at once when he opens the app (D48): new videos of followed channels, then the picks, then their pictures, then the page. No stream is looked up at night, because its address ends after 6 hours. The result replaces yesterday's in one step.

## Tests

- No test uses the network. Answers come from `tests/material`, pictures from `material`.
- Every rule from the decisions has a test that names it, for example `d30_a_video_has_one_day_of_the_week`.
- `nix flake check` runs everything.

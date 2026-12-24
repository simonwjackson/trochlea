# YouTube: every request, and what comes back

This is the reference for the parts that talk to YouTube and SponsorBlock. Every statement was checked signed out against the real services on 2026-12-23, unless it says otherwise. The shapes are in [tests/material](../tests/material), with invented channels and titles.

YouTube has no promise behind any of this. Read [When YouTube changes something](#when-youtube-changes-something) before you write a reader.

## The short version

| The app needs | Ask | Pages of | Typical time | Size on the wire |
|---|---|---|---|---|
| Search, with date and length | `search` | 20 | 0.45 s | 56 kB |
| A channel and its videos | `browse` | 30 | 0.20 s | 40 kB |
| New videos of a channel | feed of its long videos | 15, no more | 0.20 s | 8 kB |
| Related videos | `next` | 20 | 0.69 s | 51 kB |
| One video: state, moments, captions, chapters, date | its watch page | – | 0.7 s | 340 kB |
| Moments | picture sheets | – | 0.15 s for each sheet | 25 to 70 kB |
| Captions | the address in the watch page | – | 0.07 s | 1 to 110 kB |
| What a link means | the link itself, else `navigation/resolve_url` | – | 0.07 s | 1 kB |
| Is it a Short? | `HEAD /shorts/ID` | – | 0.06 s for "no", 1.6 s for "yes" | 0 |
| Thumbnails | `i.ytimg.com` | – | 0.03 s | 8 to 190 kB |
| Parts to skip | SponsorBlock, by hash prefix | – | 0.5 s | 12 kB |
| The stream | yt-dlp | – | see [Streams](#streams-yt-dlp) | |

Times are medians of a few requests over one wired home connection. They are a guide, not a promise.

## How to ask

**Pace.** One request at a time. Leave at least 2 seconds between two requests, and at least 20 seconds between two captions. All parts of the app share one queue, so that the feeds, the picks and the player do not ask at the same time.

**The web endpoint.** `POST https://www.youtube.com/youtubei/v1/NAME?prettyPrint=false` with `Content-Type: application/json` and this body. No key and no cookie are needed.

```json
{ "context": { "client": { "clientName": "WEB", "clientVersion": "2.20261222.00.00", "hl": "en", "gl": "US" } }, "query": "..." }
```

- The current `clientVersion` is in `https://www.youtube.com/sw.js_data`. Read it once a day. A version three weeks old also worked.
- `hl` sets the language of every text in the answer, also of "2 weeks ago" and "Members only". **Always send `hl: en`**, whatever language the user has. Otherwise the readers below break. Whether YouTube then also translates the titles of foreign videos was not checked.
- `gl` sets the country.

**The visitor id.** The first page that a signed-out browser gets holds `"VISITOR_DATA":"..."`. A browser keeps it. Keep one per installation, and send it as `context.client.visitorData` and as the header `X-Goog-Visitor-Id`. Without it, `player` was refused at the first try. It is no protection against refusals. Never make a new one to get past one.

**Text comes in three shapes.** `{"content": "..."}`, `{"simpleText": "..."}`, and `{"runs": [{"text": "..."}, ...]}`, where the runs are joined. One helper reads all three.

**The next page.** An answer with more behind it holds a token. Send it as `{"continuation": TOKEN}` to the same endpoint, without the first question. Three traps:

1. The token of the list is the **last item of the list** that holds the cards. Sort buttons, menus and the "About" panel of a channel hold tokens of the same kind. On a channel page the last token in the file is the About panel.
2. The last item is `continuationItemRenderer` in most answers, and `continuationItemViewModel` in playlists.
3. A next page can be empty. Then the list is over.

**Errors.**

| What came | Meaning | What the app does |
|---|---|---|
| HTTP 200 with `alerts[].alertRenderer.type` = `ERROR` | The channel or playlist does not exist | Say so. This is not a failure of the reader |
| HTTP 400, `INVALID_ARGUMENT` | A broken token or parameter | Start again from page 1 |
| HTTP 404 | No such handle, feed or picture | Say so |
| HTTP 503 from the feeds | Their server is down | Use the other way for new videos, try the feed again later |
| HTTP 429, or a redirect to `/sorry/` | Too many requests | Stop this kind of request for 15 minutes, then go slower |
| HTTP 200 with `LOGIN_REQUIRED` and "confirm you’re not a bot" | YouTube refuses this visitor or address for now | The same: 15 minutes, then slower |
| HTTP 200 and no cards where cards must be | YouTube changed the shape | Report "YouTube changed", see below |

## Search

`search` with `{"query": TEXT, "params": FILTER}`.

`params` is a small message in base64. Build it from bytes:

```
12 LL  [08 DATE]  10 01  [18 LENGTH]        LL is the number of bytes that follow it
```

| Part | Values |
|---|---|
| `08` date | `02` today, `03` this week, `04` this month, `05` this year |
| `10 01` type | videos only. **Always send it** |
| `18` length | `04` under 3 minutes, `05` 3 to 20 minutes, `02` over 20 minutes |
| `08 03` in front of `12` | sorts by popularity |

Example: this year, over 20 minutes: `12 06 08 05 10 01 18 02` is `EgYIBRABGAI=`. The answer to a plain search lists every filter with its `params`, so the app can check its own table against YouTube's.

- With `10 01` a page has 20 videos and no Shorts. That fits the "20 at a time" of the product. Without it, half of the page was Shorts.
- The next page keeps the filters.
- All nine filters and combinations that were tried gave only videos that fit.
- Cards are `videoRenderer`: `videoId`, `title`, `ownerText` (name, and the channel id in `navigationEndpoint.browseEndpoint.browseId`), `lengthText`, `viewCountText` with the exact number, `publishedTimeText`, `badges`.
- YouTube corrects spelling by itself and says so in `showingResultsForRenderer`.
- Nothing found: `backgroundPromoRenderer` with "No results found", no cards and no token. A nonsense search without filters still gives 20 loosely related videos.
- At times a shelf of smaller cards stands between them, `gridVideoRenderer`. They have their length only on the picture, in `thumbnailOverlayTimeStatusRenderer`.
- A live stream has no `lengthText`, and its `viewCountText` says "536 watching".

## A channel

`browse` with `{"browseId": "UC...", "params": TAB}`.

| Tab | `params` |
|---|---|
| Videos | `EgZ2aWRlb3PyBgQKAjoA` |
| Live | `EgdzdHJlYW1z8gYECgJ6AA%3D%3D` |
| Shorts | `EgZzaG9ydHPyBgUKA5oBAA%3D%3D` (the app does not ask for it) |

- 30 cards for each page. The app shows 20 and keeps 10.
- The Videos tab has no Shorts and no streams, not even finished ones. Finished streams are only on the Live tab. It holds the same videos in the same order as the list `UULF` below (90 of 90).
- Name, handle, picture and description: `metadata.channelMetadataRenderer`. Subscribers: the header, `pageHeaderViewModel.metadata`.
- Sort: the chips "Latest", "Popular" and "Oldest" each hold a token.

Cards are `lockupViewModel`. YouTube uses the same card in playlists and beside a video.

| Field | Where |
|---|---|
| id | `contentId`, when `contentType` is `LOCKUP_CONTENT_TYPE_VIDEO` |
| title | `metadata.lockupMetadataViewModel.title` |
| length or state | `thumbnailBadgeViewModel.text`: "12:44", "LIVE" or "Upcoming" |
| channel, views, age | `metadataRows`, see below |
| "Members only", "New" | `badgeViewModel.badgeText` |

**Do not read the rows by position.** They differ from page to page:

| Page | Rows |
|---|---|
| Channel | `[views, age]` |
| Channel, a video of two channels | `["A and B"], [views, age]` |
| Channel, members only | `[age]`, without views |
| Playlist | `[channel], [views, age]` |
| Related | `[channel], ["14K", "2w ago"]`, short forms; a shared video says "A and 2 more" |
| Stream | `["100 watching"]`, `["12 waiting", "Scheduled for ..."]`, or an age that starts with "Streamed" |

Read the last row that has text. The part with "ago" or "Scheduled" is the time, and the other part is the number of views or viewers. A row before it is the channel. Prefer the channel id from the link of the channel's picture over the name.

## New videos of the channels he follows

Ask the feed of the channel's **long videos**. Its list id is `UULF` followed by the channel id without `UC`:

```
GET https://www.youtube.com/feeds/videos.xml?playlist_id=UULF...
```

- 15 entries, newest first: id, title, channel, `published` with the exact second, `updated`, views, the start of the description, a picture.
- **No Shorts, no streams and no members-only videos are in it.** The feed by `channel_id` mixes Shorts and streams in, and cannot tell them apart.
- There is no length. Take it from the Videos tab, and only for channels that have something new. That one request also brings members-only videos, with their badge.
- **Streams of a followed channel take two questions.** The feed with `UULV` names what is over, what runs and what is still to come in the same way, so it only tells that something is new. The list `VLUULV...` below says which is which, and how long it was. Ask for it only when the feed shows something unknown.
- `published` in that feed is the time of the announcement or of the start, and once the stream is over, the time of the recording. In the one case where the end was known too, that was 5 minutes after it. `updated` is the last change of the entry.
- A channel that never streamed has no such feed: 404, asked once. Whether some channel gives an empty feed instead is not known, so both mean the same.
- The feed is cached for 15 minutes (`Cache-Control: max-age=900`). Asking more often gives the same answer.
- A list that does not exist gives 404. What a channel without long videos gives was not checked.
- **The feed server fails at times.** In one evening it gave 503 for 15 of 16 requests over 43 minutes, and it had not come back when the checks ended. Three hours earlier it had answered every request. Search, channels and lists went on working. It is not known if this was for everybody or only for this address. Four and a half hours after the last failure it answered 11 of 11 requests again. When it fails, ask for the list `VLUULF...` below, and take the exact time of a new video from its watch page.

| List prefix | Holds |
|---|---|
| `UU` | everything |
| `UULF` | long videos |
| `UULV` | streams: coming, live and finished |
| `UUSH` | Shorts |
| `UUMO` | members-only videos |

These prefixes are not documented. As lists (`browse` with `VLUULF...`) they give 100 cards for each page, with length and rounded age.

**The age on a card is rounded** ("2 weeks ago"). The rule of 14 days needs the exact time from the feed.

One request for each channel means that 100 channels take at least 200 seconds. Do it in the nightly run.

## Related videos

`next` with `{"videoId": ID}`. The cards are in `contents.twoColumnWatchNextResults.secondaryResults`. The next page comes in `onResponseReceivedEndpoints`.

- 20 videos for each page, and there were at least 3 pages, without repeats.
- A Short may stand between them, as `reelShelfRenderer`. Skip it.
- Playlists use the same card with another `contentType`. Skip what is not `LOCKUP_CONTENT_TYPE_VIDEO`.
- A finished stream has an age that starts with "Streamed".
- The channel id is in the card.
- The same answer has the title, the exact day, the channel, its subscribers and the chapters of the video itself.
- An age-restricted video and a missing video give an answer without related videos.
- The home page of YouTube is empty when signed out. Related videos are the way to discover.

The watch page also holds 20 related videos. When the app reads the watch page anyway, it does not need `next`. The choice changes over time: two answers for one video, less than two hours apart, had 3 of 20 in common.

## One video

`GET https://www.youtube.com/watch?v=ID` gives everything about one video except addresses that play. Two objects are in the page:

- `var ytInitialPlayerResponse = {...}`: state, length, moments, captions, exact time of publishing.
- `var ytInitialData = {...}`: the answer of `next`.

Find the text `var ytInitialPlayerResponse = ` and read one JSON value from there. Do not search for the end with a pattern.

| Field | Where in the player answer |
|---|---|
| state | `playabilityStatus.status` and `.reason` |
| length | `videoDetails.lengthSeconds` |
| live, coming, was a stream | `videoDetails.isLive`, `.isUpcoming`, `.isLiveContent` |
| published | `microformat.playerMicroformatRenderer.publishDate` |
| start and end of a stream | `microformat...liveBroadcastDetails` |
| moments | `storyboards.playerStoryboardSpecRenderer.spec` |
| captions | `captions.playerCaptionsTracklistRenderer.captionTracks` |

The endpoint `player` gives the same things in 0.13 s and 15 to 35 kB when it is asked as the client `VISIONOS` with a visitor id. It has two costs: the largest moments are missing, and `player` is the only request that YouTube refused on this day. Use the watch page. It has no stream addresses, and those from `VISIONOS` can break off, see [Streams](#streams-yt-dlp).

Chapters are in `ytInitialData`, as `macroMarkersListItemRenderer`. Those of the creator have their second in `onTap.watchEndpoint.startTimeSeconds`. Those that YouTube made have it only in words, in `timeDescription` ("1:25"). The page holds the same list twice.

### What kind of video is it?

| Kind | On a card | In the player answer |
|---|---|---|
| Ordinary | length | `OK` |
| Short | `shortsLockupViewModel`; on some lists an ordinary card | no difference. Ask `HEAD /shorts/ID`: 200 is a Short, 303 is not, 404 does not exist |
| Live now | badge "LIVE", "watching" | `OK`, `isLive`, length 0 |
| Coming | badge "Upcoming", "waiting" | `LIVE_STREAM_OFFLINE`, `isUpcoming` |
| Finished stream | age starts with "Streamed" | `OK`, `isLiveContent` without `isLive`; `endTimestamp` |
| Age-restricted | nothing | `LOGIN_REQUIRED`, "Sign in to confirm your age" |
| Members only | badge "Members only" | `UNPLAYABLE`, "available to this channel's members" |
| Paid | not checked | `UNPLAYABLE`, "requires payment" |
| Not in this country | nothing | `UNPLAYABLE`, "not made this video available in your country" |
| Made for children | nothing | `UNPLAYABLE`, "not available", seen as `VISIONOS`. Whether yt-dlp finds the stream was not checked |
| Gone | – | `ERROR`, no `videoDetails` |
| Refused by YouTube | – | `LOGIN_REQUIRED`, "not a bot", **no `videoDetails`** |

"Age-restricted" and "refused" have the same status. Only the reason tells them apart, so send `hl: en`. A missing `videoDetails` with `LOGIN_REQUIRED` always meant "refused".

An age restriction shows only in the player answer. The nightly check of the picks therefore needs the watch page of each pick, to mark it "opens in the browser".

A length under 3 minutes does not prove a Short, and a Short can be up to 3 minutes long. The feed `UULF` and the Videos tab leave Shorts out by themselves, so the app needs the `HEAD` request only for a link.

## Moments

The moments are small pictures in sheets. The specification is one text:

```
ADDRESS|48#27#100#10#10#0#default#SIG|79#45#121#10#10#5000#M$M#SIG|159#90#121#5#5#5000#M$M#SIG|...
        width#height#pictures#columns#rows#milliseconds between two#name#signature
```

Address of a sheet: in ADDRESS replace `$L` with the number of the level, `$N` with the name, then `$M` with the number of the sheet, and add `&sigh=SIG`. The signature differs for each level.

| Level | Picture | On a sheet | Exists |
|---|---|---|---|
| 0 | 48 x 27 | 10 x 10 | always; 100 pictures over the whole video, no fixed step |
| 1 | 80 x 45 | 10 x 10 | all videos but one of 6 seconds |
| 2 | 160 x 90 | 5 x 5 | the same |
| 3 | **320 x 180** | 3 x 3 | in the watch page of 4 of 5 videos, not for a small old upload; `player` as `VISIONOS` leaves it out |

- The step is 1 second for a video of 100 s, 2 s for 2.5 minutes, 5 s for 10 minutes, and 10 s for 45 minutes and more.
- **Picture `i` shows second `i` x step, exactly.** Eight pictures of two videos were compared with the video.
- **Cut by the size of the sheet, not by the numbers.** The numbers can say 79 x 45 or 159 x 90 while the pictures on the sheet are 80 and 160 wide. The width of one picture is sheet width divided by columns.
- The last sheet has its full size and is black where no picture is.
- The number of pictures can be one too high, and that picture is black. Use picture `i` only if `i` x step is less than the length.
- A Short and a square video have narrow pictures: 50 x 90, 90 x 90.
- A very short video (6 s) has only level 0. A coming stream has none.
- A running stream has another shape, `playerLiveStoryboardSpecRenderer`. The app does not need it.
- Sheets may be kept for 6 hours.

A strip of ten moments from level 3 needs up to ten sheets, one request for each: at least 20 seconds at 2 seconds apart. From level 2 it needs 1 to 10 sheets. Take the sheets of the strip in the nightly run, or show level 2 first and level 3 when it comes.

## Captions

Each entry of `captionTracks` has `languageCode`, a name, `kind` (`asr` for machine captions, missing for captions by hand), `vssId` (`.en` by hand, `a.en` by machine) and `baseUrl`. Add `&fmt=json3` to `baseUrl`.

- `json3` is the easiest to read: `events[]` with `tStartMs`, `dDurationMs` and `segs[].utf8`. Machine captions have a time for each word (`tOffsetMs`) and events that hold only a line break (`aAppend`). Skip those. An event without `segs` only sets the window.
- `vtt` and `srv3` also work.
- Read the addresses from a fresh watch page. They expire after about 7 hours.
- **Machine captions exist in many languages for a video with AI dubs**, one for each dub. That was 20 languages beside English for some channels. Take the caption that fits the original sound.
- Ask for one track, and leave 20 seconds until the next. At 21 seconds apart, 6 of 6 worked. In an earlier test, 7 of 12 were refused with 429 at 3 seconds apart.
- About 150 automatic translations are offered (`translationLanguages`). The app does not use them.

## Links

Read the link first. Most links need no request.

| Link | Meaning |
|---|---|
| `youtube.com/watch?v=ID`, `youtu.be/ID`, `/live/ID`, `/embed/ID` | the video |
| `&t=75`, `?t=75s`, `t=1h2m3s` | start there |
| `/shorts/ID` | that one Short, as a normal video |
| `/channel/UC...` | the channel |
| `/playlist?list=ID` | the playlist: `browse` with `VL` + ID |
| `watch?v=ID&list=...` | the video |
| `/@handle`, `/c/NAME`, `/user/NAME`, `/NAME` | needs `navigation/resolve_url` |

`navigation/resolve_url` with `{"url": LINK}` gives `endpoint.browseEndpoint.browseId`, `endpoint.watchEndpoint` (with `startTimeSeconds`) or `endpoint.reelWatchEndpoint`. All 13 kinds of links that were tried worked. A handle that does not exist gives 404. `youtu.be` gives only a `urlEndpoint` with the long link, so read that one yourself.

`m.youtube.com` and `music.youtube.com` were not tried.

A playlist gives up to 100 cards for each page.

## Thumbnails

`https://i.ytimg.com/vi/ID/NAME.jpg`, or `/vi_webp/ID/NAME.webp`.

| Name | Size | Seen for |
|---|---|---|
| `default`, `1`, `2`, `3` | 120 x 90 | all three videos |
| `mqdefault` | 320 x 180, no bars | all three |
| `hqdefault` | 480 x 360, black bars above and below a wide picture | all three |
| `sddefault` | 640 x 480, black bars | the new video and the Short |
| `hq720`, `maxresdefault` | 1280 x 720 | the new video and the Short, not a video from 2005 |
| `hq1`, `hq2`, `hq3` | 480 x 360: three frames of the video | where it was tried |
| `oardefault` | 1080 x 1920 | the Short |

- Order to try for a large picture: `hq720`, then `hqdefault` without its bars, then `mqdefault`.
- A missing picture gives **404 with a grey picture of 120 x 90**. Look at the status, not at the picture.
- `webp` had 40 kB where `jpg` had 150 kB, at 1280 x 720.
- The three frames can stand in for a thumbnail that shouts.

## SponsorBlock

```
GET https://sponsor.ajay.app/api/skipSegments/PREFIX?categories=["sponsor","selfpromo","interaction","intro","outro","preview","hook"]&actionTypes=["skip"]
```

PREFIX is the first 4 characters of the SHA-256 of the video id, in hex. The service answers for every video with that prefix, about 130 of them, and never learns which one was meant. The app picks its own by `videoID`. Do not use a longer prefix: it says more about the user.

| In the product | Category |
|---|---|
| paid sponsors | `sponsor` |
| the creator's own ads | `selfpromo` |
| "like and subscribe" | `interaction` |
| long intros | `intro` |
| closing credits | `outro` |
| previews of the same video | `preview`, and `hook`, see below |
| not skipped | `filler` |

- `hook` is "narrated trailers for the upcoming video, greetings and goodbyes". The product decisions do not name it. We skip it, because a trailer is a preview, and "Go back" is one tap away. This is a choice of this document.
- Fields: `segment` (start and end in seconds), `category`, `votes`, `locked`, `videoDuration`, `UUID`.
- Parts can overlap. Join them before skipping.
- If `videoDuration` differs from the real length by more than a second or two, the video was changed after somebody marked it. Do not skip then. (This rule is our choice.)
- Nothing known: HTTP 404 with `[]`. That is normal.
- An unknown category is ignored without an error.
- The answer has an `ETag`. `If-None-Match` was tried once, and the whole answer came again.
- **Licence:** data and API are [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/). The app must name SponsorBlock with a link to https://sponsor.ajay.app, and must not be sold with it. The data does not become part of our source. A copy of the data would need the same licence.
- When the service is away, the video plays and one small line says so.

## The export from Google

Documented by Google for [YouTube](https://developers.google.com/data-portability/schema-reference/youtube) and [activity](https://developers.google.com/data-portability/schema-reference/my_activity), and by the readers of FreeTube, NewPipe and google_takeout_parser. **No real export was available to check this.**

The user gets it at https://takeout.google.com: only "YouTube and YouTube Music", there "history" and "subscriptions", with the history **as JSON**. HTML is the default.

| File in the zip | Holds |
|---|---|
| `Takeout/YouTube and YouTube Music/subscriptions/subscriptions.csv` | `Channel Id, Channel Url, Channel Title` |
| `Takeout/YouTube and YouTube Music/history/watch-history.json` or `.html` | everything he watched |

- **Folder, file and column names follow the language of the account** ("YouTube und YouTube Music/Verlauf"). Find the files by what is in them: a CSV whose first column has `UC` and 22 characters, and a JSON list whose entries have `titleUrl`. The three columns always keep their order.
- Channel names can hold commas and quotes. Use a real CSV reader. Take the channel by its id.
- A large export comes as several zips.

An entry of the history:

| Field | Use |
|---|---|
| `titleUrl` | `https://www.youtube.com/watch?v=ID`. The id is all the app needs |
| `title` | "Watched ..." in the language of the account. The word can also stand at the end |
| `subtitles[0]` | name and address of the channel; may be missing |
| `time` | UTC, in ISO form |
| `details` | "From Google Ads": an ad. Leave it out |
| `header` | "YouTube" or "YouTube Music" |

Leave out entries without `titleUrl` (removed videos), entries that are no video (`/post/`), ads, and `music.youtube.com`. An unknown field is no error.

The HTML file has one `div.outer-cell` for each entry, with the same links. Its times are written in the language and the time zone of the account, for example "Dec 3, 2026, 9:11:12 PM MST". The app should ask for JSON and say how. If it gets HTML, the ids are safe to read and the times are not.

## Streams: yt-dlp

yt-dlp finds the addresses of the video and of the sound. It is a part of its own: the app ships a start version, and the part updates itself without a new version of the app.

### What the part consists of

| Piece | Version tried | Size | Updated |
|---|---|---|---|
| yt-dlp, as the one file for all kinds of computer (`yt-dlp`, a zip of Python files) | 2026.12.12 | 3 MB | by itself |
| Its puzzle solver (`yt-dlp-ejs`) | 0.9.0 | inside yt-dlp | with yt-dlp |
| Python, from python-build-standalone | 3.13.18 | 27 MB (ARM), 32 MB (x86-64), packed | with the app |
| QuickJS-ng, one static program | 0.19.0 | 2.8 MB | with the app |

An AppImage with only these pieces has 32 MB on ARM and 36 MB on x86-64. After the first start, the unpacked yt-dlp takes 25 MB in the data folder.

Ship an own Python, also where the system has one. The official one-file program brings its own too, but it is slower to start and 14 times larger to update:

| Form | To download | Start on x86-64 | Start on ARM |
|---|---|---|---|
| Official program, one file | 41 MB | 0.77 s | 0.94 s |
| Official program, folder | 41 MB | 0.39 s | 0.52 s |
| The zip with an own Python | 3 MB | 0.50 s | 0.72 s |
| **The zip, unpacked and compiled once, with an own Python** | **3 MB** | **0.13 s** | **0.20 s** |

Median of 5 starts with `--version`, inside the Flatpak runtime, on servers that also did other work.

Start it as `python -I FOLDER --ignore-config --no-update ...`. Give Python the folder, not the file in it: with `-I` only the folder makes its modules visible. Set `SSL_CERT_FILE` to a list of certificates that the app ships, because a small system may have none.

On NixOS the shipped Python does not start. The Nix package gives the part Python from nixpkgs instead. The yt-dlp file and QuickJS stay the same.

### The JavaScript runtime is needed

YouTube protects the addresses with puzzles in JavaScript. Without a runtime, yt-dlp falls back to the client `visionos` without an error. **Those addresses can stop after about 1 MB with HTTP 403**, which looks like a video that breaks off in its first minute. For one visitor id they did that in 4 of 4 streams. For another, in the same hour and for the same video, 2 of 2 streams played on. Addresses from the television client (`tv_samsung`) gave a late piece in all 8 lookups that were tried.

yt-dlp starts only Deno by itself. For QuickJS say `--no-js-runtimes --js-runtimes quickjs:PATH`.

| Runtime | Size | The puzzle, whole player | With the prepared player |
|---|---|---|---|
| QuickJS-ng 0.19.0 | 2.8 MB | 6.7 to 9.0 s | 0.43 to 0.50 s |
| Deno 2.9.10 | 99 MB | 1.2 to 1.4 s | 0.34 to 0.39 s |

Measured on x86-64. Both need about 320 MB of memory for the whole player.

"Prepared player" is what the solver writes after it has read YouTube's player once: 4 MB, the same for every video, until YouTube brings out a new player. yt-dlp can keep it on the disk, but has that switched off (`EJSBaseJCP._ENABLE_PREPROCESSED_PLAYER_CACHE`). The app starts yt-dlp through a short start file of its own and switches it on there. Then QuickJS is good enough, and the package stays 97 MB smaller. If a later yt-dlp has no such switch, everything works and is slow. The nightly run prepares the player, so that nobody waits for it. The app must delete old prepared players itself.

### How long it takes

One lookup in a new process, on x86-64 over a wired home connection, with a kept visitor id. Two videos, one to two lookups for each row and video. The times on ARM were not measured against YouTube.

| How | Requests | Time | Plays to the end |
|---|---|---|---|
| Its own clients, QuickJS | 6 | 11.4 to 12.7 s | not tried |
| Its own clients, Deno | 6 | 3.7 to 5.4 s | yes |
| **Television client only, no watch page, prepared player, QuickJS** | **3** | **1.5 to 1.7 s** | **yes** |
| `visionos` only | 1 | 0.6 to 2.0 s | **no** |

The extractor arguments of the fast way:

```
youtube:player_client=tv_samsung;player_skip=webpage,initial_data;visitor_data=ID;skip=hls,dash,translated_subs
```

- It leaves out title, chapters, captions of dubs and the state. The app has those from the watch page.
- If the fast way gives no clear answer, ask once more with yt-dlp's own clients. A refusal, an age limit, a missing network or a server that is down is a clear answer.
- **yt-dlp goes on to another client by itself**, also after a refusal and where YouTube asks for an account. The start file ends it at the first refusal, and the arguments leave out the clients that go around an account (`-web_embedded,-web_creator,-android,-mweb,-ios_producer`).
- `Streams::prepare` reads the player of the television client and lets QuickJS solve one puzzle. That is two requests for no video: 7.5 s on x86-64, checked against the real YouTube.
- A process that stays alive saves only about 0.2 s. It is not worth its memory.
- For a video with many AI dubs, yt-dlp spends 1.2 s (x86-64) to write out about 23,000 addresses of translated captions, when it reads a watch page or asks `visionos`. The start file avoids that with `YoutubeIE._SUBTITLE_FORMATS = ("json3",)`.
- Print only what the app needs (`--print "%(requested_formats)j"`). The whole answer for a video with dubs has 11 MB.
- Addresses hold the public address of the network and end after 6 hours. Another network, for example from Wi-Fi to mobile, needs a new lookup. Addresses found at 04:00 are dead at 10:00. So the nightly run learns from the watch page whether a pick can play, and the lookup waits until he opens the app or looks at the pick.

### Which sound

A video with AI dubs has up to 21 sound tracks. The original has `language_preference` 10 and "original" in `format_note`. yt-dlp chooses it by itself when the app asks for `ba`. Never choose by `language` alone.

Formats whose `format_id` ends in `-sr` are enlarged by AI at YouTube ("AI-upscaled"), and `-drc` has levelled sound.

### Updating

Once a day, and at once when lookups fail:

1. Ask `https://github.com/yt-dlp/yt-dlp/releases/latest` without following the redirect. The new address ends in the version. One small request, and no GitHub interface with its limits.
2. The version must have three or four numbers and must be newer than the one in use. Do not go on otherwise, also not for a version that already failed here.
3. Get `SHA2-256SUMS` and `SHA2-256SUMS.sig`. Check the signature with the key in the app: `AC0C BBE6 848D 6A87 3464 AF4E 57CF 6593 3B5A 7581`, from yt-dlp's repository. The Rust crate `pgp` does this without any program of the system.
4. Get `yt-dlp` and compare its SHA-256 with the signed line.
5. Unpack it beside the version in use, and compile it once with `compileall`. Together with step 6 this took about 2 s on x86-64 and 3 to 4 s on ARM.
6. Start it with `--version`. It must start and name the version that was offered. The signature does not cover the version, so without this check an old, genuine release could be passed off as a new one.
7. Look up one video, and **read 16 kB at three quarters of each stream**. An address alone proves nothing, see above.
8. If this fails, look up the same video with the old version. If the old one plays, the new one is bad: delete it, remember it, and stay. If neither plays, the reason is YouTube or the network, and the new version is used.
9. Switch by renaming one small state file. Keep the version before, so that "go back" takes a moment.

yt-dlp's own `-U` is not enough for this. It compares checksums but no signature, it goes on when the list of checksums is missing, and it does not go back.

yt-dlp may raise the oldest Python it accepts. Then step 6 fails, the old version stays, and the app says that it needs an update itself.

Proved with a small static Rust program on ARM and x86-64. All cases ran inside the Flatpak runtime 25.08. The start version, the real update and the step back also ran as a real Flatpak, and as a real AppImage on Ubuntu 22.04 without Python, certificates or Nix. On NixOS they ran on ARM.

| Case | Result |
|---|---|
| Start version, with the right and with a wrong checksum | installed; refused |
| Real update 2026.12.06 to 2026.12.12 from GitHub, without a lookup | 2.2 to 2.6 s on x86-64, 4.4 to 5.4 s on ARM |
| Changed file, changed list, other key, no signature, half a file, not in the list, a version named `../../evil` | refused, the old version runs |
| An old release offered as new | refused at step 6 |
| New version does not start, hangs, or finds nothing | the old version stays; the bad one is not tried again |
| New version finds addresses that break off | the old version stays |
| Neither version finds a stream, or every stream breaks off | the new version is used |
| Killed at 12 random moments | a working version after each |

### When YouTube refuses

"Sign in to confirm you’re not a bot" came at 4 of 23 lookups in a little over two hours. Most were 25 seconds apart, and one refusal came after a pause of 25 minutes. Other people report the same since the middle of December 2026 ([yt-dlp 18300](https://github.com/yt-dlp/yt-dlp/issues/18300)), also in a private browser window. yt-dlp has no remedy. Later the same night three more lookups were refused, at 22:12, 23:49 and 05:26. With the last one of the evening that makes four in a row in nine hours, and nothing got through between them. **This is the largest risk to playback.** What starts it is not known. With a new visitor id 2 of 3 lookups were refused, and with the kept one 2 of 20; that is too few to be sure of a connection.

A refusal is not a fault of the version, so it must not start an update or a step back. Search, channels, related videos, watch pages and captions were never refused.

- Wait 15 minutes before the next lookup by the app itself, then 30 and 60 when it is refused again. A lookup that gets through ends this.
- When he pressed play: say that YouTube refuses at the moment, and offer the browser. One more try by hand is allowed.
- Never use another address, an account, or a new visitor id to get past it.
- Keep the number small. Look up what he is about to play, not all twelve picks in the night.

## When YouTube changes something

A change looks like an empty page, not like an error. So each reader says how much it understood.

1. **Find cards by their names, at any depth.** YouTube moves the same card to another place more often than it changes the card.
2. **Know both cards.** Search still uses `videoRenderer`; everything else already uses `lockupViewModel`. Each reader accepts both, because search may follow.
3. **Three results, never two.** "Found", "nothing there" (YouTube says so: an alert, or "No results found"), and "not understood". An answer without cards and without such a sentence is "not understood".
4. **A field that is missing is missing.** A video without views stays in the list. Only a video without an id is dropped.
5. **Keep the last good answer.** The New page and the channel pages show it with one small line.

| Request | How a change shows | What the app does |
|---|---|---|
| Search | no cards, no "No results found" | Say that search is broken today. Offer to open the search in the browser |
| Filters | results that do not fit | The length is on each card: sort out what does not fit |
| Channel page | no cards | Ask for the list `VLUULF...`, then the feed. Both give the same videos |
| Feed | 503, or 404 for a channel that had entries yesterday | Ask for the list `VLUULF...`, then the Videos tab. The time is then rounded |
| Related | no cards | Keep yesterday's picks and say so |
| Watch page | `ytInitialPlayerResponse` is missing | Ask `player` as `VISIONOS` with the visitor id. The video itself still plays through yt-dlp |
| Moments | the text has another number of parts | Show the plain time bar |
| Captions | 429 | Wait. Another shape: ask for `vtt` |
| Links | 404 for a handle that exists | Open the link in the browser |
| Is it a Short? | neither 200, 303 nor 404 | Treat it as a normal video |
| Thumbnails | 404 | The next name in the list |
| SponsorBlock | no answer | Play without skipping, one small line |
| Streams | yt-dlp fails | See [Streams](#streams-yt-dlp) |

What fits no row above goes into one message: what broke, whether a newer version exists, and a button that opens the page in the browser.

## No way without signing in

| What | What the app does |
|---|---|
| Age-restricted videos | Marked "opens in the browser" |
| Members-only and paid videos | The same |
| YouTube's own recommendations: the home page is empty | Related videos |
| His subscriptions, history and playlists | The export |
| Private videos | A plain message |

## Checking against the real YouTube

Automatic tests use [tests/material](../tests/material) and never the network. A check against YouTube is started by hand, asks one thing for each row of the first table, leaves the gaps named above, and stops at the first refusal.

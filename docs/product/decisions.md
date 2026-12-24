# Decisions

Each one gives the answer, the reason where it is not obvious, and what was turned down. Numbers are stable, so some are missing.

## General rules

Each rule settles a group of cases that no decision names.

- **R1. What you look for yourself is never hidden.** A channel marked "Not for me" still shows up in search.
- **R2. What you press by accident can be undone** for a few seconds: a swipe, "Not for me", an unfollow.
- **R3. What you correct is remembered.** After "Go back", that part of that video is not skipped again.
- **R4. When a helper is missing, the app carries on** and says so in one small line. This covers AI, SponsorBlock and DeArrow.
- **R5. The app never reports to its makers.** No crash reports and no usage counts.
- **R6. Every window size can do everything.** Only the arrangement changes.
- **R7. When you haven't asked, nothing happens.** A finished video stops and offers a replay. Captions stay off until you turn them on.
- **R8. AI gets a new job only by a decision here.**
- **R9. An extra feature needs a decision here,** even when it is off by default.

## Purpose

- **D2. Why it exists.** It must be native and it must be clean. Native means written in Rust, not a web page in a window. Clean means no endless scrolling, ads, Shorts or games, and no comments in the foreground.
- **D3. Who it is for.** Its author first, and anyone who wants it. There is no support promise.
- **D4. Where it must be good.** A phone in the hand, a desktop window beside work, and desktop fullscreen. One layout adapts to the space it has. Turned down: TV, gamepad, car.
- **D5. Which machines.** The first version runs on ARM Linux phones and on an ordinary x86-64 Linux desktop.
- **D6. No server.** Each machine is complete by itself, and nothing syncs between machines.
- **D7. Borders.** Podcasts, music, films and shows belong in other apps.
- **D9. Other places to get videos.** None. Turned down: PeerTube.
- **D59. Other systems.** Mac and Windows are "not now", and there is no plan for them.

## The first page and discovery

- **D11. The first page has 12 videos in total,** chosen from everything. Followed channels get no guaranteed place. The best 12 from followed and unknown channels stand together, one video per channel, with at least 4 from channels you do not follow. The 12 stay the same until the next set is ready. A video you watch or swipe away is not replaced. Turned down: new videos first, picks only, a page that refills.
- **D12. The rule for discovery.** Twelve a day, and then it ends. It never grows by itself, and nothing plays by itself. The set is a menu, and video length does not limit it. There is no button for more. Turned down: an extra set, a time budget, a fixed mix of lengths.
- **D13. Endless mode** is on by default, because most people expect it, and it can be turned off. The page starts with the same 12 and goes on as you scroll. "Not for me", the reason for each video and the day-of-the-week rule work there too. When the day's videos run out, one line says there is no more today.
- **D14. The one thing it must do best.** Each day it gives you a dozen videos worth your time, and then it is done. When two good ideas compete, this one wins.
- **D15. Where picks come from.** Four sources: videos related to what you watched and follow, topics you write down, channels that yours appear with, and what is popular in subjects you choose. The first version has related videos only. Topics come next, the other two later, one at a time. Never picked: live streams and their recordings, videos under 3 minutes, and titles in a script you do not read. The filters on length and script do not apply to followed channels. Every pick can say in plain words why it was chosen.
- **D16. What the app learns from.** Two things: videos you watched most of, and "Not for me". Turned down: learning from picks you ignored, and a button that teaches it your taste.
- **D19. When the set changes.** The first time you open the app after 04:00. Sets from missed days are gone.
- **D30. No repeats, with nothing stored.** A video from an unknown channel belongs to one day of the week, worked out from its id, and can only be offered on that day. A new video from a followed channel gets one chance, on the morning after it comes out. Turned down: remembering earlier sets.
- **D43. When a video is new.** If it came out after you followed the channel. It leaves the New page when you watch it, swipe it away, or after 14 days. After an import or a new follow, the last 14 days count as new, once.
- **D44. Someone who follows nobody.** The app asks for three topics. Until topics exist, it offers the import and search.
- **D49. Picks that cannot play without an account** stay in the set, marked "opens in the browser".
- **D50, D64. What a pick shows.** Every video shows its picture and a short title. The one in focus also shows its channel, length and reason, with play and "Not for me". A title is shortened by rule: at the first " | ", " - " or " (", and then to the space it has.
- **D52. The New page** lists the new videos of the last 14 days, newest first, 20 at a time.
- **D69. Lists show pictures.** New, Search and channel pages show every video with its picture. Quiet mode, a switch that is off at first, shows them as words instead, with one picture in the light. History is always words.
- **D54. Diving deeper.** From a video you can open its channel, or press "More like this" for 12 related videos, and then that page ends. Those 12 do not have the button, so one dive cannot turn into ten.

## Watching

- **D17. When a video ends,** the next one plays only if you queued it. Otherwise it stops. Turned down: autoplay in any form.
- **D25. The day YouTube breaks it.** A plain message says what broke and whether a fix exists. One button opens the video in the browser. The playback part updates itself. Turned down: trying other methods silently.
- **D40. Skipping parts of a video.** SponsorBlock comes first. Later, AI fills in the kinds that SponsorBlock has nothing for. Skipped: paid sponsors, the creator's own ads and "like and subscribe", long intros and closing credits, and previews of the same video. Not skipped: filler, such as side stories and jokes. The app skips by itself and shows a "Go back" button.
- **D45. No suggestions beside a video,** in any mode.
- **D46. YouTube links** open in Trochlea. A link to a Short plays that Short once, as a normal video. A link to a playlist opens as a plain list.
- **D47. Stopping halfway.** The video continues where you stopped. It counts as watched at 80%.
- **D63. The video fills the screen.** Controls appear over it after a tap, and cover as little as possible. The time control is a strip of real moments from the video.

## What it keeps

- **D10. Streaming only.** Nothing is saved on the device. Downloads are "not now".
- **D18. No notifications,** never.
- **D20. No account.** The app imports your channels and history from a YouTube export and never signs in. Using an account with an unofficial app can get that account banned.
- **D21. Settings for taste.** There are six: endless mode (on), quiet mode (off), comments (off), SponsorBlock (on), DeArrow (off), and how long Watch Later keeps a video (until removed).
- **D22. Refused completely.** Ads, Shorts and games, with no setting to bring them back.
- **D23. Comments** are opt-in, read-only, and closed until you open them.
- **D31. What the app stores.** What you did: followed, watched, saved, refused, swiped away, and where you stopped. Never what you ignored. It stays until you delete it, and then the app keeps no trace of it.
- **D32. Watch Later.** A setting chooses whether a video leaves by itself after 30 days or stays until you remove it.
- **D33. Search results and channel pages** show 20 videos at a time, with a "More" button.
- **D56. The history page** has half-watched videos on top, and you can delete from it.
- **D57. The import** brings channels and watch history. Every video in the export counts as watched. Playlists follow when playlists exist.
- **D58. Two people on one computer** each use their own login. There are no profiles in the app.

## AI, after the first version

- **D8. Four jobs:** three lines on whether a video is worth it, honest titles, chapters where there are none, and the parts to skip that nobody has marked. AI never chooses or orders the picks. Anything it writes is marked. Without AI, everything else works the same.
- **D38. One address** in the format that most AI tools share, entered by you. Only a video's title and captions are sent.
- **D39. When it works.** Ahead of time for the first page. For any other video, when you open it.
- **D41. Titles.** An honest title replaces the creator's. DeArrow's comes first, then AI's. The original is one tap away.
- **D42. One switch** for all four jobs.

## How it is made

- **D24. Playback.** yt-dlp finds the video stream, as a separate part that updates itself. The videos on the first page are prepared ahead of time.
- **D26, D61, D66. The look.** Its own brand, dark, with the content in front: one page, one cut, one light.
- **D27. Licence.** GPL-3.0-or-later.
- **D29. Toolkit.** Slint, unless video fails on the phone. Then GPUI.
- **D37. Publishing.** The source is open from the start. The first version comes as an AppImage and a Flatpak, for ARM and x86-64, marked "unfinished".
- **D48. Working while closed.** Once after 04:00, and only while charging, the app chooses the picks, checks that they play, and prepares them.
- **D62, D65. Less is more.** As few words as possible, and nothing so small that it means nothing.
- **D67. No unintentional tangents.** Text and other things are never crammed against an edge. Tension on purpose is welcome.

## The first version

Import of channels and history, follow and unfollow, the first page, endless mode, the New page, channel pages, "More like this", history, search, playback with speed, quality, captions, fullscreen, sound with the screen off and sponsor skipping, opening YouTube links, and the plain message when YouTube breaks.

Later: topics, AI, queue, playlists, Watch Later, chapters, picture in picture, comments, DeArrow, sleep timer, moving channels by file.

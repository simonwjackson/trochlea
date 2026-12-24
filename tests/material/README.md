# Test material

Answers of YouTube, SponsorBlock, Google's export and yt-dlp, **invented** in the shapes of the real ones. No channel, title, caption or picture here exists. The meaning of every field is in [docs/youtube.md](../../docs/youtube.md).

`index.json` lists each answer: `method`, `url`, `ask` (the body without `context`), `status`, `headers` and the file with the `body`. A test starts a small server that answers from this list, and the readers ask that server.

| Folder | Holds, and what it is good for |
|---|---|
| `search` | A filtered search of 20 and its second page; a search with Shorts and a live stream between the videos; nothing found |
| `channel` | 30 videos and the second page, with a members-only video that has no views, a video of two channels, and the token of the "About" panel, which is not the next page; streams that come, run and have ended; Shorts; a missing channel; a broken token |
| `playlist` | A short list, the upload list of a channel with its other kind of next page, a missing list |
| `feed` | The feed without Shorts, 15 entries; a missing one |
| `related` | 20 videos with short numbers ("14K", "2w ago"), a Short between them, chapters, the second page. The first twelve are the invented day of [material/day.json](../../material/day.json): the id `invday-s02_` belongs to `s02` there, and its thumbnail in `index.json` is that picture |
| `player` | One answer for each state of a video, and `refused`, which looks nearly like `age-restricted` |
| `captions` | By hand, by machine with a time for each word, and 429 |
| `links` | What links turn out to be; `is-a-short` and `is-no-short` have only a status |
| `sponsorblock` | By hash prefix: two videos, of which one is ours, with parts that overlap; nothing known |
| `storyboard` | The sheets of a video of 597 seconds. The specification says 121 pictures of 159 x 90. There are 120, and they are 160 wide. Each picture has its number at its foot as seven squares, white for 1, largest bit first |
| `thumbnail` | A wide picture, one with bars, and the grey picture that comes with 404 |
| `export` | Google's export with JSON and HTML, with an ad, a removed video, music and a post in it; and one from an account in another language |
| `yt-dlp` | `found.json` has two sound tracks, of which the second is the original; `errors.json` has its messages |

The pictures were drawn for this project and have its licence.

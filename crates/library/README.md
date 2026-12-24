# library

Keeps what he did, and never what he ignored. The calls are in [the contract](../../docs/contract.md), and [the decisions](../../docs/product/decisions.md) say why.

## Files

| File | Holds |
|---|---|
| `library.db` | Everything he did, in one SQLite file |
| `library-copy.db` | The same. Every save goes into both, one after the other |
| `library-day.db` | The same from up to a day ago. It helps when both others are damaged |
| `library.lock` | Nothing. The app that runs holds it |
| `damaged-2026-12-24/` | Only after he began again: the damaged files as they were |

- Every row carries a number worked out from the rest of the row, because SQLite does not notice a changed letter in a title. When the file and its copy are equal, only their structure is checked. When they differ, every row is checked, and the good one wins.
- What he deletes is wiped from all three files in the same call. `tests/trace.rs` looks at every byte that no row uses. What a disk keeps of old versions of a file is out of reach.
- A released step in `src/steps.rs` never changes. A new version adds a step. `tests/files` has a file that the code of version 1 wrote.

| Version | New in it | What older entries show |
|---|---|---|
| 1 | | |
| 2 | When he refused something | The name or title, and no time. They come last in the list, by name |

## Choices that no decision names

| Question | Choice | Reason |
|---|---|---|
| He refuses a channel that he follows | It is no longer followed. Following it later ends the refusal. `Undo` brings both back | Otherwise a channel is both, and every part has to know what that means |
| He takes a refusal back, and had followed the channel before | It is not followed | He said only that he refuses it no longer. The channel page has the button to follow it |
| He undoes an unfollow after he refused the channel | It is followed, and no longer refused | The last press counts, and a channel is never both |
| He undoes `take_back` after he deleted the video | The refusal is there again, with the title | He asked for it after he deleted the video |
| He opens a video by mistake | The first 10 seconds change nothing | Half-watched videos stand on top of the history, and it would fill with these |
| He stops in the last 10 seconds | The next time it starts from the beginning | At the end there is nothing to go on with |
| He watches a video again and stops halfway | It is on top of the history again, and still counts as watched | He wants to find it, and it is no pick (D47) |
| An export holds a video that he is in the middle of here | It counts as watched (D53) and keeps its place | Nothing that he did here is lost |
| An export holds a channel that he refused here | It stays refused | What he corrects is remembered |
| An export holds a channel that he unfollowed, or a video that he deleted | It comes back | No trace is kept of either (D31), so nobody can know |
| An export holds a video without a channel | It counts as watched and is no seed | It cannot be counted for its channel, and these videos are mostly gone |
| The words around a title ("Watched ...") | What nine of ten titles share is cut | There are too many languages for a list. In an export with a handful of videos it can cut too much |
| The times in an HTML export | They are missing. The order stays | They are in the language and time zone of the account, without saying which |
| Every file is damaged | `open` says so and touches nothing. `begin_again` moves the files into a folder with the date in UTC, and deletes nothing | Somebody may still save something |
| The disk fails to read every file | That is `Trouble::Disk`. `begin_again` moves nothing | The bytes may be fine, and tomorrow the disk may give them |
| He deletes a video after he began again | The damaged files in the folder may still name it | They are his to delete. The app cannot look into them, so the screen says where they are |

## Tests

`tests/harm.rs` and `tests/power.rs` need `strace`. They kill the program at a write, fill the disk, let reads fail, and build the disk as an empty battery can leave it.

| By hand | Does |
|---|---|
| `TROCHLEA_STEP=1 cargo test --release -p trochlea-library --test harm --test power -- --nocapture` | Harms every call, every single byte and every moment for a power cut. The checks take every 13th call and every 83rd byte |
| `TROCHLEA_ROUNDS=100000 cargo test --release -p trochlea-library --test trace` | Looks for leftovers in a file that grew and shrank for a long time |
| `cargo run --release -p trochlea-library --example speed` | Measures 50,000 imported entries |

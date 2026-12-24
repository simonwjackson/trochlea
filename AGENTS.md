# Rules for this repository

Trochlea is a native YouTube app for Linux. Its first page offers twelve videos a day, and then it ends.

Read [docs/product](docs/product) for what the app does and why, and [docs/design](docs/design) for how it looks and moves. A later decision wins over an earlier one. If neither answers a question, the answer is "not decided": write down the choice you made and the reason.

## This repository is public

- No personal data: no real viewing or listening data, no names of private machines, no private network addresses, no personal service addresses. That covers code, test data, screenshots, commit messages and branch names.
- No thumbnails, frames, captions or titles from YouTube. Test data uses own drawings or pictures with a free licence, and invented titles and channels.
- `scripts/leak-check` runs before every push. It reads its list of private words from the file named in `TROCHLEA_PRIVATE_WORDS`, which is never committed.
- Every bundled font, model and picture has its licence in `LICENSES/` and a line in `docs/third-party.md`. The licence must fit GPL-3.0-or-later.

## YouTube

- Never sign in, and never ask for an account.
- Ask slowly: one request at a time, and at most one caption request every 20 seconds.
- If YouTube refuses, wait and slow down. Never use another address or account to get around it.
- Automatic tests never use the network. Checks against the real YouTube are separate, slow, and started by hand.

## Code

- Rust. Source files stay under 1,500 lines, or 800 for Slint, Nix and shell. Functions stay under 150 lines. When a change would pass a limit, split first, in its own commit.
- Imports go one way: screens send commands, the core holds the data, adapters talk to YouTube, the disk and the system. The core knows nothing about the toolkit.
- State is a small set of named cases, never a bundle of flags. Errors have a name.
- Tests use real parts with settings, such as an in-memory store that can fail. Nothing is called Mock, Stub or Fake.
- Comments say why. A test comes with the feature, in the same commit.
- Conventional commits, one change each. Work in a worktree. Land on `main` by rebase and fast-forward.
- The contract between the parts is in `docs/contract.md`. It has one owner, and a change to it starts with an example that fails.

## Screens

- Use the tokens and parts of the design guide. A missing one is added there first.
- No unintentional tangents: the gap between visible letters and any edge is at least the height of their capitals, and never under 10 px. When room is short, pictures give way first.
- Nothing becomes unreachable at any window size.
- Nothing counts, nags, plays or grows by itself.

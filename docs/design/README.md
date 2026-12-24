# Design guide

**Being written.** The first page and watching are laid out and drawn. Colours, type, motion and the other screens follow.

One page, one cut, one light.

| Folder | What it holds |
| --- | --- |
| `layout/` | The one layout function. Pure: a day and a window give every position, size, crop and line of text. All drawings run it |
| `draw/` | Turns a layout into a page that a browser shows |
| `tools/` | Prepares the pictures, builds the pages, measures the finished drawings |
| `fonts/` | Asap, cut into the three files that the app uses |

```sh
node tools/stand-in.mjs /tmp/day/material      # the invented day from /material
tools/prepare.py /tmp/day/material             # night copies, faces and words
node tools/build.mjs /tmp/day/material /tmp/day
tools/check.py /tmp/day/material /tmp/day first-rest-450x995 --light
```

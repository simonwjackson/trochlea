# The layout rule, for the port

Pure functions: videos and a window go in, positions in px come out. Nothing is random and nothing is remembered.

```
page(videos, window)      -> rows, heights, where the cut runs, the crop of every waiting picture
stand(page, light, side)  -> one state: every panel, crop, title, the words, the cut
```

Port exactly first, with the same steps, and compare with `golden.json` (made by `tools/golden.mjs`; numbers are rounded to 0.01 px). Make it faster after that.

## Files, in the order to port

| File | Holds | Needs |
|---|---|---|
| `type.mjs` | Every size from the window, `CUT`, the room around letters | |
| `titles.mjs`, `letters.json` | The width of text, breaking lines, shortening | type |
| `crop.mjs` | Which part of a picture a panel shows | type |
| `slide.mjs` | A narrowed picture slides until the main person is whole, then no word is cut in the middle, then no other face is cut | crop |
| `words.mjs` | How title, reason, Play and "Not for me" stand in a width | titles |
| `page.mjs` | Rows, heights, the cut, and the crops that waiting pictures keep | all above |
| `stand.mjs` | The light in the wide form, and `opens`: which side a row opens to | page |
| `tall.mjs` | The light in the tall form, and `rolls`: how far the page rolls | page |
| `asleep.mjs` | A page without light, for endless mode | page |

Break lines with the widths in `letters.json`, not with those of the toolkit, or lines break differently from the golden file.

## The two forms

The **tall form** is for windows where the first video, over the full width and whole, takes at most half of the height. Else it is the **wide form**.

| | Tall | Wide |
|---|---|---|
| The first video | Alone, whole. The cut begins under it | Shares its row. The cut begins at the top |
| Rows under it | Each picture at least 170 px wide: pairs on a phone, one row of three at the end when the number is odd | Two or more in a row, never fewer than in the row above |
| The page | Longer than the window, and it rolls | All twelve at once where they fit |
| A lit video | Its picture opens above its row, over the full width. Its words stand where it waited | Its row opens by the same height for every video. The picture grows, the words stand under it, or over it when the light came from above |

Three tiers: number 1, numbers 2 to 4, and the rest. At rest no video is larger than one in a higher tier.

### Large upright windows

A tall window that is at least 800 px wide (`upright` in `page.mjs`), such as a tablet at 1232 x 1973, has the tall form with four differences, because the phone's rule would leave 40 % of it black there:

1. The page is seen at once. The first video keeps its full width, and the rows under it share all the height that is left (`fitUnder`). A picture is never higher than its width in an even row / 1.45, and never lower than that width / 2.75. A full day takes no rows that would leave the foot empty. With fewer than twelve videos the page may end before the window does.
2. At most three pictures stand in a row, and four only when no page with three fits (820 x 1180). If four do not fit either, with very large text, the phone's rule is used and the page rolls.
3. A lit picture is whole and stands above its row, as on a phone, but over three quarters of the width (`SHARE`) and at the edge of its own side of the cut (`opened`). So the first video stays in sight, and the light has dark ground to fall on. The first video itself keeps the full width.
4. Two more prices keep the light clear: 400 x ln(2.1 x waiting area / lit area) for a picture that would hardly grow, and 150 x ln(1.15 x height / width) for one that is higher than wide, each only above 0. The price for a cut off the middle does not count there. With fewer than twelve videos the empty part of the window costs 400, so pairs win over small rows of three.

Lists as pictures have at most three in a row in every tall window, and the same three quarters in the light.

## How a page is found

1. List every pattern of rows, and for each how many stand left of the cut.
2. Guess heights and the cut from the wanted areas, and drop patterns where one straight cut fits badly (more than 16 % of the width off).
3. Price each page, then move the cut, the heights and the upright edges by 24, 9, 6, 2 and 1 px for as long as that lowers the price.
4. Take the cheapest.

| Price | Value |
|---|---|
| A broken tier | 3600 / 3 for each of three states, times (0.05 + log of the excess) |
| A title that loses words | 2.6 times its step: 0, Tight 0.8, a whole sentence 3.5 or 4, "…" 14 |
| Each time the page doubles its length | 90 x log 2 |
| Not all twelve at once (wide) | 250 |
| The cut more than 8 % off the middle (wide, over 900 px) | 1500 for each further part of the width |
| A lit picture alone on its side that cannot be whole (wide) | 2.5 for each px that is missing |
| The crop of each picture | see below, at its narrowest and at its usual width |

In the tall form the words are chosen by what they leave empty: 3 for each px that an empty place is higher than the picture beside it, 0.25 for each px that the page gets longer, 0.9 for each px that the cut gives way.

## The crop search

**What it answers.** For a panel w wide and h high, with a leaning side left, right or nowhere: how large is the picture drawn, and where does it lie, so that faces and words are whole and have room, or are not there?

**What it knows of a picture.** Up to four faces (those at least 60 % as tall as the tallest), boxes around words, a grid of 32 x 18 with how much each part matters, and where the picture lies without its added margin. The grid is summed once, plain and squared, so that any rectangle costs four reads.

**What it tries.** Everything is counted in panel heights, so one search serves every panel of the same shape. The smallest picture covers the panel; the largest is 2.2 times that.

| Search | Zooms | Places across | Places down | Crops, at most |
|---|---|---|---|---|
| For the table | 17 | 19 | 11 | 3,553 |
| The last crop of a real panel | 25 | 25 | 15 | 9,375 |
| Then three closer looks around the best one, each finer (1, 0.3, 0.09) | 9 | 9 | 9 | 729 each |

**What it scores.** Lowest wins. These are the values in `PRICE`.

| It costs | Points |
|---|---|
| A cut first face | 13 x (outside twelfths of its outline) ^ 0.8. A second face 8, and 50 when it is left out |
| People, but nobody in sight | 260 |
| A face that cannot be whole and shows no eyes | up to 60 for each panel height that the eyes are off |
| A cut word | 44 x (0.6 + 8 x its height in the picture) |
| A word nearer than 10.5 px to an edge that we cut. Where the picture itself ends at the edge of the panel (within 0.002 of its height), nothing | 2.5 to 10 |
| Large letters with less room than they are high | up to 12 |
| An edge through something that stands out | 26 x how much, each side |
| The added margin in sight | 5 for each tenth, 45 in the light |
| What matters and is left out | 12 for all of it, 40 without a face. So no picture zooms into an empty part to be rid of a word |
| Top of a picture without a face | 14 for all of it, because of heads that nobody found |
| Size, middle, eye level | 0 to 3 each |

**Half words.** A word in a waiting picture is whole or gone. Where the best crop cuts one in the middle (`halved`), the search runs again with `strict`: a crop with half a word, or without the main person (more than one of the twelve points of the outline outside), only wins when there is no other. If there is none, the picture is shown whole and smaller on black (`small`): it stands on its title, away from the cut, and clear of the cut in every light, or if that leaves more than 45 % of the panel empty (`SPARE`), clear of it where it waits first. Only when even that is too small, a crop without the person and with whole words is taken. A small picture never slides, and sliding never cuts a word that was whole or gone.

**The light.** `lawful` tries the slots, the best first, and takes the first in which nobody and no word is cut, left out, or too near to an edge that we cut. When none is free of that, it takes the one that loses least. If that still loses somebody or more than a third of the words (`LOSS`), the picture is shown whole and smaller (`inside`): its corner touches the cut, and it is never higher than the highest slot. Then the light on the wall starts at the picture, not at its panel.

**The added margin** comes from `tools/prepare.py`, and only few pictures have one: 11 of 124 in seven days and the lists. `calm` allows it for an edge when

1. the part that is repeated (at least 2 % of the height), softened by 0.002 of the height, stays within `STEADY` = 10 levels of itself softened by 0.08 of the height, and
2. no line runs beside the edge: within 14 % of the way in, no step of more than `LINE` = 16 levels over 0.008 of the height along `FRAME` = 75 % of the edge.

Both blurs repeat the last value past the end. Of 218 edges that asked for room, the calm ones measured up to 8.2 and the next one 12.0.

In the light the losses count double. Letters under 6 px count 0.12.

**The table.** While pages are compared, no crop is needed, only its price. So each picture gets a table once for each leaning side: 36 shapes (0.78 to 6.4, each 6.2 % wider) x 12 heights (60 to 600 px). The heights share one search, because only the room around words depends on them. A price between two shapes is a straight line, but where they differ by 3 or more the worse one counts.

## Making it fast

Measured in JavaScript, the mean of seven days. "Again" is the same page with its tables ready.

| Window | First time | Again | Tables for a page |
|---|---|---|---|
| 486 x 1075 | 1.37 s | 0.21 s | 14 |
| 360 x 780 | 1.63 s | 0.31 s | 14 |
| 1280 x 800 | 5.8 s | 2.8 s | 34 |

1. **Make the tables at night.** They depend on the picture and the leaning side only, not on the window, the order or the light. That is 3 x 432 numbers for a picture. On a phone it saves 85 % of the time, and a turned or resized window needs no new table.
2. **Give up early.** Keep the order of the tests: size and margin, what matters, edges, faces, words. Stop a crop as soon as it costs more than the worst of the best so far.
3. **Keep last crops.** In the wide form one is searched for each slot of a lit picture. The slot often comes back while the heights settle: remember it by picture, width and height in whole px. In the tall form a lit picture is whole and needs no search.
4. **One thread for each picture.** Tables and last crops do not know each other.
5. `f32` is enough.

What may be left out, tried on 21 pages. A lit picture was never cut in any of them, and the titles stayed within two of each other.

| Left out | Time, 486 / 1280 | Waiting faces cut, 486 / 360 / 1280 (of 77) | Verdict |
|---|---|---|---|
| Nothing | 1.37 / 5.8 s | 11 / 29 / 11 | |
| Half of the zooms and places in the table | 0.58 / 3.0 s | 11 / 30 / 10 | Yes |
| The same, and half of them in the last crop | 0.40 / 1.9 s | 10 / 30 / 10 | **Yes, the best trade** |
| The third closer look as well | 0.34 / 1.4 s | 10 / 30 / 10 | Yes |
| Every second shape in the table | 0.86 / 3.1 s | 10 / 27 / 12 | Not needed |
| Every second height in the table | 1.37 / 5.3 s | 11 / 28 / 14 | No: it saves nothing |

With fewer steps a row or the cut moves by 9 px on average and 40 at most, and one page of 21 got other rows. So change the steps only after the port agrees with `golden.json`, and then make a new golden file from the changed JavaScript.

## Lists as pictures

`layout/shelf.mjs` is a small part on top of the rule, for New, Search and a channel. It has no search for a pattern: rows of the same height, one cut, and the light of the first page. The port needs these steps.

1. `across`: how many pictures stand in a row, from the width and the size of the text. The left side gets half of them, rounded down.
2. The height of a picture is `width / n / 1.9`. Under every title there is room for one more line (`D.under`, which `captions` and `captionBox` in `page.mjs` add. It is 0 on the first page).
3. A cut may cross 28 % of the window. Then the sheet ends, and the next one begins 34 px lower with a new cut. In the wide form a sheet also never holds more than one load of twenty, because its rows settle their heights together.
4. The form is tall when a picture over the full width takes at most half of the height, as on the first page. Tall: `wording` and `whole` from `tall.mjs`. The first row opens too, right under the head. Wide: `light` and `stand` from `stand.mjs`.
5. Only the sheet with the light is worked out for it. The others sleep (`asleep.mjs`).

In the wide form `light` searches a crop for every video of the sheet, twice. That took 2 to 3 s in Node for twenty videos. Work it out for the video that gets the light, or on several threads.

`golden-lists.json` holds New and Search with the invented day, at 486x1075, 1280x800, 1232x1973 and 1973x1232, for four lights. `tools/try-lists.mjs` tries every light at all sizes.

## What must hold

| Test, over all days, sizes and lights | Value |
|---|---|
| Lit pictures with a cut face or cut words | 0 |
| Play, "Not for me" or a title across the cut | 0 |
| A title shortened while its row has one line | 0 |
| Broken tiers at rest | 0 |
| The page rolls past its last title | 0 px |
| Waiting pictures that zoom | 0 |
| Words cut in the middle in waiting pictures, where the page rests | 0 |
| Words that do not begin and end where their place does | 0 |

A face counts as cut when a point of its outline lies more than 1.5 px outside. What the photograph itself cuts does not count.

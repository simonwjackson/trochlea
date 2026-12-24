// The tall form of the light, over all days and all lights. node try-tall.mjs MATERIAL [sizes] [-v]. A size may end in @1.5: the size of the text
// It ends with 1 when a promise is broken. Those come last, with the day and the video.
//   place    the words begin where their place begins, and end where it ends
//   hole     the height of an empty place in the row of the lit video, against the picture that waits beside it
//   larger   the area of the lit picture against the same picture waiting
//   still    how far a picture in the same row, or the cut beside it, moves sideways against the page without light
import { readFileSync } from 'node:fs'
import { page, tier, video } from '../layout/page.mjs'
import { stand } from '../layout/stand.mjs'
import { rolls } from '../layout/tall.mjs'
import { faults } from '../layout/crop.mjs'
import { CAP, CUT, room } from '../layout/type.mjs'
import { SIZES } from '../layout/sizes.mjs'
const root = process.argv[2], read = f => JSON.parse(readFileSync(`${root}/${f}`)), P = read('pictures.json'), DAYS = read('days.json').map(d => d.map(v => video(v, P[v.id]))), loud = process.argv.includes('-v')
const sizes = (process.argv[3] && !process.argv[3].startsWith('-') ? process.argv[3] : '486x1075,450x995,360x780,640x800,820x1180,486x1075@1.5,360x780@1.3,360x780@1.5,640x800@1.5,820x1180@1.5').split(','), broken = []
for (const s of sizes) { const a = { lit: 0, face: 0, word: 0, across: 0, edge: 0, near: 0, place: 0, holes: [], over: [], larger: [], length: [], gives: [], still: 0, titles: 0, any: new Set(), one: 0, waitFace: 0, wait: 0, rank: new Set(), roll: 0, rolled: 0, ms: 0, tight: 0 }
  for (let d = 0; d < 7; d++) { const t = performance.now(), [size, large] = s.split('@'), D = page(DAYS[d], { ...SIZES[size], ...(large && { large: +large }) }); a.ms += performance.now() - t; if (!D.alone) { console.log(s, 'is not tall'); break } const all = DAYS[d].map((_, i) => stand(D, i)), rest = all[0], notes = [], below = 1.5 * room(D.T.title.size)
    all.forEach((S, i) => { const p = S.panels[i], f = faults(DAYS[d][i].look, p.w, p.h, p.sl, p.sr, p.crop.W, p.crop.left, p.crop.top), w = S.words; a.lit++; if (f.faces) a.face++; if (f.words) a.word++; a.length.push(S.length / D.window)
      S.panels.forEach((q, j) => { if (!j || q.on) return; const e = faults(DAYS[d][j].look, q.w, q.h, q.sl, q.sr, q.crop.W, q.crop.left, q.crop.top); a.wait++; if (e.faces) a.waitFace++; if (q.title.step === 4) a.any.add(d * 12 + j); if (q.title.step > 1 && D.caps[q.row] < 2) a.one++; if (!i && q.title.step === 4) a.titles++ })
      S.panels.forEach(x => S.panels.forEach(y => { if (!x.on && !y.on && tier(x.i) < tier(y.i) && x.w * x.h < y.w * y.h * .995) a.rank.add(d + ',' + i) }))
      if (!i) return
      const r = S.row, h = D.heights[r], wait = S.place, mates = S.panels.filter(q => q.row === r && !q.on), c = S.cut.parts[r - 1], cut = y => c.x0 + CUT * (y - c.top), low = Math.max(w.plate.y + w.plate.h, w.no ? w.no.y + 6 : 0), next = r + 1 < D.rows.length ? S.rows[r + 1] : S.length
      const b = D.words[i], from_ = S.rows[r] + (b.up ?? 0), starts = Math.min(w.title.y, w.plate.y), ends = Math.max(w.plate.y + w.plate.h, w.facts.y + b.facts.h, w.no ? w.no.y + CAP * w.no.size / 2 : 0)
      a.larger.push(p.w * p.h / (rest.panels[i].w * rest.panels[i].h))
      // everything of the words: inside the page, on its own side of the cut, and clear of it
      const box = [[w.title.x, w.title.y], [w.facts.x, w.facts.y], ...w.plate.poly, ...(w.no ? [[w.no.x, w.no.y - 6], [w.no.x, w.no.y + 6], [w.no.x + w.no.w, w.no.y - 6]] : [])], gap = Math.min(...box.map(([x, y]) => (cut(y) - x) * S.dir)); if (gap < 0) { a.across++; notes.push(`across ${i + 1}`) } else if (gap < 10) { a.tight++; notes.push(`near the cut ${i + 1}: ${gap.toFixed(0)}`) }
      if (box.some(([x]) => x < D.T.pad - 1 || x > D.W - D.T.pad + 1)) { a.edge++; notes.push(`past the edge ${i + 1}`) } if (next - ends < 14) { a.near++; notes.push(`near the next row ${i + 1}: ${(next - ends).toFixed(0)}`) }
      if (Math.abs(starts - from_) > 1 || ends > S.rows[r] + b.h + 1) { a.place++; notes.push(`words out of their place ${i + 1}: ${(starts - from_).toFixed(0)} at the top, ${(ends - S.rows[r] - b.h).toFixed(0)} at the end`) }
      // the hole beside: from the last title of the others in the row (or from Play, where it stands under them) to the next row
      for (const q of mates) { const under = w.plate.x < q.x + q.w && w.plate.x + w.plate.w > q.x || w.no && w.no.x < q.x + q.w && w.no.x + w.no.w > q.x, from = q.y + q.h + D.T.title.size * 1.9 + (D.caps[r] - 1) * D.T.title.lead, hole = under ? Math.max(w.plate.y - from, next - low) : next - from; a.holes.push(hole / h); if (hole > h) { a.over.push(hole - h); notes.push(`hole ${i + 1}: ${hole.toFixed(0)} beside ${h.toFixed(0)}`) } }
      const own = h + 45 - (low - S.rows[r]); if (own > h) notes.push(`empty under its own words ${i + 1}: ${own.toFixed(0)}`)
      if (D.give[i]) a.gives.push(Math.abs(D.give[i])); a.still = Math.max(a.still, ...S.panels.filter(q => q.row <= r && !q.on && q.row).map(q => Math.max(Math.abs(q.x - rest.panels[q.i].x), Math.abs(q.x + q.w - rest.panels[q.i].x - rest.panels[q.i].w)) - Math.abs(D.give[i]) * (q.row === r)))
      all.forEach((B, j) => { if (j === i) return; for (const part of [0, .5, 1]) { const at = part * Math.max(0, B.length - D.window), y = B.rows[r]; if (y + h < at || y > at + D.window) continue; a.roll++; const o = rolls(B, S, at, D.window); if (Math.abs(o.moved) > 1) a.rolled++ } }) })
    broken.push(...notes.filter(t => /^(across|past|near the next|words out)/.test(t)).map(t => `${s} day ${d + 1}: ${t}`)); if (loud) console.log(s, 'day', d + 1, D.rows.map(r => `${r.k}|${r.n - r.k}`).join(' '), 'H', D.heights.map(Math.round).join(' '), 'more', D.more.map(Math.round).join(' '), 'ways', D.words.slice(1).map(b => b.kind[0] + (b.font === 'tight' ? 't' : '') + Math.round(b.h)).join(' '), notes.length ? '\n   ' + notes.join('; ') : '') }
  if (!a.lit) continue; if (a.face || a.word || a.one || a.rank.size || a.still > .5) broken.push(`${s}: lit pictures cut ${a.face + a.word}, titles shortened on one line ${a.one}, broken ranks ${a.rank.size}, sideways ${a.still.toFixed(1)}`)
  const top = v => v.length ? Math.max(...v) : 0, mean = v => v.reduce((x, y) => x + y, 0) / v.length
  console.log(`= ${s}: lit cut ${a.face} faces, ${a.word} words, of ${a.lit}; Play across the cut ${a.across}, past the edge ${a.edge}, nearer than 10 px to the cut ${a.tight}, to the next row ${a.near}, out of their place ${a.place}; holes higher than the picture beside them ${a.over.length} of ${a.holes.length} (by up to ${Math.round(top(a.over))} px, the highest ${top(a.holes).toFixed(2)} of it); lit larger than waiting x ${Math.min(...a.larger).toFixed(1)} to ${top(a.larger).toFixed(1)}; the cut gives way in ${a.gives.length}, up to ${Math.round(top(a.gives))} px; else sideways ${a.still.toFixed(1)}; length while lit ${mean(a.length).toFixed(2)} (max ${top(a.length).toFixed(2)}); "…" at rest ${a.titles}, in some light ${a.any.size}, on a single line ${a.one}; waiting with a cut face ${(a.waitFace / a.wait * 100).toFixed(0)} %; states with a broken rank ${a.rank.size}; the row stays where it is in ${a.roll - a.rolled} of ${a.roll}; ${Math.round(a.ms / 7)} ms\n`) }
console.log(broken.length ? `${broken.length} BROKEN\n  ${broken.join('\n  ')}` : 'every promise holds'); process.exit(broken.length ? 1 : 0)

// What the port of the lists must give back: node golden-lists.mjs MATERIAL OUT.json. As golden.mjs, for layout/shelf.mjs
// The rows are the twelve videos of the invented day. Their days and ages are made up here, and mean nothing.
import { readFileSync, writeFileSync } from 'node:fs'
import { look } from '../layout/crop.mjs'
import { listed, shelf, standShelf } from '../layout/shelf.mjs'
import { SIZES } from '../layout/sizes.mjs'
const [root, out] = process.argv.slice(2), read = f => JSON.parse(readFileSync(`${root}/${f}`)), P = read('pictures.json'), HEAD = 97, WHEN = { new: ['Today', 'Yesterday', 'Monday', '17 December'], search: ['2 days', '3 weeks', '4 months', '9 years'] }
const seen = new Set(), V = read('days.json').flat().filter(v => !seen.has(v.id) && seen.add(v.id)).slice(0, 12), rows = kind => V.map((v, i) => ({ id: v.id, title: v.title, by: v.channel, length: v.length, when: WHEN[kind][Math.floor(i / 3)], follows: kind === 'new' || i % 3 === 0 }))
const neat = v => JSON.parse(JSON.stringify(v, (_, x) => typeof x === 'number' ? Math.round(x * 100) / 100 : x)), panel = p => ({ i: p.i, row: p.row, x: p.x, y: p.y, w: p.w, h: p.h, sl: p.sl, sr: p.sr, on: !!p.on, crop: { W: p.crop.W, left: p.crop.left, top: p.crop.top }, title: { x: p.title.x, y: p.title.y, lines: p.title.lines, font: p.title.font, quiet: p.title.quiet } })
const one = (kind, size, more) => { const L = shelf(listed(kind, rows(kind), r => look(P[r.id])), SIZES[size], HEAD, more), s = i => (L.tall ? ['below'] : ['below', 'above']).map(side => { const c = standShelf(L, i, side); return { lit: i, side, length: c.length, words: c.words, cut: c.cut, panels: c.panels.map(panel) } })
  return { kind, size, head: HEAD, more, form: L.tall ? 'tall' : 'wide', shown: L.rows.length, sheets: L.sheets.map(q => ({ from: q.from, rows: q.D.rows, height: q.D.heights[0], cut: { x: q.D.c, at: q.D.mid } })), lights: [0, 1, 6, 11].flatMap(s) } }
writeFileSync(out, JSON.stringify(neat({ rows: { new: rows('new'), search: rows('search') }, pictures: Object.fromEntries(V.map(v => [v.id, P[v.id]])), lists: ['486x1075', '1280x800'].flatMap(s => [one('new', s, false), one('search', s, true)]) })) + '\n'); console.log(out, V.length, 'rows')

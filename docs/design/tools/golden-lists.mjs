// What the port of the lists must give back: node golden-lists.mjs MATERIAL OUT.json, or --check GOLDEN.json. As golden.mjs, for layout/shelf.mjs
// The rows are the twelve videos of the invented day. Their days and ages are made up here, and mean nothing.
import { readFileSync, writeFileSync } from 'node:fs'
import { look } from '../layout/crop.mjs'
import { listed, shelf, standShelf } from '../layout/shelf.mjs'
import { SIZES } from '../layout/sizes.mjs'
import { neat, verdict } from './golden.mjs'
const [root, out] = process.argv.slice(2), HEAD = 97, WHEN = { new: ['Today', 'Yesterday', 'Monday', '17 December'], search: ['2 days', '3 weeks', '4 months', '9 years'] }, read = f => JSON.parse(readFileSync(f))
const panel = p => ({ i: p.i, row: p.row, x: p.x, y: p.y, w: p.w, h: p.h, sl: p.sl, sr: p.sr, on: !!p.on, crop: { W: p.crop.W, left: p.crop.left, top: p.crop.top }, title: { x: p.title.x, y: p.title.y, lines: p.title.lines, font: p.title.font, quiet: p.title.quiet } })
function one({ rows, pictures }, kind, size, more) { const L = shelf(listed(kind, rows[kind], r => look(pictures[r.id])), SIZES[size], HEAD, more), s = i => (L.tall ? ['below'] : ['below', 'above']).map(side => { const c = standShelf(L, i, side); return { lit: i, side, length: c.length, words: c.words, cut: c.cut, panels: c.panels.map(panel) } })
  return { kind, size, head: HEAD, more, form: L.tall ? 'tall' : 'wide', shown: L.rows.length, sheets: L.sheets.map(q => ({ from: q.from, rows: q.D.rows, height: q.D.heights[0], cut: { x: q.D.c, at: q.D.mid } })), lights: [0, 1, 6, 11].flatMap(s) } }
const lists = input => neat(['486x1075', '1280x800', '1232x1973', '1973x1232'].flatMap(s => [one(input, 'new', s, false), one(input, 'search', s, true)]))
if (root === '--check') { const old = read(out); verdict(out, old.lists, lists(old)) }
const P = read(`${root}/pictures.json`), seen = new Set(), V = read(`${root}/days.json`).flat().filter(v => !seen.has(v.id) && seen.add(v.id)).slice(0, 12), rows = kind => V.map((v, i) => ({ id: v.id, title: v.title, by: v.channel, length: v.length, when: WHEN[kind][Math.floor(i / 3)], follows: kind === 'new' || i % 3 === 0 }))
const input = { rows: { new: rows('new'), search: rows('search') }, pictures: Object.fromEntries(V.map(v => [v.id, P[v.id]])) } // never rounded, as in golden.mjs
writeFileSync(out, JSON.stringify({ ...input, lists: lists(input) }) + '\n'); console.log(out, V.length, 'rows')

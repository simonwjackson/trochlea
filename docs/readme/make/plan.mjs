// The pages of the invented day that the README shows, from the design guide's own layout.   node plan.mjs GUIDE DAY OUT.json
// GUIDE = a copy of docs/design, DAY = the folder that stand-in.mjs and prepare.py filled
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
const [guide, day, out] = process.argv.slice(2), load = f => import(pathToFileURL(resolve(guide, f)))
const { page, video } = await load('layout/page.mjs'), { stand } = await load('layout/stand.mjs'), { CUT } = await load('layout/type.mjs'), { SIZES } = await load('layout/sizes.mjs'), { watch } = await load('layout/watch.mjs')
const read = f => JSON.parse(readFileSync(`${day}/${f}`)), pictures = read('pictures.json'), videos = read('days.json')[0], seen = videos.map(v => video(v, pictures[v.id])), W = read('chosen.json').watch
const line = c => c.parts ? { top: c.parts[0].top, x0: c.parts[0].x0, end: c.parts.at(-1).end } : { top: c.top, x0: c.x0, end: c.end }
const film = size => { const D = page(seen, SIZES[size]), S = stand(D, 0); return { ...SIZES[size], panels: S.panels, cut: line(S.cut) } }
const tap = (size, i) => { const D = page(seen, SIZES[size]), A = stand(D, 0), B = stand(D, i), top = SIZES[size].top ?? 0, q = A.panels[i]; return { ...SIZES[size], open: B.rows[B.row] - A.rows[B.row], row: top + A.rows[B.row], next: top + (A.rows[B.row + 1] ?? A.length), big: top + A.rows[B.row] - (B.rows[B.row] - B.panels[i].y), more: B.rows[B.row + 1] - B.rows[B.row] - (A.rows[B.row + 1] - A.rows[B.row]), finger: [q.x + q.w / 2, top + q.y + q.h / 2] } }
const skip = size => { const v = { ...W, ...W.states.noted }, S = watch(SIZES[size], v); return { ...SIZES[size], strip: S.strip, tab: S.tab, wide: S.wide, size: S.size, note: S.note, title: S.title, length: v.length, now: v.now, from: v.skipped.at(-1)[0], to: v.skipped.at(-1)[1] } }
writeFileSync(out, JSON.stringify({ cut: CUT, videos: videos.map(v => ({ ...v, ...pictures[v.id] })), wide: film('1280x800'), phone: film('486x860'), tap: tap('820x1180', 3), tapPhone: tap('486x1075', 3), skip: skip('1280x800'), skipPhone: skip('486x1075') }))

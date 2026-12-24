// Make the pages that are looked at. node build.mjs MATERIAL OUT [only]
import { mkdirSync, readFileSync, writeFileSync, copyFileSync, readdirSync } from 'node:fs'
import { page, video } from '../layout/page.mjs'
import { opens, stand } from '../layout/stand.mjs'
import { rolls } from '../layout/tall.mjs'
import { asleep } from '../layout/asleep.mjs'
import { CUT, SLOPE } from '../layout/type.mjs'
import { menu, moments, trouble, watch } from '../layout/watch.mjs'
import { list } from '../layout/list.mjs'
import { listed, shelf, standShelf } from '../layout/shelf.mjs'
import { look } from '../layout/crop.mjs'
import { say } from '../layout/say.mjs'
import { shorten } from '../layout/titles.mjs'
import { SIZES } from '../layout/sizes.mjs'
const [root, out, only = ''] = process.argv.slice(2), here = new URL('..', import.meta.url), read = f => JSON.parse(readFileSync(`${root}/${f}`)), part = f => readFileSync(new URL(`draw/${f}`, here), 'utf8')
const P = read('pictures.json'), DAYS = read('days.json'), chosen = read('chosen.json')
mkdirSync(`${out}/fonts`, { recursive: true }); for (const f of readdirSync(new URL('fonts/', here))) copyFileSync(new URL(`fonts/${f}`, here), `${out}/fonts/${f}`)
const html = (title, { w, h }, scripts, body, focus) => `<!doctype html>
<html lang="en"><meta charset="utf-8"><title>${title}</title>
<style>${part('base.css').replaceAll('FONTS', '../fonts')}
body, .view { width: ${w}px; height: ${h}px }</style>
<body><div class="view" id="view"></div>
<script>const CUT = ${CUT}, SLOPE = ${SLOPE} // the lean, from layout/type.mjs
${opens}
${rolls}
${[...scripts, 'focus.js'].map(part).join('\n').replaceAll('ROOT', '../material')}</script>
<script>const view = document.getElementById('view'); document.fonts.load('500 14px Page').then(() => { ${body}; requestAnimationFrame(() => keyboard(view, ${JSON.stringify(focus ?? null)})) })</script>
`
const save = (name, text) => { mkdirSync(`${out}/${name}`, { recursive: true }); writeFileSync(`${out}/${name}/page.html`, text) }
const J = v => JSON.stringify(v).replace(/</g, '\\u003c')
// ---- the first page: every state of it is worked out here, so the drawing holds no layout of its own
const round = v => typeof v === 'number' ? Math.round(v * 100) / 100 : v
const slim = S => ({ lit: S.lit, side: S.side, dir: S.dir, row: S.row, wait: S.wait, length: S.length, zone: S.zone, cut: S.cut, words: S.words, ...(S.tall && { rows: S.rows, place: S.place }), panels: S.panels.map(p => ({ row: p.row, x: p.x, y: p.y, w: p.w, h: p.h, sl: p.sl, sr: p.sr, crop: { W: p.crop.W, left: p.crop.left, top: p.crop.top }, title: { x: p.title.x, y: p.title.y, lines: p.title.lines, font: p.title.font } })) })
const compact = v => JSON.parse(JSON.stringify(v, (_, x) => round(x)))
for (const size of chosen.firstSizes ?? Object.keys(SIZES)) for (const [state, o] of Object.entries(chosen.first)) { if (o.sizes && !o.sizes.includes(size)) continue; const name = `first-${state}-${size}`, view = { ...SIZES[size], ...o.view, notice: !!o.notice }; if (!name.match(only)) continue
  const day = (o.videos ?? DAYS[o.day ?? chosen.day]).slice(0, o.count ?? 12).map((v, i) => video({ ...v, state: o.states?.[i + 1] }, P[v.id])), D = page(day, view), stands = day.map((_, i) => compact(D.alone ? { below: slim(stand(D, i)) } : { below: slim(stand(D, i, 'below')), above: slim(stand(D, i, 'above')) }))
  save(name, html(`First page, ${state}, ${size}`, view, ['parts.js', 'intent.js', 'page.js'], `window.first = firstPage(view, ${J(compact({ type: D.T, w: D.W, window: D.window, tall: D.alone, offline: o.offline }))}, ${J(day.map(v => ({ id: v.id, size: P[v.id].size, state: v.state })))}, ${J(stands)}, ${J({ start: (o.light ?? 1) - 1, scrolled: o.scrolled, notice: o.notice, back: o.back, last: o.last, after: next(o, view), here: o.here, no: o.no })})`, o.focus)); console.log(name) }
function next(o, view) { return o.after && compact(o.after.map(d => { const day = DAYS[d].map(v => video(v, P[v.id])), S = asleep(page(day, view)); return { day: day.map(v => ({ id: v.id, size: P[v.id].size })), page: { ...S, panels: S.panels.map(p => ({ x: p.x, y: p.y, w: p.w, h: p.h, sl: p.sl, sr: p.sr, crop: { W: p.crop.W, left: p.crop.left, top: p.crop.top }, title: { x: p.title.x, y: p.title.y, lines: p.title.lines, font: p.title.font } })) } } })) }
const V = chosen.watch, known = read('strip.json'), video_ = { ...V, now: V.now }
for (const [size, plain] of Object.entries(SIZES)) for (const [state, o] of Object.entries(V.states)) { const view = { ...plain, ...o.view }; const name = `watch-${state}-${size}`; if (!name.match(only)) continue; if (o.sizes && !o.sizes.includes(size)) continue
  const v = { ...video_, ...o }, S = watch(view, v); S.cells = moments(S, known, V.step, v.drag?.to ?? v.now, V.offset ?? 0, v.drag ? v.drag.moment : V.nowMoment)
  if (v.menu) S.menu = menu(S, v.menu); if (v.trouble) S.trouble = trouble(S, v)
  save(name, html(`Watching, ${state}, ${size}`, view, ['parts.js', 'watch.js'], `watching(view, ${J(S)}, ${J(v)}, ${J(o.as ?? state)})`, o.focus)); console.log(name) }

// ---- lists. Every row with a picture may stand in the light, so there is one layout for each of them
for (const [name_, o] of Object.entries(chosen.lists ?? {})) for (const size of o.sizes ?? chosen.sizes) { const name = `${name_}-${size}`; if (!name.match(only)) continue; const view = { ...SIZES[size], ...o.view }
  const rows = o.rows.map(r => ({ ...r, title: shorten(r.title), look: P[r.id] && look(P[r.id]) })), content = { ...o, rows }, stands = rows.map((r, i) => r.look && (i < 12) ? strip(list(view, content, i)) : null); if (!stands[o.lit ?? 0]) stands[-1] = list(view, content, -1)
  save(name, html(`${name_}, ${size}`, view, ['parts.js', 'intent.js', 'page.js', 'list.js'], `const S = ${J(stands)}${stands[-1] ? `; S[-1] = ${J(stands[-1])}` : ''}; window.first = listPage(view, S, ${J(rows.map(({ look, ...r }) => ({ ...r, size: P[r.id]?.size })))}, ${o.lit ?? 0}, ${J({ here: o.here, none: o.none, scrolled: o.scrolled })})`, o.focus)); console.log(name) }
function strip(v) { return v }

// ---- lists as pictures. The rows are those of the same list as words
for (const [name_, o] of Object.entries(chosen.shelves ?? {})) for (const size of o.sizes ?? chosen.sizes) { const name = `${name_}-${size}`; if (!name.match(only)) continue; const view = { ...SIZES[size], ...o.view }, words = chosen.lists[o.list], L = list(view, { head: o.head ?? words.head, rows: [] }, -1), rows = listed(o.list, words.rows.slice(0, o.count ?? 20).map((r, i) => ({ ...r, state: o.states?.[i + 1] })), r => look(P[r.id])), S = shelf(rows, view, L.head.bottom, words.more)
  rows.length = S.rows.length; const cut = c => ({ lit: c.lit, side: c.side, dir: c.dir, row: c.row, wait: c.wait, length: c.length, zone: c.zone, cut: c.cut, words: c.words, ...(S.tall && { rows: c.rows, place: c.place }), panels: c.panels.map(p => ({ row: p.row, x: p.x, y: p.y, w: p.w, h: p.h, sl: p.sl, sr: p.sr, crop: { W: p.crop.W, left: p.crop.left, top: p.crop.top }, title: { x: p.title.x, y: p.title.y, lines: p.title.lines, font: p.title.font, quiet: p.title.quiet } })) })
  const stands = rows.map((_, i) => compact(S.tall ? { below: cut(standShelf(S, i)) } : { below: cut(standShelf(S, i, 'below')), above: cut(standShelf(S, i, 'above')) }))
  save(name, html(`${name_}, ${size}`, view, ['parts.js', 'intent.js', 'page.js', 'list.js'], `window.first = firstPage(view, ${J(compact({ type: { ...S.T, top: L.head.bottom }, w: S.T.w, window: S.window, tall: S.tall, shelf: true }))}, ${J(rows.map(v => ({ id: v.id, size: P[v.id].size, state: v.state, no: v.no, follows: v.follows, away: v.out && true })))}, ${J(stands)}, ${J({ start: (o.light ?? 1) - 1, back: true, here: o.here ?? words.here, scrolled: o.scrolled, last: words.more ? { more: 'More' } : undefined, head: compact(L) })})`, o.focus)); console.log(name) }

// ---- pages of words
for (const [name_, o] of Object.entries(chosen.words ?? {})) for (const size of o.sizes ?? chosen.sizes) { const name = `${name_}-${size}`; if (!name.match(only)) continue; const view = { ...SIZES[size], ...o.view }
  save(name, html(`${name_}, ${size}`, view, ['parts.js', 'intent.js', 'page.js', 'say.js'], `sayPage(view, ${J(compact(say(view, o)))}, ${J({ here: o.here, back: o.back ?? true, bare: o.bare })})`, o.focus)); console.log(name) }

// Make the pages that are looked at. node build.mjs MATERIAL OUT [only]
import { mkdirSync, readFileSync, writeFileSync, copyFileSync, readdirSync } from 'node:fs'
import { page, video } from '../layout/page.mjs'
import { words } from '../layout/words.mjs'
import { moments, watch } from '../layout/watch.mjs'
import { list } from '../layout/list.mjs'
import { look } from '../layout/crop.mjs'
import { shorten } from '../layout/titles.mjs'
import { SIZES } from '../layout/sizes.mjs'
const [root, out, only = ''] = process.argv.slice(2), here = new URL('..', import.meta.url), read = f => JSON.parse(readFileSync(`${root}/${f}`)), part = f => readFileSync(new URL(`draw/${f}`, here), 'utf8')
const P = read('pictures.json'), DAYS = read('days.json'), chosen = read('chosen.json')
mkdirSync(`${out}/fonts`, { recursive: true }); for (const f of readdirSync(new URL('fonts/', here))) copyFileSync(new URL(`fonts/${f}`, here), `${out}/fonts/${f}`)
const html = (title, { w, h }, scripts, body) => `<!doctype html>
<html lang="en"><meta charset="utf-8"><title>${title}</title>
<style>${part('base.css').replaceAll('FONTS', '../fonts')}
body, .view { width: ${w}px; height: ${h}px }</style>
<body><div class="view" id="view"></div>
<script>${scripts.map(part).join('\n').replaceAll('ROOT', '../material')}</script>
<script>const view = document.getElementById('view'); document.fonts.load('500 14px Page').then(() => { ${body} })</script>
`
const save = (name, text) => { mkdirSync(`${out}/${name}`, { recursive: true }); writeFileSync(`${out}/${name}/page.html`, text) }
const J = v => JSON.stringify(v).replace(/</g, '\\u003c')
for (const [size, view] of Object.entries(SIZES)) for (const [state, o] of Object.entries(chosen.first)) { const name = `first-${state}-${size}`; if (!name.match(only)) continue
  const day = DAYS[o.day ?? chosen.day].map((v, i) => ({ ...video(v, P[v.id]), state: o.states?.[i + 1] })), lay = page(day, view), says = day.map((v, i) => words(v, lay, i))
  save(name, html(`First page, ${state}, ${size}`, view, ['parts.js', 'page.js'], `window.first = firstPage(view, ${J(lay)}, ${J(day.map(v => ({ id: v.id, size: P[v.id].size, channel: v.channel, length: v.length, why: v.why, state: v.state })))}, ${J(says)}, ${J({ start: (o.light ?? 1) - 1, scrolled: o.scrolled })})`)); console.log(name) }
const V = chosen.watch, known = read('strip.json'), video_ = { ...V, now: V.now }
for (const [size, view] of Object.entries(SIZES)) for (const [state, o] of Object.entries(V.states)) { const name = `watch-${state}-${size}`; if (!name.match(only)) continue; if (o.sizes && !o.sizes.includes(size)) continue
  const v = { ...video_, ...o }, S = watch(view, v); S.cells = moments(S, known, V.step)
  save(name, html(`Watching, ${state}, ${size}`, view, ['parts.js', 'watch.js'], `watching(view, ${J(S)}, ${J(v)}, ${J(o.as ?? state)})`)); console.log(name) }

// ---- lists. Every row with a picture may stand in the light, so there is one layout for each of them
for (const [name_, o] of Object.entries(chosen.lists ?? {})) for (const size of o.sizes ?? chosen.sizes) { const name = `${name_}-${size}`; if (!name.match(only)) continue; const view = SIZES[size]
  const rows = o.rows.map(r => ({ ...r, title: shorten(r.title), look: P[r.id] && look(P[r.id]) })), content = { ...o, rows }, stands = rows.map((r, i) => r.look && (i < 12) ? strip(list(view, content, i)) : null); if (!stands.some(Boolean)) stands[-1] = list(view, content, -1)
  save(name, html(`${name_}, ${size}`, view, ['parts.js', 'list.js'], `const S = ${J(stands)}${stands[-1] ? `; S[-1] = ${J(stands[-1])}` : ''}; window.first = listPage(view, S, ${J(rows.map(({ look, ...r }) => ({ ...r, size: P[r.id]?.size })))}, ${o.lit ?? 0})`)); console.log(name) }
function strip(v) { return v }

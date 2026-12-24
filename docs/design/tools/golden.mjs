// What the port must give back: node golden.mjs MATERIAL OUT.json [day] [sizes]. A size may end in @1.5: the text size that the system asks for
// For each size: what goes in (titles, texts, and what pictures.json knows), the page, and every light, rounded to a hundredth of a px.
// Take the invented day, never a real one, for a file that goes into the repository.
import { readFileSync, writeFileSync } from 'node:fs'
import { page, video } from '../layout/page.mjs'
import { stand } from '../layout/stand.mjs'
import { SIZES } from '../layout/sizes.mjs'
const [root, out, day = '0', sizes = '486x1075,360x780,1280x800,486x1075@1.5'] = process.argv.slice(2), read = f => JSON.parse(readFileSync(`${root}/${f}`)), P = read('pictures.json'), D = read('days.json')[+day].slice(0, 12), neat = v => JSON.parse(JSON.stringify(v, (_, x) => typeof x === 'number' ? Math.round(x * 100) / 100 : x))
const panel = p => ({ i: p.i, row: p.row, x: p.x, y: p.y, w: p.w, h: p.h, sl: p.sl, sr: p.sr, on: !!p.on, crop: { W: p.crop.W, left: p.crop.left, top: p.crop.top }, title: { x: p.title.x, y: p.title.y, lines: p.title.lines, font: p.title.font } })
const gold = Object.fromEntries(sizes.split(',').map(s => { const [size, large] = s.split('@'), window = { ...SIZES[size], ...(large && { large: +large }) }, V = D.map(v => video(v, P[v.id])), q = page(V, window); return [s, { window, form: q.alone ? 'tall' : 'wide', rows: q.rows, heights: q.heights, cut: { x: q.c, at: q.mid }, walls: q.walls, lines: q.caps, lights: D.flatMap((_, i) => (q.alone ? ['below'] : ['below', 'above']).map(side => { const S = stand(q, i, side); return { light: i, side, length: S.length, panels: S.panels.map(panel), words: S.words, cut: S.cut } })) }] }))
writeFileSync(out, JSON.stringify(neat({ videos: D.map(v => ({ ...v, picture: P[v.id] })), sizes: gold })) + '\n'); console.log(out, Object.keys(gold).join(', '))

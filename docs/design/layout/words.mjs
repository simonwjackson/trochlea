// The words of the video in the light: what it is on the left, what he can do on the right. Every line is placed by its capitals.
import { CAP, CUT, UP, clamp, room as clearance } from './type.mjs'
import { lines, measure } from './titles.mjs'

export function words(video, page, i) {
  const v = video.state === 'refused' ? { ...video, length: 'Undo', channel: `Nothing more from ${video.channel}`, why: '' } : video.state === 'browser' ? { ...video, why: 'Opens in the browser' } : video.why ? video : { ...video, why: '' }
  const T = page.type, w = page.w, q = page.panels[i], { size: fact } = T.fact, plateText = (T.beside ? 17 : 16) * Math.min(T.large, 1.25) * (T.step > 1 ? 1 + (T.step - 1) * .16 : 1)
  const tri = .75 * plateText, inner = T.beside ? 20 : 19, time = measure(v.length, plateText, 'strong')
  const plate = { w: Math.ceil(Math.max(T.beside ? 0 : 108, time + tri + 8 + 2 * inner + T.words.plate * CUT * (T.beside ? .5 : .5))), h: T.words.plate, text: plateText, tri }
  const eye = Math.round(1.35 * fact), no = { w: eye + 9 + measure('Not for me', fact, 'text'), h: T.touch, eye }
  const acts = T.beside ? plate.w + 22 + no.w : plate.w, apart = T.beside ? 30 : 16, most = w - 2 * T.pad - acts - apart
  // the size steps down before a word is lost; the ellipsis is the last way out
  const steps = T.beside ? [[1, 1], [.82, 1], [.66, 2], [.66, 2, 'cut']] : [[1, 2], [.945, 2], [.89, 2], [.8, 3], [.8, 3, 'cut']]
  let title
  for (const [k, n, cut] of steps) { const size = T.focus.size * k, lead = T.focus.lead * (T.beside && n > 1 ? k * .95 : k), wide = t => measure(t, size, 'strong'); let text = v.short
    for (let c = 1; c <= n && !title; c++) { const l = lines(text, c, wide); if (l && l[1] <= most) title = { lines: l[0], w: l[1], size, lead } }
    while (cut && !title) { text = text.replace(/…$/, '').split(' ').slice(0, -1).join(' ').replace(/[\s,:;&.]+$/, '') + '…'; const l = lines(text, n, wide); if (l && l[1] <= most) title = { lines: l[0], w: l[1], size, lead } }
    if (title) break }
  // a title in fewer or smaller lines than its place holds stays near its picture, and the facts follow it
  const place = CAP * T.focus.size + (T.words.lines - 1) * T.focus.lead, tall = CAP * title.size + (title.lines.length - 1) * title.lead
  const shift = T.beside ? Math.max(-6, (place - tall) / 2) : 0
  const channel = measure(v.channel, fact, 'text'), why = measure(v.why, fact, 'text'), gap = v.why ? .9 * fact : 0, both = channel + gap + why, foot = q.x + (q.sl ? CUT * q.h / 2 : 0) + T.pad
  const x = T.beside ? clamp(T.pad, foot, w - T.pad - acts - apart - Math.max(title.w, Math.min(both, most))) : T.pad, right = T.beside ? x + Math.max(title.w, Math.min(both, most)) + apart : w - T.pad - plate.w
  const facts = T.words.facts + (T.beside ? 0 : tall - place), room = (T.beside ? right - apart : w - T.pad - (title.lines.length > 1 ? no.w : plate.w) - 16) - x
  const under = T.beside || x + Math.min(both, room) < right - apart ? 0 : T.words.top + place / 2 + plate.h / 2 + clearance(fact) + (UP - CAP) * fact + 1.5 // facts that reach under the plate keep their distance from it
  const middle = T.beside ? T.words.top + (T.words.facts + CAP * fact - T.words.top) / 2 : T.words.top + place / 2
  return { x, say: { channel: v.channel, why: v.why, plate: v.length, no: video.state !== 'refused' }, title: { ...title, y: T.words.top + shift }, facts: { y: Math.max(facts, under), size: fact, gap, channel: Math.min(channel, room - gap - why) + 1 },
    plate: { ...plate, x: right, y: Math.round(middle - plate.h / 2) }, no: { ...no, x: T.beside ? right + plate.w + 22 : w - T.pad - no.w, y: Math.round((T.beside ? middle : T.words.facts + CAP * fact / 2 + Math.max(0, tall - place)) - no.h / 2) } } }

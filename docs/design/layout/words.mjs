// The words of the video in the light. The cut parts them: what the video is stands on the side of its picture, what he can do stands
// across the cut. So Play is always found in the same way: at the cut, level with the title.
import { CAP, CUT, DOWN, clamp, room } from './type.mjs'
import { lines, measure } from './titles.mjs'

export function words(video, D, S) {
  const T = D.type, v = said(video), lit = S.panels[S.lit], left = S.dir > 0, half = T.cut / 2, fact = T.fact.size, clear = room(T.focus.size) + 1, line = y => D.c + S.dir * D.swing + CUT * (y - D.H / 2)
  const A = T.words, tall = A.facts + CAP * fact - A.top, y0 = S.zone.y + (S.side === 'below' ? A.top : T.open - A.top - tall - DOWN * fact) // nearer to its own picture than to anything else
  const yEnd = y0 + tall, from = left ? T.pad : line(y0) + half + clear, to = left ? line(yEnd) - half - clear : D.W - T.pad, foot = lit.sl ? line(lit.y + lit.h) + half : lit.x
  const title = headline(v.short.replace('\u00a0↗', ''), to - from, T), shut = v.state === 'refused' ? Math.round(1.3 * fact) + 8 : 0, channel = shut + measure(v.channel, fact), why = v.why ? measure(v.why, fact) : 0, gap = v.why ? .85 * fact : 0, wide = Math.max(title.w, Math.min(channel + gap + why, to - from)), x = clamp(from, foot + (left && lit.x === 0 ? T.pad : lit.sl ? clear : T.pad), Math.max(from, to - wide))
  const block = CAP * title.size + (title.lines.length - 1) * title.lead, between = A.facts - A.top - CAP * T.focus.size - (A.lines - 1) * T.focus.lead, up = S.side === 'below' ? 0 : tall - block - between - CAP * fact // fewer lines, or more, end at the same distance from the picture
  const ty = y0 + up, fy = ty + block + between
  // Whose it is and why he sees it share one line. When they do not fit, the reason takes a line of its own, and there the name in it
  // gives way. "Because" always stays: without it the reason reads like a statement about the channel beside it.
  const own = why > 0 && channel + gap + why > to - x, text_ = own ? fitted(v.why, to - x, fact) : v.why, up2 = own && S.side === 'above' ? T.fact.lead : 0
  return { refused: v.state === 'refused', title: { ...title, x, y: ty - up2 }, facts: { x, y: fy - up2, size: fact, channel: { text: v.channel, w: Math.min(channel, to - x) }, why: text_, whyX: own ? x : x + channel + gap, whyY: fy - up2 + (own ? T.fact.lead : 0) }, ...actions(v, D, S, line, left, y0, tall) } }

// A refused video: its picture is out, Undo stands where Play stood, and the one step further is offered where the facts were
const said = v => v.state === 'refused' ? { ...v, act: 'Undo', mark: '', channel: `Nothing more from ${v.channel}`, why: '' } : v.state === 'browser' ? { ...v, act: v.length, mark: 'away', why: 'Opens in the browser' } : v.fresh ? { ...v, act: v.length, channel: `New from ${v.channel}`, why: '' } : { ...v, act: v.length }
const fitted = (t, w, size) => { if (measure(t, size) <= w) return t; while (t && measure(t + '…', size) > w) t = t.slice(0, -1).trimEnd(); return t + '…' }

// The title in as large a type as its side of the cut allows; the size steps down before a word is lost
function headline(text, width, T) { const n = T.words.lines, steps = n === 1 ? [[1, 1], [.84, 1], [.68, 2]] : [[1, 2], [.93, 2], [.86, 2], [.76, 3]]
  for (const [k, most] of steps) for (let m = 1; m <= most; m++) { const l = lines(text, m, t => measure(t, T.focus.size * k, 'strong')); if (l && l[1] <= width) return { lines: l[0], w: l[1], size: T.focus.size * k, lead: T.focus.lead * (n === 1 && m > 1 ? k * .97 : k) } }
  const k = steps.at(-1)[0], most = steps.at(-1)[1]; let t = text; while (t.includes(' ')) { t = t.replace(/…$/, '').split(' ').slice(0, -1).join(' ').replace(/[\s,:;&.]+$/, '') + '…'; const l = lines(t, most, s => measure(s, T.focus.size * k, 'strong')); if (l && l[1] <= width) return { lines: l[0], w: l[1], size: T.focus.size * k, lead: T.focus.lead * k } }
  return { lines: [t], w: width, size: T.focus.size * k, lead: T.focus.lead * k } }

// Play is a piece of the page: its inner side is the cut. "Not for me" is the quietest thing here and stands farther out, or under it
function actions(v, D, S, line, left, y0, tall) { const T = D.type, half = T.cut / 2, size = (T.beside ? 17 : 16) * Math.min(T.large, 1.25) * (T.step > 1 ? 1 + (T.step - 1) * .16 : 1), tri = .75 * size, h = T.words.plate, fact = T.fact.size
  const w = Math.ceil(Math.max(112, measure(v.act, size, 'strong') + (v.mark === '' ? 0 : tri + 8) + 2 * 22)), y = Math.round(T.beside ? y0 + tall / 2 - h / 2 : y0 - 3), inner = yy => line(yy) + (left ? half : -half), outer = left ? inner(y + h / 2) + w : inner(y + h / 2) - w
  const plate = { text: v.act, mark: v.mark, size, tri, y, h, left, poly: left ? [[inner(y), y], [outer, y], [outer, y + h], [inner(y + h), y + h]] : [[outer, y], [inner(y), y], [inner(y + h), y + h], [outer, y + h]], cx: (inner(y + h / 2) + outer) / 2 }
  if (v.state === 'refused') return { plate, no: null }
  const eye = Math.round(1.3 * fact), nw = eye + 8 + measure('Not for me', fact), my = T.beside ? y + h / 2 : y + h + 1.15 * room(fact) + CAP * fact / 2, x = T.beside ? left ? outer + 24 : outer - 24 - nw : left ? inner(my) + room(fact) + 2 : inner(my) - room(fact) - 2 - nw
  return { plate, no: { x, y: my, w: nw, size: fact, eye } } }

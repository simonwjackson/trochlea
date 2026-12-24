// WATCHING: where the picture, the strip of moments, the keys and the words stand in any window. Pure.
//
//   watch(view, video)   view = { w, h, top, bottom, large }, video = { aspect, length, skipped: [[from, to, what], ...], now, title, channel }
//
// The picture is always as large as the window allows. Before a tap there is nothing else. After a tap the controls stand in the dark
// that the window leaves beside the picture, and only what finds no place there takes a band at the foot of the picture.
//   beside   the dark is left and right: the keys stand there. In very wide windows the words do too
//   around   the dark is above and below: the words stand above the picture, strip and keys below it, near the thumb
//   foot     there is no dark: one band at the foot holds strip, words and keys
import { CAP, DOWN, SLOPE, clamp, room, type } from './type.mjs'
import { chosen, lines, measure, shorten } from './titles.mjs'

export function watch(view, v) {
  const T = type(view), { w, h, top, bottom } = T, aspect = v.aspect ?? 16 / 9, high = h - top - bottom, pw = Math.min(w, h * aspect), ph = pw / aspect
  const wide = (w - pw) / 2, picture = { x: wide, y: (h - ph) / 2, w: pw, h: ph }, size = clamp(15, 15 + 2 * T.step, 17.5) * T.large, need = room(size), pad = Math.max(16, T.pad), key = 64, small = 48
  const above = picture.y - top, below = h - bottom - picture.y - ph, strip = clamp(70, Math.min(.165 * h, w / 9), 118), tab = { h: Math.max(32, Math.ceil(2 * room(size) + CAP * size) + 1), w: 60 * Math.max(1, size / 15), lift: 18 }, line = T.gut
  const kind = wide >= 88 ? 'beside' : Math.min(above, below) >= tab.h + tab.lift + 14 + 70 + 14 + key ? 'around' : 'foot'
  const S = { kind, T, picture, size, tab, pad }, title = (width, most, big = size, text = shorten(v.title)) => { for (const k of [1, .94]) for (let n = 1; n <= most; n++) { const l = lines(text, n, t => measure(t, big * k, 'strong')); if (l && l[1] <= width) return { lines: l[0], w: l[1], size: big * k, lead: big * k * 1.2 } }
    const words = text.split(' '); while (words.length > 1) { words.pop(); const l = lines(words.join(' ').replace(/[\s,:;&.]+$/, '') + '…', most, t => measure(t, big * .94, 'strong')); if (l && l[1] <= width) return { lines: l[0], w: l[1], size: big * .94, lead: big * .94 * 1.2 } } return { lines: words, w: width, size: big, lead: big * 1.2 } }
  const channel = measure(v.channel, size), follow = { w: 16 + 5 + measure(v.follows ? 'Following' : 'Follow', size) }, like = measure('More like this', size)

  if (kind === 'beside') {
    const words = wide >= 200, sh = Math.min(strip, words ? 84 : 96), foot = Math.max(bottom, need) , row = words ? 0 : 20 + CAP * size
    // in a very wide window the words stand beside the picture and the strip stands at the very foot; else one line of words runs under the strip
    S.strip = { x: 0, w, h: sh, y: Math.round(h - (words ? 14 : foot + DOWN * size + row + need * .6) - sh) }
    const bar = wide / 2, mid = S.strip.y / 2; S.back = { x: words ? pad + 11 : bar, y: 36, s: small }; S.tune = { x: words ? w - pad - 11 - small : w - bar, y: 36, s: small }; if (words) S.full = { x: w - pad - 11, y: 36, s: small }
    if (words) { const inner = wide - 2 * pad, t = title(inner, 4, size + 3), y = 36 + 24 + need + 4; S.title = { ...t, x: pad, y }; let at = y + CAP * t.size + (t.lines.length - 1) * t.lead + need * 1.6; S.channel = { x: pad, y: at, w: Math.min(channel, inner) }
      at += CAP * size + need * 1.6; S.follow = { ...follow, x: pad, y: at }; const c = w - wide / 2; S.keys = { less: { x: c - 72, y: mid + 8 }, play: { x: c, y: mid + 8 }, more: { x: c + 72, y: mid + 8 } }; S.like = { x: pad, y: S.strip.y - need * 1.8 - CAP * size }; S.length = { x: w - pad - measure(v.clock, size), y: S.like.y } }
    else { const y = S.strip.y + sh + 20, gap = 18; const time = measure(v.clock, size), right = w - 16; S.length = { x: right - time, y }; S.like = { x: right - time - 34 - like, y }; const room_ = S.like.x - 34 - 16 - gap - channel - 14 - follow.w, t = title(room_, 1)
      S.title = { ...t, x: 16, y }; S.channel = { x: 16 + t.w + gap, y, w: channel }; S.follow = { ...follow, x: 16 + t.w + gap + channel + 14, y }
      const lows = S.strip.y - tab.lift - 36; S.keys = { less: { x: bar, y: lows - 16 }, play: { x: w - bar, y: (36 + 24 + lows - 16 - 32) / 2 + 8 }, more: { x: w - bar, y: lows - 16 } } } }
  if (kind === 'around') {
    const inner = w - 2 * pad, big = size + 3 + 3 * T.step, t = title(inner, 3, big, v.title.length < 110 ? v.title : shorten(v.title)), rows = (t.lines.length - 1) * t.lead + CAP * t.size
    S.back = { x: pad + 11, y: top + 32, s: small }
    // words above the picture, hands below it
    const foot = picture.y - need * 2, facts = foot - CAP * size - DOWN * size; S.channel = { x: pad, y: facts, w: Math.min(channel, inner - follow.w - 14 - like - 20) }; S.follow = { ...follow, x: pad + S.channel.w + 14, y: facts }; S.like = { x: w - pad - like, y: facts }; S.title = { ...t, x: pad, y: facts - need * 1.6 - rows }
    const start = picture.y + ph, free = h - bottom - start, sh = clamp(70, free - tab.h - tab.lift - key - 110, Math.max(strip, 78)), air = (free - tab.h - tab.lift - sh - key - need - CAP * size) / 4
    S.strip = { x: 0, w, h: sh, y: Math.round(start + clamp(16, air, 54) + tab.h + tab.lift) }; const y = S.strip.y + sh; S.length = { x: w - pad - measure(v.clock, size), y: y + need + 18 - CAP * size / 2 }
    const k = clamp(y + need + 36 + 10 + key / 2, y + need + CAP * size + key / 2 + clamp(12, air, 60), h - bottom - key / 2 - 4), c = w / 2, d = Math.min(104, w * .2); S.keys = { less: { x: c - d, y: k }, play: { x: c, y: k }, more: { x: c + d, y: k } }; S.tune = { x: w - pad - 11 - (k - S.length.y < 52 ? measure(v.clock, size) + 2 * need : 0), y: k, s: small } // within reach of the thumb, and clear of the length
    S.note = { x: pad, y: y + need + 18 } }
  if (kind === 'foot') {
    const base = Math.max(h - bottom, picture.y + ph), row = Math.max(key, 2 * CAP * size + need * 1.5), under = Math.min(h - bottom, base), sh = clamp(70, Math.min(.13 * h, w / 9), 118)
    const wideEnough = w >= 760; const rows = wideEnough ? 1 : 2, foot = wideEnough ? 14 + row + 14 : 14 + row + 12 + need + CAP * size + need * 1.5
    S.strip = { x: 0, w, h: sh, y: Math.round(under - foot - sh) }; const y = S.strip.y + sh, mid = y + 14 + row / 2, c = w / 2, d = 76
    S.keys = { less: { x: c - d, y: mid }, play: { x: c, y: mid }, more: { x: c + d, y: mid } }
    const time = measure(v.clock, size), end = w - pad - time // the length stands at the right end of the strip, at every size
    S.back = { x: pad + 11, y: mid, s: small }; S.full = { x: end - need * 2.2 - 12, y: mid, s: small }; S.tune = { x: S.full.x - small, y: mid, s: small }
    const left = S.back.x + 24 + 10, half = c - d - key / 2 - 22 - left, a = wideEnough ? { x: left, w: half } : { x: pad, w: w - 2 * pad - like - 24 }, t = title(a.w, 1, size + 2)
    const gap = need * 1.35, block = CAP * t.size + gap + CAP * size, y0 = wideEnough ? mid - block / 2 : y + 14 + row + 12
    S.title = { ...t, x: a.x, y: y0 }; S.channel = { x: a.x, y: y0 + CAP * t.size + gap, w: Math.min(channel, a.w - 14 - follow.w) }; S.follow = { ...follow, x: a.x + S.channel.w + 14, y: S.channel.y }
    S.length = { x: end, y: mid - CAP * size / 2 }; S.like = wideEnough ? { x: S.tune.x - 12 - need * 1.8 - like, y: S.length.y } : { x: w - pad - like, y: y0 } }

  // ---- the strip. Time is true everywhere in it: a skipped part is as wide as it was long, and stays dark
  const { w: W, h: H } = S.strip, wantW = H * clamp(1.05, 1.05 + (W - 450) / 1400, 1.42), total = v.length, px = W / total; let from = 0; S.gaps = []; S.cells = []
  for (const [a, b, what] of [...v.skipped, [total, total]]) { const wide_ = (a - from) * px, n = Math.max(1, Math.round(wide_ / wantW)); for (let k = 0; k < n && wide_ > 0; k++) S.cells.push({ from: from + (a - from) * k / n, to: from + (a - from) * (k + 1) / n, a: from * px + wide_ * k / n + (k ? 1.5 : 0), b: from * px + wide_ * (k + 1) / n - (k < n - 1 ? 1.5 : 0) }); if (b > a) S.gaps.push({ from: a, to: b, a: a * px, b: b * px, what }); from = b }
  S.now = v.now * px; S.wide = Math.max(tab.w, measure(v.nowText, size, 'strong') + 2 * need + tab.h * SLOPE)
  // ---- what was skipped is said in words, and the way back is a button. It stands where the title is, for ten seconds
  const note = v.skipped.at(-1); if (note) { const text = `${note[2]} skipped`, button = 'Go back', at = S.note ?? { x: S.title.x, y: kind === 'foot' ? S.keys.play.y : S.title.y + CAP * S.title.size / 2 }, h_ = kind === 'beside' ? 31 : Math.ceil(3.05 * room(size)) + 3, tw = measure(text, size), bw = measure(button, size, 'strong') + 2 * room(size) + 8 + h_ * SLOPE; if (kind === 'beside' && S.picture.x >= 200) at.y = S.like.y + CAP * size / 2
    S.note = { text, button, h: h_, size, text_: { x: at.x, w: tw }, plate: { x: at.x + tw + 1.3 * room(size), y: at.y - h_ / 2, w: bw }, y: at.y, over: kind === 'foot' || kind === 'beside' && S.picture.x < 200 } }
  return S }

// Speed, quality and captions: three rows of words without a heading, because every word says what it is. What is chosen stands on bone.
// On a phone held upright they take the place of the keys, under the thumb. Else they stand over the strip on the right, cut on their left side.
export function menu(S, rows) { const { size, T, strip } = S, { side: inset, high } = chosen(size), line = Math.max(46 * Math.max(1, size / 17), high + 12), gap = kind_ => kind_ ? 1.35 * room(size) : 1.7 * room(size), around = S.kind === 'around', wide = rows.map(r => r.reduce((a, t) => a + Math.max(44, measure(t.text, size, t.on ? 'strong' : 'text') + (t.on ? 2 * inset : 0) + gap(around)), -gap(around)))
  const x0 = around ? S.pad : T.w - Math.max(...wide) - S.pad - inset, y0 = around ? strip.y + strip.h + 8 : strip.y - S.tab.h - S.tab.lift - 12 - rows.length * line - 14, items = []
  // each word gets at least 44 px for a finger, however short it is
  rows.forEach((r, i) => { let x = x0; for (const t of r) { const w = measure(t.text, size, t.on ? 'strong' : 'text'), pad = t.on ? inset : 0, step = Math.max(44, w + 2 * pad + gap(around)); items.push({ text: t.text, on: !!t.on, x: x + pad, mid: y0 + (i + .5) * line + (around ? 0 : 7), w, hit: t.on ? [x - 4, Math.max(44, w + 2 * pad + 8)] : [x - gap(around) / 2, step], more: around && x + w > T.w - S.pad - 44 }); x += step } })
  const h = rows.length * line + 14; return { items, size, around, inset, high, box: around ? null : { x: x0 - 1.8 * room(size) - SLOPE * h, y: y0, w: T.w - x0 + 1.8 * room(size) + SLOPE * h, h }, tune: around ? { ...S.tune, y: y0 + (rows.length - .5) * line } : S.tune } }

// Trouble with one video: the picture waits in the dark, one sentence says what is wrong, one says what happens next, and one plate goes on
export function trouble(S, v) { const { T, size, picture: P, pad } = S, high = Math.max(44, Math.ceil(CAP * (size + 1) + 2 * room(size + 1)) + 4), big = size + 3 + 3 * T.step, around = S.kind === 'around', foot = Math.max(T.bottom, 0), need = room(size), split = around ? T.w * .60 : T.w * .56
  const width = (around ? T.w - 2 * pad : split - pad - 40 - 40), say = []; let y = 0; const put = (text, s, lead, strong) => { let l = null; for (let n = 1; n <= 5 && !l; n++) { l = lines(text, n, t => measure(t, s, strong ? 'strong' : 'text')); if (l && l[1] > width) l = null } say.push({ lines: l[0], y, size: s, lead, strong }); y += CAP * s + (l[0].length - 1) * lead }
  put(v.trouble.what, big, big * 1.2, true); y += 1.5 * need; put(v.trouble.next, size, size * 1.35, false); const tall = y, plates = v.trouble.acts.map((t, i) => ({ ...t, size: size + 1, w: Math.ceil(measure(t.text, size + 1, i ? 'text' : 'strong') + (t.mark ? 1.15 * size + 8 : 0) + (i ? 0 : 44)) }))
  const y0 = around ? P.y + P.h + 2.6 * need + 10 : T.h - foot - 26 - Math.max(tall, high + 6), x = around ? pad : pad + 11 + 24 + 10; say.forEach(q => { q.x = x; q.y += y0 })
  const at = around ? { x, y: y0 + tall + 2.4 * need } : { x: split, y: y0 + tall / 2 - high / 2 }; let ax = at.x; for (const p of plates) { p.x = ax; p.y = at.y; ax += p.w + 26 }
  return { say, plates, high, around, band: around ? null : { y: y0 - 26, x: split - 12 }, back: around ? S.back : { x: pad + 11, y: y0 + CAP * big / 2, s: 48 }, dark: around } }

// Which moment stands for a piece of the video: the one with the largest face, else the one with the most contrast. One that looks
// like a moment already in the strip steps back, so every picture says something new.
export function moments(S, known, step, now = -1, offset = 0, here) { const taken = []
  return S.cells.map(c => { const all = known.map((m, i) => i).filter(i => i * step >= c.from + step / 2 && i * step <= c.to - step / 2), near = all.length ? all : [Math.min(known.length - 1, Math.round((c.from + c.to) / 2 / step))]
    const far = m => taken.every(t => t.look.reduce((a, v, k) => a + Math.abs(v - m.look[k]), 0) / m.look.length > 28), score = i => { const m = known[i], tall = m.face?.[3] >= .2 ? m.face[3] : 0; return (far(m) ? 1000 : 0) + tall * 100 + m.contrast / 100 }
    const i = now >= c.from && now < c.to ? here ?? Math.min(known.length - 1, Math.round(now / step - offset)) : near.reduce((a, b) => score(b) > score(a) ? b : a), m = known[i]; // under the handle stands what is on the screen
    taken.push(m); return { ...c, moment: i, face: m.face?.[3] >= .2 ? m.face : null } }) }

// Watching. state: 'video' only the picture, 'controls' after a tap, 'skipped' a part was just skipped, 'end' the video is over.
const FALLOFF = 54
function watching(view, S, v, state = 'controls') {
  const { picture: P, strip: B, size, tab } = S, mid = B.y + B.h / 2, base = B.y + B.h, W = B.w, over = state === 'controls' || state === 'end', now = state === 'end' ? v.length : v.now, nowX = state === 'end' ? W : S.now
  add(view, `<img class="abs frame" src="ROOT/${v.frame}" alt="">`, { left: P.x, top: P.y, width: P.w, height: P.h })
  if (state === 'video') return
  const sheet = (l, r, y = B.y, b = base) => { const c = (x, yy) => x <= 0 ? 0 : x >= W ? W : x + CUT * (yy - mid); return poly([[c(l, y), y], [c(r, y), y], [c(r, b), b], [c(l, b), b]]) }
  const note = (over) => { const n = S.note, pad = Math.max(10, CAP * n.size) + 4, x1 = n.plate.x + n.plate.w, d = -CUT * n.h // two pieces, parted by the cut: what happened, and the way back
    if (over) add(view, '<div class="abs dark" style="background:#000"></div>', { left: n.text_.x - pad, top: n.plate.y, width: n.plate.x - n.text_.x + pad + d, height: n.h })
    text(view, n.text, { x: n.text_.x, y: n.y - CAP * n.size / 2, size: n.size, color: 'var(--bone)' }); plate(view, { x: n.plate.x, y: n.plate.y, w: n.plate.w, h: n.h, text: n.button, size: n.size, slant: 'left', mark: '' }) }
  if (state === 'skipped') return note(S.note.over)
  const T = S.T
  if (B.y < P.y + P.h) add(view, '<div class="abs dark" style="background:#000"></div>', { left: 0, right: 0, top: B.y - T.gut, bottom: 0 })
  const strip = add(view, '<div class="abs strip" style="inset:0"></div>')
  for (const s of S.cells) { const n = String(s.moment).padStart(3, '0'), full = s.b - s.a + 2 * SLOPE * B.h, pw = Math.max(B.h * 16 / 9, full), ph = pw * 9 / 16, fx = s.face ? s.face[0] + s.face[2] / 2 : .5, eye = s.face ? s.face[1] + s.face[3] * .45 : .45
    const x = Math.min(s.a - SLOPE * B.h / 2, Math.max(s.b + SLOPE * B.h / 2 - pw, (s.a + s.b) / 2 - fx * pw)), y = Math.min(B.y, Math.max(base - ph, B.y + B.h * .45 - eye * ph))
    const one = (dir, clip, opacity = 1) => add(add(strip, '<div class="abs" style="inset:0"></div>', { clipPath: clip, opacity }), `<img class="abs" src="ROOT/${dir}/${n}.jpg" alt="">`, { left: x, top: y, width: pw, height: ph })
    if (s.to > now) one('moments-night', sheet(Math.max(s.a, s.from < now ? nowX : s.a), s.b), .92)
    if (s.from < now) one('moments', sheet(s.a, Math.min(s.b, nowX)))
    if (s.from < now && s.to > now) for (let e = 0; e < FALLOFF; e += 3) one('moments', sheet(nowX + e, Math.min(s.b, nowX + e + 3)), .55 * (1 - e / FALLOFF) ** 2) } // the light runs a little ahead of the time
  if (state !== 'end') { // the handle: the time on bone, clearly above the strip, and the cut that runs from it down through the moments
    add(view, '<div class="abs handle" style="inset:0;background:var(--bone)"></div>', { clipPath: sheet(nowX - 1.5, nowX + 1.5, B.y - tab.lift - 1, base) })
    const hx = Math.min(W - S.wide / 2 - 8, Math.max(S.wide / 2 + 8, nowX - CUT * (B.h / 2 + tab.lift + tab.h / 2)))
    add(view, `<div class="key strong tab" style="background:var(--bone);color:#000;font-size:${size}px">${v.nowText}</div>`, { left: hx - S.wide / 2, top: B.y - tab.lift - tab.h, width: S.wide, height: tab.h, clipPath: plateShape(S.wide, tab.h, 'both') }) }
  // words. Only the title is strong; right after a skip the note stands in its place
  const noted = v.noted && S.note, quiet = 'var(--second)'; if (noted) note()
  if (!noted || S.kind === 'around' || S.picture.x >= 200) { text(view, S.title.lines, { x: S.title.x, y: S.title.y, size: S.title.size, lead: S.title.lead, kind: 'strong title' })
    press(view, v.channel, { x: S.channel.x, mid: S.channel.y + CAP * size / 2, size, color: quiet, w: S.channel.w + 1 }); press(view, v.follows ? 'Following' : 'Follow', { x: S.follow.x, mid: S.follow.y + CAP * size / 2, size, color: quiet, mark: v.follows ? 'check' : 'plus' }) }
  if (!(noted && S.kind === 'beside' && S.picture.x >= 200)) press(view, 'More like this', { x: S.like.x, mid: S.like.y + CAP * size / 2, size, color: quiet })
  text(view, v.clock, { x: S.length.x, y: S.length.y, size, color: 'var(--third)' })
  // keys
  const at = (html, { x, y }, s = 64, name = '') => add(view, `<div class="key ${name}" role="button" data-hit="${name || 'key'}">${html}</div>`, { left: x - s / 2, top: y - s / 2, width: s, height: s }), ten = d => icon(d, 50, 1.6) + '<span class="abs strong ten" style="font-size:14px">10</span>'
  at(icon('back', 26, 1.8), S.back, S.back.s); at(icon('tune', 24, 1.6), S.tune, S.tune.s); at(ten('less'), S.keys.less); at(ten('more'), S.keys.more)
  const w = 44, h = 50, d = SLOPE * h, b = 14 // pause: two slices of the strip, side by side
  const bar = x => `M${x + d} 0h${b}l${-d} ${h}h${-b}z`; at(state === 'end' ? icon('again', 46, 2) : `<svg width="${w}" height="${h}"><path fill="currentColor" stroke="none" d="${bar(0)}${bar(w - b - d)}"/></svg>`, S.keys.play, 88, 'play')
}

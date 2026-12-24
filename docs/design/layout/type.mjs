// Every size in the app, from the width and the height of the window and from nothing else.
//
// Two screens anchor the scale: 450 x 995 (step 0) and 1280 x 800 (step 1). Everything in between, and up to step 1.7, lies on
// a straight line through those two. The smaller of the two axes decides, so a low window gets small type even when it is wide.
//
// THE CUT leans back, \, 8 degrees from upright: for every px down, x moves by CUT. This is the only place where the lean is written.
// The page, Play, the strip in the player, its handle and the pause sign all take it from here, and build.mjs hands it to the drawings.
export const CUT = Math.tan(8 * Math.PI / 180)
export const SLOPE = Math.abs(CUT) // how far it leans, without the direction
export const CAP = .70, UP = .785, DOWN = .212 // Asap: capitals, the tallest letters and the tails, as parts of the type size
export const clamp = (low, v, high) => Math.min(high, Math.max(low, v))

// The room around letters: the height of the capitals, never under 10 px. Every distance to text starts here.
export const room = size => Math.max(10, CAP * size)

// large: the text size that the system asks for, 1 to 1.6. top and bottom: what the system covers (status bar, gesture bar).
// notice: one line above the first page, such as "No network". It takes its room from the window, not from the page.
export function type({ w, h, large = 1, top = 0, bottom = 0, notice = false }) {
  const clock = top > 0; if (notice) top += clock ? 36 : 44
  const step = clamp(0, Math.min((w - 450) / 830, (h - 400) / 400), 1.7), at = (a, b) => a + (b - a) * step
  const title = at(13.5, 15.5) * large, focus = at(18, 27) * Math.min(large, 1.35), fact = at(14, 16) * large
  const beside = w >= 900 * large // the words in focus stand in one row, with what he can do beside them
  // foot: the strip with the four tools. cut: the dark on both sides of the one cut, with its thin line in the middle; line: how thick that is; gut: the upright gap between two pictures
  const T = { w, h, top, bottom, clock, step, large, beside,
    pad: Math.max(at(13, 20), CAP * focus), right: at(10, 14), // pad: the side margin. With large text it grows, so that the lit title keeps the height of its capitals to the edge
    gut: at(3, 4),
    title: { size: title, lead: title * 1.155 }, focus: { size: focus, lead: focus * (beside ? 1.18 : 1.11) }, fact: { size: fact, lead: fact * 1.25 },
    icon: at(22, 24), touch: 48, foot: 48, cut: at(6, 7), line: 1.5, reach: at(130, 210), shade: at(0, .11) }
  // the words of the video in the light. All distances run from capital to capital
  // top: from its picture to the title. low: from the last word to the next row, clearly more, so that the words belong to their picture
  T.words = { top: Math.max(room(focus) * 1.18, 15), low: at(26, 30), between: at(15.4, 19) * Math.min(large, 1.2), plate: at(40, 44) * Math.min(large, 1.25), act: at(17, 18) }
  T.grow = at(18, 20) // what the lit picture may get on top of its own place and that of its title
  return T }

// The place of the titles under a row of pictures. Above a title its own room; below it half as much again, so it belongs to its picture.
export function slot({ size, lead }, lines) {
  const need = room(size), above = need + (UP - CAP) * size + .75, letters = CAP * size + (lines - 1) * lead + DOWN * size // .75: a screen puts letters on whole pixels
  return { above, letters, below: 1.5 * need + 1.75, all: Math.ceil(above + letters + 1.5 * need + 1.75) } }

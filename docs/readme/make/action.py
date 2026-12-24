"""The app in action: a tapped video that opens, a sponsor that is skipped, and the page on a phone beside a desktop.   action.py WORK OUT

Everything here is a photograph of a page that the guide's own code drew (pages.py). Only what moves is taken apart: the page above a
tapped video slides up from it, as draw/page.js does it, and the handle of the strip jumps over the sponsor.
"""
import io
import json
import pathlib
import sys
import zlib

from PIL import Image
from playwright.sync_api import sync_playwright

from draw import BONE, FINE, Motion, Type, num, svg, webp

WORK, OUT = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
PLAN = json.loads((WORK / "plan.json").read_text())
CUT = PLAN["cut"]
STRONG = Type(WORK / "guide/fonts/AsapPage-Strong.ttf")
BACK = .60  # the last picture gives way to the first one
# When they play, in seconds after they were loaded: between the plays of the film, and never two at once
TAPS, SKIPS = [6, 20, 40], [9.5, 24, 46]
shot = lambda name: Image.open(WORK / f"{name}.png").convert("RGB")


def write(name, w, h, title, motion, defs, body):
    out = svg(w, h, title, motion, defs, body)
    (OUT / f"{name}.svg").write_text(out)
    print(f"{name}.svg: {w} x {h}, {len(out) / 1e6:.2f} MB, {len(zlib.compress(out.encode(), 6)) / 1e6:.2f} MB as GitHub sends it, {motion.length:.2f} s")


def still(name, im, width, quality=84):
    im.resize((width, round(im.height * width / im.width)), Image.LANCZOS).save(OUT / f"{name}.webp", "WEBP", quality=quality, method=6)
    print(f"{name}.webp: {width} wide, {(OUT / f'{name}.webp').stat().st_size // 1024} KB")


def stills(files):
    """For readers who asked for less movement: the last frame of every moving picture, taken from the file itself."""
    with sync_playwright() as p:
        browser = p.chromium.launch()
        for name, width in files.items():
            w, h = (int(v) for v in (OUT / f"{name}.svg").read_text().split('viewBox="0 0 ')[1].split('"')[0].split())
            page = browser.new_page(viewport={"width": w, "height": h}, device_scale_factor=2, reduced_motion="reduce")
            page.goto(f"file://{(OUT / f'{name}.svg').resolve()}")
            page.wait_for_timeout(500)
            still(f"{name}-still", Image.open(io.BytesIO(page.screenshot())).convert("RGB"), round(width))
            page.close()
        browser.close()


def tap(which, name, shots, head, foot, dense):
    """A tap: the page above the video slides up and uncovers its picture, and its words come where it waited. head: what stays in sight above it."""
    p = PLAN[which]
    w, y0, y1 = p["w"], round(p["big"] - head), round(p["next"] - foot)
    h, row = y1 - y0, p["row"] - y0
    before, after = (shot(f"{shots}-{n}").crop((0, y0 * 2, w * 2, y1 * 2)) for n in ("before", "after"))
    press, open_, slide = BACK + .75, BACK + .95, "cubic-bezier(.32,0,.16,1)"  # the guide: 360 ms for the row, 160 ms for the words after 120
    motion = Motion(open_ + .60, [t - BACK for t in TAPS])
    away = f"translateY({num(head - row)}px)"  # it begins by closing again: the page comes back down over the picture
    motion.move("before", "opacity:0;", opacity=[(0, 0, "linear"), (.08, 1, "linear"), (open_ + .34, 1, "linear"), (open_ + .46, 0, "")])
    motion.move("above", f"transform:{away};", transform=[(0, away, slide), (.40, "translateY(0px)", ""), (open_, "translateY(0px)", slide), (open_ + .36, away, "")])
    motion.move("place", "opacity:0;", opacity=[(0, 0, "linear"), (.12, 0, "linear"), (.32, 1, "linear"), (open_ + .04, 1, "linear"), (open_ + .24, 0, "")])
    motion.move("finger", "opacity:0;", opacity=[(press - .22, 0, "linear"), (press - .06, 1, "linear"), (open_ + .10, 1, "linear"), (open_ + .32, 0, "")], transform=[(press - .22, "scale(1.5)", "cubic-bezier(.2,0,0,1)"), (press, "scale(1)", "cubic-bezier(.3,0,.3,1)"), (press + .1, "scale(.82)", "cubic-bezier(.3,0,.3,1)"), (open_ + .1, "scale(1)", "")])
    size = f'width="{w}" height="{h}" preserveAspectRatio="none"'
    defs = [f'<image id="a" {size} href="{webp(before, w * dense, 80)}"/>', f'<clipPath id="over"><rect width="{w}" height="{num(row)}"/></clipPath>', f'<clipPath id="in"><rect y="{num(row)}" width="{w}" height="{num(h - row)}"/></clipPath>']
    x, y = p["finger"][0], p["finger"][1] - y0
    body = f'<image {size} href="{webp(after, w * dense, 82)}"/>\n<g class="before"><g class="place"><use href="#a" clip-path="url(#in)"/></g><g class="above"><use href="#a" clip-path="url(#over)"/></g></g>\n<g transform="translate({num(x)} {num(y)})"><g class="finger"><circle r="25" fill="{BONE}" fill-opacity=".38"/><circle r="25" stroke="{BONE}" stroke-width="2"/></g></g>'
    write(name, w, h, "A finger taps one of the videos. The page above it slides up, and its picture opens over the full width with Play below it.", motion, defs, body)


def skip(which, name, shots, y0, y1, dense):
    """The handle runs to the sponsor, jumps over it, and the way back appears."""
    p = PLAN[which]
    w, h, strip, tab, wide, size = p["w"], y1 - y0, p["strip"], p["tab"], p["wide"], p["size"]
    before, after = (shot(f"{shots}-{n}").crop((0, y0 * 2, w * 2, y1 * 2)) for n in ("before", "after"))
    top, base, mid = strip["y"] - y0, strip["y"] - y0 + strip["h"], strip["y"] - y0 + strip["h"] / 2
    at = lambda t: t / p["length"] * strip["w"]
    clock = lambda t: f"{t // 60:.0f}:{t % 60:02.0f}"
    jump = BACK + 1.05
    motion = Motion(jump + .60, [t - BACK for t in SKIPS])
    here, edge, start = at(p["now"]), at(p["from"]), at(p["from"]) - .05 * w
    slide = lambda x: f"translateX({num(x - here)}px)"
    soft = "cubic-bezier(.4,0,.4,1)"
    motion.move("handle", transform=[(0, "translateX(0px)", soft), (BACK, slide(start), "linear"), (BACK + .15, slide(start), "cubic-bezier(.4,0,.8,.8)"), (jump, slide(edge), "cubic-bezier(.3,0,.1,1)"), (jump + .24, "translateX(0px)", "")])
    motion.move("was", "opacity:0;", opacity=[(0, 0, soft), (BACK, 1, "linear"), (jump + .06, 1, "linear"), (jump + .14, 0, "")])
    motion.move("is", opacity=[(0, 1, soft), (BACK, 0, "linear"), (jump + .10, 0, "linear"), (jump + .20, 1, "")])
    motion.move("title", "opacity:0;", opacity=[(0, 0, soft), (BACK, 1, "linear"), (jump + .18, 1, "linear"), (jump + .34, 0, "")])
    # the handle, as draw/watch.js draws it: the time on bone, and a line that leans like the cut
    lean = lambda y: here + CUT * (y - mid)
    y2 = top - tab["lift"] - 1
    line = f"M{num(lean(y2) - 1.5)} {num(y2)}H{num(lean(y2) + 1.5)}L{num(lean(base) + 1.5)} {num(base)}H{num(lean(base) - 1.5)}Z"
    hx, hy, d = here - CUT * (strip["h"] / 2 + tab["lift"] + tab["h"] / 2), top - tab["lift"] - tab["h"], CUT * tab["h"]
    plate = f"M{num(hx - wide / 2)} {num(hy)}h{num(wide - d)}l{num(d)} {num(tab['h'])}h{num(d - wide)}Z"
    word = lambda cls, t: f'<g class="{cls}"><path {FINE} fill="#000" d="{STRONG.path(clock(t), size, hx - STRONG.width(clock(t), size) / 2, hy + tab["h"] / 2 + .35 * size)}"/></g>'
    note = p["note"]  # the words that stood where the note comes
    x0, x1 = (0, w * .36) if which == "skip" else (0, w * .6)
    n0, n1 = note["plate"]["y"] - y0 - 9, note["plate"]["y"] - y0 + note["h"] + 12
    patch = before.crop((round(x0 * 2), round(n0 * 2), round(x1 * 2), round(n1 * 2)))
    body = f'<image width="{w}" height="{h}" preserveAspectRatio="none" href="{webp(after, w * dense, 82)}"/>\n<image class="title" x="{num(x0)}" y="{num(n0)}" width="{num(x1 - x0)}" height="{num(n1 - n0)}" preserveAspectRatio="none" href="{webp(patch, (x1 - x0) * dense, 84)}"/>\n<g class="handle"><path fill="{BONE}" d="{line}{plate}"/>{word("was", p["from"])}{word("is", p["now"])}</g>'
    write(name, w, h, "In a strip of moments from the video, the time reaches a gap, the sponsor, and jumps over it. Beside it stands: Sponsor skipped. Go back.", motion, [], body)


def pair(name, width, gap):
    """The same day on a desktop and on a phone, at the same height, on no ground of its own."""
    desk, phone = shot("pair-desk"), shot("pair-phone")
    high = (width - gap) / (desk.width / desk.height + phone.width / phone.height)
    out = Image.new("RGBA", (width, round(high)), (0, 0, 0, 0))
    a = desk.resize((round(high * desk.width / desk.height), round(high)), Image.LANCZOS)
    b = phone.resize((width - gap - a.width, round(high)), Image.LANCZOS)
    out.paste(a, (0, 0)), out.paste(b, (width - b.width, 0))
    out.save(OUT / f"{name}.webp", "WEBP", quality=84, method=6)
    print(f"{name}.webp: {out.size}, {(OUT / f'{name}.webp').stat().st_size // 1024} KB")


wide, narrow = 838 * 2, 324 * 2.5
tap("tap", "tap", "tap", 46, 6, wide / 820)
tap("tapPhone", "tap-phone", "tap-phone", 0, 6, narrow / 486)
skip("skip", "skip", "skip", 120, 800, wide / 1280)
skip("skipPhone", "skip-phone", "skip-phone", 400, 1000, narrow / 486)
pair("pair", round(wide), 40)
still("pair-phone", shot("pair-desk"), round(narrow))
stills({name + part: width for name in ("film", "tap", "skip") for part, width in (("", wide), ("-phone", narrow))})

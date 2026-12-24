"""The film: a feed runs, the cut stops it, and the page of the day stays.   film.py WORK MATERIAL OUT [TIMING]

WORK holds plan.json and the pages of the guide as pictures (pages.py), and day/, the prepared pictures.
"""
import json
import math
import pathlib
import sys
import zlib

from PIL import Image

from draw import BONE, EMPTY, FINE, Motion, Type, num, poly, round_box, svg, webp

WORK, MATERIAL, OUT = (pathlib.Path(p) for p in sys.argv[1:4])
PLAN = json.loads((WORK / "plan.json").read_text())
CUT, VIDEOS = PLAN["cut"], PLAN["videos"]
STRONG, TEXT = (Type(WORK / "guide/fonts" / f"{n}.ttf") for n in ("AsapPage-Strong", "AsapPage-Text"))
FEED = "#7d858f"  # one grey that reads on GitHub's white and on its dark page
FLICK, GLIDE, BRAKE = "cubic-bezier(.2,.5,.6,.96)", "cubic-bezier(.1,.5,.2,1)", "cubic-bezier(.12,.55,.25,1)"

# ---- the film in time, in seconds after the feed stands there
# flicks: when, how many rows, how. stop: the feed stands. fall: when the cut falls, and how long. dark: when the page goes dark.
# light: when the page is there in its own light
TIMINGS = {
    "one": dict(flicks=[(.25, 8.45, GLIDE)], stop=1.75, dark=1.70, fall=(1.80, .40), light=2.55),
    "two": dict(flicks=[(.20, 2.45, FLICK), (.65, 6.0, GLIDE)], stop=1.95, dark=1.90, fall=(2.00, .40), light=2.75),
    "cut": dict(flicks=[(.20, 2.45, FLICK), (.70, 6.0, BRAKE)], stop=1.80, dark=1.45, fall=(1.45, .45), light=2.40),  # chosen: the cut stops the feed
}
BACK = .70       # the page goes dark and the feed comes back, before every play but the first
MOVE = .42       # how long a row takes to find its place
LIT = .55        # how long the light takes to come
HALF = .5        # how much light is left while the cut falls
# When the film plays, in seconds after it was loaded. The quiet grows, and after the last time nothing moves again. The other moving
# pictures of the README play in between (action.py), so that never two of them move at once
STARTS = [0, 13, 30, 56]

EXTRA = {  # other pictures for the feed: (file, title)
    "m1": ("moments/s02-10", "Inside a Map Room in 1971"),
    "m2": ("moments/s02-11", "Drawing a Whole Map With One Needle"),
    "m3": ("moments/s02-12", "This Mountain Fits on a Table"),
    "m4": ("moments/s02-13", "Two Pairs of Glasses, One Nose"),
    "m5": ("moments/s02-1", "How to Read a Photo From the Air"),
    "m6": ("moments/s02-2", "The Machine That Looks at Hills"),
    "m7": ("moments/s02-3", "Nobody Remembers What This Did"),
    "m8": ("moments/s02-4", "Every Hole in This Ruler Has a Job"),
    "m9": ("moments/s02-5", "He Works in a Purple Room"),
    "m10": ("moments/s02-6", "Watch This Wheel for One Minute"),
    "m13": ("moments/s02-9", "Contour Lines, Very Slowly"),
}
CLOSER = {  # a part of a picture looks like another video: (picture, left, top, width, title)
    "c5": ("s05", .14, .30, .50, "Painted Babies, Worst to Best"),
    "c6": ("s06", .38, .48, .52, "This Drill Is Older Than You"),
    "c7": ("s07", .00, .14, .52, "Every Pie in Pie Town, Ranked"),
    "c8": ("s08", .42, .06, .50, "Zooming In on a Bee Until It Hurts"),
    "c9": ("s09", .46, .02, .54, "I Listened to a Tyre for a Year"),
    "c10": ("s10", .46, .18, .46, "This Building Is Looking at You"),
    "c11": ("s11", .46, .20, .52, "He Got Up and Did It Again"),
    "c12": ("s12", .40, .20, .56, "A Tail Is Just a Small Wing"),
    "c4": ("s04", .00, .30, .36, "Melons, but in Black and White"),
}
ORDER = "s08 m2 s10 c7  s04 m4 s12 m1  c5 s03 m3 s06  m9 s09 c8 m8  m13 s11 c10 m6  s05 c12 m7 s02  c4 m5 c9 s07  m10 c6 s01 m3  c11 m2 c7 m9".split()
SHAPES = {"wide": dict(file="film", cols=4, rows=3, gap=16, r=12, size=15, lead=19.5, most=2, down=13), "phone": dict(file="film-phone", cols=2, rows=5, gap=10, r=10, size=13.5, lead=16, most=1, down=11)}
KNOWN = {v["id"]: v for v in VIDEOS}


def source(key):
    """Which picture, and which part of it, stands in a place of the feed: (id, left, top, width) in its own pixels."""
    if key in EXTRA:
        return key, 0, 0, 1280
    base, l, t, w = CLOSER[key][:4] if key in CLOSER else (key, 0, 0, 1)
    v = KNOWN[base]
    (pw, ph), (x0, y0, x1, y1) = v["size"], v["own"]
    ow, oh = (x1 - x0) * pw, (y1 - y0) * ph
    full = min(ow, oh * 16 / 9)
    if key in CLOSER:
        return base, x0 * pw + l * ow, y0 * ph + t * oh, w * full
    return base, x0 * pw + (ow - full) / 2, y0 * ph + (oh - full * 9 / 16) / 2, full


def small(key, n, cw, ch, s):
    """The words under a picture of the feed."""
    title = EXTRA[key][1] if key in EXTRA else CLOSER[key][4] if key in CLOSER else KNOWN[key]["title"]
    base = ch + s["down"] + .7 * s["size"]
    lines = STRONG.wrap(title, s["size"], cw - 12, s["most"])
    out = f'<path {FINE} d="{"".join(STRONG.path(t, s["size"], 0, base + k * s["lead"]) for k, t in enumerate(lines))}"/>'
    views, ago = 1 + (n * 7919) % 97, 2 + (n * 31) % 10
    count = f"{views / 10:.1f}M views" if n % 3 else f"{views * 9}K views"
    return out + f'<path {FINE} opacity=".72" d="{TEXT.path(f"{count}   {ago} {"days" if n % 2 else "months"} ago", s["size"] - 1.5, 0, base + len(lines) * s["lead"] + .5)}"/>'


def homes(panels, cell, cw, ch, cols, rows, W, H):
    """Which place of the last twelve belongs to which video: the shortest way home, all together."""
    centre = lambda p: (p["x"] + p["w"] / 2, p["y"] + p["h"] / 2)
    way = lambda i, n: ((cell(n)[0] + cw / 2 - centre(panels[i])[0]) / W * cols) ** 2 + ((cell(n)[1] + ch / 2 - centre(panels[i])[1]) / H * rows) ** 2
    place, better = list(range(12)), True
    while better:
        better = False
        for a in range(12):
            for b in range(a):
                if way(a, place[b]) + way(b, place[a]) < way(a, place[a]) + way(b, place[b]) - 1e-9:
                    place[a], place[b], better = place[b], place[a], True
    return place


def film(which, timing, name=None):
    s, lay, time = SHAPES[which], PLAN[which], TIMINGS[timing]
    W, H, panels, cols, rows, gap = lay["w"], lay["h"], lay["panels"], s["cols"], s["rows"], s["gap"]
    dense = (838 if which == "wide" else 324 * 1.25) / W * 2  # pixels for each unit on a sharp screen
    cw = (W - gap * (cols - 1)) / cols
    ch, pitch = cw * 9 / 16, H / rows
    cell = lambda n: (n % cols * (cw + gap), n // cols * pitch)
    length = BACK + time["light"] + LIT + .05
    at = lambda t: BACK + t
    motion, defs = Motion(length, [-BACK] + [t - BACK for t in STARTS[1:]]), []

    # ---- pictures
    for v, p in zip(VIDEOS, panels):
        need = max(p["crop"]["W"] if p["i"] else 0, cw / (v["own"][2] - v["own"][0])) * dense
        defs.append(f'<image id="{v["id"]}" width="{v["size"][0]}" height="{v["size"][1]}" preserveAspectRatio="none" href="{webp(WORK / "day/material/lit" / (v["id"] + ".jpg"), need, 78)}"/>')

    # ---- the feed that runs past
    moved = sum(f[1] for f in time["flicks"])
    total = math.ceil(moved - 1e-6)
    order = (ORDER * 2)[: total * cols]
    defs.append(f'<clipPath id="round"><rect width="{num(cw)}" height="{num(ch)}" rx="{s["r"]}"/></clipPath>')
    tiles, seen = [], set()
    for n, key in enumerate(order):
        x, y = cell(n)
        if key not in seen:
            seen.add(key)
            pid, l, t, w = source(key)
            if key in EXTRA:
                defs.append(f'<image id="{key}" width="1280" height="720" href="{webp(MATERIAL / (EXTRA[key][0] + ".jpg"), cw * dense, 66)}"/>')
            k = cw / w
            defs.append(f'<g id="f{key}"><g style="clip-path:url(#round)"><use href="#{pid}" transform="translate({num(-l * k)} {num(-t * k)}) scale({k:.4f})"/></g>{small(key, len(seen), cw, ch, s)}</g>')
        tiles.append(f'<use href="#f{key}" x="{num(x)}" y="{num(y - total * pitch)}"/>')

    # ---- movement of the whole
    far, stops = moved * pitch, []
    for t, n, ease in time["flicks"]:
        stops.append((at(t), f"translateY({num(far)}px)", ease))
        far -= n * pitch
    motion.move("feed", transform=stops + [(at(time["stop"]), "translateY(0px)", "")])
    soft, dark = "cubic-bezier(.4,0,.4,1)", at(time["dark"])
    # The first time, the feed runs on GitHub's own ground. When the film comes back the ground stays dark, so that no bright page flashes up beside a reader
    motion.move("night", plays=1, opacity=[(0, 0, "linear"), (dark, 0, soft), (dark + .35, 1, "")])
    motion.move("old", "opacity:0;", opacity=[(0, 1, "linear"), (dark, 1, "linear"), (dark + .25, 0, "")])
    motion.move("lit", f"opacity:{HALF};", opacity=[(0, 1, "linear"), (dark, 1, soft), (dark + .35, HALF, "")])
    light = at(time["light"])
    motion.move("come", opacity=[(0, 0, "linear"), (BACK / 2, 0, soft), (BACK, 1, "")])
    motion.move("page", opacity=[(0, 1, soft), (BACK / 2, 0, "linear"), (light, 0, "cubic-bezier(.3,0,.3,1)"), (light + LIT, 1, "")])

    # ---- the twelve: from their place in the feed to their place on the page
    place, twelve, names = homes(panels, cell, cw, ch, cols, rows, W, H), [], []
    f0, f1 = at(time["fall"][0]), time["fall"][1]
    ease = "cubic-bezier(.3,0,.1,1)"
    for i in sorted(range(12), key=lambda i: -i):  # the first one lies on top
        v, p, c = VIDEOS[i], panels[i], panels[i]["crop"]
        _, l, t, w = source(v["id"])
        gx, gy = cell(place[i])
        kg, kp = cw / w, c["W"] / v["size"][0]
        d = CUT * p["h"] / 2
        corner = [(p["x"] - (d if p["sl"] else 0), p["y"]), (p["x"] + p["w"] - (d if p["sr"] else 0), p["y"]), (p["x"] + p["w"] + (d if p["sr"] else 0), p["y"] + p["h"]), (p["x"] + (d if p["sl"] else 0), p["y"] + p["h"])]
        t0 = f0 + f1 * min(1, max(.12, (p["y"] + p["h"] * .3) / H)) ** .62  # the tip of the cut falls faster and faster; a row moves when it is hit
        # The frame and the picture move apart, each on its own element: Safari misplaces a clip on an element that is also scaled
        spot = lambda x, y, k: f"translate({num(x)}px,{num(y)}px) scale({k:.4f})"
        here, there = spot(p["x"] + c["left"], p["y"] + c["top"], kp), spot(gx - l * kg, gy - t * kg, kg)
        clip, box = poly([q for q in corner for _ in range(5)]), poly(round_box(gx, gy, cw, ch, s["r"]))
        motion.move(f"t{i}", f"transform:{here};", transform=[(0, there, ""), (t0, there, ease), (t0 + MOVE, here, "")])
        motion.move(f"w{i}", f"clip-path:{clip};", clip_path=[(0, box, ""), (t0, box, ease), (t0 + MOVE, clip, "")])
        inside = f'<rect width="{v["size"][0]}" height="{v["size"][1]}" fill="#000"/><use class="lit" href="#{v["id"]}"/>'  # nothing shines through a dimmed picture
        twelve.append(f'<g class="w{i}">{EMPTY}<g class="t{i}">{inside}</g></g>')
        names.append(f'<g class="old" transform="translate({num(gx)} {num(gy)})">{small(v["id"], i + 40, cw, ch, s)}</g>')

    # ---- the cut, and the page as the guide draws it
    c = lay["cut"]
    x = lambda y: c["x0"] + CUT * (y - c["top"])
    end = min(H, c["end"])
    top = -60  # above the frame, because the feed still moves a little when the cut begins to fall
    long = math.hypot(end - top, (end - top) * CUT)
    motion.move("fall", f"stroke-dasharray:{num(long)} {num(long)};", stroke_dashoffset=[(0, num(long), "linear"), (f0, num(long), "cubic-bezier(.5,.05,.85,.6)"), (f0 + f1, 0, "")])
    line = f'<path class="fall" d="M{num(x(top))} {top}L{num(x(end))} {num(end)}" stroke="{BONE}" stroke-width="{3 if which == "wide" else 2.6}"/>'
    shot = Image.open(WORK / f"{which}.png")
    page = f'<image class="page" width="{W}" height="{H}" preserveAspectRatio="none" href="{webp(shot, W * dense * 1.1, 82)}"/>'

    if lay["cut"]["top"] > 0:  # where the first video stands alone, the cut begins under it
        twelve[-1], line = line + twelve[-1], ""
    body = f'<rect class="night" width="{W}" height="{H}" fill="#000"/>\n<g class="come"><g class="feed" fill="{FEED}">{"".join(tiles)}</g></g>\n<g class="feed"><g fill="{FEED}">{"".join(names)}</g>{"".join(twelve)}</g>\n{line}\n{page}'
    out = svg(W, H, "A feed of videos runs. A slanted cut stops it, twelve videos are left, and the light rests on one.", motion, defs, body)
    file = OUT / f"{name or s['file']}.svg"
    file.write_text(out)
    print(f"{file.name}: timing {timing}, {len(out) / 1e6:.2f} MB, {len(zlib.compress(out.encode(), 6)) / 1e6:.2f} MB as GitHub sends it. The cut has landed after {time['fall'][0] + f1:.2f} s, nothing moves after {time['light'] + LIT:.2f} s. Places {place}")


if __name__ == "__main__":
    chosen = sys.argv[4] if len(sys.argv) > 4 else "cut"
    if chosen == "try":
        for t in TIMINGS:
            film("wide", t, f"try-{t}")
    else:
        film("wide", chosen), film("phone", chosen)

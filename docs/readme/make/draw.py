"""What every moving picture of the README shares: words as outlines, pictures inside the file, and movement that comes back.

A picture moves a few times and then never again. Each time it begins and ends on its last frame, and between two times nothing runs at
all. So a viewer that cannot animate, or a reader who asked for less movement, sees the last frame.
"""
import base64
import io
import math

import uharfbuzz as hb
from fontTools.pens.basePen import BasePen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from PIL import Image

BONE = "#f4f0e7"
FINE = 'transform="scale(.05)"'
CALM = "@media (prefers-reduced-motion:reduce){*{animation:none!important}}"
num = lambda v: f"{v:.2f}".rstrip("0").rstrip(".")


def webp(im, width=None, quality=80):
    """A picture as a data address, at most `width` pixels wide."""
    im = (Image.open(im) if not isinstance(im, Image.Image) else im).convert("RGB")
    if width and im.width > width:
        im = im.resize((round(width), round(width * im.height / im.width)), Image.LANCZOS)
    buf = io.BytesIO()
    im.save(buf, "WEBP", quality=quality, method=6)
    return "data:image/webp;base64," + base64.b64encode(buf.getvalue()).decode()


class Short(BasePen):
    """An outline in steps from point to point, in twentieths of a unit: a quarter of the size of a plain path."""

    def __init__(self, glyphs):
        super().__init__(glyphs)
        self.out, self.at = [], (0, 0)

    def step(self, letter, *points):
        x, y = self.at
        to = [(round(px * 20), round(py * 20)) for px, py in points]
        flat = "".join(f"{v}" if v < 0 or not k else f" {v}" for k, v in enumerate(n for px, py in to for n in (px - x, py - y)))
        self.out.append(letter + flat)
        self.at = to[-1]

    def _moveTo(self, p):
        self.step("m", p)
        self.start = self.at

    def _lineTo(self, p):
        self.step("l", p)

    def _curveToOne(self, a, b, c):
        self.step("c", a, b, c)

    def _qCurveToOne(self, a, b):
        self.step("q", a, b)

    def _closePath(self):
        self.out.append("z")
        self.at = self.start


class Type:
    """Words as outlines, so that they look the same everywhere."""

    def __init__(self, file):
        self.tt = TTFont(file)
        self.glyphs, self.names = self.tt.getGlyphSet(), self.tt.getGlyphOrder()
        self.font = hb.Font(hb.Face(hb.Blob.from_file_path(str(file))))
        self.em = self.tt["head"].unitsPerEm

    def shape(self, text):
        buf = hb.Buffer()
        buf.add_str(text)
        buf.guess_segment_properties()
        hb.shape(self.font, buf)
        return list(zip(buf.glyph_infos, buf.glyph_positions))

    def width(self, text, size):
        return sum(p.x_advance for _, p in self.shape(text)) * size / self.em

    def path(self, text, size, x, base):
        """In twentieths of a unit: draw it inside scale(.05)."""
        pen, at, k = Short(self.glyphs), x, size / self.em
        for info, pos in self.shape(text):
            self.glyphs[self.names[info.codepoint]].draw(TransformPen(pen, (k, 0, 0, -k, at + pos.x_offset * k, base)))
            at += pos.x_advance * k
        return f"M0 0{''.join(pen.out)}"

    def wrap(self, text, size, width, most):
        lines, now = [], ""
        for word in text.split():
            longer = f"{now} {word}".strip()
            if self.width(longer, size) <= width:
                now = longer
                continue
            lines.append(now)
            now = word
        lines.append(now)
        if len(lines) > most:
            last = " ".join(lines[most - 1:])
            while self.width(last + "…", size) > width:
                last = last[:-1].rstrip()
            lines = lines[: most - 1] + [last + "…"]
        return lines


class Motion:
    """Tracks over one play of `length` seconds, played at each of `starts`. The last value of a track is where the element rests."""

    def __init__(self, length, starts):
        self.length, self.starts, self.css, self.count = length, starts, [], 0

    def move(self, cls, base="", plays=None, **tracks):
        """tracks: property = [(second, value, easing to the next), ...], with _ for - in the name. plays: only so many of the first plays."""
        names = []
        for prop, stops in tracks.items():
            name = f"k{self.count}"
            self.count += 1
            names.append(name)
            stops = [(0, stops[0][1], "")] * (stops[0][0] > 0) + list(stops) + [(self.length, stops[-1][1], "")] * (stops[-1][0] < self.length)
            frames = "".join(f"{t / self.length * 100:.3f}".rstrip("0").rstrip(".") + f"%{{{prop.replace('_', '-')}:{v}{';animation-timing-function:' + e if e else ''}}}" for t, v, e in stops)
            self.css.append(f"@keyframes {name}{{{frames}}}")
        runs = [(n, s) for s in self.starts[:plays] for n in names]
        self.css.append(f".{cls}{{{base}animation:{','.join(f'{n} {num(self.length)}s linear {num(s)}s' for n, s in runs)}}}")

    def style(self):
        return f"<style>{''.join(self.css)}{CALM}</style>"


FAR = 4000  # a clip is measured from the corner of what it clips, so every clipped group holds an empty box that starts here
EMPTY = f'<path d="M{-FAR} {-FAR}H{FAR * 2}V{FAR * 2}H{-FAR}Z"/>'
poly = lambda pts: "polygon(" + ",".join(f"{num(x + FAR)}px {num(y + FAR)}px" for x, y in pts) + ")"


def round_box(x, y, w, h, r):
    """A box with round corners as 20 points, so that it can turn into a panel of the page."""
    pts = []
    for cx, cy, a in ((x + r, y + r, 180), (x + w - r, y + r, 270), (x + w - r, y + h - r, 0), (x + r, y + h - r, 90)):
        pts += [(cx + r * math.cos(math.radians(a + k * 22.5)), cy + r * math.sin(math.radians(a + k * 22.5))) for k in range(5)]
    return pts


def svg(w, h, title, motion, defs, body):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" fill="none">\n<title>{title}</title>\n{motion.style()}\n<defs>{chr(10).join(defs)}</defs>\n{body}\n</svg>\n'

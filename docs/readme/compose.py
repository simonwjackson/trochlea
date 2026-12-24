#!/usr/bin/env nix
#!nix shell --impure --expr ``with import (builtins.getFlake "nixpkgs") {}; python3.withPackages (p: [ p.pillow ])`` --command python3
"""Compose the README pictures from the rendered pages.

    compose.py PAGES FONTS OUT

Writes masthead-dark.webp, masthead-light.webp, first-page.webp and watching.webp, with transparent, rounded corners,
so that they sit on GitHub's dark and light page.
"""
import pathlib
import sys

from PIL import Image, ImageDraw, ImageFilter, ImageFont

PAGES, FONTS, OUT = (pathlib.Path(p) for p in sys.argv[1:4])
OUT.mkdir(parents=True, exist_ok=True)
CUT = 0.1405  # tan 8 degrees, the one cut
page = lambda name: Image.open(PAGES / name / "latest.png").convert("RGB")


def rounded(image, radius, edge):
    """Round the corners and draw a thin edge, at four times the size for smooth curves."""
    w, h = image.size
    big = Image.new("L", (w * 4, h * 4), 0)
    ImageDraw.Draw(big).rounded_rectangle((0, 0, w * 4 - 1, h * 4 - 1), radius * 4, fill=255)
    mask = big.resize((w, h), Image.LANCZOS)
    ring = Image.new("L", (w * 4, h * 4), 0)
    ImageDraw.Draw(ring).rounded_rectangle((4, 4, w * 4 - 5, h * 4 - 5), radius * 4 - 4, outline=255, width=9)
    out = image.convert("RGBA")
    out.paste(Image.new("RGBA", (w, h), edge), (0, 0), ring.resize((w, h), Image.LANCZOS).point(lambda v: v * edge[3] // 255))
    out.putalpha(mask)
    return out


def save(image, name, quality=88):
    image.save(OUT / name, "WEBP", quality=quality, alpha_quality=95, method=6)
    print(name, image.size, (OUT / name).stat().st_size // 1024, "KiB")


EDGE = (150, 143, 132, 90)
save(rounded(page("first-rest-1280x800").resize((2000, 1250), Image.LANCZOS), 26, EDGE), "first-page.webp")
save(rounded(page("watch-controls-995x450"), 40, EDGE), "watching.webp")

W, H = 2000, 1090
desk = rounded(page("first-rest-1280x800").resize((1216, 760), Image.LANCZOS), 18, EDGE)
phone = page("first-light-5-450x995")
screen = rounded(phone.resize((420, round(420 * phone.height / phone.width)), Image.LANCZOS), 24, (0, 0, 0, 0))
phone = Image.new("RGB", (screen.width + 36, screen.height + 36), (8, 8, 9))  # a thin frame, so that no corner cuts the screen
phone.paste(screen, (18, 18), screen)
phone = rounded(phone, 44, (190, 183, 172, 150))
strong = str(FONTS / "AsapPage-Strong.ttf")
text = str(FONTS / "AsapPage-Text.ttf")
for theme, ink, quiet, shade in (("dark", "#F4F0E7", "#A5A29D", 150), ("light", "#17150F", "#5E5A52", 70)):
    canvas = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    x, y = W - desk.width - 4, 40
    canvas.alpha_composite(desk, (x, y))
    px, py = 676, H - phone.height - 34
    shadow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle((px - 6, py + 10, px + phone.width + 6, py + phone.height + 16), 52, fill=(0, 0, 0, shade))
    canvas.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(24)))
    canvas.alpha_composite(phone, (px, py))
    draw = ImageDraw.Draw(canvas)
    name, line = ImageFont.truetype(strong, 148), ImageFont.truetype(text, 46)
    left, base = 60, 520
    draw.text((left, base), "Trochlea", font=name, fill=ink, anchor="ls")
    for i, words in enumerate(("Twelve videos a day,", "and then it ends.")):
        draw.text((left + 4, base + 96 + i * 62), words, font=line, fill=quiet, anchor="ls")
    # the one cut, as it ends a page
    big = Image.new("L", (W * 2, H * 2), 0)
    top, foot, at = base - 260, base - 150, left + 8
    ImageDraw.Draw(big).line([(at * 2, top * 2), ((at + CUT * (foot - top)) * 2, foot * 2)], fill=255, width=9)
    canvas.paste(Image.new("RGBA", (W, H), ink), (0, 0), big.resize((W, H), Image.LANCZOS))
    save(canvas, f"masthead-{theme}.webp")

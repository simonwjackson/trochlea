#!/usr/bin/env nix
#!nix shell --impure --expr ``with import (builtins.getFlake "nixpkgs") {}; python3.withPackages (p: [ p.fonttools p.brotli ])`` --command python3
"""Cut the three static fonts of the app out of variable Asap, and measure their letters.

    fonts.py path/to/Asap[wdth,wght].ttf

Slint can ask a font for a weight, but not for a width. So each width is a font file of its own.
Writes fonts/*.ttf and layout/letters.json: how far each letter moves the pen, as a part of the type size.
"""
import json, pathlib, sys
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

HERE = pathlib.Path(__file__).resolve().parent.parent
FONTS = { # name: file, family, weight, width
    "text": ("AsapPage-Text.ttf", "Asap Page", 560, 80),
    "strong": ("AsapPage-Strong.ttf", "Asap Page", 680, 80),
    "tight": ("AsapPageTight-Text.ttf", "Asap Page Tight", 560, 75),
}
letters = {}
for key, (file, family, weight, width) in FONTS.items():
    font = instantiateVariableFont(TTFont(sys.argv[1]), {"wght": weight, "wdth": width})
    shown = 700 if weight > 600 else 500
    style = "Bold" if shown == 700 else "Medium"
    for record in list(font["name"].names):
        if record.nameID in (16, 17, 21, 22, 25): font["name"].removeNames(nameID=record.nameID)
    for number, text in ((1, family), (2, style), (3, f"{family} {style}"), (4, f"{family} {style}"), (6, f"{family.replace(' ', '')}-{style}")):
        font["name"].setName(text, number, 3, 1, 0x409)
    font["OS/2"].usWeightClass = shown
    font["OS/2"].usWidthClass = 5 # the width is in the family name, so no toolkit has to ask for it
    # Figures of equal width and full height are the only figures of the app: they become the default
    cmap, order = font.getBestCmap(), set(font.getGlyphOrder())
    for table in font["cmap"].tables:
        for code in range(0x30, 0x3a):
            for ending in (".tf", ".tnum", ".lf.tf", ".tlf"):
                if code in table.cmap and table.cmap[code] + ending in order: table.cmap[code] += ending
    font.save(HERE / "fonts" / file)
    metrics, em, cmap = font["hmtx"], font["head"].unitsPerEm, font.getBestCmap()
    letters[key] = {chr(c): round(metrics[g][0] / em, 3) for c, g in sorted(cmap.items()) if 0x20 <= c <= 0x24f or 0x2010 <= c <= 0x2122}
    print(file, len(cmap), "characters")
(HERE / "layout" / "letters.json").write_text(json.dumps(letters, ensure_ascii=False, separators=(",", ":")) + "\n")

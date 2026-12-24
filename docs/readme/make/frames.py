"""Hold a moving picture at exact times and draw a filmstrip.   frames.py FILE.svg OUT.png WIDTH STEP FROM TO [--ground=#ffffff] [--across=6]

Every cell is a frame of the real file, held at its time in seconds after it was loaded. The times must run forward.
"""
import io
import pathlib
import sys

from PIL import Image, ImageDraw
from playwright.sync_api import sync_playwright

args = [a for a in sys.argv[1:] if not a.startswith("--")]
opts = dict(a[2:].split("=") for a in sys.argv[1:] if a.startswith("--"))
file, out, width, step, first, last = pathlib.Path(args[0]), args[1], int(args[2]), *map(float, args[3:6])
svg, across = file.read_text(), int(opts.get("across", 6))
w, h = (int(v) for v in svg.split('viewBox="0 0 ')[1].split('"')[0].split())
height, times = round(width * h / w), [first + step * k for k in range(int((last - first) / step + 1.001))]
with sync_playwright() as p:
    browser = p.chromium.launch(args=["--disable-threaded-animation"])
    page = browser.new_page(viewport={"width": width, "height": height})
    page.set_content(f'<body style="margin:0;background:{opts.get("ground", "#0d1117")}">{svg.replace("<svg ", f"<svg style=width:{width}px;height:{height}px;display:block ", 1)}')
    hold = "t => document.getAnimations().forEach(a => { a.pause(); a.currentTime = t * 1000 })"
    page.evaluate(hold, times[0])
    page.wait_for_timeout(500)
    cells = []
    for t in times:
        page.evaluate(hold, t)
        page.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))")
        cells.append(Image.open(io.BytesIO(page.screenshot())).convert("RGB"))
    browser.close()
if len(cells) == 1:
    cells[0].save(out)
else:
    sheet = Image.new("RGB", (across * (width + 6) + 6, -(-len(cells) // across) * (height + 22) + 6), "#444")
    draw = ImageDraw.Draw(sheet)
    for k, (t, im) in enumerate(zip(times, cells)):
        x, y = 6 + k % across * (width + 6), 6 + k // across * (height + 22)
        sheet.paste(im, (x, y))
        draw.text((x + 2, y + height + 4), f"{t:.2f} s", fill="#fff")
    sheet.save(out, quality=88)

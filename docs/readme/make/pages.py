"""Photograph the pages of the guide that the README needs.   pages.py WORK"""
import pathlib
import sys

from playwright.sync_api import sync_playwright

WORK = pathlib.Path(sys.argv[1]).resolve()
BARE = ".handle,.tab{display:none!important}"  # the handle of the strip is drawn by action.py, because it moves
SHOTS = {  # name: (page, what to hide)
    "wide": ("first-rest-1280x800", ""), "phone": ("first-rest-486x860", ""),
    "tap-before": ("first-rest-820x1180", ""), "tap-after": ("first-light-4-820x1180", ""),
    "tap-phone-before": ("first-rest-486x1075", ""), "tap-phone-after": ("first-light-4-486x1075", ""),
    "skip-before": ("watch-before-1280x800", BARE), "skip-after": ("watch-noted-1280x800", BARE),
    "skip-phone-before": ("watch-before-486x1075", BARE), "skip-phone-after": ("watch-noted-486x1075", BARE),
    "pair-desk": ("first-light-7-1280x800", ""), "pair-phone": ("first-light-7-486x1075", ""),
}
with sync_playwright() as p:
    browser = p.chromium.launch(args=["--allow-file-access-from-files"])
    for name, (page_, hide) in SHOTS.items():
        w, h = map(int, page_.split("-")[-1].split("x"))
        page = browser.new_page(viewport={"width": w, "height": h}, device_scale_factor=2)
        page.goto(f"file://{WORK}/day/{page_}/page.html")
        page.wait_for_timeout(800)
        if hide:
            page.add_style_tag(content=hide)
        page.screenshot(path=WORK / f"{name}.png")
        page.close()
    browser.close()

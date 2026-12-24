#!/usr/bin/env nix
#!nix shell --impure --expr ``with import (builtins.getFlake "nixpkgs") {}; python3.withPackages (p: [ p.numpy p.opencv4 ])`` --command python3
"""Everything the app makes of a picture before it is shown, once for each picture.

    prepare.py MATERIAL [MODELS]

MATERIAL holds stills/ID.jpg and more/ID.jpg, and for a video that plays moments/NNN.jpg. Writes
  night/ID.jpg   the waiting picture, a photograph taken at night
  lit/ID.jpg     the picture under the light
  gone/ID.jpg    the picture of a watched video: no colour, and darker than anything that waits
  glow/ID.jpg    a small, very soft copy: the light that this picture throws on what is around it
  pictures.json  what the layout must know: size, faces, words, and the middle of a picture without a face
  strip.json     the face and the detail of every moment
MODELS is a folder for the two small models (YuNet finds faces, PP-OCRv3 finds words). They are fetched when missing.
"""
import concurrent.futures, json, os, pathlib, sys, urllib.request
import cv2
import numpy as np

ZOO = "https://media.githubusercontent.com/media/opencv/opencv_zoo/main/models/"
MODEL = {"faces.onnx": ZOO + "face_detection_yunet/face_detection_yunet_2023mar.onnx", "words.onnx": ZOO + "text_detection_ppocr/text_detection_en_ppocrv3_2023may.onnx"}
LUMA = np.array([.0722, .7152, .2126], np.float32) # OpenCV order: blue, green, red

# ---- the night copy
EXPOSURE, FACE = .47, .160             # how much light is left, and the linear light of a face at night
CONTRAST = 1.12
CALM, BURN, BRUSH = .10, .74, .11      # an area brighter than CALM is burned; the brush is 11 % of the height
LAMP = .8                              # the most a lamp may change a face, in natural log
FALL = .62                             # how much darker a bright wall is in the far corner
COLOUR, MOON = .74, np.array([1.42, 1.0, .74], np.float32)
FLOOR, ROOF = 15., 21.                 # the mean lightness (L*, 0 to 100) of every waiting picture lies between these two
WHITE = .68                            # how much of its light a large white area loses on top of that
BRIGHT = 78.                           # raising a dark picture never makes its brightest parts lighter than this
GONE, SEEN = 5.5, 36.                  # a watched picture: its mean lightness is never above GONE, and its brightest parts come up to SEEN, so that it is still recognised

# ---- room for the words that a picture brings
SMALL = .025                           # letters under this part of the height are texture, not words
ASIDE, ABOVE, MOST = .11, .10, .11     # words stand this far inside; a picture is continued by at most MOST on a side
STEADY = 10.                           # and only past an edge that is calm: no place in it is further than this from a soft gradient, in levels of 255
LINE, FRAME = 16., .75                 # and that has no frame: a line beside the edge, a step of LINE levels along FRAME of its length


def lightness(y): return np.where(y > .008856, 116 * np.cbrt(np.maximum(y, 0)) - 16, 903.3 * y) # L* of linear light
def light_of(l): return ((l + 16) / 116) ** 3 if l > 8 else l / 903.3


def night(bgr, faces, middle):
    """1 less light and more contrast. 2 bright areas are burned down with a soft brush. 3 a lamp brings faces to one
    level. 4 a bright wall falls off to the corners. 5 a quarter of the colour goes, and the grey turns a little blue."""
    h, w = bgr.shape[:2]
    linear = (bgr.astype(np.float32) / 255) ** 2.2
    light = np.maximum(linear @ LUMA, 1e-5)
    area = np.maximum(cv2.GaussianBlur(light, (0, 0), h * BRUSH), 1e-4)
    out = light ** CONTRAST * EXPOSURE * np.minimum(1, CALM / area) ** BURN
    ys, xs = np.mgrid[0:h, 0:w].astype(np.float32)
    tallest = max((f[3] for f in faces), default=0)
    people = [f for f in faces if f[3] >= tallest / 2]
    if people: middle = (np.mean([f[0] + f[2] / 2 for f in people]), np.mean([f[1] + f[3] / 2 for f in people]))
    mx, my = .5 + (middle[0] - .5) * .7, .5 + (middle[1] - .5) * .7
    far = np.clip(np.sqrt(((xs / w - mx) / .62) ** 2 + ((ys / h - my) / .72) ** 2), 0, 1.25) / 1.25
    out = out * (1 - np.clip((area - CALM) / .35, 0, 1) * FALL * far ** 2)
    lamp = np.zeros((h, w), np.float32)
    for x, y, fw, fh in people:
        d = np.sqrt(((xs - (x + fw / 2) * w) / (fw * w * .5)) ** 2 + ((ys - (y + fh / 2) * h) / (fh * h * .5)) ** 2)
        if not (d < .8).any(): continue
        gain = np.clip(np.log(FACE / np.median(out[d < .8])), -LAMP, LAMP) * np.exp(-(d / 1.45) ** 3)
        lamp = np.where(np.abs(gain) > np.abs(lamp), gain, lamp)
    out = out * np.exp(cv2.GaussianBlur(lamp, (0, 0), h * .02))
    # 6 every picture waits at about the same brightness: white slabs are held down, then the whole is brought between FLOOR and ROOF
    pale = np.clip((area - .28) / .3, 0, 1) * np.clip(1.6 - 4 * (linear.max(2) - linear.min(2)), 0, 1) # a white slab, not a bright face or a sky
    out = out * (1 - WHITE * cv2.GaussianBlur(pale.astype(np.float32), (0, 0), h * .03))
    for _ in range(6):
        mean, top = float(lightness(out).mean()), max(1e-3, float(np.percentile(out, 98.5))); goal = min(ROOF, max(FLOOR, mean))
        gain = light_of(goal + 2) / light_of(mean + 2); out = out * (min(gain, max(1, light_of(BRIGHT) / top)) if gain > 1 else gain) # a picture that is black by nature stays black
    colour = out[..., None] * (linear / light[..., None] * COLOUR + MOON * (1 - COLOUR))
    return (np.clip(colour, 0, 1) ** (1 / 2.2) * 255).astype(np.uint8)


def gone(dark):
    """A watched picture is spent: the night copy without its colour, flat, and at one low level."""
    grey = (dark.astype(np.float32) / 255) ** 2.2 @ LUMA
    grey = grey * light_of(SEEN) / max(1e-4, float(np.percentile(grey, 98.5)))
    for _ in range(6): mean = float(lightness(grey).mean()); grey = grey * (light_of(GONE) / light_of(mean) if mean > GONE else 1)
    grey = np.minimum(grey, light_of(SEEN + 4)); return cv2.merge([(np.clip(grey, 0, 1) ** (1 / 2.2) * 255).astype(np.uint8)] * 3)


GLOWS, WALL = .46, .030
def glow(bright):
    """What a lit picture throws on the wall beside it: its own colours, spread out and a little stronger."""
    small = cv2.resize(bright, (32, 18), interpolation=cv2.INTER_AREA).astype(np.float32) / 255; small = cv2.GaussianBlur(small, (0, 0), 3.2)
    grey = (small @ LUMA)[..., None]; small = np.clip(grey + (small - grey) * 1.35, 0, 1); top = float(np.percentile(small.max(2), 90)); small = np.clip(small * (.86 / max(top, .12)), 0, 1)
    # quiet words stand on this light: where the page lays it on, at GLOWS, it never gets lighter than WALL, so that they keep 4.5 to 1
    light = ((small * GLOWS) ** 2.2 @ LUMA)[..., None]; return (small * np.minimum(1, (WALL / np.maximum(light, 1e-5)) ** (1 / 2.2)) * 255).astype(np.uint8)


def matters(bgr, people, found):
    """Where the picture says something, on a grid of 32 x 18, 0 to 99: what stands out from the whole picture in colour or
    lightness, faces, and words. A crop is judged by how much of this it keeps, and by what its edges cut through."""
    lab = cv2.cvtColor(cv2.resize(bgr, (320, 180), interpolation=cv2.INTER_AREA).astype(np.float32) / 255, cv2.COLOR_BGR2LAB)
    out = np.linalg.norm(cv2.GaussianBlur(lab, (0, 0), 2) - np.median(lab.reshape(-1, 3), axis=0), axis=2); fine = cv2.GaussianBlur(np.abs(lab[..., 0] - cv2.GaussianBlur(lab[..., 0], (0, 0), 5)), (0, 0), 5)
    out = np.clip(out / max(1e-3, np.percentile(out, 97)), 0, 1) * .6 + np.clip(fine / max(1e-3, np.percentile(fine, 97)), 0, 1) * .4
    for x, y, w, h in people: out[max(0, int((y - .15 * h) * 180)):int((y + 1.1 * h) * 180), max(0, int(x * 320)):int((x + w) * 320)] = 1.6
    for l, t, r, b in found: out[int(t * 180):int(np.ceil(b * 180)), int(l * 320):int(np.ceil(r * 320))] = 1.2
    grid = cv2.resize(out, (32, 18), interpolation=cv2.INTER_AREA) ** 1.6; return [int(v) for v in np.clip(grid / max(1e-3, grid.max()) * 99, 0, 99).reshape(-1)]


def lit(bgr):
    """The picture as it came, with a little more brightness, contrast and colour."""
    a = np.clip(bgr.astype(np.float32) / 255 * 1.05, 0, 1)
    a = a * .72 + a * a * (3 - 2 * a) * .28
    grey = (a @ LUMA)[..., None]
    out = np.clip(grey + (a - grey) * 1.06, 0, 1)
    # a picture that is mostly white must not outshine Play, the brightest thing on the page. Its white goes down to 92 %, which still
    # reads as white on black. Lower than that it turns grey
    mean = float((out ** 2.2 @ LUMA).mean()); return (out * (1 - .08 * np.clip((mean - .35) / .25, 0, 1)) * 255).astype(np.uint8)


def bars(bgr):
    """Black bars are no part of a picture: pure black, the same on both sides, with a sharp edge."""
    dark = cv2.cvtColor(bgr, cv2.COLOR_BGR2GRAY); h, w = dark.shape
    def bar(lines, length):
        n = 0
        while n < length // 3 and lines[n].max() < 30: n += 1
        return n if n >= length * .03 and (lines[min(n + 3, length - 1)] > 24).mean() > .6 else 0
    t, b, l, r = bar(dark, h), bar(dark[::-1], h), bar(dark.T, w), bar(dark.T[::-1], w)
    if abs(t - b) > h * .015: t = b = 0
    if abs(l - r) > w * .015: l = r = 0
    return bgr[t:h - b, l:w - r]


def faces(model, bgr, sure=.7):
    h, w = bgr.shape[:2]
    found = cv2.FaceDetectorYN.create(str(model), "", (w, h), sure).detect(bgr)[1]
    out = [dict(box=[float(v) for v in (f[0] / w, f[1] / h, f[2] / w, f[3] / h)], eye=float((f[5] + f[7]) / 2 / h)) for f in (found if found is not None else [])]
    return sorted(out, key=lambda f: -f["box"][2] * f["box"][3])


def covered(a, b): # how much of a lies in b
    w = min(a[0] + a[2], b[0] + b[2]) - max(a[0], b[0]); h = min(a[1] + a[3], b[1] + b[3]) - max(a[1], b[1])
    return max(0, w) * max(0, h) / max(1e-9, a[2] * a[3])


def words(model, bgr):
    """Boxes around words, tightened to the letters: [left, top, right, bottom]."""
    finder = cv2.dnn.TextDetectionModel_DB(cv2.dnn.readNet(str(model)))
    finder.setBinaryThreshold(.3); finder.setPolygonThreshold(.5); finder.setMaxCandidates(200); finder.setUnclipRatio(2.0)
    def at(size):
        finder.setInputParams(1 / 255.0, size, (122.67891434, 116.66876762, 104.00698793))
        for quad in finder.detect(cv2.resize(bgr, size))[0]:
            quad = np.array(quad, float) / size
            (x0, y0), (x1, y1) = np.maximum(quad.min(0), 0), np.minimum(quad.max(0), 1)
            yield [x0, y0, x1 - x0, y1 - y0]
    boxes = list(at((1280, 736)))
    boxes += [b for b in at((640, 384)) if b[3] >= .03 and max([covered(b, a) for a in boxes] or [0]) < .6] # large letters are found in a small picture
    for wide in at((320, 192)): # a very small picture shows a line as one piece, and says how far it goes
        for k, b in enumerate(boxes):
            if covered(b, wide) > .7 and wide[3] < 1.9 * b[3] and b[3] >= .03:
                x0, x1 = min(b[0], wide[0]), max(b[0] + b[2], wide[0] + wide[2]); boxes[k] = [x0, b[1], x1 - x0, b[3]]
    # the finder draws loosely. Letters have hard edges, the ground behind them mostly not
    image = bgr.astype(np.float32); h, w = image.shape[:2]
    edge = np.max(np.abs(cv2.Sobel(image, cv2.CV_32F, 1, 0)) + np.abs(cv2.Sobel(image, cv2.CV_32F, 0, 1)), axis=2)
    out = []
    for x, y, bw, bh in sorted(boxes, key=lambda b: b[1]):
        x0, y0, x1, y1 = int(x * w), int(y * h), min(w, int(np.ceil((x + bw) * w))), min(h, int(np.ceil((y + bh) * h)))
        part = edge[y0:y1, x0:x1]
        if part.size == 0: continue
        hard = part > max(90, np.percentile(part, 97) * .45)
        rows, cols = hard.mean(1), hard.mean(0)
        r, c = np.nonzero(rows > .18 * np.percentile(rows, 90))[0], np.nonzero(cols > .10 * np.percentile(cols, 90))[0]
        if len(r) and len(c) and (r[-1] - r[0]) > .4 * len(rows): x0, x1, y0, y1 = x0 + c[0], x0 + c[-1] + 1, y0 + r[0], y0 + r[-1] + 1
        if (y1 - y0) / h >= SMALL: out.append([x0 / w, y0 / h, x1 / w, y1 / h])
    return out


def margin(found, people):
    """Words that stand too near the edge of their own picture want room: the picture would be continued there, but never beside a face that touches the edge."""
    tallest = max((f[3] for f in people), default=0); people = [f for f in people if f[3] >= .6 * tallest]
    near = [min([1.] + [b[0] for b in found]), min([1.] + [b[1] for b in found]), min([1.] + [1 - b[2] for b in found]), min([1.] + [1 - b[3] for b in found])]
    held = [any(f[0] < .02 for f in people), any(f[1] < .02 for f in people), any(f[0] + f[2] > .98 for f in people), any(f[1] + f[3] > .98 for f in people)]
    return [0 if h else min(MOST, max(0, want - n)) for n, want, h in zip(near, (ASIDE, ABOVE, ASIDE, ABOVE), held)]


def calm(bgr, side, deep):
    """May the picture be continued past this edge (0 left, 1 top, 2 right, 3 bottom)? Only where nobody can see it: the part that the mirror
    repeats, `deep` px and at least 2 % of the height, is one colour or a soft gradient along the whole edge, and no frame runs beside it.
    Letters, a logo or a thing in that part make it not calm. Then the picture stays as its maker made it, also when its words touch its edge."""
    h, w = bgr.shape[:2]; edge = np.ascontiguousarray([np.rot90(bgr, -1), bgr, np.rot90(bgr), bgr[::-1]][side]).astype(np.float32) # the edge is the first line now
    still = lambda part, much: cv2.GaussianBlur(part, (0, 0), much * h, borderType=cv2.BORDER_REPLICATE) # past its end a line goes on as it ends
    strip = still(edge[:max(deep, round(.02 * h))], .002)
    if np.abs(strip - still(strip, .08)).max() >= STEADY: return False
    near = still(edge[:round(.14 * edge.shape[0])], .002); step = max(2, round(.008 * h))
    return (np.abs(near[step:] - near[:-step]).max(2) > LINE).mean(1).max() < FRAME


def room_for(bgr, found, people):
    """The margin that the words want, where the edge allows it."""
    h, w = bgr.shape[:2]; free = [min([1.] + [x[0] for x in found]), min([1.] + [x[1] for x in found]), min([1.] + [1 - x[2] for x in found]), min([1.] + [1 - x[3] for x in found])]
    return [m if m and calm(bgr, side, min(round(m * k), max(2, int(f * k) - 8))) else 0 for side, (m, f, k) in enumerate(zip(margin(found, people), free, (w, h, w, h)))]


def continued(bgr, room, found):
    """The picture goes on past its edge as a mirror of the strip that holds no letter, back and forth, and only a little softer the
    farther out. A strip that is drawn out, or blurred at once, shows as a band as soon as light falls on it."""
    h, w = bgr.shape[:2]; l, t, r, b = [round(m * k) for m, k in zip(room, (w, h, w, h))]
    if not (l or t or r or b): return bgr
    free = [min([1.] + [x[0] for x in found]), min([1.] + [x[1] for x in found]), min([1.] + [1 - x[2] for x in found]), min([1.] + [1 - x[3] for x in found])]
    fl, ft, fr, fb = [max(2, int(f * k) - 8) for f, k in zip(free, (w, h, w, h))]
    def mirror(n, strip): d = np.arange(1, n + 1) % (2 * strip); return np.where(d < strip, d, 2 * strip - 1 - d) # how far inside each step outside lands
    xs = np.concatenate([mirror(l, fl)[::-1], np.arange(w), w - 1 - mirror(r, fr)]); ys = np.concatenate([mirror(t, ft)[::-1], np.arange(h), h - 1 - mirror(b, fb)])
    out = bgr[ys][:, xs].astype(np.float32); H, W = out.shape[:2]; gy, gx = np.mgrid[0:H, 0:W].astype(np.float32)
    far = np.maximum.reduce([l - gx, t - gy, gx - (l + w - 1), gy - (t + h - 1), np.zeros((H, W), np.float32)]); inside = (far > 0).astype(np.float32)[..., None]
    for blur, start in ((3, 6), (9, 34)): # the margin is softened with itself, so that no letter leaks out
        soft = cv2.GaussianBlur(out * inside, (0, 0), blur) / np.maximum(cv2.GaussianBlur(inside, (0, 0), blur), 1e-3).reshape(H, W, 1); k = np.clip((far - start) / 40, 0, 1)[..., None]; out = out * (1 - k) + soft * k
    return out.astype(np.uint8)


def detail(bgr):
    """The middle of the busiest part."""
    grey = cv2.GaussianBlur(cv2.cvtColor(cv2.resize(bgr, (320, 180)), cv2.COLOR_BGR2GRAY).astype(np.float32), (0, 0), 1.5)
    busy = cv2.magnitude(cv2.Sobel(grey, cv2.CV_32F, 1, 0), cv2.Sobel(grey, cv2.CV_32F, 0, 1)); ys, xs = np.mgrid[0:180, 0:320]
    return [float((busy * xs).sum() / busy.sum() / 320), float((busy * ys).sum() / busy.sum() / 180)]


short = lambda v: [short(x) for x in v] if isinstance(v, (list, tuple)) else {k: short(x) for k, x in v.items()} if isinstance(v, dict) else round(v, 4) if isinstance(v, float) else v


def picture(root, models, path):
    cv2.setNumThreads(1)
    bgr = bars(cv2.imread(str(path)))
    found, people = words(models / "words.onnx", bgr), faces(models / "faces.onnx", bgr)
    room = room_for(bgr, found, [f["box"] for f in people]); l, t, r, b = room; W, H = 1 + l + r, 1 + t + b
    image = continued(bgr, room, found); mx, my = detail(bgr)
    known = dict(size=[image.shape[1], image.shape[0]], faces=[dict(box=[(f["box"][0] + l) / W, (f["box"][1] + t) / H, f["box"][2] / W, f["box"][3] / H], eye=(f["eye"] + t) / H) for f in people],
                 words=[[(x0 + l) / W, (y0 + t) / H, (x1 + l) / W, (y1 + t) / H] for x0, y0, x1, y1 in found], detail=[(mx + l) / W, (my + t) / H], own=[l / W, t / H, (1 + l) / W, (1 + t) / H]) # own: where the picture itself lies, without its margin
    dark, bright = night(image, [f["box"] for f in known["faces"]], known["detail"]), lit(image); known["matters"] = matters(image, [f["box"] for f in known["faces"]], known["words"])
    for folder, copy in (("night", dark), ("lit", bright), ("gone", gone(dark)), ("glow", glow(bright))): cv2.imwrite(str(root / folder / path.name), copy, [cv2.IMWRITE_JPEG_QUALITY, 90])
    return path.stem, short(known)


def moment(root, models, path):
    cv2.setNumThreads(1)
    bgr = cv2.imread(str(path)); people = faces(models / "faces.onnx", bgr, .8)
    cv2.imwrite(str(root / "moments-night" / path.name), night(bgr, [f["box"] for f in people if f["box"][3] >= .2], (.5, .5)), [cv2.IMWRITE_JPEG_QUALITY, 90])
    small = cv2.resize(bgr, (8, 5), interpolation=cv2.INTER_AREA)
    return int(path.stem), short(dict(face=people[0]["box"] if people else None, contrast=float(bgr.std()), look=[int(v) for v in small.reshape(-1)]))


if __name__ == "__main__":
    root = pathlib.Path(sys.argv[1]).resolve(); models = pathlib.Path(sys.argv[2] if len(sys.argv) > 2 else root / "models").resolve()
    for folder in (models, root / "night", root / "lit", root / "gone", root / "glow"): folder.mkdir(parents=True, exist_ok=True)
    for name, url in MODEL.items():
        if not (models / name).exists(): (models / name).write_bytes(urllib.request.urlopen(url, timeout=60).read())
    os.nice(10); stills = sorted([*(root / "stills").glob("*.jpg"), *(root / "more").glob("*.jpg")])
    if (root / "wanted.json").exists(): wanted = set(json.loads((root / "wanted.json").read_text())); stills = [p for p in stills if p.stem in wanted or p.parent.name == "more"]
    with concurrent.futures.ProcessPoolExecutor(6) as pool:
        done = dict(pool.map(picture, *zip(*[(root, models, p) for p in stills])))
        (root / "pictures.json").write_text(json.dumps(done, separators=(",", ":")) + "\n"); print(len(done), "pictures")
        if (root / "moments").exists():
            (root / "moments-night").mkdir(exist_ok=True)
            all_ = sorted(pool.map(moment, *zip(*[(root, models, p) for p in sorted((root / "moments").glob("*.jpg"))])))
            (root / "strip.json").write_text(json.dumps([m for _, m in all_], separators=(",", ":")) + "\n"); print(len(all_), "moments")

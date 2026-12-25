# Third-party parts

Every bundled font, model and picture is listed here with its source and licence.

| Own work | Made with | Licence |
|---|---|---|
| The icon, `packaging/trochlea.svg` | drawn by a script from the numbers of the design guide | GPL-3.0-or-later, as the source |
| Pictures in `tests/material` | drawn by a script for this project | GPL-3.0-or-later, as the source |

| From others | Where | Source | Licence |
| --- | --- | --- | --- |
| Pictures of the invented day | `material/` | Library of Congress, NASA, USGS, U.S. Army, U.S. Patent Office and Cleveland Museum of Art. [material](../material/README.md) lists every picture | Public domain, [CC0 1.0](../LICENSES/CC0-1.0.txt), or no known restrictions |
| The model that finds faces, YuNet (2023mar). Only the description of its size was changed, so that it takes any picture | `crates/pictures/models/faces.onnx` | [OpenCV Zoo](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) | [MIT](../LICENSES/MIT-YuNet.txt), Shiqi Yu |
| The key that signs yt-dlp's releases, and one signed list for a test | `crates/stream/src/yt-dlp-key.asc`, `crates/stream/tests/release/` | [yt-dlp](https://github.com/yt-dlp/yt-dlp) | [Unlicense](https://github.com/yt-dlp/yt-dlp/blob/master/LICENSE), public domain |
| The model that finds words, PP-OCRv3 text detection for English (2023may), unchanged | `crates/pictures/models/words.onnx` | [OpenCV Zoo](https://github.com/opencv/opencv_zoo/tree/main/models/text_detection_ppocr) | [Apache 2.0](../LICENSES/Apache-2.0-PaddleOCR.txt), PaddlePaddle Authors |
| Asap 3.002, cut to three fixed widths and weights and renamed Asap Page | `docs/design/fonts/`, and the same files in `crates/layout/fonts/` | [Omnibus-Type/Asap](https://github.com/Omnibus-Type/Asap) | [OFL 1.1](../LICENSES/OFL-1.1-Asap.txt) |
| Icons, some redrawn | `docs/design/draw/parts.js` | [Lucide](https://lucide.dev) | ISC, see [the licence](https://github.com/lucide-icons/lucide/blob/main/LICENSE) |

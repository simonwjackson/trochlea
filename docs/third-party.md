# Third-party parts

Every bundled font, model and picture is listed here with its source and licence.

| Own work | Made with | Licence |
|---|---|---|
| Pictures in `tests/material` | drawn by a script for this project | GPL-3.0-or-later, as the source |

| From others | Where | Source | Licence |
| --- | --- | --- | --- |
| Pictures of the invented day | `material/` | Library of Congress, NASA, USGS, U.S. Army, U.S. Patent Office and Cleveland Museum of Art. [material](../material/README.md) lists every picture | Public domain, [CC0 1.0](../LICENSES/CC0-1.0.txt), or no known restrictions |
| The model that finds faces, YuNet (2023mar). Only the description of its size was changed, so that it takes any picture | `crates/pictures/models/faces.onnx` | [OpenCV Zoo](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) | [MIT](../LICENSES/MIT-YuNet.txt), Shiqi Yu |
| The model that finds words, PP-OCRv3 text detection for English (2023may), unchanged | `crates/pictures/models/words.onnx` | [OpenCV Zoo](https://github.com/opencv/opencv_zoo/tree/main/models/text_detection_ppocr) | [Apache 2.0](../LICENSES/Apache-2.0-PaddleOCR.txt), PaddlePaddle Authors |

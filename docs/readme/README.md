# README pictures

These pictures show the design, not a running app. They were drawn by the layout and drawing code of the design guide, with the [invented day](../../material/README.md). Once the app runs, pictures of the real app replace them.

| File | What it is |
| --- | --- |
| `masthead-dark.webp`, `masthead-light.webp` | The opening: name, promise, a phone and a desktop window |
| `first-page.webp` | The first page in a window of 1280 × 800 |
| `light.webp` | A loop of 7 seconds: the light moves over the phone's first page and comes back |
| `watching.webp` | A video with its controls, on a phone held sideways |

GitHub picks the dark or light opening through `<picture>`. The pictures have transparent, rounded corners, so they sit on either page.

[`compose.py`](compose.py) puts the opening together and rounds the corners.

"""Печатает снимки экрана в журнал сборки, а из журнала собирает их обратно: файлы сборки доступны не отовсюду.

    python3 tests/device/shots.py               # печать всего из tests/device/shots
    python3 tests/device/shots.py job.log out/  # собрать из журнала
"""

import base64
import glob
import io
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
CHUNK = 6000


def put():
    from PIL import Image

    for path in sorted(glob.glob(os.path.join(HERE, "shots", "*.png"))):
        out = io.BytesIO()
        name = os.path.splitext(os.path.basename(path))[0]
        # Превью виджетов идут в приложение: без потерь и с прозрачными углами.
        if name.startswith("превью"):
            Image.open(path).save(out, "WEBP", lossless=True)
            name += ".webp"
        else:
            Image.open(path).convert("RGB").save(out, "JPEG", quality=84)
            name += ".jpg"
        text = base64.b64encode(out.getvalue()).decode()
        for i in range(0, len(text), CHUNK):
            print(f"##снимок {name} {text[i:i + CHUNK]}")


def get(log, folder):
    os.makedirs(folder, exist_ok=True)
    parts = {}
    with open(log, encoding="utf-8", errors="replace") as f:
        for line in f:
            m = re.search(r"##снимок (\S+) ([A-Za-z0-9+/=]+)\s*$", line)
            if m:
                parts.setdefault(m.group(1), []).append(m.group(2))
    for name, chunks in parts.items():
        with open(os.path.join(folder, name), "wb") as f:
            f.write(base64.b64decode("".join(chunks)))
        print(name)


if __name__ == "__main__":
    get(*sys.argv[1:3]) if len(sys.argv) == 3 else put()

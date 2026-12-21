#!/usr/bin/env python3
"""Takes the photographs of render.py into the repository: clears the haze
around them, lets the shadows end softly, and cuts off what is empty.

    python3 scripts/products/keep.py FOLDER
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

TO = Path(__file__).resolve().parent.parent.parent / "assets" / "town" / "products"


def main():
    TO.mkdir(parents=True, exist_ok=True)
    for path in sorted(Path(sys.argv[1]).glob("*.png")):
        image = np.asarray(Image.open(path).convert("RGBA"), float) / 255
        alpha = np.clip((image[..., 3] - 0.035) / 0.955, 0, 1)
        tall, wide = alpha.shape
        y, x = np.mgrid[0:tall, 0:wide]
        edge = np.minimum(np.minimum(x, wide - 1 - x) / (0.09 * wide), np.minimum(y, tall - 1 - y) / (0.09 * tall))
        soft = np.clip(edge, 0, 1)
        solid = np.clip((alpha - 0.72) / 0.2, 0, 1)
        alpha = alpha * (solid + (1 - solid) * soft * soft * (3 - 2 * soft))
        rows, columns = np.where(alpha.max(1) > 0.02)[0], np.where(alpha.max(0) > 0.02)[0]
        whole = np.dstack([image[..., :3], alpha])[rows[0] : rows[-1] + 1, columns[0] : columns[-1] + 1]
        Image.fromarray((whole * 255 + 0.5).astype(np.uint8), "RGBA").save(TO / f"{path.stem}.webp", quality=90, method=6)
    print(sum(it.stat().st_size for it in TO.glob("*.webp")) // 1024, "KB")


main()

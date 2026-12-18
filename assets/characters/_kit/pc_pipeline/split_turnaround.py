"""Split a turnaround sheet (front | left-facing side | back | ...) into clean RGBA views.

usage: python split_turnaround.py <turnaround.jpg> <out_dir> [--size 1024]
Writes front.png, left.png, back.png (+ extra_N.png) with transparent background,
character centered and filling ~90% of the square.
"""
import os
import sys

import numpy as np
from PIL import Image
from scipy import ndimage

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "Hunyuan3D2_WinPortable", "Hunyuan3D-2"))
from hy3dgen.rembg import BackgroundRemover  # noqa: E402

NAMES = ["front", "left", "back"]


def column_split(alpha, n):
    """Fallback when figures touch: cut at the n-1 lowest-coverage columns between figures."""
    prof = ndimage.uniform_filter1d(alpha.sum(axis=0).astype(float), 15)
    w = len(prof)
    cuts = []
    for k in range(1, n):
        c = int(w * k / n)
        lo, hi = max(0, c - w // (2 * n)), min(w, c + w // (2 * n))
        cuts.append(lo + int(np.argmin(prof[lo:hi])))
    bounds = [0] + cuts + [w]
    return [(bounds[i], bounds[i + 1]) for i in range(n)]


def main():
    src, out_dir = sys.argv[1], sys.argv[2]
    size = int(sys.argv[sys.argv.index("--size") + 1]) if "--size" in sys.argv else 1024
    n_views = int(sys.argv[sys.argv.index("--views") + 1]) if "--views" in sys.argv else 4
    os.makedirs(out_dir, exist_ok=True)

    img = Image.open(src).convert("RGB")
    cut = BackgroundRemover()(img).convert("RGBA")
    rgba = np.array(cut)
    alpha = rgba[..., 3] > 96

    labels, n = ndimage.label(ndimage.binary_closing(alpha, iterations=3))
    sizes = ndimage.sum(alpha, labels, range(1, n + 1))
    big = [i + 1 for i in np.argsort(sizes)[::-1] if sizes[i] > alpha.sum() * 0.05]
    if len(big) >= n_views:
        boxes = []
        for lab in big[:n_views]:
            ys, xs = np.where(labels == lab)
            boxes.append((xs.min(), xs.max() + 1, lab))
        boxes.sort()
        crops = [(x0, x1, labels == lab) for x0, x1, lab in boxes]
    else:
        print(f"[split] figures touch ({len(big)} blobs) -> column split")
        crops = [(x0, x1, None) for x0, x1 in column_split(alpha, n_views)]

    views = []
    for (x0, x1, mask) in crops:
        view = rgba.copy()
        if mask is not None:
            view[..., 3] = np.where(ndimage.binary_dilation(mask, iterations=2), view[..., 3], 0)
        view = view[:, x0:x1].copy()
        if mask is None:
            # Keep the main figure; drop fragments of neighbours that poke in from the slice edges.
            a = ndimage.binary_opening(view[..., 3] > 200, iterations=2)  # break faint bridges
            lab, n = ndimage.label(a)
            if n > 1:
                sz = ndimage.sum(a, lab, range(1, n + 1))
                main = int(np.argmax(sz)) + 1
                keep = lab == main
                _, mx = np.where(keep)
                m0, m1 = mx.min(), mx.max()
                for k in range(1, n + 1):
                    if k == main or sz[k - 1] < sz[main - 1] * 0.01:
                        continue
                    _, xs_k = np.where(lab == k)
                    if xs_k.min() >= m0 and xs_k.max() <= m1:  # inside the main figure's span
                        keep |= lab == k
                view[..., 3] = np.where(ndimage.binary_dilation(keep, iterations=2), view[..., 3], 0)
        ys, xs = np.where(view[..., 3] > 16)
        views.append((view, ys.min(), ys.max() + 1, xs.min(), xs.max() + 1))

    # One shared scale for every view (multiview needs consistent size); feet aligned.
    max_h = max(y1 - y0 for _, y0, y1, _, _ in views)
    max_w = max(x1 - x0 for _, _, _, x0, x1 in views)
    scale = (size * 0.9) / max(max_h, max_w)
    for i, (view, y0, y1, x0, x1) in enumerate(views):
        crop = view[y0:y1, x0:x1]
        h, w = crop.shape[:2]
        tile = Image.fromarray(crop).resize((max(1, int(w * scale)), max(1, int(h * scale))), Image.LANCZOS)
        canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        bottom = (size + int(max_h * scale)) // 2
        canvas.alpha_composite(tile, ((size - tile.width) // 2, bottom - tile.height))
        name = NAMES[i] if i < len(NAMES) else f"extra_{i}"
        canvas.save(os.path.join(out_dir, f"{name}.png"))
        print(f"[split] {name}.png  src x={x0}:{x1}")


if __name__ == "__main__":
    main()

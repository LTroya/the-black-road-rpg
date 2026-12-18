"""Multiview (front/left/back) -> 3D mesh with Hunyuan3D-2mv, optional texture with Hunyuan3D-Paint.

usage: python gen3d.py <views_dir> <out_dir> [--texture] [--steps 50] [--octree 380] [--seed 1234]
views_dir must contain front.png (required) and optionally left.png / back.png (RGBA, clean bg).
"""
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
PACK = os.path.join(HERE, "..", "Hunyuan3D2_WinPortable")
sys.path.insert(0, os.path.join(PACK, "Hunyuan3D-2"))
os.environ.setdefault("HF_HUB_CACHE", os.path.join(PACK, "HuggingFaceHub"))
os.environ.setdefault("HY3DGEN_MODELS", os.path.join(PACK, "HuggingFaceHub"))

import torch  # noqa: E402
from PIL import Image  # noqa: E402


def arg(name, default):
    return type(default)(sys.argv[sys.argv.index(name) + 1]) if name in sys.argv else default


def main():
    views_dir, out_dir = sys.argv[1], sys.argv[2]
    os.makedirs(out_dir, exist_ok=True)
    images = {}
    for k in ("front", "left", "back", "right"):
        p = os.path.join(views_dir, f"{k}.png")
        if os.path.isfile(p):
            images[k] = Image.open(p).convert("RGBA")
    print(f"[gen3d] views: {list(images)}")

    from hy3dgen.shapegen import Hunyuan3DDiTFlowMatchingPipeline, FloaterRemover, DegenerateFaceRemover
    if "--from-shape" in sys.argv:  # texture an existing shape.glb, skip shape generation
        import trimesh
        mesh = trimesh.load(os.path.join(out_dir, "shape.glb"), force="mesh")
        return texture(mesh, images, out_dir)
    t0 = time.time()
    pipe = Hunyuan3DDiTFlowMatchingPipeline.from_pretrained(
        "tencent/Hunyuan3D-2mv", subfolder="hunyuan3d-dit-v2-mv", variant="fp16")
    print(f"[gen3d] shape model loaded {time.time() - t0:.0f}s")
    t1 = time.time()
    mesh = pipe(image=images, num_inference_steps=arg("--steps", 50), octree_resolution=arg("--octree", 380),
                num_chunks=20000, generator=torch.manual_seed(arg("--seed", 1234)), output_type="trimesh")[0]
    mesh = FloaterRemover()(mesh)
    mesh = DegenerateFaceRemover()(mesh)
    white = os.path.join(out_dir, "shape.glb")
    mesh.export(white)
    print(f"[gen3d] shape: {len(mesh.faces)} faces in {time.time() - t1:.0f}s -> {white}")
    print(f"[gen3d] peak VRAM {torch.cuda.max_memory_allocated() / 2**30:.1f} GB")

    if "--texture" in sys.argv:
        del pipe
        torch.cuda.empty_cache()
        texture(mesh, images, out_dir)


def texture(mesh, images, out_dir):
    from hy3dgen.shapegen import FaceReducer
    from hy3dgen.texgen import Hunyuan3DPaintPipeline
    mesh = FaceReducer()(mesh, max_facenum=arg("--tex-faces", 40000))
    t2 = time.time()
    paint = Hunyuan3DPaintPipeline.from_pretrained("tencent/Hunyuan3D-2")
    paint.enable_model_cpu_offload()  # without this the delight/multiview UNets run on CPU (~hours)
    textured = paint(mesh, image=images["front"])
    out = os.path.join(out_dir, "textured.glb")
    textured.export(out)
    print(f"[gen3d] texture in {time.time() - t2:.0f}s -> {out}")
    print(f"[gen3d] peak VRAM {torch.cuda.max_memory_allocated() / 2**30:.1f} GB")


if __name__ == "__main__":
    main()

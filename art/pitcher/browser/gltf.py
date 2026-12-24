"""Convert BASE 05 to the browser's model format (glTF binary), for the comparison only.

    python3 gltf.py            # from art/pitcher/browser, after ../prepare.py

Reads out/pitcher/skin.npz and writes out/pitcher/browser/base05-{100,25,8,2}.glb, the
same four levels of detail as the Unreal importer. Needs NumPy, Pillow and meshoptimizer
(pip install numpy pillow meshoptimizer). Body and uniform only: no mitt.
Metres, Y up, facing +Z, the left hand at +X, and joints that only move in the bind pose,
exactly as threejs/public/models/athlete.glb.
"""

import io
import json
import struct
from pathlib import Path

import meshoptimizer as mo
import numpy as np
from PIL import Image

OUT = Path(__file__).resolve().parents[3] / "out/pitcher"
LEVELS = {100: 1.0, 25: 0.25, 8: 0.08, 2: 0.02}


def simplify(position, faces, keep):
    """Reduce the triangles. Every vertex kept is one of the originals, with its weights."""
    if keep == 1:
        return faces.reshape(-1).astype(np.uint32)
    source = faces.reshape(-1).astype(np.uint32)
    target = int(len(faces) * keep) * 3
    result = np.zeros_like(source)
    # The reducer reads the memory directly, so the rows must be next to each other.
    position = np.ascontiguousarray(position)
    count = mo.simplify(
        result, source, position, target_index_count=target, target_error=1.0, options=mo.SIMPLIFY_PRUNE
    )
    assert abs(count - target) < 0.02 * target, "the reducer missed its target"
    return result[:count]


def write(path, position, normal, uv, joints, weights, index, names, parents, bind, image):
    chunks, views, accessors = [], [], []

    def add(data, kind, component, target=None, normalized=False, bounds=False):
        raw = data.tobytes()
        offset = sum(map(len, chunks))
        chunks.append(raw + b"\0" * (-len(raw) % 4))
        view = {"buffer": 0, "byteOffset": offset, "byteLength": len(raw)}
        if target:
            view["target"] = target
        views.append(view)
        if kind is None:
            return len(views) - 1
        entry = {"bufferView": len(views) - 1, "componentType": component, "count": len(data), "type": kind}
        if normalized:
            entry["normalized"] = True
        if bounds:
            entry["min"], entry["max"] = data.min(0).tolist(), data.max(0).tolist()
        accessors.append(entry)
        return len(accessors) - 1

    attributes = {
        "POSITION": add(position, "VEC3", 5126, 34962, bounds=True),
        "NORMAL": add(normal, "VEC3", 5126, 34962),
        "TEXCOORD_0": add(uv, "VEC2", 5126, 34962),
        "JOINTS_0": add(joints, "VEC4", 5121, 34962),
        "WEIGHTS_0": add(weights, "VEC4", 5121, 34962, normalized=True),
    }
    indices = add(index.reshape(-1, 1), "SCALAR", 5125, 34963)
    inverse = np.tile(np.eye(4, dtype="f4"), (len(names), 1, 1))
    inverse[:, 3, :3] = -bind  # column-major: the last four numbers are the translation
    binds = add(inverse.reshape(-1, 16), "MAT4", 5126)
    picture = add(np.frombuffer(image, "u1"), None, None)
    nodes = []
    for i, name in enumerate(names):
        move = bind[i] - (bind[parents[i]] if parents[i] >= 0 else 0)
        node = {"name": name, "translation": move.tolist()}
        children = [k for k, p in enumerate(parents) if p == i]
        if children:
            node["children"] = children
        nodes.append(node)
    nodes.append({"name": "BASE05", "mesh": 0, "skin": 0})
    scene = {
        "asset": {
            "version": "2.0",
            "generator": "3D Baseball",
            "copyright": "Body derived from MakeHuman Community CC0 assets. Uniform original to 3D Baseball.",
        },
        "scene": 0,
        "scenes": [{"nodes": [0, len(nodes) - 1]}],
        "nodes": nodes,
        "meshes": [{"name": "BASE05", "primitives": [{"attributes": attributes, "indices": indices, "material": 0}]}],
        "skins": [{"name": "BASE 05", "joints": list(range(len(names))), "skeleton": 0, "inverseBindMatrices": binds}],
        "materials": [
            {
                "name": "Larks",
                "doubleSided": True,
                "pbrMetallicRoughness": {
                    "baseColorTexture": {"index": 0},
                    "metallicFactor": 0,
                    "roughnessFactor": 0.81,
                },
            }
        ],
        "textures": [{"source": 0}],
        "images": [{"bufferView": picture, "mimeType": "image/png"}],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": sum(map(len, chunks))}],
    }
    header = json.dumps(scene, separators=(",", ":")).encode()
    header += b" " * (-len(header) % 4)
    body = b"".join(chunks)
    size = 28 + len(header) + len(body)
    path.write_bytes(
        struct.pack("<4sII", b"glTF", 2, size)
        + struct.pack("<I4s", len(header), b"JSON") + header
        + struct.pack("<I4s", len(body), b"BIN\0") + body
    )


def main():
    skin = np.load(OUT / "skin.npz")
    v = skin["v"]
    position = (v[:, [0, 2, 1]] * [1, 1, -1]).astype("f4")
    normal = v[:, [3, 5, 4]] * [1, 1, -1]
    normal = (normal / np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)).astype("f4")
    uv = (skin["uv"] * [1, -1] + [0, 1]).astype("f4")
    # Bytes that add up to exactly 255. The rest goes to the heaviest joint.
    weights = np.floor(skin["w"] * 255 + 0.5).astype(int)
    weights[:, 0] += 255 - weights.sum(1)
    joints = np.where(weights > 0, skin["ids"], 0).astype("u1")
    bind = (skin["bind"][:, [0, 2, 1]] / 100).astype("f8")
    buffer = io.BytesIO()
    Image.open(OUT / "Larks.png").save(buffer, "PNG")
    folder = OUT / "browser"
    folder.mkdir(exist_ok=True)
    for level, keep in LEVELS.items():
        index = simplify(position, skin["f"], keep)
        used, compact = np.unique(index, return_inverse=True)
        path = folder / f"base05-{level}.glb"
        write(
            path, position[used], normal[used], uv[used], joints[used], weights[used].astype("u1"),
            compact.astype("u4"), skin["names"].tolist(), skin["parents"].tolist(), bind, buffer.getvalue(),
        )
        print(f"{path.name}: {len(index) // 3:,} triangles, {len(used):,} vertices, {path.stat().st_size / 1e6:.1f} MB")
    reference(skin, folder / "release.json")


def reference(skin, path):
    """Where 3,000 points of the skin are at release, worked out here, for compare.mjs to check."""
    bones = np.fromfile(OUT / "wind.rh.bin").reshape(-1, len(skin["names"]), 7)[230]
    picked = np.linspace(0, len(skin["v"]) - 1, 3000).astype(int)
    rest = skin["v"][picked, :3] * [100, -100, 100]
    points = np.zeros((len(picked), 3))
    for k in range(4):
        x, y, z, *turn, w = bones[skin["ids"][picked, k]].T
        from_joint = rest - skin["bind"][skin["ids"][picked, k]]
        q = np.stack(turn, 1)
        swung = from_joint + 2 * np.cross(q, np.cross(q, from_joint) + w[:, None] * from_joint)
        points += skin["w"][picked, k, None] * (swung + np.stack([x, y, z], 1))
    path.write_text(json.dumps({"bones": bones.tolist(), "vertices": picked.tolist(), "points": points.tolist()}))


if __name__ == "__main__":
    main()

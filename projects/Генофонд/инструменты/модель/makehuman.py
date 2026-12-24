"""Чтение данных MakeHuman / MPFB2 (лицензия CC0) из пакета anny на PyPI.

Пакет скачивается один раз в .cache и сверяется по контрольной сумме. Код из него
не запускается, нужны только файлы данных из anny/data/mpfb2.
Единица длины MakeHuman: 10 см. Оси: x влево от персонажа, y вверх, z вперёд.
"""
import functools
import gzip
import hashlib
import json
import subprocess
import sys
import zipfile
from pathlib import Path

import numpy as np

PACKAGE = "anny==0.6.2"
SHA256 = "bad70bdc2be0dfa9880d60129c3a1339678f08f493184f637dc2825c3e27b8d2"
CACHE = Path(__file__).resolve().parent / ".cache"


def data_dir():
    out = CACHE / "anny"
    if not (out / "anny/data/mpfb2/LICENSE.md").exists():
        CACHE.mkdir(exist_ok=True)
        subprocess.run([sys.executable, "-m", "pip", "download", "--no-deps", "-q",
                        "-d", str(CACHE), PACKAGE], check=True)
        wheel = next(CACHE.glob("anny-*.whl"))
        if hashlib.sha256(wheel.read_bytes()).hexdigest() != SHA256:
            raise SystemExit(f"Контрольная сумма {wheel.name} не совпала, файл не использую.")
        with zipfile.ZipFile(wheel) as z:
            z.extractall(out, [n for n in z.namelist() if n.startswith("anny/data/")])
    return out / "anny/data"


DATA = data_dir()
MPFB = DATA / "mpfb2"


def _load_obj(path):
    points, uv, groups, name = [], [], {}, None
    with open(path) as f:
        for line in f:
            tag, _, rest = line.partition(" ")
            if tag == "v":
                points.append([float(x) for x in rest.split()[:3]])
            elif tag == "vt":
                uv.append([float(x) for x in rest.split()[:2]])
            elif tag == "g":
                name = rest.strip()
            elif tag == "f":
                corners = [c.split("/") for c in rest.split()]
                groups.setdefault(name, []).append([(int(c[0]) - 1, int(c[1]) - 1) for c in corners])
    return np.array(points, np.float64), np.array(uv, np.float64), groups


BASE, UV, GROUPS = _load_obj(MPFB / "3dobjs/base.obj")


def quads(group):
    """Грани группы: массив (n, 4) номеров точек."""
    return np.array([[v for v, _ in face] for face in GROUPS[group]], np.int64)


@functools.lru_cache(None)
def target(name):
    """Регулировка: полный массив смещений точек (19158, 3)."""
    path = MPFB / "targets" / f"{name}.target.gz"
    opener = gzip.open if path.exists() else open
    path = path if path.exists() else path.with_suffix("")
    out = np.zeros_like(BASE)
    with opener(path, "rt") as f:
        for line in f:
            if line.strip() and not line.startswith("#"):
                i, x, y, z = line.split()
                out[int(i)] = float(x), float(y), float(z)
    return out


def face_classes(group="body"):
    """Часть тела для каждой грани: head, hand.L, eye_cavity.L, mouth_cavity и так далее."""
    import yaml
    from PIL import Image
    folder = DATA / "segmentation"
    image = np.array(Image.open(folder / "body_parts_segmentation.png").convert("RGB")).astype(int)
    colors = yaml.safe_load((folder / "body_parts_segmentation.yaml").read_text())["colors"]
    names, palette = list(colors), np.array(list(colors.values()))
    out = []
    for face in GROUPS[group]:
        u, v = UV[[t for _, t in face]].mean(0)
        pixel = image[int((1 - v) * (image.shape[0] - 1)), int(u * (image.shape[1] - 1))]
        out.append(names[int(np.abs(palette - pixel).sum(1).argmin())])
    return np.array(out)


def uv_mask(name, group="body"):
    """Значение маски (губы, веки, уши и так далее) в каждой точке группы, 0..1."""
    from PIL import Image
    image = np.array(Image.open(MPFB / "textures" / f"mpfb_{name}.jpg").convert("L")).astype(float) / 255
    out, count = np.zeros(len(BASE)), np.zeros(len(BASE))
    for face in GROUPS[group]:
        for v, t in face:
            x = min(max(UV[t][0], 0), 1) * (image.shape[1] - 1)
            y = (1 - min(max(UV[t][1], 0), 1)) * (image.shape[0] - 1)
            out[v] += image[int(round(y)), int(round(x))]
            count[v] += 1
    return out / np.maximum(count, 1)


def rig():
    """Кости скелета game_engine: имя, родитель, наборы точек головы и хвоста, веса."""
    bones = json.loads((MPFB / "rigs/standard/rig.game_engine.json").read_text())
    weights = json.loads((MPFB / "rigs/standard/weights.game_engine.json").read_text())["weights"]
    cubes = json.loads((MPFB / "mesh_metadata/basemesh_vertex_groups.json").read_text())

    def points(end):
        if end["strategy"] == "MEAN":
            return end["vertex_indices"]
        return [i for a, b in cubes[end["cube_name"]] for i in range(a, b + 1)]

    order, left = [], dict(bones)
    while left:                                        # родители раньше детей
        for name in [n for n in left if not left[n]["parent"] or left[n]["parent"] in order]:
            order.append(name)
            del left[name]
    table = np.zeros((len(BASE), len(order)))
    for name, pairs in weights.items():
        for i, w in pairs:
            table[i, order.index(name)] += w
    return [(n, bones[n]["parent"], points(bones[n]["head"]), points(bones[n]["tail"])) for n in order], table


def mirror():
    """Номер симметричной точки для каждой точки сетки."""
    out = np.arange(len(BASE))
    for line in (MPFB / "mesh_metadata/hm08.mirror").read_text().split("\n"):
        if line.strip():
            a, b, _ = line.split()
            out[int(a)] = int(b)
    return out

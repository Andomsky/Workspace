"""Затенение впадин: сколько неба видно из каждой точки тела. Глазницы, бока носа, складки у ушей, место под губой и под
подбородком темнее, потому что свет туда не достаёт. Без этого лицо выглядело плоским, как у манекена.

Считаем один раз на нейтральном теле: смотрим на него с двухсот сторон и для каждой точки запоминаем, видна ли она.
"""
import numpy as np
from scipy.ndimage import maximum_filter

SIDES = 200
FAR = 1.3                                                # дальше 13 см не затеняем: руки у бока движутся


def sampled(points, tris, step):
    """Частые точки на поверхности: не реже step."""
    a, b, c = (points[tris[:, k]] for k in range(3))
    long = np.maximum.reduce([np.linalg.norm(p - q, axis=1) for p, q in ((a, b), (b, c), (c, a))])
    count, out = np.clip(np.ceil(long / step).astype(int), 1, 40), []
    for n in np.unique(count):
        i, j = np.meshgrid(np.arange(n + 1), np.arange(n + 1), indexing="ij")
        keep = i + j <= n
        u, v = i[keep] / n, j[keep] / n
        same = count == n
        out.append((a[same][:, None] * (1 - u - v)[None, :, None] + b[same][:, None] * u[None, :, None] + c[same][:, None] * v[None, :, None]).reshape(-1, 3))
    return np.concatenate(out)


def open_sky(points, tris, spots, normals, cell):
    """Доля неба, видная из точек spots с нормалями normals: 1 на выпуклом месте, 0 в глубокой щели."""
    cloud = sampled(points, tris, 0.8 * cell)
    k = np.arange(SIDES) + 0.5
    high, turn = 1 - 2 * k / SIDES, np.pi * (1 + 5 ** 0.5) * k
    sides = np.stack([np.sqrt(1 - high ** 2) * np.cos(turn), high, np.sqrt(1 - high ** 2) * np.sin(turn)], 1)
    seen, whole = np.zeros(len(spots)), np.zeros(len(spots))
    for d in sides:
        u = np.cross(d, [0, 1, 0] if abs(d[1]) < 0.9 else [1, 0, 0])
        u /= np.linalg.norm(u)
        flat = np.stack([u, np.cross(d, u)], 1)
        low = (cloud @ flat).min(0) - 2 * cell
        at = ((cloud @ flat - low) / cell).astype(int)
        size = at.max(0) + 3
        roof = np.full(size, -np.inf)
        np.maximum.at(roof, (at[:, 0], at[:, 1]), cloud @ d)
        roof = maximum_filter(roof, 3)
        cos = normals @ d
        # Чуть отходим от кожи по нормали, иначе точку закроет её собственная поверхность.
        lifted = spots + normals * 2.2 * cell
        here = np.clip(((lifted @ flat - low) / cell).astype(int), 0, size - 1)
        above = roof[here[:, 0], here[:, 1]] - lifted @ d
        free = (above < 0.4 * cell) | (above > FAR)
        weight = np.maximum(cos, 0)
        seen += weight * free
        whole += weight
    return seen / np.maximum(whole, 1e-6)

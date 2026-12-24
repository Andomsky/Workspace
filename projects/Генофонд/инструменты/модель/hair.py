"""Причёски и бороды: пряди растут из кожи и сливаются в один гладкий объём.

Прядь это ломаная линия с переменным радиусом. Она ползёт по голове в направлении
причёски, затем падает вниз. Все пряди складываются в поле расстояний, из поля
получается поверхность (marching cubes), которая упрощается до low poly.
Координаты те же, что у нейтрального человека: x влево, y вверх, z вперёд, 10 см в единице.
"""
from dataclasses import dataclass, field

import meshoptimizer
import numpy as np
from scipy.spatial import cKDTree
from skimage.measure import marching_cubes

CROWN = np.array([0.0, 8.38, 0.10])                     # макушка, откуда расходятся волосы
CELL = 0.036                                            # шаг сетки поля


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


class Head:
    """Поверхность головы и плеч: ближайшая точка, нормаль, высота над кожей."""

    def __init__(self, points, normals, faces, ears=None):
        self.ears = None if ears is None else cKDTree(ears)      # точки ушей, которые волосы обходят
        a, b, c = (points[faces[:, k]] for k in range(3))
        na, nb, nc = (normals[faces[:, k]] for k in range(3))
        self.points = np.vstack([points, (a + b + c) / 3, (a + b) / 2, (b + c) / 2, (c + a) / 2])
        self.normals = unit(np.vstack([normals, na + nb + nc, na + nb, nb + nc, nc + na]))
        self.tree = cKDTree(self.points)

    def nearest(self, p):
        d, i = self.tree.query(p, k=3)
        w = 1 / (d + 1e-4)
        w /= w.sum(-1, keepdims=True)
        q = (self.points[i] * w[..., None]).sum(-2)
        n = unit((self.normals[i] * w[..., None]).sum(-2))
        return q, n, ((p - q) * n).sum(-1)


def hairline(p):
    """Насколько точка кожи внутри зоны роста волос: больше 0 внутри."""
    x, y, z = np.abs(p[..., 0]), p[..., 1], p[..., 2]
    front = np.interp(x, [0, 0.30, 0.50, 0.62, 0.72], [8.00, 7.97, 7.86, 7.70, 7.50])
    temple = np.interp(z, [0.45, 0.62, 0.80, 0.95, 1.10], [7.02, 7.12, 7.42, 7.62, 8.0])
    nape = np.interp(z, [-0.6, -0.2, 0.15, 0.40], [6.72, 6.70, 6.92, 7.30])
    line = np.where(z > 0.95, front, np.where(z > 0.42, temple, nape))
    return y - line


def trimmed(p):
    """Зона роста для коротких стрижек: виски подстрижены над ушами."""
    x, y, z = np.abs(p[..., 0]), p[..., 1], p[..., 2]
    return np.minimum(hairline(p), np.where((x > 0.45) & (z > -0.05), y - 7.36, 1.0))


def beardline(p):
    """То же для бороды: щёки ниже линии от виска к углу рта, без губ и шеи."""
    x, y, z = np.abs(p[..., 0]), p[..., 1], p[..., 2]
    top = np.interp(x, [0, 0.22, 0.34, 0.50, 0.66, 0.78], [6.875, 6.865, 6.80, 6.92, 7.12, 7.30])
    under = np.interp(z, [0.2, 0.6, 1.0], [6.45, 6.28, 6.12])
    lips = np.hypot(x / 0.258, (y - 6.705) / 0.114) - 1
    back = np.interp(y, [6.66, 6.92], [0.30, 0.56])      # у мочки борода кончается перед ухом
    return np.minimum.reduce([top - y, y - under, z - back, lips * 0.15])


@dataclass
class Style:
    """Чем одна причёска отличается от другой."""
    end: object = 7.0                                   # до какой высоты растут пряди: число или f(корень)
    length: float = 9.0
    flow: object = None                                 # направление расчёсывания f(точка) -> вектор
    count: int = 150
    radius: object = 0.115                              # толщина пряди: число или f(корень)
    lift: float = 0.07                                  # высота прядей над кожей
    cap: float = 0.05                                   # толщина подложки, чтобы не было дыр
    fade: float = 0.16                                  # на каком расстоянии от края она набирает толщину
    gravity: float = 0.6
    wave: tuple = (0.0, 0.5)                            # размах и длина волны
    gather: object = None                               # точка сбора хвоста, пучка, косы
    extra: object = None                                # дополнительные пряди f(rng) -> [(линия, радиусы)]
    blend: float = 0.035
    noise: float = 0.0                                  # бугорки для кудрей и афро
    region: object = None
    bare: object = None                                 # где вместо прядей только ровная подложка f(корни)
    front: float = 0.0                                  # до какой высоты чёлка, 0: чёлки нет
    triangles: int = 3000
    seed: int = 1
    face: bool = True                                   # отводить пряди от лица
    ears: bool = False                                  # волосы закрывают уши
    clumps: tuple = None                                # (число, радиус, высота) шариков-кудрей
    tags: dict = field(default_factory=dict)


def grow(style, head, roots, normals, rng):
    """Ведёт все пряди сразу. Возвращает линии (n, шаги, 3) и радиусы (n, шаги)."""
    n, ds, steps = len(roots), 0.07, 110
    lift = style.lift * rng.uniform(0.75, 1.3, n)
    p = roots + normals * 0.02
    end = style.end(roots) if callable(style.end) else np.full(n, float(style.end))
    end = end + rng.normal(0, 0.05, n)
    length = style.length(roots) if callable(style.length) else np.full(n, float(style.length))
    length = length * rng.uniform(0.85, 1.15, n)
    phase, alive, made = rng.uniform(0, 6.28, n), np.ones(n, bool), np.zeros(n)
    path, live, direction = [p.copy()], [alive.copy()], None
    for s in range(steps):
        q, nn, height = head.nearest(p)
        comb = unit(style.flow(p, q) if style.flow else q - CROWN)
        fall = np.clip((height - 0.16) / 0.3 + np.clip(hairline(q) * -2.0, 0, 1), 0, 1)[:, None]
        if style.gather is not None:
            comb = unit(style.gather - p)
            fall[:] = 0
        comb = unit(comb - (comb * nn).sum(1, keepdims=True) * nn * (1 - fall))
        want = unit(comb * (1 - fall * style.gravity) + np.array([0, -1.0, 0]) * fall * style.gravity)
        direction = want if direction is None else unit(direction * 0.55 + want * 0.45)
        step = p + direction * ds
        if style.wave[0]:
            side = unit(np.cross(direction, nn))
            step += side * (style.wave[0] * np.cos(phase + made * 6.28 / style.wave[1]) * 6.28 * ds / style.wave[1])[:, None]
        # Не проваливаться в голову, шею и плечи.
        q, nn, height = head.nearest(step)
        need = lift * np.clip((s + 1) / 4, 0.4, 1)
        step += nn * np.clip(need - height, 0, None)[:, None]
        if style.gather is None:                        # прижимаем к голове, пока прядь над кожей
            step -= nn * (np.clip(height - need * 1.5, 0, 0.03) * (hairline(q) > 0.05))[:, None]
        if style.face:                                  # не закрывать лицо
            open_ = np.interp(step[:, 1], [6.2, 7.2, 7.9], [0.62, 0.66, 0.42])
            block = (step[:, 2] > 0.72) & (np.abs(step[:, 0]) < open_) & (step[:, 1] < 7.92)
            sign = np.where(step[:, 0] == 0, 1, np.sign(step[:, 0]))
            step[block, 0] = (sign * open_)[block]
        moved = np.linalg.norm(step - p, axis=1)
        if style.gather is not None:                    # дошли до точки сбора или прошли мимо неё
            before, after = (np.linalg.norm(style.gather - v, axis=1) for v in (p, step))
            alive &= (after > 0.10) & ((after < before) | (before > 0.6))
        alive &= (p[:, 1] > end) & (made < length)
        if style.front:
            alive &= ~((step[:, 2] > 0.70) & (np.abs(step[:, 0]) < 0.66) & (step[:, 1] < style.front + 0.05 * np.sin(phase)))
        alive &= ~((step[:, 1] < 6.15) & (np.abs(step[:, 0]) > 0.95))   # не сползать по плечам
        p = np.where(alive[:, None], step, p)
        made += moved * alive
        path.append(p.copy())
        live.append(alive.copy())
        if not alive.any():
            break
    path, live = np.stack(path, 1), np.stack(live, 1)
    count = np.maximum(live.sum(1), 2)
    t = np.clip(np.arange(path.shape[1])[None] / count[:, None], 0, 1)
    taper = np.interp(t, [0, 0.15, 0.65, 1.0], [0.75, 1.0, 0.92, 0.30])
    if style.gather is not None:
        taper = np.interp(t, [0, 0.2, 1.0], [0.8, 1.0, 0.8])
    thick = style.radius(roots) if callable(style.radius) else np.full(n, float(style.radius))
    return path, (thick * rng.uniform(0.8, 1.2, n))[:, None] * taper, count


def segments(lines):
    """Отрезки всех прядей: начало, конец, радиусы, доля пути от корня, номер пряди."""
    out = [[] for _ in range(7)]
    for k, (path, radius) in enumerate(lines):
        n = len(path) - 1
        t = np.linspace(0, 1, n + 1)
        for column, value in zip(out, (path[:-1], path[1:], radius[:-1], radius[1:], t[:-1], t[1:], np.full(n, k))):
            column.append(value)
    return [np.concatenate(c) for c in out]


def field_of(lines, style, head, scalp, rng):
    """Поле расстояний до поверхности волос на сетке."""
    a, b, ra, rb, *_ = segments(lines) if lines else [np.zeros((0, 3))] * 2 + [np.zeros(0)] * 5
    everything = np.vstack([a, b, scalp]) if len(a) else scalp
    low = everything.min(0) - 0.45
    shape = np.ceil((everything.max(0) + 0.45 - low) / CELL).astype(int) + 1
    axes = [low[k] + np.arange(shape[k]) * CELL for k in range(3)]
    grid = np.full(shape, 1.0)

    def merge(box, d):
        old, k = grid[box], style.blend
        h = np.clip(0.5 + 0.5 * (old - d) / k, 0, 1)
        grid[box] = old + (d - old) * h - k * h * (1 - h)

    def around(lo, hi):
        i0 = np.clip(np.floor((lo - low) / CELL).astype(int), 0, shape - 1)
        i1 = np.clip(np.ceil((hi - low) / CELL).astype(int) + 1, 1, shape)
        box = tuple(slice(x, y) for x, y in zip(i0, i1))
        return box, np.stack(np.meshgrid(*[axes[k][box[k]] for k in range(3)], indexing="ij"), -1)

    if style.cap:                                       # подложка: слой над кожей головы
        box, p = around(scalp.min(0) - 0.4, scalp.max(0) + 0.4)
        flat = p.reshape(-1, 3)
        q, _, height = head.nearest(flat)
        inside = style.region(q) if style.region else hairline(q)
        bumps = 0.0
        if style.noise:
            f = 6.28 / 0.17
            bumps = style.noise * (np.sin(flat[:, 0] * f + 2 * np.sin(flat[:, 1] * f * 0.6)) * np.sin(flat[:, 1] * f + 1.3) * np.sin(flat[:, 2] * f + np.sin(flat[:, 0] * f * 0.7)))
        thick = style.cap * np.clip(inside / style.fade, 0, 1) ** 0.5 + bumps * np.clip(inside / 0.12, 0, 1)
        d = np.maximum(height - thick, -inside * 0.8)
        merge(box, np.maximum(d, -height - 0.06).reshape(p.shape[:-1]))
    if style.clumps:
        n, r, up = style.clumps
        pick = rng.choice(len(scalp), n)
        q, nn, _ = head.nearest(scalp[pick])
        for c, size in zip(q + nn * (up * rng.uniform(0.3, 1.25, n))[:, None], r * rng.uniform(0.7, 1.25, n)):
            box, p = around(c - size - 0.12, c + size + 0.12)
            merge(box, np.linalg.norm(p - c, axis=-1) - size)
    for s0, s1, r0, r1 in zip(a, b, ra, rb):
        r = max(r0, r1)
        if r < 0.012 or np.allclose(s0, s1):
            continue
        box, p = around(np.minimum(s0, s1) - r - 0.10, np.maximum(s0, s1) + r + 0.10)
        axis = s1 - s0
        t = np.clip(((p - s0) @ axis) / (axis @ axis), 0, 1)
        merge(box, np.linalg.norm(p - s0 - t[..., None] * axis, axis=-1) - (r0 + (r1 - r0) * t))
    if head.ears is not None:                           # вокруг открытого уха волос нет
        ears = head.ears.data
        for side in (-1, 1):
            part = ears[ears[:, 0] * side > 0]
            box, p = around(part.min(0) - 0.15, part.max(0) + 0.15)
            gap, _ = head.ears.query(p.reshape(-1, 3))
            # Снаружи от уха пусто, даже если прядь висит над ним.
            out = (np.abs(p[..., 0]) - np.abs(part[:, 0]).min()).reshape(-1)
            free = np.maximum(0.055 - gap, np.minimum(0.055 - tree_yz(part, p.reshape(-1, 3)), out - 0.08))
            grid[box] = np.maximum(grid[box], free.reshape(p.shape[:-1]))
    return grid, low, axes


def tree_yz(points, p):
    """Расстояние до точек, если смотреть сбоку."""
    return cKDTree(points[:, 1:]).query(p[:, 1:])[0]


def build(style, head, scalp_points, scalp_normals):
    """Готовая причёска: точки, треугольники, направление, доля от корня, оттенок, тень."""
    rng = np.random.default_rng(style.seed)
    region = style.region(scalp_points) if style.region else hairline(scalp_points)
    ok = region > 0.03
    points, normals = scalp_points[ok], scalp_normals[ok]
    lines = []
    if style.count:
        open_ = ~style.bare(points) if style.bare else np.ones(len(points), bool)
        starts, up = points[open_], normals[open_]
        chosen = spread(starts, style.count, rng)
        path, radius, count = grow(style, head, starts[chosen], up[chosen], rng)
        lines = [(path[i, :count[i] + 1], radius[i, :count[i] + 1]) for i in range(len(path))]
    if style.extra:
        lines += style.extra(rng)
    grid, low, axes = field_of(lines, style, head, points, rng)
    v, f, _, _ = marching_cubes(grid, 0.0, spacing=(CELL,) * 3)
    v, f = v + low, f[:, ::-1].copy()

    # Изнанку у самой кожи не видно, она только тратит треугольники.
    _, _, height = head.nearest(v)
    f = f[~(height[f] < -0.015).all(1)]
    v, f = relax(v, f, 2)
    out = np.zeros(f.size, np.uint32)
    n = meshoptimizer.simplify(out, f.reshape(-1).astype(np.uint32), v.astype(np.float32), target_index_count=style.triangles * 3, target_error=1.0)
    used, f = np.unique(out[:n].reshape(-1, 3), return_inverse=True)
    v, f = v[used], f.reshape(-1, 3)

    normal = np.zeros_like(v)
    face = np.cross(v[f[:, 1]] - v[f[:, 0]], v[f[:, 2]] - v[f[:, 0]])
    for k in range(3):
        np.add.at(normal, f[:, k], face)
    normal = unit(normal)
    if (normal * (v - head.nearest(v)[0])).sum() < 0:
        f, normal = f[:, ::-1], -normal

    # Тень в складках: сколько свободного места перед точкой по полю расстояний.
    def sample(p):
        i = np.clip(np.rint((p - low) / CELL).astype(int), 0, np.array(grid.shape) - 1)
        return grid[i[:, 0], i[:, 1], i[:, 2]]
    ao = np.mean([np.clip(sample(v + normal * d) / d, 0, 1) for d in (0.05, 0.10, 0.18)], 0)
    _, nn, height = head.nearest(v)
    ao = np.clip(0.25 + 0.75 * ao, 0, 1) * np.clip(0.55 + height / 0.12, 0.5, 1)

    tangent, along, shade = np.tile([0.0, -1.0, 0.0], (len(v), 1)), np.full(len(v), 0.4), np.full(len(v), 0.5)
    if lines:
        a, b, _, _, ta, tb, who = segments(lines)
        d, i = cKDTree((a + b) / 2).query(v)
        tangent, along = unit(b - a)[i], ((ta + tb) / 2)[i]
        shade = rng.uniform(0, 1, int(who.max()) + 1)[who[i].astype(int)]
    else:
        tangent = unit(np.cross(normal, np.cross(v - CROWN, normal)))
        shade = 0.5 + 0.5 * np.sin(v[:, 0] * 37) * np.sin(v[:, 1] * 41) * np.sin(v[:, 2] * 43)
    return dict(points=v, triangles=f, tangent=tangent, along=along, shade=shade, ao=ao)


def spread(points, count, rng):
    """Выбирает корни равномерно: каждый следующий дальше всего от уже выбранных."""
    first = int(rng.integers(len(points)))
    chosen, d = [first], np.linalg.norm(points - points[first], axis=1)
    for _ in range(min(count, len(points)) - 1):
        i = int((d * rng.uniform(0.8, 1.0, len(d))).argmax())
        chosen.append(i)
        d = np.minimum(d, np.linalg.norm(points - points[i], axis=1))
    return np.array(chosen)


def relax(v, f, steps):
    """Лёгкое сглаживание ступенек сетки."""
    for _ in range(steps):
        total, n = np.zeros_like(v), np.zeros(len(v))
        for a, b in ((0, 1), (1, 2), (2, 0)):
            np.add.at(total, f[:, a], v[f[:, b]])
            np.add.at(n, f[:, a], 1)
        v = np.where(n[:, None] > 0, v * 0.5 + 0.5 * total / np.maximum(n, 1)[:, None], v)
    return v, f


# --- Причёски --------------------------------------------------------------------------

def tail(start, points, radius, count, width, rng, wave=0.0):
    """Пучок прядей вдоль ломаной start -> points."""
    knots = np.vstack([start, points])
    t = np.linspace(0, len(knots) - 1, 26)
    path = np.stack([np.interp(t, range(len(knots)), knots[:, k]) for k in range(3)], 1)
    for _ in range(3):
        path[1:-1] = (path[:-2] + 2 * path[1:-1] + path[2:]) / 4
    u, out = np.linspace(0, 1, 26), []
    for k in range(count):
        a = 6.28 * k / count + rng.uniform(-0.2, 0.2)
        off = np.array([np.cos(a), 0.0, np.sin(a)]) * width * (0.35 + 0.65 * (k % 3 > 0))
        body = np.interp(u, [0, 0.12, 0.6, 1], [0.35, 1.0, 1.0, 0.45])[:, None]
        line = path + off * body
        line[:, 0] += wave * np.sin(u * 14 + a)
        out.append((line, radius * np.interp(u, [0, 0.1, 0.7, 1], [0.8, 1, 0.9, 0.25])))
    return out


def braid(start, end, radius, rng):
    s = np.linspace(0, 1, 60)
    base = start + (end - start) * s[:, None]
    base[:, 2] -= 0.10 * np.sin(3.14 * s)
    turns, out = 4.2, []
    fade = np.interp(s, [0, 0.05, 0.85, 1], [0.6, 1, 0.8, 0.35])
    for k in range(3):
        a = 6.28 * (turns * s + k / 3)
        line = base + np.stack([0.155 * np.sin(a), 0 * s, 0.085 * np.sin(2 * a)], 1) * fade[:, None]
        out.append((line, radius * fade))
    tip = tail(end, [end + [0, -0.18, 0.0], end + [0.0, -0.40, 0.03]], 0.05, 5, 0.05, rng)
    return out + tip


def bun(centre, size, rng):
    out = []
    for k in range(7):
        s = np.linspace(0, 1, 22)
        a, tilt = 6.28 * (0.85 * s + k / 7), 0.5 * np.sin(k * 2.1)
        r = size * (0.55 + 0.45 * np.sin(3.14 * (k + 0.5) / 7))
        line = centre + np.stack([r * np.cos(a), r * np.sin(a) * np.cos(tilt), size * np.cos(3.14 * (k + 0.5) / 7) + r * np.sin(a) * np.sin(tilt) * 0.4], 1)
        out.append((line, np.full(22, size * 0.42)))
    return out


def parted(x0, sweep=1.0, back=0.25):
    """Пробор на линии x0: волосы расходятся в стороны и чуть назад."""
    def flow(p, q):
        side = np.where(q[:, 0] > x0, 1.0, -1.0)
        front = np.clip((q[:, 2] + 0.20) / 0.70, 0, 1)            # на затылке волосы падают вниз
        return np.stack([side * sweep * (0.10 + 0.90 * front), -0.25 - 0.9 * np.abs(q[:, 0] - x0) - 1.2 * (1 - front), -back * front], 1)
    return flow


def styles():
    face_free = lambda front, side, back: (lambda r: np.where(r[:, 2] > 0.8, front, np.where(r[:, 2] > 0.1, side, back)))
    away = lambda p, q: q - CROWN
    slick = lambda p, q: np.stack([q[:, 0] * 0.15, np.where(q[:, 2] > 0.2, 0.15, -0.8), np.full(len(p), -1.0)], 1)
    # Спереди вверх и вбок, на висках и затылке вниз.
    brushed = lambda p, q: np.where((q[:, 2] > 0.35)[:, None] & (q[:, 1] > 7.85)[:, None],
                                    np.stack([-0.55 - 0.3 * q[:, 0], np.full(len(p), 0.5), np.full(len(p), -0.75)], 1),
                                    np.stack([0.4 * (q[:, 0] - CROWN[0]), np.full(len(p), -1.0), np.full(len(p), -0.55)], 1))
    ears_free = lambda nape: (lambda r: np.where((np.abs(r[:, 0]) > 0.52) & (r[:, 2] > -0.10), 7.38, nape))
    top, low, mid = np.array([0.0, 7.78, -0.66]), np.array([0.0, 6.92, -0.50]), np.array([0.0, 8.05, -0.52])
    return {
        "buzz": ("Ёжик", Style(count=0, cap=0.045, triangles=1100)),
        "crop": ("Короткая", Style(region=trimmed, flow=brushed, end=ears_free(6.95), length=lambda r: np.where(r[:, 1] > 7.9, 0.30, 0.17), count=220, radius=0.070, lift=0.065,
                 cap=0.085, blend=0.035, triangles=2600)),
        "side": ("Набок", Style(region=trimmed, flow=parted(0.30, 1.0, 0.05), end=face_free(7.55, 7.34, 6.9), length=0.95, count=120, radius=0.125, lift=0.12, cap=0.075, seed=3, triangles=2600)),
        "back": ("Зачёс назад", Style(region=trimmed, flow=slick, end=6.85, length=1.7, count=110, radius=0.10, lift=0.085, cap=0.06, gravity=0.45, seed=4, triangles=2600)),
        "fringe": ("С чёлкой", Style(ears=True, flow=away, end=face_free(7.05, 7.05, 6.75), front=7.68, length=1.6, count=150, radius=0.105, lift=0.085, cap=0.07, face=False, gravity=0.95, seed=5, triangles=2800)),
        "bob": ("Каре", Style(ears=True, flow=parted(0.16), end=6.30, count=160, radius=0.125, lift=0.10, cap=0.07, seed=6, gravity=0.95, triangles=3200)),
        "wavy": ("Волнистые", Style(ears=True, flow=parted(-0.18), end=5.55, count=150, radius=0.13, lift=0.12, cap=0.08, seed=7, gravity=0.95, wave=(0.075, 0.62), triangles=3600)),
        "long": ("Длинные", Style(ears=True, flow=parted(0.0), end=lambda r: np.where(r[:, 2] > 0.6, 4.9, 4.35), count=160, radius=0.125, lift=0.10, cap=0.07, seed=8, gravity=1.0, triangles=3800)),
        "ponytail": ("Хвост", Style(gather=top, count=95, radius=0.085, lift=0.06, cap=0.06, face=False, seed=9, triangles=3000,
                     extra=lambda rng: tail(top, [top + [0, 0.10, -0.24], top + [0, -0.45, -0.46], top + [0, -1.30, -0.40], top + [0, -2.05, -0.26]], 0.12, 9, 0.15, rng))),
        "bun": ("Пучок", Style(gather=mid, count=95, radius=0.085, lift=0.06, cap=0.06, face=False, seed=10, triangles=3000,
                extra=lambda rng: bun(mid + [0, 0.10, -0.20], 0.23, rng))),
        "braid": ("Коса", Style(gather=low, count=95, radius=0.085, lift=0.06, cap=0.06, face=False, seed=11, triangles=3400,
                  extra=lambda rng: braid(low + [0, -0.05, -0.02], np.array([0.0, 4.55, -0.76]), 0.115, rng))),
        "curly": ("Кудри", Style(ears=True, count=0, cap=0.14, noise=0.03, clumps=(300, 0.125, 0.15), blend=0.045, seed=12, triangles=3800)),
        "afro": ("Афро", Style(ears=True, count=0, cap=0.52, fade=0.75, noise=0.03, blend=0.05, seed=13, triangles=3200)),
        "locs": ("Дреды", Style(ears=True, flow=parted(0.0, 1.0, 0.5), end=6.05, count=105, radius=0.060, lift=0.085, cap=0.045, gravity=0.95, blend=0.014, seed=14, wave=(0.03, 0.9), triangles=4200)),
    }


def beards():
    # Над губой волосы идут вдоль неё к углам рта, ниже падают вниз.
    along = lambda q: ((q[:, 1] > 6.76) & (np.abs(q[:, 0]) < 0.31))[:, None]
    down = lambda p, q: np.where(along(q), np.stack([np.sign(q[:, 0]) * 1.0, np.full(len(p), -0.22), np.zeros(len(p))], 1),
                                 np.stack([-0.25 * q[:, 0], np.full(len(p), -1.0), np.full(len(p), 0.12)], 1))
    chin = lambda p: np.minimum(beardline(p), 0.30 - np.abs(p[..., 0]))
    lip = lambda p: np.minimum.reduce([beardline(p), p[..., 1] - 6.79, 0.34 - np.abs(p[..., 0])])
    part = lambda p, q: np.stack([np.sign(q[:, 0]) * 1.0, np.full(len(p), -0.45), np.zeros(len(p))], 1)
    # По бокам рта и под губой прядей нет, только ровная подложка: иначе они лезут на губы, как клыки.
    short = dict(face=False, gravity=0.8, blend=0.03, bare=lambda r: (r[:, 1] > 6.52) & (r[:, 1] < 6.80) & (np.abs(r[:, 0]) < 0.33))
    return {
        "short": ("Короткая", Style(region=beardline, flow=down, end=6.18, length=lambda r: np.where(r[:, 1] > 6.80, np.where(np.abs(r[:, 0]) < 0.31, 0.24, 0.13), 0.13), count=130, radius=0.046, lift=0.030, cap=0.060, triangles=1500, seed=21, **short)),
        "full": ("Полная", Style(region=beardline, flow=down, end=5.72, length=lambda r: np.where((r[:, 1] > 6.80) & (np.abs(r[:, 0]) < 0.31), 0.30, 0.62), count=130, radius=lambda r: np.where((r[:, 1] > 6.80) & (np.abs(r[:, 0]) < 0.31), 0.055, 0.080), lift=0.055, cap=0.075, triangles=1900, seed=22, **short)),
        "goatee": ("Эспаньолка", Style(region=chin, flow=down, end=5.98, length=lambda r: np.where(r[:, 1] > 6.80, 0.24, 0.32), count=60, radius=0.052, lift=0.04, cap=0.055, triangles=900, seed=23, **short)),
        "moustache": ("Усы", Style(region=lip, flow=part, end=6.55, length=0.34, count=26, radius=0.05, lift=0.05, cap=0.04, triangles=700, seed=24, **{**short, "bare": None})),
    }


def build_named(job, heads, points, normals):
    """Одна причёска по имени: так их можно лепить параллельно."""
    kind, key = job
    style = (styles() if kind == "hair" else beards())[key][1]
    covered = style.ears
    return dict(build(style, heads[covered], points, normals), ears_covered=covered)

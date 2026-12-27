"""Причёски и бороды из отдельных прядей.

Прядь это узкая выпуклая лента с острым концом: по хребту она приподнята, края прижаты. Ленты лежат
внахлёст слоями, как черепица, поэтому у причёски видны пряди, а не один кусок. Прядь сначала ползёт
по голове туда, куда волосы зачёсаны, потом падает под своей тяжестью. Рисунок волосков идёт вдоль
пряди: у каждой точки есть место на её развёртке в пикселях по 4 мм.

Плотные вещи (ёжик, афро) это не пряди, а облако: его поверхность считаем из поля расстояний.
Координаты те же, что у нейтрального человека: x влево, y вверх, z вперёд, 10 см в единице.
"""
from dataclasses import dataclass, field, replace

import meshoptimizer
import numpy as np
from scipy.spatial import cKDTree
from skimage.measure import marching_cubes

CROWN = np.array([0.0, 8.38, 0.10])                     # макушка, откуда расходятся волосы
CELL = 0.036                                            # шаг сетки поля для облаков
PIXEL = 0.04                                            # пиксель рисунка, 4 мм


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def ramp(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def at(value, roots):
    """Число или правило f(корни): одно значение на прядь."""
    return value(roots) if callable(value) else np.full(len(roots), float(value))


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


# --- Где растут волосы ------------------------------------------------------------------

def hairline(p):
    """Насколько точка кожи внутри зоны роста волос: больше 0 внутри. То же в шейдере."""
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


def above(level):
    """Только выше этой высоты: виски и затылок выбриты."""
    return lambda p: np.minimum(hairline(p), p[..., 1] - level - 0.25 * np.clip(-p[..., 2], 0, 1))


def ring(p):
    """Венчик вокруг лысины. Сзади его край выше, чем на висках."""
    return np.minimum(hairline(p), 7.70 + 0.10 * ramp(0.3, -0.5, p[..., 2]) - p[..., 1])


def receding(p):
    """Залысины: у висков линия волос отступила, на темени остался островок."""
    x, z = np.abs(p[..., 0]), p[..., 2]
    back = np.interp(x, [0, 0.16, 0.34, 0.60], [1.10, 0.98, 0.42, 0.62])
    return np.minimum(hairline(p), back + 0.70 * ramp(7.86, 7.46, p[..., 1]) - z)


def beardline(p):
    """То же для бороды: щёки ниже линии от виска к углу рта, без губ и шеи."""
    x, y, z = np.abs(p[..., 0]), p[..., 1], p[..., 2]
    top = np.interp(x, [0, 0.22, 0.34, 0.50, 0.66, 0.78], [6.875, 6.865, 6.80, 6.92, 7.12, 7.30])
    under = np.interp(z, [0.2, 0.6, 1.0], [6.45, 6.28, 6.12])
    lips = np.hypot(x / 0.258, (y - 6.705) / 0.114) - 1
    back = np.interp(y, [6.66, 6.92], [0.30, 0.56])      # у мочки борода кончается перед ухом
    return np.minimum.reduce([top - y, y - under, z - back, lips * 0.15])


def chin(p):
    """Подбородок без шеи: под губой узкий островок, книзу шире."""
    y, z = p[..., 1], p[..., 2]
    under = np.interp(z, [0.7, 1.05, 1.3], [6.50, 6.30, 6.24])
    wide = np.interp(y, [6.40, 6.50, 6.57, 6.62], [0.27, 0.23, 0.12, 0.07])
    return np.minimum.reduce([beardline(p), wide - np.abs(p[..., 0]), 6.62 - y, y - under])


def lip(p):
    return np.minimum.reduce([beardline(p), p[..., 1] - 6.79, 0.33 - np.abs(p[..., 0])])


def pencil(p):
    """Тонкая полоска усов вдоль края верхней губы."""
    x = np.abs(p[..., 0])
    edge = 6.705 + 0.114 * np.sqrt(np.clip(1 - (x / 0.258) ** 2, 0, 1))
    return np.minimum.reduce([np.minimum(beardline(p), 0.27 - x) + 0.012, 0.062 - (p[..., 1] - edge), p[..., 1] - edge + 0.008])


def around_mouth(p):
    """Усы, подбородок и дорожки между ними по углам рта."""
    x, y = np.abs(p[..., 0]), p[..., 1]
    path = np.minimum.reduce([beardline(p), 0.36 - x, x - 0.20, y - 6.45, 6.90 - y])
    return np.maximum.reduce([chin(p), lip(p), path])


def jaw(p):
    """Полоса по краю челюсти от виска до виска."""
    x, y = np.abs(p[..., 0]), p[..., 1]
    top = np.interp(x, [0, 0.25, 0.45, 0.60, 0.72], [6.52, 6.55, 6.70, 6.95, 7.30])
    return np.minimum(beardline(p), top - y)


def sideburns(p):
    x, y = np.abs(p[..., 0]), p[..., 1]
    return np.minimum.reduce([beardline(p), x - np.interp(y, [6.4, 6.8, 7.2], [0.36, 0.44, 0.60])])


# --- Пряди ------------------------------------------------------------------------------

@dataclass
class Layer:
    """Один слой прядей. Все размеры в десятках сантиметров."""
    count: int = 80
    width: object = 0.22                                # ширина пряди: число или f(корни)
    length: object = 9.0
    end: object = -9.0                                  # до какой высоты растут: число или f(корни)
    flow: object = None                                 # куда зачёсаны: f(точка, корень) -> вектор
    lift: object = 0.07                                 # высота над кожей
    rise: float = 0.18                                  # на каком расстоянии от корня прядь поднимается
    region: object = hairline
    where: object = None                                # какие корни брать: f(корни) -> bool
    gravity: float = 0.75
    rows: int = 7                                       # рядов точек вдоль пряди
    wave: tuple = (0.0, 0.6)                            # волна в плоскости пряди: размах, длина
    curl: tuple = (0.0, 0.3)                            # завиток штопором: радиус, шаг
    gather: object = None                               # точка сбора хвоста, пучка, косы
    over: tuple = (0.0, 0.35, -1.0)                     # куда идти там, где точка сбора прямо за головой
    taper: tuple = (0.40, 1.0, 0.85, 0.0)               # ширина у корня, на трети, на двух третях, на конце
    arch: float = 0.30                                  # насколько хребет выше краёв, в долях ширины
    dark: float = 1.0                                   # нижние слои темнее
    root: float = 0.55                                  # насколько темно у корней
    shy: bool = True                                    # отводить от лица
    fringe: float = 0.0                                 # до какой высоты чёлка, 0: чёлки нет
    vary: float = 0.16                                  # разброс длины
    stray: float = 0.10                                 # разброс направления
    keep: float = 0.55                                  # сколько прежнего направления остаётся на каждом шаге
    shoulder: bool = True                               # останавливаться на плечах
    tilt: float = 0.0                                   # поворот ленты вокруг своей оси
    tight: bool = False                                 # стянута: завиток человека её не гнёт


@dataclass
class Style:
    layers: list = field(default_factory=list)
    extra: object = None                                # f(rng) -> готовые жгуты и ленты
    cloud: dict = None                                  # облако: толщина, бугры, кудри-шарики
    ears: bool = False                                  # волосы закрывают уши
    seed: int = 1
    beard: bool = False


def spread(points, count, rng):
    """Выбирает корни равномерно: каждый следующий дальше всего от уже выбранных."""
    first = int(rng.integers(len(points)))
    chosen, d = [first], np.linalg.norm(points - points[first], axis=1)
    for _ in range(min(count, len(points)) - 1):
        i = int((d * rng.uniform(0.8, 1.0, len(d))).argmax())
        chosen.append(i)
        d = np.minimum(d, np.linalg.norm(points - points[i], axis=1))
    return np.array(chosen)


def grow(layer, style, head, roots, normals, rng):
    """Ведёт все пряди слоя сразу. Возвращает для каждой ломаную и нормаль кожи вдоль неё."""
    n, ds, steps = len(roots), 0.05, 170
    lift = at(layer.lift, roots) * rng.uniform(0.72, 1.20, n)
    end = at(layer.end, roots) + rng.normal(0, 0.05, n)
    length = at(layer.length, roots) * rng.uniform(1 - layer.vary, 1 + layer.vary, n)
    own = rng.normal(0, layer.stray, (n, 3))
    phase, alive, made = rng.uniform(0, 6.28, n), np.ones(n, bool), np.zeros(n)
    p = roots + normals * 0.012
    path, live, ups, direction = [p.copy()], [alive.copy()], [normals.copy()], None
    low_lift = 0.012
    for _ in range(steps):
        q, nn, height = head.nearest(p)
        comb = unit(layer.flow(p, roots) if layer.flow else q - CROWN) + own
        off = np.clip((height - 0.20) / 0.3, 0, 1)
        if style.beard:                                                      # под подбородком прядь свисает, а не липнет к коже
            off = np.maximum(off, ramp(-0.10, -0.55, nn[:, 1]))
        else:
            off = np.clip(off + np.clip(hairline(q) * -2.0, 0, 1), 0, 1)
        fall = off[:, None]
        if layer.gather is not None:
            target = layer.gather(p) if callable(layer.gather) else np.broadcast_to(layer.gather, p.shape)
            # Надо лбом точка сбора лежит по ту сторону головы, и пути к ней по коже нет: ведём назад.
            through = np.clip(-(unit(target - p) * nn).sum(1), 0, 1) ** 2
            comb, fall = unit(target - p) + own * 0.3 + (through * 1.6)[:, None] * np.array(layer.over), fall * 0
        comb = unit(comb - (comb * nn).sum(1, keepdims=True) * nn * (1 - fall))
        want = unit(comb * (1 - fall * layer.gravity) + np.array([0, -1.0, 0]) * fall * layer.gravity)
        direction = want if direction is None else unit(direction * layer.keep + want * (1 - layer.keep))
        step = p + direction * ds
        q, nn, height = head.nearest(step)
        need = low_lift + (lift - low_lift) * ramp(0, layer.rise, made + ds)
        step += nn * np.clip(need - height, 0, None)[:, None]                 # не проваливаться в голову и плечи
        if layer.gather is None:                                             # и не отлетать, пока под прядью кожа
            on_scalp = off < 0.3 if style.beard else hairline(q) > 0.03
            step -= nn * (np.clip(height - need * 1.4, 0, 0.03) * on_scalp)[:, None]
        if layer.shy:                                                        # не закрывать лицо
            open_ = np.interp(step[:, 1], [6.2, 7.2, 7.9], [0.60, 0.64, 0.42])
            block = (step[:, 2] > 0.72) & (np.abs(step[:, 0]) < open_) & (step[:, 1] < 7.92)
            sign = np.where(step[:, 0] == 0, 1, np.sign(step[:, 0]))
            step[block, 0] = (sign * open_)[block]
        moved = np.linalg.norm(step - p, axis=1)
        if layer.gather is not None:
            before, after = (np.linalg.norm(target - v, axis=1) for v in (p, step))
            alive &= (after > 0.09) & ((after < before) | (before > 0.6))
        alive &= (p[:, 1] > end) & (made < length)
        if layer.fringe:
            alive &= ~((step[:, 2] > 0.70) & (np.abs(step[:, 0]) < 0.62) & (step[:, 1] < layer.fringe + 0.05 * np.sin(phase)))
        if layer.shoulder:
            alive &= ~((step[:, 1] < 6.15) & (np.abs(step[:, 0]) > 0.95))
        if head.ears is not None and not style.beard:                        # открытое ухо прядь не пересекает
            alive &= head.ears.query(step)[0] > 0.085
        p = np.where(alive[:, None], step, p)
        made += moved * alive
        path.append(p.copy())
        live.append(alive.copy())
        ups.append(nn.copy())
        if not alive.any():
            break
    path, live, ups = np.stack(path, 1), np.stack(live, 1), np.stack(ups, 1)
    count = live.sum(1)
    return [(path[i, :count[i] + 1], ups[i, :count[i] + 1]) for i in range(n) if count[i] >= 2]


def along(line, columns, rows):
    """Ставит на ломаной столько точек через равные расстояния. Вместе с ней пересчитывает столбцы."""
    s = np.r_[0, np.linalg.norm(np.diff(line, axis=0), axis=1).cumsum()]
    want = np.linspace(0, s[-1], rows)
    pick = lambda c: np.stack([np.interp(want, s, c[:, k]) for k in range(c.shape[1])], 1)
    return pick(line), [pick(c) for c in columns], want


class Mesh:
    """Копит пряди причёски. Сами ленты и жгуты собирает движок (engine/src/hair.rs), в данные идут
    только линии: место, нормаль и ширина в каждом ряду. Так сотня прядей весит как одна картинка."""

    def __init__(self):
        self.lines, self.mass = [], []

    def ribbon(self, line, up, width, arch, shade, dark, head=None, tilt=0.0, tight=True):
        """Лента вдоль line. width: ширина в каждом ряду. tight: завиток человека её не гнёт."""
        if tilt:
            side = unit(np.cross(unit(np.gradient(line, axis=0)), up))
            up = up * np.cos(tilt) - side * np.sin(tilt)
        self.lines.append(dict(line=line, up=unit(up), width=width, sides=int(tight), arch=arch, shade=shade, dark=np.broadcast_to(dark, len(line))))

    def tube(self, line, radius, shade, dark=1.0, sides=5):
        """Жгут: коса, дреды, скрученный пучок."""
        tangent = unit(np.gradient(line, axis=0))
        ref = np.where(np.abs(tangent[:, 1:2]) > 0.9, [[1.0, 0, 0]], [[0, 1.0, 0]])
        a = unit(np.cross(tangent, ref))
        for r in range(1, len(line)):                   # без перекрута: каждое кольцо продолжает прежнее
            a[r] = unit(a[r - 1] - tangent[r] * (a[r - 1] @ tangent[r]))
        self.lines.append(dict(line=line, up=a, width=2 * radius, sides=sides, arch=0.0, shade=shade, dark=np.broadcast_to(dark, len(line))))

    def cloud(self, points, faces, shade, ao):
        """Облако: ёжик, афро. У него нет прядей, поэтому хранится целиком."""
        self.mass.append((points, faces, np.clip(shade, 0, 1), np.clip(ao, 0, 1)))

    def joined(self, head):
        """Линии с тенью: точка темнее, если над ней лежат другие пряди. Тогда видно, что слоёв много."""
        if self.lines:
            line, up, half = (np.vstack([l["line"] for l in self.lines]), np.vstack([l["up"] for l in self.lines]), np.concatenate([l["width"] for l in self.lines]) / 2)
            who = np.repeat(np.arange(len(self.lines)), [len(l["line"]) for l in self.lines])
            dark = np.concatenate([l["dark"] for l in self.lines])
            _, out, _ = head.nearest(line)
            tree = cKDTree(line)
            d, i = tree.query(line, k=22, distance_upper_bound=0.30)
            ok = np.isfinite(d)
            i = np.where(ok, i, 0)
            over = ((line[i] - line[:, None]) * out[:, None]).sum(-1)
            cover = (ok & (over > 0.030) & (who[i] != who[:, None])).sum(1)
            ridge = np.clip(dark / (1 + 0.10 * cover), 0.12, 1)
            k = 0
            for l in self.lines:
                n = len(l["line"])
                l["ao"] = ridge[k:k + n]
                k += n
        return dict(lines=self.lines, mass=self.mass)


def comb(layer, style, head, scalp, normals, mesh, rng):
    """Сажает слой прядей."""
    inside = layer.region(scalp) > 0.015
    if layer.where is not None:
        inside &= layer.where(scalp)
    if head.ears is not None and not style.beard:
        inside &= head.ears.query(scalp)[0] > 0.10
    if not inside.any():
        return
    roots, up = scalp[inside], normals[inside]
    chosen = spread(roots, layer.count, rng)
    roots, up = roots[chosen], up[chosen]
    widths = at(layer.width, roots) * rng.uniform(0.75, 1.25, len(roots))
    lines = grow(layer, style, head, roots, up, rng)
    for k, (line, ups) in enumerate(lines):
        total = np.linalg.norm(np.diff(line, axis=0), axis=1).sum()
        width = widths[min(k, len(widths) - 1)]
        # На виток нужно хотя бы четыре ряда, иначе кудри выйдут зигзагом. Круглыми их сделает движок.
        turns = max(total / layer.curl[1] if layer.curl[0] else 0, total / layer.wave[1] if layer.wave[0] else 0)
        line, (ups,), s = along(line, [ups], int(np.clip(turns * 4.3, layer.rows, 48)))
        t = s / max(s[-1], 1e-6)
        if layer.wave[0] or layer.curl[0]:
            tangent = unit(np.gradient(line, axis=0))
            side = unit(np.cross(tangent, ups))
            grown = ramp(0.05, 0.35, t)[:, None]          # у корня волосы прямые
            phase = rng.uniform(0, 6.28)
            line = line + side * layer.wave[0] * np.sin(phase + s * 6.28 / layer.wave[1])[:, None] * grown
            if layer.curl[0]:
                turn = phase + s * 6.28 / layer.curl[1]
                line = line + (side * np.cos(turn)[:, None] + unit(ups) * (0.8 + np.sin(turn))[:, None]) * layer.curl[0] * grown
        shape = np.interp(t, [0, 0.33, 0.67, 1.0], layer.taper)
        width = np.maximum(min(width, total * 0.9) * shape, 0.012 * (t < 0.99) + 0.002)
        mesh.ribbon(line, ups, width, layer.arch, rng.uniform(0, 1), layer.dark * np.interp(t, [0, 0.16, 1], [layer.root, 1.0, 1.0]), head, layer.tilt * rng.normal(), layer.tight or layer.gather is not None)


# --- Облака ------------------------------------------------------------------------------

def tree_yz(points, p):
    """Расстояние до точек, если смотреть сбоку."""
    return cKDTree(points[:, 1:]).query(p[:, 1:])[0]


def cloud(mesh, style, head, scalp, rng):
    """Ёжик, афро и короткие кудри: сплошной слой над кожей с буграми."""
    o = dict(cap=0.05, fade=0.16, noise=0.0, size=0.17, clumps=None, blend=0.04, region=hairline, triangles=2400, fuzz=None) | style.cloud
    inside = o["region"](scalp) > 0.02
    scalp = scalp[inside]
    low = scalp.min(0) - o["cap"] - 0.45
    shape = np.ceil((scalp.max(0) + o["cap"] + 0.45 - low) / CELL).astype(int) + 1
    axes = [low[k] + np.arange(shape[k]) * CELL for k in range(3)]
    flat = np.stack(np.meshgrid(*axes, indexing="ij"), -1).reshape(-1, 3)
    q, _, height = head.nearest(flat)
    region = o["region"](q)
    f = 6.28 / o["size"]
    bumps = o["noise"] * (np.sin(flat[:, 0] * f + 2 * np.sin(flat[:, 1] * f * 0.6)) * np.sin(flat[:, 1] * f + 1.3) * np.sin(flat[:, 2] * f + np.sin(flat[:, 0] * f * 0.7)))
    thick = o["cap"](q) if callable(o["cap"]) else o["cap"]
    thick = thick * np.clip(region / o["fade"], 0, 1) ** 0.5 + bumps * np.clip(region / 0.12, 0, 1)
    d = np.maximum(np.maximum(height - thick, -region * 0.8), -height - 0.06)
    if o["clumps"]:
        n, r, up = o["clumps"]
        pick = rng.choice(len(scalp), n)
        base, nn, _ = head.nearest(scalp[pick])
        centres = base + nn * (up * rng.uniform(0.3, 1.25, n))[:, None]
        sizes = r * rng.uniform(0.7, 1.25, n)
        near, i = cKDTree(centres).query(flat, k=4)
        for k in range(4):
            e = near[:, k] - sizes[i[:, k]]
            h = np.clip(0.5 + 0.5 * (d - e) / o["blend"], 0, 1)
            d = d + (e - d) * h - o["blend"] * h * (1 - h)
    if head.ears is not None:                           # вокруг открытого уха волос нет
        ears = head.ears.data
        for side in (-1, 1):
            part = ears[ears[:, 0] * side > 0]
            out = np.abs(flat[:, 0]) - np.abs(part[:, 0]).min()
            free = np.maximum(0.055 - head.ears.query(flat)[0], np.minimum(0.055 - tree_yz(part, flat), out - 0.08))
            d = np.where(flat[:, 0] * side > 0, np.maximum(d, free), d)
    grid = d.reshape(shape)
    v, f, _, _ = marching_cubes(grid, 0.0, spacing=(CELL,) * 3)
    v, f = v + low, f[:, ::-1].copy()
    _, _, height = head.nearest(v)                      # изнанку у самой кожи не видно
    f = f[~(height[f] < -0.015).all(1)]
    for _ in range(2):                                  # сглаживаем ступеньки сетки
        total, n = np.zeros_like(v), np.zeros(len(v))
        for a, b in ((0, 1), (1, 2), (2, 0)):
            np.add.at(total, f[:, a], v[f[:, b]])
            np.add.at(n, f[:, a], 1)
        v = np.where(n[:, None] > 0, v * 0.5 + 0.5 * total / np.maximum(n, 1)[:, None], v)
    out = np.zeros(f.size, np.uint32)
    n = meshoptimizer.simplify(out, f.reshape(-1).astype(np.uint32), v.astype(np.float32), target_index_count=o["triangles"] * 3, target_error=1.0)
    used, f = np.unique(out[:n].reshape(-1, 3), return_inverse=True)
    v, f = v[used], f.reshape(-1, 3)
    normal = np.zeros_like(v)
    face = np.cross(v[f[:, 1]] - v[f[:, 0]], v[f[:, 2]] - v[f[:, 0]])
    for k in range(3):
        np.add.at(normal, f[:, k], face)
    normal = unit(normal)
    if (normal * (v - head.nearest(v)[0])).sum() < 0:
        f, normal = f[:, ::-1], -normal

    def sample(p):
        i = np.clip(np.rint((p - low) / CELL).astype(int), 0, np.array(grid.shape) - 1)
        return grid[i[:, 0], i[:, 1], i[:, 2]]
    ao = np.mean([np.clip(sample(v + normal * d) / d, 0, 1) for d in (0.05, 0.10, 0.18)], 0)
    _, _, height = head.nearest(v)
    ao = np.clip(0.25 + 0.75 * ao, 0, 1) * np.clip(0.55 + height / 0.12, 0.5, 1)
    shade = 0.5 + 0.5 * np.sin(v[:, 0] * 37) * np.sin(v[:, 1] * 41) * np.sin(v[:, 2] * 43)
    mesh.cloud(v, f, shade, ao)
    if o["fuzz"]:
        fuzz(mesh, v, normal, ao, *o["fuzz"], rng)


def fuzz(mesh, points, normals, ao, count, size, rng):
    """Короткие завитки по поверхности облака: край причёски пушистый, а не гладкий, как у мяча."""
    chosen = spread(points[ao > 0.35], count, rng)
    for p, n in zip(points[ao > 0.35][chosen], normals[ao > 0.35][chosen]):
        side = unit(np.cross(n, rng.normal(size=3)))
        long = size * rng.uniform(0.6, 1.3)
        t = np.linspace(0, 1, 4)[:, None]
        line = p - n * 0.03 + n * (long * np.sin(t * 2.4)) + side * (long * 0.8 * t) + np.cross(n, side) * (long * 0.35 * np.sin(t * 5 + rng.uniform(0, 6)))
        mesh.ribbon(line, np.tile(n, (4, 1)), 0.055 * np.array([0.8, 1.0, 0.8, 0.05]), 0.30, rng.uniform(0, 1), np.array([0.6, 1.0, 1.0, 1.0]))


# --- Готовые вещи: хвост, коса, пучок -----------------------------------------------------

def smooth_line(knots, rows):
    """Плавная кривая через узлы."""
    knots = np.asarray(knots, float)
    t = np.linspace(0, len(knots) - 1, rows * 4)
    line = np.stack([np.interp(t, range(len(knots)), knots[:, k]) for k in range(3)], 1)
    for _ in range(rows):
        line[1:-1] = (line[:-2] + 2 * line[1:-1] + line[2:]) / 4
    return along(line, [], rows)[0]


def tail(mesh, knots, width, count, rng, rows=9, spread_=0.13, wave=(0.0, 0.6), curl=0.0):
    """Хвост: пряди выходят из одной точки, расходятся и сужаются к концу."""
    middle = smooth_line(knots, rows)
    t = np.linspace(0, 1, rows)
    axis = unit(middle[-1] - middle[0])
    for k in range(count):
        a = 6.28 * k / count + rng.uniform(-0.25, 0.25)
        around = unit(np.cross(axis, [np.sin(1.3), 0.2, np.cos(1.3)])) * np.cos(a) + np.cross(axis, unit(np.cross(axis, [np.sin(1.3), 0.2, np.cos(1.3)]))) * np.sin(a)
        far = spread_ * (1.0 if k % 3 else 0.35) * rng.uniform(0.8, 1.15)
        body = np.interp(t, [0, 0.12, 0.55, 1], [0.25, 0.9, 1.0, 0.55])[:, None]
        cut = rng.uniform(0.82, 1.0)
        line = middle + around * far * body
        line = along(line[: max(int(rows * cut), 4)], [], rows)[0]
        s = np.linspace(0, 1, rows)
        side = unit(np.cross(axis, around))
        line = line + side * (wave[0] * np.sin(a * 3 + s * 6.28 / wave[1]) * ramp(0.1, 0.4, s))[:, None]
        if curl:
            line = line + around * (curl * np.sin(a * 2 + s * 26) * ramp(0.1, 0.4, s))[:, None]
        mesh.ribbon(line, np.tile(around, (rows, 1)), width * np.interp(s, [0, 0.15, 0.7, 1], [0.6, 1.0, 0.85, 0.02]), 0.35, rng.uniform(0, 1), 1.0 if k % 3 else 0.6, tight=False)


def braid(mesh, knots, thick, rng, rows=34, turns=None, tip=0.40):
    """Коса из трёх жгутов и кисточка на конце."""
    base = smooth_line(knots, rows)
    s = np.r_[0, np.linalg.norm(np.diff(base, axis=0), axis=1).cumsum()]
    tangent = unit(np.gradient(base, axis=0))
    side = unit(np.cross(tangent, [0.0, 0.12, 1.0]))
    out = np.cross(side, tangent)
    turns = turns or s[-1] / (thick * 5.2)
    t = s / s[-1]
    fade = np.interp(t, [0, 0.05, 0.75, 1], [0.7, 1, 0.85, 0.5])
    for k in range(3):
        a = 6.28 * (turns * t + k / 3)
        line = base + (side * (np.sin(a) * thick * 1.05)[:, None] + out * (np.sin(2 * a) * thick * 0.60)[:, None]) * fade[:, None]
        mesh.tube(line, thick * 0.80 * fade, rng.uniform(0.2, 0.8))
    if tip:
        end = base[-1]
        down = tangent[-1] * 0.5 + np.array([0, -0.5, 0])
        tail(mesh, [end, end + down * tip * 0.5, end + down * tip], thick * 1.0, 6, rng, rows=5, spread_=thick * 0.8)


def coil(mesh, centre, size, axis, rng, turns=2.3, rows=26, strands=3):
    """Пучок: пряди скручены вокруг оси улиткой."""
    axis = unit(np.asarray(axis, float))
    a0 = unit(np.cross(axis, [0.3, 1.0, 0.2]))
    b0 = np.cross(axis, a0)
    t = np.linspace(0, 1, rows)
    for k in range(strands):
        a = 6.28 * (turns * t + k / strands)
        r = size * np.interp(t, [0, 0.6, 1.0], [1.0, 0.72, 0.18])
        up = size * np.interp(t, [0, 0.6, 1.0], [0.05, 0.55, 0.85])
        line = centre + a0 * (r * np.cos(a))[:, None] + b0 * (r * np.sin(a))[:, None] + axis * up[:, None]
        mesh.tube(line, np.interp(t, [0, 0.1, 0.8, 1], [0.6, 1, 0.9, 0.4]) * size * 0.40, rng.uniform(0.2, 0.8))


def band(mesh, centre, axis, size, rng):
    """Перетяжка: виток пряди вокруг основания хвоста."""
    axis = unit(np.asarray(axis, float))
    a0 = unit(np.cross(axis, [0.3, 1.0, 0.2]))
    b0 = np.cross(axis, a0)
    a = np.linspace(0, 6.6, 11)
    line = centre + a0 * (size * np.cos(a))[:, None] + b0 * (size * np.sin(a))[:, None]
    mesh.tube(line, np.full(11, size * 0.42), 0.15, 0.55)


# --- Сборка --------------------------------------------------------------------------------

def build(style, head, scalp, normals):
    """Готовая причёска: линии прядей и облака."""
    rng = np.random.default_rng(style.seed)
    mesh = Mesh()
    if style.cloud:
        cloud(mesh, style, head, scalp, rng)
    for layer in style.layers:
        comb(layer, style, head, scalp, normals, mesh, rng)
    loose = mesh.lines
    mesh.lines = []
    if style.extra:
        style.extra(mesh, rng)
    # Сначала то, без чего причёски нет (коса, пучок, хвост), потом пряди вперемешку: у человека
    # с жидкими волосами движок рисует только первую их часть, и она ложится ровно по всей голове.
    firm = len(mesh.lines)
    mesh.lines += [loose[i] for i in rng.permutation(len(loose))]
    return dict(mesh.joined(head), firm=firm)


# --- Причёски --------------------------------------------------------------------------------

def away(p, r):
    """От макушки во все стороны: как волосы лежат сами."""
    return p - CROWN


def parted(x0, sweep=1.0, back=0.25):
    """Пробор на линии x0: волосы расходятся в стороны и чуть назад."""
    def flow(p, r):
        side = np.where(p[:, 0] > x0, 1.0, -1.0)
        front = np.clip((p[:, 2] + 0.20) / 0.70, 0, 1)            # на затылке волосы падают вниз
        return np.stack([side * sweep * (0.10 + 0.90 * front), -0.25 - 0.9 * np.abs(p[:, 0] - x0) - 1.2 * (1 - front), -back * front], 1)
    return flow


def swept(sign, up=0.45, back=-0.35):
    """Все на одну сторону: верх с подъёмом, виски и затылок вниз."""
    def flow(p, r):
        top = (r[:, 1] > 7.80)[:, None]
        return np.where(top, np.stack([np.full(len(p), float(sign)), np.full(len(p), up), np.full(len(p), back)], 1),
                        np.stack([0.5 * p[:, 0], np.full(len(p), -1.0), np.full(len(p), -0.45)], 1))
    return flow


def slick(p, r):
    """Назад, на затылке вниз."""
    return np.stack([p[:, 0] * 0.15, np.where(p[:, 2] > 0.1, 0.12, -0.85), np.full(len(p), -1.0)], 1)


def forward(p, r):
    """Вперёд на лоб, на висках и затылке вниз."""
    return np.where((r[:, 1] > 7.75)[:, None], np.stack([0.25 * p[:, 0], np.full(len(p), -0.2), np.full(len(p), 1.0)], 1),
                    np.stack([0.4 * p[:, 0], np.full(len(p), -1.0), np.full(len(p), 0.15)], 1))


def raised(p, r):
    """Дыбом: вверх и чуть вперёд."""
    return np.stack([0.7 * p[:, 0], np.full(len(p), 1.0), 0.4 * (p[:, 2] - 0.2)], 1)


is_top = lambda r: r[:, 1] > 7.80
is_crown = lambda r: (r[:, 1] > 8.05) & (r[:, 2] < 0.70)
is_side = lambda r: r[:, 1] <= 7.86
by_place = lambda front, side, back: (lambda r: np.where(r[:, 2] > 0.75, front, np.where(r[:, 2] > 0.05, side, back)))


def clipped(length=0.24, region=trimmed, level=None, count=300):
    """Коротко стриженные виски и затылок."""
    where = is_side if level is None else (lambda r: r[:, 1] <= level)
    down = lambda p, r: np.stack([0.4 * p[:, 0], np.full(len(p), -1.0), np.full(len(p), -0.55)], 1)
    return Layer(count=count, width=0.090, length=length, flow=down, lift=0.034, rise=0.12, region=region, where=where, rows=5, taper=(0.30, 1.0, 0.8, 0.0), arch=0.40, stray=0.13, shy=False, dark=0.9)


def flowing(flow, end, count=1.0, width=0.24, lift=0.10, wave=(0.0, 0.6), rows=9, gravity=0.92, region=hairline, curl=(0.0, 0.3), part=None, **more):
    """Распущенные волосы: тёмный нижний слой, основной и редкие выбившиеся пряди. part: где пробор,
    вдоль него корней больше, иначе там просвечивает кожа."""
    base = Layer(**(dict(flow=flow, end=end, wave=wave, rows=rows, gravity=gravity, region=region, curl=curl, arch=0.24) | more))
    out = [replace(base, count=int(66 * count), width=width * 1.20, lift=lift * 0.45, dark=0.62),
           replace(base, count=int(116 * count), width=width * 0.84, lift=lift),
           replace(base, count=int(18 * count), width=width * 0.60, lift=lift * 0.95, stray=0.14, vary=0.24)]
    # Макушку, откуда волосы расходятся, прикрывают короткие широкие пряди.
    out.append(replace(base, count=26, width=width * 1.1, lift=lift * 0.3, length=0.6, end=7.6, where=is_crown, taper=(0.95, 1.0, 0.8, 0.0), dark=0.62, root=0.9, wave=(0.0, 0.6), curl=(0.0, 0.3)))
    if part is not None:
        line = lambda r: (np.abs(r[:, 0] - part) < 0.055) & (r[:, 1] > 7.85)
        out.append(replace(base, count=44, width=width * 0.62, lift=lift * 0.5, where=line, stray=0.05, taper=(0.9, 1.0, 0.85, 0.0), root=0.75, region=lambda p: hairline(p) + 0.03))
        out = [replace(l, where=beside(l.where, part)) for l in out]
    return out


def beside(where, part):
    """На самом проборе волосы не растут: там видна полоска кожи (её рисует шейдер)."""
    return lambda r: (np.abs(r[:, 0] - part) > 0.012) & (True if where is None else where(r))


def pulled(to, count=110, lift=0.045, region=hairline):
    """Волосы, собранные к одной точке: гладко прижаты к голове."""
    base = Layer(gather=to, region=region, shy=False, rows=8, taper=(0.75, 1.0, 0.9, 0.45), arch=0.28, stray=0.05, rise=0.10)
    return [replace(base, count=int(count * 0.55), width=0.26, lift=lift * 0.5, dark=0.66), replace(base, count=count, width=0.185, lift=lift)]


def wisps(count=10, end=6.9):
    """Тонкие пряди, которые выбились у висков."""
    side = lambda r: (r[:, 2] > 0.75) & (np.abs(r[:, 0]) > 0.34)
    return Layer(count=count, width=0.07, end=end, where=side, flow=parted(0.0), lift=0.05, rows=7, wave=(0.03, 0.5), gravity=0.95, stray=0.15)


def styles():
    # Точки, куда собирают волосы: макушка, затылок высоко и низко.
    crown, high, middle, low = np.array([0.0, 8.52, -0.02]), np.array([0.0, 8.02, -0.60]), np.array([0.0, 7.55, -0.66]), np.array([0.0, 6.88, -0.52])
    short_top = lambda length, lift, flow, count=130, width=0.17, **more: Layer(count=count, width=width, length=length, flow=flow, lift=lift, region=trimmed, where=is_top, rows=6, shy=False, **more)
    side_part = lambda sign: (lambda r: (r[:, 1] > 7.70))

    def two_tails(make):
        def extra(mesh, rng):
            for sign in (1, -1):
                make(mesh, rng, sign)
        return extra

    def halves(end, count=80):
        """Каждая половина головы собирается к своей точке."""
        out = []
        for sign in (1, -1):
            half = lambda r, s=sign: r[:, 0] * s >= -0.005
            out += [replace(l, where=beside(half, 0.0), over=(1.0 * sign, 0.05, -0.55)) for l in pulled(end * np.array([sign, 1, 1]), count)]
        return out

    def rows_of_braids(end, count, thick, lift, seed):
        """Много тонких кос: каждая это жгут, выросший из кожи."""
        return Layer(count=count, width=thick, end=end, lift=lift, flow=parted(0.0, 1.0, 0.5), gravity=0.96, rows=14, vary=0.10, taper=(0.9, 1.0, 0.95, 0.30))

    flat = lambda r: np.where(r[:, 2] > 0.6, 4.75, 4.25)
    return {
        # Короткие
        "buzz": Style(cloud=dict(cap=0.042, triangles=1000)),
        "crop": Style(seed=2, layers=[clipped(0.25), short_top(0.36, 0.045, swept(-0.55, 0.15, 0.55), 110, 0.15, stray=0.18, dark=0.62), short_top(0.46, 0.095, swept(-0.55, 0.15, 0.55), 170, 0.105, stray=0.22)]),
        "caesar": Style(seed=3, layers=[clipped(0.22), short_top(0.34, 0.035, forward, 110, 0.14, fringe=7.80, stray=0.10, dark=0.65), short_top(0.42, 0.065, forward, 190, 0.100, fringe=7.80, stray=0.12)]),
        "undercut": Style(seed=4, layers=[Layer(count=70, width=0.26, length=0.9, flow=swept(-1.0, 0.5, -0.5), lift=0.10, region=above(7.86), rows=8, shy=False, dark=0.6),
                                                                              Layer(count=95, width=0.21, length=1.05, flow=swept(-1.0, 0.7, -0.6), lift=0.20, region=above(7.86), rows=8, shy=False)]),
        "side": Style(seed=5, layers=[clipped(0.27), Layer(count=60, width=0.27, length=0.85, flow=parted(0.30, 1.0, 0.05), lift=0.08, region=trimmed, where=is_top, rows=8, dark=0.6, shy=False),
                                      Layer(count=95, width=0.22, length=0.95, flow=parted(0.30, 1.0, 0.10), lift=0.17, region=trimmed, where=is_top, rows=8, shy=False),
                                      Layer(count=30, width=0.15, length=0.80, flow=parted(0.30, 1.0, 0.05), lift=0.09, region=trimmed, where=beside(lambda r: (np.abs(r[:, 0] - 0.30) < 0.06) & (r[:, 1] > 7.85), 0.30), rows=7, shy=False, stray=0.06, taper=(0.8, 1.0, 0.85, 0.0), root=0.75)]),
        "quiff": Style(seed=6, layers=[clipped(0.24), Layer(count=60, width=0.24, length=0.55, flow=slick, lift=0.10, region=trimmed, where=is_top, rows=6, dark=0.6, shy=False),
                                       Layer(count=100, width=0.20, length=lambda r: np.interp(r[:, 2], [-0.2, 0.9, 1.2], [0.40, 0.80, 0.95]), flow=lambda p, r: np.stack([0.1 * p[:, 0], np.full(len(p), 0.9), np.full(len(p), -0.7)], 1),
                                             lift=lambda r: np.interp(r[:, 2], [0.0, 0.8, 1.2], [0.10, 0.22, 0.30]), rise=0.30, region=trimmed, where=is_top, rows=8, shy=False)]),
        "spiky": Style(seed=7, layers=[clipped(0.24), Layer(count=130, width=0.17, length=0.42, flow=raised, lift=0.34, rise=0.45, region=trimmed, where=is_top, rows=5, taper=(1.0, 0.9, 0.55, 0.0), shy=False, stray=0.22),
                                       replace(clipped(0.30), where=is_top, count=120, width=0.15, dark=0.6)]),
        "messy": Style(seed=8, layers=[Layer(count=190, width=0.17, length=0.48, flow=away, lift=0.06, region=hairline, rows=6, stray=0.28, dark=0.62, shy=False, end=by_place(7.62, 7.20, 6.80)),
                                       Layer(count=190, width=0.12, length=0.62, flow=swept(0.6, 0.3, 0.3), lift=0.15, region=hairline, rows=7, stray=0.55, wave=(0.03, 0.4), shy=False, end=by_place(7.62, 7.15, 6.75))]),
        "back": Style(seed=9, layers=[Layer(count=70, width=0.28, length=1.5, end=6.80, flow=slick, lift=0.05, region=trimmed, rows=9, dark=0.6, shy=False), Layer(count=120, width=0.20, length=1.7, end=6.78, flow=slick, lift=0.11, rise=0.25, region=trimmed, rows=9, shy=False)]),
        "pixie": Style(seed=10, ears=True, layers=[Layer(count=170, width=0.17, length=0.50, flow=away, lift=0.05, rows=6, dark=0.62, shy=False, end=by_place(7.70, 7.10, 6.72)),
                                                   Layer(count=190, width=0.115, length=0.68, flow=parted(0.34, 1.0, -0.15), lift=0.11, rows=7, shy=False, fringe=7.66, end=by_place(7.60, 7.02, 6.70))]),
        "bowl": Style(seed=11, ears=True, layers=[Layer(count=26, width=0.27, length=0.6, flow=away, lift=0.03, rows=6, dark=0.62, shy=False, where=is_crown, taper=(0.95, 1.0, 0.8, 0.0), root=0.9),
                                                  Layer(count=100, width=0.25, length=1.5, flow=away, lift=0.05, rows=9, dark=0.62, fringe=7.66, shy=False, end=by_place(7.6, 7.12, 7.02), gravity=0.98, arch=0.2),
                                                  Layer(count=190, width=0.165, length=1.5, flow=away, lift=lambda r: np.interp(r[:, 1], [7.4, 8.2], [0.12, 0.075]), rows=9, fringe=7.63, shy=False, end=by_place(7.6, 7.08, 6.98), gravity=0.98, vary=0.03, stray=0.035, arch=0.2)]),
        "mohawk": Style(seed=12, layers=[Layer(count=60, width=0.22, length=0.62, flow=raised, lift=0.60, rise=0.62, region=lambda p: np.minimum(hairline(p), 0.17 - np.abs(p[..., 0])), rows=6, taper=(1.0, 1.0, 0.7, 0.0), shy=False, stray=0.10, dark=0.7),
                                                                             Layer(count=70, width=0.17, length=0.75, flow=raised, lift=0.72, rise=0.72, region=lambda p: np.minimum(hairline(p), 0.14 - np.abs(p[..., 0])), rows=6, taper=(1.0, 1.0, 0.7, 0.0), shy=False, stray=0.14)]),
        # С лысиной
        "receding": Style(seed=13, layers=[replace(clipped(0.25), region=lambda p: np.minimum(trimmed(p), receding(p))), Layer(count=190, width=0.115, length=0.50, flow=slick, lift=0.06, region=lambda p: np.minimum(trimmed(p), receding(p)), where=is_top, rows=6, shy=False)]),
        "balding": Style(seed=14, layers=[Layer(count=300, width=lambda r: np.interp(7.72 - r[:, 1], [0.0, 0.22], [0.045, 0.095]), length=0.30, flow=lambda p, r: np.stack([0.3 * p[:, 0], np.full(len(p), -1.0), np.full(len(p), -0.5)], 1), lift=0.045, region=lambda p: np.minimum(trimmed(p), ring(p)), rows=5, shy=False, stray=0.2)]),
        "monk": Style(seed=15, ears=False, layers=[Layer(count=100, width=0.22, length=0.60, end=by_place(7.62, 7.38, 6.80), flow=away, lift=0.04, region=lambda p: np.minimum(hairline(p), 8.10 - p[..., 1]), rows=6, fringe=7.70, shy=False, dark=0.62), Layer(count=190, width=0.125, length=0.64, end=by_place(7.62, 7.38, 6.80), flow=away, lift=0.08, region=lambda p: np.minimum(hairline(p), 8.10 - p[..., 1]), rows=6, fringe=7.70, shy=False, vary=0.06)]),
        # Средние
        "fringe": Style(seed=16, ears=True, layers=[replace(l, fringe=7.62, shy=False) for l in flowing(away, by_place(7.0, 7.0, 6.72), 1.35, 0.185, 0.075, rows=9, length=1.7, arch=0.22, stray=0.06)]),
        "bob": Style(seed=17, ears=True, layers=flowing(parted(0.16), 6.32, 1.0, 0.25, 0.12, part=0.16)),
        "bobfringe": Style(seed=18, ears=True, layers=[replace(l, fringe=7.62, shy=False, vary=0.05) for l in flowing(away, by_place(6.36, 6.34, 6.42), 1.35, 0.20, 0.085, rows=10, arch=0.22, stray=0.06)]),
        "shoulder": Style(seed=19, ears=True, layers=flowing(parted(0.05, 1.0, 0.55), 5.95, 1.0, 0.24, 0.12, wave=(0.025, 0.8), part=0.05)),
        "wavy": Style(seed=20, ears=True, layers=flowing(parted(-0.18), 5.62, 1.0, 0.25, 0.15, wave=(0.075, 0.62), rows=13, part=-0.18)),
        "backlong": Style(seed=21, ears=False, layers=flowing(slick, 5.75, 1.0, 0.24, 0.10, wave=(0.02, 0.9), rows=11, shy=False)),
        # Длинные
        "long": Style(seed=22, ears=True, layers=flowing(parted(0.0), flat, 1.0, 0.27, 0.11, rows=12, part=0.0)),
        "longfringe": Style(seed=23, ears=True, layers=flowing(parted(0.0), flat, 1.0, 0.27, 0.11, rows=12) + [Layer(count=34, width=0.19, flow=lambda p, r: np.stack([0.25 * p[:, 0], np.full(len(p), -0.4), np.full(len(p), 1.0)], 1), where=lambda r: (r[:, 2] > 0.78) & (np.abs(r[:, 0]) < 0.42),
                                                                                                                       length=0.75, fringe=7.60, lift=0.13, rows=6, shy=False, vary=0.05)]),
        "longwavy": Style(seed=24, ears=True, layers=flowing(parted(0.22), flat, 1.0, 0.27, 0.15, wave=(0.085, 0.75), rows=16, part=0.22)),
        "longside": Style(seed=25, ears=True, layers=flowing(parted(0.34, 1.0, 0.15), flat, 1.0, 0.27, 0.14, wave=(0.03, 1.1), rows=13, part=0.34)),
        "halfup": Style(seed=26, ears=True, layers=[replace(l, where=lambda r: r[:, 1] < 7.70) for l in flowing(parted(0.0), flat, 0.9, 0.27, 0.09, rows=12)] + [replace(l, where=lambda r: r[:, 1] >= 7.62) for l in pulled(high + [0, -0.10, 0], 80)],
                        extra=lambda mesh, rng: (band(mesh, high + [0, -0.10, -0.04], [0, 0.2, -1], 0.09, rng), tail(mesh, [high + [0, -0.10, -0.04], high + [0, -0.30, -0.24], high + [0, -1.10, -0.20], high + [0, -2.0, -0.14]], 0.24, 9, rng, spread_=0.16))),
        # Собранные
        "ponytail": Style(seed=27, layers=pulled(high) + [wisps(6)], extra=lambda mesh, rng: (band(mesh, high + [0, 0.02, -0.05], [0, 0.35, -1], 0.10, rng),
                          tail(mesh, [high + [0, 0.02, -0.04], high + [0, 0.10, -0.30], high + [0, -0.55, -0.50], high + [0, -1.45, -0.42], high + [0, -2.25, -0.28]], 0.25, 17, rng, rows=11, spread_=0.22))),
        "lowpony": Style(seed=28, layers=pulled(low) + [wisps(8)], extra=lambda mesh, rng: (band(mesh, low + [0, 0, -0.03], [0, -0.6, -1], 0.10, rng),
                         tail(mesh, [low, low + [0, -0.30, -0.16], low + [0, -1.10, -0.14], low + [0, -2.10, -0.16]], 0.24, 11, rng, rows=10, spread_=0.13, wave=(0.03, 0.8)))),
        "topknot": Style(seed=29, layers=pulled(crown, 90, region=above(7.62)), extra=lambda mesh, rng: (band(mesh, crown + [0, 0.02, 0], [0, 1, -0.15], 0.10, rng), coil(mesh, crown + [0, 0.06, -0.01], 0.20, [0, 1, -0.15], rng))),
        "highbun": Style(seed=30, layers=pulled(crown + [0, -0.06, -0.18]) + [wisps(8)], extra=lambda mesh, rng: coil(mesh, crown + [0, -0.02, -0.20], 0.29, [0, 1, -0.45], rng, 2.6)),
        "bun": Style(seed=31, layers=pulled(middle) + [wisps(8)], extra=lambda mesh, rng: coil(mesh, middle + [0, 0.02, -0.04], 0.27, [0, 0.25, -1], rng, 2.6)),
        "lowbun": Style(seed=32, layers=pulled(low + [0, 0.12, 0]) + [wisps(10, 6.6)], extra=lambda mesh, rng: coil(mesh, low + [0, 0.10, -0.06], 0.26, [0, -0.1, -1], rng, 2.4)),
        "braid": Style(seed=33, layers=pulled(low) + [wisps(8)], extra=lambda mesh, rng: braid(mesh, [low + [0, 0.04, -0.02], low + [0, -0.35, -0.22], low + [0, -1.25, -0.22], low + [0, -2.35, -0.24]], 0.105, rng)),
        "sidebraid": Style(seed=34, layers=[replace(l, over=(0.75, 0.25, -0.65)) for l in pulled(lambda p: np.where((p[:, 0] < 0.02)[:, None], [[0.16, 7.10, -0.62]], [[0.55, 6.62, -0.10]]))] + [wisps(8)], extra=lambda mesh, rng: braid(mesh, [[0.55, 6.64, -0.10], [0.74, 6.22, 0.22], [0.78, 5.45, 1.02], [0.72, 4.35, 1.42]], 0.105, rng)),
        "twobraids": Style(seed=35, layers=halves(np.array([0.58, 6.86, -0.12])), extra=two_tails(lambda mesh, rng, sign: braid(mesh, np.array([[0.58, 6.88, -0.12], [0.80, 6.40, 0.10], [0.84, 5.50, 0.98], [0.76, 4.35, 1.42]]) * [sign, 1, 1], 0.085, rng, rows=30))),
        "crownbraid": Style(seed=36, ears=False, layers=pulled(np.array([0.0, 7.30, -0.62]), region=hairline) + [wisps(8)], extra=lambda mesh, rng: braid(mesh, [[0.0, 7.62, -0.70], [0.55, 7.76, -0.42], [0.82, 8.00, 0.18], [0.55, 8.32, 0.72], [0.0, 8.42, 0.92], [-0.55, 8.32, 0.72], [-0.82, 8.00, 0.18], [-0.55, 7.76, -0.42], [0.0, 7.62, -0.70]], 0.085, rng, rows=54, tip=0)),
        # Кудри и африканские
        "shortcurls": Style(seed=37, cloud=dict(cap=0.07, noise=0.02, size=0.13, clumps=(200, 0.075, 0.07), region=trimmed, triangles=1700),
                            layers=[Layer(count=230, width=0.075, length=0.42, flow=away, lift=0.12, region=trimmed, rows=9, curl=(0.045, 0.17), taper=(0.7, 1.0, 1.0, 0.35), stray=0.45, shy=False, end=by_place(7.72, 7.25, 6.90))]),
        "curly": Style(seed=38, ears=True, cloud=dict(cap=0.10, noise=0.03, clumps=(240, 0.12, 0.12), blend=0.045, triangles=2000),
                       layers=[Layer(count=95, width=0.13, length=0.95, end=by_place(7.66, 6.75, 6.45), flow=away, lift=0.17, rows=13, curl=(0.075, 0.30), taper=(0.8, 1.0, 1.0, 0.35), gravity=0.9, stray=0.25)]),
        "longcurls": Style(seed=39, ears=True, layers=[Layer(count=80, width=0.30, end=5.35, flow=parted(0.10), lift=0.08, rows=9, dark=0.55, gravity=0.94, wave=(0.05, 0.6), taper=(0.8, 1.0, 0.85, 0.0)),
                                                       Layer(count=40, width=0.20, end=6.6, flow=parted(0.10), lift=0.09, where=beside(lambda r: (np.abs(r[:, 0] - 0.10) < 0.08) & (r[:, 1] > 7.85), 0.10), rows=9, gravity=0.94, wave=(0.05, 0.6), taper=(0.8, 1.0, 0.85, 0.0), root=0.8, stray=0.06),
                                                       Layer(count=85, width=0.15, end=5.10, flow=parted(0.10), lift=0.17, rows=19, curl=(0.10, 0.52), taper=(0.8, 1.0, 1.0, 0.30), gravity=0.92, stray=0.2)]),
        "shortafro": Style(seed=40, cloud=dict(cap=0.17, fade=0.35, noise=0.022, size=0.12, region=hairline, triangles=1700, fuzz=(420, 0.055))),
        "afro": Style(seed=41, ears=True, cloud=dict(cap=0.46, fade=0.75, noise=0.035, size=0.16, blend=0.05, triangles=2200, fuzz=(620, 0.075))),
        "puffs": Style(seed=42, layers=halves(np.array([0.52, 8.10, -0.18]), 70), extra=two_tails(lambda mesh, rng, sign: puff(mesh, np.array([0.66 * sign, 8.32, -0.24]), 0.36, rng))),
        "cornrows": Style(seed=43, extra=lambda mesh, rng: None, layers=[]),
        "boxbraids": Style(seed=44, ears=True, layers=[rows_of_braids(lambda r: np.where(r[:, 2] > 0.6, 5.2, 4.9), 130, 0.085, 0.075, 44)]),
        "locs": Style(seed=45, ears=True, layers=[rows_of_braids(6.05, 110, 0.115, 0.085, 45)]),
    }


def puff(mesh, centre, size, rng):
    """Шарик афро: бугристая сфера."""
    a, b = np.meshgrid(np.linspace(0, 2 * np.pi, 15), np.linspace(0, np.pi, 9))
    way = np.stack([np.sin(b) * np.cos(a), np.cos(b), np.sin(b) * np.sin(a)], -1).reshape(-1, 3)
    r = size * (1 + 0.06 * np.sin(way[:, 0] * 9 + 1) * np.sin(way[:, 1] * 8) * np.sin(way[:, 2] * 9 + 2))
    grid = np.arange(9 * 15).reshape(9, 15)
    faces = np.concatenate([np.stack([grid[:-1, :-1], grid[1:, :-1], grid[1:, 1:]], -1).reshape(-1, 3), np.stack([grid[:-1, :-1], grid[1:, 1:], grid[:-1, 1:]], -1).reshape(-1, 3)])
    fuzz(mesh, centre + way * r[:, None], way, np.ones(len(way)), 130, 0.07, rng)
    mesh.cloud(centre + way * r[:, None], faces, 0.5 + 0.5 * np.sin(way[:, 0] * 14) * np.sin(way[:, 1] * 13), np.clip(0.75 + 0.25 * way[:, 1], 0.4, 1))


# --- Бороды -------------------------------------------------------------------------------------

def beards():
    moustache_zone = lambda q: (q[:, 1] > 6.78) & (np.abs(q[:, 0]) < 0.33)
    below = lambda q: ~moustache_zone(q)
    # Над губой волосы идут вдоль неё к углам рта, ниже падают вниз.
    down = lambda p, r: np.stack([-0.20 * p[:, 0], np.full(len(p), -1.0), np.full(len(p), 0.10)], 1)
    # Усы сначала идут вбок, а у углов рта загибаются вниз.
    side = lambda fall, out=0.0: (lambda p, r: np.stack([np.where(r[:, 0] >= 0, 1.0, -1.0), -fall * (0.35 + 1.9 * ramp(0.10, 0.34, np.abs(p[:, 0]))), np.full(len(p), out)], 1))
    to_point = lambda y, z: (lambda p, r: unit(np.array([0.0, y, z]) - p) + np.array([0, -0.5, 0]))
    # Подкрученные усы сходятся в острые кончики по бокам.
    to_side = lambda p, r: unit(np.stack([np.where(r[:, 0] >= 0, 0.60, -0.60), np.full(len(p), 6.84), np.full(len(p), 1.12)], 1) - p)
    base = Layer(shy=False, shoulder=False, stray=0.26, vary=0.30, rise=0.10, arch=0.16, rows=5, taper=(0.35, 1.0, 0.70, 0.0), gravity=0.75, root=0.85)
    # Усы: корни только над губой, пряди от желобка к углам рта.
    def whiskers(length=0.26, fall=0.30, lift=0.035, width=0.085, count=46, out=0.0, region=lip, **more):
        return replace(base, **(dict(count=count, width=width, length=length, flow=side(fall, out), lift=lift, region=region, where=moustache_zone, stray=0.12, vary=0.18, arch=0.28) | more))
    def growth(length, count=170, width=0.10, lift=0.03, region=beardline, flow=down, **more):
        return replace(base, count=count, width=width, length=length, flow=flow, lift=lift, region=region, where=below, **more)
    # Коротко стриженная борода под челюстью ещё короче, иначе она висит щёткой.
    def trimmed_under(length, under=0.40):
        return lambda r: at(length, r) * np.interp(r[:, 1], [6.38, 6.52], [under, 1.0])
    # Чем ближе к подбородку, тем длиннее борода; на щеках она короткая.
    def longer(cheek, front):
        def rule(r):
            ahead = ramp(0.62, 0.20, np.abs(r[:, 0])) * ramp(0.55, 1.05, r[:, 2]) * np.interp(r[:, 1], [6.45, 6.62, 6.95], [1.0, 0.75, 0.10])
            return cheek + (front - cheek) * ahead
        return rule
    style = lambda seed, *layers, extra=None: Style(seed=seed, layers=list(layers), extra=extra, beard=True, ears=True)
    end_chin = np.array([0.0, 6.24, 1.30])
    return {
        "short": style(61, growth(trimmed_under(longer(0.21, 0.24)), 420, 0.055, 0.022), whiskers(0.20, 0.45, 0.024, 0.065, 60)),
        "medium": style(62, growth(trimmed_under(longer(0.24, 0.40), 0.7), 170, 0.095, 0.028, dark=0.7), growth(trimmed_under(longer(0.26, 0.48), 0.7), 380, 0.062, 0.045), whiskers(0.26, 0.50, 0.040, 0.075, 60)),
        "full": style(63, growth(longer(0.28, 0.85), 180, 0.12, 0.04, dark=0.68, rows=7), growth(longer(0.30, 1.00), 370, 0.072, 0.065, rows=7), whiskers(0.32, 0.65, 0.050, 0.085, 60)),
        "long": style(64, growth(longer(0.28, 1.80), 180, 0.13, 0.05, dark=0.66, rows=10, flow=to_point(4.6, 1.15), wave=(0.03, 0.6), gravity=0.45), growth(longer(0.30, 2.05), 350, 0.078, 0.075, rows=10, flow=to_point(4.5, 1.2), wave=(0.03, 0.6), gravity=0.45), whiskers(0.44, 0.95, 0.055, 0.09, 60)),
        "forked": style(65, *[growth(longer(0.22, 1.20), c, w, l, dark=d, rows=8, flow=lambda p, r: np.stack([np.where(r[:, 0] >= 0, 0.24, -0.24) - 0.9 * p[:, 0] + np.where(r[:, 0] >= 0, 0.14, -0.14), np.full(len(p), -1.0), np.full(len(p), 0.08)], 1)) for c, w, l, d in ((170, 0.12, 0.04, 0.66), (360, 0.075, 0.065, 1.0))], whiskers(0.34, 0.75, 0.050, 0.085, 60)),
        "braided": style(66, growth(longer(0.26, 0.45), 380, 0.065, 0.040, flow=to_point(5.95, 1.30), gravity=0.15), whiskers(0.30, 0.65, 0.045, 0.08, 60), extra=lambda mesh, rng: braid(mesh, [end_chin + [0, 0.02, -0.02], end_chin + [0, -0.35, 0.02], end_chin + [0, -1.05, 0.0]], 0.075, rng, rows=22, tip=0.22)),
        "goatee": style(67, growth(trimmed_under(0.27, 0.45), 150, 0.070, 0.030, chin), whiskers(0.23, 0.55, 0.028, 0.070, 56)),
        "circle": style(68, growth(trimmed_under(0.21), 220, 0.065, 0.024, around_mouth), whiskers(0.24, 0.85, 0.026, 0.065, 60)),
        "vandyke": style(69, growth(0.50, 140, 0.075, 0.045, chin, flow=to_point(5.80, 1.40), rows=6, gravity=0.0, stray=0.10), whiskers(0.42, 0.0, 0.040, 0.075, 56, flow=to_side, stray=0.03, tight=True)),
        "chinstrap": style(70, growth(trimmed_under(0.22), 340, 0.055, 0.024, jaw)),
        "sideburns": style(71, growth(trimmed_under(0.28), 300, 0.062, 0.035, sideburns)),
        "wisp": style(72, growth(0.95, 13, 0.055, 0.020, chin, flow=to_point(5.2, 1.42), rows=9, wave=(0.02, 0.5), gravity=0.2), whiskers(0.62, 0.95, 0.018, 0.045, 10, rows=8)),
        "moustache": style(73, whiskers(0.27, 0.62, 0.030, 0.10, 40, dark=0.7), whiskers(0.30, 0.55, 0.048, 0.080, 60)),
        "handlebar": style(74, whiskers(0.30, 0.22, 0.045, 0.085, 60, 0.05), extra=lambda mesh, rng: [handle(mesh, sign, rng) for sign in (1, -1)]),
        "walrus": style(75, whiskers(0.24, 1.50, 0.050, 0.11, 60, dark=0.65), whiskers(0.32, 0.95, 0.085, 0.085, 80)),
        "pencil": style(76, whiskers(0.14, 0.30, 0.009, 0.034, 110, region=pencil)),
    }


def handle(mesh, sign, rng):
    """Закрученный кверху ус."""
    for k in range(3):
        knots = np.array([[0.20, 6.76, 1.42], [0.34, 6.70, 1.32], [0.47, 6.74, 1.22], [0.50, 6.86, 1.20]]) + rng.normal(0, 0.012, (4, 3))
        line = smooth_line(knots * [sign, 1, 1], 8)
        mesh.ribbon(line, np.tile(unit(np.array([0.5 * sign, 0.2, 1.0])), (8, 1)), 0.085 * np.interp(np.linspace(0, 1, 8), [0, 0.4, 1], [1.0, 0.8, 0.05]), 0.5, rng.uniform(0, 1), 1.0)


def cornrows(mesh, head, rng):
    """Косички вдоль головы: от линии лба к затылку, вплотную к коже."""
    for k, x in enumerate(np.linspace(-1.38, 1.38, 21)):
        # Дольки, как у арбуза: полюса у лба и затылка, поэтому на висках ряды тоже есть.
        turn = np.linspace(1.25, -1.45, 60)
        side, up = np.sin(x * 1.35), np.cos(x * 1.35)
        guide = np.array([0.0, 7.45, 0.32]) + np.stack([0.80 * side * np.cos(turn * 0.92), 1.05 * up * np.cos(turn * 0.92), 1.02 * np.sin(turn)], 1)
        q, n, _ = head.nearest(guide)
        keep = hairline(q) > 0.03
        if head.ears is not None:
            keep &= head.ears.query(q)[0] > 0.09
        # Ухо может разрезать ряд надвое: каждый кусок плетём отдельно.
        for run in np.split(np.arange(len(q)), np.nonzero(np.diff(keep.astype(int)))[0] + 1):
            if not keep[run[0]] or len(run) < 7:
                continue
            line, (up_,), s = along(q[run] + n[run] * 0.024, [n[run]], int(np.clip(len(run) * 0.6, 8, 32)))
            bumps = 1 + 0.20 * np.sin(s * 6.28 / 0.105 + k)
            mesh.tube(line, 0.046 * bumps * np.interp(s / s[-1], [0, 0.08, 0.92, 1], [0.5, 1, 1, 0.7]), rng.uniform(0.2, 0.8), sides=4)
            if run[-1] > 50:                            # хвостик свисает с затылка
                end = line[-1]
                mesh.tube(smooth_line([end, end + [0, -0.22, -0.10], end + [0, -0.75, -0.08]], 9), 0.040 * np.interp(np.linspace(0, 1, 9), [0, 0.8, 1], [1, 0.9, 0.4]) * (1 + 0.2 * np.sin(np.arange(9) * 2.4)), rng.uniform(0.2, 0.8), sides=4)


def rope(mesh, layer, style, head, scalp, normals, rng, plait):
    """Слой жгутов вместо лент: дреды и тонкие косы."""
    inside = layer.region(scalp) > 0.03
    roots, up = scalp[inside], normals[inside]
    chosen = spread(roots, layer.count, rng)
    for line, ups in grow(layer, style, head, roots[chosen], up[chosen], rng):
        line, _, s = along(line, [], layer.rows)
        t = s / max(s[-1], 1e-6)
        bumps = 1 + (0.22 if plait else 0.10) * np.sin(s * 6.28 / (0.11 if plait else 0.23) + rng.uniform(0, 6))
        mesh.tube(line, layer.width * 0.5 * np.interp(t, [0, 0.1, 0.8, 1], layer.taper) * bumps * rng.uniform(0.85, 1.15), rng.uniform(0, 1), 1.0, sides=4)


def build_named(job, heads, points, normals):
    """Одна причёска по имени: так их можно лепить параллельно."""
    kind, key = job
    style = (styles() if kind == "hair" else beards())[key]
    head = heads[style.ears]
    if key == "cornrows":
        style = replace(style, extra=lambda mesh, rng: cornrows(mesh, head, rng))
    if key in ("locs", "boxbraids"):
        layer = style.layers[0]
        style = replace(style, layers=[], extra=lambda mesh, rng: rope(mesh, layer, style, head, points, normals, rng, key == "boxbraids"))
    return build(style, head, points, normals)

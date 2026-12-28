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


def hairlip(p):
    """Тонкие усы: полоска над губой, ложбинка под носом чистая."""
    return np.minimum(pencil(p), np.abs(p[..., 0]) - 0.02)


def around_mouth(p):
    """Усы, подбородок и дорожки между ними по углам рта."""
    x, y = np.abs(p[..., 0]), p[..., 1]
    path = np.minimum.reduce([beardline(p), 0.36 - x, x - 0.20, y - 6.45, 6.90 - y])
    return np.maximum.reduce([chin(p), lip(p), path])


def jaw_edge(p):
    """Высота нижнего края челюсти: ниже уже шея."""
    return np.interp(p[..., 2], [0.45, 0.60, 0.80, 1.0, 1.2, 1.4], [6.78, 6.68, 6.58, 6.52, 6.46, 6.36])


def neat(p):
    """Борода с выбритой шеей."""
    return np.minimum(beardline(p), p[..., 1] - jaw_edge(p) + 0.05)


def jaw(p):
    """Полоса по самому краю челюсти от виска до виска."""
    return np.minimum(neat(p), np.maximum(jaw_edge(p) + 0.15 - p[..., 1], 0.70 - p[..., 2]))


def curtain(p):
    """Борода без усов и щёк: по челюсти от уха до уха, на подбородке шире."""
    top = jaw_edge(p) + 0.13 + 0.10 * ramp(0.30, 0.05, np.abs(p[..., 0]))
    return np.minimum(beardline(p), top - p[..., 1])


def sideburns(p):
    y, z = p[..., 1], p[..., 2]
    return np.minimum.reduce([neat(p), y - 6.66, np.interp(y, [6.7, 6.9, 7.2], [0.98, 0.90, 0.72]) - z])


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
    front: object = -1                                  # больше 0: прядь идёт перед ухом, иначе за ухо
    tuck: bool = True                                   # обходить ухо
    hug: float = 0.55                                   # насколько падающая прядь прижимается к шее и щеке
    ragged: float = 0.05                                # насколько неровно подстрижены концы
    lock: tuple = (0, 0.0)                              # локоны: сколько прядей в одном и насколько они сходятся
    roll: float = 0.0                                   # подвёрнутые концы: меньше 0 внутрь, больше 0 наружу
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
    zone: object = None                                 # где растут волосы, если не везде: f(точки)
    shaved: float = 0.0                                 # щетина: у причёски вокруг неё, у бороды под ней (1: тёмная гуща корней)


def spread(points, count, rng):
    """Выбирает корни равномерно: каждый следующий дальше всего от уже выбранных."""
    first = int(rng.integers(len(points)))
    chosen, d = [first], np.linalg.norm(points - points[first], axis=1)
    for _ in range(min(count, len(points)) - 1):
        i = int((d * rng.uniform(0.8, 1.0, len(d))).argmax())
        chosen.append(i)
        d = np.minimum(d, np.linalg.norm(points - points[i], axis=1))
    return np.array(chosen)


# Середина уха и его половины по высоте и глубине вместе с просветом: прядь обходит ухо, а не ложится на него.
EAR, EAR_SIZE = np.array([7.18, 0.45]), np.array([0.37, 0.28])


def around_ear(p, comb, past):
    """Ведёт прядь вокруг уха: past = 1 перед ним, -1 за ним, 0 где ближе."""
    e = (p[:, 1:] - EAR) / EAR_SIZE
    r = np.linalg.norm(e, axis=1)
    # Уходящую от уха прядь не трогаем, иначе она обмотается вокруг него.
    into = -(unit(comb)[:, 1:] * e).sum(1) / np.maximum(r, 0.2)
    near = ramp(1.55, 1.10, r) * ramp(-0.25, 0.25, into) * (np.abs(p[:, 0]) > 0.42)
    along_ = np.stack([-e[:, 1], e[:, 0]], 1)
    along_ = along_ * np.where(past == 0, np.sign((along_ * comb[:, 1:]).sum(1) + 1e-9), past)[:, None]
    along_ = along_ / np.maximum(r, 0.2)[:, None] + e * np.clip(1.08 - r, 0, 1)[:, None] * 3
    way = unit(np.stack([np.zeros(len(p)), along_[:, 0] * EAR_SIZE[0], along_[:, 1] * EAR_SIZE[1]], 1))
    return comb * (1 - near[:, None]) + way * near[:, None]


def grow(layer, style, head, roots, normals, rng):
    """Ведёт все пряди слоя сразу. Возвращает для каждой ломаную и нормаль кожи вдоль неё.

    На голове прядь лежит туда, куда зачёсана. За краем волос её тянет вниз тяжесть, а к шее и щеке
    она прижимается, иначе волосы стоят колоколом. На плече прядь соскальзывает вперёд или назад."""
    n, ds, steps = len(roots), 0.05, 190
    lift = at(layer.lift, roots) * rng.uniform(0.72, 1.20, n)
    end = at(layer.end, roots) + rng.normal(0, layer.ragged, n)
    length = at(layer.length, roots) * rng.uniform(1 - layer.vary, 1 + layer.vary, n)
    own = rng.normal(0, layer.stray, (n, 3))
    past = np.where(at(layer.front, roots) > 0, 1.0, -1.0)
    if layer.gather is not None:                        # стянутые волосы с виска идут над ухом, а не петлёй под ним
        past = np.where((roots[:, 2] > EAR[1]) & (roots[:, 1] > 7.05), -1.0, 0.0)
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
            off = np.clip(off + np.clip(hairline(q) * -3.5, 0, 1), 0, 1)
        fall = off[:, None]
        if layer.gather is not None:
            target = layer.gather(p) if callable(layer.gather) else np.broadcast_to(layer.gather, p.shape)
            # Надо лбом точка сбора лежит по ту сторону головы, и пути к ней по коже нет: ведём назад.
            through = np.clip(-(unit(target - p) * nn).sum(1), 0, 1) ** 2
            comb, fall = unit(target - p) + own * 0.3 + (through * 1.6)[:, None] * np.array(layer.over), fall * 0
        if head.ears is not None and not style.beard and layer.tuck:
            comb = around_ear(p, comb, past)
        comb = unit(comb - (comb * nn).sum(1, keepdims=True) * nn * (1 - fall))
        down = np.tile([0.0, -1.0, 0.0], (n, 1))
        if not style.beard and layer.gather is None:
            # К шее и щеке прядь прижимается, а на спину падает прямо от затылка.
            side = np.abs(nn[:, 0]) + 0.25 * np.clip(nn[:, 2], 0, 1)
            pull = layer.hug * side * np.clip((height - lift - 0.05) / 0.30, 0, 1)
            down = down - nn * [1, 0, 1] * pull[:, None]
            # На плече лежать нельзя: соскальзывает вперёд или назад.
            lying = ramp(0.35, 0.70, nn[:, 1]) * (height < lift + 0.12) * (p[:, 1] < 6.45)
            down = unit(down + np.stack([-0.25 * np.sign(p[:, 0]), np.zeros(n), past * 1.6], 1) * lying[:, None])
        want = unit(comb * (1 - fall * layer.gravity) + down * fall * layer.gravity)
        direction = want if direction is None else unit(direction * layer.keep + want * (1 - layer.keep))
        step = p + direction * ds
        q, nn, height = head.nearest(step)
        need = low_lift + (lift - low_lift) * ramp(0, layer.rise, made + ds)
        step += nn * np.clip(need - height, 0, None)[:, None]                 # не проваливаться в голову и плечи
        if layer.gather is None:                                             # и не отлетать, пока под прядью кожа
            on_scalp = off < 0.3 if style.beard else hairline(q) > 0.03
            step -= nn * (np.clip(height - need * 1.4, 0, 0.03) * on_scalp)[:, None]
        if style.beard:                                                      # борода не расползается по груди и не торчит вперёд
            wide = np.interp(step[:, 1], [4.6, 5.4, 5.9, 6.3, 6.6], [0.24, 0.36, 0.52, 0.68, 0.95])
            step[:, 0], step[:, 2] = np.clip(step[:, 0], -wide, wide), np.minimum(step[:, 2], 1.60)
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
            alive &= ~((step[:, 2] > 0.70) & (np.abs(step[:, 0]) < 0.62) & (step[:, 1] < layer.fringe + layer.ragged * np.sin(phase)))
        if head.ears is not None and not style.beard:                        # сквозь ухо прядь не проходит
            alive &= head.ears.query(step)[0] > 0.05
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


def locks(lines, rows, size, share):
    """Собирает соседние пряди в локоны: чем ближе к концу, тем плотнее."""
    lines = [along(line, [ups], rows)[:2] for line, ups in lines]
    if size < 2 or len(lines) < size:
        return [(line, ups) for line, (ups,) in lines]
    all_ = np.stack([line for line, _ in lines])
    # Соседи те, у кого рядом и корни, и концы.
    key = np.hstack([all_[:, 0], all_[:, rows // 2], all_[:, -1]])
    centre = key[spread(key, max(len(lines) // size, 1), np.random.default_rng(len(lines)))]
    of = ((key[:, None] - centre[None]) ** 2).sum(-1).argmin(1)
    grip = share * ramp(0.15, 1.0, np.linspace(0, 1, rows))[:, None]
    out = []
    for i, (line, (ups,)) in enumerate(lines):
        middle = all_[of == of[i]].mean(0)
        out.append((line + (middle - line) * grip, ups))
    return out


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
    inside = layer.region(scalp) > (rng.uniform(0.0, 0.045, len(scalp)) if style.beard else 0.015)      # край бороды неровный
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
    if layer.lock[0]:
        lines = locks(lines, 40, *layer.lock)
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
        if layer.roll and line[-1, 1] < 7.2:              # чёлку и макушку не подворачиваем
            a = 2.9 * ramp(1 - 0.55 / max(total, 0.6), 1.0, t)
            outward = unit(ups * [1, 0, 1] + 1e-6)
            line = line + outward * (layer.roll * (1 - np.cos(a)))[:, None] + np.stack([0 * a, abs(layer.roll) * (a - np.sin(a)) * 0.75, 0 * a], 1)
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
    most = float(np.max(o["cap"](scalp))) if callable(o["cap"]) else o["cap"]
    low = scalp.min(0) - most - 0.45
    shape = np.ceil((scalp.max(0) + most + 0.45 - low) / CELL).astype(int) + 1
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
    mesh.head = head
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
        return np.stack([side * sweep * (0.03 + 0.97 * front), -0.25 - 0.9 * np.abs(p[:, 0] - x0) - 1.2 * (1 - front), -back * front], 1)
    return flow


def swept(sign, up=0.45, back=-0.35):
    """Все на одну сторону: верх с подъёмом, виски и затылок вниз."""
    def flow(p, r):
        top = (r[:, 1] > 7.80)[:, None]
        return np.where(top, np.stack([np.full(len(p), float(sign)), np.full(len(p), up), np.full(len(p), back)], 1),
                        np.stack([0.5 * p[:, 0], np.full(len(p), -1.0), np.full(len(p), -0.45)], 1))
    return flow


def slick(p, r):
    """Назад, а за макушкой прямо вниз: к середине затылка пряди не сходятся, иначе там торчит хвост."""
    z = p[:, 2]
    return np.stack([0.10 * p[:, 0] * np.clip(z, 0, 1), np.interp(z, [-0.15, 0.35], [-1.0, 0.10]), np.interp(z, [-0.15, 0.35], [-0.05, -1.0])], 1)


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
strip = lambda half: (lambda p: np.minimum(hairline(p), half - np.abs(p[..., 0])))
spot = lambda c, radius: (lambda p: np.minimum(hairline(p) + 0.02, radius - np.linalg.norm(p - np.asarray(c), axis=-1)))
both = lambda *regions: (lambda p: np.maximum.reduce([r(p) for r in regions]))
without = lambda region, hole: (lambda p: np.minimum(region(p), -hole(p)))
# Правило владельца: волосы на виске, перед ухом, остаются спереди, а те, что растут над ухом, уходят за него.
FACE = lambda r: r[:, 2] - 0.62


def clipped(length=0.24, region=trimmed, level=None, count=300):
    """Коротко стриженные виски и затылок."""
    where = is_side if level is None else (lambda r: r[:, 1] <= level)
    down = lambda p, r: np.stack([0.4 * p[:, 0], np.full(len(p), -1.0), np.full(len(p), -0.55)], 1)
    return Layer(count=count, width=0.090, length=length, flow=down, lift=0.034, rise=0.12, region=region, where=where, rows=5, taper=(0.30, 1.0, 0.8, 0.0), arch=0.40, stray=0.13, shy=False, dark=0.9, tuck=False)


def flowing(flow, end, count=1.0, width=0.17, lift=0.095, wave=(0.0, 0.6), rows=11, gravity=0.92, region=hairline, curl=(0.0, 0.3), part=None, **more):
    """Распущенные волосы: тёмный нижний слой, основной и редкие выбившиеся пряди. part: где пробор,
    вдоль него корней больше, иначе там просвечивает кожа."""
    base = Layer(**(dict(flow=flow, end=end, wave=wave, rows=rows, gravity=gravity, region=region, curl=curl, arch=0.24, front=FACE, lock=(6, 0.55)) | more))
    out = [replace(base, count=int(74 * count), width=width * 1.45, lift=lift * 0.45, dark=0.62),
           replace(base, count=int(168 * count), width=width, lift=lift),
           replace(base, count=int(26 * count), width=width * 0.62, lift=lift * 0.95, stray=0.14, vary=0.24, lock=(0, 0))]
    # Макушку, откуда волосы расходятся, прикрывают короткие широкие пряди.
    out.append(replace(base, count=26, width=width * 1.5, lift=lift * 0.3, length=0.6, end=7.6, where=is_crown, taper=(0.95, 1.0, 0.8, 0.0), dark=0.62, root=0.9, wave=(0.0, 0.6), curl=(0.0, 0.3), lock=(0, 0)))
    if part is not None:
        line = lambda r: (np.abs(r[:, 0] - part) < 0.055) & (r[:, 1] > 7.85)
        out.append(replace(base, count=54, width=width * 0.8, lift=lift * 0.5, where=line, stray=0.05, taper=(0.9, 1.0, 0.85, 0.0), root=0.75, region=lambda p: hairline(p) + 0.03, lock=(0, 0)))
        out = [replace(l, where=beside(l.where, part)) for l in out]
    return out


def beside(where, part):
    """На самом проборе волосы не растут: там подложка из мелких волосков, её рисует шейдер."""
    return lambda r: (np.abs(r[:, 0] - part) > 0.007) & (True if where is None else where(r))


def pulled(to, count=130, lift=0.045, region=hairline, **more):
    """Волосы, собранные к одной точке: гладко прижаты к голове."""
    base = Layer(**(dict(gather=to, region=region, shy=False, rows=8, taper=(0.75, 1.0, 0.9, 0.45), arch=0.24, stray=0.05, rise=0.10) | more))
    return [replace(base, count=int(count * 0.5), width=0.25, lift=lift * 0.5, dark=0.66), replace(base, count=count, width=0.155, lift=lift)]


def wisps(count=10, end=6.9):
    """Тонкие пряди, которые выбились у висков."""
    side = lambda r: (r[:, 2] > 0.75) & (np.abs(r[:, 0]) > 0.34)
    return Layer(count=count, width=0.06, end=end, where=side, flow=parted(0.0), lift=0.05, rows=8, wave=(0.03, 0.5), gravity=0.95, stray=0.15, front=1)


def halves(end, count=95, part=0.0, **more):
    """Каждая половина головы собирается к своей точке."""
    out = []
    for sign in (1, -1):
        half = lambda r, s=sign: (r[:, 0] - part) * s >= -0.005
        out += [replace(l, where=beside(half, part), over=(1.0 * sign, 0.05, -0.55)) for l in pulled(np.asarray(end) * [sign, 1, 1], count, **more)]
    return out


def two(make):
    """Одно и то же слева и справа."""
    return lambda mesh, rng: [make(mesh, rng, sign, lambda knots: np.asarray(knots, float) * [sign, 1, 1]) for sign in (1, -1)]


def many(*makes):
    return lambda mesh, rng: [make(mesh, rng) for make in makes]


def forelock(centre, radius, knots, count=9, width=0.10):
    """Длинный чуб или прядь из одного места: растёт пучком и падает по кривой."""
    def make(mesh, rng):
        for _ in range(count):
            off = rng.normal(0, radius * 0.45, 3) * [1, 0.2, 1]
            line = smooth_line(np.asarray(knots, float) + off * np.linspace(1, 0.55, len(knots))[:, None], 14)
            t = np.linspace(0, 1, 14)
            mesh.ribbon(line, np.tile(unit(np.array([np.sign(knots[-1][0]) or 0.0, 0.3, 0.6])), (14, 1)), width * np.interp(t, [0, 0.2, 0.7, 1], [0.7, 1.0, 0.8, 0.05]), 0.25, rng.uniform(0, 1), np.interp(t, [0, 0.15, 1], [0.7, 1, 1]), tight=False)
    return make


def knob(mesh, centre, size, axis, rng, tall=1.0, turns=2.0):
    """Маленький узелок, скрученный улиткой."""
    axis = unit(np.asarray(axis, float))
    a0 = unit(np.cross(axis, [0.3, 1.0, 0.2]))
    b0, t = np.cross(axis, a0), np.linspace(0, 1, 13)
    a, r = 6.28 * turns * t, size * np.interp(t, [0, 1], [1.0, 0.15])
    line = centre + a0 * (r * np.cos(a))[:, None] + b0 * (r * np.sin(a))[:, None] + axis * (size * tall * t)[:, None]
    mesh.tube(line, size * 0.52 * np.interp(t, [0, 0.1, 0.9, 1], [0.6, 1, 0.8, 0.5]), rng.uniform(0.3, 0.7), sides=4)


def loop(mesh, foot, top, width, thick, rng, turn=0.0, rows=18):
    """Стоячая петля из гладкой пряди: облачные причёски Китая."""
    foot, top = np.asarray(foot, float), np.asarray(top, float)
    a, up = np.linspace(-0.25, 2 * np.pi - 2.9, rows) + 0.0, top - foot
    side = np.array([np.cos(turn), 0.0, np.sin(turn)])
    a = np.linspace(0, 2 * np.pi, rows)
    line = foot + up * (0.5 - 0.5 * np.cos(a))[:, None] + side * (width * np.sin(a))[:, None]
    mesh.tube(line, thick * np.interp(np.linspace(0, 1, rows), [0, 0.15, 0.85, 1], [0.7, 1, 1, 0.7]), rng.uniform(0.3, 0.7), sides=6)


def styles():
    # Точки, куда собирают волосы: макушка, затылок высоко и низко.
    crown, high, middle, low = np.array([0.0, 8.50, 0.02]), np.array([0.0, 8.02, -0.60]), np.array([0.0, 7.55, -0.66]), np.array([0.0, 6.88, -0.52])
    short_top = lambda length, lift, flow, count=130, width=0.17, **more: Layer(count=count, width=width, length=length, flow=flow, lift=lift, region=trimmed, where=is_top, rows=6, shy=False, tuck=False, **more)
    flat = lambda r: np.where(r[:, 2] > 0.6, 4.75, 4.25)
    line_between = lambda y0, z0, y1, z1: (lambda p: (p[..., 1] - y0) - (p[..., 2] - z0) * (y1 - y0) / (z1 - z0))
    bun_on = lambda at_, size, axis, turns=2.6: (lambda mesh, rng: coil(mesh, np.asarray(at_), size, axis, rng, turns))
    # Верх головы, который брили азиаты: ото лба до макушки.
    bald_top = lambda p: np.minimum(np.minimum(0.46 - np.abs(p[..., 0]), p[..., 1] - 7.86), p[..., 2] + 0.02)
    front_half = lambda p: np.minimum(p[..., 2] - 0.18, p[..., 1] - 7.45)
    behind = lambda p: np.minimum(hairline(p), 0.24 - p[..., 2])
    above_ears = lambda p: np.minimum(hairline(p), line_between(7.52, 0.75, 7.62, -0.55)(p))
    temples = lambda p: np.minimum(hairline(p) + 0.02, 0.20 - np.linalg.norm((p - np.stack([np.sign(p[..., 0]) * 0.60, np.full(p.shape[:-1], 7.72), np.full(p.shape[:-1], 0.80)], -1)) * [1, 0.8, 1], axis=-1))
    rows_of_braids = lambda end, count, thick, lift, flow=parted(0.0, 1.0, 0.5), **more: Layer(**(dict(count=count, width=thick, end=end, lift=lift, flow=flow, gravity=0.96, rows=14, vary=0.10, taper=(0.9, 1.0, 0.95, 0.30), front=FACE) | more))
    down_back = lambda tip, away=0.0: [[0, 0, 0]] + [[0, y - tip[1], z - tip[2]] for y, z in ((7.2, -0.62 - away), (6.4, -0.58 - away), (5.6, -0.62 - away))]
    return {
        "bald": Style(shaved=0.62),                     # волос нет, но кожа не голая: щетина, у малышей пушок
        # --- Европа ---
        "buzz": Style(cloud=dict(cap=0.042, triangles=1000)),
        "crop": Style(seed=2, layers=[clipped(0.25), short_top(0.36, 0.045, swept(-0.32, 0.0, 0.75), 110, 0.15, stray=0.16, dark=0.62, end=7.66), short_top(0.44, 0.080, swept(-0.32, 0.0, 0.75), 200, 0.095, stray=0.20, end=7.66)]),
        "caesar": Style(seed=3, layers=[clipped(0.22), short_top(0.34, 0.035, forward, 110, 0.14, fringe=7.80, stray=0.10, dark=0.65), short_top(0.42, 0.065, forward, 200, 0.090, fringe=7.80, stray=0.12)]),
        "bowl": Style(seed=11, layers=[clipped(0.24), Layer(count=26, width=0.25, length=0.6, flow=away, lift=0.03, rows=6, dark=0.62, shy=False, where=is_crown, taper=(0.95, 1.0, 0.8, 0.0), root=0.9),
                                       Layer(count=110, width=0.22, length=1.5, flow=away, lift=0.045, rows=9, dark=0.62, fringe=7.68, shy=False, tuck=False, end=by_place(7.6, 7.50, 7.16), gravity=0.98, arch=0.2, region=above(7.50)),
                                       Layer(count=230, width=0.135, length=1.5, flow=away, lift=0.075, rows=9, fringe=7.66, shy=False, tuck=False, end=by_place(7.6, 7.48, 7.12), gravity=0.98, vary=0.03, stray=0.035, arch=0.2, ragged=0.02, region=above(7.50))]),
        "norman": Style(seed=101, zone=above_ears, shaved=0.42, layers=[Layer(count=26, width=0.25, length=0.6, flow=away, lift=0.03, rows=6, dark=0.62, shy=False, where=is_crown, taper=(0.95, 1.0, 0.8, 0.0), root=0.9),
                                       Layer(count=100, width=0.20, length=1.2, flow=forward, lift=0.045, rows=8, dark=0.62, fringe=7.70, shy=False, tuck=False, end=by_place(7.6, 7.56, 7.52), gravity=0.98, region=above_ears),
                                       Layer(count=200, width=0.125, length=1.2, flow=lambda p, r: 0.6 * unit(p - CROWN) + 0.4 * forward(p, r), lift=0.08, rows=8, fringe=7.68, shy=False, tuck=False, end=by_place(7.6, 7.53, 7.50), gravity=0.98, vary=0.05, ragged=0.03, region=above_ears)]),
        "page": Style(seed=102, layers=[replace(l, fringe=7.66, shy=False, vary=0.04, ragged=0.02, roll=-0.11, front=FACE, hug=0.40) for l in flowing(away, by_place(6.62, 6.60, 6.62), 1.15, 0.155, 0.085, arch=0.22, stray=0.05, lock=(5, 0.3))]),
        "rolled": Style(seed=103, layers=[replace(l, roll=0.085, vary=0.05, ragged=0.03) for l in flowing(parted(0.0, 1.0, 0.45), 6.42, 1.0, 0.155, 0.085, part=0.0, lock=(6, 0.7))]),
        "shoulder": Style(seed=19, layers=flowing(parted(0.05, 1.0, 0.55), 5.90, 1.0, wave=(0.025, 0.8), part=0.05)),
        "wavy": Style(seed=20, layers=flowing(parted(-0.18, 1.0, 0.35), 5.66, 1.0, lift=0.11, wave=(0.060, 0.62), rows=13, part=-0.18)),
        "backlong": Style(seed=21, layers=flowing(slick, 5.80, 1.0, lift=0.085, wave=(0.02, 0.9), shy=False, front=-1)),
        "scruffy": Style(seed=104, ears=True, layers=[Layer(count=190, width=0.15, length=0.75, flow=away, lift=0.05, rows=7, stray=0.30, dark=0.62, shy=False, ragged=0.12, end=by_place(7.66, 6.95, 6.62), gravity=0.9),
                                                      Layer(count=260, width=0.095, length=0.95, flow=away, lift=0.11, rows=9, stray=0.50, wave=(0.05, 0.42), shy=False, ragged=0.10, vary=0.30, end=by_place(7.66, 6.86, 6.52), gravity=0.85, lock=(4, 0.6))]),
        "monk": Style(seed=15, zone=lambda p: np.minimum(hairline(p), 8.10 - p[..., 1]), layers=[clipped(0.22), Layer(count=100, width=0.22, length=0.60, end=by_place(7.62, 7.46, 7.0), flow=away, lift=0.04, region=lambda p: np.minimum(hairline(p), 8.10 - p[..., 1]), rows=6, fringe=7.70, shy=False, dark=0.62, tuck=False),
                                                   Layer(count=210, width=0.115, length=0.64, end=by_place(7.62, 7.46, 7.0), flow=away, lift=0.08, region=lambda p: np.minimum(hairline(p), 8.10 - p[..., 1]), rows=6, fringe=7.70, shy=False, vary=0.06, tuck=False)]),
        "viking": Style(seed=105, layers=flowing(slick, 5.45, 0.95, lift=0.085, wave=(0.03, 0.8), shy=False, front=-1),
                        extra=two(lambda mesh, rng, sign, m: braid(mesh, m([[0.50, 7.88, 0.96], [0.64, 7.62, 0.84], [0.68, 7.05, 0.80], [0.70, 6.35, 0.72], [0.72, 5.55, 0.98], [0.70, 4.95, 1.18]]), 0.045, rng, rows=44, tip=0.22))),
        "northbraid": Style(seed=106, zone=strip(0.30), shaved=0.40, layers=pulled(np.array([0.0, 8.30, -0.36]), 110, 0.07, region=strip(0.30)),
                            extra=lambda mesh, rng: braid(mesh, [[0, 8.36, -0.30], [0, 8.00, -0.66], [0, 7.30, -0.72], [0, 6.40, -0.62], [0, 5.30, -0.66]], 0.125, rng, rows=40)),
        "oseledets": Style(seed=107, zone=spot([0.0, 8.36, 0.55], 0.20), extra=forelock([0, 8.36, 0.55], 0.15, [[0.0, 8.36, 0.55], [0.20, 8.58, 0.60], [0.55, 8.40, 0.62], [0.80, 7.80, 0.62], [0.88, 7.10, 0.72], [0.84, 6.55, 0.78]], 13, 0.11)),
        "curly": Style(seed=38, cloud=dict(cap=0.08, noise=0.03, clumps=(240, 0.10, 0.10), blend=0.045, triangles=1800),
                       layers=[Layer(count=130, width=0.12, length=0.95, end=by_place(7.66, 6.75, 6.45), flow=away, lift=0.15, rows=13, curl=(0.070, 0.30), taper=(0.8, 1.0, 1.0, 0.35), gravity=0.9, stray=0.25)]),
        "longcurls": Style(seed=39, layers=[Layer(count=90, width=0.27, end=5.35, flow=parted(0.10), lift=0.07, rows=10, dark=0.55, gravity=0.94, wave=(0.05, 0.6), taper=(0.8, 1.0, 0.85, 0.0), front=FACE),
                                            Layer(count=50, width=0.17, end=6.6, flow=parted(0.10), lift=0.09, where=beside(lambda r: (np.abs(r[:, 0] - 0.10) < 0.08) & (r[:, 1] > 7.85), 0.10), rows=9, gravity=0.94, wave=(0.05, 0.6), taper=(0.8, 1.0, 0.85, 0.0), root=0.8, stray=0.06, front=FACE),
                                            Layer(count=95, width=0.14, end=5.10, flow=parted(0.10), lift=0.15, rows=19, curl=(0.095, 0.52), taper=(0.8, 1.0, 1.0, 0.30), gravity=0.92, stray=0.2, front=FACE)]),
        # Женские
        "long": Style(seed=22, layers=flowing(parted(0.0), flat, 1.0, rows=13, part=0.0)),
        "longwavy": Style(seed=24, layers=flowing(parted(0.22), flat, 1.0, lift=0.12, wave=(0.075, 0.75), rows=16, part=0.22)),
        # Полухвост: всё, что выше середины затылка, собрано, остальное падает свободно.
        "halfup": Style(seed=26, layers=[replace(l, where=lambda r: (r[:, 2] < 0.45) & (r[:, 1] < 7.42)) for l in flowing(away, flat, 0.9, lift=0.08, rows=12, front=-1)[:3]]
                        + [replace(l, where=lambda r: (r[:, 2] >= 0.40) | (r[:, 1] >= 7.36)) for l in pulled(np.array([0.0, 7.62, -0.62]), 150)],
                        extra=lambda mesh, rng: (band(mesh, np.array([0, 7.60, -0.64]), [0, -0.3, -1], 0.075, rng), tail(mesh, [[0, 7.62, -0.64], [0, 7.34, -0.68], [0, 6.98, -0.56], [0, 6.52, -0.44], [0, 5.90, -0.48], [0, 5.20, -0.62], [0, 4.60, -0.74]], 0.17, 15, rng, rows=12, spread_=0.14))),
        "halfbraid": Style(seed=108, layers=flowing(parted(0.0, 1.0, 0.45), flat, 1.0, wave=(0.03, 0.9), rows=13, part=0.0, region=without(hairline, temples)),
                           extra=many(two(lambda mesh, rng, sign, m: braid(mesh, m([[0.42, 8.00, 0.98], [0.70, 7.80, 0.62], [0.80, 7.66, 0.10], [0.60, 7.56, -0.46], [0.16, 7.46, -0.74], [0.02, 7.34, -0.76]]), 0.058, rng, rows=40, tip=0)),
                                      lambda mesh, rng: braid(mesh, [[0, 7.40, -0.76], [0, 6.90, -0.68], [0, 6.30, -0.56], [0, 5.70, -0.60]], 0.075, rng, rows=24, tip=0.25))),
        "braid": Style(seed=33, layers=pulled(low) + [wisps(8)], extra=lambda mesh, rng: braid(mesh, [low + [0, 0.04, -0.02], low + [0, -0.35, -0.22], low + [0, -1.25, -0.22], low + [0, -2.65, -0.26]], 0.115, rng, rows=38)),
        "twobraids": Style(seed=35, layers=halves([0.58, 6.86, -0.12]), extra=two(lambda mesh, rng, sign, m: braid(mesh, m([[0.58, 6.88, -0.12], [0.76, 6.42, 0.10], [0.80, 5.55, 0.98], [0.72, 4.05, 1.36]]), 0.090, rng, rows=36))),
        "sidebraid": Style(seed=34, layers=[replace(l, over=(0.75, 0.25, -0.65)) for l in pulled(lambda p: np.where((p[:, 0] < 0.02)[:, None], [[0.16, 7.10, -0.62]], [[0.55, 6.62, -0.10]]))] + [wisps(8)],
                           extra=lambda mesh, rng: braid(mesh, [[0.55, 6.64, -0.10], [0.70, 6.22, 0.22], [0.74, 5.45, 1.02], [0.66, 4.15, 1.38]], 0.105, rng)),
        "crownbraid": Style(seed=36, layers=halves([0.50, 7.10, -0.50]) + [wisps(6)],
                            extra=lambda mesh, rng: braid(mesh, [[0.0, 7.44, -0.74], [0.55, 7.70, -0.44], [0.80, 8.00, 0.20], [0.56, 8.30, 0.74], [0.0, 8.42, 0.96], [-0.56, 8.30, 0.74], [-0.80, 8.00, 0.20], [-0.55, 7.70, -0.44], [0.0, 7.44, -0.74]], 0.095, rng, rows=58, tip=0)),
        # Косы, свёрнутые улиткой над ушами.
        "ramshorns": Style(seed=109, layers=halves([0.70, 7.34, 0.36], over=(1.0, 0.0, -0.2)), extra=two(lambda mesh, rng, sign, m: coil(mesh, m([[0.70, 7.32, 0.40]])[0], 0.27, [sign, 0.0, 0.05], rng, 2.4))),
        # Косы вдоль щёк, подвёрнутые за уши.
        "templebraids": Style(seed=110, layers=halves([0.60, 7.00, -0.36]), extra=two(lambda mesh, rng, sign, m: braid(mesh, m([[0.40, 8.02, 0.98], [0.66, 7.66, 0.90], [0.74, 7.10, 0.88], [0.76, 6.62, 0.74], [0.78, 6.60, 0.40], [0.72, 6.92, 0.06], [0.58, 7.20, -0.34]]), 0.075, rng, rows=48, tip=0))),
        "looped": Style(seed=111, layers=halves([0.50, 6.90, -0.34]), extra=two(lambda mesh, rng, sign, m: braid(mesh, m([[0.50, 6.90, -0.34], [0.66, 6.45, -0.20], [0.74, 5.95, 0.06], [0.72, 6.10, 0.42], [0.66, 6.70, 0.30], [0.56, 7.05, -0.30]]), 0.080, rng, rows=44, tip=0))),
        "bun": Style(seed=31, layers=halves([0.05, 7.42, -0.70]) + [wisps(6)], extra=bun_on([0, 7.44, -0.72], 0.28, [0, 0.10, -1])),
        "lowbun": Style(seed=32, layers=pulled(low + [0, 0.12, 0]) + [wisps(10, 6.6)], extra=bun_on(low + [0, 0.10, -0.06], 0.27, [0, -0.1, -1], 2.4)),
        "lowpony": Style(seed=28, layers=pulled(low) + [wisps(8)], extra=lambda mesh, rng: (band(mesh, low + [0, 0, -0.03], [0, -0.6, -1], 0.10, rng), tail(mesh, [low, low + [0, -0.30, -0.16], low + [0, -1.10, -0.14], low + [0, -2.20, -0.18]], 0.17, 16, rng, rows=11, spread_=0.13, wave=(0.03, 0.8)))),
        # --- Азия ---
        "topknot": Style(seed=29, layers=pulled(crown, 180), extra=lambda mesh, rng: (band(mesh, crown + [0, 0.02, 0], [0, 1, -0.10], 0.095, rng), coil(mesh, crown + [0, 0.07, 0.0], 0.17, [0, 1, -0.08], rng, 2.2))),
        "topknotloose": Style(seed=112, layers=[replace(l, count=int(l.count * 0.8), where=lambda r: (r[:, 2] < 0.40) & (r[:, 1] < 7.66)) for l in flowing(away, flat, 1.0, lift=0.07, rows=13, front=-1)[:3]] + [replace(l, where=lambda r: (r[:, 2] >= 0.36) | (r[:, 1] >= 7.58)) for l in pulled(crown, 130)],
                              extra=lambda mesh, rng: (band(mesh, crown + [0, 0.02, 0], [0, 1, -0.10], 0.090, rng), coil(mesh, crown + [0, 0.07, 0.0], 0.16, [0, 1, -0.08], rng, 2.2))),
        "highpony": Style(seed=113, layers=pulled(np.array([0.0, 8.36, -0.30]), 150), extra=lambda mesh, rng: (band(mesh, np.array([0, 8.40, -0.34]), [0, 1, -0.9], 0.10, rng),
                          tail(mesh, [[0, 8.40, -0.34], [0, 8.62, -0.62], [0, 8.10, -0.96], [0, 7.00, -0.92], [0, 5.90, -0.78], [0, 4.60, -0.82]], 0.17, 20, rng, rows=15, spread_=0.17))),
        "chonmage": Style(seed=114, zone=without(hairline, bald_top), layers=pulled(np.array([0.0, 8.16, -0.46]), 120, region=without(hairline, bald_top)),
                          extra=lambda mesh, rng: (band(mesh, np.array([0, 8.20, -0.50]), [0, 1, -0.6], 0.075, rng), [mesh.tube(smooth_line([[x, 8.16, -0.48], [x, 8.42, -0.60], [x, 8.60, -0.34], [x * 1.2, 8.60, 0.02], [x * 1.3, 8.56, 0.26]], 12), 0.050 * np.interp(np.linspace(0, 1, 12), [0, 0.2, 0.9, 1], [0.8, 1, 1.1, 0.9]), rng.uniform(0.3, 0.7), sides=5) for x in (-0.055, 0.0, 0.055)])),
        "kidan": Style(seed=115, zone=spot_pair([0.60, 7.77, 0.80], 0.13), extra=two(lambda mesh, rng, sign, m: forelock([0, 0, 0], 0.13, m([[0.58, 7.74, 0.82], [0.72, 7.58, 0.86], [0.76, 7.05, 0.84], [0.74, 6.45, 0.76], [0.74, 5.95, 0.80]]), 11, 0.095)(mesh, rng))),
        "mongol": Style(seed=116, zone=both(spot([0.0, 7.98, 1.18], 0.24), lambda p: np.minimum(hairline(p), np.minimum(0.30 - p[..., 2], 7.72 - p[..., 1]))), 
                        layers=[Layer(count=40, width=0.13, length=0.42, flow=forward, lift=0.05, rows=5, fringe=7.72, shy=False, region=spot([0.0, 7.98, 1.18], 0.24), tuck=False)] + [replace(l, region=lambda p: np.minimum(hairline(p), np.minimum(0.30 - p[..., 2], 7.72 - p[..., 1]))) for l in halves([0.62, 6.96, -0.10], 60)],
                        extra=two(lambda mesh, rng, sign, m: braid(mesh, m([[0.62, 6.98, -0.10], [0.80, 6.60, 0.10], [0.86, 6.20, 0.34], [0.84, 6.55, 0.46], [0.78, 6.98, 0.20], [0.66, 7.10, 0.00]]), 0.070, rng, rows=34, tip=0))),
        "queue": Style(seed=117, zone=behind, layers=pulled(np.array([0.0, 7.20, -0.62]), 110, region=behind),
                       extra=lambda mesh, rng: braid(mesh, [[0, 7.22, -0.64], [0, 6.80, -0.72], [0, 5.80, -0.68], [0, 4.40, -0.78]], 0.105, rng, rows=40)),
        "doublebun": Style(seed=118, layers=halves([0.40, 8.32, 0.10], 80), extra=two(lambda mesh, rng, sign, m: coil(mesh, m([[0.42, 8.36, 0.08]])[0], 0.20, [0.55 * sign, 1, -0.05], rng, 2.2))),
        "hime": Style(seed=119, layers=[replace(l, vary=0.03, stray=0.04, ragged=0.02) for l in flowing(parted(0.0, 1.0, 0.3), lambda r: np.where(r[:, 2] > 0.55, 6.72, 3.60), 1.1, 0.155, 0.080, rows=15, front=FACE, lock=(5, 0.25))]
                      + [Layer(count=76, width=0.125, flow=lambda p, r: np.stack([0.20 * p[:, 0], np.full(len(p), -0.4), np.full(len(p), 1.0)], 1), where=lambda r: (r[:, 2] > 0.74) & (np.abs(r[:, 0]) < 0.46), length=0.95, fringe=7.66, lift=0.09, rows=7, shy=False, vary=0.0, stray=0.03, ragged=0.012)]),
        "tangbun": Style(seed=120, layers=pulled(np.array([0.0, 8.66, 0.06]), 160, 0.13, rise=0.35), extra=lambda mesh, rng: (coil(mesh, np.array([0, 8.62, 0.04]), 0.42, [0, 1, 0.10], rng, 2.6), coil(mesh, np.array([0, 8.92, 0.07]), 0.28, [0, 1, 0.10], rng, 2.0))),
        "cloudloops": Style(seed=121, layers=halves([0.16, 8.46, 0.02], 90, lift=0.06), extra=many(two(lambda mesh, rng, sign, m: loop(mesh, m([[0.12, 8.44, 0.0]])[0], m([[0.36, 9.10, -0.04]])[0], 0.19 * sign, 0.088, rng)), lambda mesh, rng: band(mesh, np.array([0, 8.48, 0.0]), [0, 1, 0], 0.13, rng))),
        "sidefall": Style(seed=122, layers=pulled(np.array([-0.50, 7.56, -0.42]), 150, 0.085, rise=0.30), extra=many(bun_on([-0.60, 7.44, -0.46], 0.26, [-0.75, -0.35, -0.6]), forelock([0, 0, 0], 0.06, [[-0.62, 7.30, -0.44], [-0.78, 7.00, -0.36], [-0.78, 6.50, -0.18]], 5, 0.10))),
        "conch": Style(seed=123, layers=pulled(crown, 150, 0.06), extra=lambda mesh, rng: [coil(mesh, crown + [0, dy, 0], size, [0, 1, -0.05], rng, 1.6, strands=2) for dy, size in ((0.02, 0.33), (0.20, 0.25), (0.37, 0.17))]),
        "wreath": Style(seed=124, layers=halves([0.40, 7.40, -0.56], 100), extra=lambda mesh, rng: braid(mesh, [[r * np.sin(a), 8.26 + 0.30 * k - 0.16 * r * np.cos(a + 3.14), 0.12 - r * np.cos(a)] for k in np.linspace(0, 1, 19) for a, r in [(k * 13.2, 0.66 - 0.40 * k)]], 0.125, rng, rows=96, tip=0)),
        "maidenbraid": Style(seed=125, layers=halves([0.04, 7.00, -0.56], 110), extra=lambda mesh, rng: braid(mesh, [[0, 7.02, -0.58], [0, 6.50, -0.70], [0, 5.40, -0.70], [0, 3.20, -0.84]], 0.110, rng, rows=54)),
        # --- Африка ---
        "shortcurls": Style(seed=37, cloud=dict(cap=0.07, noise=0.02, size=0.13, clumps=(200, 0.075, 0.07), region=trimmed, triangles=1700),
                            layers=[Layer(count=230, width=0.075, length=0.42, flow=away, lift=0.12, region=trimmed, rows=9, curl=(0.045, 0.17), taper=(0.7, 1.0, 1.0, 0.35), stray=0.45, shy=False, end=by_place(7.72, 7.25, 6.90), tuck=False)]),
        "shortafro": Style(seed=40, cloud=dict(cap=0.17, fade=0.35, noise=0.022, size=0.12, region=hairline, triangles=1700, fuzz=(420, 0.055))),
        "afro": Style(seed=41, ears=True, cloud=dict(cap=0.46, fade=0.75, noise=0.035, size=0.16, blend=0.05, triangles=2200, fuzz=(620, 0.075))),
        "crest": Style(seed=126, zone=strip(0.20), shaved=0.40, cloud=dict(cap=lambda q: np.interp(q[:, 2], [-0.6, 0.2, 1.2], [0.26, 0.36, 0.22]), fade=0.10, noise=0.02, size=0.12, region=strip(0.20), triangles=1100, fuzz=(300, 0.06))),
        "tufts": Style(seed=127, zone=both(*[spot(c, 0.21) for c in TUFTS]), shaved=0.32, cloud=dict(cap=0.13, fade=0.10, noise=0.015, size=0.12, region=both(*[spot(c, 0.21) for c in TUFTS]), triangles=1300, fuzz=(260, 0.05))),
        "amasunzu": Style(seed=128, zone=crescents, shaved=0.36, cloud=dict(cap=0.20, fade=0.07, noise=0.012, size=0.12, region=crescents, triangles=1700, fuzz=(360, 0.045))),
        "puffs": Style(seed=42, layers=halves([0.52, 8.10, -0.18], 85), extra=two(lambda mesh, rng, sign, m: puff(mesh, m([[0.66, 8.32, -0.24]])[0], 0.36, rng))),
        "cornrows": Style(seed=43, shaved=0.42, zone=lambda p: np.full(p.shape[:-1], -1.0)),
        "suku": Style(seed=129, shaved=0.42, zone=lambda p: np.full(p.shape[:-1], -1.0), extra=bun_on([0, 8.50, -0.02], 0.17, [0, 1, -0.1], 2.2)),
        "fulani": Style(seed=130, shaved=0.42, zone=lambda p: np.full(p.shape[:-1], -1.0), extra=two(lambda mesh, rng, sign, m: braid(mesh, m([[0.56, 7.80, 0.90], [0.70, 7.55, 0.84], [0.74, 6.95, 0.82], [0.72, 6.20, 0.78], [0.70, 5.70, 0.92]]), 0.050, rng, rows=34, tip=0.12))),
        "knots": Style(seed=131, shaved=0.30),
        "boxbraids": Style(seed=44, layers=[rows_of_braids(lambda r: np.where(r[:, 2] > 0.6, 5.2, 4.9), 185, 0.078, 0.070)]),
        "locs": Style(seed=45, layers=[rows_of_braids(6.05, 135, 0.108, 0.080, ragged=0.09)]),
        "longlocs": Style(seed=132, layers=[rows_of_braids(lambda r: np.where(r[:, 2] > 0.6, 5.0, 4.4), 120, 0.110, 0.085, slick, shy=False, front=-1, ragged=0.16)]),
        "warrior": Style(seed=133, layers=[replace(rows_of_braids(-9, 120, 0.070, 0.05), gather=low + [0, 0.05, 0], shy=False)],
                         extra=lambda mesh, rng: [mesh.tube(smooth_line([low + [x, 0.03, -0.02], low + [x * 1.8, -0.30, -0.18], low + [x * 2.6, -1.20, -0.16], low + [x * 3.0, -2.30, -0.20]], 14), 0.038 * np.interp(np.linspace(0, 1, 14), [0, 0.9, 1], [1, 0.95, 0.4]) * (1 + 0.15 * np.sin(np.arange(14) * 2.3)), rng.uniform(0.2, 0.8), sides=4) for x in np.linspace(-0.10, 0.10, 13)]),
        # --- Современные: случайным людям не выпадают ---
        "undercut": Style(seed=4, zone=above(7.86), shaved=0.45, layers=[Layer(count=80, width=0.22, length=lambda r: np.interp(r[:, 2], [-0.4, 0.5], [0.40, 0.85]), flow=swept(-1.0, 0.45, -0.35), lift=0.08, region=above(7.86), rows=8, shy=False, dark=0.6, tuck=False),
                                                                       Layer(count=130, width=0.15, length=lambda r: np.interp(r[:, 2], [-0.4, 0.5], [0.42, 0.95]), flow=swept(-1.0, 0.55, -0.40), lift=0.15, region=above(7.86), rows=8, shy=False, tuck=False, lock=(4, 0.4))]),
        "side": Style(seed=5, layers=[clipped(0.27), Layer(count=70, width=0.22, length=0.80, flow=parted(0.30, 1.0, 0.05), lift=0.06, region=trimmed, where=is_top, rows=8, dark=0.6, shy=False, end=7.50, tuck=False),
                                      Layer(count=130, width=0.15, length=0.85, flow=parted(0.30, 1.0, 0.10), lift=0.12, region=trimmed, where=is_top, rows=8, shy=False, end=7.50, tuck=False, lock=(4, 0.4)),
                                      Layer(count=44, width=0.13, length=0.70, flow=parted(0.30, 1.0, 0.05), lift=0.07, region=trimmed, where=beside(lambda r: (np.abs(r[:, 0] - 0.30) < 0.06) & (r[:, 1] > 7.85), 0.30), rows=7, shy=False, stray=0.06, taper=(0.8, 1.0, 0.85, 0.0), root=0.75, tuck=False)]),
        "quiff": Style(seed=6, layers=[clipped(0.24), Layer(count=70, width=0.20, length=0.45, flow=slick, lift=0.08, region=trimmed, where=is_top, rows=6, dark=0.6, shy=False, tuck=False),
                                       Layer(count=140, width=0.15, length=lambda r: np.interp(r[:, 2], [-0.2, 0.9, 1.2], [0.30, 0.66, 0.80]), flow=lambda p, r: np.stack([0.1 * p[:, 0], np.interp(p[:, 2], [0.0, 0.8], [-0.5, 0.75]), np.full(len(p), -0.8)], 1),
                                             lift=lambda r: np.interp(r[:, 2], [0.0, 0.8, 1.2], [0.08, 0.17, 0.24]), rise=0.30, region=trimmed, where=is_top, rows=8, shy=False, tuck=False, lock=(4, 0.45))]),
        "spiky": Style(seed=7, layers=[clipped(0.24), Layer(count=150, width=0.15, length=0.36, flow=raised, lift=0.28, rise=0.40, region=trimmed, where=is_top, rows=5, taper=(1.0, 0.9, 0.55, 0.0), shy=False, stray=0.22, tuck=False, lock=(3, 0.8)),
                                       replace(clipped(0.30), where=is_top, count=120, width=0.15, dark=0.6)]),
        "messy": Style(seed=8, layers=[clipped(0.30), Layer(count=150, width=0.15, length=0.42, flow=away, lift=0.05, region=trimmed, where=is_top, rows=6, stray=0.28, dark=0.62, shy=False, tuck=False, end=7.50),
                                       Layer(count=210, width=0.105, length=0.55, flow=swept(0.6, 0.3, 0.3), lift=0.12, region=trimmed, where=is_top, rows=7, stray=0.50, wave=(0.03, 0.4), shy=False, tuck=False, end=by_place(7.66, 7.48, 7.3), lock=(3, 0.5))]),
        "back": Style(seed=9, layers=[clipped(0.27), Layer(count=80, width=0.22, length=1.25, end=7.10, flow=slick, lift=0.045, region=trimmed, where=is_top, rows=9, dark=0.6, shy=False, tuck=False), Layer(count=150, width=0.145, length=1.35, end=7.05, flow=slick, lift=0.085, rise=0.25, region=trimmed, where=is_top, rows=9, shy=False, tuck=False, lock=(5, 0.5))]),
        "pixie": Style(seed=10, layers=[clipped(0.30), Layer(count=170, width=0.15, length=0.46, flow=away, lift=0.045, rows=6, dark=0.62, shy=False, end=by_place(7.70, 7.48, 6.9), tuck=False),
                                        Layer(count=210, width=0.100, length=0.62, flow=parted(0.34, 1.0, -0.15), lift=0.09, rows=7, shy=False, fringe=7.66, end=by_place(7.60, 7.46, 6.86), tuck=False, lock=(3, 0.4))]),
        "mohawk": Style(seed=12, zone=lambda p: np.minimum(strip(0.17)(p), p[..., 1] - 7.08), shaved=0.40, layers=[Layer(count=70, width=0.19, length=0.62, flow=raised, lift=0.60, rise=0.62, region=lambda p: np.minimum(strip(0.17)(p), p[..., 1] - 7.12), rows=6, taper=(1.0, 1.0, 0.7, 0.0), shy=False, stray=0.10, dark=0.7, tuck=False),
                                                      Layer(count=90, width=0.14, length=0.75, flow=raised, lift=0.72, rise=0.72, region=lambda p: np.minimum(strip(0.14)(p), p[..., 1] - 7.12), rows=6, taper=(1.0, 1.0, 0.7, 0.0), shy=False, stray=0.05, tuck=False, lock=(3, 0.6))]),
        "fringe": Style(seed=16, layers=[replace(l, fringe=7.62, shy=False) for l in flowing(away, by_place(7.0, 6.95, 6.66), 1.2, 0.145, 0.075, rows=9, length=1.7, arch=0.22, stray=0.06, front=FACE)]),
        "bob": Style(seed=17, layers=flowing(parted(0.16), 6.36, 1.0, lift=0.09, part=0.16)),
        "bobfringe": Style(seed=18, layers=[replace(l, fringe=7.62, shy=False, vary=0.05) for l in flowing(away, by_place(6.40, 6.38, 6.44), 1.2, 0.155, 0.080, rows=10, arch=0.22, stray=0.06, front=FACE)]),
        "longfringe": Style(seed=23, layers=flowing(parted(0.0), flat, 1.0, rows=13) + [Layer(count=44, width=0.14, flow=lambda p, r: np.stack([0.25 * p[:, 0], np.full(len(p), -0.4), np.full(len(p), 1.0)], 1), where=lambda r: (r[:, 2] > 0.78) & (np.abs(r[:, 0]) < 0.42),
                                                                                                                       length=0.75, fringe=7.60, lift=0.11, rows=6, shy=False, vary=0.05)]),
        "longside": Style(seed=25, layers=flowing(parted(0.34, 1.0, 0.15), flat, 1.0, lift=0.12, wave=(0.03, 1.1), rows=13, part=0.34)),
        "ponytail": Style(seed=27, layers=pulled(high) + [wisps(6)], extra=lambda mesh, rng: (band(mesh, high + [0, 0.02, -0.05], [0, 0.35, -1], 0.10, rng),
                          tail(mesh, [high + [0, 0.02, -0.04], high + [0, 0.08, -0.26], high + [0, -0.55, -0.40], high + [0, -1.45, -0.32], high + [0, -2.35, -0.24]], 0.17, 20, rng, rows=12, spread_=0.18))),
        "highbun": Style(seed=30, layers=pulled(crown + [0, -0.06, -0.18]) + [wisps(8)], extra=bun_on(crown + [0, -0.02, -0.20], 0.28, [0, 1, -0.45])),
    }


# Островки волос на бритой голове и полумесяцы, какие носили в Руанде.
TUFTS = [(0.0, 8.10, 1.02), (0.0, 8.40, 0.30), (0.46, 8.12, 0.52), (-0.46, 8.12, 0.52), (0.0, 7.98, -0.46), (0.56, 7.72, -0.02), (-0.56, 7.72, -0.02)]


def crescents(p):
    """Два полумесяца от висков к затылку и гребень по середине лба."""
    r = np.linalg.norm((p - np.array([0.0, 8.10, 0.30])) * [1.0, 0.75, 0.85], axis=-1)
    arc = 0.075 - np.abs(r - 0.60)
    front = np.minimum(0.10 - np.abs(p[..., 0]), p[..., 2] - 0.55)
    return np.minimum(hairline(p), np.maximum(arc, front))


def puff(mesh, centre, size, rng):
    """Шарик афро: бугристая сфера."""
    a, b = np.meshgrid(np.linspace(0, 2 * np.pi, 15), np.linspace(0, np.pi, 9))
    way = np.stack([np.sin(b) * np.cos(a), np.cos(b), np.sin(b) * np.sin(a)], -1).reshape(-1, 3)
    r = size * (1 + 0.06 * np.sin(way[:, 0] * 9 + 1) * np.sin(way[:, 1] * 8) * np.sin(way[:, 2] * 9 + 2))
    grid = np.arange(9 * 15).reshape(9, 15)
    faces = np.concatenate([np.stack([grid[:-1, :-1], grid[1:, :-1], grid[1:, 1:]], -1).reshape(-1, 3), np.stack([grid[:-1, :-1], grid[1:, 1:], grid[:-1, 1:]], -1).reshape(-1, 3)])
    fuzz(mesh, centre + way * r[:, None], way, np.ones(len(way)), 130, 0.07, rng)
    mesh.cloud(centre + way * r[:, None], faces, 0.5 + 0.5 * np.sin(way[:, 0] * 14) * np.sin(way[:, 1] * 13), np.clip(0.75 + 0.25 * way[:, 1], 0.4, 1))


# --- Бороды и усы -------------------------------------------------------------------------------
# Усы выбирают отдельно от бороды. Если борода уже с усами, это помечено в core/src/barber.rs.

below = lambda q: ~moustache_zone(q)
moustache_zone = lambda q: (q[:, 1] > 6.78) & (np.abs(q[:, 0]) < 0.33)
to_point = lambda y, z: (lambda p, r: unit(np.array([0.0, y, z]) - p) + np.array([0, -0.5, 0]))
tuft_zone = lambda p: np.maximum(np.minimum.reduce([beardline(p), 0.09 - np.abs(p[..., 0]), 6.62 - p[..., 1], p[..., 1] - 6.50]), 0.15 - np.linalg.norm((p - np.array([0.0, 6.37, 1.38])) * [1, 1, 0.6], axis=-1))
chin_spot = lambda radius: (lambda p: np.minimum(beardline(p) + 0.05, radius - np.linalg.norm((p - np.array([0.0, 6.36, 1.36])) * [1, 1, 0.6], axis=-1)))
WHISKER = Layer(shy=False, stray=0.26, vary=0.30, rise=0.10, arch=0.16, rows=5, taper=(0.35, 1.0, 0.70, 0.0), gravity=0.75, root=0.85)


def whiskers(length=0.26, fall=0.30, lift=0.035, width=0.085, count=46, out=0.0, region=lip, **more):
    """Усы: корни только над губой, пряди идут от желобка к углам рта, а там загибаются вниз."""
    side = lambda p, r: np.stack([np.where(r[:, 0] >= 0, 1.0, -1.0), -fall * (0.35 + 1.9 * ramp(0.10, 0.34, np.abs(p[:, 0]))), np.full(len(p), out)], 1)
    return replace(WHISKER, **(dict(count=count, width=width, length=length, flow=side, lift=lift, region=region, where=moustache_zone, stray=0.12, vary=0.18, arch=0.28) | more))


def growth(length, count=170, width=0.10, lift=0.03, region=beardline, **more):
    down = lambda p, r: np.stack([-0.20 * p[:, 0], np.full(len(p), -1.0), np.full(len(p), 0.10)], 1)
    return replace(WHISKER, **(dict(count=count, width=width, length=length, flow=down, lift=lift, region=region, where=below) | more))


def trimmed_under(length, under=0.40):
    """Коротко стриженная борода под челюстью ещё короче, иначе она висит щёткой."""
    return lambda r: at(length, r) * np.interp(r[:, 1], [6.38, 6.52], [under, 1.0])


def longer(cheek, front):
    """Чем ближе к подбородку, тем длиннее борода; на щеках она короткая."""
    def rule(r):
        ahead = ramp(0.62, 0.20, np.abs(r[:, 0])) * ramp(0.55, 1.05, r[:, 2]) * np.interp(r[:, 1], [6.45, 6.62, 6.95], [1.0, 0.75, 0.10])
        # Под углом челюсти борода короче, иначе сбоку она висит до плеч.
        return cheek * np.interp(r[:, 2], [0.50, 0.95], [0.55, 1.0]) + (front - cheek) * ahead
    return rule


def lock(knots, count=18, width=0.030, thick=0.05, patch=(0.09, 0.06), start=0.0, short=0.62, sway=0.03, rows=15):
    """Ухоженная прядь. Волоски растут из пятна на коже (patch), сходятся вместе, ложатся плавной
    волной и к концу редеют. start: на какой части пути сидят корни (усы растут вдоль всей губы)."""
    def make(mesh, rng):
        path = smooth_line(knots, 40)
        way = np.linspace(0, 1, 40)
        ahead = unit(np.gradient(path, axis=0))
        across = unit(np.cross(ahead, [0.0, 0.0, 1.0]))
        out = np.cross(across, ahead)
        path = path + across * (sway * np.sin(way * 5.2 + rng.uniform(0, 6)) * way)[:, None]
        for k in range(count):
            a, r = 2.4 * k, np.sqrt((k + 0.5) / count)                       # корни ровно по пятну, как семечки
            s = np.linspace(start * k / count, rng.uniform(short, 1.0) if k > 2 else 1.0, rows)
            at_ = lambda c: np.stack([np.interp(s, way, c[:, i]) for i in range(3)], 1)
            t, line, side, face = np.linspace(0, 1, rows), at_(path), at_(across), at_(out)
            body = thick * r * np.interp(s, [0, 0.25, 0.65, 1], [1.0, 1.0, 0.62, 0.15])
            line = line + side * (np.cos(a) * body)[:, None] + face * (np.sin(a) * body * 0.7)[:, None]
            root, n, _ = mesh.head.nearest((line[0] + [np.cos(a) * r * patch[0], np.sin(a) * r * patch[1], 0])[None])
            line = line + (root[0] + n[0] * 0.008 - line[0]) * (1 - ramp(0, 0.30, t))[:, None]
            q, n, height = mesh.head.nearest(line)                           # в кожу прядь не уходит
            line = line + n * np.clip(0.006 + 0.026 * ramp(0, 0.35, t) * (0.5 + 0.5 * np.sin(a)) - height, 0, None)[:, None]
            up = unit(side * np.cos(a) * 0.8 + face * (0.55 + 0.6 * np.sin(a)) + [0, 0.05, 0.35])
            mesh.ribbon(line, up, width * rng.uniform(0.7, 1.25) * np.interp(t, [0, 0.16, 0.6, 1], [0.12, 1.0, 0.72, 0.04]), 0.22, rng.uniform(0, 1), (0.55 + 0.45 * r) * np.interp(t, [0, 0.12, 1], [0.8, 1, 1]), tight=False)
    return make


CHIN_LOCK = [[0.0, 6.40, 1.38], [0.0, 6.18, 1.47], [0.0, 5.80, 1.47], [0.0, 5.30, 1.42], [0.0, 4.95, 1.43]]
LIP_LOCK = [[0.05, 6.865, 1.49], [0.17, 6.83, 1.44], [0.27, 6.68, 1.35], [0.31, 6.42, 1.31], [0.31, 6.05, 1.34], [0.28, 5.62, 1.39]]
JAW_LOCK = [[0.64, 6.92, 0.80], [0.63, 6.70, 0.84], [0.60, 6.45, 0.92], [0.55, 6.05, 1.04], [0.51, 5.65, 1.12]]


def beards():
    style = lambda seed, *layers, extra=None, **more: Style(**(dict(seed=seed, layers=list(layers), extra=extra, beard=True, ears=True, shaved=1.0) | more))
    end_chin = np.array([0.0, 6.24, 1.30])
    silk = dict(stray=0.03, vary=0.10, gravity=0.35, lock=(7, 0.75), rows=12, arch=0.12)
    return {
        "stubble": style(60, shaved=0.75, zone=beardline),
        "short": style(61, growth(trimmed_under(longer(0.21, 0.24)), 420, 0.055, 0.022)),
        "boxed": style(80, growth(0.13, 620, 0.046, 0.018, neat, stray=0.12, vary=0.12), zone=neat),
        "medium": style(62, growth(trimmed_under(longer(0.24, 0.40), 0.7), 170, 0.095, 0.028, dark=0.7), growth(trimmed_under(longer(0.26, 0.48), 0.7), 380, 0.062, 0.045)),
        "full": style(63, growth(longer(0.28, 0.85), 180, 0.12, 0.04, dark=0.68, rows=7), growth(longer(0.30, 1.00), 370, 0.072, 0.065, rows=7, lock=(4, 0.4))),
        "spade": style(81, growth(longer(0.34, 0.95), 190, 0.12, 0.05, dark=0.68, rows=7, end=5.72, flow=lambda p, r: np.stack([0.25 * p[:, 0], np.full(len(p), -1.0), np.full(len(p), 0.10)], 1)),
                       growth(longer(0.38, 1.15), 400, 0.075, 0.080, rows=7, end=5.68, ragged=0.03, lock=(4, 0.35), flow=lambda p, r: np.stack([0.25 * p[:, 0], np.full(len(p), -1.0), np.full(len(p), 0.10)], 1))),
        "long": style(64, growth(longer(0.28, 1.80), 180, 0.13, 0.05, dark=0.66, rows=10, flow=to_point(4.6, 1.15), wave=(0.03, 0.6), gravity=0.45), growth(longer(0.30, 2.05), 360, 0.078, 0.075, rows=10, flow=to_point(4.5, 1.2), wave=(0.03, 0.6), gravity=0.45, lock=(5, 0.5))),
        "forked": style(65, *[growth(longer(0.22, 1.20), c, w, l, dark=d, rows=8, lock=k, flow=lambda p, r: np.stack([np.where(r[:, 0] >= 0, 0.24, -0.24) - 0.9 * p[:, 0] + np.where(r[:, 0] >= 0, 0.14, -0.14), np.full(len(p), -1.0), np.full(len(p), 0.08)], 1)) for c, w, l, d, k in ((170, 0.12, 0.04, 0.66, (0, 0)), (360, 0.075, 0.065, 1.0, (6, 0.6)))]),
        "wedge": style(82, growth(longer(0.20, 0.80), 160, 0.11, 0.035, dark=0.68, rows=7, flow=to_point(5.45, 1.40), gravity=0.15), growth(longer(0.22, 0.95), 360, 0.066, 0.052, rows=7, flow=to_point(5.40, 1.42), gravity=0.15, stray=0.12, lock=(5, 0.6))),
        "curled": style(83, growth(longer(0.24, 0.60), 160, 0.11, 0.035, dark=0.62, rows=6), growth(longer(0.34, 0.95), 230, 0.080, 0.060, rows=9, curl=(0.040, 0.24), stray=0.14, taper=(0.6, 1.0, 1.0, 0.35))),
        "braided": style(66, growth(longer(0.26, 0.45), 380, 0.065, 0.040, flow=to_point(5.95, 1.30), gravity=0.15), extra=lambda mesh, rng: braid(mesh, [end_chin + [0, 0.02, -0.02], end_chin + [0, -0.35, 0.02], end_chin + [0, -1.05, 0.0]], 0.075, rng, rows=22, tip=0.22)),
        "twinbraids": style(84, growth(longer(0.26, 0.40), 380, 0.062, 0.038), extra=two(lambda mesh, rng, sign, m: braid(mesh, m([[0.13, 6.30, 1.32], [0.17, 5.95, 1.38], [0.16, 5.35, 1.40]]), 0.050, rng, rows=22, tip=0.16))),
        "goatee": style(67, growth(trimmed_under(0.26, 0.65), 230, 0.058, 0.028, chin, flow=to_point(5.6, 1.35), stray=0.14, vary=0.18), zone=chin),
        "circle": style(68, growth(trimmed_under(0.21), 220, 0.065, 0.024, around_mouth), whiskers(0.24, 0.85, 0.026, 0.065, 60), zone=around_mouth),
        "vandyke": style(69, growth(0.46, 170, 0.060, 0.040, chin, flow=to_point(5.75, 1.42), rows=7, gravity=0.0, stray=0.06, vary=0.22, lock=(6, 0.5)), whiskers(0.22, 0.10, 0.032, 0.060, 60),
                         extra=lambda mesh, rng: [handle(mesh, sign, rng, 0.8) for sign in (1, -1)], zone=both_beard(chin, lip)),
        "chinstrap": style(70, growth(0.13, 420, 0.046, 0.016, jaw, stray=0.12, vary=0.12), zone=jaw),
        "sideburns": style(71, growth(0.15, 320, 0.052, 0.024, sideburns, stray=0.16, vary=0.15), zone=sideburns),
        # Азия: волос мало, зато за ними ухаживают. Пряди гладкие, сходятся и тают к концу.
        "goat": style(85, extra=lock([[0.0, 6.40, 1.38], [0.0, 6.20, 1.46], [0.0, 5.90, 1.47], [0.0, 5.62, 1.45]], 34, 0.028, 0.070, (0.10, 0.07)), zone=chin_spot(0.10), shaved=0.55),
        "tuft": style(86, growth(0.20, 70, 0.030, 0.016, tuft_zone, stray=0.04, vary=0.20, flow=to_point(6.0, 1.47), gravity=0.1, lock=(9, 0.55)), extra=lock([[0.0, 6.39, 1.38], [0.0, 6.24, 1.44], [0.0, 6.02, 1.45]], 30, 0.028, 0.065, (0.10, 0.06)), zone=tuft_zone, shaved=0.6),
        "scholar": style(87, extra=many(lock([[0.0, 6.44, 1.36], [0.0, 6.22, 1.45], [0.0, 5.92, 1.47], [0.0, 5.56, 1.45]], 110, 0.030, 0.140, (0.26, 0.11), short=0.42),
                                        two(lambda mesh, rng, sign, m: lock(m([[0.22, 6.50, 1.28], [0.18, 6.26, 1.38], [0.11, 5.98, 1.43], [0.05, 5.72, 1.44]]), 26, 0.026, 0.070, (0.16, 0.07), short=0.4)(mesh, rng))), zone=both_beard(jaw, chin), shaved=0.55),
        "threelocks": style(88, extra=many(lock(CHIN_LOCK, 46, 0.028, 0.085, (0.13, 0.07), short=0.5), two(lambda mesh, rng, sign, m: lock(m(LIP_LOCK), 30, 0.022, 0.036, (0.02, 0.018), start=0.30)(mesh, rng))), zone=both_beard(chin_spot(0.12), hairlip), shaved=0.6),
        "fivelocks": style(89, extra=many(lock(CHIN_LOCK, 50, 0.028, 0.095, (0.14, 0.07), short=0.5), two(lambda mesh, rng, sign, m: (lock(m(LIP_LOCK), 30, 0.022, 0.036, (0.02, 0.018), start=0.30)(mesh, rng), lock(m(JAW_LOCK), 36, 0.026, 0.055, (0.03, 0.10), start=0.22, short=0.5)(mesh, rng)))),
                           zone=both_beard(chin_spot(0.12), hairlip, lambda p: np.minimum(jaw(p), 0.86 - p[..., 2])), shaved=0.6),
        "silk": style(90, growth(longer(0.46, 1.50), 200, 0.070, 0.030, dark=0.62, flow=to_point(4.35, 1.28), region=neat, **silk), growth(longer(0.52, 1.75), 460, 0.038, 0.048, flow=to_point(4.30, 1.32), region=neat, **silk),
                      extra=two(lambda mesh, rng, sign, m: lock(m(LIP_LOCK), 36, 0.024, 0.044, (0.02, 0.02), start=0.32)(mesh, rng)), zone=both_beard(neat, hairlip)),
        "wisp": style(72, extra=lock([[0.0, 6.39, 1.38], [0.0, 6.20, 1.45], [0.01, 5.92, 1.46], [0.03, 5.66, 1.44]], 13, 0.022, 0.050, (0.08, 0.04), short=0.55, sway=0.05), zone=chin_spot(0.08), shaved=0.35),
        # Африка: тугие завитки, скрутки, косица
        "coily": style(91, cloud=dict(COILY, region=lambda p: neat(p) * (1 - moustache_zone(p.reshape(-1, 3)).reshape(p.shape[:-1])) - moustache_zone(p.reshape(-1, 3)).reshape(p.shape[:-1]) * 0.1), zone=neat),
        "elder": style(92, cloud=dict(COILY, cap=lambda q: np.interp(np.abs(q[:, 0]), [0.0, 0.3, 0.6], [0.16, 0.12, 0.05]), region=curtain), extra=lambda mesh, rng: springs(mesh, rng, curtain, lambda r: 0.18 + 0.52 * ramp(0.42, 0.0, np.abs(r[:, 0])), 170), zone=curtain),
        "twists": style(93, cloud=dict(COILY, cap=0.07, region=curtain), zone=curtain),
        "chinbraid": style(94, cloud=dict(COILY, cap=0.06, region=neat), extra=lambda mesh, rng: braid(mesh, [[0, 6.34, 1.34], [0, 6.06, 1.46], [0, 5.30, 1.44]], 0.060, rng, rows=24, tip=0.14), zone=neat),
    }


# Курчавая борода это облако, как афро, но с мелкими буграми и пушистым краем.
COILY = dict(cap=lambda q: np.interp(q[:, 1], [6.3, 6.6, 7.0], [0.13, 0.10, 0.045]), fade=0.08, noise=0.020, size=0.075, triangles=1800, fuzz=(760, 0.045))


def springs(mesh, rng, region, length, count, width=0.050):
    """Свисающие тугие завитки."""
    points = mesh.head.points[(region(mesh.head.points) > 0.02) & below(mesh.head.points)]
    roots = points[spread(points, count, rng)]
    for root, far in zip(roots, at(length, roots)):
        far = far * rng.uniform(0.75, 1.15)
        t = np.linspace(0, 1, int(np.clip(far / 0.045, 8, 26)))
        turn = rng.uniform(0, 6.28) + t * far * 48
        line = root + np.array([-0.15 * root[0], -1.0, 0.10]) * (far * t)[:, None] + np.stack([np.cos(turn), 0 * t, np.sin(turn)], 1) * (0.030 * ramp(0, 0.2, t))[:, None] + [0, 0, 0.05]
        mesh.ribbon(line, np.tile([np.sign(root[0]) * 0.4, 0.1, 0.9], (len(t), 1)), width * np.interp(t, [0, 0.1, 0.8, 1], [0.6, 1, 1, 0.3]), 0.3, rng.uniform(0, 1), np.interp(t, [0, 0.2, 1], [0.6, 1, 1]))


both_beard = lambda *regions: (lambda p: np.maximum.reduce([r(p) for r in regions]))
spot_pair = lambda c, radius: (lambda p: radius - np.linalg.norm((np.concatenate([np.abs(p[..., :1]), p[..., 1:]], -1) - np.asarray(c)), axis=-1))


def moustaches():
    style = lambda seed, *layers, extra=None, **more: Style(**(dict(seed=seed, layers=list(layers), extra=extra, beard=True, ears=True, zone=lip, shaved=1.0) | more))
    thin = hairlip
    return {
        "moustache": style(73, whiskers(0.27, 0.62, 0.030, 0.10, 40, dark=0.7), whiskers(0.30, 0.55, 0.048, 0.080, 60)),
        # Под короткими прядями сплошной тёмный слой: иначе у кого борода жидкая, усы распадались бы на клочки.
        "trimmed": style(77, whiskers(lambda r: np.clip(r[:, 1] - 6.735, 0.05, 0.12), 1.3, 0.014, 0.062, 110, stray=0.05, vary=0.08, dark=0.75),
                         whiskers(lambda r: np.clip(r[:, 1] - 6.735, 0.05, 0.13), 1.6, 0.024, 0.048, 110, stray=0.08, vary=0.10)),
        "walrus": style(75, whiskers(0.24, 1.50, 0.050, 0.11, 60, dark=0.65), whiskers(0.32, 0.95, 0.085, 0.085, 80)),
        "handlebar": style(74, whiskers(0.30, 0.22, 0.045, 0.085, 60, 0.05), extra=lambda mesh, rng: [handle(mesh, sign, rng) for sign in (1, -1)]),
        "saxon": style(78, whiskers(0.40, 0.75, 0.040, 0.085, 70, rows=7, lock=(8, 0.6)), whiskers(0.58, 0.95, 0.050, 0.070, 50, rows=8, lock=(10, 0.8), stray=0.06)),
        "kozak": style(79, whiskers(0.30, 0.70, 0.045, 0.085, 60), extra=two(lambda mesh, rng, sign, m: lock(m([[0.06, 6.87, 1.50], [0.20, 6.80, 1.46], [0.31, 6.58, 1.38], [0.35, 6.25, 1.34], [0.35, 5.95, 1.34]]), 12, 0.065, 0.060)(mesh, rng))),
        "pencil": style(76, whiskers(0.14, 0.30, 0.009, 0.034, 110, region=pencil), zone=pencil),
        "bazi": style(95, extra=two(lambda mesh, rng, sign, m: lock(m([[0.03, 6.875, 1.50], [0.14, 6.855, 1.47], [0.23, 6.785, 1.40], [0.29, 6.63, 1.34], [0.32, 6.47, 1.31]]), 44, 0.024, 0.034, (0.02, 0.026), start=0.50, short=0.55, sway=0.0)(mesh, rng)), zone=thin, shaved=0.7),
        "wings": style(96, extra=two(lambda mesh, rng, sign, m: lock(m([[0.06, 6.865, 1.49], [0.15, 6.86, 1.47], [0.24, 6.825, 1.40], [0.32, 6.80, 1.32], [0.37, 6.82, 1.27]]), 44, 0.022, 0.030, (0.02, 0.022), start=0.50, short=0.55, sway=0.0)(mesh, rng)), zone=thin, shaved=0.6),
        "dragon": style(97, extra=two(lambda mesh, rng, sign, m: lock(m([[0.04, 6.870, 1.50], [0.17, 6.85, 1.45], [0.28, 6.71, 1.36], [0.35, 6.40, 1.30], [0.37, 6.00, 1.31], [0.32, 5.55, 1.40]]), 20, 0.020, 0.028, (0.015, 0.018), start=0.32, short=0.7, sway=0.04)(mesh, rng)), zone=thin, shaved=0.5),
    }


def handle(mesh, sign, rng, size=1.0):
    """Закрученный кверху ус."""
    for k in range(3):
        knots = np.array([[0.20, 6.76, 1.42], [0.34, 6.70, 1.32], [0.47, 6.74, 1.22], [0.50, 6.86, 1.20]]) + rng.normal(0, 0.012, (4, 3))
        knots = knots[0] + (knots - knots[0]) * size
        line = smooth_line(knots * [sign, 1, 1], 8)
        mesh.ribbon(line, np.tile(unit(np.array([0.5 * sign, 0.2, 1.0])), (8, 1)), 0.085 * np.interp(np.linspace(0, 1, 8), [0, 0.4, 1], [1.0, 0.8, 0.05]), 0.5, rng.uniform(0, 1), 1.0)


# --- Косички, дреды, узелки ----------------------------------------------------------------------

def plaits(mesh, head, rng, guides, thick=0.046, tail_=True):
    """Косички вплотную к коже по заданным линиям. Ухо может разрезать ряд надвое: каждый кусок плетём отдельно."""
    for k, guide in enumerate(guides):
        q, n, _ = head.nearest(guide)
        keep = hairline(q) > 0.03
        if head.ears is not None:
            keep &= head.ears.query(q)[0] > 0.09
        for run in np.split(np.arange(len(q)), np.nonzero(np.diff(keep.astype(int)))[0] + 1):
            if not keep[run[0]] or len(run) < 7:
                continue
            line, (up_,), s = along(q[run] + n[run] * 0.024, [n[run]], int(np.clip(len(run) * 0.6, 8, 32)))
            bumps = 1 + 0.20 * np.sin(s * 6.28 / (thick * 2.3) + k)
            mesh.tube(line, thick * bumps * np.interp(s / s[-1], [0, 0.08, 0.92, 1], [0.5, 1, 1, 0.7]), rng.uniform(0.2, 0.8), sides=4)
            if tail_ and run[-1] > len(q) - 10:         # хвостик свисает с затылка
                end = line[-1]
                mesh.tube(smooth_line([end, end + [0, -0.22, -0.10], end + [0, -0.75, -0.08]], 9), 0.040 * np.interp(np.linspace(0, 1, 9), [0, 0.8, 1], [1, 0.9, 0.4]) * (1 + 0.2 * np.sin(np.arange(9) * 2.4)), rng.uniform(0.2, 0.8), sides=4)


def to_nape(count=21, wide=1.38):
    """Ряды ото лба к затылку, как дольки арбуза: полюса у лба и затылка, поэтому на висках ряды тоже есть."""
    turn = np.linspace(1.25, -1.45, 60)
    for x in np.linspace(-wide, wide, count):
        side, up = np.sin(x * 1.35), np.cos(x * 1.35)
        yield np.array([0.0, 7.45, 0.32]) + np.stack([0.80 * side * np.cos(turn * 0.92), 1.05 * up * np.cos(turn * 0.92), 1.02 * np.sin(turn)], 1)


def to_crown(count=26):
    """Ряды от края волос вверх, к узлу на макушке."""
    rise = np.linspace(-0.55, 1.42, 60)
    for a in np.linspace(0, 2 * np.pi, count, endpoint=False):
        yield np.array([0.0, 7.45, 0.34]) + np.stack([0.80 * np.sin(a) * np.cos(rise), 1.05 * np.sin(rise), 1.02 * np.cos(a) * np.cos(rise)], 1)


def bantu(scalp, count=30):
    """Узелки: волосы разделены проборами на участки, каждый скручен в маленькую улитку."""
    roots = scalp[trimmed(scalp) > 0.05]
    centres = roots[spread(roots, count, np.random.default_rng(131))]
    tree = cKDTree(centres)

    def parted_(p):
        near = tree.query(p, k=2)[0]
        return np.minimum(hairline(p), (near[..., 1] - near[..., 0]) * 0.5 - 0.012)

    def knots(mesh, rng):
        for c in centres:
            q, n, _ = mesh.head.nearest(c[None])
            knob(mesh, q[0] + n[0] * 0.015, 0.115, n[0], rng, 1.0, 2.4)
    return parted_, knots


def rope(mesh, layer, style, head, scalp, normals, rng, plait):
    """Слой жгутов вместо лент: дреды и тонкие косы."""
    inside = layer.region(scalp) > 0.03
    if head.ears is not None:
        inside &= head.ears.query(scalp)[0] > 0.13
    roots, up = scalp[inside], normals[inside]
    chosen = spread(roots, layer.count, rng)
    for line, ups in grow(layer, style, head, roots[chosen], up[chosen], rng):
        line, _, s = along(line, [], layer.rows)
        if s[-1] < 0.30 and not style.beard:            # уткнулся в ухо
            continue
        t = s / max(s[-1], 1e-6)
        bumps = 1 + (0.22 if plait else 0.10) * np.sin(s * 6.28 / (0.11 if plait else 0.23) + rng.uniform(0, 6))
        mesh.tube(line, layer.width * 0.5 * np.interp(t, [0, 0.1, 0.8, 1], layer.taper) * bumps * rng.uniform(0.85, 1.15), rng.uniform(0, 1), 1.0, sides=4)


def build_named(job, heads, points, normals):
    """Одна причёска по имени: так их можно лепить параллельно."""
    kind, key = job
    style = SETS[kind]()[key]
    head = heads[style.ears]
    own = style.extra or (lambda mesh, rng: None)
    if key in ("cornrows", "fulani"):
        style = replace(style, extra=many(lambda mesh, rng: plaits(mesh, head, rng, to_nape()), own))
    if key == "suku":
        style = replace(style, extra=many(lambda mesh, rng: plaits(mesh, head, rng, to_crown(), tail_=False), own))
    if key == "knots":
        zone, knots = bantu(points)
        style = replace(style, zone=zone, extra=knots)
    if key in ("locs", "longlocs", "boxbraids", "warrior"):
        layer = style.layers[0]
        style = replace(style, layers=[], extra=many(lambda mesh, rng: rope(mesh, layer, style, head, points, normals, rng, key in ("boxbraids", "warrior")), own))
    if key == "twists":
        layer = growth(lambda r: 0.16 + 0.62 * ramp(0.42, 0.0, np.abs(r[:, 0])), 44, 0.066, 0.03, curtain, rows=9, stray=0.08, taper=(0.9, 1, 1, 0.5))
        style = replace(style, extra=lambda mesh, rng: rope(mesh, layer, style, head, points, normals, rng, True))
    return build(style, head, points, normals) | dict(roots=root_map(style, heads[True]), shaved=style.shaved)


SETS = dict(hair=styles, beard=beards, moustache=moustaches)


# Карта корней: где растут волосы. Смотрим на голову из её середины: столбцы идут вокруг, строки
# от макушки вниз. В клетке не «да или нет», а насколько точка внутри зоны, поэтому край ровный и на
# мелкой карте. По ней шейдер красит кожу между прядями, а движок решает, что выпадет при облысении.
# Те же числа в engine/src/roots.rs.
MAP, MIDDLE, REACH = (64, 128), np.array([0.0, 7.45, 0.35]), 0.12


def map_places(head):
    """Точки кожи под клетками карты."""
    down, round_ = np.meshgrid((np.arange(MAP[0]) + 0.5) / MAP[0] * np.pi, (np.arange(MAP[1]) + 0.5) / MAP[1] * 2 * np.pi - np.pi, indexing="ij")
    way = np.stack([np.sin(down) * np.sin(round_), np.cos(down), np.sin(down) * np.cos(round_)], -1)
    skin = head.points[(head.points[:, 1] > 5.9) & (np.abs(head.points[:, 0]) < 1.0)]
    far = np.linalg.norm(skin - MIDDLE, axis=1)
    d, i = cKDTree((skin - MIDDLE) / far[:, None]).query(way, k=6)
    w = np.where(far[i] > far[i].max(-1, keepdims=True) - 0.12, 1 / (d + 0.01), 0)      # изнанку рта и ноздрей не берём
    return (skin[i] * (w / w.sum(-1, keepdims=True))[..., None]).sum(-2)


def root_map(style, head):
    q = map_places(head)
    edge = beardline(q) if style.beard else hairline(q)
    inside = edge if style.zone is None else np.minimum(edge, style.zone(q))
    return np.rint(np.clip(inside / REACH, -1, 1) * 127 + 128).astype(np.uint8)

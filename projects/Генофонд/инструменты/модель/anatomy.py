"""Туловище послойно: скелет, на нём мышцы, на них жир, сверху кожа. Правило владельца (29.12): без этих слоёв форма
тела всё время получает огрехи, а сами слои обязаны слушаться ползунков.

Здесь всё, что лежит под кожей, на одной развёртке: по ширине угол вокруг оси туловища (0 спереди, 180 сзади, левая
половина), по высоте y нейтрального тела. Толщина мышц и жира дана таблицами в сантиметрах у обычного человека.
Рельеф (рёбра, ключицы, лопатки, кубики) это две карты высот над ровной кожей: кости и мышцы. Крупное из них лепит
сетку, мелкое рисует светом шейдер. Насколько рельеф виден, решает толщина жира над ним.

Ориентиры сняты с обмеров ANSUR II и атласа: яремная вырезка 0,816 роста, остистый отросток C7 0,862, соски 0,73, пупок
0,61, гребень таза 0,607, нижний край рёбер 0,64. Рост нейтрального тела 16,7 единицы по 10 см.
"""
import numpy as np
from scipy.interpolate import LinearNDInterpolator, NearestNDInterpolator, RectBivariateSpline
from scipy.ndimage import distance_transform_edt, gaussian_filter
from skimage.draw import polygon2mask

AXIS_Z = 0.30                                            # ось туловища, как в engine/src/waist.rs
ROUND = 1.32                                             # угол, умноженный на это, примерно равен пути по коже
LOW, HIGH = 0.40, 5.80
CELL = 0.025                                             # 2,5 мм
WIDTH, HEIGHT = int(round(np.pi * ROUND / CELL)), int(round((HIGH - LOW) / CELL))
FULL = 0.5                                               # сантиметров на край шкалы карты
COARSE = 1.0                                             # что шире сантиметра, лепит сетка, остальное рисует шейдер

# Толщина мышц и жира у обычного мужчины, в сантиметрах. Столбцы: угол от «вперёд» через 15 градусов.
HEIGHTS = [0.46, 0.80, 1.25, 1.75, 2.00, 2.25, 2.55, 2.80, 3.20, 3.60, 4.00, 4.50, 5.00, 5.40]
MUSCLE = [
    [.2, .5, .8, 1.2, 1.4, 1.4, 1.2, 1.6, 2.6, 3.2, 3.2, 2.2, .2],
    [.3, .7, .6, .8, 1.2, 1.6, 2.0, 2.2, 2.5, 2.8, 2.6, 1.8, .2],
    [.3, .9, .6, .5, .5, 1.0, 1.6, 1.8, 1.8, 1.7, 1.5, 1.4, .1],
    [.3, 1.0, .8, 1.1, 1.4, 1.25, 1.05, .9, .85, 1.0, 1.4, 2.6, .1],
    [.3, 1.0, .9, 1.3, 1.8, 1.8, 1.5, 1.3, 1.1, 1.2, 2.0, 3.1, .1],
    [.3, 1.0, .9, 1.3, 1.8, 1.9, 1.7, 1.6, 1.5, 1.6, 2.2, 3.2, .1],
    [.3, 1.0, .9, 1.1, 1.4, 1.4, 1.2, 1.1, 1.1, 1.2, 1.8, 3.1, .1],
    [.3, 1.0, .9, .8, .9, .9, .8, .8, .9, .9, 1.2, 2.8, .1],
    [.2, .9, .8, .5, .6, .8, .9, 1.0, 1.2, 1.0, 1.0, 2.4, .1],
    [.1, .5, .6, .5, .6, .8, 1.0, 1.3, 1.6, 1.3, 1.0, 2.0, .1],
    [.1, 1.1, 1.6, 1.6, 1.3, .9, .9, 1.6, 2.2, 1.9, 1.2, 1.8, .1],
    [.1, 1.2, 1.7, 1.9, 2.1, 2.2, 1.6, 1.9, 2.6, 2.6, 1.8, 1.7, .1],
    [.0, .8, 1.2, 1.3, 1.6, 2.2, 2.2, 2.2, 2.4, 2.2, 1.6, 1.6, .2],
    [.1, .3, .4, .4, .7, 1.2, 1.6, 1.8, 1.7, 1.5, 1.4, 1.4, .3],
]
FAT = [
    [1.2, 1.0, .8, .8, .9, 1.0, 1.1, 1.3, 1.6, 1.9, 2.0, 1.6, .6],
    [1.2, 1.2, 1.0, .8, .8, .9, 1.0, 1.2, 1.4, 1.6, 1.7, 1.3, .5],
    [1.3, 1.4, 1.2, .9, .6, .7, .9, 1.0, 1.2, 1.3, 1.3, 1.0, .5],
    [1.3, 1.5, 1.45, 1.2, 1.0, .9, .9, 1.0, 1.15, 1.2, 1.1, .9, .5],
    [1.2, 1.5, 1.45, 1.3, 1.2, 1.2, 1.2, 1.25, 1.25, 1.2, 1.0, .8, .45],
    [1.2, 1.4, 1.35, 1.2, 1.1, 1.1, 1.15, 1.2, 1.2, 1.15, .95, .7, .4],
    [1.1, 1.2, 1.15, 1.0, .9, .9, .95, 1.0, 1.05, 1.0, .8, .6, .35],
    [.9, 1.0, .95, .8, .7, .7, .75, .85, .9, .85, .7, .55, .3],
    [.6, .7, .7, .6, .55, .55, .6, .65, .75, .75, .6, .5, .3],
    [.3, .5, .65, .7, .6, .55, .55, .6, .7, .7, .6, .5, .3],
    [.25, .5, .8, .9, .8, .65, .6, .6, .65, .7, .6, .5, .3],
    [.25, .4, .55, .6, .6, .6, .6, .6, .6, .65, .6, .55, .35],
    [.25, .32, .38, .40, .42, .45, .5, .5, .55, .6, .6, .55, .4],
    [.18, .18, .20, .22, .25, .30, .35, .40, .45, .45, .45, .45, .35],
]
# Женщины: мышц меньше, особенно вверху; жира больше, особенно на бёдрах.
FEMALE_MUSCLE = [.85, .85, .82, .75, .75, .75, .72, .70, .68, .66, .62, .60, .60, .60]
FEMALE_FAT = [1.55, 1.50, 1.40, 1.30, 1.25, 1.25, 1.25, 1.20, 1.15, 1.15, 1.10, 1.15, 1.15, 1.15]


def thickness(layer, sex, turn, y):
    """Толщина слоя MUSCLE или FAT в этих местах развёртки, в сантиметрах."""
    table = np.array(layer) * (np.array(FEMALE_MUSCLE if layer is MUSCLE else FEMALE_FAT)[:, None] if sex == "female" else 1)
    wide = np.hstack([table[:, 2:0:-1], table, table[:, -2:-4:-1]])         # у середины тела слева и справа одно и то же
    spline = RectBivariateSpline(HEIGHTS, np.arange(-30, 211, 15), wide, kx=2, ky=3)
    return np.maximum(spline.ev(np.clip(y, HEIGHTS[0], HEIGHTS[-1]), turn), 0.05)


# Где ребро начинается у позвоночника и где его костная часть кончается спереди: высота и угол. Дальше хрящ до грудины.
BACK = [6.05, 5.87, 5.69, 5.50, 5.30, 5.09, 4.87, 4.64, 4.39, 4.13, 3.85, 3.56]
FRONT = [(5.30, 26), (4.87, 30), (4.50, 34), (4.17, 38), (3.86, 42), (3.55, 46), (3.25, 50), (2.98, 57), (2.75, 66), (2.58, 78), (2.68, 104), (2.98, 134)]
STERNUM = [5.25, 4.90, 4.56, 4.27, 4.02, 3.86, 3.74]
VERTEBRAE = [6.05, 5.86, 5.68, 5.49, 5.29, 5.08, 4.86, 4.63, 4.39, 4.13, 3.86, 3.58, 3.29, 2.98, 2.66, 2.34, 2.02, 1.70]


class Sheet:
    """Карта высот в сантиметрах. Рисуем на ней валиками, ямками, ступеньками и пластинами."""

    def __init__(self, place):
        self.place = place
        self.u, self.y = np.meshgrid((np.arange(WIDTH) + 0.5) * CELL, LOW + (np.arange(HEIGHT) + 0.5) * CELL)
        self.h = np.zeros((HEIGHT, WIDTH))
        self.angle = np.degrees(self.u / ROUND)

    def line(self, spots, step=0.02):
        """Ломаная через места (угол, y), сглаженная, частыми точками на развёртке."""
        p = np.array([(np.radians(a) * ROUND, y) for a, y in spots], float)
        t = np.r_[0, np.linalg.norm(np.diff(p, axis=0), axis=1).cumsum()]
        s = np.linspace(0, t[-1], max(int(t[-1] / step), 8))
        q = np.stack([np.interp(s, t, p[:, k]) for k in range(2)], 1)
        for _ in range(60):
            q[1:-1] = (q[:-2] + 2 * q[1:-1] + q[2:]) / 4
        return q

    def far(self, line):
        """Расстояние от каждой клетки до линии, с какой стороны (плюс выше) и в какой её доле."""
        best, over, part = np.full(self.h.shape, 9.0), np.zeros(self.h.shape), np.zeros(self.h.shape)
        for k in range(len(line) - 1):
            a, d = line[k], line[k + 1] - line[k]
            t = np.clip(((self.u - a[0]) * d[0] + (self.y - a[1]) * d[1]) / (d @ d), 0, 1)
            x, y = self.u - a[0] - t * d[0], self.y - a[1] - t * d[1]
            r = np.hypot(x, y)
            near = r < best
            best = np.where(near, r, best)
            over = np.where(near, np.sign(y if abs(d[0]) > abs(d[1]) else x), over)
            part = np.where(near, (k + t) / (len(line) - 1), part)
        return best * 10, over, part                       # расстояния в сантиметрах

    def ridge(self, spots, high, wide, ends=0.0, mask=1.0, start=None):
        """Валик или бороздка вдоль линии. start: высота в начале, если она меняется к концу."""
        r, _, part = self.far(self.line(spots))
        fade = np.clip(np.minimum(part, 1 - part) / ends, 0, 1) if ends else 1.0
        tall = high if start is None else start + (high - start) * part
        self.h += tall * np.exp(-(r / wide) ** 2) * fade * fade * (3 - 2 * fade) * mask

    def step(self, spots, high, above, below, mask=1.0):
        """Край: с одной стороны линии выступ сходит на нет полого, с другой обрывается."""
        r, over, _ = self.far(self.line(spots))
        self.h += high * np.where(over > 0, np.exp(-(r / above) ** 2), np.exp(-(r / below) ** 2)) * mask

    def bump(self, angle, y, high, wide, tall, lean=0.0):
        """Бугор: размах вбок и вверх в сантиметрах, lean: на сколько градусов он наклонён."""
        du, dy = (self.u - np.radians(angle) * ROUND) * 10, (self.y - y) * 10
        c, s = np.cos(np.radians(lean)), np.sin(np.radians(lean))
        self.h += high * np.exp(-((du * c + dy * s) / wide) ** 2 - ((dy * c - du * s) / tall) ** 2)

    def plate(self, spots, high, edge, soft=0.35, mask=1.0):
        """Плоская мышца или кость с круглым краем: к середине толще, edge: ширина закругления."""
        p = np.array([((y - LOW) / CELL - 0.5, np.radians(a) * ROUND / CELL - 0.5) for a, y in spots])
        inside = polygon2mask((HEIGHT, WIDTH), p)
        deep = np.clip(distance_transform_edt(np.pad(inside, 1, mode="edge"))[1:-1, 1:-1] * CELL * 10 / edge, 0, 1)
        self.h += gaussian_filter(high * np.sqrt(1 - (1 - deep) ** 2) * mask, soft * 0.1 / CELL, mode="nearest")

    def soft(self, low, high, value):
        t = np.clip((value - low) / (high - low), 0, 1)
        return t * t * (3 - 2 * t)


def rib(k):
    """Ребро от позвоночника к передней части: сначала почти ровно, потом всё круче вниз."""
    (end, angle), start = FRONT[k], BACK[k]
    t = np.linspace(0, 1, 14)
    fall = 0.55 * t + 0.45 * (3 * t ** 2 - 2 * t ** 3)
    spots = [(180 - 6 - (174 - angle) * a, start + (end - start) * f) for a, f in zip(t, fall)]
    if k < 7:                                            # хрящ поднимается к грудине
        spots += [(angle * 0.6, (end * 0.62 + STERNUM[k] * 0.38)), (9, STERNUM[k])]
    return spots


# Ключица и ость лопатки лежат на плечах, где развёртка вокруг туловища сжимается в складку. Поэтому они заданы прямо
# в пространстве: места на коже нейтрального тела слева. Те же числа в шейдере (carved).
RODS = [[(0.20, 5.32, 0.83), (0.45, 5.33, 0.78), (0.75, 5.33, 0.71), (1.05, 5.37, 0.66), (1.35, 5.45, 0.54), (1.68, 5.52, 0.42), (1.86, 5.50, 0.25)],
        [(0.74, 5.00, -0.71), (1.10, 5.20, -0.65), (1.45, 5.47, -0.40), (1.72, 5.58, -0.12), (1.86, 5.50, 0.25)]]
# Ямки над ключицей и под ней: место, размах, глубина в сантиметрах.
PITS = [((0.62, 5.51, 0.58), 0.15, 0.55), ((1.12, 5.18, 0.76), 0.20, 0.25)]


def girdle(points):
    """Высота плечевого пояса над ровной кожей, в сантиметрах: крупная часть, которую лепит сетка."""
    p = np.abs(points) * [1, 1, 0] + points * [0, 0, 1]
    out = np.zeros(len(p))
    for rod in RODS:
        near, part = np.full(len(p), 9.0), np.zeros(len(p))
        for k, (a, b) in enumerate(zip(np.array(rod[:-1]), np.array(rod[1:]))):
            t = np.clip((p - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)
            far = np.linalg.norm(p - a - (b - a) * t[:, None], axis=1)
            part, near = np.where(far < near, (k + t) / (len(rod) - 1), part), np.minimum(near, far)
        # К плечу кость уходит под дельту и трапецию и выступает слабее.
        out += np.interp(part, [0, 0.45, 1], [0.60, 0.50, 0.12]) * np.exp(-(near / 0.125) ** 2)
    for at, wide, deep in PITS:
        out -= deep * np.exp(-(np.linalg.norm(p - at, axis=1) / wide) ** 2)
    return out


def bones(place):
    s = Sheet(place)
    angle, y = s.angle, s.y
    # Рёбра видны там, где на них нет толстых мышц: сбоку под грудной мышцей и у грудины, на спине ниже лопаток.
    side = s.soft(30, 52, angle) * (1 - s.soft(112, 140, angle)) * (1 - s.soft(3.95, 4.45, y))
    chest = 0.55 * s.soft(5, 12, angle) * (1 - s.soft(38, 60, angle)) * s.soft(3.6, 4.0, y) * (1 - s.soft(4.95, 5.2, y))
    back = 0.55 * s.soft(118, 140, angle) * (1 - s.soft(155, 166, angle)) * (1 - s.soft(3.70, 4.0, y))
    seen = np.maximum(np.maximum(side, chest), back)
    for k in range(1, 12):
        s.ridge(rib(k), 0.31, 0.85, mask=seen)
    s.h -= 0.16 * seen * s.soft(2.5, 2.9, y)
    # Рёберная дуга: выше неё клетка, ниже живот. У худых край виден ступенькой.
    arch = [(4, 3.66), (15, 3.42), (30, 3.12), (46, 2.86), (62, 2.66), (80, 2.54), (100, 2.60)]
    s.step(arch, 0.60, 2.8, 1.35, mask=1 - s.soft(84, 108, angle))
    s.bump(0, 3.38, -0.35, 2.4, 1.8)                       # под мечевидным отростком
    # Грудина: плоская полоса, края её чуть выступают; угол грудины у второго ребра; яремная вырезка.
    s.ridge([(8, 5.28), (6.5, 4.9), (6.5, 4.3), (7.5, 3.75)], 0.14, 0.6, 0.1)
    s.ridge([(0, 4.90), (7, 4.90)], 0.16, 0.7)
    s.bump(0, 5.44, -0.60, 1.3, 1.0)
    # Гребень таза от передней ости вверх и назад. Внутрь от ости у худых ямка.
    ost = place(1.13, 1.14, 1)
    s.ridge([ost, (76, 1.62), (95, 1.90), (120, 1.92), (145, 1.66), place(0.46, 1.32, -1)], 0.42, 1.25, 0.10)
    s.bump(*ost, 0.62, 1.5, 1.4)
    s.bump(ost[0] - 17, ost[1] + 0.12, -0.32, 2.6, 2.4)
    # Лопатка: пластина с острым внутренним краем, нижний угол и ость, которая идёт к плечу.
    s.plate([place(0.62, 5.08, -1), place(0.66, 4.5, -1), place(0.84, 3.88, -1), place(1.02, 3.98, -1), place(1.36, 4.45, -1), place(1.55, 4.85, -1), place(1.2, 5.18, -1)], 0.50, 1.3)
    s.bump(*place(0.90, 3.95, -1), 0.30, 1.7, 1.5)
    s.ridge([place(0.52, 4.95, -1), place(0.56, 4.0, -1)], -0.22, 1.2, 0.2)
    # Остистые отростки позвонков. C7 самый заметный.
    for k, high in enumerate(VERTEBRAE):
        s.bump(180, high, (0.60 if k == 0 else 0.34 if high < 5.4 else 0.42), 0.9, 0.85 if high > 3.4 else 1.05)
    return s.h * (1 - s.soft(5.55, 5.80, y))


def muscles(place):
    s = Sheet(place)
    angle, y = s.angle, s.y
    # Большая грудная: от грудины и ключицы к плечу, толще всего внизу и сбоку, край круглый.
    pec = [(4.5, 5.12), (4.5, 3.98), place(0.30, 3.80, 1), place(0.62, 3.71, 1), place(0.95, 3.75, 1), place(1.22, 3.93, 1), place(1.42, 4.26, 1), (80, 4.70), place(1.45, 5.02, 1), place(1.0, 5.16, 1), place(0.5, 5.12, 1)]
    s.plate(pec, 0.80, 2.8, 0.5, 1 - 0.7 * s.soft(4.25, 5.15, y))
    s.ridge([place(1.02, 5.10, 1), place(1.36, 4.86, 1), (80, 4.55)], -0.22, 0.9, 0.2)      # борозда у дельты
    # Прямая мышца живота: по обе стороны белой линии три подушки до пупка, ниже одна длинная.
    for low, high, inner, outer in ((3.09, 3.60, 24, 29), (2.62, 3.04, 30, 32), (2.17, 2.57, 32, 33)):
        s.plate([(1.8, low), (1.8, high), (inner, high - 0.03), (outer, (low + high) / 2), (outer, low + 0.05)], 0.30, 1.5, 0.3)
    s.plate([(1.2, 2.10), (1.2, 0.55), (10, 0.55), (24, 1.30), (32, 2.12)], 0.22, 2.0, 0.4)
    s.ridge([(0, 3.55), (0, 2.1)], -0.16, 0.8, 0.1)
    s.ridge([(36, 3.05), (37, 2.4), (35, 1.7), (25, 0.85)], -0.26, 1.2, 0.2)                 # край прямой мышцы
    # Косые: валик над гребнем таза; паховая линия от ости к лобку.
    s.bump(84, 2.14, 0.40, 6.0, 2.0)
    s.ridge([place(1.10, 1.06, 1), place(0.76, 0.76, 1), place(0.42, 0.52, 1)], -0.30, 1.0, 0.2)
    # Зубчатая: пальцы между рёбрами сбоку.
    for high, a in ((4.16, 80), (3.86, 77), (3.56, 74), (3.28, 72)):
        s.bump(a, high, 0.22, 2.6, 0.95, 34)
    # Широчайшая: крылья от подмышек вниз, край виден сбоку. Круглая и подостная на лопатке.
    s.plate([(97, 4.60), (99, 4.0), (106, 3.4), (120, 2.75), (142, 2.25), (170, 1.95), (172, 3.3), (150, 3.85), (125, 4.35)], 0.42, 2.6, 0.6, (1 - s.soft(120, 150, angle)) * s.soft(2.5, 3.6, y))
    s.bump(*place(1.24, 4.42, -1), 0.45, 3.0, 1.8, -24)
    # Трапеция: ромб между лопатками и скат к плечу.
    s.plate([(179, 3.35), (166, 4.15), place(0.66, 4.85, -1), place(1.15, 5.15, -1), place(1.0, 5.5, -1), (179, 5.7)], 0.24, 1.8)
    # Разгибатели спины: два столба, между ними борозда.
    s.ridge([(167, 1.15), (165, 2.0), (166, 2.9), (169, 4.1)], 0.45, 2.0, 0.2)
    s.ridge([(180, 1.4), (180, 5.3)], -0.42, 1.15, 0.12)
    s.bump(166, 1.08, -0.22, 1.5, 1.3)                     # ямочки над тазом
    return s.h * (1 - s.soft(5.45, 5.75, y))


class Anatomy:
    """Карты и всё, что из них нужно сборке модели. skin: точки нейтрального тела на туловище."""

    def __init__(self, skin):
        self.on = lambda sign: skin[(skin[:, 0] > -0.05) & (np.sign(skin[:, 2] - AXIS_Z) == sign)]
        self.near = {}
        for sign in (1, -1):
            p = self.on(sign)
            self.near[sign] = LinearNDInterpolator(p[:, :2], p[:, 2]), NearestNDInterpolator(p[:, :2], p[:, 2])
        self.bones, self.muscles = bones(self.place), muscles(self.place)

    def place(self, x, y, sign):
        """Место на развёртке: угол и высота. x: от середины тела, sign: спереди или сзади."""
        z = float(self.near[sign][0](x, y))
        z = z if np.isfinite(z) else float(self.near[sign][1](x, y))
        return float(np.degrees(np.arctan2(x, z - AXIS_Z))), y

    def wide(self, sheet):
        """Крупная часть карты: её лепит сетка."""
        return gaussian_filter(np.hstack([sheet[:, ::-1], sheet, sheet[:, ::-1]]), COARSE * 0.1 / CELL)[:, WIDTH:2 * WIDTH]

    def heights(self, points):
        """Крупная часть обеих карт в этих точках нейтрального тела, в сантиметрах."""
        u, v = np.arctan2(np.abs(points[:, 0]), points[:, 2] - AXIS_Z) * ROUND / CELL - 0.5, (points[:, 1] - LOW) / CELL - 0.5
        inside = (v > 0) & (v < HEIGHT - 1)
        out = []
        for sheet in (self.bones, self.muscles):
            wide = self.wide(sheet)
            a, b = np.clip(u, 0, WIDTH - 1.001), np.clip(v, 0, HEIGHT - 1.001)
            i, j = a.astype(int), b.astype(int)
            f, g = a - i, b - j
            value = (wide[j, i] * (1 - f) + wide[j, i + 1] * f) * (1 - g) + (wide[j + 1, i] * (1 - f) + wide[j + 1, i + 1] * f) * g
            out.append(np.where(inside, value, 0))
        out[0] = out[0] + girdle(points)
        return out

    def map(self):
        """Мелкая часть обеих карт для шейдера: 128 ровно, край шкалы FULL сантиметров. Первая строка внизу."""
        return np.stack([np.clip(np.rint(128 + (sheet - self.wide(sheet)) / FULL * 127), 0, 255).astype(np.uint8) for sheet in (self.bones, self.muscles)])

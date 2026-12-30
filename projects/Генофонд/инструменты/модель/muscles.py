"""Руки и ноги послойно, как туловище в trunk.py: кость, на ней мышцы, на них жир, сверху кожа.

Конечность выпрямляем и смотрим на неё как на трубу: угол вокруг кости (0 наружу, 90 вперёд, 180 к телу, 270 назад) и
сантиметры вдоль неё от колена или локтя (минус вверх). Для каждой высоты заданы расстояния кожи от линии суставов у
обычного мужчины 177 см и 71 кг; обхваты потом подгоняются под обмеры ANSUR II. Таблицы толщины мышц и жира говорят,
как это сечение меняется от силы и худобы. Рельеф (капля над коленом, икра, дельта, двуглавая) рисуем картой, как рёбра
и кубики в anatomy.py: крупное лепит сетка, мелкое рисует светом шейдер.
"""
import numpy as np
from scipy.interpolate import PchipInterpolator, RectBivariateSpline
from scipy.ndimage import distance_transform_edt, gaussian_filter, gaussian_filter1d
from scipy.spatial import ConvexHull
from skimage.draw import polygon2mask

import anatomy
import limbs
import trunk
from trunk import ramp

ANGLES = np.arange(0, 360, 30)
# Длины костей, в которых записаны таблицы: плечо, предплечье, бедро, голень.
BONES = {"arm": (28.3, 28.3), "leg": (42.2, 42.5)}
ROWS = anatomy.HEIGHT
# Развёртка: откуда и докуда вдоль кости, сколько столбцов вокруг.
SPAN = {"arm": (-28.0, 27.0, 96), "leg": (-37.0, 41.0, 120)}

# Сечение ноги: докуда кожа от линии суставов наружу, внутрь, вперёд и назад и насколько оно угловатое (2 это эллипс).
# Сустав лодыжки в сетке стоит на сантиметр ближе к середине тела, чем сама лодыжка.
LEG = {
    -34: (7.9, 9.0, 11.2, 8.2, 2.1), -30: (7.9, 8.6, 11.2, 7.3, 2.1), -25: (7.8, 8.2, 10.9, 6.9, 2.1), -20: (7.5, 7.7, 10.3, 6.8, 2.1),
    -15: (7.0, 7.1, 9.2, 6.5, 2.1), -10: (6.4, 6.4, 7.9, 6.2, 2.15), -6: (5.9, 5.9, 6.9, 6.1, 2.25), -4: (5.6, 5.5, 6.7, 6.1, 2.3),
    0: (5.25, 5.15, 6.4, 6.0, 2.4), 4: (5.1, 5.0, 5.4, 6.3, 2.3), 6: (5.2, 5.0, 5.1, 6.7, 2.2), 10: (5.6, 5.2, 4.7, 7.5, 2.1), 14: (5.6, 5.4, 4.5, 7.7, 2.1),
    18: (5.3, 5.1, 4.3, 7.2, 2.1), 22: (4.8, 4.2, 4.1, 6.4, 2.1), 26: (4.3, 3.3, 3.85, 5.7, 2.1), 30: (3.9, 2.7, 3.6, 5.2, 2.1), 34: (3.7, 2.2, 3.4, 4.9, 2.1),
    37: (3.65, 2.0, 3.4, 4.9, 2.1),
}
# Где мышцы выпирают из этого овала, в сантиметрах: наружная широкая сбоку, внутренняя каплей над коленом, сзади двуглавая
# и полусухожильная с бороздой между ними, внутренняя головка икры больше наружной.
BULGE = {
    -30: [.0, .3, .2, .0, .0, .0, .0, .0, .1, -.1, .1, -.1],
    -20: [-.1, .5, .4, .0, -.1, -.1, .0, .0, .2, -.1, .2, -.2],
    -12: [.0, .5, .2, -.1, .2, .3, .0, -.1, .2, -.2, .3, -.2],
    -8: [.0, .1, -.2, -.1, .5, .6, .1, -.1, .3, -.3, .4, -.1],
    -5: [.0, -.3, -.3, .0, .4, .5, .0, .0, .3, -.3, .4, .0],
    0: [.0, -.1, .1, .0, .0, -.1, .0, .1, .2, -.1, .2, .1],
    5: [.0, -.2, -.3, .0, -.2, -.1, .0, .1, .3, -.1, .2, .0],
    12: [.1, .0, -.2, .0, -.3, -.3, .1, .4, .5, -.1, .3, .1],
    18: [.1, .0, -.2, .0, -.3, -.3, .0, .3, .4, .0, .0, .0],
    26: [.0, -.1, -.2, .0, -.1, -.1, .0, .0, -.1, .1, -.2, -.1],
    34: [.0, -.1, -.2, .0, .0, .0, .0, -.2, -.3, .2, -.3, -.1],
}
# Плечо сразу по углам. Ниже локтя рука уже вылеплена по обмерам в limbs.py.
ARM = {
    -26: [4.4, 4.5, 5.0, 5.8, 6.6, 7.4, 7.6, 7.6, 7.2, 6.4, 5.4, 4.7],
    -23: [4.5, 4.5, 4.7, 5.3, 6.0, 6.4, 6.4, 6.8, 6.9, 6.0, 5.2, 4.7],
    -20: [4.0, 4.0, 4.2, 4.8, 5.5, 5.7, 5.7, 6.4, 6.6, 5.7, 4.9, 4.3],
    -17: [3.35, 3.55, 3.95, 4.7, 5.35, 5.4, 5.4, 6.0, 6.2, 5.3, 4.55, 3.8],
    -14: [3.0, 3.35, 4.1, 5.0, 5.55, 5.3, 5.1, 5.6, 5.8, 5.0, 4.2, 3.45],
    -11: [2.9, 3.4, 4.4, 5.35, 5.55, 5.0, 4.8, 5.2, 5.4, 4.65, 3.85, 3.25],
    -8: [2.9, 3.5, 4.6, 5.3, 5.2, 4.6, 4.6, 4.9, 4.8, 4.1, 3.3, 2.95],
}
# Обхваты по высотам: у ноги бедро под ягодицей, над коленом, колено, икра и лодыжка из обмеров, между ними по форме.
GIRTHS = {
    "leg": {"male": [(-34, 56.2), (-30, 55.2), (-25, 53.4), (-20, 50.8), (-15, 47.0), (-10, 42.4), (-6, 38.9), (-4, 37.8), (0, 36.9), (4, 34.7), (6, 34.5), (10, 35.9),
                     (14, 36.4), (18, 35.0), (22, 31.6), (26, 28.0), (30, 25.0), (34, 22.8), (37, 22.0)],
            "female": [(-34, 59.6), (-30, 58.0), (-25, 55.4), (-20, 52.2), (-15, 48.2), (-10, 43.8), (-6, 40.2), (-4, 39.2), (0, 37.8), (4, 35.6), (6, 35.4), (10, 36.9),
                       (14, 37.4), (18, 35.8), (22, 32.2), (26, 28.4), (30, 25.3), (34, 23.0), (37, 22.4)]},
    "arm": {"male": [(-26, 33.0), (-23, 32.0), (-20, 30.9), (-17, 30.0), (-14, 29.4), (-11, 29.0), (-8, 27.4)],
            "female": [(-26, 32.0), (-23, 30.4), (-20, 29.2), (-17, 28.2), (-14, 27.4), (-11, 26.7), (-8, 25.6)]},
}
# Толщина мышц под кожей и жира над ними у обычного мужчины, в сантиметрах, по тем же углам.
MUSCLE = {
    "leg": {
        -34: [2.5, 4.0, 4.6, 4.8, 4.8, 5.0, 5.4, 5.0, 4.5, 4.6, 4.4, 3.0],
        -30: [3.0, 4.3, 4.8, 4.9, 4.8, 4.8, 5.2, 4.9, 4.5, 4.4, 4.3, 3.2],
        -25: [3.4, 4.5, 4.9, 4.9, 4.7, 4.5, 4.8, 4.7, 4.6, 4.3, 4.4, 3.5],
        -20: [3.5, 4.5, 4.8, 4.8, 4.6, 4.2, 4.2, 4.4, 4.6, 4.1, 4.4, 3.6],
        -15: [3.3, 4.2, 4.2, 4.1, 4.3, 4.0, 3.3, 3.8, 4.2, 3.6, 4.1, 3.3],
        -10: [2.5, 3.2, 2.8, 2.7, 3.7, 3.6, 2.3, 2.8, 3.4, 2.5, 3.5, 2.5],
        -6: [1.2, 1.4, 1.4, 1.4, 2.6, 2.7, 1.3, 1.8, 2.4, 1.2, 2.6, 1.4],
        -4: [.7, .7, .8, .8, 1.5, 1.7, .8, 1.3, 2.0, .9, 2.1, 1.0],
        0: [.3, .3, .3, .1, .3, .4, .4, 1.0, 1.8, 1.0, 1.8, .7],
        4: [.6, .7, .7, .1, .2, .3, .6, 1.8, 2.8, 2.4, 2.6, 1.0],
        6: [1.1, 1.3, 1.3, .1, .1, .3, .9, 2.3, 3.4, 3.1, 3.1, 1.5],
        10: [1.9, 1.9, 1.8, .2, .1, .4, 1.6, 3.0, 4.0, 3.8, 3.6, 2.3],
        14: [2.0, 1.9, 1.7, .2, .1, .6, 2.0, 3.2, 4.1, 3.8, 3.5, 2.4],
        18: [1.7, 1.7, 1.4, .2, .1, .7, 2.0, 3.0, 3.7, 3.4, 2.9, 2.1],
        22: [1.3, 1.3, 1.1, .2, .1, .6, 1.6, 2.4, 2.8, 2.6, 2.2, 1.6],
        26: [1.0, 1.0, .8, .1, .1, .4, 1.0, 1.6, 1.9, 1.8, 1.5, 1.1],
        30: [.7, .7, .6, .1, .1, .2, .5, .9, 1.1, 1.1, 1.0, .8],
        34: [.4, .4, .4, .1, .1, .1, .2, .4, .5, .5, .5, .5],
        37: [.2, .2, .3, .1, .1, .1, .1, .2, .2, .2, .3, .3],
    },
    "arm": {
        -26: [2.6, 2.6, 2.4, 2.2, 2.4, 2.6, 2.6, 2.6, 2.8, 2.8, 2.6, 2.6],
        -23: [2.8, 2.7, 2.4, 2.3, 2.4, 2.4, 2.4, 2.6, 2.9, 2.8, 2.7, 2.7],
        -20: [2.4, 2.4, 2.3, 2.4, 2.5, 2.3, 2.0, 2.6, 3.0, 2.7, 2.7, 2.4],
        -17: [1.7, 1.9, 2.2, 2.6, 2.8, 2.4, 1.7, 2.6, 3.1, 2.6, 2.7, 2.0],
        -14: [1.2, 1.5, 2.3, 3.0, 3.1, 2.4, 1.5, 2.5, 3.1, 2.4, 2.5, 1.6],
        -11: [1.0, 1.5, 2.6, 3.3, 3.2, 2.2, 1.4, 2.3, 2.7, 2.0, 2.1, 1.3],
        -8: [.9, 1.7, 2.7, 3.0, 2.7, 1.8, 1.2, 1.9, 2.1, 1.5, 1.5, 1.0],
        -5: [.9, 1.9, 2.6, 2.2, 1.9, 1.4, 1.0, 1.4, 1.3, .9, .9, .8],
        -2: [1.0, 1.9, 2.2, 1.5, 1.3, 1.2, .8, .8, .6, .4, .5, .7],
        0: [1.2, 2.0, 2.1, 1.2, 1.3, 1.5, .9, .5, .3, .2, .4, .8],
        3: [1.7, 2.3, 2.2, 1.4, 1.7, 2.1, 1.5, .9, .4, .4, 1.0, 1.4],
        6: [2.0, 2.3, 2.1, 1.6, 2.0, 2.4, 1.9, 1.2, .5, .6, 1.4, 1.7],
        9: [1.8, 1.9, 1.7, 1.5, 2.0, 2.3, 1.9, 1.2, .5, .6, 1.4, 1.6],
        12: [1.4, 1.5, 1.3, 1.3, 1.7, 2.0, 1.7, 1.1, .4, .5, 1.2, 1.3],
        16: [.9, 1.0, .9, .9, 1.2, 1.4, 1.2, .8, .3, .4, .8, .9],
        20: [.5, .5, .5, .6, .7, .8, .7, .5, .2, .3, .5, .6],
        24: [.3, .3, .3, .4, .4, .4, .3, .3, .2, .2, .3, .3],
        27: [.1, .1, .1, .1, .1, .1, .1, .1, .1, .1, .1, .1],
    },
}
FAT = {
    "leg": {
        -34: [1.0, .9, .9, .9, 1.1, 1.4, 1.6, 1.6, 1.6, 1.6, 1.4, 1.2],
        -30: [.9, .8, .8, .8, 1.0, 1.3, 1.4, 1.3, 1.3, 1.3, 1.1, 1.0],
        -25: [.8, .7, .7, .7, .9, 1.1, 1.2, 1.1, 1.1, 1.1, .9, .8],
        -20: [.6, .6, .65, .7, .8, 1.0, 1.0, 1.0, 1.0, .9, .8, .7],
        -15: [.55, .55, .6, .6, .75, .9, .9, .9, .9, .9, .75, .6],
        -10: [.5, .5, .5, .5, .7, .8, .8, .8, .8, .9, .7, .55],
        -6: [.45, .45, .45, .4, .6, .7, .7, .7, .7, .9, .6, .5],
        -4: [.4, .4, .45, .35, .5, .6, .6, .6, .6, .9, .6, .45],
        0: [.35, .4, .4, .3, .4, .5, .5, .6, .6, 1.0, .6, .4],
        4: [.3, .35, .4, .3, .35, .4, .45, .55, .6, .8, .6, .35],
        10: [.3, .3, .25, .2, .25, .3, .45, .55, .6, .55, .5, .35],
        22: [.3, .3, .25, .2, .22, .25, .4, .45, .5, .45, .4, .3],
        30: [.25, .25, .2, .18, .2, .2, .3, .35, .35, .3, .3, .25],
        37: [.2, .2, .2, .18, .18, .18, .2, .25, .3, .25, .25, .2],
    },
    "arm": {
        -26: [.45, .45, .4, .4, .5, .6, .7, .7, .7, .65, .55, .5],
        -14: [.40, .35, .32, .32, .38, .45, .5, .6, .7, .7, .6, .45],
        -5: [.35, .32, .30, .30, .35, .4, .45, .45, .45, .45, .4, .38],
        0: [.28, .28, .30, .35, .32, .3, .25, .25, .25, .22, .25, .28],
        9: [.28, .28, .28, .28, .28, .28, .28, .28, .25, .25, .25, .28],
        20: [.2, .2, .2, .2, .2, .2, .2, .2, .2, .2, .2, .2],
        27: [.15, .15, .15, .15, .15, .15, .15, .15, .15, .15, .15, .15],
    },
}
# У женщин мышц меньше, больше всего на плечах; жира больше, больше всего на бёдрах и сзади на плече.
FEMALE = {"leg": ([(-34, .86), (0, .86), (37, .90)], [(-34, 2.3), (-20, 2.2), (-6, 1.9), (10, 1.8), (37, 1.4)]),
          "arm": ([(-26, .72), (0, .74), (27, .85)], [(-26, 2.2), (-14, 2.3), (0, 1.7), (27, 1.4)])}


def grid(table, angle, z):
    """Таблица «высота -> 12 углов» в любых местах трубы."""
    levels = np.array(sorted(table), float)
    rows = np.array([table[k] for k in sorted(table)], float)
    fine = np.arange(levels[0], levels[-1] + 0.5, 1.0)
    rows = PchipInterpolator(levels, rows)(np.clip(fine, levels[0], levels[-1]))
    wide = np.hstack([rows[:, -3:], rows, rows[:, :4]])
    return RectBivariateSpline(fine, np.arange(-90, 451, 30), wide, kx=1, ky=3).ev(np.clip(z, fine[0], fine[-1]), angle % 360)


def thickness(layer, limb, sex, angle, z):
    """Толщина слоя MUSCLE или FAT, в сантиметрах."""
    out = grid(layer[limb], angle, z)
    if sex == "female":
        out = out * np.interp(z, *np.array(FEMALE[limb][layer is FAT]).T)
    return np.maximum(out, 0.05)


FINE = np.arange(0, 360, 5)


def oval(z, angle):
    """Сечение ноги обычного мужчины на этой высоте."""
    levels = np.array(sorted(LEG), float)
    out, inner, ahead, back, square = PchipInterpolator(levels, np.array([LEG[k] for k in sorted(LEG)]))(z)
    c, s = np.cos(np.radians(angle)), np.sin(np.radians(angle))
    across, deep = np.abs(c) / np.where(c > 0, out, inner), np.abs(s) / np.where(s > 0, ahead, back)
    return (across ** square + deep ** square) ** (-1 / square) + grid(BULGE, angle, np.full(len(angle), float(z)))


def _skin_table(limb, sex):
    """Сечения, подогнанные под обхваты: высота -> расстояния через 5 градусов."""
    out, turn = {}, np.radians(FINE)
    for z, want in GIRTHS[limb][sex]:
        far = oval(z, FINE) if limb == "leg" else grid(ARM, FINE, np.full(len(FINE), float(z)))
        flat = np.stack([far * np.cos(turn), far * np.sin(turn)], 1)
        middle = (flat.max(0) + flat.min(0)) / 2
        flat = flat - middle
        if sex == "female":                              # мышцы под жиром видны слабее: сечение круглее
            angle, r = np.arctan2(flat[:, 1], flat[:, 0]), np.hypot(*flat.T)
            order = np.argsort(angle)
            even = np.interp(turn, np.r_[angle[order] - 2 * np.pi, angle[order], angle[order] + 2 * np.pi, angle[order] + 4 * np.pi], np.tile(r[order], 4))
            soft = gaussian_filter1d(even, 5, mode="wrap")
            r = even + (soft - even) * 0.65
            flat = np.stack([r * np.cos(turn), r * np.sin(turn)], 1)
        flat = flat * (want / ConvexHull(flat).area) + middle
        angle, r = np.degrees(np.arctan2(flat[:, 1], flat[:, 0])) % 360, np.hypot(*flat.T)
        order = np.argsort(angle)
        out[z] = np.interp(FINE, np.r_[angle[order] - 360, angle[order], angle[order] + 360], np.tile(r[order], 3))
    return out


def skin(limb, sex, angle, z):
    """Расстояние кожи от линии суставов у обычного человека, в сантиметрах."""
    table = _skin_table(limb, sex)
    levels = np.array(sorted(table), float)
    fine = np.arange(levels[0], levels[-1] + 0.25, 0.5)
    rows = PchipInterpolator(levels, np.array([table[k] for k in sorted(table)]))(fine)
    wide = np.hstack([rows[:, -4:], rows, rows[:, :5]])
    return RectBivariateSpline(fine, np.arange(-20, 381, 5), wide, kx=1, ky=3).ev(np.clip(z, fine[0], fine[-1]), angle % 360)


# --- Рельеф -----------------------------------------------------------------------------

class Tube:
    """Карта высот на развёртке руки или ноги, в сантиметрах. Рисуем валиками, буграми и пластинами, как в anatomy.py."""

    def __init__(self, limb):
        self.limb, (self.low, self.high, self.wide) = limb, SPAN[limb]
        self.cell = (self.high - self.low) / ROWS
        angle, z = (np.arange(self.wide) + 0.5) * 360 / self.wide, self.low + (np.arange(ROWS) + 0.5) * self.cell
        self.angle, self.z = np.meshgrid(angle, z)
        # Радиус на этой высоте переводит углы в сантиметры.
        table = GIRTHS[limb]["male"] if limb == "leg" else GIRTHS[limb]["male"] + limbs.GIRTHS["male"][1:]
        self.r = np.interp(self.z, *np.array(table).T) / (2 * np.pi)
        self.h = np.zeros_like(self.z)

    def aside(self, angle):
        return np.radians((self.angle - angle + 180) % 360 - 180) * self.r

    def line(self, spots, step=0.2):
        """Сглаженная ломаная через места (угол, высота) частыми точками. Углы могут переходить через 360."""
        p = np.array(spots, float)
        p[:, 0] = np.degrees(np.unwrap(np.radians(p[:, 0])))
        r = np.interp(p[:, 1], self.z[:, 0], self.r[:, 0])
        t = np.r_[0, np.hypot(np.radians(np.diff(p[:, 0])) * (r[1:] + r[:-1]) / 2, np.diff(p[:, 1])).cumsum()]
        s = np.linspace(0, t[-1], max(int(t[-1] / step), 8))
        q = np.stack([np.interp(s, t, p[:, k]) for k in range(2)], 1)
        for _ in range(60):
            q[1:-1] = (q[:-2] + 2 * q[1:-1] + q[2:]) / 4
        return q

    def ridge(self, spots, high, wide, ends=0.0):
        """Валик или бороздка вдоль линии. ends: на какой доле длины он сходит на нет с обоих концов."""
        line = self.line(spots)
        best, part = np.full(self.h.shape, 99.0), np.zeros(self.h.shape)
        for k, (angle, z) in enumerate(line):
            far = np.hypot(self.aside(angle), self.z - z)
            part, best = np.where(far < best, k / (len(line) - 1), part), np.minimum(best, far)
        fade = np.clip(np.minimum(part, 1 - part) / ends, 0, 1) if ends else 1.0
        self.h += high * np.exp(-(best / wide) ** 2) * fade * fade * (3 - 2 * fade)

    def bump(self, angle, z, high, wide, tall):
        self.h += high * np.exp(-(self.aside(angle) / wide) ** 2 - ((self.z - z) / tall) ** 2)

    def plate(self, spots, high, edge, soft=0.8):
        """Мышца пластиной с круглым краем: к середине толще, edge: ширина закругления."""
        p = np.array(spots, float)
        p[:, 0] = np.degrees(np.unwrap(np.radians(p[:, 0])))
        base = 360 * np.floor(p[:, 0].min() / 360)
        # Три развёртки рядом: мышца может лежать на стыке.
        rows, columns = (p[:, 1] - self.low) / self.cell - 0.5, ((p[:, 0] - base) / 360 + 1) * self.wide - 0.5
        inside = polygon2mask((ROWS, 3 * self.wide), np.stack([rows, columns], 1))
        pace = np.radians(360 / self.wide) * np.interp(p[:, 1].mean(), self.z[:, 0], self.r[:, 0])
        deep = np.clip(distance_transform_edt(np.pad(inside, 1, mode="edge"), sampling=(self.cell, pace))[1:-1, 1:-1] / edge, 0, 1)
        tall = gaussian_filter(high * np.sqrt(1 - (1 - deep) ** 2), (soft / self.cell, soft / pace), mode="nearest")
        self.h += tall[:, :self.wide] + tall[:, self.wide:2 * self.wide] + tall[:, 2 * self.wide:]

    def coarse(self):
        """Крупная часть: её лепит сетка."""
        pace = np.radians(360 / self.wide) * self.r.mean()
        return gaussian_filter(self.h, (anatomy.COARSE / self.cell, anatomy.COARSE / pace), mode=("nearest", "wrap"))

    def at(self, sheet, angle, z):
        u, v = (angle % 360) / 360 * self.wide - 0.5, np.clip((z - self.low) / self.cell - 0.5, 0, ROWS - 1.001)
        i, j = np.floor(u).astype(int), v.astype(int)
        f, g = u - i, v - j
        i, k = i % self.wide, (i + 1) % self.wide
        return (sheet[j, i] * (1 - f) + sheet[j, k] * f) * (1 - g) + (sheet[j + 1, i] * (1 - f) + sheet[j + 1, k] * f) * g


def leg_muscles():
    s = Tube("leg")
    # Четырёхглавая: прямая посередине, наружная широкая кончается выше, внутренняя каплей висит над коленом.
    s.plate([(60, -35), (88, -36), (108, -28), (110, -18), (101, -10), (90, -7), (79, -10), (66, -17), (56, -27)], 0.55, 3.6)
    s.plate([(56, -33), (64, -18), (70, -10), (56, -6), (36, -7), (14, -11), (0, -20), (4, -33)], 0.60, 3.8)
    s.plate([(116, -22), (107, -10), (112, -5.0), (132, -3.2), (152, -4.4), (166, -9), (160, -16), (142, -23)], 0.90, 3.0)
    s.ridge([(90, -8), (90, -4)], -0.12, 1.6)
    # Портняжная: от передней ости наискось внутрь к колену, под ней борозда. Снаружи борозда подвздошной связки.
    s.ridge([(70, -36), (116, -27), (152, -18), (178, -8), (186, 1)], -0.20, 1.6, 0.15)
    s.ridge([(350, -31), (348, -18), (352, -5)], -0.26, 1.6, 0.2)
    # Сзади: двуглавая снаружи, полусухожильная изнутри, между ними борозда, внизу подколенная ямка меж двух сухожилий.
    s.plate([(278, -34), (276, -14), (290, -6), (316, -4), (334, -10), (340, -22), (330, -34)], 0.45, 3.4)
    s.plate([(262, -34), (264, -14), (252, -6), (226, -4), (212, -10), (206, -22), (214, -34)], 0.45, 3.4)
    s.ridge([(270, -24), (270, -12), (270, -3)], -0.18, 1.6, 0.3)
    s.ridge([(306, -10), (318, -4), (326, 3.5)], 0.30, 0.9, 0.25)
    s.ridge([(238, -10), (230, -4), (220, 3)], 0.28, 0.9, 0.25)
    s.bump(270, -0.8, -0.40, 2.6, 3.4)
    # Икра: внутренняя головка крупнее и ниже наружной, край у обеих круглый.
    s.plate([(266, -1), (267, 12), (259, 18.5), (238, 20.0), (212, 18.0), (196, 11), (200, 3), (230, -1)], 0.75, 3.0)
    s.plate([(274, -1), (273, 12), (283, 16.5), (304, 16.3), (326, 11.5), (334, 5), (314, -1)], 0.65, 3.0)
    s.ridge([(270, 5), (270, 17)], -0.14, 1.1, 0.15)
    # Камбаловидная видна по бокам из-под икры, дальше ахиллово сухожилие и ямки по сторонам от него.
    s.ridge([(338, 9), (330, 18), (316, 27)], 0.24, 1.5, 0.25)
    s.ridge([(194, 12), (206, 21), (224, 29)], 0.24, 1.5, 0.25)
    s.ridge([(270, 21), (270, 30), (270, 41)], 0.45, 1.0, 0.2)
    s.ridge([(236, 29), (240, 36), (238, 41)], -0.20, 1.3, 0.2)
    s.ridge([(306, 29), (303, 36), (304, 41)], -0.20, 1.3, 0.2)
    # Передняя большеберцовая валиком снаружи от гребня, малоберцовые полосой сбоку.
    s.ridge([(62, 4), (66, 13), (74, 22), (86, 32)], 0.36, 1.7, 0.15)
    s.ridge([(34, 6), (30, 16), (22, 27)], -0.16, 1.0, 0.2)
    s.ridge([(352, 7), (350, 18), (346, 30)], -0.12, 1.1, 0.2)
    return s


def leg_bones():
    s = Tube("leg")
    s.plate([(91 + 25 * np.cos(a), -0.6 + 2.8 * np.sin(a)) for a in np.linspace(0, 2 * np.pi, 16, endpoint=False)], 0.42, 1.1)      # чашечка
    s.ridge([(90, 2.2), (89, 5.5)], 0.18, 0.9)
    s.bump(89, 6.2, 0.40, 1.3, 1.5)                        # бугристость под ней
    s.bump(56, 1.9, -0.25, 1.3, 1.6)
    s.bump(124, 1.9, -0.25, 1.3, 1.6)
    s.bump(4, -1.2, 0.28, 1.8, 1.6)                        # мыщелки
    s.bump(172, -1.4, 0.30, 1.9, 1.7)
    s.bump(40, 3.6, 0.18, 1.5, 1.3)
    s.bump(334, 4.6, 0.30, 1.5, 1.4)                       # головка малоберцовой
    s.ridge([(90, 7), (96, 14), (100, 24), (102, 34)], 0.26, 0.55, 0.1)       # гребень голени
    s.ridge([(160, 8), (158, 18), (160, 30)], -0.12, 1.0, 0.1)
    return s


def arm_muscles():
    s = Tube("arm")
    # Дельта: три пучка сходятся клином к середине плеча.
    s.plate([(62, -28), (72, -23), (50, -17.5), (18, -12.6), (350, -15), (318, -20), (296, -25), (300, -28)], 0.60, 2.2)
    s.ridge([(30, -27), (20, -15)], -0.10, 0.8, 0.2)
    s.ridge([(330, -27), (352, -16)], -0.10, 0.8, 0.2)
    # Двуглавая с сухожилием в локтевой ямке, снаружи под ней плечевая.
    s.plate([(78, -21), (64, -14), (62, -8), (76, -4), (96, -2.8), (114, -5), (126, -11), (122, -18), (104, -22)], 0.62, 2.0)
    s.ridge([(92, -5), (92, 0)], 0.18, 0.7, 0.2)
    s.plate([(52, -11), (48, -2), (26, -1.5), (16, -7), (26, -12)], 0.25, 1.4)
    s.ridge([(150, -22), (156, -12), (160, -4)], -0.28, 1.2, 0.15)
    s.ridge([(8, -12.5), (2, -7), (4, -2)], -0.22, 1.0, 0.2)
    # Трёхглавая: длинная головка изнутри, наружная снаружи, между ними плоское сухожилие подковой.
    s.plate([(262, -24), (266, -14), (250, -8), (224, -8), (206, -13), (206, -20), (226, -25)], 0.50, 2.0)
    s.plate([(280, -22), (286, -12), (304, -8.5), (330, -10), (340, -15), (326, -21), (304, -24)], 0.52, 2.0)
    s.plate([(232, -7.5), (228, -3), (212, -2.2), (198, -5), (206, -8.5)], 0.25, 1.2)
    s.ridge([(276, -15), (273, -3)], -0.25, 1.3, 0.2)
    # Предплечье: плечелучевая от плеча к большому пальцу, сгибатели изнутри, разгибатели снаружи сзади, сухожилия.
    s.ridge([(18, -6), (36, 0), (52, 6), (68, 13), (80, 20)], 0.34, 1.7, 0.15)
    s.ridge([(60, -1), (88, 5), (96, 14)], -0.25, 1.0, 0.2)
    s.plate([(118, 0), (104, 6), (112, 14), (140, 18), (176, 13), (192, 6), (176, 1), (150, -1)], 0.30, 2.0)
    s.plate([(352, 1), (4, 7), (352, 14), (326, 17), (300, 12), (296, 5), (316, 0)], 0.28, 1.8)
    s.ridge([(330, 3), (332, 12), (336, 20)], -0.14, 0.5, 0.15)
    s.ridge([(100, 15), (96, 22), (94, 27)], 0.14, 0.35, 0.1)
    s.ridge([(112, 15), (108, 22), (104, 27)], 0.14, 0.35, 0.1)
    return s


def arm_bones():
    s = Tube("arm")
    s.bump(266, 0.2, 0.30, 1.0, 1.4)                       # локтевой отросток
    s.bump(194, -1.2, 0.22, 1.0, 1.1)                      # надмыщелки
    s.bump(352, -1.0, 0.14, 1.0, 1.0)
    s.ridge([(264, 2), (254, 10), (246, 20), (240, 26)], 0.15, 0.6, 0.1)      # край локтевой кости
    return s


RELIEF = {"leg": (leg_bones, leg_muscles), "arm": (arm_bones, arm_muscles)}


# --- Как слои надеваются на сетку -------------------------------------------------------

class Arm:
    """Левая рука, выпрямленная в локте: угол вокруг кости, высота от локтя в сантиметрах таблиц, расстояние от кости."""

    def __init__(self, points):
        self.frame, self.ids = limbs.Straight(points), np.flatnonzero(limbs.ARM)
        at, self.cm = self.frame.at.copy(), self.frame.cm
        at[:, 0] -= np.tan(limbs.CARRY) * np.maximum(at[:, 2], 0)
        upper = np.linalg.norm(self.frame.elbow - limbs.joint(points, "upperarm_l")) / self.cm
        self.z = at[:, 2] * np.where(at[:, 2] < 0, BONES["arm"][0] / upper, BONES["arm"][1] / self.frame.fore)
        self.flat = at[:, :2]

    def outward(self, moves):
        """Насколько эти сдвиги точек уводят кожу от кости, в сантиметрах."""
        flat = np.einsum("nij,nj->ni", self.frame.turn, moves[self.ids] @ self.frame.axes.T)[:, :2] / self.cm
        return (flat * self.flat).sum(1) / np.maximum(np.hypot(*self.flat.T), 1e-6)

    def moved(self, out):
        """Сдвиг кожи от кости, в сантиметрах -> сдвиги всех точек, слева и справа."""
        return self.frame.back(np.c_[self.flat / np.maximum(np.hypot(*self.flat.T), 1e-6)[:, None] * out[:, None], np.zeros(len(out))])


class Leg(Arm):
    def __init__(self, points):
        self.frame, self.ids = limbs.Shank(points), np.flatnonzero(limbs.LEG)
        at, self.cm = self.frame.at, self.frame.cm
        upper, lower = (np.linalg.norm(limbs.joint(points, a) - limbs.joint(points, b)) / self.cm for a, b in (("thigh_l", "calf_l"), ("calf_l", "foot_l")))
        self.z = at[:, 2] * np.where(at[:, 2] < 0, BONES["leg"][0] / upper, BONES["leg"][1] / lower)
        self.flat = at[:, :2]


LIMB = {"arm": Arm, "leg": Leg}
# Какая доля рельефа костей и мышц лепится у обычного человека, у худого и у сильного.
SEEN = {"male": (0.45, 0.75), "female": (0.30, 0.35)}
# Насколько толще мышцы у сильного и сколько их уходит у худого.
GROW = {"arm": 0.34, "leg": 0.24}
WASTE = {"arm": 0.30, "leg": 0.30}


def place(limb, angle, z, share):
    """Где мы лепим руку и ногу: у туловища и на стопе всё остаётся как было."""
    if limb == "leg":
        return ramp(-40.0, -33.5, z) * (1 - ramp(36.5, 41.0, z))
    # У подмышки рука переходит в туловище: там лепим только наружную сторону.
    inner = ramp(80, 120, angle) * (1 - ramp(250, 290, angle))
    return ramp(-31.0, -20.5, z) * (1 - inner * (1 - ramp(-18.0, -12.0, z))) * (1 - ramp(24.0, 27.0, z)) * ramp(0.55, 0.95, share)


def under(neutral):
    """Толщина жира на руках и ногах у обычных мужчины и женщины, в сантиметрах, и доля рельефа, для всех точек MakeHuman."""
    out = np.zeros((len(neutral), 3))
    for limb in ("arm", "leg"):
        tube = LIMB[limb](neutral)
        angle = np.degrees(np.arctan2(tube.flat[:, 1], tube.flat[:, 0])) % 360
        now = np.stack([*(thickness(FAT, limb, sex, angle, tube.z) for sex in ("male", "female")), place(limb, angle, tube.z, trunk._arms[tube.ids])], 1)
        for ids in (tube.ids, limbs.mh.mirror()[tube.ids]):
            out[ids] = np.where(now[:, 2:] > out[ids, 2:], now, out[ids])
    return out


def maps():
    """Мелкая часть рельефа для шейдера, как в anatomy.py: сначала рука, потом нога. По краям столбец с другой стороны."""
    out = []
    for limb in ("arm", "leg"):
        sheets = [np.clip(np.rint(128 + (s.h - s.coarse()) / anatomy.FULL * 127), 0, 255).astype(np.uint8) for s in (make() for make in RELIEF[limb])]
        out.append(np.pad(np.stack(sheets), ((0, 0), (0, 0), (1, 1)), mode="wrap"))
    return out


def dressed(points, neutral, sex, old, thin, strong, fat):
    """Лепит руки и ноги взрослого. Возвращает добавку к обычному телу и новые формы «худой», «сильный», «полный»."""
    body = np.zeros(len(points), bool)
    body[trunk.BODY[trunk.BODY < 13380]] = True
    usual, new_thin, new_strong, new_fat, on = (np.zeros_like(points) for _ in range(5))
    for limb in ("arm", "leg"):
        tube = LIMB[limb](points)
        angle, z, far = np.degrees(np.arctan2(tube.flat[:, 1], tube.flat[:, 0])) % 360, tube.z, np.hypot(*tube.flat.T)
        share = place(limb, angle, z, trunk._arms[tube.ids])
        muscle, padding = (thickness(layer, limb, sex, angle, z) for layer in (MUSCLE, FAT))
        bones, muscles = (s.at(s.coarse(), angle, z) for s in (make() for make in RELIEF[limb]))
        b, m = SEEN[sex]
        relief = b * bones + m * muscles
        want = skin(limb, sex, angle, z) + relief - (0.16 * muscle + 0.10 * padding if old else 0)
        if limb == "arm":                                 # ниже локтя сечения уже человеческие, там только рельеф
            own = 1 - ramp(-9.0, -5.0, z)
            want = far + (want - far) * own + relief * (1 - own) * (0.6 if old else 1.0)
        # Выше полутора сантиметров не двигаем: такие скачки бывают только у складок подмышки и паха.
        change = np.clip(want - far, -2.6, 1.8)
        lean = -(1.16 * padding + WASTE[limb] * muscle) + (1.2 - b) * bones + (0.70 - m) * muscles
        power = GROW[limb] * muscle - 0.12 * padding + 0.9 * muscles
        if limb == "arm":
            # Дельта у сильных круглее сбоку, но не шаром: плечо человека труда, а не культуриста («сильный выступ плеч», владелец, 29.12).
            # К локтю она сходит плавно, а рельеф у самого плеча мягче.
            power = power - 0.45 * muscles * (1 - ramp(-21.0, -11.0, z)) + (0.12 if sex == "female" else 0.18) * np.exp(-(((angle + 180) % 360 - 180) / 60) ** 2 - ((z + 17) / 8.0) ** 2)
            # Сзади и у подмышки над серединой плеча остаётся форма MakeHuman, а там трицепс стоял шаром и обрывался уступом. Дальше нашей
            # толщины мышц он больше не выпирает (30.12).
            spare = np.maximum(tube.outward(strong) - np.maximum(power, 0) - 0.12, 0)
            strong = strong - tube.moved(spare * ramp(-29.0, -23.0, z) * ramp(0.35, 0.85, trunk._arms[tube.ids]))
        if limb == "leg":
            # Ляжки по обмерам: у полных MakeHuman недодаёт до пяти сантиметров обхвата, у худых забирал три лишних. Снаружи не
            # добавляем: там линию бёдер ведёт trunk.hip_line.
            thigh = np.interp(z, [-36, -30, -14, -6, 0], [0.8, 1, 1, 0.45, 0]) * (1 - 0.75 * np.maximum(np.cos(np.radians(angle)), 0))
            lean = lean * (1 - 0.28 * np.interp(z, [-36, -30, -14, -4], [0.8, 1, 1, 0]))
            new_fat += tube.moved((0.75 if sex == "female" else 0.40) * thigh * share)
        for target, value in ((usual, change), (new_thin, lean), (new_strong, power)):
            target += tube.moved(value * share)
        ids, right = tube.ids, limbs.mh.mirror()[tube.ids]
        on[ids, 0] = np.maximum(on[ids, 0], share)
        on[right, 0] = np.maximum(on[right, 0], share)
    on = on[:, :1]
    usual, new_thin, new_strong, new_fat = (trunk.spread(neutral, f, body) for f in (usual, new_thin, new_strong, new_fat))
    on = trunk.spread(neutral, np.repeat(on, 3, 1), body)[:, :1]
    # Полные, кроме ляжек, остаются такими же, какими были: их владелец уже одобрил.
    return usual, thin * (1 - on) + new_thin, strong * (1 - on) + new_strong, fat - usual + new_fat

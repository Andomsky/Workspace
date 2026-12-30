"""Свои ползунки лица, ушей и шеи: что именно и на сколько миллиметров двигает каждый.

Раньше их делали регулировки MakeHuman. Они лепились под чужую голову, тянули за собой соседние части и вместе ломали лицо.
Здесь каждый ползунок это несколько простых движений: сдвинуть, растянуть, повернуть, провести бороздку, утолстить щёку. У
движения есть место на нейтральной голове, мягкая область вокруг него и размер в миллиметрах живого человека. Размер на краю
ползунка это два-три обычных отклонения (Фаркаш, ANSUR II), поэтому один ползунок лицо не уродует.
"""
import numpy as np
from scipy.spatial import cKDTree

import face
import hands
import makehuman as mh
from trunk import BODY, ramp

MM = face.BIG / 108                                      # миллиметр живого человека в единицах нейтральной головы
MIRROR = np.array([-1, 1, 1])
EYE = np.array([0.291, 7.392, 1.25])                     # середина левой глазной щели
NOSE = np.array([0, 7.02, 1.47])


class Head:
    """Нейтральная голова и всё, что на ней лежит."""

    def __init__(self, neutral):
        self.p = neutral
        self.flesh = face.Flesh(neutral)
        self.balls = [np.unique(mh.quads(name)) for name in ("helper-l-eye", "helper-r-eye")]
        ears = mh.uv_mask("ears")
        self.ears = [np.flatnonzero((ears[:13380] > 0.5) & (np.sign(neutral[:13380, 0]) == side)) for side in (1, -1)]
        # Насколько точка принадлежит уху: само ухо целиком, а кожа вокруг него тянется следом.
        self.ear = [np.exp(-(cKDTree(neutral[ids]).query(neutral)[0] / 0.07) ** 2) for ids in self.ears]

        bones, table = hands.rig()
        self.order, self.table = [b[0] for b in bones], table
        self.joints = {name: (neutral[list(head)].mean(0), neutral[list(tail)].mean(0)) for name, _, head, tail in bones}
        # У выкройки одежды весов нет, берём у ближайшей кожи.
        skin = BODY[BODY < 13380]
        self.close = skin[cKDTree(neutral[skin]).query(neutral)[1]]
        self.arms = sum(self.weight(f"{name}_{side}") for name in ("upperarm", "lowerarm", "hand") for side in "lr")

    def weight(self, name):
        return self.table[self.close, self.order.index(name)]

    def bone(self, name, spread=True):
        """Концы кости и насколько каждая точка ей принадлежит. spread: вместе с соседними костями той же руки или ноги."""
        limb, side = name.split("_")[0], name[-1]
        family = {"upperarm": ("upperarm", "lowerarm"), "lowerarm": ("upperarm", "lowerarm", "hand"), "thigh": ("thigh", "calf"), "calf": ("thigh", "calf", "foot")}
        near = sum(self.weight(f"{n}_{side}") for n in family[limb]) if spread else self.weight(name)
        return *self.joints[name], np.minimum(near, 1)

    def left(self, make):
        """Движение левой половины лица и такое же, отражённое, правой."""
        return make(self.p) + make(self.p * MIRROR) * MIRROR


def ball(p, at, wide, sharp=2):
    """Мягкая область: единица в середине, ноль за краем. Чем больше sharp, тем шире ровная середина."""
    return np.exp(-(((p - at) / wide) ** 2).sum(1) ** (sharp / 2))


def spin(axis, degrees):
    a = np.radians(degrees)
    c, s = np.cos(a), np.sin(a)
    return {"x": np.array([[1, 0, 0], [0, c, -s], [0, s, c]]), "y": np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]]), "z": np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])}[axis]


# --- Движения. Каждое возвращает функцию от головы, а она сдвиги всех точек. --------------

def push(at, wide, move, sharp=2):
    """Сдвинуть место слева и справа. move в миллиметрах: наружу, вверх, вперёд."""
    return lambda h: h.left(lambda p: ball(p, at, wide, sharp)[:, None] * np.array(move) * MM)


def middle(at, wide, move, sharp=2):
    """То же для места на середине лица."""
    return lambda h: ball(h.p, at, wide, sharp)[:, None] * np.array(move) * MM


def grow(at, wide, k, sharp=4, about=None, side=True):
    """Растянуть место вокруг его середины: k по трём осям, 0,1 это на десятую часть."""
    centre = np.array(at if about is None else about)
    make = lambda p: ball(p, at, wide, sharp)[:, None] * (p - centre) * np.array(k)
    return lambda h: h.left(make) if side else make(h.p)


def turn(at, wide, axis, degrees, about=None, sharp=4, side=True):
    """Повернуть место вокруг оси x (кивок), y (поворот) или z (наклон в плоскости лица)."""
    centre, r = np.array(at if about is None else about), spin(axis, degrees) - np.eye(3)
    make = lambda p: ball(p, at, wide, sharp)[:, None] * ((p - centre) @ r.T)
    return lambda h: h.left(make) if side else make(h.p)


def line(spots, wide, move):
    """Бороздка или валик вдоль ломаной слева и справа. wide: полуширина."""
    a, d = np.array(spots[:-1], float), np.diff(np.array(spots, float), axis=0)

    def make(p):
        t = np.clip(((p[:, None] - a) * d).sum(2) / (d * d).sum(1), 0, 1)
        far = np.linalg.norm(p[:, None] - a - t[..., None] * d, axis=2).min(1)
        ends = np.clip(np.minimum(np.linalg.norm(p - spots[0], axis=1), np.linalg.norm(p - spots[-1], axis=1)) / (1.5 * wide) + 0.4, 0, 1)
        return (np.exp(-(far / wide) ** 2) * ends)[:, None] * np.array(move) * MM
    return lambda h: h.left(make)


def tissue(**layer):
    """Утолстить мягкие ткани: места из face.PLACES, пробелы вместо подчёркиваний, миллиметры."""
    return lambda h: h.flesh.grow({k.replace("_", " "): v for k, v in layer.items()}, 1.0)


def levels(heights, values, back=(0.30, 0.75), side=0.0):
    """Сдвиг по высоте: на каждой высоте свой, в миллиметрах вверх. back: к уху он сходит на нет на этой глубине."""
    def make(h):
        y, z = h.p[:, 1], h.p[:, 2]
        out = np.zeros_like(h.p)
        out[:, 1] = np.interp(y, heights, values) * (side + (1 - side) * ramp(*back, z)) * MM
        return out
    return make


def widths(heights, values, deep=None):
    """Ширина по высоте: на какую долю шире или уже голова на каждой высоте. deep: только на этой глубине (от, до)."""
    def make(h):
        out = np.zeros_like(h.p)
        out[:, 0] = h.p[:, 0] * np.interp(h.p[:, 1], heights, values) * (ramp(*deep, h.p[:, 2]) if deep else 1)
        return out
    return make


def ears(change):
    """Движение уха. change(p, корень) возвращает сдвиги точек левого уха."""
    def make(h):
        out = np.zeros_like(h.p)
        for near, side in zip(h.ear, (1, -1)):
            p = h.p * [side, 1, 1]
            out += near[:, None] * change(p, np.array([0.655, 7.13, 0.57])) * [side, 1, 1]
        return out
    return make


def one(side, make):
    """Движение только с одной стороны лица: 1 слева, -1 справа."""
    def moved(h):
        p = h.p * [side, 1, 1]
        return make(p) * [side, 1, 1]
    return moved


def eye(move=(0, 0, 0), size=0.0, side=None):
    """Глаз целиком, вместе с яблоком: сдвиг в миллиметрах и размер. side: только левый (1) или правый (-1)."""
    def moved(h):
        change = lambda p: np.array(move) * MM + (p - EYE) * size
        make = lambda p: ball(p, EYE, (0.225, 0.155, 0.34), 4)[:, None] * change(p)
        out = h.left(make) if side is None else one(side, make)(h)
        for ids, own in zip(h.balls, (1, -1)):
            out[ids] = change(h.p[ids] * [own, 1, 1]) * [own, 1, 1] if side in (None, own) else 0
        return out
    moved.eyes = True
    return moved


def lids(*moves):
    """Веки: яблоко под ними стоит на месте."""
    return [push(at, wide, move, sharp) for at, wide, move, sharp in moves]


def raise_brow(side):
    """Одна бровь выше другой."""
    lift = lambda mm: lambda p: ball(p, (0.27, 7.60, 1.36), (0.24, 0.08, 0.24))[:, None] * np.array([0, mm, 0]) * MM
    return [one(side, lift(3.6)), one(-side, lift(-2.0))]


def narrow_eye(side):
    return one(side, lambda p: ball(p, EYE, (0.205, 0.095, 0.34), 4)[:, None] * (p - EYE) * [0, -0.26, 0])


def tilt_mouth(side):
    """Уголок рта с этой стороны выше, с другой ниже."""
    corner = lambda x, y: lambda p: ball(p, (0.24, 6.73, 1.38), (0.20, 0.11, 0.24))[:, None] * np.array([x, y, 0]) * MM
    return [one(side, corner(0.7, 3.0)), one(-side, corner(-0.5, -1.8))]


def full_cheek(side):
    return one(side, lambda p: ball(p, (0.50, 6.88, 1.00), (0.20, 0.24, 0.32))[:, None] * np.array([3.2, 0, 2.0]) * MM)


def _one_ear(side, k):
    """Одно ухо крупнее или мельче другого."""
    def make(h):
        return h.ear[0 if side > 0 else 1][:, None] * (h.p - np.array([side * 0.655, 7.13, 0.57])) * k
    return make


def limb(name, k):
    """Рука или нога толще или тоньше вокруг своей кости. Сустав остаётся прежним."""
    def make(h):
        out = np.zeros_like(h.p)
        for side in "lr":
            a, b, near = h.bone(f"{name}_{side}")
            t = (h.p - a) @ (b - a) / ((b - a) @ (b - a))
            axis = a + np.clip(t, 0, 1)[:, None] * (b - a)
            out += (h.p - axis) * (k * near * np.interp(t, [-0.05, 0.25, 0.70, 1.02], [0, 1, 1, 0]))[:, None]
        return out
    return make


INNER, OUTER = (0.153, 7.362, 1.314), (0.428, 7.385, 1.269)
FOLD = [(0.18, 7.445, 1.33), (0.29, 7.478, 1.304), (0.41, 7.445, 1.25)]
JAW_DOWN = [5.75, 6.05, 6.31, 6.70, 7.40]                # от шеи до переносицы: подбородок едет целиком, выше сдвиг тает


def nose_down(mm):
    """Кончик и основание носа вниз на mm, рот и подбородок уступают на две пятых."""
    column = lambda h: np.exp(-(h.p[:, 0] / 0.235) ** 4) * ramp(1.12, 1.30, h.p[:, 2])
    nose, rest = levels([6.72, 6.88, 6.95, 7.40], [-0.4 * mm, -mm, -mm, 0], (0.9, 1.1)), levels(JAW_DOWN, [0, -0.3 * mm, -0.4 * mm, -0.4 * mm, 0])
    return lambda h: nose(h) * (w := column(h) * ramp(6.72, 6.86, h.p[:, 1]))[:, None] + rest(h) * (1 - w)[:, None]


def malar(up):
    """Самое выпуклое место скулы выше или ниже."""
    return [push((0.44, 7.10 + 0.075 * np.sign(up), 1.12), (0.17, 0.10, 0.22), (0.8, 0, 2.6)), push((0.44, 7.10 - 0.085 * np.sign(up), 1.12), (0.17, 0.10, 0.22), (-0.8, 0, -2.6)),
            push((0.44, 7.08, 1.10), (0.20, 0.17, 0.25), (0, 1.6 * np.sign(up), 0))]


def laugh(mm):
    return [line([(0.205, 6.99, 1.335), (0.265, 6.89, 1.315), (0.315, 6.76, 1.27)], 0.030, (0.2 * mm, 0, -mm)), line([(0.265, 7.00, 1.29), (0.33, 6.89, 1.25), (0.375, 6.77, 1.19)], 0.055, (0, 0, 0.55 * mm))]


def bags(mm):
    return [push((0.285, 7.262, 1.285), (0.125, 0.038, 0.12), (0, -0.25 * mm, mm)), push((0.27, 7.205, 1.25), (0.14, 0.030, 0.12), (0, 0, -0.4 * mm))]


def hood(mm):
    """Складка верхнего века опускается и нависает."""
    return [line(FOLD, 0.036, (0, -mm, 0.75 * mm)), push((0.30, 7.53, 1.32), (0.20, 0.05, 0.12), (0, -0.6 * mm, 0.3 * mm))]


# Ползунок: (движения к 0, движения к 100).
SHAPES = {
    # Череп и лицо.
    "face_length": ([levels(JAW_DOWN, [0, 7.5, 9.5, 6.0, 0])], [levels(JAW_DOWN, [0, -8, -10, -6.4, 0])]),
    "head_width": ([widths([6.0, 6.4, 7.1, 7.6], [0, -0.025, -0.045, -0.090])], [widths([6.0, 6.4, 7.1, 7.6], [0, 0.025, 0.045, 0.090])]),
    "head_depth": ([lambda h: _deep(h, 11)], [lambda h: _deep(h, -11)]),
    "head_back": ([middle((0, 7.55, -0.50), (0.60, 0.45, 0.50), (0, 0, 8.5))], [middle((0, 7.55, -0.50), (0.60, 0.45, 0.50), (0, 0, -8.5))]),
    "face_oval": ([push((0.50, 7.98, 1.00), (0.24, 0.24, 0.34), (6.0, 0.6, 0.6)), push((0.48, 6.53, 0.92), (0.22, 0.18, 0.34), (5.0, -2.2, 0.8))],
                  [push((0.50, 7.98, 1.00), (0.24, 0.24, 0.34), (-6.0, 0, 0)), push((0.48, 6.54, 0.92), (0.22, 0.20, 0.34), (-5.4, 2.2, 0))]),
    "face_triangle": ([widths([5.9, 6.3, 6.7, 7.1, 7.6, 8.2], [0, 0.085, 0.072, 0, -0.058, -0.070], (0.2, 0.7))], [widths([5.9, 6.3, 6.7, 7.1, 7.6, 8.2], [0, -0.095, -0.078, 0, 0.050, 0.062], (0.2, 0.7))]),
    "forehead_height": ([levels([7.60, 8.02], [0, -7.5], side=1)], [levels([7.60, 8.02], [0, 7.5], side=1)]),
    "forehead_slope": ([middle((0, 8.12, 1.10), (0.70, 0.42, 0.55), (0, 0, -7.0))], [middle((0, 8.12, 1.10), (0.70, 0.42, 0.55), (0, 0, 6.0))]),
    "forehead_bulge": ([middle((0, 7.86, 1.34), (0.48, 0.21, 0.40), (0, 0, -3.4))], [middle((0, 7.86, 1.34), (0.48, 0.21, 0.40), (0, 0.5, 4.0))]),
    "temples": ([push((0.63, 7.62, 0.94), (0.20, 0.25, 0.28), (-5.2, 0, -1.4))], [push((0.63, 7.62, 0.94), (0.20, 0.25, 0.28), (4.6, 0, 1.0))]),
    # Скуловая дуга, выступ скулы и впадина под ней. Плоские скулы это ровный бок лица от виска до челюсти.
    "cheekbones": ([push((0.70, 7.12, 0.80), (0.32, 0.40, 0.46), (-4.2, 0, 0)), push((0.45, 7.10, 1.12), (0.22, 0.18, 0.26), (-0.6, 0, -4.0)), push((0.50, 6.84, 1.00), (0.18, 0.18, 0.28), (1.2, 0, 1.2))],
                   [push((0.67, 7.13, 0.86), (0.23, 0.24, 0.38), (4.6, 0, 0)), push((0.45, 7.09, 1.12), (0.18, 0.15, 0.24), (1.6, 0.5, 3.6)), push((0.47, 6.84, 1.02), (0.17, 0.17, 0.26), (-2.4, 0, -2.2))]),
    "cheek_volume": ([tissue(buccal=-5.0, masseter=-1.8, jowl=-2.6, malar=-1.2, nasolabial=-2.0, infraorbital=-0.8)], [tissue(buccal=4.8, masseter=2.6, jowl=3.2, malar=1.8, nasolabial=2.2, infraorbital=1.0)]),
    "cheek_inner": ([tissue(nasolabial=-3.0, infraorbital=-2.6, malar=-0.8)], [tissue(nasolabial=3.0, infraorbital=2.6, malar=1.0)]),
    "cheek_height": (malar(-1), malar(1)),
    # Нижняя челюсть и подбородок.
    "jaw_width": ([push((0.56, 6.60, 0.70), (0.26, 0.24, 0.40), (-6.0, 1.0, 0))], [push((0.56, 6.58, 0.70), (0.26, 0.23, 0.40), (5.6, -0.8, 0))]),
    "jaw_drop": ([push((0.54, 6.52, 0.72), (0.24, 0.17, 0.32), (0, 7.0, 0))], [push((0.54, 6.52, 0.72), (0.24, 0.17, 0.32), (0.5, -6.0, 0))]),
    # Острый подбородок сужает весь низ лица плавно. Когда сужался один кончик, он торчал под челюстью отдельным выступом.
    "chin_shape": ([widths([6.12, 6.30, 6.42, 6.55, 6.70, 6.88], [0, -0.150, -0.135, -0.085, -0.032, 0], (0.55, 0.85)), middle((0, 6.34, 1.34), (0.20, 0.13, 0.20), (0, -1.0, 0.5))], [push((0.25, 6.38, 1.22), (0.17, 0.16, 0.26), (5.0, -1.4, 0.8))]),
    "chin_height": ([levels([5.80, 6.10, 6.31, 6.62], [0, 4.0, 5.0, 0], (0.45, 1.0))], [levels([5.80, 6.10, 6.31, 6.62], [0, -4.4, -5.5, 0], (0.45, 1.0))]),
    "chin_forward": ([middle((0, 6.40, 1.36), (0.36, 0.20, 0.42), (0, 0, -6.5))], [middle((0, 6.40, 1.36), (0.36, 0.20, 0.42), (0, 0, 6.0))]),
    "chin_cleft": ([], [middle((0, 6.43, 1.43), (0.030, 0.075, 0.10), (0, 0, -3.4)), push((0.075, 6.42, 1.42), (0.05, 0.08, 0.10), (0, 0, 1.0))]),
    "prognathism": ([lambda h: _under(h, -6.0)], [lambda h: _under(h, 6.0)]),
    # Глаза и веки.
    "eye_size": ([eye(size=-0.14)], [eye(size=0.13)]),
    "eye_spacing": ([eye((-3.2, 0, 0))], [eye((3.2, 0, 0))]),
    "eye_height": ([eye((0, -3.4, 0))], [eye((0, 3.4, 0))]),
    "eye_depth": ([eye((0, 0, -4.0))], [eye((0, 0, 3.4))]),
    "eye_tilt": ([turn(EYE, (0.215, 0.125, 0.34), "z", -7.5)], [turn(EYE, (0.215, 0.125, 0.34), "z", 7.5)]),
    "eye_open": ([grow(EYE, (0.205, 0.095, 0.34), (0, -0.24, 0))], [grow(EYE, (0.205, 0.095, 0.34), (0, 0.24, 0))]),
    "eye_bulge": ([push((0.29, 7.39, 1.28), (0.125, 0.09, 0.90), (0, 0, -2.0))], [push((0.29, 7.39, 1.28), (0.125, 0.09, 0.90), (0, 0, 2.8))]),
    "eyelid": ([line(FOLD, 0.036, (0, 1.6, -1.7)), push((0.29, 7.43, 1.31), (0.13, 0.025, 0.12), (0, 0.9, 0))], hood(2.9)),
    "lid_angle": ([push((0.19, 7.47, 1.32), (0.08, 0.05, 0.12), (0, 1.5, 0)), push((0.40, 7.47, 1.26), (0.09, 0.05, 0.12), (0, -1.9, 0.6))], [push((0.19, 7.47, 1.32), (0.08, 0.05, 0.12), (0, -1.6, 0.6)), push((0.40, 7.47, 1.26), (0.09, 0.05, 0.12), (0, 1.6, 0))]),
    "epicanthus": ([push(INNER, (0.055, 0.035, 0.08), (-1.3, -0.5, -0.4))], [push((0.158, 7.392, 1.325), (0.055, 0.035, 0.08), (0.6, -2.3, 1.3)), push(INNER, (0.045, 0.030, 0.08), (0.9, -0.5, 0.5))]),
    "eye_bags": ([], bags(2.7)),
    "eye_inner_corner": ([push(INNER, (0.075, 0.045, 0.10), (0, -1.8, 0))], [push(INNER, (0.075, 0.045, 0.10), (0, 1.8, 0))]),
    "eye_outer_corner": ([push(OUTER, (0.095, 0.055, 0.12), (0, -2.3, 0))], [push(OUTER, (0.095, 0.055, 0.12), (0, 2.3, 0))]),
    "eye_inner_open": (lids(((0.215, 7.425, 1.32), (0.065, 0.026, 0.10), (0, -1.5, 0), 2), ((0.215, 7.332, 1.30), (0.065, 0.024, 0.10), (0, 0.9, 0), 2)), lids(((0.215, 7.425, 1.32), (0.065, 0.026, 0.10), (0, 1.4, 0), 2), ((0.215, 7.332, 1.30), (0.065, 0.024, 0.10), (0, -0.9, 0), 2))),
    "eye_outer_open": (lids(((0.365, 7.428, 1.28), (0.065, 0.026, 0.10), (0, -1.5, 0), 2), ((0.365, 7.335, 1.27), (0.065, 0.024, 0.10), (0, 0.9, 0), 2)), lids(((0.365, 7.428, 1.28), (0.065, 0.026, 0.10), (0, 1.4, 0), 2), ((0.365, 7.335, 1.27), (0.065, 0.024, 0.10), (0, -0.9, 0), 2))),
    # Брови: двигается кожа, рисунок брови едет с ней.
    "brow_height": ([push((0.27, 7.60, 1.36), (0.26, 0.085, 0.24), (0, -4.2, 0))], [push((0.27, 7.60, 1.36), (0.26, 0.090, 0.24), (0, 4.6, 0))]),
    "brow_ridge": ([push((0.24, 7.60, 1.38), (0.24, 0.085, 0.22), (0, 0, -3.0)), middle((0, 7.60, 1.44), (0.14, 0.08, 0.2), (0, 0, -1.4))], [push((0.23, 7.60, 1.38), (0.23, 0.080, 0.22), (0, -0.6, 3.4)), middle((0, 7.60, 1.44), (0.14, 0.08, 0.2), (0, 0, 1.6))]),
    "brow_angle": ([push((0.13, 7.57, 1.42), (0.10, 0.070, 0.16), (0, 1.5, 0)), push((0.41, 7.58, 1.28), (0.13, 0.075, 0.18), (0, -1.5, 0))], [push((0.13, 7.57, 1.42), (0.10, 0.070, 0.16), (0, -1.5, 0)), push((0.41, 7.58, 1.28), (0.13, 0.075, 0.18), (0, 1.5, 0))]),
    # Нос.
    "nose_length": ([nose_down(-6.0)], [nose_down(6.5)]),
    "nose_width": ([grow((0, 7.00, 1.42), (0.27, 0.13, 0.22), (-0.23, 0, 0), side=False)], [grow((0, 7.00, 1.42), (0.27, 0.13, 0.22), (0.25, 0, 0), side=False)]),
    "nose_forward": ([middle((0, 7.12, 1.46), (0.19, 0.27, 0.22), (0, 0, -3.6), 3)], [middle((0, 7.12, 1.46), (0.19, 0.27, 0.22), (0, 0, 3.0), 3)]),
    "nose_depth": ([grow((0, 7.06, 1.50), (0.20, 0.24, 0.24), (0, 0, -0.20), about=(0, 7.06, 1.33), side=False)], [grow((0, 7.06, 1.50), (0.20, 0.24, 0.24), (0, 0, 0.18), about=(0, 7.06, 1.33), side=False)]),
    "nose_height": ([middle((0, 7.03, 1.46), (0.23, 0.17, 0.24), (0, -3.6, 0), 3)], [middle((0, 7.03, 1.46), (0.23, 0.17, 0.24), (0, 3.6, 0), 3)]),
    "nose_volume": ([grow(NOSE, (0.25, 0.14, 0.24), (-0.11, -0.10, -0.10), side=False)], [grow(NOSE, (0.25, 0.14, 0.24), (0.13, 0.11, 0.11), side=False)]),
    "nose_bridge": ([middle((0, 7.22, 1.47), (0.10, 0.095, 0.18), (0, 0, -3.6))], [middle((0, 7.25, 1.45), (0.10, 0.085, 0.18), (0, 0, 3.6))]),
    "nose_greek": ([middle((0, 7.41, 1.42), (0.13, 0.10, 0.18), (0, 0, -4.2))], [middle((0, 7.40, 1.42), (0.12, 0.12, 0.18), (0, 0, 5.2))]),
    "nose_bridge_width": ([push((0.09, 7.24, 1.41), (0.065, 0.16, 0.10), (-2.0, 0, 0))], [push((0.09, 7.24, 1.41), (0.070, 0.16, 0.10), (2.4, 0, 0.3))]),
    "nose_tip": ([turn((0, 7.00, 1.52), (0.19, 0.11, 0.19), "x", 12, about=(0, 7.08, 1.40), side=False)], [turn((0, 7.00, 1.52), (0.19, 0.11, 0.19), "x", -13, about=(0, 7.08, 1.40), side=False)]),
    "nose_tip_width": ([push((0.085, 7.03, 1.55), (0.060, 0.070, 0.10), (-2.0, 0, 0))], [push((0.085, 7.03, 1.55), (0.065, 0.075, 0.10), (2.8, 0, 0))]),
    "nose_pinch": ([push((0.135, 7.07, 1.46), (0.05, 0.06, 0.08), (1.4, 0, 0.3))], [push((0.135, 7.07, 1.46), (0.05, 0.06, 0.08), (-2.0, 0, -0.4))]),
    "nostrils": ([push((0.13, 6.955, 1.42), (0.075, 0.05, 0.09), (-1.7, 0, 0))], [push((0.13, 6.955, 1.42), (0.080, 0.05, 0.09), (2.0, 0, 0))]),
    "nostril_flare": ([push((0.19, 7.02, 1.385), (0.055, 0.065, 0.085), (-1.8, 0, -0.4))], [push((0.19, 7.02, 1.385), (0.060, 0.070, 0.085), (2.4, 0, 0.5))]),
    "nostril_angle": ([push((0.165, 6.975, 1.41), (0.070, 0.060, 0.095), (0, -1.9, 0))], [push((0.165, 6.975, 1.41), (0.070, 0.060, 0.095), (0, 1.9, 0))]),
    "septum": ([middle((0, 6.955, 1.525), (0.045, 0.045, 0.09), (0, -2.4, 0.4))], [middle((0, 6.955, 1.525), (0.045, 0.045, 0.09), (0, 2.0, 0))]),
    # Рот. Сами губы лепит engine/src/lips.rs.
    "mouth_width": ([grow((0, 6.73, 1.42), (0.46, 0.15, 0.40), (-0.135, 0, 0), side=False)], [grow((0, 6.73, 1.42), (0.46, 0.15, 0.40), (0.145, 0, 0), side=False)]),
    "mouth_height": ([middle((0, 6.73, 1.42), (0.42, 0.145, 0.40), (0, -3.2, 0), 3)], [middle((0, 6.73, 1.42), (0.42, 0.145, 0.40), (0, 3.2, 0), 3)]),
    "mouth_forward": ([middle((0, 6.74, 1.46), (0.34, 0.19, 0.34), (0, 0, -3.6))], [middle((0, 6.74, 1.46), (0.34, 0.19, 0.34), (0, 0, 3.8))]),
    "philtrum": ([middle((0, 6.868, 1.50), (0.045, 0.045, 0.08), (0, 0, 1.0)), push((0.055, 6.865, 1.495), (0.028, 0.045, 0.08), (0, 0, -0.9))], [middle((0, 6.868, 1.50), (0.026, 0.045, 0.08), (0, 0, -1.7)), push((0.052, 6.865, 1.495), (0.026, 0.045, 0.08), (0, 0, 1.3))]),
    "laugh_lines": ([], laugh(2.6)),
    "dimples": ([], [push((0.345, 6.735, 1.25), (0.040, 0.050, 0.10), (-0.6, 0, -3.4))]),
    # Уши.
    "ear_size": ([ears(lambda p, root: (p - root) * -0.15)], [ears(lambda p, root: (p - root) * 0.17)]),
    "ear_out": ([ears(lambda p, root: _out(p, root, 9))], [ears(lambda p, root: _out(p, root, -24))]),
    "ear_tilt": ([ears(lambda p, root: _nod(p, root, -11))], [ears(lambda p, root: _nod(p, root, 11))]),
    "ear_lobe": ([ears(lambda p, root: ball(p, (0.69, 6.94, 0.52), (0.14, 0.09, 0.14))[:, None] * np.array([0, 4.5, 0]) * MM)], [ears(lambda p, root: ball(p, (0.69, 6.94, 0.52), (0.14, 0.09, 0.14))[:, None] * np.array([0.8, -5.5, 0.5]) * MM)]),
    "ear_pointed": ([ears(lambda p, root: ball(p, (0.77, 7.44, 0.40), (0.12, 0.07, 0.14))[:, None] * np.array([0, -2.5, 0]) * MM)], [ears(lambda p, root: ball(p, (0.78, 7.44, 0.36), (0.14, 0.09, 0.11))[:, None] * np.array([2.0, 11.0, -5.0]) * MM)]),
    # Слуховой проход закреплён в черепе, поэтому ухо почти не двигается.
    "ear_height": ([ears(lambda p, root: np.array([0, -4.0, 0]) * MM)], [ears(lambda p, root: np.array([0, 4.0, 0]) * MM)]),
    "ear_position": ([ears(lambda p, root: np.array([0, 0, -3.6]) * MM)], [ears(lambda p, root: np.array([0, 0, 3.6]) * MM)]),
    # Шея и посадка головы.
    "neck_width": ([lambda h: _neck(h, -0.10)], [lambda h: _neck(h, 0.12)]),
    "neck_forward": ([lambda h: _neck_shift(h, -8.0)], [lambda h: _neck_shift(h, 7.0)]),
    "nape": ([middle((0, 6.05, -0.35), (0.42, 0.38, 0.42), (0, 0, 6.0))], [middle((0, 6.05, -0.35), (0.42, 0.38, 0.42), (0, 0, -7.5))]),
    "head_forward": ([lambda h: _head_shift(h, -8.0)], [lambda h: _head_shift(h, 7.0)]),
    # Асимметрия. Стороны считаем от самого человека: ниже середины правая, выше левая.
    "asym_brows": (raise_brow(-1), raise_brow(1)),
    "asym_eyes": ([eye((0, 2.0, 0), side=-1), eye((0, -1.7, 0), side=1)], [eye((0, 2.0, 0), side=1), eye((0, -1.7, 0), side=-1)]),
    "asym_eye_size": ([narrow_eye(1)], [narrow_eye(-1)]),
    "asym_nose": ([middle((0, 7.05, 1.52), (0.21, 0.20, 0.24), (-4.8, 0, 0))], [middle((0, 7.05, 1.52), (0.21, 0.20, 0.24), (4.8, 0, 0))]),
    "asym_mouth": (tilt_mouth(1), tilt_mouth(-1)),
    "asym_jaw": ([lambda h: _chin_aside(h, -6.0)], [lambda h: _chin_aside(h, 6.0)]),
    "asym_cheeks": ([full_cheek(-1)], [full_cheek(1)]),
    "asym_ears": ([_one_ear(-1, 0.14), _one_ear(1, -0.09)], [_one_ear(1, 0.14), _one_ear(-1, -0.09)]),

    # Старение: силу задаёт возраст и правила из core/src/aging.rs, а не сам ползунок. Ткани усыхают, глазницы шире, верхняя
    # челюсть отступает, рот западает, хрящ носа и ушей чуть растёт.
    "skin_aging": ([], [
        tissue(buccal=-5.0, temple=-4.6, infraorbital=-2.6, malar=-0.9, nasolabial=-1.8, masseter=-2.0, lower_lid=-1.2, upper_lid=-1.2, side_forehead=-0.8, jowl=-0.6,
               neck_side=-3.2, throat=-1.8, jaw_and_neck=-2.2, neck_low=-3.0, neck_front=-1.2),
        eye((0, 0, -2.2)), middle((0, 6.75, 1.46), (0.30, 0.17, 0.32), (0, 0, -3.2)), middle((0, 6.41, 1.38), (0.24, 0.14, 0.30), (0, 0.8, 2.2)),
        nose_down(1.4), turn((0, 7.00, 1.52), (0.19, 0.11, 0.19), "x", 3, about=(0, 7.08, 1.40), side=False), ears(lambda p, root: (p - root) * 0.05),
        push((0.44, 6.86, 1.02), (0.13, 0.17, 0.25), (-5.0, 0, -4.2)),                       # яма под скулой
        push((0.38, 6.44, 1.02), (0.13, 0.13, 0.17), (0.8, -5.5, 0)),                        # брыли ниже
        push((0.11, 6.02, 0.80), (0.055, 0.30, 0.16), (0, -3.0, 7.0)), middle((0, 6.02, 0.80), (0.060, 0.28, 0.16), (0, 0, -5.0)),    # тяжи на шее и впадина между ними
        lambda h: _shoulders(h, -8.0), limb("upperarm", -0.055), limb("lowerarm", -0.030), limb("thigh", -0.045), limb("calf", -0.045), lambda h: _fingers(h, 0, -0.07),
    ]),
    # Обвисание: щёки, брыли, подбородок, шея, мочки. Грудь держится на клетке: мягкое чуть сползает и круглится внизу, а верх над
    # ним становится площе. Насколько, решает толщина жира на ней (engine/src/shape.rs, grow_old): у худых сползать нечему.
    "age_sag": ([], [
        push((0.46, 6.95, 1.08), (0.22, 0.22, 0.32), (0, -5.5, 0.4)), tissue(malar=-1.2, infraorbital=-1.6, under_chin=3.0, throat=2.0, under_jaw=1.6),
        push((0.39, 6.55, 1.04), (0.16, 0.17, 0.20), (1.8, -9.5, 1.4)), push((0.54, 6.52, 0.74), (0.16, 0.15, 0.18), (-1.5, 2.0, 0)), push((0.30, 6.95, 1.20), (0.16, 0.18, 0.25), (1.0, -4.5, 2.0)),
        middle((0, 6.19, 0.88), (0.22, 0.17, 0.26), (0, -7.0, 2.0)), push((0.16, 5.98, 0.78), (0.09, 0.26, 0.16), (0, -1.5, 1.8)),
        ears(lambda p, root: ball(p, (0.69, 6.94, 0.52), (0.14, 0.09, 0.14))[:, None] * np.array([0, -1.0, 0]) * MM),
        push((0.82, 3.84, 1.10), (0.44, 0.30, 0.70), (1.0, -8.8, 4.6)), push((0.76, 4.55, 0.95), (0.50, 0.36, 0.50), (0, 0, -5.2)), middle((0, 0.55, 1.10), (1.00, 0.55, 0.80), (0, -20.0, 11.0)),
    ]),
    # Усталость: мешки, нависшие веки, опущенные уголки глаз и брови, складки от носа ко рту.
    "age_droop": ([], bags(3.4) + hood(3.2) + laugh(2.4) + [push(OUTER, (0.095, 0.055, 0.12), (0, -1.6, 0)), push((0.32, 7.60, 1.33), (0.24, 0.085, 0.24), (0, -2.4, 0))]),

    # Жир по местам. Сам он ложится по маскам fat_places, здесь только то, чего простым «больше или меньше» не показать.
    "belly": ([], [middle((0, 2.00, 1.20), (1.30, 1.45, 1.50), (0, 8, 104)), middle((0, 0.25, 1.10), (1.15, 0.80, 1.20), (0, -27, 50)), push((0.95, 1.70, 0.75), (0.70, 1.30, 0.80), (31, 0, 12.5))]),   # твёрдый круглый живот без складки внизу
    "sides": ([], [push((1.20, 1.72, 0.10), (0.62, 0.62, 1.10), (11, -4, -3))]),
    "thighs": ([limb("thigh", -0.035)], [limb("thigh", 0.05), push((1.18, -0.75, 0.05), (0.45, 0.75, 0.70), (10, 0, 0))]),
    # Самое выпуклое место ягодиц на уровне лобка, а не под поясницей.
    "buttocks": ([push((0.62, 0.25, -0.80), (0.50, 0.55, 0.55), (0, 2, 13))], [push((0.62, 0.18, -0.80), (0.54, 0.60, 0.62), (5, -3, -24))]),
    "limbs": ([limb("calf", -0.035)], [limb("calf", 0.075), limb("upperarm", 0.08), limb("lowerarm", 0.05)]),
    "face_fat": ([], [tissue(under_chin=1.5, throat=2.5, under_jaw=4.0, jowl=2.5, masseter=1.6, buccal=1.2)]),
    "finger_length": ([lambda h: _fingers(h, -0.10, 0)], [lambda h: _fingers(h, 0.10, 0)]),
    "finger_width": ([lambda h: _fingers(h, 0, -0.11)], [lambda h: _fingers(h, 0, 0.13)]),
}



# --- Движения, которым мало одной области --------------------------------------------------

def _deep(h, mm):
    """Глубина черепа: затылок назад, лоб чуть вперёд, лицо на месте."""
    y, z = h.p[:, 1], h.p[:, 2]
    return np.stack([np.zeros(len(y)), np.zeros(len(y)), mm * MM * (ramp(0.55, -0.45, z) * ramp(6.35, 7.05, y) - 0.22 * ramp(0.7, 1.2, z) * ramp(7.65, 7.95, y))], 1)


def _under(h, mm):
    """Нижняя челюсть вместе с нижней губой вперёд или назад."""
    y, z = h.p[:, 1], h.p[:, 2]
    out = np.zeros_like(h.p)
    out[:, 2] = mm * MM * ramp(6.80, 6.62, y) * ramp(5.95, 6.30, y) * ramp(0.50, 1.15, z)
    return out


def _out(p, root, degrees):
    """Ухо отходит от головы, как дверь на петлях."""
    return (p - root) @ (spin("y", degrees) - np.eye(3)).T


def _nod(p, root, degrees):
    return (p - [root[0], 7.16, 0.48]) @ (spin("x", degrees) - np.eye(3)).T


def _column(h):
    """Насколько точка принадлежит шее: от ключиц до челюсти."""
    x, y, z = np.abs(h.p[:, 0]), h.p[:, 1], h.p[:, 2]
    top = np.interp(z, [-0.3, 0.3, 0.9], [6.70, 6.32, 6.08])      # выше уже челюсть
    # Толще становится сама шея, а не верх плеч: иначе толстая шея задирала трапеции.
    return ramp(5.30, 5.75, y) * (1 - ramp(top - 0.10, top + 0.22, y)) * (1 - ramp(0.62, 1.00, x))


def _neck(h, k):
    out = np.zeros_like(h.p)
    out[:, 0], out[:, 2] = h.p[:, 0] * k, (h.p[:, 2] - 0.22) * k * 0.8
    return out * _column(h)[:, None]


def _neck_shift(h, mm):
    y = h.p[:, 1]
    out = np.zeros_like(h.p)
    out[:, 2] = mm * MM * np.interp(y, [5.25, 5.95, 6.55], [0, 1, 0]) * (1 - ramp(0.95, 1.40, np.abs(h.p[:, 0])))
    return out


def _head_shift(h, mm):
    out = np.zeros_like(h.p)
    out[:, 2] = mm * MM * ramp(5.45, 6.55, h.p[:, 1]) * np.maximum(1 - ramp(0.95, 1.40, np.abs(h.p[:, 0])), ramp(6.2, 6.6, h.p[:, 1]))
    return out


def _shoulders(h, mm):
    """Плечи уже или шире вместе с руками."""
    out = np.zeros_like(h.p)
    out[:, 0] = np.sign(h.p[:, 0]) * mm * MM * ramp(0.75, 1.85, np.abs(h.p[:, 0])) * np.maximum(ramp(4.1, 5.0, h.p[:, 1]), h.arms)
    return out


def _fingers(h, longer, thicker):
    """Пальцы длиннее и толще: каждая фаланга тянется вдоль себя, и следующие едут за ней."""
    out = np.zeros_like(h.p)
    for side in "lr":
        for finger in ("thumb", "index", "middle", "ring", "pinky"):
            gone = np.zeros(3)
            for k in (1, 2, 3):
                a, b, near = h.bone(f"{finger}_0{k}_{side}", spread=False)
                t = (h.p - a) @ (b - a) / ((b - a) @ (b - a))
                along = np.clip(t, 0, 1 if k < 3 else 1.6)[:, None] * (b - a)
                out += near[:, None] * (gone + along * longer + (h.p - a - t[:, None] * (b - a)) * thicker * np.interp(t, [-0.2, 0.3], [0, 1])[:, None])
                gone = gone + (b - a) * longer
    return out


def _chin_aside(h, mm):
    y, z = h.p[:, 1], h.p[:, 2]
    out = np.zeros_like(h.p)
    out[:, 0] = mm * MM * ramp(6.88, 6.45, y) * ramp(5.95, 6.25, y) * ramp(0.25, 0.95, z)
    return out


# Главные черты слегка утрированы: владелец просил, чтобы лица было легко различать, а пять ступеней ползунка видно на глаз. Даже
# так край ползунка не дальше трёх обычных отклонений у живых людей (limits.py).
BOLD = {"face_length": 1.40, "forehead_height": 1.60, "jaw_width": 1.35, "cheekbones": 1.35, "chin_shape": 1.25, "chin_forward": 1.40, "nose_length": 1.30, "nose_bridge": 1.20,
        "nose_tip": 1.15, "mouth_width": 1.30, "eye_spacing": 1.25, "eye_size": 1.30, "eye_height": 1.30, "eyelid": 1.15, "mouth_height": 1.25, "nose_forward": 1.35, "nose_height": 1.25}
_cache = {}


def slider(neutral, key):
    """Смещения всех точек на концах ползунка: при 0 и при 100. None, если с этой стороны ничего нет."""
    if "head" not in _cache or not np.array_equal(_cache["head"].p, neutral):
        _cache["head"] = Head(neutral)
    h = _cache["head"]
    for moves in SHAPES[key]:
        if not moves:
            yield None
            continue
        out = sum(move(h) for move in moves) * BOLD.get(key, 1.0)
        if not any(getattr(move, "eyes", False) for move in moves):
            # Яблоко круглое: оно едет вместе с головой, но не мнётся.
            for ids, side in zip(h.balls, (1, -1)):
                out[ids] = out[ids].mean(0) if key in ("head_forward",) else 0
        yield out

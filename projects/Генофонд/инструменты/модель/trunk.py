"""Туловище обычного человека: поперечные сечения по высотам, в сантиметрах. Мужчина 177 см и 70 кг, женщина 164 см и 55 кг.

Полусечение идёт от середины живота (или груди) через бок к позвоночнику: x от середины тела, z вперёд. Ширину, глубину и
обхваты держат обмеры ANSUR II, рёбра под кожей держит томография 1719 человек (KNOWLEDGE.md, «Туловище по слоям»).
Высота это y нейтрального тела: она одна у всех, а каждый пол и возраст ставят её на своё место.
"""
import numpy as np
from scipy.interpolate import PchipInterpolator, RegularGridInterpolator
from scipy.ndimage import gaussian_filter, gaussian_filter1d
from scipy.spatial import cKDTree

import anatomy
import makehuman as mh

AXIS = 0.30                                              # ось туловища в нейтральном теле, как в engine/src/waist.rs
ANGLES = np.arange(0, 181, 3.0)

SECTIONS = {
    "male": {
        5.00: [(0, 10.4), (2, 10.6), (5, 11), (8.5, 10.9), (11.5, 9.9), (14, 8.2), (16, 5.8), (17, 3), (17, -0.5), (16, -4), (13.5, -6.9), (10.5, -8.3), (7, -8.2), (3.5, -7.1), (1.2, -6.7), (0, -6.5)],
        4.50: [(0, 12.3), (1.5, 12.4), (4.1, 13.4), (7.2, 13.7), (10.3, 12.9), (13.3, 10.8), (15.5, 8), (16.9, 5.3), (17.4, 2.8), (17.1, -0.3), (15.7, -3.6), (13.3, -6.4), (10.1, -8.3), (7, -8.7), (3.5, -7.9), (1.2, -7.4), (0, -7.2)],
        4.00: [(0, 13.6), (1.5, 13.6), (3.5, 14.3), (6.6, 14.8), (9.8, 14), (12.5, 11.8), (14.5, 8.6), (15.9, 5.6), (16.4, 3), (16.1, 0.2), (14.9, -2.8), (12.7, -5.6), (9.8, -7.5), (6.6, -8.4), (3.5, -8.1), (1.2, -7.5), (0, -7.3)],
        3.60: [(0, 13.5), (2, 13.7), (5.1, 14), (8.2, 13.4), (11.1, 11.7), (13.4, 9), (15, 6), (15.6, 3.2), (15.4, 0.4), (14.3, -2.4), (12.1, -5), (9.5, -6.9), (6.4, -7.9), (3.5, -7.8), (1.2, -7.1), (0, -6.9)],
        3.20: [(0, 13.1), (2.5, 13.3), (5.5, 13.3), (8.5, 12.4), (11.2, 10.4), (13.2, 7.8), (14.4, 5.2), (14.8, 2.8), (14.5, 0.2), (13.3, -2.3), (11.3, -4.6), (8.7, -6.4), (6, -7.2), (3.5, -7.2), (1.2, -6.3), (0, -6.1)],
        2.80: [(0, 12.7), (2.5, 12.9), (5.5, 12.7), (8.3, 11.6), (10.6, 9.6), (12.5, 7), (13.6, 4.4), (13.9, 2.2), (13.5, -0.2), (12.3, -2.4), (10.3, -4.4), (8.1, -5.9), (5.8, -6.5), (3.5, -6.4), (1.2, -5.3), (0, -5.1)],
        2.55: [(0, 12.6), (2.5, 12.8), (5.4, 12.5), (8, 11.3), (10.2, 9.2), (11.9, 6.7), (13, 4.2), (13.3, 2.1), (12.9, -0.1), (11.7, -2.1), (9.9, -3.9), (7.8, -5.2), (5.7, -5.8), (3.5, -5.8), (1.2, -4.6), (0, -4.4)],
        2.25: [(0, 12.6), (2.5, 12.9), (5.4, 12.5), (7.9, 11.2), (10.1, 9.1), (11.7, 6.6), (12.7, 4.1), (13, 2), (12.6, -0.2), (11.6, -2.1), (9.8, -3.7), (7.7, -4.9), (5.7, -5.4), (3.5, -5.4), (1.2, -4.2), (0, -4)],
        2.00: [(0, 12.6), (2.5, 13), (5.4, 12.6), (8.1, 11.4), (10.4, 9.3), (12.2, 6.8), (13.3, 4.2), (13.6, 2), (13.3, -0.3), (12.3, -2.3), (10.2, -4.1), (8, -5.4), (5.7, -6), (3.5, -5.9), (1.2, -4.7), (0, -4.5)],
        1.75: [(0, 12.8), (2.5, 13.1), (5.4, 12.7), (8.4, 11.6), (11, 9.6), (12.9, 7.1), (14.1, 4.4), (14.4, 2), (14.1, -0.5), (12.9, -2.8), (10.8, -4.9), (8.3, -6.4), (5.8, -7), (3.5, -6.9), (1.2, -5.7), (0, -5.5)],
        1.25: [(0, 12.6), (2.5, 12.8), (5.5, 12.4), (8.5, 11.7), (11.5, 10.3), (13.7, 7.8), (15, 4.8), (15.4, 2), (15.1, -1), (13.8, -4.2), (11.5, -7), (8.7, -8.9), (5.8, -9.4), (3.3, -8.9), (1.2, -7.9), (0, -7.7)],
        0.80: [(0, 12), (2.5, 12.1), (5.5, 11.7), (8.5, 11.3), (11.8, 10.2), (14.2, 7.8), (15.6, 4.7), (15.9, 1.8), (15.6, -1.3), (14.3, -4.8), (12, -7.9), (9, -9.8), (6, -10.3), (3.2, -9.6), (1, -8.6), (0, -8.3)],
        0.46: [(0, 11), (2.5, 11), (5.5, 10.9), (8.5, 11.2), (11.8, 10.6), (14.5, 8.2), (16, 5), (16.3, 2), (16, -1.2), (14.6, -4.8), (12.3, -7.9), (9.2, -9.9), (6, -10.4), (3, -9.4), (0.8, -8), (0, -7.4)],
    },
    "female": {                                          # без груди, она кладётся сверху
        5.00: [(0, 9.6), (2, 9.8), (5, 9.8), (8, 9.2), (10.8, 7.8), (13, 5.8), (14.2, 3.4), (14.4, 1), (13.8, -1.6), (12.2, -3.8), (9.9, -5.4), (7.4, -6), (4.8, -5.8), (2.6, -5.1), (1, -4.6), (0, -4.5)],
        4.50: [(0, 11.5), (1.5, 11.6), (4, 11.9), (6.5, 11.5), (9.2, 10.2), (11.6, 8), (13.2, 5.6), (14.1, 3.2), (14.2, 1.2), (13.7, -1.2), (12.3, -3.5), (10, -5.3), (7.6, -6.2), (5, -6.2), (2.8, -5.6), (1, -5.1), (0, -5)],
        4.00: [(0, 12.9), (1.5, 12.9), (4, 12.9), (6.5, 12.3), (9, 10.9), (11.2, 8.6), (12.8, 5.9), (13.6, 3.4), (13.7, 1.6), (13.2, -.6), (11.9, -2.7), (9.8, -4.5), (7.4, -5.5), (5, -5.7), (2.8, -5.3), (1, -4.7), (0, -4.6)],
        3.60: [(0, 13.4), (2, 13.5), (4.5, 13.2), (7, 12.3), (9.4, 10.6), (11.3, 8.1), (12.6, 5.4), (13.2, 3.1), (13.2, 1.3), (12.6, -.7), (11.2, -2.7), (9.1, -4.3), (6.9, -5.2), (4.8, -5.3), (2.7, -4.9), (1, -4.2), (0, -4.1)],
        3.20: [(0, 13.2), (2, 13.3), (4.5, 12.9), (7, 11.8), (9.2, 9.9), (11, 7.4), (12.2, 4.9), (12.6, 2.9), (12.5, 1.2), (11.8, -.6), (10.4, -2.4), (8.4, -3.8), (6.4, -4.6), (4.6, -4.7), (2.7, -4.2), (1, -3.4), (0, -3.3)],
        2.80: [(0, 12.7), (2, 12.9), (4.6, 12.4), (7, 11.2), (9.1, 9.3), (10.8, 7), (11.8, 4.7), (12.2, 2.8), (12, 1.1), (11.2, -0.5), (9.8, -2.1), (7.9, -3.3), (6.1, -3.9), (4.5, -4), (2.6, -3.5), (1, -2.6), (0, -2.5)],
        2.55: [(0, 12.5), (2, 12.7), (4.6, 12.2), (7, 11), (9.1, 9.1), (10.8, 6.8), (11.8, 4.6), (12.1, 2.7), (11.9, 1.1), (11.1, -0.4), (9.6, -1.9), (7.8, -3), (6.1, -3.6), (4.5, -3.7), (2.6, -3.2), (1, -2.3), (0, -2.2)],
        2.25: [(0, 12.5), (2, 12.8), (4.6, 12.3), (7.1, 11.1), (9.3, 9.2), (11, 6.8), (12.1, 4.5), (12.4, 2.6), (12.2, 1), (11.3, -0.5), (9.8, -2), (8, -3.1), (6.2, -3.7), (4.5, -3.8), (2.7, -3.3), (1, -2.4), (0, -2.3)],
        2.00: [(0, 12.6), (2, 12.9), (4.7, 12.5), (7.3, 11.4), (9.7, 9.6), (11.7, 7.1), (12.8, 4.6), (13.2, 2.6), (12.9, 0.8), (12, -0.9), (10.3, -2.6), (8.4, -3.9), (6.3, -4.5), (4.5, -4.5), (2.6, -3.9), (1, -3), (0, -2.9)],
        1.75: [(0, 12.7), (2.2, 13), (4.9, 12.7), (7.7, 11.8), (10.3, 10), (12.5, 7.4), (13.7, 4.7), (14, 2.5), (13.7, .4), (12.7, -1.6), (10.9, -3.6), (8.7, -5.1), (6.4, -5.8), (4.4, -5.8), (2.5, -5), (1, -4.2), (0, -4)],
        1.25: [(0, 12.2), (2.3, 12.5), (5.2, 12.2), (8.2, 11.5), (11.2, 10.1), (13.7, 7.7), (15.2, 4.8), (15.6, 2.2), (15.3, -.4), (14.1, -3.2), (11.9, -5.7), (9.2, -7.6), (6.4, -8.3), (4, -8), (2, -7), (0, -6.5)],
        0.80: [(0, 11.4), (2.4, 11.6), (5.4, 11.3), (8.5, 11), (11.8, 10), (14.4, 7.7), (16, 4.7), (16.4, 1.9), (16.2, -1), (14.8, -4.2), (12.4, -7), (9.5, -8.9), (6.3, -9.5), (3.6, -9), (1.3, -7.9), (0, -7.4)],
        0.46: [(0, 10.5), (2.4, 10.5), (5.3, 10.7), (8.7, 11.1), (12.2, 10.4), (14.8, 8), (16.5, 4.9), (16.8, 1.9), (16.6, -1.2), (15.2, -4.4), (12.8, -7.3), (9.6, -9.2), (6.4, -9.7), (3.4, -8.8), (1, -7.3), (0, -6.7)],
    },
}
LEVELS = np.array(sorted(SECTIONS["male"]))


# Старое туловище: на сколько сантиметров спина горбится, а таз уходит вперёд (снято с прежней старой формы, на неё опираются
# шея и плечи). Высоты те же, что в LEVELS.
LEAN = {"male": [.45, .65, 1.0, .3, -.25, -.45, -.7, -.95, -1.55, -2.15, -2.35, -2.3, -1.6],
        "female": [1.45, 1.45, 1.35, .45, .25, -.05, -.55, -.7, -.85, -.4, .35, 1.25, 2.05]}


def aged(sex):
    """Что годы делают с самими сечениями, в сантиметрах к 90 годам: мышцы тоньше, клетка бочкой, живот и бока мягче,
    ягодицы плоские."""
    turn, y = np.meshgrid(ANGLES, LEVELS)
    muscle = anatomy.thickness(anatomy.MUSCLE, sex, turn.ravel(), y.ravel()).reshape(turn.shape)
    bell = lambda at, wide, value: np.exp(-((value - at) / wide) ** 2)
    front, back = np.cos(np.radians(np.minimum(turn, 90))) ** 1.5, np.cos(np.radians(np.minimum(180 - turn, 90))) ** 1.5
    return -0.28 * muscle + 0.8 * (front + back) * bell(3.8, 0.9, y) + 1.4 * front * bell(1.65, 0.75, y) + 0.9 * bell(95, 45, turn) * bell(2.1, 0.7, y) \
        - 1.0 * bell(155, 26, turn) * bell(0.7, 0.5, y)


def ring(section, axis):
    """Полусечение как расстояния от оси по углам от 0 (спереди) до 180 (сзади)."""
    p = np.array(section, float)
    turn, far = np.degrees(np.arctan2(p[:, 0], p[:, 1] - axis)), np.hypot(p[:, 0], p[:, 1] - axis)
    turn, far = np.r_[-turn[2:0:-1], turn, 360 - turn[-2:-4:-1]], np.r_[far[2:0:-1], far, far[-2:-4:-1]]
    return PchipInterpolator(turn, far)(ANGLES)


# Талия у женщин: насколько она уже таблицы по высотам LEVELS. По обмерам она уже нашей, и без этого фигура выходила
# прямой, «бревном» (слова владельца 29.12). К рёбрам и к гребням таза сужение сходит на нет: силуэт плавный. Уже всего на 2,35,
# посередине между гребнем таза и нижним ребром: выше уже рёбра, а они узкими не бывают.
SLIM = {"male": lambda y: 1.0, "female": lambda y: float(np.interp(y, [1.25, 1.75, 2.0, 2.25, 2.55, 2.8, 3.2, 3.6], [1, 0.982, 0.955, 0.946, 0.975, 1.0, 1.012, 1.004]))}


def rings(sex, cm):
    """Таблица: высоты LEVELS на углы ANGLES. cm: сантиметров в единице тела."""
    return np.stack([ring([(x * SLIM[sex](y), z) for x, z in SECTIONS[sex][y]], AXIS * cm) for y in LEVELS])


# --- Как сечения надеваются на сетку ----------------------------------------------------

HEIGHT = {"male": 177, "female": 164}
BODY = np.unique(mh.quads("body"))
_bones, _table = mh.rig()
_arms = _table[:, [i for i, b in enumerate(_bones) if b[0].split("_")[0] in ("upperarm", "lowerarm", "hand", "thumb", "index", "middle", "ring", "pinky")]].sum(1)
_arms = _arms[BODY][cKDTree(mh.BASE[BODY]).query(mh.BASE)[1]]                # у выкройки весов нет, берём у ближайшей кожи
# Насколько сдвинуть бёдра к середине: внутренний край и наружный, в сантиметрах. Таз в MakeHuman шире настоящего на
# 3 см у мужчин и на 5 у женщин, а головки бёдер стоят в 22 см друг от друга вместо 18.
HIPS = {"male": (0.8, 1.5, 1.6), "female": (0.2, 1.2, 0.5)}


def ramp(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def chart(neutral):
    """Место на развёртке туловища: угол от «вперёд», в градусах, и высота."""
    return np.degrees(np.arctan2(np.abs(neutral[:, 0]), neutral[:, 2] - AXIS)), neutral[:, 1]


def on_trunk(neutral):
    """1 на туловище, 0 на руках, шее и ногах."""
    y = neutral[:, 1]
    return (1 - ramp(0.02, 0.40, _arms)) * ramp(-0.25, 0.46, y) * (1 - ramp(4.75, 5.35, y))


def cm_of(points, sex):
    """Сколько сантиметров в единице тела."""
    return HEIGHT[sex] / np.ptp(points[BODY, 1])


def spread(neutral, moves, known):
    """Сдвиги кожи -> сдвиги всех точек: выкройка и юбка идут за ближайшей кожей."""
    ids = np.flatnonzero(known)
    d, i = cKDTree(neutral[ids]).query(neutral, k=4)
    w = 1 / (d + 1e-3) ** 2
    return (moves[ids][i] * (w / w.sum(1, keepdims=True))[..., None]).sum(1)


def human(points, neutral, sex, old=False):
    """Сдвиги, которые дают взрослому туловищу человеческие сечения и сужают таз."""
    unit = cm_of(points, sex)
    skin = np.zeros(len(points), bool)
    skin[BODY] = True
    skin &= np.arange(len(points)) < 13380
    p, y, side = points * unit, neutral[:, 1], np.sign(points[:, 0])
    moves = np.zeros_like(points)
    # Бёдра ближе к середине, к стопе сдвиг сходит на нет.
    inner, outer, joint = HIPS[sex]
    leg = skin & (_arms < 0.02) & (y < 1.4) & (np.abs(neutral[:, 0]) < 2.6)
    level = np.arange(-8.0, 1.5, 0.2)
    far = [np.abs(p[leg & (np.abs(y - a) < 0.25), 0]) for a in level]
    low, high = (np.array([f(v) if len(v) else np.nan for v in far]) for f in (np.min, np.max))
    share = np.clip((np.abs(p[:, 0]) - np.interp(y, level, np.nan_to_num(low))) / np.maximum(np.interp(y, level, high) - np.interp(y, level, np.nan_to_num(low)), 1), 0, 1)
    fall = np.interp(y, [-7.4, -5.0, -2.8, -0.6, 0.6, 1.4], [0, 0.10, 0.45, 1, 1, 0])
    moves[leg, 0] = -(side * np.minimum(inner + (outer - inner) * share, np.abs(p[:, 0]) * 0.5) * fall)[leg]
    # Сечения.
    axis = AXIS * unit + (np.interp(y, LEVELS, LEAN[sex]) if old else 0)
    turn = np.degrees(np.arctan2(np.abs(p[:, 0] + moves[:, 0]), p[:, 2] - axis))
    now = np.hypot(p[:, 0] + moves[:, 0], p[:, 2] - axis)
    table = PchipInterpolator(LEVELS, rings(sex, unit) + (aged(sex) if old else 0))(np.clip(y, LEVELS[0], LEVELS[-1]))
    want = np.array([np.interp(t, ANGLES, row) for t, row in zip(turn, table)])
    push = (want - now) * on_trunk(neutral)
    moves[:, 0] += np.sin(np.radians(turn)) * side * push
    moves[:, 2] += np.cos(np.radians(turn)) * push
    if sex == "female":
        moves += bust(neutral, *((0.85 * SIZES["usual"], 2.4) if old else (SIZES["usual"],)))
    moves[~skin] = 0
    moves = spread(neutral, moves, skin)
    for name in ("thigh_l", "thigh_r"):
        ids = list(next(b for b in _bones if b[0] == name)[2])
        moves[ids] = [-joint if name.endswith("l") else joint, 0, 0]
    return moves / unit


TROCHANTER = 0.40                                        # высота самого широкого места бёдер на нейтральном теле
NARROW = 2.45                                            # где эта линия кончается: сразу над самым узким местом талии
STANCE = {"male": 0.100, "female": 0.125}                # насколько сводит ноги спокойная стойка, см. engine/src/pose.rs


def hip_line(points, neutral, sex):
    """Наружная линия тела от талии до колена одной плавной дугой. Таблицы туловища и ног встречаются в паху, и там выходила
    ступенька: у стройных ляжка шире таза, у полных бок нависал над ляжкой. Возвращает сдвиги, в единицах points."""
    y, joint = neutral[:, 1], points[list(next(b for b in _bones if b[0] == "thigh_l")[2]), 1].mean()
    # У выкройки ноги расставлены, а стоит человек, сведя их на пять градусов: линию меряем такой, какой её видно.
    far = np.abs(points[:, 0]) - STANCE[sex] * np.maximum(joint - points[:, 1], 0)
    skin = np.zeros(len(points), bool)
    skin[BODY[BODY < 13380]] = True
    skin &= (_arms < 0.02) & (y > -4.2) & (y < 3.2)
    level = np.arange(-3.4, NARROW + 0.05, 0.1)
    wide = np.array([np.sort(far[skin & (np.abs(y - a) < 0.13)])[-3:].mean() for a in level])
    wide = gaussian_filter1d(wide, 1.2, mode="nearest")
    # Дуга: шире всего у вертелов и сразу под ними, вверх сходит к талии, вниз к колену. Насколько она выпукла, решает само тело.
    # На концах линия остаётся где была, поэтому у них большой вес.
    # У мужчин ляжка сбоку полнее (наружная широкая мышца), у женщин ровнее сходит к колену.
    up, down = (level - TROCHANTER) / (level[-1] - TROCHANTER), (TROCHANTER - level) / (TROCHANTER - level[0])
    arc = np.where(level > TROCHANTER, np.cos(np.pi / 2 * up.clip(0, 1)) ** 1.7, np.cos(np.pi / 2 * down.clip(0, 1)) ** (0.95 if sex == "male" else 1.5))
    pinned = 1 + 30 * (np.exp(-((level - level[0]) / 0.30) ** 2) + np.exp(-((level - level[-1]) / 0.30) ** 2))
    basis = np.stack([np.ones_like(level), level, arc], 1)
    line = basis @ np.linalg.lstsq(basis * pinned[:, None], wide * pinned, rcond=None)[0]
    move = np.interp(y, level, (line - wide) * ramp(-3.4, -2.9, level) * (1 - ramp(NARROW - 0.45, NARROW, level)), left=0, right=0)
    share = ramp(0.30, 0.95, far / np.interp(y, level, wide)) * (1 - ramp(0.02, 0.30, _arms))
    return np.stack([np.sign(points[:, 0]) * move * share, np.zeros(len(points)), np.zeros(len(points))], 1)


def groin(points, neutral):
    """Пах без уступа: спереди таз переходит в бедро плавно. Там сходятся две таблицы сечений, и у женщин перед бедра выступал
    над низом живота на полтора сантиметра. Ведём каждую полоску от низа живота до середины бедра одной дугой. Возвращает сдвиги."""
    x, y, z = neutral.T
    column = np.abs(x) - 0.12 * np.maximum(0.9 - y, 0)                 # полоска идёт вдоль бедра, а оно отставлено
    turn = np.degrees(np.arctan2(np.abs(x), z - AXIS))
    skin = np.zeros(len(points), bool)
    skin[BODY[BODY < 13380]] = True
    skin &= (_arms < 0.02) & (z > 0.2)
    level, across = np.arange(-2.4, 1.65, 0.15), np.arange(0.30, 1.51, 0.15)
    front = np.full((len(level), len(across)), np.nan)
    for i, a in enumerate(level):
        for j, c in enumerate(across):
            near = points[skin & (np.abs(y - a) < 0.16) & (np.abs(column - c) < 0.14), 2]
            if len(near):
                front[i, j] = np.sort(near)[-3:].mean()
        known = ~np.isnan(front[i])
        front[i] = np.interp(across, across[known], front[i, known])
    pinned = 1 + 30 * (np.exp(-((level - level[0]) / 0.30) ** 2) + np.exp(-((level - level[-1]) / 0.25) ** 2))
    line = np.stack([np.polynomial.Polynomial.fit(level, front[:, j], 4, w=pinned)(level) for j in range(len(across))], 1)
    move = gaussian_filter(line - front, (1.0, 1.0), mode="nearest") * (ramp(-2.4, -1.9, level) * (1 - ramp(1.25, 1.60, level)))[:, None]
    at = RegularGridInterpolator((level, across), move)(np.c_[y.clip(level[0], level[-1]), column.clip(across[0], across[-1])])
    share = (1 - ramp(62, 104, turn)) * (1 - ramp(0.02, 0.15, _arms)) * ramp(0.10, 0.45, column) * ramp(0.1, 0.6, z)
    return np.stack([np.zeros(len(points)), np.zeros(len(points)), at * share], 1)


# Женская грудь под тканью, как в CK3 (снимок владельца 29.12): одна мягкая округлая форма без острой вершины. Нижний край в
# складке под грудью, верхний склон полого сходит от ключицы. Размер это на сколько сантиметров она выступает над стенкой.
# По статьям (взрослые, ИМТ 21,8): от ярёмной ямки до вершины 19,8 см, между вершинами 20,3, от вершины до складки 7,7; верхний
# склон почти прямой, низ круглый, верх к низу от 45:55 до 65:35. Проверено замером, KNOWLEDGE.md «Женская грудь под одеждой».
# Под одеждой груди лежат ближе, чем без неё: у средней и большой внутренние склоны сходятся у грудины, у маленькой между ними остаётся
# промежуток (просьба владельца, 29.12). От грудины до середины и размах, оба растут с размером.
BUST = {"apex": (0.89, 3.86), "middle": 0.89, "wide": 0.80, "up": 1.10, "down": 0.63}
# Шкала владельца (29.12): размер это обхват груди минус обхват под ней, от 10 см у первого до 23 у шестого. Ползунок идёт от
# неполного первого через второй к шестому, посередине и глубина груди почти как у живых женщин (ANSUR II). Только взрослые: до
# 18 лет груди у модели нет (core/src/fat.rs).
SIZES = {"none": 1.9, "usual": 3.4, "big": 7.6}


def bust(neutral, size, droop=0.0):
    """Сдвиги кожи от груди такого размера, в сантиметрах. droop: на сколько сантиметров она провисла."""
    x, y, side = np.abs(neutral[:, 0]), neutral[:, 1], np.sign(neutral[:, 0])
    grow = (size / SIZES["usual"]) ** 0.30
    v = y - BUST["apex"][1] + 0.065 * droop               # провисшая грудь сама ниже, а верх у неё пологий и длинный
    # Внутрь склон короче и круче, наружу длиннее: наружный край остаётся у передней складки подмышки.
    off = x - np.interp(v, [-0.4, 0, 1.0], [BUST["middle"] + 0.02, BUST["middle"], BUST["middle"] + 0.08])
    u = off / (np.where(off < 0, BUST["wide"], BUST["wide"] + 0.08) * grow)
    v = np.where(v > 0, v / (BUST["up"] * grow ** 0.5 + 0.05 * droop), v / (BUST["down"] * grow))
    far = np.clip(np.hypot(u, v), 0, 1)
    # Низ круглый, верх полого сходит к ключице. У вершины обе кривые плоские, иначе выходит острый уголок.
    full, slope = (1 - far ** 2.2) ** 1.12, ((1 + np.cos(np.pi * far)) / 2) ** 0.95
    high = full + (slope - full) * ramp(-0.35, 0.40, v)
    high *= ramp(0.05, 0.45, neutral[:, 2]) * (1 - ramp(0.02, 0.30, _arms))
    sink = high ** 0.8 * (0.035 * size ** 2 + 0.4 * droop)      # чем больше, тем ниже вершина
    # Вершины почти не расходятся: ткань держит их вместе. У маленькой груди остаётся своё направление, чуть врозь.
    apart = np.interp(size, [SIZES["none"], SIZES["usual"], SIZES["big"]], [0.24, 0.10, 0.05])
    return np.stack([side * apart * size * high, -sink, 0.96 * size * high], 1)


def breast(neutral):
    """Концы ползунка груди: та же капля, только меньше и больше."""
    skin = np.isin(np.arange(len(neutral)), BODY[BODY < 13380])
    for size in ("none", "big"):
        yield spread(neutral, bust(neutral, SIZES[size]) - bust(neutral, SIZES["usual"]), skin) / cm_of(neutral, "female")


def layers(points, neutral, sex, thin, strong):
    """Насколько сдвинуть кожу туловища, если жира или мышц стало больше или меньше. thin и strong: доли форм «худой» и
    «сильный» (см. figure в build.py). Слои утончаются до кости, а клетка у лёгких людей ещё и уже."""
    turn, y = chart(neutral)
    fat, muscle = (anatomy.thickness(layer, sex, turn, y) for layer in (anatomy.FAT, anatomy.MUSCLE))
    # Спина у сильных клином: широчайшая толще всего у подмышки и ровно сходит на нет к талии, шире плеч спина не бывает.
    # Трапеция и ромбовидные крепнут от поясницы до самой шеи: крепкая спина толще вся, а не только под лопатками.
    wings = 0.8 * np.exp(-((turn - 104) / 27) ** 2) * np.interp(y, [2.3, 3.0, 3.8, 4.4, 4.75, 5.05], [0, 0.15, 0.60, 1, 0.8, 0])
    # Талия от силы почти не шире, иначе клина не выйдет.
    trained = muscle * (1 - 0.45 * np.exp(-((turn - 90) / 38) ** 2) * ramp(1.3, 1.8, y) * (1 - ramp(2.9, 3.9, y)))
    # Ягодичные толще всего на уровне лобка и сходят на нет к пояснице и к складке под ними, иначе выходит полка.
    seat = ramp(88, 118, turn) * (1 - ramp(1.2, 1.6, y))
    glutes = 2.7 * np.exp(-((turn - 146) / 34) ** 2) * np.interp(y, [-0.60, -0.25, 0.10, 0.35, 0.70, 1.10, 1.50], [0, 0.55, 1, 1, 0.70, 0.32, 0.12])
    trained = trained * (1 - seat) + glutes * seat
    # Над позвоночником мышц нет, но кожа перекинута между столбами по его бокам и поднимается вместе с ними.
    beside = anatomy.thickness(anatomy.MUSCLE, sex, np.full(len(y), 165.0), y)
    trained = np.maximum(trained, 0.55 * beside * np.exp(-((180 - turn) / 11) ** 2))
    hood = 0.75 * np.exp(-((turn - 158) / 30) ** 2) * ramp(3.4, 4.5, y) * (1 - ramp(5.55, 5.95, y))
    push = -thin * (1.18 * fat + 0.34 * muscle) + strong * (0.80 * trained + (wings + hood) * (0.7 if sex == "female" else 1.0) - 0.15 * fat)
    cage = 0.45 * ramp(2.3, 3.0, y) * np.abs(np.sin(np.radians(turn))) ** 0.5
    push = (push - thin * cage) / cm_of(points, sex)
    out = np.zeros_like(points)
    out[:, 0], out[:, 2] = np.sin(np.radians(turn)) * np.sign(neutral[:, 0]) * push, np.cos(np.radians(turn)) * push
    return out


def belly(neutral):
    """Где у полных лежит живот и бока. Больше единицы: заметная полнота приходит раньше, чем форма «полный» целиком."""
    turn, y = chart(neutral)
    return np.interp(turn, [45, 80, 115, 150], [1.35, 0.8, 0.7, 0]) * ramp(0.50, 1.10, y) * (1 - ramp(3.0, 3.6, y)) * (1 - ramp(0.02, 0.40, _arms))


# Какая доля рельефа костей и мышц видна у обычного человека. Остальное открывают худоба и сила, а прячет жир.
SEEN = {"male": (0.22, 0.70), "female": (0.14, 0.30)}


def dressed(points, neutral, sex, relief, thin, strong, fat):
    """Кладёт слои на туловище. Возвращает добавку к обычному телу и новые формы «худой», «сильный», «полный»."""
    on = on_trunk(neutral)[:, None]
    # Мышцы сзади свои до самой шеи, спереди выше груди их лепят плечи.
    turn, y = chart(neutral)
    behind = ramp(95, 135, turn)
    grown = ((1 - ramp(0.02, 0.40, _arms)) * ((1 - behind) * ramp(-0.25, 0.46, y) + behind * ramp(-0.62, -0.25, y)) * (1 - (1 - behind) * ramp(4.0, 5.2, y) - behind * ramp(5.45, 5.95, y)))[:, None]
    n = skin_normals(neutral)                            # рельеф лежит поперёк кожи
    own = np.maximum(1 - ramp(0.02, 0.40, _arms), ramp(4.75, 5.05, neutral[:, 1]) * (1 - ramp(1.75, 2.0, np.abs(neutral[:, 0]))))
    bones, muscles = (n * (h * own)[:, None] / cm_of(points, sex) for h in relief)
    b, m = SEEN[sex]
    usual = b * bones + m * muscles
    thin = thin * (1 - on) + on * layers(points, neutral, sex, 1, 0) + (1.25 - b) * bones + (0.55 - m) * muscles
    # Шея и трапеция в MakeHuman от силы раздуваются вдвое сильнее, чем у людей: так выглядят только на стероидах.
    wide = np.abs(neutral[:, 0])
    collar = ramp(4.9, 5.5, y) * (1 - ramp(6.6, 7.0, y)) * (1 - ramp(1.3, 1.8, wide))
    strong = strong * (1 - 0.62 * collar)[:, None]
    strong = strong * (1 - grown) + grown * layers(points, neutral, sex, 0, 1) + 0.8 * muscles
    return usual, thin, strong, fat - 0.85 * usual


def skin_normals(neutral):
    """Нормали кожи нейтрального тела; точкам одежды достаются нормали ближайшей кожи."""
    q = mh.quads("body")
    t = np.vstack([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
    face = np.cross(neutral[t[:, 1]] - neutral[t[:, 0]], neutral[t[:, 2]] - neutral[t[:, 0]])
    out = np.zeros_like(neutral)
    for k in range(3):
        np.add.at(out, t[:, k], face)
    out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
    return out[BODY][cKDTree(neutral[BODY]).query(neutral)[1]]

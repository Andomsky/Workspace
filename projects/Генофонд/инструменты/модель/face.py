"""Основа лица каждого народа по обмерам живых людей.

Головы MakeHuman красивы поодиночке, но не похожи на людей в сумме: у мужчин челюсть на 15 мм шире нормы, а подбородок на
9 мм короче, у женщин лицо в скулах шире на 13 мм и подбородок отступает назад, рты у всех узкие. Отсюда страшные случайные
лица и «зловещая долина». Поэтому у шести основ (мужчина и женщина трёх народов) сдвигаем точки лица на средние размеры.
Усреднённые лица люди и находят красивыми, а пропорции среднего лица совпадают с «золотыми» (Pallett, Link, Lee, 2010).

Откуда числа: ширины и высоты лица у белых и афроамериканцев Фаркаш, у монголоидов обмеры малайцев и ANSUR II, челюсть
между Фаркашем и трёхмерными снимками испанцев, профиль от вертикали через основание носа Арнетт, сверен с выпуклостью лица
по Легану и Берстоуну. Подробно и со ссылками в KNOWLEDGE.md, «Лицо по обмерам».
Голова в игре на 4,5% крупнее настоящей, чтобы лицо лучше читалось.
"""
import numpy as np
from scipy.interpolate import PchipInterpolator, RBFInterpolator

import makehuman as mh
from trunk import BODY, ramp

BIG = 1.045
# Миллиметров в единице сетки у готовой головы: рост 177 и 164.
MM = {"male": 107.6, "female": 108.5}
# Высоты вниз от переносицы: переносица–основание носа, верхняя губа, от линии рта до низа подбородка. Полуширины не
# нужны: здесь полные ширины скул, челюсти, рта, крыльев носа, между глазами и от угла до угла глаз.
FACES = {
    ("male", "european"): dict(nose=54.8, lip=22.3, chin=50.7, cheeks=139.1, jaw=107.0, mouth=54.5, wings=34.9, inner=33.3, outer=91.2),
    ("female", "european"): dict(nose=50.6, lip=20.1, chin=42.8, cheeks=129.8, jaw=97.0, mouth=50.2, wings=31.4, inner=31.8, outer=88.6),
    ("male", "asian"): dict(nose=54.1, lip=22.8, chin=50.0, cheeks=146.0, jaw=111.0, mouth=50.8, wings=38.6, inner=35.7, outer=93.0),
    ("female", "asian"): dict(nose=49.4, lip=20.8, chin=42.8, cheeks=136.8, jaw=100.5, mouth=48.6, wings=35.4, inner=34.4, outer=90.0),
    ("male", "african"): dict(nose=51.9, lip=25.2, chin=51.4, cheeks=139.6, jaw=107.5, mouth=54.6, wings=44.1, inner=35.8, outer=96.8),
    ("female", "african"): dict(nose=48.8, lip=23.4, chin=45.0, cheeks=131.0, jaw=98.5, mouth=53.6, wings=40.1, inner=34.4, outer=93.0),
}
# Профиль в миллиметрах вперёд от вертикали через основание носа: надпереносье, кончик носа, верхняя и нижняя губа, складка
# под губой, подбородок. Последнее: насколько кончик носа выше его основания.
PROFILE = {
    ("male", "european"): (-7.0, 17.4, 3.3, 1.0, -7.1, -3.5, 12.0), ("female", "european"): (-8.0, 16.0, 3.7, 1.9, -5.3, -2.8, 12.5),
    ("male", "asian"): (-5.0, 15.2, 5.0, 3.6, -4.6, -4.4, 9.5), ("female", "asian"): (-6.0, 14.2, 5.0, 3.8, -4.4, -4.0, 9.5),
    ("male", "african"): (-7.0, 14.6, 7.0, 6.4, -2.6, -4.6, 9.5), ("female", "african"): (-8.0, 14.0, 7.0, 6.2, -2.4, -4.2, 10.0),
}
EYES = -4.5                                              # уголки глаз ниже переносицы

HEAD = BODY[BODY < 13380]
HEAD = HEAD[mh.BASE[HEAD, 1] > 5.5]


class Marks:
    """Где на нейтральной голове лежат метки лица. corners: уголки левого глаза, lips: кольца сетки вокруг линии рта."""

    def __init__(self, neutral, corners, lips):
        self.neutral, self.mouth = neutral, max((v for v in lips if lips[v] == 1), key=lambda v: neutral[v, 0])
        x, y, z = neutral[HEAD].T
        self.middle = HEAD[(np.abs(x) < 0.004) & (z > 0.7) & (y > 5.9) & (y < 8.3)]
        at = lambda up, ahead: self.middle[np.argmin(np.hypot(neutral[self.middle, 1] - up, neutral[self.middle, 2] - ahead))]
        self.top, self.brow, self.root, self.bridge, self.tip, self.base = at(7.962, 1.33), at(7.60, 1.447), at(7.398, 1.413), at(7.22, 1.488), at(7.017, 1.596), at(6.913, 1.493)
        self.upper, self.line, self.lower, self.fold = at(6.833, 1.523), at(6.721, 1.466), at(6.667, 1.496), at(6.545, 1.417)
        # Край красной каймы сверху и снизу: губы лицо не растягивает.
        self.rims = sorted((v for v in self.middle if lips.get(v) == 7), key=lambda v: -neutral[v, 1])
        self.chin, self.low, self.throat = at(6.452, 1.429), at(6.312, 1.286), at(6.251, 0.867)
        self.inner, self.outer = corners
        ears = mh.uv_mask("ears")
        self.region = lambda a, b, c: HEAD[(x > a[0]) & (x < a[1]) & (y > b[0]) & (y < b[1]) & (z > c[0]) & (z < c[1]) & (ears[HEAD] < 0.3)]
        self.wings = self.region((0.15, 0.205), (6.93, 7.05), (1.34, 1.42))
        # Бок лица сверху вниз: висок, скула, щека, угол челюсти, бок подбородка.
        self.side = self.region((0.35, 0.95), (6.30, 7.80), (-0.10, 0.98))
        self.ear = HEAD[(ears[HEAD] > 0.5) & (x > 0)]
        around = np.hypot(x - neutral[list(corners), 0].mean(), 1.3 * (y - neutral[list(corners), 1].mean()))
        self.lids = HEAD[(around < 0.19) & (z > 0.9) & (x > 0)]


def half(points, ids):
    return np.abs(points[ids, 0]).max()


def relaxed(blink):
    """Спокойный взгляд: верхнее веко прикрывает верх радужки на полтора миллиметра. В MakeHuman глаза распахнуты."""
    return 0.10 * blink


def fit(points, marks, sex, people):
    """Сдвиги всех точек головы, которые ставят это лицо на средние размеры его народа и пола."""
    want, (glabella, tip, upper, lower, fold, chin, rise) = FACES[sex, people], PROFILE[sex, people]
    mm, k, origin = MM[sex], BIG / MM[sex], points[marks.root]
    own = lambda v: points[v] - origin
    move = {}                                            # точка сетки -> куда её сдвинуть
    # Середина лица: высоты по обмерам, глубина от основания носа.
    base = np.array([0, -want["nose"] * k, own(marks.base)[2]])
    line, low = base[1] - want["lip"] * k, base[1] - (want["lip"] + want["chin"]) * k
    rim = [(own(v)[1], own(v)[1] - own(marks.line)[1] + line) for v in marks.rims]
    heights = PchipInterpolator(*np.array(sorted([*rim, (own(marks.top)[1], own(marks.top)[1]), (own(marks.brow)[1], own(marks.brow)[1]), (0, 0), (own(marks.tip)[1], base[1] + rise * k), (own(marks.base)[1], base[1]),
                                                  (own(marks.line)[1], line), (own(marks.low)[1], low), (own(marks.low)[1] - 0.9, own(marks.low)[1] - 0.9 + 0.25 * (low - own(marks.low)[1]))])).T, extrapolate=True)
    ahead = {marks.brow: glabella, marks.tip: tip, marks.upper: upper, marks.lower: lower, marks.fold: fold, marks.chin: chin, marks.base: 0.0}
    depth = {v: base[2] + d * k - own(v)[2] for v, d in ahead.items()}
    depth[marks.root] = 0.0
    depth[marks.bridge] = 0.45 * depth[marks.tip]
    depth[marks.line] = (depth[marks.upper] + depth[marks.lower]) / 2
    depth[marks.low] = depth[marks.chin]
    depth[marks.throat] = 0.35 * depth[marks.chin]
    depth[marks.top] = 0.0
    for v, d in depth.items():
        move[v] = np.array([0, heights(own(v)[1]) - own(v)[1], d])
    # Бок лица: ширина от виска до челюсти меняется плавно, у подбородка она идёт за челюстью.
    y = marks.neutral[:, 1]
    cheek, jaw = marks.side[(y[marks.side] > 6.95) & (y[marks.side] < 7.35)], marks.side[(y[marks.side] > 6.42) & (y[marks.side] < 6.66)]
    wide, narrow = want["cheeks"] * k / 2 / half(points, cheek), want["jaw"] * k / 2 / half(points, jaw)
    share = lambda up: np.interp(up, [6.30, 6.53, 6.85, 7.12, 7.55, 7.95], [1 + 0.7 * (narrow - 1), narrow, (narrow + wide) / 2, wide, 1 + 0.75 * (wide - 1), 1])
    down = lambda v: heights(own(v)[1]) - own(v)[1]
    for v in marks.side:
        # Угол челюсти опускается вместе с подбородком, но слабее.
        front = ramp(-0.10, 0.42, marks.neutral[v, 2])        # к шее и затылку сдвиг сходит на нет
        move[v] = np.array([points[v, 0] * (share(y[v]) - 1) * front, 0.55 * down(v) * (1 - ramp(6.6, 7.1, y[v])) * front, 0])
    # Глаз сдвигается целиком, вместе с яблоком: у него меняется только место и чуть длина щели.
    inner, outer = want["inner"] * k / 2, want["outer"] * k / 2
    eye = np.array([(inner + outer) / 2 - (points[marks.inner, 0] + points[marks.outer, 0]) / 2, EYES * k - (own(marks.inner)[1] + own(marks.outer)[1]) / 2, 0])
    longer = (outer - inner) / (points[marks.outer, 0] - points[marks.inner, 0])
    centre = (points[marks.inner, 0] + points[marks.outer, 0]) / 2
    for v in marks.lids:
        move[v] = eye + [(points[v, 0] - centre) * (longer - 1), 0, 0]
    # Крылья носа и углы рта.
    nose = want["wings"] * k / 2 / half(points, marks.wings)
    for v in marks.wings:
        move[v] = np.array([points[v, 0] * (nose - 1), down(v), 0.4 * depth[marks.tip]])
    move[marks.mouth] = np.array([want["mouth"] * k / 2 - points[marks.mouth, 0], line - own(marks.line)[1], 0.7 * depth[marks.line]])
    # Уши едут за скулами, затылок, темя и шея на месте.
    for v in marks.ear[::6]:
        move[v] = np.array([0.8 * half(points, cheek) * (wide - 1), 0, 0])
    x, up, z = marks.neutral[HEAD].T
    still = HEAD[(x >= 0) & ((z < -0.12) | (up > 8.0) | (up < 5.85))]
    for v in still[::9]:
        move.setdefault(v, np.zeros(3))
    ids = np.array(list(move))
    shift = np.array([move[v] for v in ids])
    side = np.abs(points[ids, 0]) > 1e-3
    both = np.vstack([points[ids], points[ids[side]] * [-1, 1, 1]]), np.vstack([shift, shift[side] * [-1, 1, 1]])
    _, first = np.unique(both[0].round(5), axis=0, return_index=True)
    field = RBFInterpolator(both[0][first], both[1][first], kernel="linear", degree=1, smoothing=6e-3)
    out = np.zeros_like(points)
    near = np.flatnonzero((marks.neutral[:, 1] > 5.35) & (np.abs(marks.neutral[:, 0]) < 1.5))
    out[near] = field(points[near]) * ramp(5.40, 5.95, marks.neutral[near, 1])[:, None]
    # Яблоко круглое: оно только переезжает вместе с глазом.
    for name, sign in (("helper-l-eye", 1), ("helper-r-eye", -1)):
        out[np.unique(mh.quads(name))] = eye * [sign, 1, 1]
    return out

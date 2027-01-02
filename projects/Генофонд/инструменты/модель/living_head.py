"""Форма живой головы: свод черепа, щёки и челюсть.

Обмеры дают расстояния между точками, а какая кожа между ними, не говорят. От голов MakeHuman там оставалось чужое: затылок торчал
вверх и назад, женский лоб был скошен, скула выпирала бугром, бок лица за ней был вдавлен, а край челюсти терялся в шее. Отсюда
«инопланетный» профиль, «ужаленные» скулы и двадцатилетние, похожие на сорокалетних (владелец, 02.01.2027).

Свод снят с двух средних голов по томографии: ICBM152 2009c (152 взрослых, в среднем 25 лет; Фонов и др., 2011) и fsaverage (40
взрослых; Фишль и др., 1999). Они совмещены между собой и расходятся на 1–2 мм.
Щёки и челюсть сняты со средних лиц 109 европейцев 18–30 лет обычного веса, снятых стоя (Marcolin, Gugliotta и др., 2026, CC BY):
наша голова рисуется теми же камерами и меняется, пока её тени и контур не совпадут. Томография для щёк не годится: лёжа они стекают
к ушам. Расчёт с нуля: расчёты/лицо/. Размеры остаются свои у каждого народа и пола: форма растягивается до обмеров из face.py.
"""
import csv
from functools import lru_cache
from pathlib import Path

import numpy as np
from scipy.interpolate import RBFInterpolator, RectBivariateSpline
from scipy.spatial import cKDTree

import makehuman as mh
from trunk import BODY, ramp

# Миллиметры средней головы на томографии, начало у козелковой выемки, лицо смотрит прямо: ширина свода, высота темени, лоб впереди
# выемки, затылок позади. Она крупнее живой на 13–15%, потому что сведена к стандартному мозгу.
BROAD, TALL, FRONT, BACK = 166.7, 150.1, 101.8, 106.3
# Свод: расстояние от середины мозговой коробки до кожи. Строки: луч на столько градусов выше горизонта, столбцы: от лица к затылку.
MIDDLE = np.array([0.0, 52.0, -6.0])                     # вбок, вверх, вперёд от выемки
RISE, TURN = np.arange(-50, 91, 10), np.arange(0, 181, 15)
VAULT = np.array([
    [107, 104.5, 101, 98.5, 105, 110, 107, 108, 110.5, 112, 114, 115, 113.5],
    [107, 104.5, 101, 97.5, 100.5, 103.5, 106, 107, 103.5, 105.5, 108, 109.5, 107.5],
    [107.5, 104.5, 102.5, 97.5, 93.5, 94, 97.5, 99.5, 97, 100, 103, 104.5, 104],
    [109, 104, 103, 98, 91.5, 87.5, 88, 91.5, 92.5, 96.5, 100, 102, 102.5],
    [109.5, 104.5, 106, 96, 89.5, 84.5, 84, 86.5, 89.5, 94.5, 98.5, 101, 101],
    [108, 107.5, 102, 93.5, 87, 83.5, 83.5, 85.5, 88.5, 94, 98, 100.5, 100.5],
    [105, 104.5, 99.5, 93, 87, 84, 84, 86.5, 90, 94.5, 98, 99.5, 99.5],
    [105, 104, 99.5, 93, 88, 85.5, 85.5, 89, 92.5, 96, 99, 99.5, 99.5],
    [103.5, 102, 98.5, 93.5, 89.5, 87.5, 88.5, 92, 95, 98, 100, 100.5, 100.5],
    [102, 100.5, 97.5, 94, 90.5, 89.5, 90.5, 94, 97, 99.5, 101, 101.5, 101.5],
    [100.5, 99.5, 97, 94, 92, 91, 91.5, 94.5, 97.5, 100, 102, 102.5, 102],
    [98.5, 98, 96, 94.5, 93, 92.5, 93.5, 95, 97.5, 99.5, 101.5, 102.5, 102],
    [97, 96.5, 96, 95, 94.5, 94, 95, 96, 97.5, 99, 100.5, 101.5, 101.5],
    [96.5, 96.5, 96, 96, 95.5, 96, 96, 96.5, 97.5, 98, 99, 99.5, 99.5],
    [97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97],
])
_vault = RectBivariateSpline(RISE, TURN, VAULT)
# Женский лоб отвеснее и круглее, мужской скошен назад: миллиметры у линии волос.
FOREHEAD = {"male": -1.2, "female": 1.2}
# Голова на томографии лежит прямо, по Франкфурту, а лицо у нас стоит по отвесу через основание носа (Арнетт), и это на несколько градусов
# выше подбородок. Столько, чтобы лоб и спинка носа с томографии легли на профили, снятые со стоящих людей (расчёты/лицо/лоб.py).
PITCH = 4.5

# Лоб и надбровье со средних лиц молодых: итальянцы (109 человек) и турки (72), японцы (200), зимбабвийцы (201) и афроамериканцы (100).
# Источники и съёмка чисел: расчёты/лицо/лоб.py. Первая таблица: середина лба, миллиметры вперёд от переносицы на этой высоте над ней, когда
# линия от переносицы до ямки под носом наклонена на 9,5 градуса. У обычного европейца надбровье впереди переносицы на миллиметр, не козырьком.
UP = np.array([0, 4, 8, 12, 16, 20, 25, 30, 35, 40, 45, 50, 55, 60, 70.0])
FRONT_LINE = {
    ("male", "european"): (0, 0.4, 0.8, 0.8, 0.5, -0.8, -3.0, -5.5, -7.3, -9.1, -11.0, -13.1, -15.9, -18.8, -25),
    ("female", "european"): (0, -0.4, -0.5, -0.7, -1.0, -1.4, -2.7, -4.1, -5.7, -7.5, -9.4, -11.9, -14.9, -18.1, -25),
    ("male", "asian"): (0, 0.8, 1.5, 1.9, 2.3, 1.7, 0.2, -1.6, -3.4, -5.2, -7.0, -9.2, -12.0, -15.3, -22),
    ("female", "asian"): (0, 0.5, 0.9, 1.6, 2.0, 2.0, 1.6, 0.8, -0.5, -1.7, -3.3, -5.3, -8.1, -11.5, -18.5),
    ("male", "african"): (0, 0.5, 1.1, 2.3, 3.4, 4.3, 5.2, 5.2, 4.7, 4.2, 3.0, 1.6, 0.0, -3.0, -10),
    ("female", "african"): (0, 0.5, 1.3, 2.7, 3.6, 4.5, 4.9, 4.7, 4.5, 3.8, 2.5, 0.7, -2.2, -5.5, -13),
}
# Такой же наклон по меткам нашей головы: они меряют до основания носа, а не до ямки под ним, и у каждой основы разница своя.
CHORD = {("male", "european"): 10.0, ("female", "european"): 9.3, ("male", "asian"): 8.5, ("female", "asian"): 6.7, ("male", "african"): 6.7, ("female", "african"): 7.2}
# Вторая: насколько кожа отступает назад к вискам. Строки: высота над переносицей, столбцы: вбок от середины, мм. С карт высот турок и японцев
# (линии через 2 мм), у европейцев вместе с двумя томографиями: все сходятся в пределах двух миллиметров. Живой лоб от бровей и выше это
# одна ровная поверхность, дуга сбоку выступает над ней на 1,5–3 мм. У африканцев таких карт нет, для них среднее двух других.
ROWS, ASIDE = np.array([5, 10, 15, 20, 25, 30, 40, 50, 60.0]), np.array([0, 8, 16, 24, 32, 40, 48, 55.0])
RELIEF = {
    ("male", "european"): [(0, -1.3, -4, -6.9, -8.4, -10.8, -15.3, -24.3), (0, -0.5, -1.5, -3.2, -6.2, -9.6, -15, -24.5), (0, -0.2, -0.9, -2.6, -5.9, -10.3, -17.2, -26.8),
        (0, -0.2, -0.7, -2.7, -6.4, -11.7, -19.3, -28), (0, -0.3, -1, -3, -7, -12.5, -20, -29), (0, -0.3, -1.2, -3.3, -7.2, -12.7, -20, -29),
        (0, -0.5, -1.5, -3.6, -7.3, -12.7, -20.2, -29.5), (0, -0.5, -1.8, -3.9, -7.7, -13.6, -22, -33), (0, -0.6, -2.4, -5.1, -9.2, -16.4, -26.7, -38.7)],
    ("female", "european"): [(0, -1, -4.1, -6.7, -7.8, -10.3, -15.4, -24.6), (0, -0.3, -1.1, -3.1, -5.9, -9.4, -15.2, -24), (0, -0.3, -1, -2.9, -6.1, -10.6, -18.2, -27.5),
        (0, -0.1, -0.6, -2.7, -6.3, -11.7, -19.5, -28.3), (0, -0.2, -0.8, -3.2, -7.1, -12.8, -20.3, -28.9), (0, -0.4, -1.4, -3.7, -7.5, -13.2, -20.8, -29.8),
        (0, -0.4, -1.4, -3.5, -7.3, -13, -20.8, -30), (0, -0.6, -1.8, -4, -7.9, -14, -22.1, -33.5), (0, -0.6, -2.4, -5.1, -9.2, -16.4, -26.7, -38.7)],
    ("male", "asian"): [(0, -1.8, -3.8, -4.7, -5.3, -6.6, -12.1, -19.7), (0, -0.9, -2.6, -4.5, -6, -7.8, -12.4, -19.5), (0, -0.4, -1.4, -2.8, -5.2, -8.1, -13.2, -20.5),
        (0, -0.2, -0.5, -1.8, -4.3, -8.2, -14.9, -22.3), (0, -0.2, -0.5, -2, -4.9, -9.4, -16.5, -24.3), (0, -0.3, -0.7, -2.3, -5.5, -10.6, -17.9, -26),
        (0, -0.6, -1.4, -3.2, -6.7, -11.7, -18.6, -27.3), (0, -0.6, -1.7, -3.7, -7.2, -12.5, -20, -30), (0, -0.6, -2.2, -4.6, -8.5, -14.8, -23.5, -34)],
    ("female", "asian"): [(0, -1.4, -2.7, -3.5, -4.3, -6.8, -12.9, -20), (0, -0.9, -2.2, -3.9, -5.3, -7.9, -13.8, -22), (0, -0.7, -1.8, -3.2, -5.6, -9.2, -15.9, -24),
        (0, -0.5, -1.4, -2.8, -5.8, -10.3, -17.9, -26.5), (0, -0.5, -1.5, -3.1, -6.4, -11.5, -19, -27.6), (0, -0.7, -1.5, -3.4, -7.1, -12.6, -20.2, -28.4),
        (0, -0.8, -1.7, -3.8, -7.9, -13.7, -21.7, -31), (0, -0.7, -2, -4.3, -8.5, -14.9, -23.2, -33.5), (0, -0.9, -2.5, -5, -9.4, -15.8, -25, -36.5)],
}
AXIS = 75.0                                              # ось, вокруг которой изогнут лоб, на столько миллиметров позади переносицы
for _sex in ("male", "female"):
    RELIEF[_sex, "african"] = (np.array(RELIEF[_sex, "european"]) + RELIEF[_sex, "asian"]) / 2
# Итальянцы и турки это юг Европы, и дуги у их мужчин крепче, чем у большинства европейцев. Владелец увидел это сразу: «дуги всё ещё
# неандертальские» (02.01.2027). Поэтому обычный мужчина стоит посередине между мужским и женским средним, а крепкие дуги, как в таблице,
# даёт ползунок и случай: они бывают, но не у всех.
for _people in ("european", "asian", "african"):
    FRONT_LINE["male", _people] = tuple((np.array(FRONT_LINE["male", _people]) + FRONT_LINE["female", _people]) / 2)
    RELIEF["male", _people] = (np.array(RELIEF["male", _people]) + RELIEF["female", _people]) / 2

# Спинка носа с тех же лиц: насколько она отходит от прямой между переносицей и кончиком, мм, по доле пути сверху вниз. У голов MakeHuman спинка была провалена: у европейцев на 4 мм, у монголоидов до 9, и от этого надбровье казалось козырьком.
RIDGE_AT = (0, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.85, 1)
RIDGE = {
    ("male", "european"): (0, -2.6, -2.0, -1.3, -0.5, 0.0, 0.8, 0.6, 0), ("female", "european"): (0, -1.7, -1.3, -0.8, -0.2, 0.15, 0.6, 0.9, 0),
    ("male", "asian"): (0, -3.6, -3.5, -2.7, -1.9, -1.1, -0.3, 0.3, 0), ("female", "asian"): (0, -2.1, -1.85, -1.1, -0.4, 0.25, 0.9, 0.8, 0),
    ("male", "african"): (0, -1.3, -0.9, -0.2, 0.55, 1.2, 1.9, 1.9, 0), ("female", "african"): (0, -1.9, -1.6, -1.0, 0.0, 0.8, 1.35, 1.3, 0),
}


@lru_cache
def _outer(count):
    """Наружная кожа. Стенки рта и глазниц лежат под ней, своей формы у них нет: они едут за кожей над ними."""
    body, kind = mh.quads("body"), mh.face_classes()
    inside = np.unique(body[np.isin(kind, ("mouth_cavity", "eye_cavity.L", "eye_cavity.R"))])
    return np.isin(np.arange(count), np.setdiff1d(BODY[BODY < 13380], inside))


@lru_cache
def _sides(count):
    """Таблица щёк и челюсти: пол -> доля участия каждой точки сетки и её сдвиг в миллиметрах от головы, собранной по обмерам."""
    out, flip = {sex: (np.zeros(count), np.zeros((count, 3))) for sex in ("female", "male")}, mh.mirror()
    with open(Path(__file__).with_name("щёки-и-челюсть.csv"), encoding="utf-8") as file:
        for row in csv.DictReader(file):
            v = int(row["точка"])
            for sex, letter in (("female", "ж"), ("male", "м")):
                share, move = out[sex]
                at = np.array([int(row[f"{letter}_{name}"]) for name in ("вбок", "вверх", "вперёд")]) / 10
                share[[v, flip[v]]], move[v], move[flip[v]] = int(row[f"{letter}_доля"]) / 100, at, at * [-1, 1, 1]
    return out


def follow(points, marks, move, skin):
    """Веки, зубы, выкройки волос и бороды едут за ближайшей кожей."""
    use = np.flatnonzero(skin)
    rest = np.flatnonzero(~skin & (marks.neutral[:, 1] > 5.35) & (np.abs(marks.neutral[:, 0]) < 1.5))
    near, who = cKDTree(points[use]).query(points[rest], k=6)
    near = 1 / (near + 0.005) ** 2
    move[rest] = (move[use][who] * (near / near.sum(1, keepdims=True))[..., None]).sum(1)
    return move


def skull(points, marks, sex, head, glabella, k, notch):
    """Сдвиги, которые кладут кожу на свод живой головы. Лицо ниже бровей остаётся на месте.

    head: строка face.HEADS; glabella: надпереносье впереди основания носа, мм; k: единиц сетки в миллиметре; notch: выемка над
    козелком выше его середины, мм."""
    tragus = points[marks.tragus].mean(0) * [0, 1, 1] + [0, notch * k, 0]
    skin = _outer(len(points)) & (marks.neutral[:, 1] > 5.5)
    use = np.flatnonzero(skin)
    q = (points[use] - tragus) / k
    bare = (1 - ramp(0.02, 0.4, marks.lobe[use]))[:, None]
    # Мелкие черты сетки остаются, меняется только крупная форма: сдвиг сглажен на семь миллиметров.
    near, who = cKDTree(q).query(q, k=48)
    w = np.exp(-(near / 7.0) ** 2) * bare[who, 0]
    w = (w / np.maximum(w.sum(1, keepdims=True), 1e-6))[..., None]
    now = q.copy()
    for _ in range(4):
        now += (_toward(now, sex, head, glabella)[who] * w).sum(1)
    move = now - q
    # Ухо едет целиком вместе с кожей вокруг него.
    ear = (points[marks.ear] - tragus) / k
    on_ear = np.exp(-(cKDTree(ear).query(np.c_[np.abs(q[:, 0]), q[:, 1:]])[0] / 5.0) ** 2)[:, None]
    ring = (bare[:, 0] > 0.95) & (on_ear[:, 0] > 0.15) & (q[:, 0] > 0)
    move = move * (1 - on_ear) + on_ear * move[ring].mean(0) * np.c_[np.sign(q[:, 0]), np.ones((len(q), 2))]
    out = np.zeros_like(points)
    out[use] = move * k
    return follow(points, marks, out, skin)


def _nod(q, degrees):
    """Кивок вокруг выемки над козелком: плюс это лоб назад."""
    c, s = np.cos(np.radians(degrees)), np.sin(np.radians(degrees))
    return np.c_[q[:, 0], q[:, 1] * c + q[:, 2] * s, q[:, 2] * c - q[:, 1] * s]


def _toward(q, sex, head, glabella):
    """Насколько точки кожи (миллиметры от козелковой выемки) не дошли до живого свода."""
    long, broad, tall, _, reach = head
    ours, q = q, _nod(q, -PITCH)
    front, back, up = (reach + glabella) / FRONT, (long - reach - glabella) / BACK, tall / TALL
    height, deep = q[:, 1] / up, np.where(q[:, 2] > 0, front, back)
    v = np.c_[q[:, 0] / (broad / BROAD), height, q[:, 2] / deep] - MIDDLE
    far = np.maximum(np.linalg.norm(v, axis=1), 1e-6)
    ray = v / far[:, None]
    rise, turn = np.degrees(np.arcsin(np.clip(ray[:, 1], -1, 1))), np.degrees(np.arctan2(np.abs(ray[:, 0]), ray[:, 2]))
    bulge = FOREHEAD[sex] * np.exp(-((rise - 38) / 22) ** 2 - (turn / 50) ** 2)
    move = _nod(ray * (_vault.ev(rise, turn) + bulge - far)[:, None] * np.c_[np.full(len(q), broad / BROAD), np.full(len(q), up), deep], PITCH)
    q, height = ours, ours[:, 1] / up
    # Лоб начинается над бровью, у виска сразу за хвостом брови, сбоку свод кончается у скуловой дуги, сзади сходит на нет к шее.
    angle = np.degrees(np.arctan2(np.abs(q[:, 0]), q[:, 2] - 18))
    behind = ramp(92, 112, angle)
    share = (behind + (1 - behind) * ramp(28, 44, height)) * np.maximum(ramp(60, 76, height), ramp(34, 48, turn)) * ramp(-42, 2, rise)
    return np.clip(share[:, None] * move, -12, 12)


def brow(sex, people, up):
    """Середина лба на такой высоте над переносицей: на сколько миллиметров она впереди."""
    return np.interp(up, UP, FRONT_LINE[sex, people])


def ridge(points, marks, sex, people, k):
    """Сдвиги, которые кладут спинку носа на линию средних живых лиц. Переносица и кончик стоят на месте, бока носа идут за спинкой."""
    root, tip = points[marks.root], points[marks.tip]
    use = np.flatnonzero(_outer(len(points)) & (np.abs(points[:, 0]) < 13 * k) & (points[:, 1] < root[1]) & (points[:, 1] > tip[1]) & (points[:, 2] > root[2] - 16 * k))
    far = (root[1] - points[use, 1]) / (root[1] - tip[1])
    middle = np.array(sorted((points[v, 1], points[v, 2]) for v in marks.middle if tip[1] - 2 * k < points[v, 1] < root[1] + 2 * k and points[v, 2] > root[2] - 6 * k)).T
    off = root[2] + (tip[2] - root[2]) * far + np.interp(far, RIDGE_AT, RIDGE[sex, people]) * k - np.interp(points[use, 1], *middle)
    move = np.zeros_like(points)
    move[use, 2] = off * (1 - ramp(2, 12, np.abs(points[use, 0]) / k)) * ramp(0, 0.12, far) * (1 - ramp(0.85, 1, far))
    return move


def brows(points, marks, sex, people, k):
    """Сдвиги, которые кладут лоб и надбровье на форму средних живых лиц этого народа. Глаза, веки и нос остаются на месте."""
    skin = _outer(len(points)) & (marks.neutral[:, 1] > 5.5)
    use = np.flatnonzero(skin & (marks.neutral[:, 1] > 7.25) & (marks.neutral[:, 2] > 0.3) & (marks.lobe < 0.05))
    nose = (points[marks.base] - points[marks.root]) / k
    lean = np.tan(np.arctan2(nose[2], -nose[1]) - np.radians(CHORD[sex, people]))  # насколько иначе стоит эта голова
    q = (points[use] - points[marks.root] * [0, 1, 1]) / k
    # На каждой высоте лоб это дуга вокруг оси головы. Сдвигаем кожу к этой дуге по лучам: у виска она смотрит вбок, и сдвиг вперёд смял бы её.
    wide, high, turn = np.arange(0, 56.0), np.arange(0, 76.0, 3), np.arange(0, 47.0)
    relief = RectBivariateSpline(ROWS, ASIDE, np.array(RELIEF[sex, people]), kx=1, ky=2)
    ahead = (np.interp(high, UP, FRONT_LINE[sex, people]) - lean * high)[:, None] + relief(np.clip(high, 5, 60), wide) + AXIS
    want = np.array([np.interp(turn, np.degrees(np.arctan2(wide, row)), np.hypot(wide, row)) for row in ahead])
    side, up = np.abs(q[:, 0]), q[:, 1]
    far, angle = np.hypot(side, q[:, 2] + AXIS), np.degrees(np.arctan2(side, q[:, 2] + AXIS))
    off = RectBivariateSpline(high, turn, want, kx=1, ky=2).ev(np.clip(up, 0, 75), np.minimum(angle, 46)) - far
    # Над глазом кожа начинает идти за дугой выше складки века, у середины сразу от переносицы. За виском и у волос сдвиг сходит на нет.
    off *= ramp(3, 11, up + 8 * (1 - ramp(4, 12, side))) * (1 - ramp(54, 74, up)) * (1 - ramp(46, 62, angle))
    # Сдвиг почти не сглаживаем: мелкие складки у бровей от голов MakeHuman хмурили мужчин, живой лоб их не знает.
    near, who = cKDTree(q).query(q, k=12)
    w = np.exp(-(near / 1.5) ** 2)
    off = (off[who] * w).sum(1) / w.sum(1) * k
    move = np.zeros_like(points)
    move[use, 0] = off * np.sin(np.radians(angle)) * np.sign(q[:, 0])
    move[use, 2] = off * np.cos(np.radians(angle))
    return follow(points, marks, move, skin)


def soften(points, marks, k):
    """Сдвиги, которые убирают уступы там, где сходятся участки с разными источниками: у виска за хвостом брови и под затылком."""
    q = (points - points[marks.tragus].mean(0) * [0, 1, 1]) / k
    side, up, ahead = np.abs(q[:, 0]), q[:, 1], q[:, 2]
    temple = ramp(40, 54, side) * ramp(18, 32, up) * (1 - ramp(62, 80, up)) * ramp(8, 24, ahead) * (1 - ramp(72, 88, ahead))
    nape = 0.5 * np.exp(-((up + 2) / 32) ** 2) * (1 - ramp(-52, -30, ahead))
    skin = (1 - ramp(0.02, 0.2, marks.lobe)) * _outer(len(points))
    # Складку под затылком простое сглаживание заполняет, а выпуклый висок усаживает: он становился уже на пять миллиметров. Поэтому у виска
    # каждый шаг внутрь тут же возвращаем таким же шагом наружу (Таубин, 1995): уступ уходит, ширина остаётся.
    inward, outward = (np.maximum(temple, nape) * skin)[:, None], (temple * skin)[:, None]
    now = points
    for _ in range(24):
        now = now + 0.60 * inward * (marks.around @ now - now)
        now = now - 0.63 * outward * (marks.around @ now - now)
    return follow(points, marks, now - points, _outer(len(points)) & (marks.neutral[:, 1] > 5.5))


def sides(points, marks, sex, k):
    """Сдвиги щёк и челюсти у европейской основы: с неё и снята форма."""
    return follow(points, marks, _sides(len(points))[sex][1] * k, _outer(len(points)) & (marks.neutral[:, 1] > 5.5))


def alike(points, marks, sex, pattern, wider, malar, much=1.0):
    """То же для основы с другими размерами лица. Щека и челюсть у всех людей устроены одинаково, поэтому берём их у pattern
    (европейская основа того же пола), расширяем в wider раз и вшиваем в это лицо: край участка остаётся своим, а середина
    повторяет образец. malar: места скулы и насколько каждое у этого народа выступает иначе. much: какая доля формы берётся."""
    share = _sides(len(points))[sex][0]
    skin = _outer(len(points)) & (marks.neutral[:, 1] > 5.5)
    like = pattern * [wider, 1, 1]
    inside = np.flatnonzero(skin & (share > 0.02))
    near = cKDTree(marks.neutral[inside]).query(marks.neutral)[0]
    ring = np.flatnonzero(skin & (share <= 0.02) & (near < 0.16))
    ring = ring[np.argsort(marks.neutral[ring, 1])][:: max(len(ring) // 260, 1)]
    at, shift = [like[ring]], [points[ring] - like[ring]]
    for ids, d in malar:
        for side in (ids, mh.mirror()[ids]):
            at.append(like[side].mean(0)[None]), shift.append((points[marks.base] - pattern[marks.base] + [0, 0, d])[None])
    at, shift = np.vstack(at), np.vstack(shift)
    _, first = np.unique(at.round(4), axis=0, return_index=True)
    sewn = like[inside] + RBFInterpolator(at[first], shift[first], kernel="linear", degree=1, smoothing=1e-3)(like[inside])
    move = np.zeros_like(points)
    move[inside] = (sewn - points[inside]) * (np.clip(share[inside] * 1.25, 0, 1) * much)[:, None]
    return follow(points, marks, move, skin)

"""Форма живой головы: свод черепа, щёки и челюсть.

Обмеры дают расстояния между точками, а какая кожа между ними, не говорят. От голов MakeHuman там оставалось чужое: затылок торчал
вверх и назад, женский лоб был скошен, скула выпирала бугром, бок лица за ней был вдавлен, а край челюсти терялся в шее. Отсюда
«инопланетный» профиль, «ужаленные» скулы и двадцатилетние, похожие на сорокалетних (владелец, 02.01.2027).

Свод снят с двух средних голов по томографии: ICBM152 2009c (152 взрослых, в среднем 25 лет; Фонов и др., 2011) и fsaverage (40
взрослых; Фишль и др., 1999). Они совмещены между собой и расходятся на 1–2 мм.
Щёки и челюсть сняты со средних лиц 109 европейцев 18–30 лет обычного веса, снятых стоя (Gugliotta, Marcolin и др., 2026, CC BY):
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


def _toward(q, sex, head, glabella):
    """Насколько точки кожи (миллиметры от козелковой выемки) не дошли до живого свода."""
    long, broad, tall, _, reach = head
    front, back, up = (reach + glabella) / FRONT, (long - reach - glabella) / BACK, tall / TALL
    height, deep = q[:, 1] / up, np.where(q[:, 2] > 0, front, back)
    v = np.c_[q[:, 0] / (broad / BROAD), height, q[:, 2] / deep] - MIDDLE
    far = np.maximum(np.linalg.norm(v, axis=1), 1e-6)
    ray = v / far[:, None]
    rise, turn = np.degrees(np.arcsin(np.clip(ray[:, 1], -1, 1))), np.degrees(np.arctan2(np.abs(ray[:, 0]), ray[:, 2]))
    bulge = FOREHEAD[sex] * np.exp(-((rise - 38) / 22) ** 2 - (turn / 50) ** 2)
    move = ray * (_vault.ev(rise, turn) + bulge - far)[:, None] * np.c_[np.full(len(q), broad / BROAD), np.full(len(q), up), deep]
    # Лоб начинается над бровью, сбоку свод кончается у скуловой дуги, сзади сходит на нет к шее.
    angle = np.degrees(np.arctan2(np.abs(q[:, 0]), q[:, 2] - 18))
    behind = ramp(92, 112, angle)
    share = (behind + (1 - behind) * ramp(30, 46, height)) * np.maximum(ramp(60, 76, height), ramp(48, 66, turn)) * ramp(-42, 2, rise)
    return np.clip(share[:, None] * move, -12, 12)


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

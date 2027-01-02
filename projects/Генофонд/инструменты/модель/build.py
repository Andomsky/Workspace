"""Собирает данные/человек.bin: сетку, регулировки, скелет, одежду и причёски.

Запуск из этой папки:
    pip install numpy scipy pillow pyyaml meshoptimizer moderngl scikit-image brotli
    python3 build.py

Точка готовой модели это взвешенная сумма точек MakeHuman (строка матрицы M). Поэтому
любая регулировка переносится на неё тем же умножением, в том числе на сглаженную
одежду и на суставы скелета.
"""
import ctypes
import hashlib
import json
import os
import pickle
import struct
import sys
from collections import Counter, defaultdict, deque
from concurrent.futures import ProcessPoolExecutor
from functools import partial
from pathlib import Path

import brotli
import meshoptimizer
import numpy as np
from scipy import sparse
from scipy.interpolate import RBFInterpolator
from scipy.spatial import cKDTree

import anatomy
import face
import features
import feet
import hair
import hands
import makehuman as mh
import muscles
import shade
import skeleton
import trunk
import wrinkles
from limbs import bony, human as human_limbs, rings_kept, sockets

OUT = Path(__file__).resolve().parents[2] / "данные" / "человек.bin"
SEXES, AGES, TYPES = ("female", "male"), ("baby", "child", "young", "old"), ("african", "asian", "caucasian")
IDEAL = 0.80                                            # доля «идеальных» пропорций в фигуре

# Обёртка meshoptimizer забыла описать аргументы этой функции.
_floats, _uints = ctypes.POINTER(ctypes.c_float), ctypes.POINTER(ctypes.c_uint)
_simplify = meshoptimizer.simplifier.lib.meshopt_simplifyWithAttributes
_simplify.argtypes = [_uints, _uints, ctypes.c_size_t, _floats, ctypes.c_size_t, ctypes.c_size_t, _floats,
                      ctypes.c_size_t, _floats, ctypes.c_size_t, ctypes.POINTER(ctypes.c_ubyte), ctypes.c_size_t,
                      ctypes.c_float, ctypes.c_uint, _floats]
_simplify.restype = ctypes.c_size_t


# Кто делает какой ползунок. Лицо, жир и старение: features.py, кости тела: skeleton.py, грудь: trunk.py. Губы лепит
# engine/src/lips.rs. Имена те же, что в core/src/sliders.rs, это проверяет тест движка. Регулировок MakeHuman здесь больше нет.
SLIDERS = [*features.SHAPES, *skeleton.SLIDERS, "breast"]

# От MakeHuman остались головы и тела, из которых выведена нейтральная сетка, и вот эти поправки к ним.
# Общая стилизация: крупнее глаза, мягче черты. Добавляется всем.
STYLE = [
    ("eyes/@-eye-scale-incr", 0.55), ("eyes/@-eye-height2-incr", 0.12),
    ("cheek/@-cheek-inner-incr", 0.35), ("nose/nose-scale-horiz-decr", 0.12), ("mouth/mouth-scale-horiz-incr", 0.35),
]
# Половые различия черепа. У женщин лоб круглее, надбровья гладкие, подбородок острее; у мужчин надбровные дуги и углы челюсти
# выступают, лоб скошен.
SKULL = {
    "female": [("forehead/forehead-nubian-incr", 0.30), ("eyebrows/eyebrows-trans-backward", 0.35), ("chin/chin-width-decr", 0.30),
               ("chin/chin-bones-decr", 0.30), ("cheek/@-cheek-volume-incr", 0.15)],
    "male": [("eyebrows/eyebrows-trans-forward", 0.22), ("forehead/forehead-trans-backward", 0.18), ("chin/chin-width-incr", 0.35),
             ("chin/chin-bones-incr", 0.30), ("chin/chin-prominent-incr", 0.20), ("neck/neck-scale-horiz-incr", 0.20)],
}


def combine(spec):
    """Сумма регулировок MakeHuman. «@» в имени означает обе стороны лица или тела."""
    total = np.zeros_like(mh.BASE)
    for name, strength in spec:
        for side in ("l", "r") if "@" in name else ("",):
            total += strength * mh.target(name.replace("@", side))
    return total


def slider_shapes(neutral, key):
    """Смещения всех точек на концах ползунка: при 0 и при 100. None, если с этой стороны ничего нет."""
    if key in skeleton.SLIDERS:
        return skeleton.slider(neutral, key)
    if key == "breast":
        return trunk.breast(neutral)
    return features.slider(neutral, key)


# --- Формы целиком: пол, возраст, тип внешности, полнота, мускулы -----------------------

def universal(sex, age, muscle, weight):
    delta = mh.target(f"macrodetails/universal-{sex}-{age}-{muscle}muscle-{weight}weight").copy()
    if age != "baby":
        delta += IDEAL * mh.target(f"macrodetails/proportions/{sex}-{age}-{muscle}muscle-{weight}weight-idealproportions")
    return delta


def body_table(neutral, shapes):
    """Объём тела в литрах при собственном росте формы: по полноте 0..100 и мускулам 0..100."""
    tris, body, table = triangles(mh.quads("body")), np.unique(mh.quads("body")), []
    for sex in SEXES:
        for age in AGES:
            volumes = []
            for weight in (0, 25, 50, 75, 100):
                for muscle in (0, 50, 100):
                    thin, fat, strong = figure(weight, muscle, sex)
                    v = neutral + shapes[f"base-{sex}-{age}"] + thin * shapes[f"thin-{sex}-{age}"] \
                        + fat * shapes[f"fat-{sex}-{age}"] + strong * shapes.get(f"muscle-{sex}-{age}", 0)
                    a, b, c = (v[tris[:, k]] for k in range(3))
                    volumes.append(round(abs(np.einsum("ij,ij->", a, np.cross(b, c))) / 6, 2))
            y = (neutral + shapes[f"base-{sex}-{age}"])[body, 1]
            table.append([round(float(y.max() - y.min()), 4), volumes])
    return table


# Полнота 0, 50 и 100 в долях формы «полный» (минус: форма «худой»), мускулы 0 и 100.
FIGURE = {"female": [-0.72, 0.16, 1.3], "male": [-0.72, 0.05, 1.15], "muscle": [-0.35, 1.0]}


def figure(weight, muscle, sex):
    """Ползунки полноты и мускулов -> силы форм «худой», «полный», «сильный». То же в engine/src/shape.rs."""
    fat = np.interp(weight, [0, 50, 100], FIGURE[sex])
    return max(-fat, 0), max(fat, 0), np.interp(muscle, [0, 50, 100], [FIGURE["muscle"][0], 0, FIGURE["muscle"][1]])


# Во сколько раз изменить размеры лица младенца (1 год) и ребёнка (12 лет) из MakeHuman, чтобы они
# стали как в жизни. Там дети это взрослые в уменьшении: голова мала, глаза посажены тесно, рот узкий,
# носа почти нет. Числа это доля взрослого размера по замерам Фаркаша (KNOWLEDGE.md), делённая на
# ту, что была в модели. Проверка: cargo run --release -p genofond-engine --example ages.
# Глаза оставлены чуть крупнее замеров: так просил владелец, и так читается детское лицо.
GROWN = {
    #                    череп: ширина, длина, высота | лицо: высота, низ, скулы, челюсть | глаза: внутри, снаружи | нос: высота, ширина, вылет | рот, губа | ухо: длина, ширина
    ("male", "baby"): dict(wide=1.12, long=1.20, tall=1.14, face=1.16, low=1.18, cheeks=1.09, jaw=1.08, inner=1.42, outer=1.14, nose=1.05, nostrils=0.96, tip=1.62, mouth=1.27, lip=1.03, ear=1.09, earwide=1.03),
    ("female", "baby"): dict(wide=1.11, long=1.13, tall=1.16, face=1.08, low=1.08, cheeks=1.05, jaw=0.92, inner=1.25, outer=1.10, nose=1.01, nostrils=0.93, tip=1.56, mouth=1.20, lip=0.99, ear=1.03, earwide=1.05),
    ("male", "child"): dict(wide=0.98, long=1.02, tall=1.01, face=1.04, low=1.05, cheeks=0.96, jaw=1.02, inner=1.05, outer=0.99, nose=1.01, nostrils=0.95, tip=1.26, mouth=1.14, lip=0.98, ear=1.03, earwide=1.00),
    ("female", "child"): dict(wide=0.97, long=0.99, tall=1.06, face=1.04, low=1.02, cheeks=1.00, jaw=1.00, inner=1.02, outer=0.99, nose=1.07, nostrils=1.00, tip=1.32, mouth=1.16, lip=0.97, ear=1.12, earwide=1.07),
}
FACE_MARKS = {
    "n": (0, 7.39, 1.41), "sn": (0, 6.93, 1.50), "gn": (0, 6.30, 1.25), "pg": (0, 6.42, 1.42), "prn": (0, 7.02, 1.59), "sto": (0, 6.73, 1.44), "ls": (0, 6.80, 1.50), "li": (0, 6.64, 1.47),
    "v": (0, 8.45, 0.50), "front": (0, 7.80, 1.36), "back": (0, 7.70, -0.52), "nape": (0, 7.05, -0.35), "crown": (0, 8.25, -0.15),
    "eu": (0.75, 7.85, 0.35), "side": (0.62, 8.08, 0.45), "ft": (0.60, 7.62, 0.95), "zy": (0.70, 7.12, 0.70), "cheek": (0.55, 6.90, 0.98), "apple": (0.40, 7.02, 1.14), "go": (0.62, 6.52, 0.45), "chinside": (0.30, 6.42, 1.22),
    "en": (0.145, 7.36, 1.28), "ex": (0.445, 7.375, 1.12), "lidup": (0.29, 7.455, 1.27), "liddown": (0.29, 7.325, 1.24), "brow": (0.25, 7.58, 1.34), "al": (0.17, 7.00, 1.38), "ch": (0.215, 6.75, 1.36),
}


def like_a_child(points, neutral, k, corners):
    """Двигает точки лица на новые места, а кожу между ними тянет плавно. Ниже шеи ничего не меняется."""
    face = np.arange(13380)
    at = {name: face[np.linalg.norm(neutral[face] - np.array(v), axis=1).argmin()] for name, v in FACE_MARKS.items()} | dict(zip(("en", "ex"), corners))
    p = {name: points[i] for name, i in at.items()}
    ears = np.flatnonzero((mh.uv_mask("ears") > 0.6) & (neutral[:, 0] > 0))
    ears = ears[ears < 13380]
    root = points[ears].mean(0) * [1, 1, 1]                                     # середина уха: от неё считаем глубину
    # Высота: от подбородка вверх, у низа лица, носа и черепа доли свои.
    ys = np.array([p["gn"][1], p["sn"][1], p["n"][1], p["v"][1]])
    low, nose = (ys[1] - ys[0]) * k["low"], (ys[2] - ys[1]) * k["nose"]
    fit = (ys[2] - ys[0]) * k["face"] / (low + nose)                            # низ и нос вместе дают высоту лица
    new = ys[0] + np.array([0, low * fit, (low + nose) * fit, (low + nose) * fit + (ys[3] - ys[2]) * k["tall"]])
    up = lambda y: np.interp(y, ys, new) + np.where(y < ys[0], y - ys[0], 0) + np.where(y > ys[3], (y - ys[3]) * k["tall"], 0)
    deep = lambda z: root[2] + (z - root[2]) * k["long"]
    chin = lambda z: root[2] + (z - root[2]) * (0.5 * k["long"] + 0.5 * k["face"])
    to = {}
    for name, (x, y, z) in p.items():
        wide = {"eu": "wide", "side": "wide", "ft": "wide", "zy": "cheeks", "cheek": "cheeks", "apple": "cheeks", "go": "jaw", "chinside": "jaw", "en": "inner", "ex": "outer", "brow": "outer", "al": "nostrils", "ch": "mouth"}.get(name)
        to[name] = np.array([x * (k[wide] if wide else 1), up(y), (chin if name in ("gn", "pg", "sto", "li", "chinside", "go") else deep)(z)])
    lips = k["lip"] * fit
    for name in ("sto", "ls", "li", "ch"):
        to[name][1] = to["sn"][1] + (p[name][1] - p["sn"][1]) * lips
        to[name][2] = to["sn"][2] + (p[name][2] - p["sn"][2]) * (k["mouth"] if name == "ch" else 1)
    to["prn"][2] = to["sn"][2] + (p["prn"][2] - p["sn"][2]) * k["tip"]
    to["al"][2] = to["sn"][2] + (p["al"][2] - p["sn"][2]) * k["nose"]
    # Глаз сохраняет форму: растёт одинаково во все стороны вокруг своей середины.
    middle, size = (p["en"] + p["ex"]) / 2, (to["ex"][0] - to["en"][0]) / (p["ex"][0] - p["en"][0])
    centre = (to["en"] + to["ex"]) / 2
    for name in ("en", "ex", "lidup", "liddown"):
        to[name] = centre + (p[name] - middle) * size
    old, moved = [p[n] for n in to], [to[n] for n in to]
    for shift in ([0, 0, -0.14], [0.05, 0.05, -0.08], [-0.05, -0.05, -0.08]):    # само глазное яблоко
        old.append(middle + shift), moved.append(centre + np.array(shift) * size)
    base = np.array([root[0] * k["cheeks"], up(root[1]), root[2]])
    for i in ears[::max(len(ears) // 14, 1)]:                                    # ухо целиком
        old.append(points[i]), moved.append(base + (points[i] - root) * [1, k["ear"], k["earwide"]])
    for a in np.linspace(0, 2 * np.pi, 8, endpoint=False):                      # шея остаётся на месте
        for y, r in ((6.05, 0.55), (5.75, 0.75)):
            i = np.linalg.norm(neutral[:13380] - [r * np.sin(a), y, 0.25 + r * 0.9 * np.cos(a)], axis=1).argmin()
            old.append(points[i]), moved.append(points[i])
    old, moved = np.array(old), np.array(moved)
    old, moved = np.vstack([old, old * [-1, 1, 1]]), np.vstack([moved, moved * [-1, 1, 1]])
    old, first = np.unique(old.round(5), axis=0, return_index=True)
    field = RBFInterpolator(old, moved[first] - old, kernel="thin_plate_spline", smoothing=1e-3, degree=1)
    out = points.copy()
    head = neutral[:, 1] > 5.9
    fade = ramp(5.95, 6.35, neutral[head][:, 1])[:, None]
    out[head] += field(points[head]) * fade
    return out


def ramp(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def eye_corners(neutral):
    """Уголки левого глаза: крайние точки кромки век. Соседние точки не годятся, у них свой наклон."""
    body, kind = mh.quads("body"), mh.face_classes()
    head, inside = set(np.unique(body[kind == "head"])), np.unique(body[kind == "eye_cavity.L"])
    away = rings(neighbours(body), [v for v in inside if v in head])
    loop = [v for v, d in away.items() if v in head and d == 3 and neutral[v, 0] > 0]
    return min(loop, key=lambda v: neutral[v, 0]), max(loop, key=lambda v: neutral[v, 0])


def eye_slope(points, corners):
    """Наклон глазной щели и её ширина."""
    a, b = points[corners[0]], points[corners[1]]
    return (b[1] - a[1]) / (b[0] - a[0]), b[0] - a[0]


def tilted(points, neutral, corners, slope):
    """Сдвиг, который даёт глазам нужный наклон: у человека он один и тот же от рождения до старости."""
    now, width = eye_slope(points, corners)
    x, y = np.abs(neutral[:, 0]), neutral[:, 1]
    near = np.exp(-((x - 0.295) / 0.26) ** 2 - ((y - 7.40) / 0.22) ** 2) * (neutral[:, 2] > 0.6)
    near[13380:] = 0                                                            # само яблоко круглое, его не трогаем
    out = np.zeros_like(points)
    out[:, 1] = (slope - now) * width * np.clip((x - 0.295) / 0.30, -0.6, 0.6) * near
    return out


def same_tilt(points, neutral, corners, slope):
    """Поправка в два-три шага: поле у самых уголков чуть слабее, чем в середине."""
    shift = np.zeros_like(points)
    for _ in range(5):
        shift += tilted(points + shift, neutral, corners, slope)
    return shift


def flat_chest(points):
    """В MakeHuman на груди торчат острые бугорки, и точки в них лежат внахлёст: рисунок на них рвётся. Разглаживаем."""
    near, shift = neighbours(mh.quads("body")), points.copy()
    for side in (1, -1):
        ids = [i for i in np.flatnonzero(np.linalg.norm(points[:13380] - [side * 1.02, 3.88, 1.42], axis=1) < 0.20) if i in near]
        for _ in range(60):
            shift[ids] = [shift[list(near[i])].mean(0) for i in ids]
    return shift - points


def closed_eyes():
    """Сдвиг, который закрывает оба глаза."""
    return sum(mh.target(f"expression/units/{kind}/eye-{side}-closure") for kind in TYPES for side in ("left", "right")) / 3


def whole_shapes():
    """Словарь: имя -> смещения всех точек. Формы хранятся как разница с нейтральной."""
    return faces(*bodies())


def bodies():
    """Тела всех возрастов и народов. Лица взрослых здесь ещё прежние, своими их делает faces()."""
    style = combine(STYLE)
    shapes, full = {}, {}
    for sex in SEXES:
        for age in AGES:
            average = universal(sex, age, "average", "average")
            kinds = {k: mh.target(f"macrodetails/{k}-{sex}-{age}") for k in TYPES}
            middle = sum(kinds.values()) / 3
            softness = {"baby": 0.5, "child": 0.8, "young": 1.0, "old": 0.7}[age]
            grown = {"baby": 0.0, "child": 0.15, "young": 1.0, "old": 1.0}[age]        # черепа расходятся при взрослении
            narrow = 0.45 * mh.target("torso/measure-shoulder-dist-decr") if sex == "female" and age != "baby" else 0
            # Глаза дорастают раньше всего лица, поэтому у малышей они крупнее.
            eyes = {"baby": 0.75, "child": 0.25}.get(age, 0) * combine([("eyes/@-eye-scale-incr", 1.0)])
            full[sex, age] = average + middle + softness * style + eyes + narrow + grown * combine(SKULL[sex])
            for kind in TYPES[:2]:                      # третий тип: минус сумма первых двух
                shapes[f"{kind}-{sex}-{age}"] = kinds[kind] - middle
            shapes[f"thin-{sex}-{age}"] = universal(sex, age, "min", "min") - average
            shapes[f"fat-{sex}-{age}"] = universal(sex, age, "min", "max") - average
            if age in ("young", "old"):
                shapes[f"muscle-{sex}-{age}"] = 0.35 * universal(sex, age, "max", "average") \
                    + 0.65 * universal(sex, age, "max", "max") - average
    neutral = (full["female", "young"] + full["male", "young"]) / 2
    neutral += flat_chest(mh.BASE + neutral)
    here = mh.BASE + neutral
    corners = eye_corners(here)
    for sex, age in [*GROWN, ("male", "old"), ("female", "old")]:
        adult = mh.BASE + full[sex, "young"]
        child = mh.BASE + full[sex, age]
        if (sex, age) in GROWN:
            child = like_a_child(child, here, GROWN[sex, age], corners)
        child += same_tilt(child, here, corners, eye_slope(adult, corners)[0])
        full[sex, age] = child - mh.BASE
        for kind in TYPES[:2]:                          # у каждого народа наклон свой, но тоже один на всю жизнь
            own = f"{kind}-{sex}"
            shapes[f"{own}-{age}"] = shapes[f"{own}-{age}"] + same_tilt(child + shapes[f"{own}-{age}"], here, corners, eye_slope(adult + shapes[f"{own}-young"], corners)[0])
        print(f"глазная щель, {sex} {age}: {eye_slope(child, corners)[1] / eye_slope(adult, corners)[1]:.2f} от взрослой в единицах модели, см. growth::strength")
    # У полных MakeHuman кладёт жир сзади слишком высоко, и над ягодицами выходит полка.
    # Опускаем его: на пояснице меньше, на самих ягодицах больше.
    here = mh.BASE + neutral
    lower = np.interp(here[:, 1], [-1.9, -1.0, -0.3, 0.4, 1.1, 2.0, 2.8], [1.0, 1.5, 1.7, 1.2, 0.60, 0.62, 1.0])
    behind = np.clip((0.50 - here[:, 2]) / 0.45, 0, 1)
    for name in [n for n in shapes if n.startswith("fat-")]:
        back = shapes[name][:, 2] < 0
        shapes[name][back, 2] *= (1 + (lower - 1) * behind)[back]
    # Второй подбородок у полных женщин в MakeHuman висит полкой над тонкой шеей, и край у неё рваный.
    # Шея у них полнеет почти так же, как у мужчин: вся сразу.
    neck = np.interp(here[:, 1], [4.7, 5.2, 6.1, 6.4], [0, 1, 1, 0]) * np.clip((1.30 - np.hypot(here[:, 0], here[:, 2] - 0.15)) / 0.40, 0, 1)
    for age in AGES:
        shapes[f"fat-female-{age}"] += 0.7 * neck[:, None] * (shapes[f"fat-male-{age}"] - shapes[f"fat-female-{age}"])
    # То же с запястьем: у полных женщин у основания большого пальца торчал острый уголок. У мужчин там гладко.
    bones, table = mh.rig()
    order, wrists = [b[0] for b in bones], np.zeros(len(here))
    for side in "lr":
        start, end = (here[list(ids)].mean(0) for ids in bones[order.index(f"lowerarm_{side}")][2:])
        along = (here - start) @ (end - start) / ((end - start) @ (end - start))
        wrists += table[:, order.index(f"lowerarm_{side}")] * ramp(0.55, 0.95, along)
        wrists += sum(table[:, i] for i, name in enumerate(order) if name.endswith(f"_{side}") and name.split("_")[0] in ("hand", "thumb", "index", "middle", "ring", "pinky"))
    for age in AGES:
        shapes[f"fat-female-{age}"] += np.clip(wrists, 0, 1)[:, None] * (shapes[f"fat-male-{age}"] - shapes[f"fat-female-{age}"])
    # Плечи у полных женщин в MakeHuman узкие и покатые: от шеи до локтя выходила одна прямая. Полнота ложится и на
    # сами плечи, поэтому округлость у них как у мужчин, а суставы чуть шире, чем у стройных.
    joint = here[list(bones[order.index("upperarm_l")][2])].mean(0)
    cap = np.exp(-(((np.abs(here[:, 0]) - joint[0]) / 0.80) ** 2 + ((here[:, 1] - joint[1] + 0.15) / 0.75) ** 2 + ((here[:, 2] - joint[2]) / 0.90) ** 2) ** 2)
    for age in ("young", "old"):
        shapes[f"fat-female-{age}"] += cap[:, None] * (shapes[f"fat-male-{age}"] - shapes[f"fat-female-{age}"]) + 0.35 * mh.target("torso/measure-shoulder-dist-incr")
    # Грудь полных женщин MakeHuman опускает почти до пояса и разводит в стороны острыми углами, а вперёд она
    # не выступает. Вместо этого кладём на грудь ровный слой жира, как у мужчин, и на него свою чашку: самое
    # выпуклое место остаётся около середины плеча. Проверка: engine/src/shape.rs, тест про грудь.
    arms = sum(table[:, i] for i, name in enumerate(order) if name.split("_")[0] in ("upperarm", "lowerarm", "hand", "clavicle"))
    chest = np.exp(-((np.abs(here[:, 0]) - 0.80) / 0.95) ** 4 - ((here[:, 1] - 4.15) / 0.95) ** 4) * np.clip((here[:, 2] - 0.05) / 0.5, 0, 1) * np.clip(1 - arms, 0, 1)
    for age in ("young", "old"):
        shapes[f"fat-female-{age}"] += chest[:, None] * (shapes[f"fat-male-{age}"] - shapes[f"fat-female-{age}"])
    # Длину и обхват рук нейтрального тела не трогаем: на него опираются выкройка, волосы на теле и текстуры кистей.
    socket = sockets(here) + feet.ball(here)
    relief = anatomy.Anatomy(here[trunk.BODY]).heights(here)
    body_only = (1 - ramp(5.75, 6.25, here[:, 1]))[:, None]       # лицо и череп у народов свои, их скелет меняет только тело
    # Первым идёт молодой мужчина: с него лепим ступню, а остальным она достаётся в их размере.
    for sex, age in sorted(full, key=lambda k: k != ("male", "young")):
        delta = full[sex, age]
        delta = delta + skeleton.human(mh.BASE + delta, here, sex, age)
        delta = delta + cached(f"limbs-{sex}-{age}", [Path(human_limbs.__globals__["__file__"]).read_bytes(), delta.tobytes()], lambda: human_limbs(mh.BASE + delta, sex, age))
        if age in ("young", "old"):
            delta = delta + skeleton.shoulder_line(mh.BASE + delta, here, sex)
            torso = trunk.human(mh.BASE + delta, here, sex, age == "old")
            delta = delta + torso
            # Обычный человек стал стройнее, а полные остались такими же: владелец их уже одобрил. Живот и бока жир
            # возвращает на прежнее место.
            shapes[f"fat-{sex}-{age}"] = shapes[f"fat-{sex}-{age}"] - trunk.belly(here)[:, None] * torso
            names = [f"{kind}-{sex}-{age}" for kind in ("thin", "muscle", "fat")]
            usual, *forms = trunk.dressed(mh.BASE + delta, here, sex, relief, *(shapes[n] for n in names))
            delta = delta + usual
            usual, *forms = muscles.dressed(mh.BASE + delta, here, sex, age == "old", *forms)
            delta = delta + usual
            # Рука держится за туловище мышцами: у худого они тоньше, у сильного толще.
            joined = skeleton.shoulder_muscles(mh.BASE + delta, here, sex) * (0.8 if age == "old" else 1.0)
            delta = delta + joined
            forms = [forms[0] - 0.45 * joined, forms[1] + 0.12 * joined, forms[2]]
            # Худоба и сила у плеча переходят с руки на туловище плавно. На границе они обрывались, и у слабых плеч там лежала
            # складка, а у сильных стоял выступ. Сильная дельта ещё и вдвое тоньше, чем у MakeHuman: у него она как у культуриста.
            forms = [rounded_shoulder(here, f, 0.45 if k == 1 else 0.0) for k, f in enumerate(forms)]
            shapes |= dict(zip(names, forms))
        if (sex, age) == ("male", "young"):
            foot = feet.Foot(mh.BASE + delta)
        delta = delta + followed(here, hands.human(mh.BASE + delta, sex, age))
        if age != "baby":                                 # у годовалых стопа пухлая и плоская, такой она и должна быть
            delta = delta + followed(here, feet.human(mh.BASE + delta, sex, age, foot)[0])
        # Народы: голова своя, скелет по обмерам. Европейская голова остаётся как была, под неё подгоняем ширину и длину
        # черепа двух других, а основа это среднее всех трёх.
        own = {kind: skeleton.head_only(mh.BASE + full[sex, age], shapes[f"{kind}-{sex}-{age}"]) * (1 - body_only) for kind in TYPES[:2]}
        european = mh.BASE + delta - sum(own.values())
        own = {kind: move + skeleton.skull(mh.BASE + delta + move, here, sex, kind, european) for kind, move in own.items()}
        middle = (sum(own.values()) + european - mh.BASE - delta) / 3
        # Шея у народов при одном росте и весе одинаковая, разница 2–4 мм в обхвате (ANSUR II). У монголоидных женщин из MakeHuman она была
        # на 4 см толще, у негроидных на 2 см тоньше.
        same = np.interp(here[:, 1], [5.15, 5.55, 5.98, 6.38], [0, 1, 1, 0]) * (1 - ramp(0.95, 1.45, np.hypot(here[:, 0], here[:, 2] - 0.15))) * (1 - ramp(6.02, 6.22, here[:, 1]) * ramp(0.45, 0.80, here[:, 2]))
        for kind, move in own.items():
            shapes[f"{kind}-{sex}-{age}"] = (move - middle) * (1 - same[:, None] * [0.92, 0, 0.92]) + skeleton.people(mh.BASE + delta, here, sex, kind)
        delta = delta + middle
        for _ in range(2 if age in ("young", "old") else 0):      # с первого раза не хватает 5 мм
            delta = delta + skeleton.neck_base(mh.BASE + delta, here, sex)
        if age == "baby":                                 # остальным этот сустав уже поставила feet.human
            delta = delta + feet.ball(mh.BASE + delta)
        shapes[f"base-{sex}-{age}"] = delta + sockets(mh.BASE + delta) - neutral - socket
        # Жир прячет кости локтя, запястья и колена, у худых они торчат сильнее.
        shapes[f"fat-{sex}-{age}"] -= 0.55 * bony(mh.BASE + delta, age)
        if age in ("young", "old"):
            for form in ("fat", "muscle", "thin"):
                shapes[f"{form}-{sex}-{age}"] *= living(here, sex, form, wrists)[:, None]
            # Кисти и ступни полнеют, худеют и крепнут по-своему: слоями под кожей, а не регулировками MakeHuman.
            body = mh.BASE + delta
            shapes[f"fat-{sex}-{age}"] *= feet.slim_ankle(body, sex)[:, None]
            ours = np.maximum(hands.share(body), feet.human(body, sex, age, foot)[1])
            ours = np.where(SKIN_ONLY, ours, followed(here, np.repeat(ours[:, None] * SKIN_ONLY[:, None], 3, 1))[:, 0])
            for form, *own in zip(("thin", "muscle", "fat"), hands.layers(body, sex), feet.layers(body, sex, foot)):
                shapes[f"{form}-{sex}-{age}"] = shapes[f"{form}-{sex}-{age}"] * (1 - ours)[:, None] + followed(here, sum(own))
            # Грудь у полных: MakeHuman наращивает её вперёд на 3–5 см больше, чем у живых того же веса, и она торчала дальше
            # живота. У худых жир уходит и с груди. У полных женщин она ещё и тяжелее, вершина ниже.
            turn, y = trunk.chart(here)
            front = np.exp(-(turn / 62) ** 4) * (1 - ramp(0.02, 0.40, trunk._arms))
            shapes[f"fat-{sex}-{age}"][:, 2] -= (0.27 if sex == "female" else 0.15) * front * np.interp(y, [2.7, 3.4, 3.9, 4.5, 5.0, 5.4], [0, 0.85, 1, 0.80, 0.35, 0])
            if sex == "female":
                shapes[f"fat-{sex}-{age}"][:, 1] -= 0.36 * np.exp(-(turn / 46) ** 2 - ((y - 3.80) / 0.62) ** 2) * (1 - ramp(0.02, 0.40, trunk._arms))
                shapes[f"thin-{sex}-{age}"] += 1.1 * list(trunk.breast(here))[0]
                # У полных женщин грудь шире, а не только дальше: иначе обхват меньше живого на 5–7 см.
                aside = np.exp(-((turn - 62) / 24) ** 2 - ((y - 3.70) / 0.55) ** 2) * (1 - ramp(0.02, 0.30, trunk._arms))
                shapes[f"fat-{sex}-{age}"][:, 0] += 0.17 * np.sign(here[:, 0]) * aside
            # Последним выравниваем силуэт бёдер: у обычного человека и у каждой формы, значит, и у всех между ними.
            usual = hips_even(mh.BASE + delta, here, sex)
            shapes[f"base-{sex}-{age}"] += usual
            for form in ("fat", "muscle", "thin"):
                shapes[f"{form}-{sex}-{age}"] += hips_even(mh.BASE + delta + usual + shapes[f"{form}-{sex}-{age}"], here, sex)
        if age in ("baby", "child"):                      # у взрослых худоба сама открывает кость: см. muscles.py
            shapes[f"thin-{sex}-{age}"] += 0.40 * bony(mh.BASE + delta, age)
    return here, socket, shapes, corners


SKIN_ONLY = np.isin(np.arange(len(mh.BASE)), trunk.BODY[trunk.BODY < 13380])


def followed(here, moves):
    """Сдвиги кожи и суставов -> сдвиги всех точек: выкройка сапог и рукавов идёт за ближайшей кожей."""
    known = SKIN_ONLY | (np.abs(moves).sum(1) > 0)
    return np.where(known[:, None], moves, trunk.spread(here, moves, SKIN_ONLY))


def rounded_shoulder(here, form, less):
    """Сглаживает сдвиги формы вокруг плечевого сустава. less: на какую долю убавить их на самой дельте."""
    away = (np.abs(here) * [1, 0, 0] + here * [0, 1, 1] - [1.92, 4.78, 0.05]) / [0.95, 0.95, 1.15]
    near = np.exp(-np.linalg.norm(away, axis=1) ** 4)
    skin = np.isin(np.arange(len(here)), trunk.BODY[trunk.BODY < 13380])
    calm = smoothing(mh.quads("body"), 0.6 * near, 12) @ form
    cap = np.exp(-np.linalg.norm((np.abs(here) * [1, 0, 0] + here * [0, 1, 1] - [2.10, 5.00, 0.05]) / [0.62, 0.70, 0.85], axis=1) ** 4)
    calm = calm * (1 - less * cap)[:, None]
    return np.where(skin[:, None], calm, form + trunk.spread(here, calm - form, skin))


def hips_even(points, here, sex):
    """От талии до колена без ступенек: сначала гладим пах, потом ведём наружную линию одной дугой. Одежда идёт за кожей."""
    skin = np.zeros(len(points), bool)
    skin[trunk.BODY[trunk.BODY < 13380]] = True
    move = trunk.groin(points, here)
    move = move + trunk.hip_line(points + move, here, sex)
    return np.where(skin[:, None], move, trunk.spread(here, move, skin))


def living(here, sex, form, wrists):
    """Какая доля прибавки остаётся: MakeHuman полнит и качает не там, где живые люди (ANSUR II, 6068 человек).

    Верх спины у полных женщин уходил назад на 9 см, а поясница на 4: выходил горб. У живых жир там лежит ровно. Запястье от
    40 лишних килограммов толще всего на полтора сантиметра, а не на шесть, от силы не толстеет вовсе."""
    turn, y = trunk.chart(here)
    tip = {"fat": 0.28 if sex == "female" else 0.40, "muscle": 0.22, "thin": 0.70}[form]
    out = 1 - (1 - tip) * np.clip(wrists, 0, 1)
    if form == "fat":
        back = ramp(92, 138, turn) * (1 - ramp(0.10, 0.60, trunk._arms))
        keep = np.interp(y, [1.6, 2.2, 2.6, 3.0, 4.2, 4.8, 5.3, 5.7], [1, 0.78, 0.55, 0.50, 0.52, 0.58, 0.80, 1] if sex == "female" else [1, 0.95, 0.84, 0.82, 0.80, 0.82, 0.92, 1])
        out *= 1 - (1 - keep) * back
        if sex == "female":
            # Талия полнеет быстрее бёдер: 11,6 см в ширину против 8,5 на те же 44 кг. Без этого под ней выходил резкий уступ.
            out *= 1 + 0.55 * np.exp(-((turn - 86) / 34) ** 2) * ramp(1.55, 2.15, y) * (1 - ramp(2.9, 3.6, y)) * (1 - ramp(0.02, 0.40, trunk._arms))
    return out


def faces(here, socket, shapes, corners):
    """Лица: основа каждого народа по обмерам живых людей, полнота, худоба и сила своими слоями."""
    shapes = dict(shapes)
    marks = face.Marks(here, corners, mouth_rings()[1])
    # Старики подогнаны отдельно: у старых мужских голов MakeHuman подбородок длиннее людского на сантиметр и вдвое шире.
    like = {}
    for sex in SEXES:
        for age in ("young", "old"):
            own = {kind: shapes[f"{kind}-{sex}-{age}"] for kind in TYPES[:2]}
            own["european"] = -sum(own.values())
            whole, fits = here + socket + shapes[f"base-{sex}-{age}"], {}
            for kind in ("european", *TYPES[:2]):
                fits[kind] = face.whole(whole + own[kind], marks, sex, kind, closed_eyes(), age == "old", like.get(sex))
                like.setdefault(sex, whole + own[kind] + fits[kind])      # молодой европеец: устройство щёк и челюсти берут с него
            middle = sum(fits.values()) / 3
            shapes[f"base-{sex}-{age}"] = shapes[f"base-{sex}-{age}"] + middle
            for kind in TYPES[:2]:
                shapes[f"{kind}-{sex}-{age}"] = shapes[f"{kind}-{sex}-{age}"] + fits[kind] - middle
    # Основа взрослого сдвинулась, а наклон глаз у человека один на всю жизнь: подгоняем под него детей и стариков.
    for sex in SEXES:
        whole = lambda age, kind: here + socket + shapes[f"base-{sex}-{age}"] + (shapes[f"{kind}-{sex}-{age}"] if kind != "caucasian" else -sum(shapes[f"{k}-{sex}-{age}"] for k in TYPES[:2]))
        for age in ("baby", "child", "old"):
            fixes = {kind: same_tilt(whole(age, kind), here, corners, eye_slope(whole("young", kind), corners)[0]) for kind in TYPES}
            middle = sum(fixes.values()) / 3
            shapes[f"base-{sex}-{age}"] = shapes[f"base-{sex}-{age}"] + middle
            for kind in TYPES[:2]:
                shapes[f"{kind}-{sex}-{age}"] = shapes[f"{kind}-{sex}-{age}"] + fixes[kind] - middle
    flesh = face.Flesh(here)
    for age in ("young", "old"):
        shapes[f"base-female-{age}"] += flesh.grow(face.SLENDER, 1.0)
    for sex in SEXES:
        for age in AGES:
            for name, layer in face.LAYERS.items():
                key = f"{name}-{sex}-{age}"
                if key in shapes:
                    shapes[key] = shapes[key] * (1 - flesh.head)[:, None] + flesh.grow(layer, face.AMOUNT[name, sex] * face.CHILD.get(age, 1.0))
    return here + socket, shapes


# --- Геометрия -------------------------------------------------------------------------

def neighbours(faces):
    near = defaultdict(set)
    for f in faces:
        for a, b in zip(f, np.roll(f, -1)):
            near[a].add(b)
            near[b].add(a)
    return near


def rings(near, seeds):
    """Сколько рёбер от каждой точки до ближайшей из seeds."""
    dist = {v: 0 for v in seeds}
    queue = deque(seeds)
    while queue:
        a = queue.popleft()
        for b in near[a]:
            if b not in dist:
                dist[b] = dist[a] + 1
                queue.append(b)
    return dist


def border(faces):
    edges = Counter(tuple(sorted(e)) for f in faces for e in zip(f, np.roll(f, -1)))
    return sorted({v for edge, n in edges.items() if n == 1 for v in edge})


def triangles(q):
    return np.vstack([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])


def reduce(tris, shapes, count, hold=None):
    """Упрощает сетку до count треугольников, оставляя точки на своих местах. shapes: формы, которые
    важно сохранить. hold: какие точки убирать нельзя."""
    used, local = np.unique(tris, return_inverse=True)
    local = local.reshape(-1).astype(np.uint32)
    extra = np.hstack([s[used] - shapes[0][used] for s in shapes[1:]]).astype(np.float32)
    out = np.zeros(len(local), np.uint32)
    n = meshoptimizer.simplify_with_attributes(
        out, local, shapes[0][used].astype(np.float32), extra, np.full(extra.shape[1], 0.5, np.float32),
        vertex_lock=None if hold is None else hold[used].astype(np.uint8),
        target_index_count=int(count) * 3, target_error=1.0,
        options=meshoptimizer.SIMPLIFY_LOCK_BORDER)
    return used[out[:n].reshape(-1, 3)]


def smooth_split(quads, shapes):
    """Режет квадраты на треугольники по той диагонали, вдоль которой поверхность меньше ломается у всех форм сразу."""
    def crease(a, b, c, d):
        """Излом по диагонали a–c."""
        n = [np.cross(p[b] - p[a], p[c] - p[a]) for p in shapes], [np.cross(p[c] - p[a], p[d] - p[a]) for p in shapes]
        unit = [np.stack(x) / (np.linalg.norm(np.stack(x), axis=2, keepdims=True) + 1e-12) for x in n]
        return 1 - (unit[0] * unit[1]).sum(2).mean(0)
    a, b, c, d = np.asarray(quads).T
    first = crease(a, b, c, d) <= crease(b, c, d, a)
    one = np.where(first[:, None], np.stack([a, b, c], 1), np.stack([b, c, d], 1))
    two = np.where(first[:, None], np.stack([a, c, d], 1), np.stack([b, d, a], 1))
    return np.vstack([one, two])


def calm(tris, shapes):
    """Поворачивает рёбра там, где поверхность от этого ломается меньше, сразу у всех форм. Упрощение оставляло на кистях и ступнях
    узкие треугольники ребром к соседям: на гладкой подошве стоял вертикальный уступ."""
    tris, P, own = np.asarray(tris).copy(), np.stack(shapes, 1), {}

    def normal(t):
        n = np.cross(P[t[1]] - P[t[0]], P[t[2]] - P[t[0]])
        return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)

    def wide(t):
        """Высота к самому длинному ребру: у узкого треугольника почти ноль."""
        a = P[t]
        long = np.max([np.linalg.norm(a[k] - a[k - 1], axis=1) for k in range(3)], axis=0)
        return (np.linalg.norm(np.cross(a[1] - a[0], a[2] - a[0]), axis=1) / np.maximum(long ** 2, 1e-12)).min()

    bend = lambda n, m: float((1 - (n * m).sum(1)).clip(0).mean())
    N = [normal(t) for t in tris]
    for i, t in enumerate(tris):
        for k in range(3):
            own[t[k], t[(k + 1) % 3]] = i
    third = lambda i, a, b: next(v for v in tris[i] if v not in (a, b))
    for _ in range(12):
        gains, busy, turned = [], set(), 0
        for a, b in [e for e in own if e[0] < e[1] and (e[1], e[0]) in own]:
            i, j = own[a, b], own[b, a]
            c, d = third(i, a, b), third(j, a, b)
            if (c, d) in own or (d, c) in own:
                continue
            one, two = np.array([a, d, c]), np.array([d, b, c])
            if min(wide(one), wide(two)) < min(0.05, wide(tris[i]), wide(tris[j])):
                continue
            around = [N[k] if k is not None else None for k in (own.get(e) for e in ((c, b), (a, c), (d, a), (b, d)))]
            m1, m2 = normal(one), normal(two)
            cost = lambda n, m, sides: 2 * bend(n, m) + sum(bend(s, o) for s, o in zip(sides, around) if o is not None)
            gain = cost(N[i], N[j], (N[i], N[i], N[j], N[j])) - cost(m1, m2, (m2, m1, m1, m2))
            if gain > 0.004:
                gains.append((gain, a, b))
        for _, a, b in sorted(gains, reverse=True):
            i, j = own.get((a, b)), own.get((b, a))
            if i is None or j is None:
                continue
            c, d = third(i, a, b), third(j, a, b)
            if {a, b, c, d} & busy or (c, d) in own or (d, c) in own:
                continue
            for q, new in ((i, [a, d, c]), (j, [d, b, c])):
                for k in range(3):
                    own.pop((tris[q][k], tris[q][(k + 1) % 3]), None)
                tris[q] = new
                N[q] = normal(tris[q])
            for q in (i, j):
                for k in range(3):
                    own[tris[q][k], tris[q][(k + 1) % 3]] = q
            busy |= {a, b, c, d}
            turned += 1
        if not turned:
            break
    return tris


def flip_slivers(tris, points):
    """Убирает вырожденные треугольники: у такого все три точки почти на одной прямой, он ложится
    ребром к свету, и на гладкой коже видна складка. Поворачиваем его длинное ребро к соседу."""
    tris = np.asarray(tris).copy()
    normal = lambda t: np.cross(points[t[..., 1]] - points[t[..., 0]], points[t[..., 2]] - points[t[..., 0]])
    for _ in range(4):
        own, turned = {}, 0
        for i, t in enumerate(tris):
            for a, b in ((0, 1), (1, 2), (2, 0)):
                own[t[a], t[b]] = i
        sides = np.stack([np.linalg.norm(points[tris[:, a]] - points[tris[:, b]], axis=1) for a, b in ((0, 1), (1, 2), (2, 0))], 1)
        thin = np.linalg.norm(normal(tris), axis=1) / sides.max(1) ** 2 < 0.16          # высота меньше шестой части основания
        busy = set()
        for i in np.flatnonzero(thin):
            k = int(sides[i].argmax())
            a, b, c = tris[i][k], tris[i][(k + 1) % 3], tris[i][(k + 2) % 3]
            j = own.get((b, a))
            if j is None or i in busy or j in busy:
                continue
            d = next(v for v in tris[j] if v not in (a, b))
            old, new = normal(tris[j]), [np.array([a, d, c]), np.array([d, b, c])]
            fits = [n @ old > 0.5 * np.linalg.norm(n) * np.linalg.norm(old) for n in map(normal, new)]
            if all(fits) and (c, d) not in own and (d, c) not in own:
                tris[i], tris[j] = new
                busy |= {i, j}
                turned += 1
        if not turned:
            break
    return tris


# Середина ремня и половина его ширины, как в engine/src/waist.rs: чуть ниже пупка, на верху таза.
# По краям ремня на коже и ткани идут ровные ряды точек, иначе живот косо резал бы ремень.
BELT, HALF = 1.75, 0.18
BELT_EDGES = (BELT - HALF, BELT + HALF)
BOOT = -5.55                                            # верх сапога, как в шейдере


def divide(rows, faces, at):
    """Добавляет точки на рёбра. at(a, b): в какой доле ребра поставить точку, или None. Многоугольник
    с двумя новыми точками режется между ними, с одной делится веером от неё."""
    spots, out, size = {}, [], rows.shape[0]
    for face in faces:
        ring, new = [], []
        for k, a in enumerate(face):
            key = tuple(sorted((int(a), int(face[(k + 1) % len(face)]))))
            if key not in spots:
                t = at(*key)
                spots[key] = None if t is None else (size + sum(v is not None for v in spots.values()), t)
            ring.append(int(a))
            if spots[key]:
                new.append(len(ring))
                ring.append(spots[key][0])
        if len(new) == 2:
            i, j = new
            out += [tuple(ring[i:j + 1]), tuple(ring[j:] + ring[:i + 1])]
        elif new:
            n, i = len(ring), new[0]
            out += [(ring[i], ring[(i + k) % n], ring[(i + k + 1) % n]) for k in range(1, n - 1)]
        else:
            out.append(tuple(ring))
    made = sorted((v[0], *key, v[1]) for key, v in spots.items() if v)
    if not made:
        return rows, out
    _, a, b, t = map(np.array, zip(*made))
    return sparse.vstack([rows, sparse.diags(1 - t) @ rows[a] + sparse.diags(t) @ rows[b]]).tocsr(), out


def on_belly(points, low, high, wide=1.9):
    """Точки спереди и с боков туловища между этими высотами, без рук. wide: насколько вбок, в радианах."""
    side, y = np.abs(points[:, 0]), points[:, 1]
    return (y > low) & (y < high) & (side < np.interp(y, [2.0, 4.0], [1.95, 1.75])) & (np.arctan2(side, points[:, 2] - 0.3) < wide)


def belly_rows(N, rows, faces, spans, columns=None):
    """Живот у полных растягивается в несколько раз, а рядов точек в исходной сетке там мало.
    Делит его вертикальные рёбра пополам на каждом отрезке высот из spans (внизу, где живот
    круглится сильнее всего, дважды) и проводит ровные ряды по краям ремня. columns: между какими
    высотами разделить пополам ещё и горизонтальные рёбра."""
    P = rows @ N
    if columns:
        inside = on_belly(P, *columns, 9)
        rows, faces = divide(rows, faces, lambda a, b: 0.5 if inside[a] and inside[b] and np.hypot(*(P[a] - P[b])[[0, 2]]) > max(0.14, abs(P[a, 1] - P[b, 1])) else None)
        P = rows @ N
    for span in spans:
        inside = on_belly(P, *span)

        def half(a, b):
            d = np.abs(P[a] - P[b])
            return 0.5 if inside[a] and inside[b] and d[1] > 0.10 and d[1] > np.hypot(d[0], d[2]) else None

        rows, faces = divide(rows, faces, half)
        P = rows @ N
    return level_rows(N, rows, faces, BELT_EDGES, 2.0)


def level_rows(N, rows, faces, heights, wide):
    """Проводит через сетку ровные ряды точек на этих высотах, не дальше wide от середины тела."""
    for y in heights:
        P = rows @ N
        near = lambda p: abs(p[0]) < wide and abs(p[1] - y) < 0.6
        crossing = lambda a, b: (y - P[a][1]) / (P[b][1] - P[a][1]) if (P[a][1] - y) * (P[b][1] - y) < 0 \
            and min(abs(P[a][1] - y), abs(P[b][1] - y)) > 0.012 and near(P[a]) and near(P[b]) else None
        rows, faces = divide(rows, faces, crossing)
    return rows, np.array([(f[0], f[k], f[k + 1]) for f in faces for k in range(1, len(f) - 1)])


def needed(points):
    """Какие точки упрощать нельзя: ровные ряды по краям ремня и низ живота."""
    belt = (np.abs(points[:, 1:2] - BELT_EDGES) < 0.012).any(1) & (np.abs(points[:, 0]) < 2.0)
    return belt | on_belly(points, 0.15, 3.0)


class Mesh:
    """Набор точек модели (строки матрицы M) и части с треугольниками."""

    def __init__(self, neutral):
        self.neutral, self.rows, self.moves, self.parts = neutral, [], [], []
        self.attr = defaultdict(list)
        self.count = 0

    def add(self, name, matrix, tris, follow=None, **attr):
        """matrix: строки по точкам части; tris: номера внутри части. follow: за какими точками тела
        часть движется, если не за своими: так свободный подол раздаётся вместе с бёдрами под ним."""
        n = matrix.shape[0]
        self.rows.append(sparse.csr_matrix(matrix))
        self.moves.append(sparse.csr_matrix(matrix if follow is None else follow))
        if tris is not None:
            self.parts.append((name, np.asarray(tris) + self.count))
        for key in ("offset", "edge", "lips", "lids", "ears", "ao"):
            self.attr[key].append(np.broadcast_to(np.asarray(attr.get(key, float(key == "ao")), float), (n,)))
        self.count += n

    def pick(self, name, tris, **attr):
        """Часть из исходных точек MakeHuman без изменений."""
        used, local = np.unique(tris, return_inverse=True)
        m = sparse.csr_matrix((np.ones(len(used)), (np.arange(len(used)), used)), (len(used), len(mh.BASE)))
        self.add(name, m, local.reshape(-1, 3), **{k: v[used] if np.ndim(v) else v for k, v in attr.items()})


def smoothing(faces, strength, steps):
    """Матрица сглаживания без усадки (Таубин): шаг к соседям, затем чуть больший шаг обратно."""
    near, size = neighbours(faces), len(mh.BASE)
    rows, cols, vals = [], [], []
    for v, around in near.items():
        rows += [v] * (len(around) + 1)
        cols += [v, *around]
        vals += [-strength[v]] + [strength[v] / len(around)] * len(around)
    pull = sparse.csr_matrix((vals, (rows, cols)), (size, size))
    same = sparse.identity(size, format="csr")
    out = same
    for _ in range(steps):
        out = (same - 0.86 * pull) @ ((same + 0.82 * pull) @ out)
    return out


def hollows(N):
    """Затенение впадин на коже: на голове подробное и усиленное, на теле мягкое."""
    body, kind = mh.quads("body"), mh.face_classes()
    skin = triangles(body[np.isin(kind, ("head", "body", "hand.L", "hand.R", "foot.L", "foot.R"))])
    solid = np.vstack([skin, *(triangles(mh.quads(f"helper-{side}-eye")) for side in "lr")])
    normals, out = point_normals(N, skin), np.ones(len(N))
    ids = np.unique(skin)
    head, high = ids[N[ids, 1] > 5.0], N[solid][:, :, 1].min(1) > 4.4
    out[ids] = shade.open_sky(N, solid, N[ids], normals[ids], 0.045) ** 0.8
    fine = shade.open_sky(N, solid[high], N[head], normals[head], 0.016) ** 1.7
    part = ramp(5.1, 5.9, N[head, 1])
    out[head] = out[head] * (1 - part) + fine * part
    return out


def build_mesh(neutral, shapes):
    mesh, N = Mesh(neutral), neutral
    body, kind = mh.quads("body"), mh.face_classes()
    # Губы: 1 на линии рта, ровно 0.5 на краю красной каймы, 0 на щеке. Край по кольцам сетки ровный.
    _, ring, cavity = mouth_rings()
    lips = np.array([np.clip(1 - (ring[v] - 1) / 12, 0, 1) if v in ring else 0.0 for v in range(len(mh.BASE))])
    lips[cavity] = 1
    lids, ears = mh.uv_mask("eyelids"), mh.uv_mask("ears")
    masks = dict(lips=lips, lids=lids, ears=ears)
    # Формы, на которых упрощённая сетка обязана остаться похожей.
    bodies = [N] + [N + shapes[k] for k in ("fat-male-young", "base-male-old", "base-female-child", "base-female-young", "fat-female-young")]
    bodies += [N + 0.9 * shapes["fat-male-old"], pot_belly(N)]
    own = N + shapes["base-male-young"]
    bodies += [own, own + 0.72 * shapes["thin-male-young"], own + shapes["muscle-male-young"]]

    # Голова целиком. Изнанку век берём только у самого края, рот полностью: он тёмный внутри,
    # иначе между губами виден фон.
    head = kind == "head"
    head_points = set(np.unique(body[head]))
    keep = head.copy()
    for inner in ("eye_cavity.L", "eye_cavity.R"):
        faces = body[kind == inner]
        dist = rings(neighbours(faces), [v for v in np.unique(faces) if v in head_points])
        keep[kind == inner] = [min(dist[v] for v in f) < 2 for f in faces]
    mouth = body[kind == "mouth_cavity"]
    dist = rings(neighbours(mouth), [v for v in np.unique(mouth) if v in head_points])
    # Где губы сомкнуты, света нет: стык тёмный, дальше внутрь ещё темнее.
    out = rings(neighbours(body[head]), [v for v in np.unique(mouth) if v in head_points])
    masks["ao"] = np.array([np.interp(dist[v], [0, 1, 2], [0.12, 0.06, 0.0]) if v in dist
                            else np.interp(out.get(v, 9), [0, 1, 2, 3], [0.12, 0.30, 0.80, 1.0]) for v in range(len(mh.BASE))])
    hollow = cached("shade", [Path(shade.__file__).read_bytes(), N.tobytes()], lambda: hollows(N))
    # У уголков рта кожа в исходной сетке сложена гармошкой. Движок её расправляет (`lips.rs`), и тень от складок там рисовала крючок.
    for side in (1, -1):
        corner = N[max((v for v in ring if ring[v] == 7), key=lambda v: side * N[v, 0])]
        hollow = 1 - (1 - hollow) * (1 - 0.9 * ramp(0.20, 0.06, np.linalg.norm(N - corner, axis=1)) * (lips < 0.5))
    masks["ao"] *= hollow + (1 - hollow) * np.clip(1.5 * lips, 0, 1)      # губы на нейтральном лице приоткрыты, их не темним
    # Глубину рта собираем к его середине: иначе у стариков она прорывает впалые щёки.
    same = sparse.identity(len(mh.BASE), format="lil")
    rim = [v for v in dist if dist[v] == 1]
    for v, d in dist.items():
        if d >= 1:
            stay = 0.55 if d == 1 else 0.20
            same[v, v] = 0
            same[v, rim] = (1 - stay) / len(rim)
            same[v, v] += stay

    # Тело, кисти и ступни упрощаем слева и отражаем направо. Края между ними остаются общими,
    # и всё тело это одна сетка с головой: иначе на шее был бы виден шов.
    flip, left = mh.mirror(), N[body].mean(1)[:, 0] > 0
    parts = [triangles(body[keep]), reduce(triangles(mouth), bodies, 0.90 * len(mouth))]
    size = len(mh.BASE)
    grid, trunk = belly_rows(N, sparse.identity(size, format="csr"), body[(kind == "body") & left], [(0.0, 3.75), (0.35, 2.45)])
    # Каждой новой точке слева нужна пара справа. Точки на средней линии общие.
    twin = grid[size:].copy()
    twin.indices = flip[twin.indices]
    middle = np.array([(flip[grid[v].indices] == grid[v].indices).all() for v in range(size, grid.shape[0])])
    pair = np.where(middle, np.arange(size, grid.shape[0]), grid.shape[0] + np.arange(len(middle)))
    flip, grid = np.concatenate([flip, pair]), sparse.vstack([grid, twin]).tocsr()
    grown = [grid @ b for b in bodies]
    # На руках, ногах и туловище оставляем исходные квадраты целиком: по их кольцам суставы гнутся ровно, и в них
    # вылеплены локоть, колено, грудь, лопатки и ключицы. Упрощение рвало их на длинные клинья. Квадрат режем по той
    # диагонали, на которой он глаже. Квадраты живота, уже поделённые на ряды, остаются как поделены.
    ringed = np.zeros(grid.shape[0], bool)
    ringed[:size] = rings_kept()
    # Частые мелкие кольца на груди не нужны, их упрощаем.
    chest = (grown[0][:, 1] > -0.3) & (np.linalg.norm(np.abs(grown[0]) - [1.02, 3.88, 1.42], axis=1) > 0.17)
    held = needed(grown[0]) | ringed | chest
    for name, ratio, extra in (("body", 0.30, 1100), ("hand.L", 0.55, 0), ("foot.L", 0.50, 0)):
        faces = body[(kind == name) & left]
        tris, whole = triangles(faces), np.zeros(len(faces), bool)
        if name == "body":
            uncut = {tuple(sorted(t)) for t in trunk}
            whole = ringed[faces].all(1) | (chest[faces].all(1) & [tuple(sorted(f[:3])) in uncut and tuple(sorted(f[[0, 2, 3]])) in uncut for f in faces])
            ours = {tuple(sorted(np.delete(f, k))) for f in faces[whole] for k in range(4)}
            tris = np.array([t for t in trunk if tuple(sorted(t)) not in ours])
        half = reduce(tris, grown, 2 * (~whole).sum() * ratio + extra, held)
        half = np.vstack([half, smooth_split(faces[whole], bodies)]) if whole.any() else calm(half, grown)
        parts += [half, flip[half][:, ::-1]]
    used, local = np.unique(np.vstack(parts), return_inverse=True)
    mesh.skin_place = {int(v): mesh.count + k for k, v in enumerate(used)}
    skin = ((grid @ same.tocsr())[used], local.reshape(-1, 3))
    skin = (skin[0], flip_slivers(skin[1], skin[0] @ N))
    mesh.add("skin", *skin, **{k: (grid @ v)[used] for k, v in masks.items()})

    for side in "lr":
        mesh.pick(f"eye_{side}", triangles(mh.quads(f"helper-{side}-eye")))

    clothes(mesh, N, bodies, skin)
    underwear(mesh, N, bodies, skin)
    return mesh


def collar(N, deep):
    """«Трико» с вырезом у основания шеи. deep: сколько рядов у шеи срезать."""
    suit = mh.quads("helper-tights")
    neck = rings(neighbours(suit), [v for v in border(suit) if N[v, 1] > 5.5])
    return suit[[min(neck[v] for v in f) >= deep for f in suit]]


def cut(rows, tris, inside):
    """Режет сетку по линии inside = 0 и оставляет положительную часть. Новые точки лежат на рёбрах,
    поэтому край получается ровным. Возвращает строки матрицы, треугольники и точки края."""
    pairs, faces = {}, []

    def on_edge(a, b):
        key = (min(a, b), max(a, b))
        return pairs.setdefault(key, len(inside) + len(pairs))

    for tri in tris:
        keep = [inside[v] > 0 for v in tri]
        if all(keep):
            faces.append(tuple(tri))
        elif any(keep):
            shape = []
            for k in range(3):
                a, b = tri[k], tri[(k + 1) % 3]
                if inside[a] > 0:
                    shape.append(a)
                if (inside[a] > 0) != (inside[b] > 0):
                    shape.append(on_edge(a, b))
            faces += [(shape[0], shape[k], shape[k + 1]) for k in range(1, len(shape) - 1)]
    a, b = np.array(list(pairs)).T
    t = inside[a] / (inside[a] - inside[b])
    new = sparse.diags(1 - t) @ rows[a] + sparse.diags(t) @ rows[b]
    used, local = np.unique(np.array(faces), return_inverse=True)
    return sparse.vstack([rows, new]).tocsr()[used], local.reshape(-1, 3), np.flatnonzero(used >= len(inside))


def fewer(tris, rows, bodies, count, hold):
    """Упрощает часть одежды: номера внутри части, строки матрицы, сколько оставить треугольников
    и какие точки трогать нельзя."""
    small = reduce(np.asarray(tris), [rows @ b for b in bodies], count, hold(rows @ bodies[0]))
    used, local = np.unique(small, return_inverse=True)
    return used, local.reshape(-1, 3)


def onto_body(N, faces):
    """Сажает точки выкройки на кожу. Сама выкройка MakeHuman висит в 5-6 мм от тела."""
    ids = np.unique(faces)
    ids = ids[N[ids, 1] >= -5.4]                                     # сапоги держат форму сами
    whole = sparse.identity(len(N), format="csr")
    return replaced(whole, ids, onto(N[ids], whole, triangles(mh.quads("body")), N))


def onto(points, rows, tris, N):
    """Ближайшие к точкам места на поверхности (rows, tris) как строки матрицы. Точка ткани с такой
    строкой движется ровно так же, как кожа под ней: и от ползунков, и в любой позе."""
    P = rows @ N
    a, b, c = (P[tris[:, k]] for k in range(3))
    n = np.cross(b - a, c - a)
    area = (n ** 2).sum(1) + 1e-12
    near = cKDTree((a + b + c) / 3).query(points, k=24)[1]
    corners, shares = [], []
    for p, f in zip(points, near):
        u = (np.cross(c[f] - b[f], p - b[f]) * n[f]).sum(1) / area[f]
        w = (np.cross(a[f] - c[f], p - c[f]) * n[f]).sum(1) / area[f]
        share = np.clip(np.stack([u, w, 1 - u - w], 1), 0, 1)
        share /= share.sum(1, keepdims=True)
        spot = a[f] * share[:, :1] + b[f] * share[:, 1:2] + c[f] * share[:, 2:]
        k = ((spot - p) ** 2).sum(1).argmin()
        corners.append(tris[f[k]])
        shares.append(share[k])
    at = np.repeat(np.arange(len(points)), 3)
    return sparse.csr_matrix((np.concatenate(shares), (at, np.concatenate(corners))), (len(points), rows.shape[0])) @ rows


def replaced(rows, ids, new, share=None):
    """Ставит вместо строк ids новые, целиком или долей share."""
    keep = np.ones(rows.shape[0])
    keep[ids] = 0 if share is None else 1 - share
    part = sparse.csr_matrix((np.ones(len(ids)) if share is None else share, (ids, np.arange(len(ids)))), (rows.shape[0], len(ids)))
    return (sparse.diags(keep) @ rows + part @ new).tocsr()


def drape(faces, skin, strength, steps, bodies):
    """Ткань натягивается через впадины, а на выпуклостях лежит прямо на теле."""
    soft = smoothing(faces, strength, steps) @ skin
    above = np.zeros(len(mh.BASE))
    for shape in bodies:
        tight = skin @ shape
        above += ((soft @ shape - tight) * point_normals(tight, triangles(faces))).sum(1) / len(bodies)
    bridge = np.clip(above / 0.03, 0, 1)
    return (sparse.diags(bridge) @ soft + sparse.diags(1 - bridge) @ skin).tocsr()


def point_normals(points, tris):
    n = np.cross(points[tris[:, 1]] - points[tris[:, 0]], points[tris[:, 2]] - points[tris[:, 0]])
    out = np.zeros_like(points)
    for k in range(3):
        np.add.at(out, tris[:, k], n)
    return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)


def clothes(mesh, N, bodies, figure):
    """Туника, штаны и сапоги из сетки «трико» и вспомогательной юбки.
    Ремень делает движок: он должен лежать ровной петлёй на любом человеке."""
    suit = collar(N, 5)
    near, edge = neighbours(suit), border(suit)
    size = len(mh.BASE)
    from_edge = np.zeros(size)
    for v, d in rings(near, edge).items():
        from_edge[v] = d
    y = N[:, 1]
    arms = (y > 1.3) & (np.abs(N[:, 0]) > np.interp(y, [2.0, 4.0, 5.2], [2.0, 1.75, 1.9]))
    torso = (y > 0.7) | arms
    strength = np.where(torso, 0.75, 0.65) * np.clip(from_edge / 2, 0, 1)
    strength[y < -7.2] *= 0.6                                        # ступня держит форму
    skin = onto_body(N, suit)
    smooth = drape(suit, skin, strength, 16, bodies)
    # Одежда лежит на теле плотно: 5 мм на груди, 4 мм на плечах. Рукав от плеча свисает, а не обтягивает руку: иначе
    # плечо над ней торчало бы шаром. К манжете он сужается. Ворот почти касается кожи.
    sleeve = np.interp(np.abs(N[:, 0]), [1.75, 2.45, 3.1, 4.1, 4.5], [0.045, 0.125, 0.125, 0.075, 0.050])
    offset = np.where(torso & ~arms, 0.050, np.where(arms, sleeve, 0.040))
    offset = np.where(y > 4.4, offset * np.interp(from_edge, [0, 1, 2, 3], [0.35, 0.60, 0.85, 1.0]), offset)
    offset = np.where((y < -5.55) & ~arms, 0.095, offset)            # сапоги толще штанов
    offset = np.where(np.abs(N[:, 0]) > 4.3, 0.050, offset)          # манжеты
    centre = N[suit].mean(1)
    shirt = np.array([arms[f].any() or c[1] > 0.75 for f, c in zip(suit, centre)])
    # Брюки целые, с шагом, и доходят до пояса: в шаге подол поднимается, и под ним не должно быть голого тела.
    whole = sparse.identity(size, format="csr")
    # Туловище туники делим и поперёк: из длинных узких полосок ткань у ремня рвалась бы. Ряды чаще, чем через 2 см,
    # тоже нельзя: когда поясница гнётся, соседние меняются местами, и там появляются щёлочки.
    grid, tris = belly_rows(N, whole, suit[shirt], [(1.2, 4.35)], columns=(1.2, 4.6))
    # Под ремнём верх туники кончается, дальше идёт подол: иначе в шаге его клочки торчали бы из-под подола.
    low = grid @ N
    grid, tris, _ = cut(grid, tris, np.maximum(low[:, 1] - 1.42, np.abs(low[:, 0]) - 2.2))
    border_dist = edge_distance(N, suit[shirt], [v for v in edge if N[v, 1] > 1.3])
    used, local = np.unique(tris, return_inverse=True)
    some, small = fewer(local.reshape(-1, 3), (grid @ smooth)[used], bodies, 1.04 * shirt.sum() + 2300, needed)
    used = used[some]
    lie, collar_dist = (grid @ smooth)[used], (grid @ border_dist)[used]
    at = lie @ N
    tight = np.clip((1.0 - collar_dist) / 0.6, 0, 1) * (at[:, 1] > 4.4) * (np.abs(at[:, 0]) < 2)     # ворот лежит на коже
    ids = np.flatnonzero(tight > 0)
    lie = replaced(lie, ids, onto(at[ids], *figure, N), tight[ids])
    mesh.add("shirt", lie, small, offset=(grid @ offset)[used], edge=collar_dist)

    legs = suit[~arms[suit].any(1) & (centre[:, 1] < 2.0)]
    bare = np.interp(y, [-1.0, -0.4], [0, 1])                        # под туникой брюки лежат прямо на теле
    cloth = (sparse.diags(1 - bare) @ smooth + sparse.diags(bare) @ skin).tocsr()
    grid, tris = level_rows(N, whole, legs, (BOOT, BOOT + 0.13, BOOT + 0.36), 2.6)
    grid, tris, _ = cut(grid, tris, BELT - 0.09 - grid @ y)               # край спрятан под ремнём
    used, local = np.unique(tris, return_inverse=True)
    some, small = fewer(local.reshape(-1, 3), (grid @ cloth)[used], bodies, 1.25 * len(legs) + 130, lambda p: np.abs(p[:, 1] - BOOT - 0.18) < 0.22)
    used = used[some]
    mesh.add("trousers", (grid @ cloth)[used], small, offset=trousers(N, legs, grid @ N)[used], edge=9.0)

    # Подол туники: от пояса до середины бедра. Ряды юбки считаем от её верхнего края.
    skirt = mh.quads("helper-skirt")
    waist = [v for v in border(skirt) if N[v, 1] > 0]
    row = np.full(size, 99)
    for v, d in rings(neighbours(skirt), waist).items():
        row[v] = d
    hem = skirt[row[skirt].max(1) <= 8]
    waistband, smooth = smooth, smoothing(hem, np.where(np.isin(np.arange(size), border(hem)), 0.0, 0.5), 3)
    used, local = np.unique(triangles(hem), return_inverse=True)
    fall = edge_distance(N, hem, [v for v in np.unique(hem) if row[v] == 8])
    body = triangles(suit)
    corners = np.stack([(waistband @ N)[body[:, k]] for k in range(3)], 1)
    stick = lambda points: sparse.vstack([on_surface(p, corners, body, size) for p in points]) @ waistband
    grip = sparse.diags(np.interp(row[used], [1, 2, 3], [1.0, 0.7, 0.0]))     # верх подола прижат поясом
    under = stick(N[used])
    held = lambda grip: (sparse.identity(len(used)) - grip) @ smooth[used] + grip @ under
    # Точки тела под подолом, сглаженные по самому подолу: иначе он сложился бы между ног.
    follow = smoothing(hem, np.interp(row, [1, 5], [0.1, 0.6]), 8)[used][:, used] @ under
    grid, tris = belly_rows(N[used], sparse.identity(len(used), format="csr"), local.reshape(-1, 3), [])
    grid, tris, _ = cut(grid, tris, BELT + 0.06 - grid @ N[used, 1])     # край спрятан под ремнём
    mesh.add("skirt", grid @ held(grip), tris, grid @ follow, offset=0.062 + 0.008 * np.maximum(grid @ row[used] - 1, 0), edge=grid @ fall[used])


def underwear(mesh, N, bodies, figure):
    """Бельё: короткие штаны и короткая рубаха без рукавов. Лежит прямо на коже."""
    suit, y = collar(N, 1), N[:, 1]
    skin = onto_body(N, suit)
    side, back = np.abs(N[:, 0]), N[:, 2] < 0.35
    armhole = np.interp(y, [2.5, 3.6, 4.5, 5.0, 5.4], [2.05, 1.72, 1.44, 1.34, 1.32])
    # Лямка лежит на середине ключицы, пройма плавно уходит под руку. С широкой лямкой у края плеча верх сидел коробкой, а руки
    # казались приставленными («от рук как будто что-то не так к груди», владелец, 29.12).
    strap = np.interp(y, [2.5, 3.6, 3.85, 4.02, 4.18, 4.36, 4.60, 4.85, 5.15, 5.45], [2.05, 1.85, 1.74, 1.61, 1.47, 1.34, 1.235, 1.185, 1.17, 1.19])
    # Вырез меряем вбок, а не вверх: у лямки край почти отвесный, и по высоте он выходил рваным.
    behind, ahead = np.interp(y, [4.80, 5.00, 5.07, 5.20, 5.45, 5.75], [-1.0, 0, 0.42, 0.68, 0.80, 0.83]), np.interp(y, [4.40, 4.58, 4.66, 4.82, 5.10, 5.42, 5.75], [-1.0, 0, 0.30, 0.54, 0.72, 0.81, 0.83])
    inner = ahead + (behind - ahead) * ramp(0.62, 0.08, N[:, 2])       # на верху плеча перед и зад сходятся плавно, без волны
    # Детский комбинезон: из одного куска, без рукавов и застёжек, до колен. Ворот выше, чем у рубахи.
    high = np.where(back, np.interp(side, [0.0, 0.6, 0.92, 1.0], [5.25, 5.30, 5.7, 7]), np.interp(side, [0.0, 0.5, 0.90, 1.0], [5.02, 5.10, 5.7, 7]))
    # Пояс белья на бёдрах, ниже ремня: пупок открыт.
    linen = {"shorts": np.minimum.reduce([BELT_EDGES[0] - 0.02 - y, y + 2.02, 2.5 - side]),
             "top": np.minimum.reduce([y - 2.86, side - inner, strap - side]),
             "suit": np.minimum.reduce([y + 2.95, high - y, np.where(y > 1.3, armhole + 0.06 - side, 2.7 - side)])}
    snug = drape(suit, skin, np.full(len(N), 0.5), 4, bodies)
    loose = drape(suit, skin, np.full(len(N), 0.85), 16, bodies)       # свободная ткань тело не обрисовывает
    # Бретели узкие: без лишних точек они выходили рваной лентой.
    grid, tris = belly_rows(N, sparse.identity(len(N), format="csr"), suit, [(-0.1, 4.2), (4.2, 5.9, 9)], columns=(4.1, 5.9))
    for name, inside in linen.items():
        # Бельё не упрощаем: от этого край становится рваным, а рисуют его редко.
        rows, faces, rim = cut((grid @ (loose if name == "suit" else snug)).tocsr(), tris, grid @ inside)
        spots = rows @ N
        to_rim = cKDTree(spots[rim]).query(spots)[0]
        if name != "shorts":                                           # бретели и края лежат прямо на коже
            tight = np.clip((spots[:, 1] - 4.6) / 0.4, 0, 1) if name == "suit" else np.maximum(np.clip((spots[:, 1] - 4.4) / 0.4, 0, 1), np.clip(1.5 - to_rim / 0.25, 0, 1))
            ids = np.flatnonzero(tight > 0)
            rows = replaced(rows, ids, onto(spots[ids], *figure, N), tight[ids])
        # Комбинезон висит прямым мешком: на талии ткань дальше всего от тела, поэтому фигуру он не обрисовывает.
        away = np.interp(spots[:, 1], [-2.95, -0.8, 0.9, 1.7, 2.7, 3.3, 3.9, 4.6], [0.15, 0.13, 0.12, 0.26, 0.28, 0.15, 0.08, 0.05]) if name == "suit" else np.interp(spots[:, 1], [4.2, 4.8], [0.042, 0.022])
        if name == "shorts":
            # Льняные брэ: на бёдрах собраны шнурком, а штанины свободные и висят. Друг в друга не заходят.
            hang = np.interp(spots[:, 1], [-2.05, -1.2, -0.4, 0.4, 1.0, 1.55], [0.20, 0.17, 0.12, 0.075, 0.055, 0.042])
            away = np.minimum(hang, np.maximum(np.abs(spots[:, 0]) - 0.04, 0.03))
        mesh.add(name, rows, flip_slivers(faces, rows @ N), offset=away, edge=to_rim)


def trousers(N, faces, points):
    """Насколько брюки отстоят от тела в каждой точке. Штанина не обтягивает ногу, а падает с бедра
    почти прямо, поэтому у колена и над щиколоткой ткань дальше от ноги. У сапога она собрана
    напуском, в шагу провисает, а под туникой прилегает, чтобы не просвечивать сквозь подол."""
    x, y, z = np.abs(points[:, 0]), points[:, 1], points[:, 2]
    skin = N[triangles(faces)]
    skin = skin[skin[:, :, 0].min(1) > -1e-3]
    share = np.random.default_rng(1).dirichlet([1, 1, 1], (len(skin), 60))
    skin = np.einsum("tkc,tcd->tkd", share, skin).reshape(-1, 3)
    levels, turns = np.arange(-0.6, -5.75, -0.1), np.radians(np.arange(0, 360, 15))
    ways = np.stack([np.cos(turns), np.sin(turns)], 1)
    axis, reach = [], []
    for level in levels:
        ring = skin[np.abs(skin[:, 1] - level) < 0.07][:, [0, 2]]
        axis.append((ring.min(0) + ring.max(0)) / 2)
        reach.append(((ring - axis[-1]) @ ways.T).max(0) + 0.09)
    axis, reach = np.array(axis), np.array(reach)
    for k in range(1, len(levels)):                                  # к щиколотке штанина чуть сужается
        reach[k] = np.maximum(reach[k] - 0.02, reach[k - 1] - 0.0058)
    at = np.clip((levels[0] - y) / 0.1, 0, len(levels) - 1.001)
    row, part = at.astype(int), (at % 1)[:, None]
    from_axis = np.stack([x, z], 1) - axis[row] * (1 - part) - axis[row + 1] * part
    own = np.hypot(*from_axis.T)
    turn = np.degrees(np.arctan2(from_axis[:, 1], from_axis[:, 0])) % 360 / 15
    side, near = turn.astype(int) % 24, turn % 1
    ring = lambda k: reach[k, side] * (1 - near) + reach[k, (side + 1) % 24] * near
    loose = np.clip(ring(row) * (1 - part[:, 0]) + ring(row + 1) * part[:, 0] - own, 0.05, 0.42)
    loose = np.minimum(loose, np.maximum(x - 0.03, 0.02))            # штанины не заходят друг в друга
    loose = np.where((x < 0.45) & (y > -0.75), np.maximum(loose, np.interp(y, [-0.75, -0.40, -0.05, 0.15], [0.05, 0.20, 0.16, 0.03])), loose)
    loose = loose * np.interp(y, [-1.45, -1.05, -0.5], [1, 0.45, 0]) + np.interp(y, [-1.05, -0.5], [0, 0.01])
    loose = np.where((x < 0.30) & (np.abs(y + 0.3) < 0.25), 0.16, loose)
    tucked = np.interp(y, [BOOT, BOOT + 0.13, BOOT + 0.36, BOOT + 0.8], [0, 0, 1, 1])
    loose = np.interp(y, [BOOT, BOOT + 0.13], [0.125, 0.085]) * (1 - tucked) + np.maximum(loose, 0.15 * tucked) * tucked
    loose = np.minimum(loose, np.interp(y, [-0.5, 0.4], [0.42, 0.015]))      # у пояса лежат на теле, под подолом
    return np.where(y < BOOT + 0.005, np.interp(y, [BOOT - 0.32, BOOT - 0.28], [0.095, 0.125]), loose)


def edge_distance(N, faces, border_points):
    """Расстояние от точек части до её края (для каймы и маски). Край это ломаная, а не точки:
    иначе кайма шла бы волнами."""
    rim, chain = set(border_points), []
    for f in faces:
        chain += [(a, b) for a, b in zip(f, np.roll(f, -1)) if a in rim and b in rim]
    a, b = N[np.array(chain)].transpose(1, 0, 2)
    rim = np.concatenate([a + (b - a) * t for t in np.linspace(0, 1, 12)])
    out = np.full(len(N), 9.0)
    ids = np.unique(faces)
    out[ids] = cKDTree(rim).query(N[ids])[0]
    return out


def covered(mesh, rest, names, fade):
    """Насколько каждая точка кожи закрыта одеждой: 0 открыта, 1 далеко от края ткани."""
    skin = np.unique(np.vstack([t for n, t in mesh.parts if n == "skin"]))
    cloth = np.unique(np.vstack([t for n, t in mesh.parts if n in names]))
    faces = np.vstack([t for n, t in mesh.parts if n in names])
    spots = np.vstack([rest[cloth], rest[faces].mean(1)])
    edge = np.concatenate(mesh.attr["edge"])
    to_edge = np.concatenate([edge[cloth], edge[faces].mean(1)])
    d, i = cKDTree(spots).query(rest[skin], k=3)
    out = np.zeros(mesh.count)
    out[skin] = np.where(d[:, 0] < 0.42, np.clip(to_edge[i].mean(1) / fade, 0, 1), 0)
    return out


def on_surface(p, corners, faces, size):
    """Ближайшая к p точка поверхности как взвешенная сумма вершин."""
    a, b, c = corners[:, 0], corners[:, 1], corners[:, 2]
    n = np.cross(b - a, c - a)
    area = (n ** 2).sum(1) + 1e-12
    u = np.einsum("ij,ij->i", np.cross(c - b, p - b), n) / area
    v = np.einsum("ij,ij->i", np.cross(a - c, p - c), n) / area
    w = np.clip(np.stack([u, v, 1 - u - v], 1), 0, 1)
    w /= w.sum(1, keepdims=True)
    q = (corners * w[..., None]).sum(1)
    i = ((q - p) ** 2).sum(1).argmin()
    return sparse.csr_matrix((w[i], (np.zeros(3, int), faces[i])), (1, size))


# --- Причёски --------------------------------------------------------------------------

def eyelashes(neutral, rest, skin):
    """Полоски под картинку ресниц вдоль края верхнего и нижнего века (данные/ресницы.png).

    Край века это третье кольцо точек от глазницы: первые два утоплены в глаз. Полоска стоит прямо
    на этих точках и движется вместе с ними. u идёт от внутреннего угла к внешнему, v сверху вниз по картинке: корни верхних
    и нижних ресниц на строке 5 из 8."""
    tree = cKDTree(rest[skin])
    body, kind = mh.quads("body"), mh.face_classes()
    head, near_points = np.unique(body[kind == "head"]), neighbours(body)
    base, out, near, pull, look, faces, start = [], [], [], [], [], [], 0
    for side, sign in (("L", 1), ("R", -1)):
        hole = np.intersect1d(np.unique(body[kind == f"eye_cavity.{side}"]), head)
        ring = rings(near_points, hole)
        rim = neutral[[v for v in head if ring.get(v) == 3 and neutral[v, 0] * sign > 0]]
        x = np.abs(rim[:, 0])
        inner, outer = rim[x.argmin()], rim[x.argmax()]
        line = inner[1] + (outer[1] - inner[1]) * (x - x.min()) / np.ptp(x)
        for upper, rows in ((True, [0, 0.33, 0.67, 1.0]), (False, [0, 0.5, 1.0])):
            corner = (x == x.min()) | (x == x.max())
            root = rim[corner | ((rim[:, 1] > line) == upper)]
            root = root[np.abs(root[:, 0]).argsort()]
            length = 0.100 if upper else 0.060                            # полоса 10 и 6 мм
            u = np.r_[0, np.linalg.norm(np.diff(root, axis=0), axis=1).cumsum()]
            u /= u[-1]
            aside = np.stack([(u - 0.30) * 0.45 * sign, np.zeros(len(u)), np.zeros(len(u))], 1)
            d, i = tree.query(root, k=4)
            w = 1 / (d + 0.004) ** 2
            for r in rows:
                # Ресница растёт вперёд и только к кончику загибается: спереди видно лишь половину её длины.
                bend = np.array([0, 0.16 * r + 0.50 * r * r, 0.92 * r - 0.22 * r * r]) if upper else np.array([0, -0.30 * r - 0.16 * r * r, 0.85 * r - 0.10 * r * r])
                base.append(root + [0, 0, 0.004]), out.append((aside * r + bend) * length)
                near.append(skin[i]), pull.append(w / w.sum(1, keepdims=True))
                v = 5 / 8 * (1 - r) if upper else 5 / 8 + 3 / 8 * r            # корни на 30-й строке картинки из 48
                look.append(np.stack([u, np.full(len(u), v), np.ones(len(u)), np.ones(len(u))], 1))
            grid = np.arange(len(rows) * len(u)).reshape(len(rows), len(u))
            quads = np.stack([grid[:-1, :-1], grid[:-1, 1:], grid[1:, 1:], grid[1:, :-1]], -1).reshape(-1, 4)
            faces.append(triangles(quads) + start)
            start += grid.size
    return [np.vstack(x) for x in (base, out, near, pull, look, faces)]


def seams(neutral, place, blink):
    """Кромки век и губ: по ним движок сводит верх с низом ровно в одну линию, без щели и без наезда.

    Вокруг глаз и рта точки лежат кольцами. Для каждой кромки пишем её точки от угла до угла,
    для соседних точек их место вдоль кромки (u) и как сильно они идут за ней."""
    body, kind = mh.quads("body"), mh.face_classes()
    near, head = neighbours(body), set(np.unique(body[kind == "head"]))
    arcs, points = [], []
    for hole, (name, front, side_x) in enumerate((("eye_cavity.L", 3, 1), ("eye_cavity.R", 3, -1), ("mouth_cavity", 1, 0))):
        inside = set(np.unique(body[kind == name]))
        away = rings(near, [v for v in inside if v in head])
        ring = {v: d if v in head else -d for v, d in away.items() if (v in head and d < 14) or v in inside}
        loop = [v for v in ring if ring[v] == front]
        walk = [min(loop, key=lambda v: abs(neutral[v, 0]) if side_x else neutral[v, 0])]
        while len(walk) < len(loop):
            walk.append(next(v for v in near[walk[-1]] if ring.get(v) == front and v not in walk))
        far = max(range(len(walk)), key=lambda k: abs(neutral[walk[k], 0]) if side_x else neutral[walk[k], 0])
        halves = [walk[:far + 1], [walk[0]] + walk[:far - 1:-1]]
        outer_y = lambda half: np.mean([neutral[w, 1] for v in half[1:-1] for w in near[v] if ring.get(w) == front + 1])
        halves.sort(key=outer_y, reverse=True)                             # сначала верхняя кромка
        where, arcs_here = {}, []
        for side, half in enumerate(halves):
            u = np.r_[0, np.linalg.norm(np.diff(neutral[half], axis=0), axis=1).cumsum()]
            u /= u[-1]
            arcs_here.append([[place[v], round(float(t), 4)] for v, t in zip(half, u)])
            where |= {v: (side, t) for v, t in zip(half[1:-1], u[1:-1])}
        arcs.append(arcs_here)
        # Место вдоль кромки передаётся от кольца к кольцу, наружу и внутрь.
        for step in (1, -1):
            r = front
            while -5 < r < 13:
                for v in [v for v in ring if ring[v] == r + step]:
                    parents = [where[w] for w in near[v] if ring.get(w) == r and w in where]
                    if parents and v not in where:
                        side = round(np.mean([p[0] for p in parents]))
                        where[v] = side, float(np.mean([p[1] for p in parents if p[0] == side] or [parents[0][1]]))
                r += step
        pull = np.linalg.norm(blink, axis=1)
        for v, (side, u) in where.items():
            r = ring[v]
            if side_x == 0:
                w = np.interp(r, [-4, -3, -1, 1, 2, 3, 4, 5, 6, 7], [0, 0.3, 1, 1, 0.85, 0.6, 0.4, 0.2, 0.1, 0])
            elif r <= front:
                w = 1.0
            else:
                edge = [pull[a] for a in halves[side]]
                w = min(1, pull[v] / max(np.interp(u, [t for _, t in arcs_here[side]], edge), 0.02))
            if w > 0.01 and v in place:
                points.append([place[v], hole * 2 + side, r + 16, u * 65535, w * 65535])
    return arcs, np.array(points)


def mouth_rings():
    """На каком кольце вокруг рта лежит каждая точка головы: 0 внутри, 1 линия рта, 7 край красной каймы."""
    body, kind = mh.quads("body"), mh.face_classes()
    near, head = neighbours(body), set(np.unique(body[kind == "head"]))
    inside = [v for v in np.unique(body[kind == "mouth_cavity"])]
    away = rings(near, [v for v in inside if v in head])
    return near, {v: d for v, d in away.items() if v in head}, inside


def lip_columns(neutral, place):
    """Губы для движка (engine/src/lips.rs): столбцы точек от линии рта наружу, по кругу от левого
    угла по верхней губе к правому и назад по нижней."""
    near, ring, _ = mouth_rings()
    loop = [v for v in ring if ring[v] == 0]
    walk = [max(loop, key=lambda v: neutral[v, 0])]
    walk.append(max((v for v in near[walk[0]] if ring.get(v) == 0), key=lambda v: neutral[v, 1]))
    while len(walk) < len(loop):
        walk.append(next(v for v in near[walk[-1]] if ring.get(v) == 0 and v not in walk))
    columns = []
    for v in walk:
        column = [v]
        for r in range(1, 11):
            column.append(next(w for w in near[column[-1]] if ring.get(w) == r))
        columns.append([place[int(v)] for v in column])
    return columns


def pot_belly(N):
    """Тело с большим свисшим животом: на нём упрощённая сетка тоже должна остаться гладкой.
    Настоящий живот строит движок (engine/src/waist.rs), здесь его грубое подобие."""
    x, y, z = N[:, 0], N[:, 1], N[:, 2]
    r = np.maximum(np.hypot(x, z - 0.3), 1e-3)
    front = np.clip(np.cos(np.arctan2(np.abs(x), z - 0.3) * 0.85), 0, 1) ** 1.5 * (1 - fat_places(N)[:, 4])
    low = BELT_EDGES[1]
    t = np.clip((y - low) / (3.7 - low), 0, 1)
    a, b, c = 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t ** 2, t ** 3
    out, height = (a * 2.9 + b * 2.6) * front, low + (a * -1.6 + b * 0.6 + c * (3.7 - low))
    inside = (y > low) & (y < 3.7)
    lift = np.where(inside, (height - y) * front, 0)
    out = np.where(inside, out, 0)
    return N + np.stack([x / r * out, lift, (z - 0.3) / r * out], 1)


def fat_places(points):
    """Сколько каждой точке принадлежит каждому месту, где лежит жир. Порядок как в core/src/fat.rs:
    живот, бока и спина, бёдра, ягодицы, руки и голени, лицо и шея, грудь."""
    x, y, z = np.abs(points[:, 0]), points[:, 1], points[:, 2]
    step = lambda a, b, v: (lambda t: t * t * (3 - 2 * t))(np.clip((v - a) / (b - a), 0, 1))
    arm_line = np.interp(y, [1.3, 2.0, 4.0, 5.2], [2.2, 2.0, 1.75, 1.9])
    # Кисти висят на высоте таза, но дальше бёдер: без последнего условия пояс и живот тянули бы пальцы.
    limbs = np.maximum.reduce([step(-0.15, 0.20, x - arm_line) * step(0.4, 0.9, y), step(-3.3, -4.2, y), step(2.2, 2.6, x)])
    face = step(5.80, 6.35, y) * (1 - limbs)              # шея полнеет вместе с телом, а не вслед за щеками
    rest = 1 - limbs - face
    back, legs = step(0.50, 0.05, z), step(0.6, -0.8, y)
    # Ягодицы ниже пояса: прибавка выше дала бы острый козырёк вместо округлости.
    seat = back * step(1.0, 0.0, y) * step(-1.9, -0.9, y)
    # Живот перетекает в бока понемногу: с границей в шесть сантиметров втянутый живот и полные бока сходились бороздой.
    belly = (1 - back) * step(3.8, 2.6, y) * step(-1.1, 1.0, y) * step(1.70, 0.40, x)
    chest = (1 - back) * step(2.9, 3.6, y) * step(1.55, 1.15, x) * step(5.4, 4.9, y)
    other = np.clip(1 - seat - belly - chest, 0, 1)
    out = np.stack([belly * rest, other * (1 - legs) * rest, other * legs * rest, seat * rest, limbs, face, chest * rest], 1)
    return out / out.sum(1, keepdims=True)


def muscle_places(points, arms):
    """Сколько каждой точке принадлежит каждому месту, где растут мышцы. Порядок как в core/src/training.rs: шея с
    трапецией, плечи, грудные, спина, руки, пресс и бока, ягодицы, ноги. arms: вес костей руки в точке."""
    x, y, z = np.abs(points[:, 0]), points[:, 1], points[:, 2]
    joint, elbow = np.array([1.93, 5.05, 0.20]), np.array([3.45, 2.95, 0.20])
    along = (np.stack([x, y, z], 1) - joint) @ (elbow - joint) / ((elbow - joint) @ (elbow - joint))
    arm = ramp(0.15, 0.70, arms)
    # Дельта заходит и на туловище. Сзади она сходит на нет понемногу, до середины лопатки: иначе у слабых плеч лопатка нависала над рукой.
    round_ = np.stack([np.where((x < joint[0]) & (z < 0.1), 1.05, 0.62), np.full(len(x), 0.85), np.full(len(x), 0.90)], 1)
    cap = np.exp(-(np.linalg.norm((np.stack([x, y, z], 1) - joint) / round_, axis=1)) ** 3)
    shoulder = np.maximum(arm * (1 - ramp(0.10, 0.72, along)), 0.85 * cap)     # дельта переходит в плечо понемногу, без ступеньки
    arm = arm * (1 - np.minimum(shoulder, 1))
    rest = np.clip(1 - arm - shoulder, 0, 1)
    ahead = ramp(0.10, 0.60, z)
    # Спина тянется сзади до самого ворота. Шее остаются сама шея и верхний край трапеции.
    neck = ahead * ramp(5.05, 5.60, y) * np.maximum(ramp(5.55, 5.95, y), 0.4) + (1 - ahead) * ramp(5.35, 5.90, y)
    legs = ramp(0.50, -0.70, y)
    seat = (1 - ahead) * ramp(1.55, 0.80, y) * ramp(-1.35, -0.55, y)
    legs = legs * (1 - seat)
    chest = ahead * ramp(3.35, 3.85, y) * (1 - neck)
    chest = chest * (1 - 0.55 * (1 - ramp(0.0, 0.50, x)) * ramp(4.3, 4.9, y))       # у ключиц грудные сходятся полого, без щели
    back = (1 - ahead) * ramp(1.55, 2.30, y) * (1 - neck)
    core = np.clip(1 - neck - legs - seat - chest - back, 0, 1)
    trunk_ = np.stack([neck, chest, back, core, seat, legs], 1)
    trunk_ = trunk_ / np.maximum(trunk_.sum(1, keepdims=True), 1e-6) * rest[:, None]
    out = np.stack([trunk_[:, 0], shoulder, trunk_[:, 1], trunk_[:, 2], arm, trunk_[:, 3], trunk_[:, 4], trunk_[:, 5]], 1)
    return out / out.sum(1, keepdims=True)


def muscle_volumes(neutral, shapes, arms):
    """Доля мышц в каждом месте у обычных сильных мужчин и женщин."""
    tris, places = triangles(mh.quads("body")), muscle_places(neutral, arms)
    normal = np.cross(neutral[tris[:, 1]] - neutral[tris[:, 0]], neutral[tris[:, 2]] - neutral[tris[:, 0]]) / 2
    out = {}
    for sex in SEXES:
        grown = (shapes[f"muscle-{sex}-young"][tris].mean(1) * normal).sum(1)
        share = (places[tris].mean(1) * grown[:, None]).sum(0)
        out[sex] = [round(float(v), 3) for v in share / share.sum()]
    return out


def fat_volumes(neutral, shapes):
    """Доля жира в каждом месте у обычных полных мужчин и женщин."""
    tris = triangles(mh.quads("body"))
    normal = np.cross(neutral[tris[:, 1]] - neutral[tris[:, 0]], neutral[tris[:, 2]] - neutral[tris[:, 0]]) / 2
    where = fat_places(neutral)[tris].mean(1)
    out = {}
    for sex in SEXES:
        grown = (shapes[f"fat-{sex}-young"][tris].mean(1) * normal).sum(1)
        share = (where * grown[:, None]).sum(0)
        out[sex] = [round(float(v), 3) for v in share / share.sum()]
    return out


def cached(name, sources, make):
    """Волосы, морщины и руки считаются дольше всего. Если их исходники не менялись, берём готовое из .cache."""
    key = hashlib.sha256(b"".join(hashlib.sha256(s).digest() for s in sources)).hexdigest()[:16]
    path = Path(__file__).parent / ".cache" / f"{name}-{key}.pickle"
    if not path.exists():
        for old in path.parent.glob(f"{name}-*.pickle"):
            old.unlink()
        path.parent.mkdir(exist_ok=True)
        path.write_bytes(pickle.dumps(make()))
    return pickle.loads(path.read_bytes())


def sculpt(jobs, one):
    with ProcessPoolExecutor() as pool:
        return list(pool.map(one, jobs))


def hairstyles(mesh, neutral, rest, bones):
    """Лепит причёски и бороды и привязывает каждую их точку к коже и плечам."""
    part = lambda name: np.vstack([t for n, t in mesh.parts if n == name])
    skin, shirt = part("skin"), part("shirt")
    faces = np.vstack([skin, shirt])
    normals = np.zeros_like(rest)
    face = np.cross(rest[faces[:, 1]] - rest[faces[:, 0]], rest[faces[:, 2]] - rest[faces[:, 0]])
    for k in range(3):
        np.add.at(normals, faces[:, k], face)
    normals = hair.unit(normals)
    # Для открытых ушей голова нужна без них: иначе волосы обтянут и ухо.
    ear = np.concatenate(mesh.attr["ears"]) > 0.30
    heads = {}
    for covered in (True, False):
        part = faces if covered else faces[~ear[faces].any(1)]
        used, local = np.unique(part, return_inverse=True)
        heads[covered] = hair.Head(rest[used], normals[used], local.reshape(-1, 3), None if covered else rest[ear])
        heads[covered].used, heads[covered].near = used, cKDTree(rest[used])
    # Корни берём с исходной сетки, а не с упрощённой: иначе от каждой правки тела усы и бороды ложились бы заново.
    whole = triangles(mh.quads("body")[np.isin(mh.face_classes(), ("head", "body"))])
    whole = whole[(neutral[whole][:, :, 1].min(1) > 5.2) & (np.abs(neutral[whole][:, :, 0]).max(1) < 1.4)]
    grown = hair.unit(point_normals(neutral, whole))
    roots = np.vstack([neutral[np.unique(whole)], neutral[whole].mean(1)])
    root_normals = np.vstack([grown[np.unique(whole)], hair.unit(grown[whole].sum(1))])
    if "HAIR_BASE" in os.environ:                       # голова для быстрых проб причёсок без всей модели
        Path(os.environ["HAIR_BASE"]).write_bytes(pickle.dumps((heads, roots, root_normals)))
    order = [b[0] for b in bones]
    jobs = [(kind, key) for kind, set_ in hair.SETS.items() for key in set_()]
    made = cached("hair", [Path(hair.__file__).read_bytes(), rest[faces].tobytes(), ear.tobytes(), roots.tobytes()],
                  lambda: sculpt(jobs, partial(hair.build_named, heads=heads, points=roots, normals=root_normals)))
    cuts, columns = packed_hair(jobs, made)
    b, out, i, w, look, f = eyelashes(neutral, rest, np.unique(skin))
    lash = {"lash_rest": b, "lash_out": out, "lash_near": i, "lash_pull": w * 255, "lash_uv": look[:, :2] * 255, "lash_triangles": f}
    return cuts, columns | lash, [order.index("head"), order.index("spine_03")]


def packed_hair(jobs, made):
    """Причёска это линии прядей и, если есть, облака. Линии: место, нормаль, ширина и тень в каждом ряду."""
    cuts, columns, lines, corners, dots = [], defaultdict(list), 0, 0, 0
    for (kind, key), h in zip(jobs, made):
        first, cloud = lines, [dots, corners]
        for l in h["lines"]:
            columns["strands"].append([[len(l["line"]), l["sides"], l["shade"] * 255, l["arch"] * 200]])
            columns["strand_rest"].append(l["line"])
            columns["strand_up"].append(l["up"] * 127)
            columns["strand_look"].append(np.stack([np.clip(l["width"] * 400, 0, 255), l["ao"] * 255], 1))
            lines += 1
        for points_, tris, shade, ao in h["mass"]:
            columns["cloud_rest"].append(points_)
            columns["cloud_look"].append(np.stack([np.broadcast_to(shade, len(points_)), np.broadcast_to(ao, len(points_))], 1) * 255)
            columns["cloud_triangles"].append(np.asarray(tris) + dots - cloud[0])
            dots += len(points_)
            corners += len(tris) * 3
        # Одинаковые карты корней храним один раз: у большинства причёсок волосы растут везде.
        maps = columns["root_maps"]
        same = next((i for i, m in enumerate(maps) if np.array_equal(m, h["roots"])), len(maps))
        if same == len(maps):
            maps.append(h["roots"])
        cuts.append([kind, key, first, lines - first, cloud[0], dots - cloud[0], cloud[1], corners - cloud[1], h["firm"], same, h["shaved"]])
    return cuts, {k: np.vstack(v) for k, v in columns.items()}


# Массивы волос: имя, множитель, вид числа. Места сдвинуты, чтобы не было минусов.
HAIR_ARRAYS = (("strands", 1, "|u1"), ("strand_rest", 2000, "<u2"), ("strand_up", 1, "|i1"), ("strand_look", 1, "|u1"),
               ("cloud_rest", 2000, "<u2"), ("cloud_look", 1, "|u1"), ("cloud_triangles", 1, "<u2"), ("root_maps", 1, "|u1"))
LASH_ARRAYS = (("lash_rest", 2000, "<u2"), ("lash_out", 5000, "<i2"), ("lash_near", 1, "<u2"), ("lash_pull", 1, "|u1"), ("lash_uv", 1, "|u1"), ("lash_triangles", 1, "<u2"))


def rounded(name, value, scale):
    return np.rint((value + ([4, 0, 4] if name.endswith("_rest") else 0)) * scale)


# --- Запись ----------------------------------------------------------------------------

class Writer:
    """Заголовок JSON и массивы подряд, всё вместе сжато brotli."""

    def __init__(self):
        self.head, self.blobs, self.size = {"arrays": {}}, [], 0

    def array(self, name, data, dtype):
        data = np.ascontiguousarray(data, dtype)
        raw = data.tobytes()
        if data.itemsize == 2:                           # младшие и старшие байты отдельно: лучше жмутся
            raw = np.frombuffer(raw, np.uint8).reshape(-1, 2).T.tobytes()
        self.head["arrays"][name] = [dtype, list(data.shape), self.size]
        self.blobs.append(raw)
        self.size += len(raw)

    def save(self, path):
        head = json.dumps(self.head, ensure_ascii=False, separators=(",", ":")).encode()
        raw = struct.pack("<4sII", b"GNFD", 1, len(head)) + head + b"".join(self.blobs)
        path.parent.mkdir(exist_ok=True)
        # --fast для проб: файл больше, зато сразу. В репозиторий кладём без него.
        path.write_bytes(brotli.compress(raw, quality=4 if "--fast" in sys.argv else 11, lgwin=24))
        return len(raw), path.stat().st_size


STEP = 0.0015                                           # точность смещений: 0,15 мм


def two_necks(neutral, bones, table):
    """Делит шею на две кости. У горбатых она идёт дугой: сначала вперёд вслед за горбом, потом вверх, к взгляду, а с одной костью
    это была прямая палка (слова владельца, 30.12)."""
    names = [b[0] for b in bones]
    low, high = names.index("neck_01"), names.index("head")
    (_, chest, start, _), (_, _, end, top) = bones[low], bones[high]
    assert len(start) == len(end), "середина шеи берётся как среднее её концов"
    middle, z = [*start, *end], neutral[:, 2]
    upper = table[:, low] * ramp(0.20, 0.80, (neutral[:, 1] - skeleton.NECK_LINE(z)) / (skeleton.SKULL_LINE(z) - skeleton.NECK_LINE(z)))
    out = np.insert(table, high, upper, 1)
    out[:, low] -= upper
    return bones[:low] + [("neck_01", chest, start, middle)] + bones[low + 1:high] + [("neck_02", "neck_01", middle, end), ("head", "neck_02", end, top)] + bones[high + 1:], out


def even_neck(neutral, table, order):
    """Веса костей на шее скачут от ряда к ряду, и при наклоне головы кожа мялась. Разглаживаем их; ткань и выкройка
    меняются так же, как кожа под ними."""
    near, x, y = neighbours(mh.quads("body")), np.abs(neutral[:, 0]), neutral[:, 1]
    ids = np.array(sorted(near))
    share = ramp(4.60, 5.15, y) * (1 - ramp(6.35, 6.80, y)) * (1 - ramp(1.15, 1.60, x) * (1 - ramp(5.9, 6.2, y)))
    share = share * (1 - ramp(0.90, 0.99, table[:, order.index("head")]))      # челюсть это кость, она с шеей не гнётся
    here = ids[share[ids] > 0]
    rows = np.repeat(np.arange(len(here)), [len(near[i]) for i in here])
    around = sparse.csr_matrix((1 / np.repeat([len(near[i]) for i in here], [len(near[i]) for i in here]), (rows, np.concatenate([list(near[i]) for i in here]))), (len(here), len(table)))
    out = table.copy()
    for _ in range(12):
        out[here] += 0.6 * share[here][:, None] * (around @ out - out[here])
    rest = np.setdiff1d(np.flatnonzero(share > 0), ids)
    out[rest] += (out - table)[ids[cKDTree(neutral[ids]).query(neutral[rest])[1]]]
    # Шею держат грудь, сама шея и голова, а ключица только у плеча и только своя: пятой кости у точки быть не может, и если
    # их больше, лишние отбрасываются у каждой точки по-своему.
    out = np.maximum(out, 0)
    chest = order.index("spine_03")
    for i, name in enumerate(order):
        if name not in ("spine_03", "neck_01", "head"):
            side = {"l": 1, "r": -1}.get(name[-1], 0) if "_" in name else 0
            kept = ramp(0.45, 1.05, neutral[:, 0] * side) if side else 0
            moved = out[:, i] * share * (1 - kept)
            out[:, i] -= moved
            out[:, chest] += moved
    out /= np.maximum(out.sum(1, keepdims=True), 1e-9)
    # Череп это кость, он с шеей не гнётся: от угла челюсти через отросток за ухом до затылочного бугра всё едет с головой. Раньше низ
    # затылка наполовину держался за шею, и у горбатых кожа вылезала сквозь стрижку.
    head, bone = order.index("head"), ramp(-0.40, 0.03, y - skeleton.SKULL_LINE(neutral[:, 2])) * (1 - ramp(1.15, 1.60, x))
    more = np.maximum(bone - out[:, head], 0) / np.maximum(1 - out[:, head], 1e-9)
    out *= (1 - more)[:, None]
    out[:, head] += more
    return out


def main():
    neutral, shapes = whole_shapes()
    mesh = build_mesh(neutral, shapes)
    bones, table = hands.rig()
    bones, table = two_necks(neutral, bones, even_neck(neutral, table, [b[0] for b in bones]))
    # Кости предплечья перекручиваются: у локтя оно ещё не повёрнуто, у запястья повёрнуто вместе с кистью.
    # Для этого у него вторая кость на том же месте, и вес понемногу переходит на неё. Так же и плечо: дельта держится
    # за лопатку и почти не поворачивается, а у локтя плечо уже повёрнуто вместе с костью.
    for extra, whole, parent in (("forearm", "lowerarm", "lowerarm"), ("deltoid", "upperarm", "clavicle")):
        for side in "lr":
            _, _, head, tail = next(b for b in bones if b[0] == f"{whole}_{side}")
            bones.append((f"{extra}_{side}", f"{parent}_{side}", head, tail))
    table = np.hstack([table, np.zeros((len(table), 4))])
    for _, _, head, tail in bones:                      # суставы: такие же точки, но без граней
        for ids in (head, tail):
            row = sparse.csr_matrix((np.full(len(ids), 1 / len(ids)), (np.zeros(len(ids), int), ids)), (1, len(mh.BASE)))
            mesh.add("joint", row, None)
    M, moves = sparse.vstack(mesh.rows).tocsr(), sparse.vstack(mesh.moves).tocsr()
    assert np.allclose(M.sum(1), 1), "точка модели должна быть средним точек MakeHuman"
    rest = M @ neutral
    skin = np.asarray(moves @ table)
    # Ремень надет на таз, поэтому тело вокруг него целиком движется за тазом. Живот держится
    # за поясницу: иначе у сутулых его верх уходит вниз со спиной и он заостряется.
    # От живота к груди опора меняется понемногу, без уступа: стенка живота остаётся ровной.
    order, places, y = [b[0] for b in bones], fat_places(rest), rest[:, 1]
    ahead = np.clip((np.degrees(np.arctan2(np.abs(rest[:, 0]), rest[:, 2] - 0.3)) - 95) / -45, 0, 1)
    held = np.interp(y, [BELT - 0.15, 2.4, 4.2], [0, 0.85, 0]) * ahead * (1 - places[:, 4])
    hoop = np.interp(y, [0.7, BELT_EDGES[0] - 0.05, BELT_EDGES[1] + 0.05, 2.8], [0, 1, 1, 0]) * (1 - places[:, 4])
    for name, to, share in [(n, "spine_01", held) for n in ("spine_02", "spine_03")] \
            + [(n, "pelvis", hoop) for n in ("spine_01", "spine_02", "spine_03", "thigh_l", "thigh_r")]:
        moved = skin[:, order.index(name)] * share
        skin[:, order.index(name)] -= moved
        skin[:, order.index(to)] += moved
    for whole, extra, share in (("lowerarm", "forearm", lambda t: ramp(0.10, 0.95, t)), ("upperarm", "deltoid", lambda t: 1 - ramp(0.10, 0.65, t))):
        for side in "lr":
            whole_bone, other = order.index(f"{whole}_{side}"), order.index(f"{extra}_{side}")
            start, end = (neutral[list(ids)].mean(0) for ids in bones[whole_bone][2:])
            along = np.clip((rest - start) @ (end - start) / ((end - start) @ (end - start)), 0, 1)
            moved = skin[:, whole_bone] * share(along)
            skin[:, whole_bone] -= moved
            skin[:, other] += moved
    top = np.argsort(-skin, 1)[:, :4]
    weight = np.take_along_axis(skin, top, 1)
    weight = np.rint(weight / weight.sum(1, keepdims=True) * 255)
    # В сумме ровно 255: лишняя единица от округления уводила точку на полпроцента высоты, на голове это пять миллиметров.
    weight[:, 0] += 255 - weight.sum(1)

    out = Writer()
    out.head["bones"] = [[name, [b[0] for b in bones].index(parent) if parent else -1] for name, parent, _, _ in bones]
    out.head["joints"] = mesh.count - 2 * len(bones)
    out.head["step"] = STEP
    parts = {}
    for name, tris in mesh.parts:
        parts.setdefault(name, []).append(tris)
    out.head["parts"], tris_all, start = [], [], 0
    for name, chunks in parts.items():
        tris = np.vstack(chunks)
        out.head["parts"].append([name, start, len(tris) * 3])
        tris_all.append(tris)
        start += len(tris) * 3
    out.array("triangles", np.vstack(tris_all), "<u2")
    out.array("rest", rest, "<f4")
    out.array("bone", top, "|u1")
    out.array("weight", weight, "|u1")
    for key, scale in (("offset", 1000), ("edge", 100)):
        out.array(key, np.clip(np.concatenate(mesh.attr[key]) * scale, 0, 65535), "<u2")
    # Закрытую кожу движок отодвигает в глубину: если она вылезет сквозь ткань, её не будет видно.
    cover = [covered(mesh, rest, names, 0.30) for names in (("shirt", "skirt", "trousers"), ("shorts",), ("top",), ("suit",))]
    under = np.unique(np.vstack(parts["trousers"]))                    # верх брюк спрятан под подолом так же
    cover[0][under] = 0.85 * np.clip((rest[under, 1] + 1.36) / 0.3, 0, 1)
    out.array("cover", np.stack(cover, 1) * 255, "|u1")
    out.array("masks", np.clip(np.stack([np.concatenate(mesh.attr[k]) for k in ("lips", "lids", "ears", "ao")], 1) * 255, 0, 255), "|u1")

    out.head["figure"] = FIGURE
    out.head["body"] = body_table(neutral, shapes)
    blink = closed_eyes()
    out.head["fat"] = fat_volumes(neutral, shapes)
    out.array("fat_places", np.rint(fat_places(rest) * 255), "|u1")
    out.head["muscle"] = muscle_volumes(neutral, shapes, trunk._arms)
    out.array("muscle_places", np.rint(muscle_places(rest, moves @ trunk._arms) * 255), "|u1")
    out.head["seams"], points = seams(neutral, mesh.skin_place, blink)
    out.array("seam_points", points, "<u2")
    out.head["lips"] = lip_columns(neutral, mesh.skin_place)

    names = sorted(shapes)
    dense = np.stack([np.rint((moves @ shapes[n]) / STEP) for n in names]).astype(np.int64)
    residual = np.diff(dense, axis=1, prepend=0)        # соседние точки двигаются похоже
    out.head["shapes"] = names
    out.array("shapes", np.clip(residual, -32768, 32767).transpose(0, 2, 1), "<i2")
    assert np.abs(residual).max() < 32768

    index, delta, table_rows = [], [], []
    for key in SLIDERS:
        for whole in slider_shapes(neutral, key):
            d = np.rint((moves @ (np.zeros_like(neutral) if whole is None else whole)) / STEP).astype(np.int64)
            ids = np.flatnonzero(np.abs(d).max(1) > 0)
            table_rows.append([len(ids)])
            index.append(np.diff(ids, prepend=0))
            delta.append(d[ids])
    out.head["sliders"] = [[k, table_rows[2 * i][0], table_rows[2 * i + 1][0]] for i, k in enumerate(SLIDERS)]
    out.array("slider_index", np.concatenate(index), "<u2")
    out.array("slider_delta", np.concatenate(delta).T, "<i2")
    out.head["hair"], columns, out.head["hair_bones"] = hairstyles(mesh, neutral, rest, bones)
    for name, scale, dtype in HAIR_ARRAYS + LASH_ARRAYS:
        out.array(name, rounded(name, columns[name], scale), dtype)
    out.array("wrinkles", cached("wrinkles", [Path(wrinkles.__file__).read_bytes()], wrinkles.layers).transpose(2, 0, 1), "|u1")
    out.head["wrinkle_map"] = [wrinkles.SPAN, wrinkles.LOW, wrinkles.HIGH]
    # Рельеф под кожей и толщина жира над ним у обычных мужчины и женщины. Доля ноль там, где рельефа нет.
    out.array("anatomy", np.concatenate([anatomy.Anatomy(neutral[trunk.BODY]).map(), *muscles.maps()], 2), "|u1")
    out.head["anatomy_map"] = [anatomy.ROUND, anatomy.LOW, anatomy.HIGH]
    turn, y = trunk.chart(rest)
    under = [50 * anatomy.thickness(anatomy.FAT, sex, turn, y) for sex in ("male", "female")]
    share = np.maximum(1 - ramp(0.02, 0.50, moves @ trunk._arms), ramp(4.75, 5.05, y) * (1 - ramp(1.75, 2.0, np.abs(rest[:, 0])))) * (y > anatomy.LOW) * (y < anatomy.HIGH)
    under, limb = np.stack([*under, 255 * share], 1), moves @ (muscles.under(neutral) * [50, 50, 255])
    under = np.where(limb[:, 2:] > under[:, 2:], limb, under)
    under[np.setdiff1d(np.arange(len(rest)), np.vstack(parts["skin"])), 2] = 0
    out.array("under", under.clip(0, 255), "|u1")
    raw, packed = out.save(OUT)
    print("точек", mesh.count, "| треугольников", start // 3, "|", {n: c // 3 for n, _, c in out.head["parts"]})
    print("жир по местам:", out.head["fat"])
    print("мышцы по местам:", out.head["muscle"])
    print("прядей:", ", ".join(f"{k} {n}" for _, k, _, n, *_ in out.head["hair"]))
    print(f"форм {len(names)}, ползунков {len(SLIDERS)}, файл {packed / 1e6:.2f} МБ (без сжатия {raw / 1e6:.1f} МБ)")


if __name__ == "__main__":
    main()

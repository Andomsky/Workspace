"""Руки и ноги как у людей. В MakeHuman рука короче настоящей на 15–20%, запястье у мужчины 13,6 см вместо 17, сустав
плеча стоит на полтора сантиметра глубже головки кости, а у женщин длинная шея и покатые плечи. От этого руки
шли от шеи прямым конусом и напоминали существ из Spore.

Длины и обхваты не рисуем: подбираем силу регулировок самого MakeHuman так, чтобы они попали в нормы. Все числа это
доли роста. Откуда они, написано в KNOWLEDGE.md, «Руки: длины, обхваты, покой». Поверх лепим то, чего в сетке нет:
локоть, запястье и колено. Жир эти кости прячет, у худых они торчат сильнее.
"""
import numpy as np
from scipy.optimize import lsq_linear
from scipy.spatial import ConvexHull, cKDTree

import makehuman as mh

KNOBS = [("torso/measure-shoulder-dist-decr", "torso/measure-shoulder-dist-incr"), ("arms/measure-upperarm-length-incr", "arms/measure-upperarm-length-decr"),
         ("arms/measure-lowerarm-length-incr", "arms/measure-lowerarm-length-decr"), ("hands/l-hand-scale-incr", "hands/l-hand-scale-decr"),
         ("hands/measure-wrist-circ-incr", "hands/measure-wrist-circ-decr"), ("arms/l-lowerarm-fat-incr", "arms/l-lowerarm-fat-decr"),
         ("arms/l-lowerarm-muscle-incr", "arms/l-lowerarm-muscle-decr"), ("arms/measure-upperarm-circ-incr", "arms/measure-upperarm-circ-decr"),
         ("neck/measure-neck-height-decr", "neck/measure-neck-height-incr")]
# Что меряем: середина плеча от середины тела; длины плеча, предплечья и кисти до кончиков пальцев; обхваты: бицепс, над
# локтем, локоть, предплечье на 20, 50, 70 и 85% и запястье; высота кожи над плечевой точкой. Обхваты для обычного
# веса и расслабленной руки. Длины и запястье из обмеров ANSUR II.
NORMS = {"male": [0.111, 0.160, 0.160, 0.110, 0.166, 0.146, 0.150, 0.156, 0.134, 0.114, 0.0995, 0.0963, None],
         "female": [0.0985, 0.160, 0.156, 0.110, 0.152, 0.1365, 0.139, 0.1405, 0.122, 0.1045, 0.0925, 0.0908, 0.8225]}
# Размах рук до 7 лет на 3 см меньше роста, в 8–12 лет равен ему, а у взрослых больше: руки у малышей короче, кисти
# крупнее. Ширину плеч и обхваты малышей не трогаем.
CHILD = [None, 0.157, 0.155, 0.111, 0.150, 0.134, 0.138, 0.138, 0.122, 0.105, 0.095, 0.093, None]
BABY = [None, 0.142, 0.135, 0.118] + [None] * 9
WEIGHT = np.array([2, 4, 4, 4, 0.5, 0.7, 0.7, 1, 1, 1, 1, 1.5, 4])
# Плечевая точка (край лопатки над суставом) от середины тела и насколько головка кости дальше от тела и выше, чем
# сустав в скелете MakeHuman.
ACROMION, SOCKET = 0.1102, (0.0068, 0.0045)

BODY = mh.quads("body")
TRIS, SKIN = np.concatenate([BODY[:, [0, 1, 2]], BODY[:, [0, 2, 3]]]), np.unique(BODY)
BONES = {name: ends for name, _, *ends in mh.rig()[0]}


def joint(points, name):
    return points[list(BONES[name][0])].mean(0)


def girth(points, at, along, arm):
    """Обхват руки поперёк кости, как сантиметровой лентой: по выпуклой оболочке."""
    n = along / np.linalg.norm(along)
    front = np.array([0, 0, 1.0]) - n * n[2]
    front /= np.linalg.norm(front)
    side, flat = np.cross(front, n), []
    t, d = points[TRIS[arm]], (points[TRIS[arm]] - at) @ n
    for a, b in ((0, 1), (1, 2), (2, 0)):
        crosses = (d[:, a] > 0) != (d[:, b] > 0)
        part = d[crosses, a] / (d[crosses, a] - d[crosses, b])
        spot = t[crosses, a] + (t[crosses, b] - t[crosses, a]) * part[:, None] - at
        spot = spot[np.linalg.norm(spot, axis=1) < 1.7]
        flat.append(np.stack([spot @ side, spot @ front], 1))
    return ConvexHull(np.concatenate(flat)).area


def measure(points):
    floor, height = points[SKIN, 1].min(), np.ptp(points[SKIN, 1])
    arm = points[TRIS][:, :, 0].min(1) > 1.2 * height / 17.5
    shoulder, elbow, wrist = (joint(points, f"{n}_l") for n in ("upperarm", "lowerarm", "hand"))
    ahead = joint(points, "middle_01_l") - wrist
    hand = points[SKIN][points[SKIN, 0] > wrist[0] - 0.2]
    places = [(shoulder, elbow, k) for k in (0.6, 0.9)] + [(elbow, wrist, k) for k in (0.05, 0.2, 0.5, 0.7, 0.85, 1.0)]
    over = points[SKIN][(np.abs(points[SKIN, 0] / height - ACROMION) < 0.004) & (points[SKIN, 1] > shoulder[1])]
    return np.array([shoulder[0], np.linalg.norm(elbow - shoulder), np.linalg.norm(wrist - elbow), ((hand - wrist) @ ahead / np.linalg.norm(ahead)).max(),
                     *(girth(points, a + (b - a) * k, b - a, arm) for a, b, k in places), over[:, 1].max() - floor]) / height


def both(name):
    """Регулировка сразу слева и справа."""
    return mh.target(name) + (mh.target(name.replace("/l-", "/r-")) if "/l-" in name else 0)


def field(strength):
    """Сдвиги всех точек сетки от регулировок такой силы."""
    return sum((abs(value) * both(names[0] if value > 0 else names[1]) for value, names in zip(strength, KNOBS)), np.zeros_like(mh.BASE))


def sockets(points):
    """Сустав плеча переезжает в середину головки кости. Кожа при этом не двигается, меняется только центр поворота."""
    out, height = np.zeros_like(points), np.ptp(points[SKIN, 1])
    for name, side in (("upperarm_l", 1), ("upperarm_r", -1)):
        out[list(BONES[name][0])] = [side * SOCKET[0] * height, SOCKET[1] * height, 0]
    return out


# --- Лепка: локоть, предплечье, запястье ------------------------------------------------
#
# В сетке MakeHuman рука гладкая, как шланг, и согнута в локте на 46 градусов. Поэтому сначала выпрямляем её теми же
# весами костей, что и движок, лепим на прямой руке и переносим сдвиги обратно. Все размеры в сантиметрах для роста 177.

CARRY = np.radians(9)                                    # предплечье отклонено от плеча наружу
# Обхват через столько сантиметров от локтя: минус вверх по плечу, плюс вниз к кисти. Плечо над локтем сужается, самое
# широкое место предплечья на 5–7 см ниже него, к запястью рука опять тонкая.
GIRTHS = {"male": [(-10, 27.8), (-7, 26.3), (-5, 25.6), (-3, 25.6), (-1.5, 26.3), (0, 26.8), (1.5, 26.9), (3, 27.1), (5, 27.7), (7, 27.6), (9, 26.9),
                   (12, 24.9), (15, 22.7), (18, 20.4), (21, 18.6), (24, 17.4), (26.5, 16.9)],
          "female": [(-10.8, 26.2), (-7.6, 24.9), (-5.4, 24.3), (-3.2, 24.1), (-1.6, 24.5), (0, 24.7), (1.6, 24.6), (3.2, 24.7), (5.4, 25.0), (7.6, 24.8), (9.7, 24.0),
                     (13, 22.2), (16.2, 20.4), (19.4, 18.4), (22.7, 16.9), (25.9, 16.1)]}
# Кости и мышцы: сантиметров от локтя вдоль руки, угол вокруг неё (0 наружу, 90 к локтевой ямке, 180 к телу, 270 назад),
# размах вверх и вниз вдоль руки, размах вокруг и высота. Последнее: кость это или мышца.
BUMPS = [
    (-0.4, 262, 1.1, 2.6, 1.15, 0.60, True),             # локтевой отросток, ниже он переходит в гребень локтевой кости
    (-1.2, 194, 1.2, 1.2, 1.10, 0.50, True),             # внутренний надмыщелок
    (-1.0, 352, 1.3, 1.1, 1.10, 0.22, True),             # наружный надмыщелок
    (0.9, 306, 1.1, 1.3, 0.95, -0.34, True),             # ямки по обе стороны отростка
    (-0.3, 226, 1.2, 1.3, 0.85, -0.28, True),
    (-4.2, 268, 2.6, 2.0, 1.9, -0.26, False),            # плоское сухожилие трицепса над отростком
    (0.6, 84, 2.0, 2.6, 1.35, -0.42, False),             # локтевая ямка
    (5.0, 22, 5.0, 4.6, 2.6, 0.38, False),               # плечелучевая мышца: снаружи и выше, чем внутренний край
    (8.0, 170, 4.6, 5.5, 2.6, 0.26, False),              # сгибатели кисти
]
WRIST = [(-1.9, 312, 0.9, 1.0, 0.85, 0.36, True), (-0.6, 82, 1.0, 0.9, 1.0, 0.12, True)]    # головка локтевой кости и шиловидный отросток, от запястья
# Колено, от сустава вниз. Угол: 0 наружу, 90 вперёд, 180 к другой ноге, 270 назад.
KNEE = [
    (0.2, 91, 2.0, 2.3, 2.0, 0.42, True),                # чашечка
    (5.6, 90, 1.5, 2.6, 1.2, 0.24, True),                # бугор большой берцовой кости под ней
    (0.6, 46, 2.0, 2.3, 1.2, -0.30, True),               # ямки по бокам чашечки
    (0.6, 136, 2.0, 2.3, 1.2, -0.30, True),
    (-4.6, 90, 2.4, 1.8, 2.3, -0.24, False),             # плоское сухожилие над чашечкой
    (-6.0, 142, 3.6, 3.0, 2.4, 0.34, False),             # внутренняя широкая мышца бедра каплей
    (-0.4, 270, 3.2, 3.4, 2.2, -0.36, False),            # подколенная ямка
    (6.5, 214, 4.5, 6.0, 3.0, 0.22, False),              # внутренняя головка икры, она ниже наружной
]
TOUGH = {"baby": 0.0, "child": 0.45, "young": 1.0, "old": 1.15}

def ramp(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


_rig, _table = mh.rig()
_order = [b[0] for b in _rig]
_near = cKDTree(mh.BASE[SKIN])


def _chain(names):
    """Вес этих костей в каждой точке. Одежда берёт его у ближайшей точки тела."""
    w = _table[:, [_order.index(n) for n in names]].sum(1)
    return w[SKIN][_near.query(mh.BASE)[1]]


_LOWER = [n for n in _order if n.endswith("_l") and n.split("_")[0] in ("lowerarm", "hand", "thumb", "index", "middle", "ring", "pinky")]
UPPER, LOWER = _chain(["upperarm_l"]), _chain(_LOWER)
ARM = (UPPER + LOWER > 0.02) & (mh.BASE[:, 0] > 0)
LEG = (_chain(["thigh_l", "calf_l"]) > 0.5) & (mh.BASE[:, 0] > 0)


class Straight:
    """Левая рука, выпрямленная в локте: x наружу (к наружному надмыщелку), y к локтевой ямке, z вдоль руки вниз."""

    def __init__(self, points):
        shoulder, self.elbow, wrist = (joint(points, f"{n}_l") for n in ("upperarm", "lowerarm", "hand"))
        u, v = (self.elbow - shoulder) / np.linalg.norm(self.elbow - shoulder), (wrist - self.elbow) / np.linalg.norm(wrist - self.elbow)
        self.cm = np.ptp(points[SKIN, 1]) / 177
        self.fore = np.linalg.norm(wrist - self.elbow) / self.cm
        bend = np.arccos(np.clip(u @ v / np.cos(CARRY), -1, 1))
        aside = v - u * (u @ v)
        aside /= np.linalg.norm(aside)
        turn = np.arctan2(np.sin(CARRY), np.cos(CARRY) * np.sin(bend))
        pit = aside * np.cos(turn) + np.cross(u, aside) * np.sin(turn)
        out = np.cross(pit, u)
        # Поворот вокруг оси локтя, который разгибает предплечье.
        self.axes = np.stack([out, pit, u])
        c, s = np.cos(-bend), np.sin(-bend)
        unbend = np.array([[1, 0, 0], [0, c, s], [0, -s, c]])
        share = np.where(ARM, LOWER / np.maximum(UPPER + LOWER, 1e-9), 0)[ARM]
        self.turn = np.eye(3) * (1 - share)[:, None, None] + unbend * share[:, None, None]
        self.at = np.einsum("nij,nj->ni", self.turn, (points[ARM] - self.elbow) @ self.axes.T) / self.cm

    def back(self, moves):
        """Сдвиги на прямой руке -> сдвиги точек сетки, слева и зеркально справа."""
        out = np.zeros_like(mh.BASE)
        out[ARM] = np.linalg.solve(self.turn, moves[:, :, None])[:, :, 0] @ self.axes * self.cm
        flip = mh.mirror()
        right = flip[np.flatnonzero(ARM)]
        out[right] = out[ARM] * [-1, 1, 1]
        return out


class Shank:
    """Левая нога от бедра до стопы: x наружу, y вперёд, z вдоль ноги вниз от колена. В позе А она почти прямая."""

    def __init__(self, points):
        hip, self.knee, ankle = (joint(points, f"{n}_l") for n in ("thigh", "calf", "foot"))
        down = [(b - a) / np.linalg.norm(b - a) for a, b in ((hip, self.knee), (self.knee, ankle))]
        self.cm = np.ptp(points[SKIN, 1]) / 177
        away = points[LEG] - self.knee
        below = ramp(-1, 1, away @ (down[0] + down[1]) / self.cm / 2)[:, None]
        self.along = down[0] * (1 - below) + down[1] * below
        self.along /= np.linalg.norm(self.along, axis=1)[:, None]
        ahead = np.array([0, 0, 1.0]) - self.along * self.along[:, 2:]
        self.ahead = ahead / np.linalg.norm(ahead, axis=1)[:, None]
        self.out = np.cross(self.ahead, self.along) * -1
        self.at = np.stack([(away * d).sum(1) for d in (self.out, self.ahead, self.along)], 1) / self.cm

    def back(self, moves):
        out = np.zeros_like(mh.BASE)
        out[LEG] = (moves[:, :1] * self.out + moves[:, 1:2] * self.ahead + moves[:, 2:] * self.along) * self.cm
        right = mh.mirror()[np.flatnonzero(LEG)]
        out[right] = out[LEG] * [-1, 1, 1]
        return out


def knee(points, bony, fleshy):
    leg = Shank(points)
    # Нога толще руки, и тот же бугор меряем вокруг неё шире.
    moves = pushed(leg.at, KNEE, bony, fleshy, 7.0) * (ramp(-16, -10, leg.at[:, 2]) * (1 - ramp(16, 24, leg.at[:, 2])))[:, None]
    return leg.back(moves)


def pushed(at, bumps, bony, fleshy, thick):
    """Сдвиги наружу от выступов и ямок. thick: дальше этого от оси угол уже не раздвигает размах."""
    angle, across = np.degrees(np.arctan2(at[:, 1], at[:, 0])), np.hypot(at[:, 0], at[:, 1])
    push = np.zeros(len(at))
    for z, turn, up, down, wide, high, bone in bumps:
        along = at[:, 2] - z
        around = np.radians((angle - turn + 180) % 360 - 180) * np.clip(across, 1.5, thick)
        push += high * (bony if bone else fleshy) * np.exp(-(along / np.where(along < 0, up, down)) ** 2 - (around / wide) ** 2)
    return np.stack([at[:, 0], at[:, 1], np.zeros(len(at))], 1) / np.maximum(across, 1e-6)[:, None] * push[:, None]


def _around(at, tris, z):
    """Обхват выпрямленной руки на высоте z."""
    t, flat = at[tris], []
    d = t[:, :, 2] - z
    for a, b in ((0, 1), (1, 2), (2, 0)):
        crosses = (d[:, a] > 0) != (d[:, b] > 0)
        part = d[crosses, a] / (d[crosses, a] - d[crosses, b])
        spot = (t[crosses, a] + (t[crosses, b] - t[crosses, a]) * part[:, None])[:, :2]
        flat.append(spot[np.linalg.norm(spot, axis=1) < 14])
    return ConvexHull(np.concatenate(flat)).area


def bones_under_skin(points, bony=1.0, fleshy=1.0):
    """Выступы костей и мышц вокруг локтя и запястья, на прямой руке."""
    arm = Straight(points)
    moves = pushed(arm.at, BUMPS + [(arm.fore + b[0], *b[1:]) for b in WRIST], bony, fleshy, 4.5)
    # У самого плеча и на кисти руку не трогаем.
    return arm, moves * (ramp(-15, -9, arm.at[:, 2]) * (1 - ramp(arm.fore + 0.3, arm.fore + 2.0, arm.at[:, 2])))[:, None]


def sculpt(points, sex, age):
    """Лепит руку и колено: сначала кости и мышцы, потом обхваты руки приводит к нормам. Малышей не трогает, они пухлые."""
    if not TOUGH[age]:
        return np.zeros_like(points)
    soft = TOUGH[age] * (0.85 if sex == "female" else 1.0)
    arm, moves = bones_under_skin(points, soft, soft)
    if age != "child":
        local = np.full(len(points), -1)
        local[ARM] = np.arange(ARM.sum())
        tris = local[TRIS]
        tris = tris[(tris >= 0).all(1)]
        at, places = arm.at + moves, np.array([z for z, _ in GIRTHS[sex]])
        scale = np.array([want / _around(at, tris, z) for z, want in GIRTHS[sex]]).clip(0.85, 1.12)
        k = np.interp(at[:, 2], places, scale)
        k = 1 + (k - 1) * ramp(-15, -9, at[:, 2]) * (1 - ramp(places[-1] - 1, arm.fore + 1, at[:, 2]))
        moves[:, :2] += at[:, :2] * (k - 1)[:, None]
    return arm.back(moves) + knee(points, soft, soft)


def bony(points, age):
    """Только костные выступы: их прячет жир и открывает худоба."""
    arm, moves = bones_under_skin(points, TOUGH[age], 0.0)
    return arm.back(moves) + knee(points, TOUGH[age], 0.0)


def rings_kept():
    """Точки тела слева, у которых кольца сетки не упрощаем: рука от плечевого сустава до кисти и нога до стопы."""
    arm, leg = Straight(mh.BASE), Shank(mh.BASE)
    out = np.zeros(len(mh.BASE), bool)
    out[np.flatnonzero(ARM)] = (arm.at[:, 2] < arm.fore + 0.5) & ((UPPER + LOWER)[ARM] > 0.30)
    out[np.flatnonzero(LEG)] = leg.at[:, 2] > -26
    return out & np.isin(np.arange(len(out)), SKIN)


def human(points, sex, age):
    """Сдвиги, которые делают плечи и руки этого тела человеческими."""
    want = {"baby": BABY, "child": CHILD}.get(age, NORMS[sex])
    known = np.array([w is not None for w in want])
    goal = np.array([w or 0.0 for w in want])
    # Где нет нормы, там не меняем и регулировку: у малышей только длины, шея только у женщин.
    free = [k for k in range(len(KNOBS)) if (k > 0 or known[0]) and (k < 4 or known[4]) and (k < 6 or known[0]) and (k < 8 or known[12])]
    strength, step = np.zeros(len(KNOBS)), 0.15
    for _ in range(4):
        now = measure(points + field(strength))
        slope = np.zeros((len(now), len(free)))
        for j, k in enumerate(free):
            more = strength.copy()
            more[k] += step
            slope[:, j] = (measure(points + field(more)) - now) / step
        weight = (WEIGHT * known)[:, None]
        strength[free] += lsq_linear(slope * weight, (goal - now) * weight[:, 0], bounds=(-2.2 - strength[free], 2.2 - strength[free])).x
    done = measure(points + field(strength))
    print(f"руки, {sex} {age}: плечо {done[1]:.3f} роста, предплечье {done[2]:.3f}, кисть {done[3]:.3f}, запястье {done[11]:.4f}, над плечом {done[12]:.4f}, регулировки {strength.round(2)}")
    # Дельта у женщин выходит на 1–1,5 см толще, чем в обмерах. Истончать её пробовали: плечо стало костлявым, с вмятиной.
    return field(strength) + sculpt(points + field(strength), sex, age)

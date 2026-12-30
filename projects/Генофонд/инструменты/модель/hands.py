"""Кисть: суставы, пропорции пальцев и слои под кожей.

В MakeHuman палец гнулся там, где начинается перепонка, а у людей сустав сидит в костяшке, на два с лишним сантиметра ближе к
запястью. Поэтому сжатая рука напоминала клешню, а костяшек не было вовсе. Здесь у пальцев свои суставы и свои веса кожи, длины
фаланг по людям, а худоба, жир, сила и старость меняют кисть послойно, как и остальное тело.

Все размеры в сантиметрах для мужской кисти 19,3 см (рост 177). Начало в запястье, x к большому пальцу, y к кончикам пальцев,
z к тыльной стороне. Откуда числа, написано в KNOWLEDGE.md, «Кисти и ступни».
"""
import functools

import numpy as np

import makehuman as mh
from limbs import joint, ramp

FINGERS = ("thumb", "index", "middle", "ring", "pinky")
# Фаланги: основная, средняя и крайняя вместе с мякотью кончика. У большого пальца две, перед ними пястная кость.
LINKS = {"index": (4.73, 2.76, 2.22), "middle": (5.14, 3.28, 2.44), "ring": (4.71, 3.19, 2.42), "pinky": (3.94, 2.26, 2.15)}
# Суставы у основания пальцев это среднее точек кожи над ними и под ними: так они едут вместе с кожей у любого тела и от любого
# ползунка. Пястная головка лежит под самой тыльной кожей, поэтому точек сверху вдвое больше. Большой палец ходит вокруг седла у
# запястья, оно глубже.
SOCKETS = {
    "thumb": [10577, 10578] * 2 + [10347, 10439] * 3,
    "index": [9873, 9866] * 4 + [9845, 9848, 9832, 9831],
    "middle": [9865] * 8 + [9834, 9835, 9849, 9810],
    "ring": [9891, 9883] * 4 + [9837, 9853, 9852, 9836],
    "pinky": [9874, 9859] * 3 + [9854, 10345, 9827],
}
CHAIN = 20.43                                            # кисть MakeHuman от запястья по костям до кончика среднего пальца, см
_BONES, _TABLE = mh.rig()
_ORDER = [b[0] for b in _BONES]
_QUADS = mh.quads("body")[mh.face_classes() == "hand.L"]
HAND = np.unique(_QUADS)
TRIS = np.concatenate([_QUADS[:, [0, 1, 2]], _QUADS[:, [0, 2, 3]]])


def _old(name):
    return _TABLE[:, _ORDER.index(name)]


class Hand:
    """Левая кисть этого тела в своих осях и сантиметрах."""

    def __init__(self, points):
        self.wrist = joint(points, "hand_l")
        along = joint(points, "middle_01_l") - self.wrist
        along /= np.linalg.norm(along)
        across = joint(points, "index_01_l") - joint(points, "pinky_01_l")
        across -= along * (across @ along)
        across /= np.linalg.norm(across)
        self.axes = np.stack([across, along, np.cross(across, along)])
        chain = [self.wrist, *(joint(points, f"middle_0{k}_l") for k in (1, 2, 3)), points[list(_BONES[_ORDER.index("middle_03_l")][3])].mean(0)]
        self.cm = sum(np.linalg.norm(b - a) for a, b in zip(chain, chain[1:])) / CHAIN
        self.at = (points - self.wrist) @ self.axes.T / self.cm
        self.normals = np.zeros_like(points)
        n = np.cross(self.at[TRIS[:, 1]] - self.at[TRIS[:, 0]], self.at[TRIS[:, 2]] - self.at[TRIS[:, 0]])
        for k in range(3):
            np.add.at(self.normals, TRIS[:, k], n)
        self.normals /= np.maximum(np.linalg.norm(self.normals, axis=1, keepdims=True), 1e-9)

    def joints(self, finger):
        """Сустав у основания, два следующих и кончик."""
        ends = [(f"{finger}_02_l", 2), (f"{finger}_03_l", 2), (f"{finger}_03_l", 3)]
        return np.array([self.at[SOCKETS[finger]].mean(0), *(self.at[list(_BONES[_ORDER.index(n)][e])].mean(0) for n, e in ends)])

    def back(self, moves):
        """Сдвиги в осях кисти -> сдвиги точек тела, слева и зеркально справа."""
        out = moves @ self.axes * self.cm
        ids = np.flatnonzero(np.abs(moves).sum(1) > 0)
        out[mh.mirror()[ids]] = out[ids] * [-1, 1, 1]
        return out


@functools.lru_cache(None)
def rig():
    """Скелет с суставами пальцев на своих местах и веса кожи под них."""
    flip, table = mh.mirror(), _TABLE.copy()
    hand = Hand(mh.BASE)
    at, up = hand.at[HAND], hand.normals[HAND][:, 2]
    member = {f: sum(_old(f"{f}_0{k}_l")[HAND] for k in (1, 2, 3)) for f in FINGERS}
    whole = _old("hand_l")[HAND] + sum(member.values())
    # Большой палец ходит вместе со своей пястной костью и мякотью на ней: на ладони до середины, на тыле до указательного.
    saddle, first = hand.joints("thumb")[:2]
    way = (first - saddle) / np.linalg.norm(first - saddle)
    s = (at - saddle) @ way
    apart = np.linalg.norm(at - saddle - np.clip(s, 0, np.linalg.norm(first - saddle))[:, None] * way, axis=1)
    thumb = np.maximum((1 - ramp(1.25, 3.1, apart)) * ramp(-0.4, 1.3, s), member["thumb"] / np.maximum(whole, 1e-9))
    thumb *= 1 - ramp(0, 0.5, sum(member[f] for f in FINGERS[1:]))
    # Остальные четыре: где палец уже свободен, кожа его, а на ладони делится между соседями по расстоянию до их костей.
    knuckles = np.array([hand.joints(f)[0] for f in FINGERS[1:]])
    ways = np.array([hand.joints(f)[1] for f in FINGERS[1:]]) - knuckles
    ways /= np.linalg.norm(ways, axis=1, keepdims=True)
    roots = np.stack([[1.2, 0.3, -0.6, -1.5], [1.2] * 4], 1)
    line = [np.where(at[:, 1] < k[1], r[0] + (k[0] - r[0]) * (at[:, 1] - r[1]) / (k[1] - r[1]), k[0] + w[0] / w[1] * (at[:, 1] - k[1])) for k, w, r in zip(knuckles, ways, roots)]
    step = [ramp(0.22, 0.78, (a - at[:, 0]) / (a - b)) for a, b in zip(line, line[1:])]
    near = np.stack([1 - step[0], step[0] * (1 - step[1]), step[1] * (1 - step[2]), step[2]], 1)
    free = np.stack([member[f] for f in FINGERS[1:]], 1)
    share = near + (free / np.maximum(free.sum(1, keepdims=True), 1e-9) - near) * ramp(0.0, 0.5, free.sum(1))[:, None]
    # Сверху кожа гнётся над самой костяшкой, а подушечки ладони под ней идут за пальцем до его первой складки.
    s = np.stack([(at - k) @ w for k, w in zip(knuckles, ways)], 1)
    bent = share * ramp((-0.6 - 0.4 * up)[:, None], (1.55 - 0.65 * up)[:, None], s) * (1 - thumb)[:, None]
    new = {"thumb": thumb, **{f: bent[:, k] for k, f in enumerate(FINGERS[1:])}}
    rest = np.ones(len(HAND))
    for f in FINGERS:
        far = [_old(f"{f}_0{k}_l")[HAND] / np.maximum(whole, 1e-9) for k in (2, 3)]
        own = np.maximum(new[f], sum(far))
        for name, value in ((f"{f}_01", own - sum(far)), (f"{f}_02", far[0]), (f"{f}_03", far[1])):
            for side, ids in (("l", HAND), ("r", flip[HAND])):
                table[ids, _ORDER.index(f"{name}_{side}")] = value * whole
        rest -= own
    for side, ids in (("l", HAND), ("r", flip[HAND])):
        table[ids, _ORDER.index(f"hand_{side}")] = np.maximum(rest, 0) * whole
    bones = []
    for name, parent, head, tail in _BONES:
        finger, side = name.split("_")[0], name[-1]
        if finger in FINGERS and "_01_" in name:
            head = SOCKETS[finger] if side == "l" else flip[SOCKETS[finger]].tolist()
        bones.append((name, parent, list(head), list(tail)))
    return bones, table


def proportions(hand):
    """Фаланги человеческой длины: кожа тянется вдоль них, перепонки и ладонь остаются на месте."""
    out = np.zeros_like(hand.at)
    at = hand.at[HAND]
    for finger, want in LINKS.items():
        spots = hand.joints(finger)
        own = np.clip(1.6 * sum(_old(f"{finger}_0{k}_l")[HAND] for k in (1, 2, 3)), 0, 1)
        for k, (a, b, long) in enumerate(zip(spots, spots[1:], want)):
            way = b - a
            t = np.clip((at - a) @ way / (way @ way), 0, 1 if k < 2 else 1.1)
            if k == 0:
                t = np.clip((t - 0.55) / 0.45, 0, 1)      # до перепонки ничего не движется
            move = way * (long / np.linalg.norm(way) - 1)
            out[HAND] += own[:, None] * t[:, None] * move
            # Суставы стоят там же, куда уехала кожа вокруг них.
            for j, (name, end) in enumerate(((f"{finger}_02_l", 2), (f"{finger}_03_l", 2), (f"{finger}_03_l", 3))):
                if j >= k:
                    out[list(_BONES[_ORDER.index(name)][end])] += move
    return out


# --- Кости, мышцы и жир под кожей ---------------------------------------------------------
#
# Поля меряют, насколько в точке кожи видна кость, мышца или жир. Складываем их со своей толщиной у обычной кисти, худой, сильной,
# полной и старой. Обхват ладони у полных больше на 0,035 см с каждого килограмма (ANSUR II), отсюда толщина жира.

def _spot(at, centre, wide, long):
    """Пятно на коже: 1 в середине, к краям сходит на нет."""
    return np.exp(-((at[:, 0] - centre[0]) / wide) ** 2 - ((at[:, 1] - centre[1]) / long) ** 2)


def fields(hand):
    """Что лежит под кожей этой кисти, по точкам HAND."""
    at, n = hand.at[HAND], hand.normals[HAND]
    top, sole = ramp(0.05, 0.60, n[:, 2]), ramp(0.05, 0.60, -n[:, 2])
    member = {f: sum(_old(f"{f}_0{k}_l")[HAND] for k in (1, 2, 3)) for f in FINGERS}
    free = np.clip(sum(member.values()), 0, 1)
    spots = {f: hand.joints(f) for f in FINGERS}
    four = [spots[f] for f in FINGERS[1:]]
    out = {}
    # Костяшки и ямки между ними.
    out["knuckle"] = top * np.max([_spot(at, s[0] + [0, 0.10, 0], 0.72, 1.10) * k for s, k in zip(four, (1.0, 1.1, 0.9, 0.85))], axis=0)
    between = [((a[0] + b[0]) / 2 + (a[1] - a[0] + b[1] - b[0]) * 0.09) for a, b in zip(four, four[1:])]
    out["valley"] = top * np.max([_spot(at, b, 0.42, 0.95) for b in between], axis=0) * (1 - free)
    # Впадины между пястными костями, от костяшек к запястью. У стариков и худых там не остаётся мышц.
    furrow = np.zeros(len(HAND))
    for a, b, root in zip(four, four[1:], (0.75, -0.15, -1.05)):
        middle = (a[0] + b[0]) / 2
        x = np.interp(at[:, 1], [2.0, middle[1]], [root, middle[0]])
        furrow = np.maximum(furrow, np.exp(-((at[:, 0] - x) / 0.45) ** 2))
    out["furrow"] = furrow * top * ramp(2.4, 4.6, at[:, 1]) * (1 - ramp(7.4, 8.6, at[:, 1])) * (1 - free)
    # Мышцы: между большим и указательным, на возвышении большого пальца и по краю ладони под мизинцем.
    thumb = spots["thumb"]
    web = (spots["index"][0] * 0.55 + thumb[0] * 0.10 + thumb[1] * 0.35)
    out["web"] = _spot(at, web, 1.15, 1.7) * ramp(-0.2, 0.5, n[:, 2] + 0.5 * n[:, 0]) * (1 - free)
    ball = thumb[0] * 0.45 + thumb[1] * 0.55
    out["thenar"] = _spot(at, ball + [-0.15, -0.2, 0], 1.45, 1.9) * sole * (1 - free)
    out["edge"] = _spot(at, (-2.7, 3.9), 1.15, 2.4) * ramp(-0.1, 0.5, -n[:, 2] - 0.5 * n[:, 0]) * (1 - free)
    out["cup"] = _spot(at, (-0.2, 5.3), 1.0, 2.0) * sole * (1 - free)
    # Пальцы: утолщения суставов, мякоть между ними. Точка едет от оси пальца, поэтому он толстеет ровно со всех сторон.
    bulge, shaft = np.zeros(len(HAND)), np.zeros(len(HAND))
    away = n.copy()
    for f in FINGERS:
        s = spots[f]
        for k in (0, 1, 2):
            a, b = s[k], s[k + 1]
            t = (at - a) @ (b - a) / ((b - a) @ (b - a))
            on = _old(f"{f}_0{k + 1}_l")[HAND]
            bulge += on * (np.exp(-((t - (1 if k < 2 else 9)) / 0.16) ** 2) + np.exp(-((t - (0 if k > 0 else 9)) / 0.16) ** 2))
            shaft += on * np.interp(t, [0, 0.3, 0.75, 1.0], [0.55, 1, 1, 0.55]) * (1.0, 0.78, 0.55)[k]
            r = at - a - np.clip(t, 0, 1)[:, None] * (b - a)
            r /= np.maximum(np.linalg.norm(r, axis=1, keepdims=True), 1e-6)
            away += on[:, None] * 1.5 * (r - away)
    out["joint"], out["shaft"] = np.clip(bulge, 0, 1), np.clip(shaft, 0, 1)
    out["away"] = away / np.maximum(np.linalg.norm(away, axis=1, keepdims=True), 1e-9)
    out["palm"] = (1 - free) * ramp(0.0, 2.6, at[:, 1])
    out["top"], out["sole"] = top, sole
    return out


# Сколько сантиметров даёт каждое поле: обычной кисти мужчины и женщины, старику, худому, сильному и полному (у них столько на
# всю форму).
USUAL = {"male": dict(knuckle=0.23, valley=-0.22, furrow=-0.07, joint=0.035, web=0.10), "female": dict(knuckle=0.13, valley=-0.13, joint=0.0, web=0.02, shaft=0.02)}
OLD = dict(knuckle=0.08, valley=-0.12, furrow=-0.20, web=-0.22, thenar=-0.10, joint=0.075, shaft=-0.05)
THIN = dict(knuckle=0.14, valley=-0.24, furrow=-0.26, web=-0.26, thenar=-0.17, edge=-0.13, joint=0.015, shaft=-0.075, palm=-0.04)
STRONG = dict(knuckle=0.05, web=0.26, thenar=0.16, edge=0.15, joint=0.02, shaft=0.05, palm=0.04)
FAT = dict(knuckle=-0.42, valley=0.24, furrow=0.10, web=0.10, thenar=0.14, edge=0.16, cup=0.05, joint=-0.03, shaft=0.18, palm=0.33)
# Женская ладонь уже и тоньше мужской и при той же длине (ANSUR II): ширина 7,66 см на 17,94 длины против 8,67 на 19,31.
NARROW = (0.952, 0.945)


def _built(hand, parts, amount=1.0):
    f = fields(hand)
    out = np.zeros_like(hand.at)
    out[HAND] = f["away"] * (amount * sum(k * f[name] for name, k in parts.items()))[:, None]
    return out


def _narrowed(at):
    """Ладонь сужается от запястья к костяшкам, пальцы едут за ней целиком."""
    on = ramp(0.6, 4.5, at[:, 1])
    edge = np.interp(at[:, 1], [0, 8, 11, 20], [1, 1, 0, 0])[:, None]      # у пальцев толщина своя, их сдвигает ладонь
    palm = np.stack([at[:, 0], np.zeros(len(at)), at[:, 2] + 0.55], 1) * [NARROW[0] - 1, 0, NARROW[1] - 1]
    root = np.stack([np.clip(at[:, 0], -4.6, 4.0) * (NARROW[0] - 1), np.zeros(len(at)), np.zeros(len(at))], 1)
    return on[:, None] * (palm * edge + root * (1 - edge))


def human(points, sex, age):
    """Сдвиги, которые делают кисть этого тела человеческой."""
    hand = Hand(points)
    moves = proportions(hand)
    now = Hand(points + hand.back(moves))
    now.at = hand.at + moves
    if age == "child":
        moves = moves + _built(now, USUAL["female"], 0.4)
    if age in ("young", "old"):
        moves = moves + _built(now, USUAL[sex]) + (_built(now, OLD) if age == "old" else 0)
        if sex == "female":
            moves[HAND] += _narrowed(hand.at[HAND])
    return hand.back(moves)


def layers(points, sex):
    """Кисть худого, сильного и полного: сдвиги на всю форму."""
    hand = Hand(points)
    soft = 0.85 if sex == "female" else 1.0
    return [hand.back(_built(hand, parts, k)) for parts, k in ((THIN, 0.8 if sex == "female" else 1.0), (STRONG, soft), (FAT, soft))]


def share(points):
    """1 на кисти, 0 выше запястья: где кисть полнеет и худеет сама, а не вместе с предплечьем. Суставы пальцев тоже её."""
    out = np.zeros(len(points))
    for side in (points, points[mh.mirror()] * [-1, 1, 1]):
        hand = Hand(side)
        away = np.linalg.norm(hand.at - [0, 9, -1], axis=1)
        part = ramp(0.2, 2.4, hand.at[:, 1]) * (away < 13)
        out = np.maximum(out, part if side is points else part[mh.mirror()])
    return out

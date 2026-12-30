"""Ступня: одна вылепленная мужская ступня, из которой получаются все остальные.

По обмерам 6068 человек женская ступня это та же мужская, уменьшенная в 0,90 раза во все стороны (ANSUR II, при росте 177 и 164).
А в MakeHuman она была плоской, как ласта: подъём на сантиметр ниже людского, лодыжек нет, пятка коробкой. Поэтому форму
берём одну, лепим её по обмерам и ставим каждому взрослому и ребёнку под его лодыжку, в его размере.

Все размеры в сантиметрах для ступни длиной 27 см. x наружу, y вверх от пола, z вперёд от пятки. Числа и источники:
KNOWLEDGE.md, «Кисти и ступни».
"""
import numpy as np

import makehuman as mh
from limbs import SKIN, joint, ramp

LONG = 27.03
# Длина ступни в сантиметрах при росте 177 и 164.
SIZE = {"male": 27.03, "female": 24.41}
_QUADS = mh.quads("body")[mh.face_classes() == "foot.L"]
FOOT = np.unique(_QUADS)
TRIS = np.concatenate([_QUADS[:, [0, 1, 2]], _QUADS[:, [0, 2, 3]]])
_LEFT = mh.BASE[:, 0] > 0
# Перепонки между пальцами: где они поперёк стопы, где вдоль неё были в MakeHuman и на сколько длиннее там надо сделать саму
# стопу. Пальцы ног у него длинные, как на руке.
GAPS = np.array([-1.58, 0.18, 1.72, 3.20])
WEBS = np.array([22.3, 22.3, 21.8, 20.8])
SHIFT = np.array([1.05, 1.05, 1.05, 0.95])
TOES = [(-3.05, 26.97, 0.08, 1.05), (-0.70, 26.90, 0.55, 1.10), (0.97, 26.10, 0.52, 1.12), (2.45, 24.60, 0.58, 1.12), (3.85, 23.40, 0.62, 1.12)]     # середина, кончик, на сколько опустить, во сколько раз шире


def _axes(points):
    """Пол, край пятки и размер ступни этого тела."""
    here = points[FOOT]
    floor, back = here[:, 1].min(), here[:, 2].min()
    return floor, back, np.ptp(here[:, 2])


def _normals(at):
    n, out = np.cross(at[TRIS[:, 1]] - at[TRIS[:, 0]], at[TRIS[:, 2]] - at[TRIS[:, 0]]), np.zeros_like(at)
    for k in range(3):
        np.add.at(out, TRIS[:, k], n)
    return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)


class Foot:
    """Своя ступня в сантиметрах: места всех левых точек ниже середины голени и сустав лодыжки."""

    def __init__(self, man):
        floor, back, long = _axes(man)
        self.cm = LONG / long
        ankle = joint(man, "foot_l")
        middle = ankle[0] + 0.6 / self.cm
        self.at = (man - [middle, floor, back]) * self.cm
        self.sculpt()
        self.ankle = np.array([-0.6, 7.15, 6.55])

    def sculpt(self):
        at = self.at
        self.toes(at)
        n = _normals(at)
        push = np.zeros(len(at))
        x, y, z = at.T
        bump = lambda cy, cz, ry, rz: np.exp(-((y - cy) / ry) ** 2 - ((z - cz) / rz) ** 2)
        outer, inner = ramp(0.15, 0.65, n[:, 0]), ramp(0.15, 0.65, -n[:, 0])
        # Лодыжки: наружная ниже и дальше назад, внутренняя выше и ближе вперёд. За ними ямки, между ямками сухожилие.
        push += 0.50 * outer * bump(7.0, 5.8, 1.50, 1.40) + 0.46 * inner * bump(8.1, 7.0, 1.50, 1.40)
        push -= 0.42 * outer * bump(6.4, 3.4, 1.7, 1.05) + 0.40 * inner * bump(7.2, 3.9, 1.8, 1.2)
        # Под наружной лодыжкой впадина, на краю стопы бугорок пятой плюсневой кости.
        push -= 0.16 * outer * bump(4.6, 7.4, 0.9, 1.6)
        push += 0.18 * outer * bump(1.9, 12.6, 1.0, 1.2)
        # Пятка шире и круглее.
        push += 0.32 * (outer + inner) * bump(2.2, 3.6, 2.2, 2.8)
        at += n * push[:, None]
        # Наружный край подошвы и мякоть под мизинцем лежат на полу.
        sole = ramp(0.1, 0.6, -n[:, 1])
        at[:, 1] -= sole * ramp(0.8, 2.4, x) * ramp(8.0, 12.0, z) * (1 - ramp(20.8, 22.0, z)) * np.clip(at[:, 1] - 0.06, 0, 1.0) * 0.8

    def toes(self, at):
        x, y, z = at.copy().T
        web, more = np.interp(x, GAPS, WEBS), np.interp(x, [-4.8, -3.4, *GAPS], [0.35, 0.75, *SHIFT])
        number = np.searchsorted(GAPS, x)
        middle, tip, drop, wide = (np.array([t[k] for t in TOES])[number] for k in range(4))
        t = np.clip((z - web) / (tip - web), 0, 1)
        at[:, 2] += more * np.where(z < web, ramp(0, 1, (z - 16.5) / (web - 16.5)), 1 - t)
        low = z > 16.5
        # Подушечки касаются пола, пальцы лежат рядом, без щелей.
        at[:, 1] -= np.minimum(drop, np.maximum(y - 0.04, 0)) * ramp(0.10, 0.70, t) * low
        at[:, 0] += (x - middle) * (wide - 1) * ramp(0.0, 0.25, t) * low
        neck = np.exp(-((t - 0.10) / 0.22) ** 2) * low * (number == 0)      # у большого пальца шейка не тоньше самого пальца
        at[:, 0] += (x - middle) * 0.16 * neck

    def fields(self):
        """Где на ступне кость, где жир и мышцы: доли 0..1 для каждой точки и куда смотрит кожа."""
        at, n = self.at, _normals(self.at)
        x, y, z = at.T
        bump = lambda cy, cz, ry, rz: np.exp(-((y - cy) / ry) ** 2 - ((z - cz) / rz) ** 2)
        outer, inner = ramp(0.15, 0.65, n[:, 0]), ramp(0.15, 0.65, -n[:, 0])
        up, sole, toes = ramp(-0.1, 0.6, n[:, 1]), ramp(0.35, 0.8, -n[:, 1]), ramp(-2.0, 0.8, z - np.interp(x, GAPS, WEBS + SHIFT))
        ankle = np.maximum(outer * bump(7.0, 5.8, 1.50, 1.40), inner * bump(8.1, 7.0, 1.50, 1.40))
        behind = np.maximum(outer * bump(6.6, 3.4, 2.2, 1.1), inner * bump(7.4, 3.9, 2.3, 1.2))
        return dict(ankle=ankle, behind=behind, top=up * ramp(5.0, 9.0, z) * (1 - toes), side=(outer + inner) * (1 - toes) * ramp(1.0, 3.5, z), toes=toes * (1 - sole),
                    heel=(outer + inner) * bump(2.4, 2.6, 2.4, 2.6), leg=ramp(5.5, 8.5, y) * (1 - up * 0.4) * (1 - 0.6 * ramp(0.3, 0.9, -n[:, 2]) * (1 - ramp(8.5, 12.0, y)))), n


# Сколько сантиметров кожи даёт каждый слой на всю форму. У полных обхват ступни больше на 0,045 см с каждого килограмма (ANSUR II).
FAT = dict(ankle=-0.32, behind=0.30, top=0.40, side=0.22, toes=0.12, heel=0.25, leg=0.58)
THIN = dict(ankle=0.14, behind=-0.22, top=-0.13, side=-0.06, toes=-0.05, leg=-0.05)
STRONG = dict(ankle=0.03, top=0.10, side=0.08, toes=0.03, behind=-0.05)
OLD = dict(ankle=0.10, behind=-0.18, top=-0.10, side=-0.05, toes=-0.02)


def _place(points, sex, age):
    """Лодыжка этого тела на полу и сколько его единиц в сантиметре нашей ступни."""
    floor, _, long = _axes(points)
    if age in ("young", "old"):
        long = SIZE[sex] / {"male": 177.0, "female": 164.0}[sex] * np.ptp(points[SKIN, 1])
    ankle = joint(points, "foot_l")
    return np.array([ankle[0], floor, ankle[2]]), long / LONG


def _both(moves):
    """То же справа, зеркально."""
    ids = np.flatnonzero(np.abs(moves).sum(1) > 0)
    moves[mh.mirror()[ids]] = moves[ids] * [-1, 1, 1]
    return moves


def _share(points, spot, cm):
    """1 на ступне, 0 выше лодыжек: там нога уже своя (muscles.py)."""
    return np.where(points[:, 0] > 0, ramp(13.0, 8.0, (points[:, 1] - spot[1]) / cm), 0)


_BODY = mh.quads("body")
_SHIN = _BODY[(mh.BASE[_BODY][:, :, 0].min(1) > 0.2) & (mh.BASE[_BODY][:, :, 1].max(1) < -5.0)]
_SHIN = np.concatenate([_SHIN[:, [0, 1, 2]], _SHIN[:, [0, 2, 3]]])


def _rings(at, levels):
    """Середина и полуразмер ноги поперёк на этих высотах, по x и z."""
    out = []
    t = at[_SHIN]
    for level in levels:
        d, spots = t[:, :, 1] - level, []
        for a, b in ((0, 1), (1, 2), (2, 0)):
            m = (d[:, a] > 0) != (d[:, b] > 0)
            k = d[m, a] / (d[m, a] - d[m, b])
            spots.append(t[m, a] + (t[m, b] - t[m, a]) * k[:, None])
        spots = np.concatenate(spots)[:, [0, 2]]
        out.append(np.concatenate([(spots.max(0) + spots.min(0)) / 2, np.ptp(spots, axis=0) / 2]))
    return np.array(out).T


def _fitted(at, body):
    """Над лодыжками наша ступня переходит в ногу этого человека: сечения те же, что у него, поэтому на стыке нет уступа."""
    levels = np.arange(9.0, 14.1, 0.5)
    ours, theirs = _rings(at, levels), _rings(body, levels)
    y, out = at[:, 1], at.copy()
    on = ramp(7.6, 11.5, y)
    for axis, k in ((0, 0), (2, 1)):
        own, want = (np.stack([np.interp(y, levels, r[k]), np.interp(y, levels, r[k + 2])]) for r in (ours, theirs))
        out[:, axis] += on * (want[0] + (at[:, axis] - own[0]) * want[1] / own[1] - at[:, axis])
    return out


def human(points, sex, age, foot):
    """Сдвиги, которые ставят этому телу нашу ступню. Второе: какая доля точки теперь принадлежит ей."""
    spot, cm = _place(points, sex, age)
    at = foot.at.copy()
    parts, n = foot.fields()
    if sex == "female" or age == "child":                 # у женщин и детей лодыжки глаже
        at -= n * (0.24 * parts["ankle"] - 0.10 * parts["behind"])[:, None]
    if age == "old":
        at += n * sum(k * parts[name] for name, k in OLD.items())[:, None]
    at = _fitted(at, (points - spot) / cm + [foot.ankle[0], 0, foot.ankle[2]])
    own = spot + (at - [foot.ankle[0], 0, foot.ankle[2]]) * cm
    share = _share(points, spot, cm)
    skin = np.isin(np.arange(len(points)), SKIN)
    moves = (own - points) * (share * skin)[:, None]
    return _both(moves) + ball(points, spot, cm), np.maximum(share, share[mh.mirror()])


def ball(points, spot=None, cm=None):
    """Сустав, на котором ступня перекатывается, стоит в головках плюсневых костей, а не у самого пола. Сдвиги его и кончика пальцев."""
    if cm is None:
        spot, cm = _place(points, None, None)
    out = np.zeros_like(points)
    for end, at in ((2, (0.50, 1.60, 13.55)), (3, (-0.10, 0.90, 19.85))):      # от лодыжки: вбок, вверх от пола, вперёд
        ids = list(next(b for b in mh.rig()[0] if b[0] == "ball_l")[end])
        out[ids] = spot + np.array(at) * cm - points[ids].mean(0)
    return _both(out)


def layers(points, sex, foot):
    """Ступня худого, сильного и полного: сдвиги на всю форму."""
    spot, cm = _place(points, sex, "young")
    share = _share(points, spot, cm) * np.isin(np.arange(len(points)), SKIN)
    parts, n = foot.fields()
    soft = 0.76 if sex == "female" else 1.0               # женщина на всю форму тяжелеет на 43 кг, мужчина на 57
    return [_both(n * (k * cm * share * sum(v * parts[name] for name, v in kind.items()))[:, None]) for kind, k in ((THIN, soft), (STRONG, soft), (FAT, soft))]


def slim_ankle(points, sex):
    """Какая доля полноты остаётся над лодыжкой. В MakeHuman обхват щиколотки рос на 7,9 см там, где у живых мужчин на 4,5."""
    spot, cm = _place(points, sex, "young")
    high = (points[:, 1] - spot[1]) / cm
    return 1 - (0.15 if sex == "female" else 0.42) * ramp(22.0, 13.0, high)

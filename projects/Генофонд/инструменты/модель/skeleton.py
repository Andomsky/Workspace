"""Скелет: чем один отличается от другого и как эта разница двигает тело.

По обмерам 6068 человек (ANSUR II, KNOWLEDGE.md «Скелет: какие бывают») при равных росте и весе кости различаются
по пяти почти независимым осям:
1. длинные ноги, предплечья и кисти против длинного туловища;
2. толщина костей: запястья, лодыжки, ширина кистей и стоп;
3. голова: широкая и высокая против узкой;
4. ширина клетки и плеч;
5. таз. С шириной плеч он не связан вовсе.
Поэтому каждая кость здесь меняется сама по себе. Кость это жёсткий отрезок: он длиннее, короче, толще или стоит
иначе, а кожа, мышцы и одежда едут за ним. Всё задано долями: 0,05 это на 5% длиннее.
"""
import numpy as np
from scipy.interpolate import PchipInterpolator, RBFInterpolator

import limbs
import makehuman as mh
import trunk
from trunk import ramp

# Высоты над полом в долях роста: мужчины и женщины. Слева y нейтрального тела или сустав.
STAND = {
    "male": {"foot_l": 0.0407, "calf_l": 0.2808, "crotch": 0.4864, "thigh_l": 0.519, 1.95: 0.6067, 2.55: 0.6372, 3.92: 0.7330, 5.42: 0.8161, 6.05: 0.8617},
    "female": {"foot_l": 0.0385, "calf_l": 0.2830, "crotch": 0.4843, "thigh_l": 0.519, 1.95: 0.6100, 2.55: 0.6470, 3.92: 0.7270, 5.42: 0.8150, 6.05: 0.8571},
}
# У детей ноги растут позже туловища: к году сидячий рост 62% от стоячего, к 6 годам 54, к 12 годам 52, как у взрослых.
YOUNG = {"child": {"calf_l": 0.284, "crotch": 0.488, "thigh_l": 0.523}, "baby": {"crotch": 0.374}}
FOOT = {"male": 0.1525, "female": 0.1490}
SKIN = trunk.BODY[trunk.BODY < 13380]
ARM = trunk._arms


def arm_share(neutral):
    """1 на руке вместе с дельтой, 0 на туловище: рука переезжает целиком вслед за плечом."""
    return ramp(0.02, 0.60, ARM)


def crotch(points, neutral):
    near = SKIN[(np.abs(neutral[SKIN, 0]) < 0.06) & (neutral[SKIN, 1] < 0.2) & (neutral[SKIN, 1] > -1)]
    return points[near, 1].min()


def stand(points, neutral, sex, age):
    """Ставит суставы на человеческие высоты. Кости меняют длину, а толщина ноги и сечения туловища остаются."""
    want = STAND[sex] if age in ("young", "old") else YOUNG[age]
    low, tall = points[SKIN, 1].min(), np.ptp(points[SKIN, 1])
    body = SKIN[ARM[SKIN] < 0.1]
    now = {k: (crotch(points, neutral) if k == "crotch" else limbs.joint(points, k)[1] if isinstance(k, str)
               else points[body][np.abs(neutral[body, 1] - k) < 0.12][:, 1].mean()) for k in want}
    ends = [(low, 0.0), *sorted(zip(now.values(), want.values())), (low + tall, 1.0)]
    if 6.05 not in want:                                  # у детей выше таза всё остаётся на месте
        pelvis = points[body][np.abs(neutral[body, 1] - 1.95) < 0.12][:, 1].mean()
        ends.insert(-1, (pelvis, (pelvis - low) / tall))
    else:                                                 # голова своей высоты не меняет
        ends[-1] = (low + tall, ends[-2][1] + (low + tall - ends[-2][0]) / tall)
    a, b = np.array(ends).T
    level = PchipInterpolator(a, low + b * tall, extrapolate=True)
    out = np.zeros_like(points)
    share, shoulder = arm_share(neutral), limbs.joint(points, "upperarm_l")[1]
    out[:, 1] = (level(np.clip(points[:, 1], low, low + tall)) - np.clip(points[:, 1], low, low + tall)) * (1 - share) + (level(shoulder) - shoulder) * share
    return out


# Низ черепа и низ шеи по глубине: от угла челюсти через отросток за ухом к затылочному бугру, от ямки между ключицами к седьмому позвонку.
SKULL_LINE = lambda z: np.interp(z, [-0.45, 0.35, 0.80], [6.95, 6.72, 6.28])
NECK_LINE = lambda z: np.interp(z, [-0.38, 0.78], [6.05, 5.42])


def neck_base(points, neutral, sex):
    """Ямка между ключицами и седьмой позвонок на своих высотах (`STAND`), голова и плечи на месте. `stand` берёт средние по кольцу кожи вместе
    с трапецией, и у мужчин шея выходила на 2–3 см длиннее живой, а у женщин спереди на 2 короче («слишком ли длинная шея?», владелец, 30.12). Боковой корень шеи не
    трогаем: у живых он ниже седьмого позвонка, а вместе с ним поднялась бы трапеция, и плечи стали бы круче."""
    low, tall = points[SKIN, 1].min(), np.ptp(points[SKIN, 1])
    x, y, z = np.abs(neutral[:, 0]), neutral[:, 1], neutral[:, 2]
    at = lambda spot: points[SKIN[np.argsort(((neutral[SKIN] - spot) ** 2).sum(1))[:3]], 1].mean()
    lift = np.interp(z, [-0.38, 0.78], [low + STAND[sex][6.05] * tall - at((0, 6.05, -0.38)), low + STAND[sex][5.42] * tall - at((0, 5.42, 0.78))])
    base = NECK_LINE(z)
    out = np.zeros_like(points)
    out[:, 1] = lift * (1 - ramp(0, 1, (y - base) / (SKULL_LINE(z) - base))) * ramp(-1.25, -0.10, y - base) * (1 - ramp(0.10, 1.05, x)) * (1 - arm_share(neutral))
    return out


def feet(points, neutral, share):
    """Стопа длиннее на эту долю, шире на половину её. Растёт от лодыжки, подошва остаётся на полу."""
    out = np.zeros_like(points)
    for side in "lr":
        ankle, sign = limbs.joint(points, f"foot_{side}"), 1 if side == "l" else -1
        on = (np.sign(neutral[:, 0]) == sign) * ramp(-7.05, -7.55, neutral[:, 1])
        out[:, 2] += (points[:, 2] - ankle[2]) * share * on
        out[:, 0] += (points[:, 0] - ankle[0]) * 0.5 * share * on
    return out


# Линия от шеи к плечу, как видно спереди: сантиметров от середины и высота над полом в позе А, рост 177 и 164. В стойке
# ключица опускается, и плечевая точка встаёт на свои 0,817 роста. Наклон 22 градуса: из длины плеча (15,1 и 13,5 см) и
# ширины между плечевыми точками в ANSUR II. Голова в игре на 4,5% крупнее, подбородок ниже, поэтому женские плечи опущены ещё на сантиметр. В MakeHuman у мужчин было 36, шея выглядела перекачанной, а плечи опущенными.
SHOULDER = {"male": [(7.2, 152.0), (8.4, 150.9), (10, 150.0), (12, 149.2), (14, 148.5), (16, 147.8), (18, 147.1), (20.4, 145.9)],
            "female": [(6.2, 140.6), (7.4, 139.2), (9, 138.0), (11, 137.1), (13, 136.3), (15, 135.6), (17, 134.6), (18.1, 133.9)]}
NECK = {"male": [(0.862, 6.7), (0.872, 6.1), (0.885, 5.85)], "female": [(0.864, 5.6), (0.874, 5.05), (0.886, 4.8)]}      # полуширина шеи по высотам, см


def top_line(points, x):
    """Высота кожи сверху на таком удалении от середины, ниже головы."""
    t = points[limbs.TRIS]
    s = t[:, :, 0] - x
    roof, best = points[SKIN, 1].min() + 0.905 * np.ptp(points[SKIN, 1]), 0
    for a, b in ((0, 1), (1, 2), (2, 0)):
        m = (s[:, a] > 0) != (s[:, b] > 0)
        k = s[m, a] / (s[m, a] - s[m, b])
        y = t[m, a, 1] + (t[m, b, 1] - t[m, a, 1]) * k
        best = max(best, y[y < roof].max(initial=0))
    return best


def neck_side(points, y):
    near = SKIN[(np.abs(points[SKIN, 1] - y) < 0.06) & (np.abs(points[SKIN, 0]) < 1.4)]
    return np.abs(points[near, 0]).max()


def shoulder_line(points, neutral, sex):
    """Плечи прямее, шея суше: край плеча поднимается вместе с рукой, а скат к нему ложится по обмерам."""
    cm, low = trunk.HEIGHT[sex] / np.ptp(points[SKIN, 1]), points[SKIN, 1].min()
    edge, height = SHOULDER[sex][-1]
    move = slope(points, neutral, top_line(points, edge / cm) - (low + height / cm))
    now, spots, shifts = points + move, [], []
    for x, y in SHOULDER[sex]:
        spots.append((x / cm, top_line(now, x / cm))), shifts.append((0, low + y / cm - spots[-1][1]))
    for share, half in NECK[sex]:
        y = low + share * trunk.HEIGHT[sex] / cm
        spots.append((neck_side(now, y), y)), shifts.append((half / cm - spots[-1][0], 0))
    # Что держит форму: ключица у грудины, грудь, край дельты, рука, челюсть и затылок.
    for x, y in ((2.0, 0.80), (6, 0.795), (10, 0.79), (15, 0.785), (24, 0.79), (26, 0.75), (20, 0.74), (0, 0.76), (10, 0.74), (0, 0.84), (0, 0.90), (6, 0.915), (8, 0.93), (30, 0.72)):
        spots.append((x / cm, low + y * trunk.HEIGHT[sex] / cm)), shifts.append((0, 0))
    spots, shifts = np.array(spots), np.array(shifts)
    both = np.vstack([spots, spots[spots[:, 0] > 0.05] * [-1, 1]]), np.vstack([shifts, shifts[spots[:, 0] > 0.05] * [-1, 1]])
    field = RBFInterpolator(*both, kernel="thin_plate_spline", smoothing=1e-4)
    on = ramp(4.55, 5.05, neutral[:, 1]) * (1 - ramp(6.35, 6.75, neutral[:, 1])) * (np.abs(points[:, 0]) * cm < 28)
    move[on > 0, :2] += field(now[on > 0, :2]) * on[on > 0, None]
    return move


def human(points, neutral, sex, age):
    """Сдвиги, которые дают этому телу человеческие длины костей ноги, стопы и туловища."""
    move = stand(points, neutral, sex, age)
    foot = SKIN[(neutral[SKIN, 1] < -7.5) & (neutral[SKIN, 0] > 0)]
    own = np.ptp((points + move)[foot, 2]) / np.ptp((points + move)[SKIN, 1])
    if age != "baby":
        move = move + feet(points + move, neutral, FOOT[sex] / own - 1)
    return move


# --- Одна кость длиннее, толще или стоит иначе ------------------------------------------
#
# Каждая функция: тело и доля -> сдвиги всех точек вместе с суставами и одеждой. Они линейны, поэтому из них складываются
# и отличия народов, и ползунки, и шаблоны телосложения.

def _leg(points, neutral, bone, share):
    start, end = {"thigh": ("thigh_l", "calf_l"), "calf": ("calf_l", "foot_l")}[bone]
    a, b = limbs.joint(points, start), limbs.joint(points, end)
    top = a[1] - 0.35 if bone == "thigh" else a[1]        # у паха кожа ещё держится за таз
    along = np.clip((top - points[:, 1]) / (top - b[1]), 0, 1) * (1 - arm_share(neutral))
    way = (b - a) * share
    return np.stack([np.sign(neutral[:, 0]) * way[0] * along, way[1] * along, way[2] * along], 1)


def same_height(points, neutral, moves, low=0.63, high=5.35):
    """Рост у человека один: на сколько выросли ноги или поясница, на столько короче остальное между low и high. Голова выше
    high остаётся какой была, и шея тоже: её длину меняет только свой ползунок (слова владельца, 30.12)."""
    extra = np.ptp((points + moves)[SKIN, 1]) - np.ptp(points[SKIN, 1])
    share, arm = np.clip((neutral[:, 1] - low) / (high - low), 0, 1), arm_share(neutral)
    out, held = moves.copy(), (5.10 - low) / (high - low)
    # Верх плеча едет вместе с рукой, а не с шеей: иначе между трапецией и дельтой вставала ступенька.
    share += (held - share) * ramp(0.50, 1.25, np.abs(neutral[:, 0])) * (share > held)
    out[:, 1] -= extra * (share * (1 - arm) + arm * held)
    return out


def legs(points, neutral, share):
    """Обе кости ноги, а туловище при том же росте короче. Голень тянется чуть сильнее бедра, как и у людей."""
    return same_height(points, neutral, _leg(points, neutral, "thigh", 0.93 * share) + _leg(points, neutral, "calf", 1.10 * share))


def _arm(points, neutral, bone, share):
    start, end = {"upperarm": ("upperarm_l", "lowerarm_l"), "lowerarm": ("lowerarm_l", "hand_l")}[bone]
    a, b = limbs.joint(points, start), limbs.joint(points, end)
    p = points * np.stack([np.sign(neutral[:, 0]), np.ones(len(points)), np.ones(len(points))], 1)
    along = np.clip((p - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1) * arm_share(neutral)
    way = (b - a) * share
    return np.stack([np.sign(neutral[:, 0]) * way[0] * along, way[1] * along, way[2] * along], 1)


def upperarm(points, neutral, share):
    return _arm(points, neutral, "upperarm", share)


def forearm(points, neutral, share):
    return _arm(points, neutral, "lowerarm", share)


def hand(points, neutral, share):
    out = np.zeros_like(points)
    for side in "lr":
        wrist, sign = limbs.joint(points, f"hand_{side}"), 1 if side == "l" else -1
        elbow = limbs.joint(points, f"lowerarm_{side}")
        beyond = (points - wrist) @ (wrist - elbow) / np.linalg.norm(wrist - elbow)
        out += (points - wrist) * share * ((np.sign(neutral[:, 0]) == sign) * ramp(-0.05, 0.45, beyond) * arm_share(neutral))[:, None]
    return out


def shoulders(points, neutral, share):
    """Ключицы длиннее: руки едут в стороны целиком, верх клетки раздаётся вслед за ними до самой подмышки. Когда бок у подмышки
    отставал, узкие плечи вдавливали руку в торс, и сзади ложилась складка."""
    x, y = np.abs(neutral[:, 0]), neutral[:, 1]
    reach = limbs.joint(points, "upperarm_l")[0] * share
    girdle = np.clip(x / 1.75, 0, 1) * ramp(2.9, 4.35, y) * (1 - ramp(5.35, 5.90, y))      # голова от ширины плеч не зависит
    arm = arm_share(neutral)
    out = np.zeros_like(points)
    out[:, 0] = np.sign(neutral[:, 0]) * reach * (arm + girdle * (1 - arm))
    return out


def slope(points, neutral, drop):
    """Лопатки ниже: плечи покатые. drop в единицах тела, минус поднимает. Скат наклоняется целиком, ровно от шеи к плечу: шея при этом
    не вытягивается («из-за опущенных плеч шея стала слишком длинной», владелец, 29.12), а вогнутость линии остаётся какой была."""
    x, y, arm = np.abs(neutral[:, 0]), neutral[:, 1], arm_share(neutral)
    out = np.zeros_like(points)
    along = np.clip((x - 0.50) / 1.35, 0, 1)
    out[:, 1] = -drop * np.maximum(arm, along * ramp(4.2, 5.1, y) * (1 - ramp(5.95, 6.45, y)))
    return out


def _wide(points, neutral, share, level, reach=1.0):
    """Туловище шире на долю share там, где level(y) = 1. Рука при этом отодвигается вместе с боком."""
    y, arm = neutral[:, 1], arm_share(neutral)
    out = np.zeros_like(points)
    out[:, 0] = points[:, 0] * share * level(y) * (1 - arm) * reach
    return out


# За рёбрами понемногу идёт и живот: по обмерам на лишний сантиметр глубины клетки он глубже на 0,2–0,3, на сантиметр ширины талия шире на
# 0,2–0,4. Раньше глубокая клетка обрывалась на трёх сантиметрах, и поперёк живота ложилась ступенька (владелец, 29.12).
_CAGE = PchipInterpolator([0.9, 2.05, 2.8, 3.4, 4.5, 5.2, 5.5], [0, 0.30, 0.76, 1, 1, 0.35, 0])
CAGE = lambda y: _CAGE(np.clip(y, 0.9, 5.5))
_DEPTH = PchipInterpolator([0.9, 2.05, 2.9, 3.7, 4.5, 5.2, 5.5], [0, 0.26, 0.68, 1, 0.95, 0.35, 0])
DEPTH = lambda y: _DEPTH(np.clip(y, 0.9, 5.5))
_ARCH = PchipInterpolator([1.2, 2.05, 2.65, 3.1, 3.8, 4.4], [0, 0.35, 1, 0.9, 0.3, 0])
ARCH = lambda y: _ARCH(np.clip(y, 1.2, 4.4))
# Самое широкое у таза это гребни и вертелы. За ним идут и бёдра, и талия: по обмерам на лишний сантиметр таза при том же росте и
# весе талия шире на 0,54 см у мужчин и на 0,36 у женщин, обхват бедра больше на 0,6, а клетка прежняя.
_PELVIS = PchipInterpolator([-3.2, -1.5, -0.2, 0.6, 1.2, 1.7, 2.1, 2.6, 3.1, 3.7], [0, 0.30, 0.74, 0.92, 1, 0.84, 0.58, 0.40, 0.20, 0])
PELVIS = lambda y: _PELVIS(np.clip(y, -3.2, 3.7))


def cage(points, neutral, share):
    """Рёбра длиннее в стороны: клетка шире. Там, где грудная мышца подходит к плечу, кожа держится за руку, а рука от ширины рёбер
    не уезжает: иначе широкая клетка наползала на плечо складкой."""
    x, y = np.abs(neutral[:, 0]), neutral[:, 1]
    return _wide(points, neutral, share, CAGE) * (1 - 0.8 * ramp(1.15, 1.72, x) * ramp(4.05, 4.65, y))[:, None]


def deep(points, neutral, share):
    """Клетка глубже: грудина дальше от позвоночника. Вперёд уходит больше, чем назад."""
    y, z = neutral[:, 1], points[:, 2]
    middle = np.interp(y, [2.0, 4.0, 5.4], [0.35, 0.25, 0.15])
    out = np.zeros_like(points)
    out[:, 2] = (z - middle) * share * np.where(z > middle, 1.25, 0.65) * DEPTH(y) * (1 - arm_share(neutral))
    return out


def arch(points, neutral, share):
    """Рёберная дуга шире: низ клетки раздаётся, туловище становится прямым. Минус: узкий угол, клетка клином."""
    return _wide(points, neutral, share, ARCH)


def pelvis(points, neutral, share):
    """Таз шире вместе с головками бёдер."""
    out = _wide(points, neutral, share, PELVIS)
    for name in ("thigh_l", "thigh_r"):
        ids = list(limbs.BONES[name][0])
        out[ids, 0] = points[ids, 0] * 0.7 * share
    return out


# Куда уходит лишний сантиметр поясницы при том же росте (ANSUR II, мужчины и женщины): гребень таза ниже на 0,60 и 0,81, нижнее ребро выше на
# 0,40 и 0,19, сосок на 0,20 и 0,05, а подмышка, плечо и ярёмная ямка на месте. Раньше место отбирали у всей клетки, и грудь сплющивалась.
_LOIN = PchipInterpolator([0.10, 1.00, 1.95, 2.60, 3.30, 4.10], [0, -0.34, -0.68, 0.32, 0.17, 0])
LOIN = lambda y: _LOIN(np.clip(y, 0.10, 4.10))


def loin(points, neutral, share):
    """Поясница длиннее: рёбра дальше от таза. Доля от расстояния между ними, оно всего 5–6 см. У короткой поясницы и талия
    мельче: тот же прогиб на меньшей высоте выглядел бы ступенькой, поэтому силуэт у таких людей прямее."""
    y = neutral[:, 1]
    gap = points[SKIN][np.abs(neutral[SKIN, 1] - 2.60) < 0.1][:, 1].mean() - points[SKIN][np.abs(neutral[SKIN, 1] - 1.95) < 0.1][:, 1].mean()
    out = np.zeros_like(points)
    out[:, 1] = gap * share * LOIN(y) * (1 - arm_share(neutral))
    if share < 0:
        body = SKIN[ARM[SKIN] < 0.02]
        level = np.arange(1.3, 3.45, 0.1)
        wide = np.array([np.sort(np.abs(points[body][np.abs(neutral[body, 1] - a) < 0.12, 0]))[-4:].mean() for a in level])
        dent = np.maximum(np.interp(level, level[[0, -1]], wide[[0, -1]]) - wide, 0) / wide
        out[:, 0] -= points[:, 0] * 0.7 * share * np.interp(y, level, dent, left=0, right=0) * (1 - arm_share(neutral))
    return out


def neck(points, neutral, share):
    y = neutral[:, 1]
    long = limbs.joint(points, "head")[1] - limbs.joint(points, "neck_01")[1]
    out = np.zeros_like(points)
    # Рост прежний и голова прежняя: на сколько длиннее шея, на столько ниже встаёт всё тело от стоп до плеч.
    arm, feet = arm_share(neutral), neutral[SKIN, 1].min()
    # Тянется сама шея, и спереди, и сзади, а трапеция рядом с ней опускается вместе с плечами: иначе шея переходила в плечи прямым конусом.
    beside, z = ramp(0.50, 1.35, np.abs(neutral[:, 0])), neutral[:, 2]
    low, high = (-0.07, -0.13) if share > 0 else (-0.30, 0.04)     # короткая шея сжимается вся, иначе на горле ложилась складка
    low, high = NECK_LINE(z) + low + 0.15 * beside, SKULL_LINE(z) + high + 0.15 * beside
    stretch = np.clip((y - low) / (high - low), 0, 1)
    stretch = stretch * stretch * (3 - 2 * stretch)
    out[:, 1] = long * share * (stretch * (1 - arm) - np.maximum(np.clip((y - feet) / (5.35 - feet), 0, 1), arm))
    return out


# Где кость лежит под самой кожей: сустав, размах вдоль ноги или руки, насколько она там видна.
JOINTS = [("hand_l", 0.42, 1.0), ("lowerarm_l", 0.50, 0.75), ("calf_l", 0.75, 0.70), ("foot_l", 0.55, 1.0)]


def thick(points, neutral, share):
    """Кости толще: запястья, локти, колени, лодыжки, кисти и стопы. Посередине руки и ноги толщину дают мышцы."""
    out = np.zeros_like(points)
    p = points * np.stack([np.sign(neutral[:, 0]), np.ones(len(points)), np.ones(len(points))], 1)
    chain = {"hand_l": "lowerarm_l", "lowerarm_l": "upperarm_l", "calf_l": "thigh_l", "foot_l": "calf_l"}
    for name, wide, much in JOINTS:
        at = limbs.joint(points, name)
        way = at - limbs.joint(points, chain[name])
        way /= np.linalg.norm(way)
        off = p - at
        along = off @ way
        near = np.exp(-(along / wide) ** 2) * (np.linalg.norm(off - along[:, None] * way, axis=1) < 1.2)
        near *= arm_share(neutral) if name in ("hand_l", "lowerarm_l") else 1 - arm_share(neutral)
        out += (off - along[:, None] * way) * (share * much * near)[:, None]
    # Кисть и стопа шире поперёк, длина прежняя.
    wrist, tip = limbs.joint(points, "hand_l"), limbs.joint(points, "middle_01_l")
    way = (tip - wrist) / np.linalg.norm(tip - wrist)
    off = p - wrist
    along = off @ way
    out += (off - along[:, None] * way) * (0.8 * share * ramp(0.25, 0.7, along) * arm_share(neutral))[:, None]
    ankle = limbs.joint(points, "foot_l")
    out[:, 0] += (p[:, 0] - ankle[0]) * 0.8 * share * ramp(-7.3, -7.7, neutral[:, 1])
    return out * np.stack([np.sign(neutral[:, 0]), np.ones(len(points)), np.ones(len(points))], 1)


def knees(points, neutral, shift):
    """Ось ног: плюс коленями внутрь, минус дугой. shift в единицах тела."""
    y, hip, foot = points[:, 1], limbs.joint(points, "thigh_l")[1], limbs.joint(points, "foot_l")[1]
    t = np.clip((hip - y) / (hip - foot), 0, 1)
    out = np.zeros_like(points)
    out[:, 0] = -np.sign(neutral[:, 0]) * shift * np.sin(np.pi * t) ** 1.3 * (1 - arm_share(neutral))
    return out


def sternum(points, neutral, shift):
    """Грудина вперёд (килем) или вглубь (воронкой), в единицах тела."""
    x, y, z = neutral.T
    out = np.zeros_like(points)
    out[:, 2] = shift * np.exp(-(x / 0.42) ** 2 - ((y - 3.95) / 0.62) ** 2) * ramp(0.4, 0.9, z)
    return out


def waist(points, neutral, share):
    """Талия шире или уже: это не кость, а мягкое между рёбрами и тазом. Вместе с ней понемногу сходятся нижние рёбра и верх таза,
    поэтому линия плавная и вверх, и вниз. Самая узкая спереди 0,65 от ширины бёдер, как на снимках владельца (29.12)."""
    y, x, z = neutral[:, 1], points[:, 0], points[:, 2]
    near = np.exp(-(np.abs(y - 2.35) / 0.72) ** 2.2) * (1 - arm_share(neutral)) * share
    middle = trunk.AXIS
    return np.stack([x * near, np.zeros(len(points)), (z - middle) * 0.45 * near], 1)


def waist_up(points, neutral, share):
    """Самое узкое место выше или ниже."""
    y = neutral[:, 1]
    near = (np.exp(-((y - 1.95) / 0.32) ** 2) - np.exp(-((y - 2.72) / 0.36) ** 2)) * (1 - arm_share(neutral)) * share
    return np.stack([points[:, 0] * near, np.zeros(len(points)), (points[:, 2] - trunk.AXIS) * 0.35 * near], 1)


# Ползунки скелета: что меняется на краях. Край это край живых людей: столько бывает у взрослых одного роста и веса, 0,1–99,9% из 6068
# человек (ANSUR II, таблица в KNOWLEDGE.md, «Какой скелет возможен в природе»). Раньше края были в полтора раза дальше, и клетка на 100
# выходила шире, чем у любого человека («нормален ли это размер у клетки», владелец, 29.12). Шея, скат и ширина плеч ещё мягче, как у
# девятнадцати людей из двадцати: редкие крайности смотрелись слишком сильными (его же слова). Имена те же, что в core/src/sliders.rs.
SLIDERS = {
    "shoulders": ([(shoulders, -0.095)], [(shoulders, 0.075)]), "shoulder_slope": ([(slope, -0.16)], [(slope, 0.095)]),
    "hips": ([(pelvis, -0.125)], [(pelvis, 0.13)]), "leg_length": ([(legs, -0.080)], [(legs, 0.095)]), "neck_length": ([(neck, -0.17)], [(neck, 0.18)]),
    "chest_width": ([(cage, -0.13)], [(cage, 0.15)]), "chest_depth": ([(deep, -0.15)], [(deep, 0.19)]), "torso_vshape": ([(arch, 0.13)], [(arch, -0.14)]),
    "sternum": ([(sternum, -0.28)], [(sternum, 0.25)]), "torso_length": ([(loin, -0.55)], [(loin, 0.65)]),
    "arm_length": ([(upperarm, -0.09), (forearm, -0.08)], [(upperarm, 0.09), (forearm, 0.085)]), "forearm": ([(forearm, -0.115)], [(forearm, 0.135)]),
    "hand_size": ([(hand, -0.10)], [(hand, 0.13)]), "foot_size": ([(feet, -0.095)], [(feet, 0.11)]), "bone_thick": ([(thick, -0.105)], [(thick, 0.13)]),
    "leg_stance": ([(knees, -0.28)], [(knees, 0.24)]), "waist": ([(waist, -0.095)], [(waist, 0.17)]), "waist_height": ([(waist_up, 0.06)], [(waist_up, -0.06)]),
}


def slider(neutral, key):
    """Сдвиги на нижнем и верхнем краю ползунка."""
    return [sum((change(neutral, neutral, share) for change, share in side), np.zeros_like(neutral)) for side in SLIDERS[key]]


CHANGES = dict(legs=legs, upperarm=upperarm, forearm=forearm, hand=hand, feet=feet, shoulders=shoulders, slope=slope, cage=cage, deep=deep, arch=arch, pelvis=pelvis,
               loin=loin, neck=neck, thick=thick, knees=knees, sternum=sternum)

# Чем народы отличаются при одинаковых росте, весе и возрасте, в долях: (мужчины, женщины). Первые два против третьего.
# ANSUR II: 1298 темнокожих и 188 азиатов против 3792 белых. Длина ноги против туловища в модели одна величина: рост тот же.
PEOPLES = {
    "african": dict(legs=(0.036, 0.038), upperarm=(0.011, 0.013), forearm=(0.056, 0.060), hand=(0.040, 0.046), feet=(0.030, 0.032), shoulders=(0.014, 0.014), cage=(-0.030, -0.031),
                    deep=(-0.022, -0.020), arch=(-0.030, -0.025), pelvis=(-0.051, -0.060), thick=(-0.004, -0.008)),
    "asian": dict(legs=(-0.012, -0.011), upperarm=(-0.009, -0.016), forearm=(-0.001, -0.002), hand=(0.002, 0.005), feet=(-0.004, 0.0), shoulders=(0.010, 0.008), cage=(-0.002, -0.003),
                  deep=(-0.014, -0.016), arch=(-0.010, -0.005), pelvis=(0.004, -0.005), thick=(0.010, 0.008)),
}


# Мышцы, которые связывают руку с туловищем. Без них рука была приставленным цилиндром: сзади тонула за лопаткой на 3 см, спереди между
# ней и грудью оставалась яма («вдавливаются в торс», «от рук как будто что-то не так к груди», владелец, 29.12). Места на коже
# нейтрального тела слева, размах вокруг линии, доля толщины вдоль неё и толщина у мужчин и у женщин в сантиметрах.
SHOULDER_MUSCLES = [
    # Задняя дельта: от ости лопатки к середине плеча.
    ([(1.34, 5.30, -0.55), (1.70, 5.12, -0.50), (2.04, 4.84, -0.40), (2.42, 4.38, -0.24), (2.80, 3.86, -0.10)], 0.48, [0.45, 1.0, 1.0, 0.55, 0.0], (1.25, 0.95)),
    # Большая круглая и широчайшая: задний край подмышки.
    ([(1.42, 4.30, -0.52), (1.70, 4.46, -0.36), (2.05, 4.56, -0.34)], 0.28, [0.20, 1.0, 0.45], (0.85, 0.65)),
    # Большая грудная: от груди к плечу, передний край подмышки.
    ([(1.20, 4.22, 1.17), (1.55, 4.34, 0.92), (1.84, 4.52, 0.75), (2.20, 4.64, 0.66)], 0.30, [0.10, 1.0, 0.90, 0.15], (0.95, 0.95)),
]


def shoulder_muscles(points, neutral, sex):
    """Сдвиги кожи от этих мышц, в единицах points."""
    near, n = np.abs(neutral) * [1, 0, 0] + neutral * [0, 1, 1], trunk.skin_normals(points)
    high = np.zeros(len(points))
    for spots, wide, along, thick in SHOULDER_MUSCLES:
        spots = np.array(spots)
        close, part = np.full(len(points), 9.0), np.zeros(len(points))
        for k, (a, b) in enumerate(zip(spots[:-1], spots[1:])):
            t = np.clip((near - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)
            far = np.linalg.norm(near - a - (b - a) * t[:, None], axis=1)
            part, close = np.where(far < close, k + t, part), np.minimum(far, close)
        high = high + thick[sex == "female"] * np.interp(part, range(len(along)), along) * np.exp(-(close / wide) ** 2)
    skin = np.isin(np.arange(len(points)), SKIN)
    return trunk.spread(neutral, n * high[:, None] * skin[:, None], skin) / trunk.cm_of(points, sex)


def head_only(points, moves):
    """Сдвиги головы без того, что в них от роста: в MakeHuman народы ещё и разного роста, и голова уезжала бы с шеи."""
    after = points + moves
    small = np.ptp(after[SKIN, 1]) / np.ptp(points[SKIN, 1])
    a, b = (limbs.joint(p, "neck_01") * 0.35 + limbs.joint(p, "head") * 0.65 for p in (points, after))
    return (after - b) / small + a - points


# Череп: ширина головы, её длина и скулы. Те же обмеры, против европейцев при том же росте.
SKULL = {"african": ((0.003, 0.005), (0.005, 0.023), (0.009, 0.016)), "asian": ((0.037, 0.042), (-0.023, -0.013), (0.051, 0.066))}


def skull_size(points, neutral):
    head = SKIN[neutral[SKIN, 1] > 7.5]
    face = SKIN[(np.abs(neutral[SKIN, 1] - 7.12) < 0.12) & (neutral[SKIN, 2] > 0.5) & (neutral[SKIN, 2] < 1.0)]
    return np.array([np.ptp(points[head, 0]), np.ptp(points[head, 2]), np.ptp(points[face, 0])]) / np.ptp(points[SKIN, 1])


def skull(points, neutral, sex, kind, european):
    """Череп народа нужной ширины и длины. Растёт от ушей: лицо при этом не искажается, а становится шире или площе целиком."""
    side = 0 if sex == "male" else 1
    want = skull_size(european, neutral) * (1 + np.array([v[side] for v in SKULL[kind]]))
    out = points.copy()
    on = ramp(6.0, 6.7, neutral[:, 1])
    cheek = np.exp(-((np.abs(neutral[:, 0]) - 0.68) / 0.30) ** 2 - ((neutral[:, 1] - 7.08) / 0.34) ** 2 - ((neutral[:, 2] - 0.75) / 0.42) ** 2)
    for _ in range(6):
        k = want / skull_size(out, neutral)
        middle = limbs.joint(out, "head")[2] - 0.05
        out[:, 2] += (out[:, 2] - middle) * (k[1] - 1) * on
        out[:, 0] *= 1 + (k[0] - 1) * on
        out[:, 0] *= 1 + (k[2] / k[0] - 1) * cheek * on
    return out - points


def people(points, neutral, sex, kind):
    """Скелет народа против среднего из трёх. Третий народ, европейский, получается вычитанием первых двух."""
    side = 0 if sex == "male" else 1
    out = np.zeros_like(points)
    for name, change in CHANGES.items():
        own = {k: v.get(name, (0, 0))[side] for k, v in PEOPLES.items()}
        share = own[kind] - sum(own.values()) / 3
        if share:
            out += change(points, neutral, share)
    return out

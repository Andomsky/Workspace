"""Основа лица каждого народа по обмерам живых людей.

Головы MakeHuman красивы поодиночке, но не похожи на людей в сумме: у мужчин челюсть на 15 мм шире нормы, а подбородок на
9 мм короче, у женщин лицо в скулах шире на 13 мм и подбородок отступает назад, рты у всех узкие. Отсюда страшные случайные
лица и «зловещая долина». Поэтому у шести основ (мужчина и женщина трёх народов) сдвигаем точки лица на средние размеры.
Усреднённые лица люди и находят красивыми, а пропорции среднего лица совпадают с «золотыми» (Pallett, Link, Lee, 2010).

Откуда числа: ширины и высоты лица Фаркаш и соавторы, 2005, среднее по 14 европейским, 4 восточноазиатским и 4 африканским
народам; профиль и глубина середины лица от вертикали через основание носа Арнетт и соавторы, 1999; контур лица со средних
снимков. Подробно и со ссылками в KNOWLEDGE.md, «Лицо по обмерам».
Голова в игре на 4,5% крупнее настоящей, чтобы лицо лучше читалось.
"""
import numpy as np
from scipy import sparse
from scipy.interpolate import PchipInterpolator, RBFInterpolator
from scipy.spatial import cKDTree

import living_head
import makehuman as mh
from trunk import BODY, ramp, skin_normals

BIG = 1.045
# Миллиметров в единице сетки у готовой головы: рост 177 и 164.
MM = {"male": 107.6, "female": 108.5}
# Высоты вниз от переносицы: переносица–основание носа, верхняя губа, от линии рта до низа подбородка. Полуширины не
# нужны: здесь полные ширины скул, челюсти, рта, крыльев носа, между глазами и от угла до угла глаз.
FACES = {
    ("male", "european"): dict(nose=54.6, lip=21.0, chin=46.8, cheeks=137.6, mouth=52.3, wings=35.4, inner=31.5, outer=94.0),
    ("female", "european"): dict(nose=51.8, lip=19.2, chin=42.9, cheeks=130.1, mouth=48.6, wings=32.3, inner=30.0, outer=90.4),
    ("male", "asian"): dict(nose=53.6, lip=22.1, chin=49.3, cheeks=145.7, mouth=48.9, wings=39.6, inner=37.2, outer=94.7),
    ("female", "asian"): dict(nose=51.2, lip=19.8, chin=44.2, cheeks=137.5, mouth=46.9, wings=38.0, inner=35.9, outer=92.4),
    ("male", "african"): dict(nose=50.3, lip=23.5, chin=47.6, cheeks=136.0, mouth=54.6, wings=44.1, inner=35.8, outer=94.9),
    ("female", "african"): dict(nose=48.3, lip=22.0, chin=44.7, cheeks=130.6, mouth=52.9, wings=39.6, inner=35.2, outer=92.3),
}
# Контур лица спереди: какую долю ширины скул он занимает на этой высоте. Выше рта высота в миллиметрах, ниже рта в долях
# расстояния от рта до низа подбородка. Снят со средних лиц живых людей: лицо сужается книзу плавно, без коробки.
ABOVE = [0, 15, 28, 45]
BELOW = [0, 0.16, 0.40, 0.62, 0.82, 0.91]
OUTLINE = {"male": ([0.868, 0.925, 0.955, 1.0], [0.868, 0.820, 0.745, 0.610, 0.445, 0.345]),
           "female": ([0.855, 0.918, 0.952, 1.0], [0.855, 0.800, 0.712, 0.572, 0.394, 0.283])}
# К девяноста годам нос и верхняя губа чуть длиннее, рот и крылья носа шире, а низ лица у челюсти полнее: там собираются брыли
# (Виндхагер и др., 2019). Кость при этом не растёт, поэтому подбородок той же высоты.
OLDER = dict(nose=1.8, lip=1.4, chin=-1.0, mouth=1.5, wings=1.4)
JOWLS = [0, 0.01, 0.025, 0.035, 0.03, 0.02]
RISE = {"male": 7.0, "female": 5.0}                      # на сколько миллиметров угол челюсти выше, чем у голов MakeHuman
# Профиль в миллиметрах вперёд от вертикали через основание носа: надпереносье, кончик носа, верхняя и нижняя губа, складка
# под губой, подбородок. Последнее: насколько кончик носа выше его основания. У африканцев челюсть выступает на 7 мм сильнее,
# поэтому лоб у них дальше от этой вертикали (Ханихара, 2000).
PROFILE = {
    ("male", "european"): (-8.0, 17.4, 3.3, 1.0, -7.1, -3.5, 12.0), ("female", "european"): (-8.5, 16.0, 3.7, 1.9, -5.3, -2.6, 12.5),
    ("male", "asian"): (-7.0, 15.2, 5.0, 3.6, -4.6, -4.4, 9.5), ("female", "asian"): (-7.5, 14.2, 5.0, 3.8, -4.4, -4.0, 9.5),
    ("male", "african"): (-10.0, 14.6, 7.0, 6.4, -2.6, -4.6, 9.5), ("female", "african"): (-10.5, 14.0, 7.0, 6.2, -2.4, -4.2, 10.0),
}
# Голова в миллиметрах: длина от надпереносья до затылка, ширина, выемка над козелком уха до темени, длина уха (ANSUR II, 4–6 тысяч
# человек), и насколько основание носа впереди козелка. Основание черепа у всех народов одной длины, 100–101 мм, поэтому и переносица у всех
# одинаково далеко от уха. У голов MakeHuman свод был уже на 8–11 мм, у женщин выше на 15, а у монголоидов вдавлена середина лица.
HEADS = {
    ("male", "european"): (199.9, 154.0, 131.3, 63.0, 107.0), ("female", "european"): (188.8, 147.1, 126.1, 58.5, 96.5),
    ("male", "asian"): (192.3, 158.2, 132.0, 62.5, 105.5), ("female", "asian"): (183.7, 151.9, 129.0, 58.8, 95.0),
    ("male", "african"): (201.1, 154.6, 129.9, 59.5, 110.0), ("female", "african"): (193.2, 148.0, 126.5, 56.8, 99.5),
}
# Место уха. Расстояния от него до переносицы, носа, угла глаза, угла рта и подбородка вместе дают одну точку: она на сантиметр ниже,
# чем у голов MakeHuman, и чуть дальше назад и наружу (приложение к Marcolin, Gugliotta и др., 2026: до 1090 человек на меру). Высокие уши
# вместе с высоким сводом и делали голову «инопланетной» (владелец, 02.01.2027).
TRAGUS = {"male": 31.5, "female": 29.0}                  # середина козелка ниже переносицы
TRAGION = 5.5                                            # выемка над козелком выше его середины: от неё считают все обмеры головы
BEHIND = {"male": 4.0, "female": 0.5}                    # ухо дальше назад, чем у голов MakeHuman
# Между козелками: доля от среднего между шириной скул и шириной свода.
EARS = {"male": 1.007, "female": 0.986}
# Красивое лицо это среднее, чуть сдвинутое к своему полу и к молодости: так лепят и лица CK3. У женщин меньше подбородок и нос,
# уже контур книзу, выше скулы, у мужчин крепче челюсть. Сдвиги в миллиметрах, каждый не больше 0,7 стандартного отклонения
# по Фаркашу: лицо остаётся живым. Рот не сужаем: «почти всегда слишком маленький рот» (владелец, 02.01.2027).
FAIR = {"male": dict(chin=0.8, lip=-0.5), "female": dict(chin=-2.3, nose=-1.0, wings=-0.6, lip=-0.8, outer=0.8)}
FAIR_LINE = {"male": [0, 0.006, 0.012, 0.014, 0.012, 0.010], "female": [-0.010, -0.026, -0.038, -0.040, -0.034, -0.026]}
FAIR_PROFILE = {"male": (0.6, 0, 0, 0, 0, 0.6, 0.3), "female": (0.3, -0.7, 0.2, 0.2, 0, 0.3, 0.8)}
FAIR_CHEEKS = {"male": (0.3, 0.6, 0.2, 0), "female": (0.6, 1.4, 0.8, 0.2)}
GLABELLA = 14.0                                          # на этой высоте над переносицей лежит метка надпереносья
EYES = -6.5                                              # уголки глаз ниже переносицы
# Середина лица в миллиметрах назад от той же вертикали: край глазницы под зрачком, скула под наружным углом глаза, под зрачком
# на полпути к крылу, ямка у крыла носа. У европеоидов обмеры Арнетта. Лицо монголоидов площе на 14% у скул и на 19% у глаз,
# африканцев на 4% (Ханихара, 2000, 112 народов).
MIDFACE = {("male", "european"): (-22.4, -25.2, -18.4, -15.0), ("female", "european"): (-18.7, -20.6, -14.8, -12.9),
           ("male", "asian"): (-19.7, -21.6, -15.8, -12.8), ("female", "asian"): (-16.5, -17.6, -12.7, -11.0),
           ("male", "african"): (-25.5, -25.3, -17.7, -14.5), ("female", "african"): (-22.2, -21.0, -14.3, -12.4)}
GLOBE = {"male": 3.4, "female": 2.3}                     # яблоко глаза впереди края глазницы
HOLLOWS = [(0.289, 7.227), (0.445, 7.115), (0.289, 7.08), (0.195, 6.935)]
# Метка это не точка, а место на лице: на сколько в стороны и вверх-вниз она тянет кожу за собой ровно. Одна сдвинутая точка
# вытягивала бы кожу конусом: нос выходил острым, губы клювом.
SPREAD = {"brow": (0.26, 0.08), "tip": (0.075, 0.055), "upper": (0.17, 0.035), "lower": (0.17, 0.035), "line": (0.15, 0.02), "fold": (0.20, 0.03), "chin": (0.22, 0.09), "low": (0.20, 0.04)}

HEAD = BODY[BODY < 13380]
HEAD = HEAD[mh.BASE[HEAD, 1] > 5.5]


class Marks:
    """Где на нейтральной голове лежат метки лица. corners: уголки левого глаза, lips: кольца сетки вокруг линии рта."""

    def __init__(self, neutral, corners, lips):
        self.neutral, self.mouth = neutral, max((v for v in lips if lips[v] == 1), key=lambda v: neutral[v, 0])
        x, y, z = neutral[HEAD].T
        self.middle = HEAD[(np.abs(x) < 0.004) & (z > 0.7) & (y > 5.9) & (y < 8.3)]
        at = lambda up, ahead: self.middle[np.argmin(np.hypot(neutral[self.middle, 1] - up, neutral[self.middle, 2] - ahead))]
        self.top, self.brow, self.root, self.tip, self.base = at(7.962, 1.33), at(7.60, 1.447), at(7.398, 1.413), at(7.017, 1.596), at(6.913, 1.493)
        self.upper, self.line, self.lower, self.fold = at(6.833, 1.523), at(6.721, 1.466), at(6.667, 1.496), at(6.545, 1.417)
        # Край красной каймы сверху и снизу: губы лицо не растягивает.
        self.rims = sorted((v for v in self.middle if lips.get(v) == 7), key=lambda v: -neutral[v, 1])
        self.chin, self.low, self.throat = at(6.452, 1.429), at(6.312, 1.286), at(6.251, 0.867)
        self.inner, self.outer = corners
        self.corner = HEAD[np.linalg.norm((neutral[HEAD] - neutral[self.mouth]) * [1, 1, 0.7], axis=1) < 0.055]
        ears = mh.uv_mask("ears")
        self.region = lambda a, b, c: HEAD[(x > a[0]) & (x < a[1]) & (y > b[0]) & (y < b[1]) & (z > c[0]) & (z < c[1]) & (ears[HEAD] < 0.3)]
        self.wings = self.region((0.15, 0.205), (6.93, 7.05), (1.34, 1.42))
        # Бок лица сверху вниз: висок, скула, щека, угол челюсти, бок подбородка.
        self.side = self.region((0.35, 0.95), (6.30, 7.80), (-0.10, 0.98))
        self.ear = HEAD[(ears[HEAD] > 0.5) & (x > 0)]
        self.lobe = ears
        near = self.ear[np.abs(neutral[self.ear, 1] - 7.15) < 0.06]
        self.tragus = near[np.argsort(-neutral[near, 2])[:4]]
        self.eyes = np.unique(mh.quads("helper-l-eye"))
        # Само лицо без шеи и ушей: от ушей вперёд и выше края нижней челюсти. По нему меряем контур.
        q = mh.quads("body")
        tris = np.vstack([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
        middle = neutral[tris].mean(1)
        edge = np.interp(middle[:, 2], [0.55, 0.65, 0.80, 0.95, 1.10, 1.25, 1.42], [6.55, 6.48, 6.55, 6.48, 6.40, 6.34, 6.30])
        # Соседи каждой точки кожи: ими разглаживаем складку, в которую сетка сложена у угла челюсти.
        a, b = np.vstack([q, q]).ravel(), np.vstack([np.roll(q, -1, 1), np.roll(q, 1, 1)]).ravel()
        near = sparse.csr_matrix((np.ones(len(a)), (a, b)), (len(neutral), len(neutral)))
        near.data[:] = 1
        self.around = sparse.diags(1 / np.maximum(np.asarray(near.sum(1)).ravel(), 1)) @ near
        self.corners = np.exp(-(np.linalg.norm(np.abs(neutral) * [1, 1, 0] + neutral * [0, 0, 1] - [0.55, 6.46, 0.64], axis=1) / 0.15) ** 2) * np.isin(np.arange(len(neutral)), BODY)
        # Щека ниже угла рта: у голов MakeHuman там ступенька от губ к челюсти, у полных она становилась острой складкой.
        side, up, ahead = np.abs(neutral[:, 0]), neutral[:, 1], neutral[:, 2]
        off_lips = ramp(0.03, 0.11, np.hypot(np.maximum(side - 0.225, 0), (up - 6.72) * np.where(side < 0.235, 1, 0.8)))
        self.cheeks = np.exp(-((side - 0.45) / 0.22) ** 2 - ((up - 6.70) / 0.20) ** 2) * off_lips * ramp(0.45, 0.65, ahead) * np.isin(np.arange(len(neutral)), BODY)
        self.face = tris[(middle[:, 2] > 0.55) & (middle[:, 1] > edge) & (middle[:, 1] < 7.9) & (middle[:, 0] > -0.05) & (ears[tris].max(1) < 0.3)]
        # Соседи меток середины лица: точка и доля сдвига метки, которая ей достаётся.
        front = lambda v: (z > neutral[v, 2] - 0.09 - 0.9 * x ** 2) & (x >= 0)
        self.spread = {}
        for name, (wide, tall) in SPREAD.items():
            v = getattr(self, name)
            away = np.hypot(x / wide, (y - neutral[v, 1]) / tall)
            self.spread[v] = [(i, 1 - 0.45 * (neutral[i, 0] / wide) ** 2) for i in HEAD[(away < 1) & front(v)] if i != v]
        # Под кожей на том же месте лежат стенки рта и глазницы: берём только самые передние точки.
        outer = lambda far: HEAD[(far < 0.075) & (z > z[far < 0.075].max() - 0.07)]
        self.hollows = [outer(np.hypot(x - a, y - b)) for a, b in HOLLOWS]
        around = np.hypot(x - neutral[list(corners), 0].mean(), 1.3 * (y - neutral[list(corners), 1].mean()))
        self.lids = HEAD[(around < 0.175) & (z > 0.9) & (x > 0)]
        near_eye = set(HEAD[(around < 0.215) & (x > 0)])          # между веком и краем глазницы кожа тянется сама, иначе там складка
        self.hollows = [np.array([v for v in ids if v not in near_eye]) for ids in self.hollows]


def contour(points, marks, sex, want, k, old=False):
    """Сдвиги, которые ведут бока лица по контуру живых людей и поднимают угол челюсти на его место."""
    x, y, z = marks.neutral.T
    out = np.zeros_like(points)
    corner = np.exp(-((z - 0.70) / 0.30) ** 2 - ((y - 6.50) / 0.17) ** 2) * ramp(0.25, 0.45, np.abs(x))
    out[:, 1] = RISE[sex] * k * corner
    above, below = OUTLINE[sex]
    below = np.array(below) + np.array(JOWLS if old else FAIR_LINE[sex])
    depth = points[marks.line, 1] - points[marks.low, 1]
    heights = points[marks.line, 1] + np.r_[-np.array(BELOW[::-1]) * depth, np.array(ABOVE[1:]) * k]
    goal = np.r_[below[::-1], above[1:]] * want["cheeks"] * k / 2
    if old:                                              # старые головы MakeHuman книзу совсем другие: ведём их к цели дольше
        corner = 0.6 * corner
    ids = np.unique(marks.face)
    # Шея под челюстью и ухо тянутся за краем лица, но через полтора сантиметра уже стоят на месте.
    near, who = cKDTree(np.abs(marks.neutral[ids]) * [1, 1, 0] + marks.neutral[ids] * [0, 0, 1]).query(np.abs(marks.neutral) * [1, 1, 0] + marks.neutral * [0, 0, 1], k=6)
    share = 1 / (near + 0.01) ** 2
    share = share / share.sum(1, keepdims=True) * (np.exp(-(near[:, 0] / 0.20) ** 2) * ramp(6.05, 6.25, y))[:, None]
    for _ in range(6 if old else 3):
        now = points + out
        have = outline(now, marks.face, heights)
        level = np.clip(now[ids, 1], heights[0] - 0.05, heights[-1] + 0.25)
        grow = PchipInterpolator(np.r_[heights[0] - 0.12, heights, heights[-1] + 0.25], np.r_[1, np.where(have > 0.05, goal / np.maximum(have, 0.05), 1), 1])(level)
        far = np.abs(now[ids, 0]) / np.maximum(np.interp(level, heights, have), 0.05)
        wider = np.abs(now[ids, 0]) * (grow - 1) * ramp(0.45, 0.95, far)
        out[:, 0] += np.sign(x) * (wider[who] * share).sum(1)
    return out


def half(points, ids):
    return np.abs(points[ids, 0]).max()


def outline(points, tris, heights):
    """Полуширина лица спереди на этих высотах."""
    t, out = points[tris], []
    for y in heights:
        d = t[:, :, 1] - y
        x = [0.0]
        for a, b in ((0, 1), (1, 2), (2, 0)):
            m = (d[:, a] > 0) != (d[:, b] > 0)
            x.append((t[m, a, 0] + (t[m, b, 0] - t[m, a, 0]) * d[m, a] / (d[m, a] - d[m, b])).max(initial=0))
        out.append(max(x))
    return np.array(out)


# На какую долю сомкнуты веки в покое. Щель открытого глаза у живых 9–11 мм, веко прикрывает верх радужки на полтора миллиметра.
# У мужских голов MakeHuman веки опущены, и взгляд выходил сонным, поэтому у них доля меньше нуля.
# Плюс прикрывает глаз. У спокойного человека верхнее веко лежит на радужке, белка над ней не видно; широко открытый глаз пугает.
LIDS = {("male", "european"): 0.02, ("male", "asian"): 0.05, ("male", "african"): 0.02, ("female", "european"): 0.09, ("female", "asian"): 0.06, ("female", "african"): 0.10}


def fit(points, marks, sex, people, blink, old=False):
    """Сдвиги всех точек головы, которые ставят это лицо на средние размеры его народа и пола."""
    want = {name: size + (OLDER.get(name, 0) if old else FAIR[sex].get(name, 0)) for name, size in FACES[sex, people].items()}
    (glabella, tip, upper, lower, fold, chin, rise) = np.array(PROFILE[sex, people]) + (0 if old else np.array(FAIR_PROFILE[sex]))
    long, broad, tall, ear, reach = HEADS[sex, people]
    k, origin, tragus = BIG / MM[sex], points[marks.root], points[marks.tragus].mean(0)
    own = lambda v: points[v] - origin
    move = {}                                            # точка сетки -> куда её сдвинуть
    # Середина лица: высоты по обмерам, глубина от основания носа.
    ear_at = tragus[2] - BEHIND[sex] * k                  # куда отойдёт ухо
    base = np.array([0, -want["nose"] * k, ear_at - origin[2] + reach * k])
    line, low = base[1] - want["lip"] * k, base[1] - (want["lip"] + want["chin"]) * k
    rim = [(own(v)[1], own(v)[1] - own(marks.line)[1] + line) for v in marks.rims]
    heights = PchipInterpolator(*np.array(sorted([*rim, (own(marks.top)[1], own(marks.top)[1]), (own(marks.brow)[1], own(marks.brow)[1]), (0, 0), (own(marks.tip)[1], base[1] + rise * k), (own(marks.base)[1], base[1]),
                                                  (own(marks.line)[1], line), (own(marks.low)[1], low), (own(marks.low)[1] - 0.9, own(marks.low)[1] - 0.9 + 0.25 * (low - own(marks.low)[1]))])).T, extrapolate=True)
    ahead = {marks.brow: glabella, marks.tip: tip, marks.upper: upper, marks.lower: lower, marks.fold: fold, marks.chin: chin, marks.base: 0.0}
    depth = {v: base[2] + d * k - own(v)[2] for v, d in ahead.items()}
    depth[marks.root] = base[2] + (glabella - living_head.brow(sex, people, GLABELLA)) * k
    depth[marks.line] = (depth[marks.upper] + depth[marks.lower]) / 2
    depth[marks.low] = depth[marks.chin]
    depth[marks.throat] = 0.35 * depth[marks.chin]
    depth[marks.top] = depth[marks.brow]
    for v, d in depth.items():
        move[v] = np.array([0, heights(own(v)[1]) - own(v)[1], d])
        for i, part in marks.spread.get(v, ()):
            move.setdefault(i, np.array([0, heights(own(i)[1]) - own(i)[1], d * part]))
    # Череп: свод выше, шире и длиннее до обмеров. Впереди уха он тянется за надпереносьем, сзади до затылка своей длины.
    crown = HEAD[marks.neutral[HEAD, 1] > 7.45]
    vault = crown[marks.lobe[crown] < 0.3]
    wider, back, top = broad * k / 2 / np.abs(points[vault, 0]).max(), points[vault, 2].min(), points[vault, 1].max()
    face, face_now = base[2] + glabella * k + origin[2] - ear_at, points[marks.brow, 2] - ear_at
    behind = (long * k - face) / (ear_at - back)
    level = origin[1] - TRAGUS[sex] * k                      # куда встанет козелок
    def skull(v):
        x, y, z = points[v]
        ahead = ramp(0.0, face_now, z - ear_at)
        rise = lambda ground, goal: goal + (y - ground) * ((level + (TRAGION + tall) * k - goal) / (top - ground)) - y
        return np.array([x * (wider - 1), (1 - ahead) * rise(tragus[1], level) + ahead * rise(origin[1], origin[1]),
                         (z - ear_at) * ((face / face_now if z > ear_at else behind) - 1)])
    # Бок лица: ширина от виска до челюсти меняется плавно, у подбородка она идёт за челюстью.
    y = marks.neutral[:, 1]
    cheek, jaw = marks.side[(y[marks.side] > 6.95) & (y[marks.side] < 7.35)], marks.side[(y[marks.side] > 6.42) & (y[marks.side] < 6.66)]
    wide, narrow = want["cheeks"] * k / 2 / half(points, cheek), want["cheeks"] * (OUTLINE[sex][1][2] + (0 if old else FAIR_LINE[sex][2])) * k / 2 / half(points, jaw)
    share = lambda up: np.interp(up, [6.30, 6.53, 6.85, 7.12, 7.40], [1 + 0.7 * (narrow - 1), narrow, (narrow + wide) / 2, wide, (wide + wider) / 2])
    down = lambda v: heights(own(v)[1]) - own(v)[1]
    by_ear = cKDTree(marks.neutral[marks.ear]).query(marks.neutral[marks.side])[0]
    ear_far = dict(zip(marks.side, by_ear))
    for v in marks.side[by_ear > 0.10]:
        if y[v] > 7.45:
            move[v] = skull(v)
            continue
        # Угол челюсти опускается вместе с подбородком, но слабее.
        front = ramp(-0.10, 0.42, marks.neutral[v, 2])        # к шее и затылку сдвиг сходит на нет
        move[v] = np.array([points[v, 0] * (share(y[v]) - 1) * front, 0.55 * down(v) * (1 - ramp(6.6, 7.1, y[v])) * front, 0])
        # Кожа у самого уха едет вместе с ним, дальше трёх сантиметров стоит на месте. Иначе волосы у уха растягивало в шипы.
        slide = np.exp(-(ear_far[v] / 0.24) ** 2)
        move[v][1:] = (1 - slide) * move[v][1:] + slide * np.array([level - tragus[1], -BEHIND[sex] * k])
    # Глаз сдвигается целиком, вместе с яблоком: у него меняется только место и чуть длина щели.
    inner, outer = want["inner"] * k / 2, want["outer"] * k / 2
    # Середина лица: глубина от основания носа. Глаз сидит в глазнице и двигается вместе с её краем.
    middle = np.array(MIDFACE[sex, people]) + (0 if old else np.array(FAIR_CHEEKS[sex]))
    deeper = [base[2] + d * k - np.mean([own(v)[2] for v in ids]) for d, ids in zip(middle, marks.hollows)]
    globe = base[2] + (middle[0] - (0 if old else FAIR_CHEEKS[sex][0]) + GLOBE[sex]) * k - (points[marks.eyes, 2].max() - origin[2])
    eye = np.array([(inner + outer) / 2 - (points[marks.inner, 0] + points[marks.outer, 0]) / 2, EYES * k - (own(marks.inner)[1] + own(marks.outer)[1]) / 2, globe])
    # Кожа под глазом опускается вместе с ним, чем ниже, тем меньше: иначе она мнётся у нижнего века.
    for d, ids, part in zip(deeper, marks.hollows, (0.85, 0.5, 0.35, 0)):
        for v in ids:
            move[v] = np.array([0, down(v) + part * min(eye[1], 0), d])
    longer = (outer - inner) / (points[marks.outer, 0] - points[marks.inner, 0])
    centre = (points[marks.inner, 0] + points[marks.outer, 0]) / 2
    for v in marks.lids:
        move[v] = eye + [(points[v, 0] - centre) * (longer - 1), 0, 0]
    # Крылья носа и углы рта.
    nose = want["wings"] * k / 2 / half(points, marks.wings)
    for v in marks.wings:
        move[v] = np.array([points[v, 0] * (nose - 1), down(v), 0.4 * depth[marks.tip]])
    aside = np.array([want["mouth"] * k / 2 - points[marks.mouth, 0], line - own(marks.line)[1], 0.7 * depth[marks.line]])
    for v in marks.corner:                                # уголок рта едет вместе с кожей вокруг, иначе остаётся щербинка
        move[v] = aside
    # Ухо растёт до своей длины вокруг козелка и встаёт на своё место. Шея не двигается.
    size = ear * k / np.ptp(points[marks.ear, 1])
    apart = EARS[sex] * (want["cheeks"] + broad) / 4 * k      # полрасстояния между козелками
    placed = np.array([apart - tragus[0], level - tragus[1], -BEHIND[sex] * k])
    for v in marks.ear[::3]:
        move[v] = placed + (points[v] - tragus) * (size - 1)
    x, up, z = marks.neutral[HEAD].T
    for v in HEAD[(x >= 0) & (marks.lobe[HEAD] < 0.05) & ((z < -0.12) | (up > 8.0) | (up < 5.85))][::7]:
        move.setdefault(v, skull(v) * ramp(6.75, 7.35, marks.neutral[v, 1]))
    ids = np.array(list(move))
    shift = np.array([move[v] for v in ids])
    side = np.abs(points[ids, 0]) > 1e-3
    both = np.vstack([points[ids], points[ids[side]] * [-1, 1, 1]]), np.vstack([shift, shift[side] * [-1, 1, 1]])
    _, first = np.unique(both[0].round(5), axis=0, return_index=True)
    field = RBFInterpolator(both[0][first], both[1][first], kernel="linear", degree=1, smoothing=6e-3)
    out = np.zeros_like(points)
    near = np.flatnonzero((marks.neutral[:, 1] > 5.35) & (np.abs(marks.neutral[:, 0]) < 1.5))
    out[near] = field(points[near]) * ramp(5.40, 5.95, marks.neutral[near, 1])[:, None]
    out[near] += contour(points + out, marks, sex, want, k, old)[near]
    smooth = points + out
    for _ in range(14 if sex == "female" else 7):
        smooth = smooth + 0.6 * marks.corners[:, None] * (marks.around @ smooth - smooth)
    for _ in range(26):
        smooth = smooth + 0.6 * marks.cheeks[:, None] * (marks.around @ smooth - smooth)
    # Низ носа и края ноздрей: метки сдвинули их поодиночке, и край выходил рваным.
    x, y, z = marks.neutral.T
    rim = np.exp(-(np.abs(x) / 0.17) ** 4 - ((y - 6.945) / 0.055) ** 2) * ramp(1.22, 1.32, z) * np.isin(np.arange(len(y)), BODY)
    for _ in range(5):
        smooth = smooth + 0.5 * rim[:, None] * (marks.around @ smooth - smooth)
    out = smooth - points + LIDS[sex, people] * blink
    if not old:                                          # под подбородком подтянуто: шея отделена от челюсти, а не идёт от неё прямым скатом
        x, y, z = marks.neutral.T
        under = np.exp(-(x / 0.40) ** 2) * ramp(5.70, 6.02, y) * (1 - ramp(6.16, 6.32, y)) * ramp(0.35, 0.60, z) * (1 - ramp(0.92, 1.14, z)) * np.isin(np.arange(len(y)), BODY)
        out += under[:, None] * [0, 0.018, -0.020]
    # Яблоко круглое: оно только переезжает вместе с глазом.
    for name, sign in (("helper-l-eye", 1), ("helper-r-eye", -1)):
        out[np.unique(mh.quads(name))] = eye * [sign, 1, 1]
    return out


def whole(points, marks, sex, people, blink, old=False, pattern=None):
    """Лицо по обмерам, а кожа между метками лежит на форме живой головы (living_head.py). pattern: готовая европейская основа того
    же пола, с неё остальные берут устройство щёк и челюсти."""
    out, k = fit(points, marks, sex, people, blink, old), BIG / MM[sex]
    glabella = PROFILE[sex, people][0] + (0 if old else FAIR_PROFILE[sex][0])
    out += living_head.ridge(points + out, marks, sex, people, k)
    out += living_head.skull(points + out, marks, sex, HEADS[sex, people], glabella, k, TRAGION)
    out += living_head.brows(points + out, marks, sex, people, k)
    if pattern is None:
        out += living_head.sides(points + out, marks, sex, k)
    else:
        own, like = MIDFACE[sex, people], MIDFACE[sex, "european"]
        malar = [(marks.hollows[i], (own[i] - like[i]) * k) for i in (1, 2)]
        out += living_head.alike(points + out, marks, sex, pattern, FACES[sex, people]["cheeks"] / FACES[sex, "european"]["cheeks"], malar, 0.6 if old else 1.0)
    return out + living_head.soften(points + out, marks, k)


# --- Мягкие ткани лица и шеи --------------------------------------------------------------

# Сколько миллиметров прибавляет кожа над костью на единицу индекса массы тела. Места на нейтральной голове слева. Доли по
# томографии (Усуи и др., 2025), а сами величины сведены к тому, как меняются живые стоящие люди: обхваты ANSUR II и контур лица
# на снимках (Майер и др., 2017). Лицо полнеет у ушей, вдоль челюсти и под ней, а у рта и на лбу почти нет.
PLACES = {
    "crown": (0, 8.45, 0.50), "forehead": (0, 7.95, 1.30), "side forehead": (0.38, 7.95, 1.12), "parietal": (0.74, 8.05, 0.40), "occiput": (0, 7.60, -0.80),
    "glabella": (0, 7.60, 1.447), "nasion": (0, 7.398, 1.413), "rhinion": (0, 7.22, 1.488), "tip": (0, 7.017, 1.596), "subnasal": (0, 6.913, 1.493),
    "upper lip": (0, 6.833, 1.523), "lower lip": (0, 6.667, 1.496), "fold": (0, 6.545, 1.417), "chin": (0, 6.452, 1.429), "low chin": (0, 6.312, 1.286),
    "under chin": (0, 6.29, 1.05), "throat": (0, 6.251, 0.867), "neck front": (0, 5.90, 0.80), "neck base": (0, 5.55, 0.82),
    "brow": (0.27, 7.60, 1.33), "temple": (0.62, 7.62, 0.92), "upper lid": (0.29, 7.45, 1.30), "lower lid": (0.29, 7.30, 1.25), "inner corner": (0.13, 7.37, 1.29),
    "infraorbital": (0.29, 7.16, 1.22), "wing": (0.17, 7.00, 1.38), "malar": (0.45, 7.10, 1.10), "zygion": (0.68, 7.13, 0.78), "before ear": (0.70, 6.98, 0.62),
    "nasolabial": (0.25, 6.90, 1.30), "mouth corner": (0.245, 6.72, 1.39), "side chin": (0.24, 6.50, 1.32), "buccal": (0.45, 6.86, 1.05), "masseter": (0.60, 6.78, 0.76),
    "jowl": (0.42, 6.55, 1.00), "gonion": (0.55, 6.55, 0.72), "behind jaw": (0.58, 6.72, 0.45), "under jaw": (0.35, 6.32, 0.85), "jaw and neck": (0.48, 6.36, 0.55),
    "neck side": (0.52, 6.05, 0.30), "neck low": (0.58, 5.75, 0.20), "neck and shoulder": (0.75, 5.50, 0.10), "nape": (0, 6.40, -0.25), "low nape": (0, 5.90, -0.40), "side nape": (0.38, 6.10, -0.15),
}
LAYERS = {
    "fat": dict([("crown", .08), ("forehead", .13), ("side forehead", .13), ("parietal", .10), ("occiput", .15), ("glabella", .15), ("nasion", .10), ("rhinion", .04), ("tip", .05), ("subnasal", .06),
        ("upper lip", .07), ("lower lip", .07), ("fold", .13), ("chin", .24), ("low chin", .30), ("under chin", 1.15), ("throat", 1.20), ("neck front", .78), ("neck base", .45),
        ("brow", .13), ("temple", .22), ("upper lid", .07), ("lower lid", .10), ("inner corner", .03), ("infraorbital", .24), ("wing", .10), ("malar", .36), ("zygion", .38), ("before ear", .48),
        ("nasolabial", .32), ("mouth corner", .34), ("side chin", .40), ("buccal", .54), ("masseter", .55), ("jowl", .62), ("gonion", .74), ("behind jaw", .74), ("under jaw", 1.10), ("jaw and neck", 1.0),
        ("neck side", .80), ("neck low", .74), ("neck and shoulder", .50), ("nape", .50), ("low nape", .62), ("side nape", .66)]),
    "thin": dict([("crown", -.05), ("forehead", -.12), ("side forehead", -.14), ("parietal", -.08), ("occiput", -.10), ("glabella", -.10), ("nasion", -.08), ("rhinion", -.05), ("tip", -.08), ("subnasal", -.05),
        ("upper lip", -.08), ("lower lip", -.08), ("fold", -.10), ("chin", -.18), ("low chin", -.25), ("under chin", -.55), ("throat", -.70), ("neck front", -.60), ("neck base", -.45),
        ("brow", -.12), ("temple", -.42), ("upper lid", -.16), ("lower lid", -.22), ("inner corner", -.05), ("infraorbital", -.34), ("wing", -.10), ("malar", -.24), ("zygion", -.18), ("before ear", -.45),
        ("nasolabial", -.32), ("mouth corner", -.22), ("side chin", -.25), ("buccal", -.88), ("masseter", -.58), ("jowl", -.55), ("gonion", -.48), ("behind jaw", -.70), ("under jaw", -.70), ("jaw and neck", -.80),
        ("neck side", -.85), ("neck low", -.80), ("neck and shoulder", -.50), ("nape", -.45), ("low nape", -.55), ("side nape", -.70)]),
    # Сила лица почти не меняет: толще жевательная и височная мышцы, а шея крепче.
    "muscle": dict([("masseter", 1.6), ("buccal", 0.3), ("gonion", 0.9), ("before ear", 0.6), ("temple", 0.9), ("behind jaw", 1.6), ("jaw and neck", 2.6), ("neck side", 4.2), ("neck low", 4.8),
        ("neck and shoulder", 5.0), ("nape", 3.4), ("low nape", 4.6), ("side nape", 5.0), ("throat", 0.4), ("neck front", 1.0), ("neck base", 1.6), ("under jaw", 0.8)]),
}
# Женская шея у MakeHuman на 26 мм толще живой (314 мм в обхвате при обычном весе, ANSUR II), и под подбородком лежала складка.
SLENDER = {"neck side": -4.8, "neck low": -4.4, "neck front": -2.6, "neck base": -1.0, "throat": -3.4, "under chin": -2.6, "under jaw": -2.6, "jaw and neck": -3.8, "behind jaw": -1.0,
           "side nape": -4.4, "low nape": -3.4, "nape": -2.2, "neck and shoulder": -1.5}
# На сколько единиц индекса массы тела тяжелее или легче обычного формы «полный» и «худой». Женщины полнеют лицом слабее.
AMOUNT = {("fat", "male"): 23.0, ("fat", "female"): 18.5, ("thin", "male"): 6.0, ("thin", "female"): 5.2, ("muscle", "male"): 1.0, ("muscle", "female"): 0.65}
CHILD = {"baby": 0.35, "child": 0.60}


class Flesh:
    """Слой мягких тканей на голове и шее: где он толще, кожа отходит от кости дальше."""

    def __init__(self, neutral):
        x, y = np.abs(neutral[:, 0]), neutral[:, 1]
        # Где слой свой: голова и шея. Ниже его место занимают слои туловища.
        self.head = ramp(5.00, 5.70, y) * (1 - ramp(1.00, 1.45, x) * (1 - ramp(5.9, 6.2, y)))
        self.neutral, self.ids = neutral, np.flatnonzero(self.head > 0)
        skin = BODY[BODY < 13380]
        self.skin = skin[(neutral[skin, 1] > 4.6) & (x[skin] < 1.8)]
        # Кожа растёт наружу от кости, а не поперёк каждой складки: направление сглажено на два с половиной сантиметра.
        out, tree = skin_normals(neutral), cKDTree(neutral[self.skin])
        near, who = tree.query(neutral[self.ids], k=60)
        w = np.exp(-(near / 0.22) ** 2) + 1e-6
        out = (out[self.skin][who] * w[..., None]).sum(1)
        self.out = out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
        self.eyes = np.isin(self.ids, np.unique(np.concatenate([mh.quads("helper-l-eye").ravel(), mh.quads("helper-r-eye").ravel()])))

    def grow(self, layer, amount):
        """Сдвиги точек, если этот слой толще в amount раз. Слой: место -> миллиметры."""
        at = np.array([PLACES[name] for name in PLACES])
        thick = np.array([layer.get(name, 0.0) for name in PLACES])
        side = at[:, 0] > 0
        at, thick = np.vstack([at, at[side] * [-1, 1, 1]]), np.r_[thick, thick[side]]
        value = RBFInterpolator(at, thick, kernel="linear", degree=0, smoothing=0.02)(self.neutral[self.ids])
        low, high = min(thick.min(), 0), max(thick.max(), 0)
        value = np.clip(value, low, high) * np.where(self.eyes, 0, 1) * amount * BIG / 108
        move = np.zeros_like(self.neutral)
        move[self.ids] = self.out * value[:, None]
        # Полная щека не висит в воздухе: чем толще слой, тем сильнее его тянет вниз.
        move[self.ids, 1] -= 0.22 * np.maximum(value, 0) * (1 - ramp(6.9, 7.3, self.neutral[self.ids, 1])) * ramp(5.9, 6.3, self.neutral[self.ids, 1])
        return move * self.head[:, None]

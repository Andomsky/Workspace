"""Лоб, надбровные дуги и спинка носа живых людей: профили средних лиц разных народов в одной посадке и рельеф лба к вискам.

python3 расчёты/лицо/лоб.py профили       середина лба и спинка носа пяти народов: отсюда FRONT_LINE и RIDGE в living_head.py
python3 расчёты/лицо/лоб.py рельеф        насколько лоб отступает назад к вискам: карты высот турок и японцев и две томографии (RELIEF)
python3 расчёты/лицо/лоб.py сверка        рельеф лба наших шести основ рядом с таблицами
python3 расчёты/лицо/лоб.py брови         где у турок и японцев лежит бровь и какой она толщины: отсюда линия в engine/src/brow.rs

Рисунки сняты с разным наклоном головы, поэтому все профили повёрнуты так, чтобы линия от переносицы до ямки под носом отклонялась от
отвеса на 9,5 градуса. Независимые работы после этого сошлись до миллиметра: итальянцы с турками, зимбабвийцы с афроамериканцами,
и две томографические головы с теми и другими.
Масштаб рисунка с картами высот 0,69 пикселя в миллиметре: его дают расстояние между зрачками, ширина носа и рта, и только при нём шаг линий
выходит ровно 2 мм.
"""
import sys

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, gaussian_filter1d, map_coordinates, median_filter, zoom

from общее import AFRICA, ARTICLE, MOIRE, SCANS, SEXES, Head, fetched, heads, living_head
from свод import TO_305, scan

HEIGHTS = np.array([60, 50, 40, 30, 25, 20, 16, 12, 8, 4, 0, -4, -8, -12, -16, -20, -25, -30])
LEAN = 9.5                                                 # общий наклон линии носа, градусы
# Средние лица: (файл, окно, куда смотрит, пикселей в миллиметре, переносица внутри окна). Масштаб по расстоянию между зрачками и длине носа.
# У женщин-европеек выемки у переносицы почти нет, её место ставим по длине носа (последнее число, мм до ямки под носом).
FACES = {
    "итальянцы м": (ARTICLE + "g011.webp", (14, 130, 400, 470), "left", 2.42, 150, None),
    "турки м": (MOIRE, (222, 8, 317, 160), "right", 0.69, 62, None),
    "японцы м": (MOIRE, (222, 488, 317, 640), "right", 0.69, 62, None),
    "зимбабвийцы м": (AFRICA + "1.jpg", (0, 0, 130, 172), "left", 0.635, 74, None),
    "афроамериканцы м": (AFRICA + "2.jpg", (0, 0, 130, 168), "left", 0.635, 53, None),
    "итальянки": (ARTICLE + "g012.webp", (14, 120, 400, 490), "left", 2.58, 180, 57.5),
    "турчанки": (MOIRE, (432, 8, 527, 160), "right", 0.69, 62, 57.5),
    "японки": (MOIRE, (432, 488, 527, 640), "right", 0.69, 56, None),
    "зимбабвийки": (AFRICA + "1.jpg", (0, 222, 130, 390), "left", 0.72, 80, None),
    "афроамериканки": (AFRICA + "2.jpg", (0, 217, 130, 380), "left", 0.72, 80, None),
}
# Карты высот: окно, середина лица, строка переносицы (пиксели от окна) и на какой высоте над ней гребень надбровья, мм.
MAPS = {"турки м": ((222, 312, 317, 462), 47.5, 53.5, 13.8), "турчанки": ((432, 312, 527, 462), 47.5, 58.1, 14.2),
        "японцы м": ((222, 780, 317, 925), 51, 53.3, 18.4), "японки": ((432, 780, 527, 925), 52, 51.7, 20.2)}
MAP_SCALE, STEP = 0.69, 2.0                                # пикселей в миллиметре и шаг линий уровня, мм
TILT = 15.0                                                # посадка томографии: Франкфурт (свод.py) и кивок living_head.PITCH


# Снимок того же лица стоит над картой: на сколько пикселей выше и левее. Внутренние уголки глаз ниже переносицы, мм: сняты на глаз с
# увеличенного рисунка, ошибка около миллиметра.
FACES = {"турки м": (153, 1, 7.5), "турчанки": (153, 0, 9.0), "японцы м": (144, 1, 5.0), "японки": (142, 1, 7.9)}


def outline(url, box, facing):
    """Край лица по строкам окна, пиксели от его левого края."""
    picture = Image.open(fetched(url)).convert("RGB").crop(box)
    grey, colour = np.array(picture.convert("L")).astype(float), np.array(picture).astype(float)
    if url.startswith(AFRICA):                                # фон серый, переходом сверху вниз: край там, где строка от него отличается
        big = zoom(gaussian_filter(grey, 0.45), 4, order=3)
        back = gaussian_filter1d(np.median(big[:, 4:24], 1), 3.0)
        light, scale = np.abs(big - back[:, None]), 4
        limit, start = 7.0, 6
    else:                                                     # фон чёрный или цветной, лицо серое
        skin = np.ptp(colour, axis=2) < 22 if url.startswith(ARTICLE) else True
        light, scale, limit, start = np.where(skin, colour.max(2), 0), 1, 60.0 if url.startswith(ARTICLE) else 45.0, 1
    if facing == "right":
        light = light[:, ::-1]
    edge = np.full(len(light), np.nan)
    for y, line in enumerate(light):
        over = np.flatnonzero((line[start:-1] > limit) & (line[start + 1:] > limit)) + start
        if len(over):
            i = over[0]
            edge[y] = i - 1 + (limit - line[i - 1]) / (line[i] - line[i - 1] + 1e-9)
    edge[edge > median_filter(np.nan_to_num(edge, nan=1e3), 15 * scale) + 1.5 * scale] = np.nan
    return -edge / scale, np.arange(len(edge)) / scale


def settled(name):
    """Профиль в миллиметрах: вперёд и вверх от переносицы, линия носа наклонена на LEAN."""
    url, box, facing, scale, root, span = FACES[name]
    ahead, row = outline(url, box, facing)
    ok = np.isfinite(ahead)
    ahead, up = gaussian_filter1d(ahead[ok] / scale, 2.0), -(row[ok] - root) / scale
    for _ in range(6):
        tip = np.flatnonzero((up < -20) & (up > -52))
        tip = tip[np.argmax(ahead[tip])]
        under = np.flatnonzero((up < up[tip] - 4) & (up > up[tip] - 21))
        under = under[np.argmin(ahead[under])]
        near = np.flatnonzero(np.abs(up) < 12)
        zero = np.argmin(np.abs(up - up[under] - span)) if span else near[np.argmin(ahead[near])]
        ahead, up = ahead - ahead[zero], up - up[zero]
        turn = np.radians(LEAN - np.degrees(np.arctan2(ahead[under], -up[under])))
        ahead, up = ahead * np.cos(turn) - up * np.sin(turn), ahead * np.sin(turn) + up * np.cos(turn)
    order = np.argsort(up)
    return ahead[order], up[order], (ahead[tip], up[tip])


def profiles():
    print("мм вперёд от переносицы на высоте над ней, и спинка носа: отступ от прямой до кончика по долям пути")
    print(" " * 17, " ".join(f"{h:5d}" for h in HEIGHTS), "|", " ".join(f"{v:5}" for v in living_head.RIDGE_AT[1:-1]))
    for name in FACES:
        ahead, up, tip = settled(name)
        line = np.interp(HEIGHTS, up, ahead, left=np.nan, right=np.nan)
        part = np.array(living_head.RIDGE_AT[1:-1])
        ridge = np.interp(part * tip[1], up, ahead) - part * tip[0]
        print(f"{name:17}", " ".join(f"{v:5.1f}" for v in line), "|", " ".join(f"{v:5.1f}" for v in ridge))


def crossings(light, xs, ys, along):
    """Где вдоль этой строки рисунка проходят линии уровня."""
    line = map_coordinates(light, [ys, xs], order=3)
    half = (np.percentile(line, 8) + np.percentile(line, 92)) / 2
    k = np.flatnonzero((line[:-1] - half) * (line[1:] - half) < 0)
    return along[k] + (half - line[k]) / (line[k + 1] - line[k]) * (along[k + 1] - along[k])


def from_map(light, name):
    """Насколько кожа отступает назад от середины лба. От гребня надбровья в любую сторону каждая линия это два миллиметра вниз."""
    (left, top, _, _), middle, root, crest = MAPS[name]
    place = lambda x, up: (left + middle + x * MAP_SCALE, top + root - up * MAP_SCALE)
    up = np.arange(58, -12, -0.25)
    lines = np.sort(crossings(light, *place(np.zeros(len(up)), up), up))
    out = np.full((len(living_head.ROWS), len(living_head.ASIDE)), np.nan)
    for i, h in enumerate(living_head.ROWS[:-1]):
        between = lines[(lines > min(h, crest)) & (lines < max(h, crest))]
        passed = lines[lines > crest] if h > crest else lines[lines < crest][::-1]
        here = -STEP * (np.interp(h, np.sort(passed), np.argsort(np.argsort(passed)) if h > crest else np.arange(len(passed))[::-1])) if len(passed) > 1 else 0.0
        both = []
        for side in (1, -1):
            x = np.arange(0, 58, 0.25)
            at = crossings(light, *place(side * x, np.full(len(x), h)), x)
            at = at[at > 0.4]
            both.append(np.interp(living_head.ASIDE, np.r_[0, at], np.r_[here, -STEP * (len(between) + np.arange(len(at)))]) - here)
        out[i] = np.mean(both, 0)
    return out


def from_scan(image, zero, bright, home):
    """То же с томографии. Голова шаблона сведена к стандартному мозгу и крупнее живой на 9%."""
    lean, big = np.radians(TILT), 1.09
    deep = np.arange(45, -90, -0.25)
    def skin(x, up):
        found = []
        for side in (1, -1):
            at = np.stack([np.full_like(deep, side * x * big), 86 + deep * np.cos(lean) + up * big * np.sin(lean), -41.5 - deep * np.sin(lean) + up * big * np.cos(lean)])
            line = map_coordinates(image, home[:, :3] @ at + home[:, 3:] - zero[:, None], order=1)
            first = np.flatnonzero(line > bright)[0]
            found.append(deep[np.flatnonzero(line > line[first: first + 24].max() / 2)[0]])
        return np.mean(found) / big
    return np.array([[skin(x, up) - skin(0, up) for x in living_head.ASIDE] for up in living_head.ROWS])


def brows():
    """Середина и толщина брови на среднем лице. Бровь здесь самое тёмное место столбца, края там, где темнота падает вдвое."""
    light = np.array(Image.open(fetched(MOIRE)).convert("RGB")).astype(float).mean(2)
    up, aside = np.arange(-2, 36, 0.25), np.arange(12, 59, 4.0)
    print("мм вбок от середины лица      ", " ".join(f"{x:5.0f}" for x in aside))
    for name, ((left, top, _, _), middle, root, _) in MAPS.items():
        higher, aleft, corner = FACES[name]
        rows = []
        for x in aside:
            line = np.mean([map_coordinates(gaussian_filter(light, 0.5), [top + root - higher - up * MAP_SCALE, np.full(len(up), left + middle - aleft + side * x * MAP_SCALE)], order=3) for side in (1, -1)], 0)
            seen = np.flatnonzero((up > 3) & (up < 32))
            k = seen[np.argmin(line[seen])]
            half = (min(line[k: k + 44].max(), line[max(0, k - 36): k + 1].max()) + line[k]) / 2
            a, b = k, k
            while a > 0 and line[a] < half:
                a -= 1
            while b < len(up) - 1 and line[b] < half:
                b += 1
            rows.append(((up[a] + up[b]) / 2, up[b] - up[a]))
        mid, thick = np.array(rows).T
        seen = thick > 2                                     # где брови нет, самое тёмное место случайно
        for title, v in (("над переносицей", mid), ("над уголками глаз", mid + corner), ("толщина", thick)):
            print(f"{name:10} {title:19}", " ".join(f"{k:5.1f}" if ok else "    ." for k, ok in zip(v, seen)))


def relief():
    light = np.array(Image.open(fetched(MOIRE)).convert("L")).astype(float)
    found = {name: from_map(light, name) for name in MAPS}
    found["ICBM152"] = from_scan(*scan(SCANS + "tpl-MNI152NLin2009cAsym/tpl-MNI152NLin2009cAsym_res-01_T1w.nii.gz"), 16000, np.eye(3, 4))
    found["fsaverage"] = from_scan(*scan(SCANS + "tpl-fsaverage/tpl-fsaverage_res-1_T1w.nii.gz"), 45, TO_305)
    print("на столько миллиметров кожа лба отступает назад на 8, 16, 24, 32, 40, 48 и 55 мм от середины")
    for name, table in found.items():
        print(name)
        for h, row in zip(living_head.ROWS, table):
            if np.isfinite(row).all():
                print(f"  {h:3.0f} мм над переносицей:", " ".join(f"{v:6.1f}" for v in row[1:]))


def surface(head, xs, ys):
    """Самая передняя кожа нашей головы в точках (вбок, вверх)."""
    t = head.p[head.triangles]
    a, b, c = t[t[:, :, 2].max(1) > 30].transpose(1, 0, 2)
    size = (b[:, 1] - c[:, 1]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 1] - c[:, 1])
    a, b, c, size = (v[np.abs(size) > 1e-9] for v in (a, b, c, size))
    out = np.full((len(ys), len(xs)), np.nan)
    for i, y in enumerate(ys):
        for j, x in enumerate(xs):
            u = ((b[:, 1] - c[:, 1]) * (x - c[:, 0]) + (c[:, 0] - b[:, 0]) * (y - c[:, 1])) / size
            v = ((c[:, 1] - a[:, 1]) * (x - c[:, 0]) + (a[:, 0] - c[:, 0]) * (y - c[:, 1])) / size
            inside = (u >= -1e-6) & (v >= -1e-6) & (u + v <= 1 + 1e-6)
            if inside.any():
                out[i, j] = (u * a[:, 2] + v * b[:, 2] + (1 - u - v) * c[:, 2])[inside].max()
    return out


def ours():
    made, rows, aside = heads(), living_head.ROWS, living_head.ASIDE
    for sex in SEXES:
        for kind in ("european", "asian", "african"):
            head = Head(made, sex, kind)
            root, base = head.spots()["root"], head.spots()["base"]
            z = surface(head, aside + 1e-3, root[1] + rows) - root[2]
            nose = base - root
            lean = np.tan(np.arctan2(nose[2], -nose[1]) - np.radians(living_head.CHORD[sex, kind]))
            middle = np.interp(rows, living_head.UP, living_head.FRONT_LINE[sex, kind]) - lean * rows
            want = middle[:, None] + np.array(living_head.RELIEF[sex, kind])
            off = z - want
            print(f"{sex} {kind}: лоб выше бровей отличается от живых в среднем на {np.abs(off[2:]).mean():.1f} мм, больше всего на {np.abs(off[2:]).max():.1f}")
            for k in range(len(rows))[::-1]:
                print(f"  {rows[k]:3.0f} мм:", " ".join(f"{a:6.1f}" for a in z[k]), " | живые", " ".join(f"{a:6.1f}" for a in want[k]))


if __name__ == "__main__":
    {"профили": profiles, "рельеф": relief, "брови": brows, "сверка": ours}[sys.argv[1] if len(sys.argv) > 1 else "профили"]()

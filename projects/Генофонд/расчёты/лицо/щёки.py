"""Щёки и челюсть по среднему живому лицу: рисуем нашу голову теми же камерами, что на рисунках 11 и 12 статьи, и меняем её, пока
тени и контур не совпадут. Итог это таблица инструменты/модель/щёки-и-челюсть.csv.

python3 расчёты/лицо/щёки.py female|male [записать]      (около двух минут на пол; нужен модуль moderngl)

Щека и челюсть вместе это одна гладкая поверхность: расстояние от середины рта до кожи задано сплайном, поэтому бугры старой сетки
не остаются. Глаза, нос, губы, уши и шея не участвуют. Проверка: с разных начальных форм расчёт приходит к одной и той же, половина
точек расходится меньше чем на 0,45 мм.
"""
import csv
import sys
import time

import moderngl
import numpy as np
from PIL import Image
from scipy.interpolate import BSpline
from scipy.ndimage import uniform_filter
from scipy.optimize import least_squares

from линейка import gonion
from общее import ARTICLE, MODEL, Head, face, fetched, heads, living_head, mh

TABLE = MODEL / "щёки-и-челюсть.csv"
PICTURE = {"female": "g012.webp", "male": "g011.webp"}
# Где на рисунке точки лица: анфас (слева направо, сверху вниз) и профиль, пиксели. Середина лица анфас.
MIDDLE = {"female": 800, "male": 808}
FRONT = {
    "female": dict(wing=(850, 427), mouth=(872, 505), line=(800, 507), low=(800, 630), lobe=(963, 440)),
    "male": dict(wing=(860, 392), mouth=(885, 482), line=(808, 482), low=(808, 612), lobe=(966, 425)),
}
SIDE = {
    "female": dict(brow=(88, 252), root=(85, 293), tip=(21, 388), base=(61, 428), upper=(55, 455), lower=(60, 487), fold=(77, 520),
                   chin=(71, 550), low=(135, 591), throat=(200, 597), tragus=(392, 418), mouth=(99, 484)),
    "male": dict(brow=(84, 240), root=(86, 276), tip=(22, 375), base=(65, 407), upper=(64, 443), lower=(69, 477), fold=(85, 508),
                 chin=(81, 537), low=(135, 581), throat=(197, 589), tragus=(383, 362), mouth=(117, 478)),
}
# Край лица анфас у челюсти (столбец, строка): ниже ушей его видно как тёмную линию на фоне шеи.
RIM = {
    "female": [(676, 556), (689, 572), (707, 590), (730, 609)],
    "male": [(671, 518), (690, 541), (707, 561), (727, 581), (746, 598), (760, 605)],
}
CHEEK_ROWS = {"female": (446, 552), "male": (430, 515)}     # здесь край лица виден прямо по фону
# Самая нижняя кожа под челюстью в профиль: столбец, строка.
CHIN = {
    "female": [(88, 574), (95, 581), (110, 587), (130, 591), (150, 593), (170, 594), (186, 595)],
    "male": [(90, 557), (100, 569), (120, 578), (145, 582), (170, 585), (186, 586)],
}
WINDOWS = ((590, 210, 430, 480), (10, 210, 480, 480))        # окна рисунка: анфас и профиль
DARK, BRIGHT = 100.0, 121.0                                  # серый у края и прибавка у точки, обращённой к зрителю
CENTRE = np.array([0.0, -36.0, 26.0])                        # середина рта, от неё меряем толщину щеки
AROUND, UPWARD = (-12.0, 128.0, 10.5), (-84.0, 82.0, 10.0)   # узлы сплайна: от носа к уху и снизу вверх (край, край, шаг)

VERTEX = """#version 330
in vec3 p; in vec3 n; in float w; uniform vec4 cam; uniform vec4 frame; uniform vec2 tilt; uniform int side; out float N; out float W;
void main() {
    vec3 q = vec3(p.x, p.y * tilt.x - p.z * tilt.y, p.y * tilt.y + p.z * tilt.x), m = vec3(n.x, n.y * tilt.x - n.z * tilt.y, n.y * tilt.y + n.z * tilt.x);
    if (side == 1) { q = vec3(-q.z, q.y, q.x); m = vec3(-m.z, m.y, m.x); }
    float d = cam.x - q.z, s = cam.y * cam.x / d;
    vec2 c = (vec2(cam.z + s * q.x, cam.w - s * q.y) - frame.xy) / frame.zw * 2.0 - 1.0;
    gl_Position = vec4(c.x, -c.y, clamp((d - cam.x) / 400.0, -1.0, 1.0), 1.0); N = m.z; W = w;
}"""
FRAGMENT = "#version 330\nin float N; in float W; out vec4 o; void main() { o = vec4(N, 1, W, 1); }"


def normals(p, triangles):
    a, b, c = p[triangles].transpose(1, 0, 2)
    n, out = np.cross(b - a, c - a), np.zeros_like(p)
    for k in range(3):
        np.add.at(out, triangles[:, k], n)
    return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)


class Camera:
    """Камеры рисунка. Снимок без масштаба, поэтому расстояние, размер и наклон головы находим по точкам лица."""

    def __init__(self, head):
        spots, sex = head.spots(), head.sex
        loose = {"low": 0.5, "throat": 0.1, "tragus": 0.35, "lobe": 0.5}

        def off(v):
            far, front, side, up, x, y, tilt = v
            r = [(self.place(spots[n], (far, front, MIDDLE[sex], up), tilt, 0) - p) * loose.get(n, 1) for n, p in FRONT[sex].items()]
            r += [(self.place(spots[n], (far, side, x, y), tilt, 1) - p) * (loose.get(n, 1) if n != "lobe" else 1) for n, p in SIDE[sex].items()]
            return np.r_[np.ravel(r), (far - 700) / 6]

        far, front, side, up, x, y, self.tilt = least_squares(off, [900, 2.55, 2.8, 480, 390, 410, 0], x_scale=[200, 0.1, 0.1, 20, 20, 20, 0.05]).x
        self.views = (far, front, MIDDLE[sex], up), (far, side, x, y)
        self.context, self.screens = moderngl.create_standalone_context(backend="egl"), {}

    @staticmethod
    def place(q, view, tilt, side):
        c, s = np.cos(tilt), np.sin(tilt)
        q = np.array([q[0], q[1] * c - q[2] * s, q[1] * s + q[2] * c])
        if side:
            q = np.array([-q[2], q[1], q[0]])
        k = view[1] * view[0] / (view[0] - q[2])
        return np.array([view[2] + k * q[0], view[3] - k * q[1]])

    def draw(self, p, triangles, share, side, frame, size):
        """Каждому пикселю: поворот кожи к зрителю, есть ли она тут, доля участия точки в подгонке."""
        if size not in self.screens:
            c = self.context
            screen = c.framebuffer([c.texture(size, 4, dtype="f4")], c.depth_renderbuffer(size))
            self.screens[size] = screen, c.program(vertex_shader=VERTEX, fragment_shader=FRAGMENT)
        screen, program = self.screens[size]
        screen.use()
        self.context.enable(moderngl.DEPTH_TEST)
        screen.clear(depth=1.0)
        program["cam"].value, program["frame"].value = tuple(self.views[side]), tuple(frame)
        program["tilt"].value, program["side"].value = (np.cos(self.tilt), np.sin(self.tilt)), side
        points = self.context.buffer(np.hstack([p, normals(p, triangles), share[:, None]]).astype("f4").tobytes())
        corners = self.context.buffer(triangles.astype("i4").tobytes())
        array = self.context.vertex_array(program, [(points, "3f 3f f", "p", "n", "w")], corners)
        array.render()
        out = np.frombuffer(screen.read(components=4, dtype="f4"), np.float32).reshape(size[1], size[0], 4)[::-1]
        for thing in (array, points, corners):
            thing.release()
        return out


def knots(x, low, high, step):
    count = int(np.ceil((high - low) / step)) + 3
    return BSpline.design_matrix(np.clip(x, low, high - 1e-6), low + step * (np.arange(count + 4) - 3), 3).toarray(), count


class Sheet:
    """Щека и челюсть как одна гладкая поверхность."""

    def __init__(self, head):
        self.head, self.rest, self.camera = head, head.p, Camera(head)
        p, sex = head.p, head.sex
        self.share, over = self.where(head)
        side = np.c_[np.abs(p[:, 0]), p[:, 1:]] - CENTRE
        self.far = np.linalg.norm(side, axis=1)
        ray = side / self.far[:, None]
        self.ray = ray * np.c_[np.sign(p[:, 0]), np.ones((len(p), 2))]
        self.use = np.flatnonzero(self.share > 0)
        a, wide = knots(np.degrees(np.arctan2(ray[self.use, 0], ray[self.use, 2])), *AROUND)
        b, tall = knots(np.degrees(np.arcsin(ray[self.use, 1])), *UPWARD)
        both = (a[:, :, None] * b[:, None, :]).reshape(len(self.use), -1)
        kept = np.flatnonzero((both * self.share[self.use][:, None]).sum(0) > 0.15)
        self.basis, number = both[:, kept], dict(zip(kept, range(len(kept))))
        rows = []                                             # сплайн держит форму ровной: изгиб между соседними узлами стоит дорого
        for i in range(wide):
            for j in range(tall):
                for line in ([(i - 1, j, 1), (i, j, -2), (i + 1, j, 1)], [(i, j - 1, 1), (i, j, -2), (i, j + 1, 1)],
                             [(i, j, 0.7), (i + 1, j + 1, 0.7), (i + 1, j, -0.7), (i, j + 1, -0.7)]):
                    at = [(number.get(x * tall + y) if 0 <= x < wide and 0 <= y < tall else None, c) for x, y, c in line]
                    if all(k is not None for k, _ in at):
                        rows.append(np.bincount([k for k, _ in at], [c for _, c in at], len(kept)))
        self.bend = np.array(rows)
        root = np.sqrt(self.share[self.use])[:, None]
        self.start = np.linalg.lstsq(np.vstack([self.basis * root, self.bend * 0.35]), np.r_[self.far[self.use] * root[:, 0], np.zeros(len(rows))], rcond=None)[0]
        # Образец: серые снимки анфас и в профиль, цвет на них только у фона и подписей.
        picture = np.array(Image.open(fetched(ARTICLE + PICTURE[sex])).convert("RGB")).astype(np.float32)
        grey, skin = picture.mean(2), (np.ptp(picture, axis=2) < 22) & (picture.mean(2) > 60)
        self.target = []
        for x, y, w, h in WINDOWS:
            part = np.s_[y: y + h: 2, x: x + w: 2]
            self.target.append((uniform_filter(grey, 2)[part], uniform_filter(skin.astype(float), 5)[part] > 0.98))
        self.rim = {}
        for y in range(*CHEEK_ROWS[sex], 6):
            row = np.flatnonzero(skin[y, 560:1050])
            self.rim[y] = (row[-1] - row[0]) / 2
        self.rim |= {y: MIDDLE[sex] - x for x, y in RIM[sex]}
        keep = (head.ears < 0.05) & (p[:, 2] > 12) & (over > -9)
        self.face = head.triangles[keep[head.triangles].all(1)]

    @staticmethod
    def where(head):
        """Где можно менять форму: щёки, челюсть и кожа под ней. Нос, рот, глаза, уши и шея остаются своими."""
        p, spots, ramp = head.p, head.spots(), face.ramp
        x, up, ahead = np.abs(p[:, 0]), p[:, 1], p[:, 2]
        low, corner = spots["low"], gonion(head)
        mouth = np.exp(-((x / 38) ** 4 + ((up - spots["line"][1]) / 19) ** 4))
        nose = np.exp(-((x / 25) ** 4 + ((up - 2) / 50) ** 4))    # от переносицы до губы: спинку носа кладёт living_head.ridge
        eye = np.exp(-(((x - 33) / 25) ** 4 + ((up - 18) / 19) ** 4))
        chin = np.exp(-((x / 13) ** 4 + ((up - low[1] - 22) / 17) ** 4)) * (ahead > 40)
        over = up - np.interp(ahead, [corner[2] - 14, corner[2], low[2]], [corner[1] + 34, corner[1], low[1]])
        temple = 1 - ramp(8, 24, up) * (1 - ramp(40, 54, np.degrees(np.arctan2(x, ahead - 18))))
        share = (1 - np.maximum.reduce([mouth, nose, eye, chin])) * ramp(-34, -8, over) * (1 - ramp(30, 46, up)) * temple
        share *= ramp(-22, -6, ahead) * (1 - ramp(0.02, 0.3, head.ears)) * living_head._outer(len(p))
        share[13380:] = 0
        return share, over

    def shape(self, c):
        p = self.rest.copy()
        p[self.use] += (self.share[self.use] * (self.basis @ c - self.far[self.use]))[:, None] * self.ray[self.use]
        return p

    def width(self, p):
        """Полуширина лица по строкам снимка, пиксели."""
        frame = WINDOWS[0]
        seen = self.camera.draw(p, self.face, self.share, 0, frame, frame[2:])[..., 1] > 0
        rows = [np.flatnonzero(seen[y - frame[1]]) for y in self.rim]
        return np.array([(r[-1] - r[0] + 1) / 2 if len(r) else 0 for r in rows])

    def bottom(self, p):
        """Насколько низ челюсти в профиль ниже, чем на снимке, пиксели."""
        x, y, w, h = WINDOWS[1]
        seen = self.camera.draw(p, self.head.triangles, self.share, 1, (x, y + 300, w, h - 300), (w, h - 300))[..., 1] > 0
        last = [np.flatnonzero(seen[:, column - x]) for column, _ in CHIN[self.head.sex]]
        return np.array([y + 300 + (r[-1] if len(r) else 0) - row for r, (_, row) in zip(last, CHIN[self.head.sex])])

    def miss(self, c):
        p, out = self.shape(c), []
        for side, (frame, (grey, skin)) in enumerate(zip(WINDOWS, self.target)):
            a = self.camera.draw(p, self.head.triangles, self.share, side, frame, (frame[2] // 2, frame[3] // 2))
            out.append(((DARK + BRIGHT * np.clip(a[..., 0], 0, 1) - grey) * skin * (a[..., 1] > 0) * a[..., 2]).ravel() / 12)
        return np.r_[np.concatenate(out), (self.width(p) - list(self.rim.values())) * 8.8, self.bottom(p) * 5, self.bend @ c * 4]

    def fit(self, rounds=5):
        c, started = self.start.copy(), time.time()
        r = self.miss(c)
        for k in range(rounds):
            j = np.stack([self.miss(c + e) - r for e in np.eye(len(c))], 1)
            a = j.T @ j
            step = np.linalg.solve(a + np.eye(len(c)) * a.diagonal().mean() * 0.02, -j.T @ r)
            _, much = min(((self.miss(c + m * step) ** 2).sum(), m) for m in (1, 0.5, 0.25))
            c, r = c + much * step, self.miss(c + much * step)
            print(f"  круг {k}: остаток {(r ** 2).sum():.0f}, {time.time() - started:.0f} с", flush=True)
        return c


if __name__ == "__main__":
    sex, letter = sys.argv[1], {"female": "ж", "male": "м"}[sys.argv[1]]
    made = heads(cheeks=False)
    sheet = Sheet(Head(made, sex))
    moved = sheet.shape(sheet.fit()) - sheet.rest
    print("край лица против снимка, пиксели:", np.round(sheet.width(sheet.rest + moved) - list(sheet.rim.values())).astype(int))
    with open(TABLE, encoding="utf-8") as file:
        rows = list(csv.DictReader(file))
    old = np.array([[int(r[f"{letter}_{n}"]) for n in ("вбок", "вверх", "вперёд")] for r in rows]) / 10
    ids = np.array([int(r["точка"]) for r in rows])
    apart = np.linalg.norm(moved[ids] - old, axis=1)[sheet.share[ids] > 0.25]
    print(f"{sex}: половина точек ближе {np.median(apart):.2f} мм к таблице, 95% ближе {np.percentile(apart, 95):.2f}")
    if "записать" in sys.argv:
        for v, row in zip(ids, rows):
            row[f"{letter}_доля"] = round(sheet.share[v] * 100)
            row |= {f"{letter}_{n}": round(a * 10) for n, a in zip(("вбок", "вверх", "вперёд"), moved[v])}
        with open(TABLE, "w", encoding="utf-8", newline="") as file:
            out = csv.DictWriter(file, rows[0].keys(), lineterminator="\n")
            out.writeheader()
            out.writerows(rows)

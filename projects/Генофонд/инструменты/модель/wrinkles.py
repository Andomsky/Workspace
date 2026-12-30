"""Карта морщин: глубина борозд на развёртке головы.

Развёртка цилиндрическая: по ширине угол вокруг оси головы, по высоте y нейтрального лица.
Первый слой: крупные борозды (лоб, лучи у глаз, дуги щёк, складки у рта).
Второй: сетка мелких трещин между ними. 128 это гладкая кожа, меньше: впадина, больше: валик.
Движок усиливает слои с возрастом: сначала видны самые глубокие линии, потом остальные.
"""
import numpy as np

AXIS_Z = 0.45                                           # ось головы проходит через x = 0, z = 0.45
RADIUS = 0.95                                           # во столько раз угол переводится в длину у щёк
SPAN = 2.40                                             # карта закрывает от -SPAN до SPAN по дуге
LOW, HIGH = 5.45, 8.45
WIDTH, HEIGHT = 1280, 800


class Map:
    def __init__(self, seed):
        self.rng = np.random.default_rng(seed)
        self.valley = np.zeros((HEIGHT, WIDTH), np.float32)
        self.rim = np.zeros_like(self.valley)

    def stamp(self, a, y, width, depth):
        """Кусочек борозды: впадина и валики по краям."""
        px, py = (a + SPAN) / (2 * SPAN) * WIDTH, (HIGH - y) / (HIGH - LOW) * HEIGHT
        w = max(width / (2 * SPAN) * WIDTH, 0.75)
        r = int(np.ceil(w * 3.4))
        x0, y0 = int(px) - r, int(py) - r
        if x0 < 0 or y0 < 0 or x0 + 2 * r + 2 > WIDTH or y0 + 2 * r + 2 > HEIGHT:
            return
        box = (slice(y0, y0 + 2 * r + 2), slice(x0, x0 + 2 * r + 2))
        gy, gx = np.mgrid[box]
        d = np.hypot(gx + 0.5 - px, gy + 0.5 - py) / w
        self.valley[box] = np.maximum(self.valley[box], depth * np.exp(-d * d))
        self.rim[box] = np.maximum(self.rim[box], depth * 0.42 * np.exp(-((d - 1.9) / 0.85) ** 2))

    def line(self, points, width, depth, wave=0.010, branch=0.0, taper=0.7):
        """Борозда по опорным точкам: слегка виляет, к концам мельчает, может ветвиться."""
        rng = self.rng
        p = np.array(points, float)
        length = np.linalg.norm(np.diff(p, axis=0), axis=1)
        t = np.concatenate([[0], np.cumsum(length)]) / length.sum()
        n = max(int(length.sum() / 0.0028), 6)
        u = np.linspace(0, 1, n)
        path = np.stack([np.interp(u, t, p[:, k]) for k in range(2)], 1)
        for _ in range(max(n // 14, 1)):                # сглаживаем изломы
            path[1:-1] = (path[:-2] + 2 * path[1:-1] + path[2:]) / 4
        side = np.gradient(path, axis=0)[:, ::-1] * [1, -1]
        side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-9)
        phase = rng.uniform(0, 6.28, 3)
        s = u * length.sum()
        wobble = sum(np.sin(s * f + ph) * k for f, ph, k in zip((14, 33, 71), phase, (1.0, 0.55, 0.28)))
        path += side * (wave * wobble)[:, None]
        deep = np.sin(np.pi * np.clip(u, 0.02, 0.98)) ** taper * (0.82 + 0.18 * np.sin(s * 23 + phase[0]))
        for (a, y), k in zip(path, deep):
            self.stamp(a, y, width * (0.55 + 0.45 * k), depth * k)
        while rng.uniform() < branch:
            branch -= 0.5
            i = int(rng.uniform(0.2, 0.8) * n)
            along = np.array([side[i, 1], -side[i, 0]]) * rng.choice([-1, 1])
            turn = rng.uniform(0.35, 0.8) * rng.choice([-1, 1])
            go = along * np.cos(turn) + side[i] * np.sin(turn)
            reach = length.sum() * rng.uniform(0.15, 0.35)
            self.line([path[i], path[i] + go * reach * 0.5, path[i] + (go * 0.8 + along * 0.4) * reach], width * 0.7, depth * 0.7, wave * 0.6)

    def pixels(self):
        height = self.rim * (1 - np.clip(self.valley * 1.4, 0, 1)) - self.valley
        return np.clip(np.rint(128 + height * 127), 0, 255).astype(np.uint8)


def coarse():
    m, rng = Map(4), np.random.default_rng(4)
    j = lambda k: rng.uniform(-k, k)
    # Лоб: волнистые линии, которые поднимаются над бровями и прогибаются к середине.
    for i, y in enumerate(np.linspace(7.70, 8.10, 7)):
        for a0, a1 in ((-0.62 + j(0.06), -0.02 + j(0.08)), (0.0 + j(0.08), 0.62 + j(0.06))) if i % 3 == 1 else ((-0.60 + j(0.06), 0.60 + j(0.06)),):
            a = np.linspace(a0, a1, 9)
            bow = 0.050 * np.sin(np.abs(a) * 5.0) - 0.10 * np.clip(np.abs(a) - 0.40, 0, 1) - 0.012
            m.line(np.stack([a, y + bow * (1.1 - 0.08 * i) + rng.normal(0, 0.006, 9)], 1), 0.0125, 0.95 - 0.05 * i, 0.007, 1.0)
    # Межбровье и переносица.
    for a, k in ((-0.075, 0.85), (0.070, 0.95), (0.0, 0.55), (-0.125, 0.5), (0.130, 0.5)):
        m.line([(a * 0.75, 7.43), (a, 7.52), (a * 1.35, 7.64)], 0.0115, k, 0.005, 0.5)
    for y, k in ((7.405, 0.8), (7.355, 0.6), (7.455, 0.45)):
        m.line([(-0.13, y + 0.012), (0, y - 0.006), (0.13, y + 0.012)], 0.0105, k, 0.004)
    for s in (-1, 1):
        # Лучи от внешнего уголка глаза, нижние переходят в дуги щёк.
        for angle in np.linspace(60, -56, 8):
            r = np.radians(angle + j(3))
            start = np.array([0.50, 7.375]) + 0.045 * np.array([np.cos(r), np.sin(r)])
            reach = rng.uniform(0.24, 0.40) * (1.15 if angle < 10 else 0.9)
            bend = -0.55 if angle < 25 else 0.25
            p = [start]
            for _ in range(6):
                p.append(p[-1] + reach / 6 * np.array([np.cos(r), np.sin(r)]))
                r += np.radians(bend * 14)
            m.line([(s * a, y) for a, y in p], 0.0105, rng.uniform(0.7, 1.0), 0.005, 0.8)
        # Под глазом: дуги от носа к виску.
        for i in range(6):
            a = np.linspace(0.13 + 0.012 * i, 0.50 + 0.014 * i, 8)
            y = 7.262 - 0.032 * i - 0.052 * np.sin((a - a[0]) / (a[-1] - a[0]) * np.pi) + 0.050 * (a - 0.13)
            m.line(np.stack([s * a, y], 1), 0.0085, 0.80 - 0.07 * i, 0.004, 0.6)
        # Верхнее веко.
        for i in range(3):
            a = np.linspace(0.14, 0.47, 7)
            m.line(np.stack([s * a, 7.462 + 0.022 * i + 0.030 * np.sin((a - 0.14) / 0.33 * np.pi)], 1), 0.0075, 0.55 - 0.1 * i, 0.003)
        # Щёки: длинные дуги от скулы вниз и вперёд к челюсти. Чаще, чем через сантиметр, нельзя: в пикселе два миллиметра, и частые
        # линии сливались в ямки.
        for i, a0 in enumerate(np.linspace(0.42, 1.10, 8)):
            y0, y1 = 7.12 - 0.16 * abs(a0 - 0.62) + j(0.05), 6.36 + 0.10 * (a0 - 0.4) + j(0.05)
            a1 = 0.30 + 0.62 * (a0 - 0.40)
            y = np.linspace(y0, y1, 8)
            t = (y0 - y) / (y0 - y1)
            a = a0 + (a1 - a0) * t ** 1.5 + 0.075 * np.sin(t * np.pi)
            m.line(np.stack([s * a, y], 1), 0.0140, rng.uniform(0.65, 1.0), 0.010, 0.7)
        # Поперечные линии щёк: вместе с дугами дают ячейки, как у растрескавшейся глины.
        for _ in range(11):
            a, y = rng.uniform(0.42, 1.05), rng.uniform(6.42, 7.08)
            r = np.radians(rng.uniform(-38, 22))
            d = rng.uniform(0.08, 0.17) * np.array([np.cos(r), np.sin(r)])
            m.line([(s * (a - d[0]), y - d[1]), (s * a, y + 0.01), (s * (a + d[0]), y + d[1])], 0.0095, rng.uniform(0.45, 0.8), 0.006)
        # От крыла носа к углу рта и дальше к подбородку.
        m.line([(s * 0.165, 7.05), (s * 0.235, 6.95), (s * 0.300, 6.82), (s * 0.335, 6.68), (s * 0.330, 6.56)], 0.0190, 1.0, 0.004, 0.6)
        m.line([(s * 0.270, 6.70), (s * 0.295, 6.60), (s * 0.290, 6.48), (s * 0.255, 6.38)], 0.0160, 0.9, 0.004, 0.6)
        m.line([(s * 0.375, 6.88), (s * 0.415, 6.74), (s * 0.410, 6.58), (s * 0.360, 6.42)], 0.0140, 0.75, 0.007, 0.8)
        # Шея.
        for i in range(7):
            y = 6.10 - 0.085 * i
            m.line([(s * 0.02, y - 0.05), (s * 0.35, y - 0.015), (s * 0.85, y + 0.06), (s * 1.30, y + 0.14)], 0.0125, 0.85 - 0.06 * i, 0.010, 1.0)
        for i in range(5):
            a = 0.10 + 0.13 * i
            m.line([(s * a, 6.22), (s * (a + 0.02), 5.95), (s * (a + 0.07), 5.62)], 0.0120, 0.5, 0.008, 0.6)
    # Над губой и под ней.
    for a in np.linspace(-0.235, 0.235, 17):
        m.line([(a * 1.02 + j(0.004), 6.812), (a * 1.10, 6.858), (a * 1.18 + j(0.01), 6.905 - 0.10 * abs(a))], 0.0080, rng.uniform(0.6, 1.0), 0.002, taper=0.45)
    for a in np.linspace(-0.22, 0.22, 11):
        m.line([(a + j(0.006), 6.600), (a * 1.05, 6.560), (a * 1.02, 6.525)], 0.0080, rng.uniform(0.4, 0.75), 0.003)
    m.line([(-0.20, 6.540), (0, 6.520), (0.20, 6.540)], 0.0140, 0.8, 0.005, 0.5)
    return m.pixels()


def cracks():
    """Мелкие трещины: границы ячеек, вытянутых поперёк направления складок."""
    from scipy.spatial import cKDTree
    rng = np.random.default_rng(12)
    y, a = np.mgrid[0:HEIGHT, 0:WIDTH].astype(np.float32)
    a, y = a / WIDTH * 2 * SPAN - SPAN, HIGH - y / HEIGHT * (HIGH - LOW)
    # Направление складок: на лбу и шее поперёк, на щеках сверху вниз и вперёд.
    x = np.abs(a)
    cheek = np.clip((7.50 - y) / 0.25, 0, 1) * np.clip((y - 6.25) / 0.20, 0, 1) * np.clip((x - 0.12) / 0.25, 0, 1)
    turns = ((0.0, 1 - cheek), (np.radians(62), cheek * (a > 0)), (np.radians(-62), cheek * (a < 0)))
    out = np.zeros_like(a)
    for angle, share in turns:
        u = (a * np.cos(angle) + (y - 6.9) * np.sin(angle)) / 1.8
        v = -a * np.sin(angle) + (y - 6.9) * np.cos(angle)
        for size, strength in ((0.105, 1.0), (0.060, 0.45)):
            p = np.stack([u + 0.16 * size * np.sin(v * 47 + u * 9), v + 0.16 * size * np.sin(u * 53 - v * 11)], -1).reshape(-1, 2)
            low, high = p.min(0), p.max(0)
            seeds = rng.uniform(low, high, (int(np.prod((high - low) / size)), 2))
            d, _ = cKDTree(seeds).query(p, k=2)
            gap = (d[:, 1] - d[:, 0]).reshape(a.shape) / size
            out -= share * strength * (np.exp(-(gap / 0.15) ** 2) - 0.16 * np.clip(gap, 0, 1))
    out *= 0.65 + 0.35 * np.sin(a * 7.1 + y * 3.7) * np.sin(y * 8.3 - a * 2.9)
    return np.clip(np.rint(128 + out * 90), 0, 255).astype(np.uint8)


def layers():
    return np.stack([coarse(), cracks()], -1)

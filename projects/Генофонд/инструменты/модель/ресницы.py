"""Рисует данные/ресницы.png: два набора по восемь видов ресниц, мужские и женские.

Это набросок, его можно перерисовать в любом редакторе картинок: движок берёт ресницы прямо из
файла, а этот скрипт больше не нужен. Правила:
- вид занимает 96 точек в ширину и 48 в высоту; верхний ряд мужские, нижний женские, в каждом
  виды стоят слева направо, от редких к пышным;
- одна точка это 1/3 мм: настоящая ресница тоньше волоса, при крупной точке выходит расчёска;
- справа внешний угол глаза; верхние 30 строк это верхние ресницы (корни внизу, на строке 30),
  18 строк под ними нижние (корни вверху);
- важна только непрозрачность: цвет ресниц движок берёт от волос.
"""
from pathlib import Path

import numpy as np
from PIL import Image

W, UP, DOWN, FINE = 96, 30, 18, 6                       # FINE: во сколько раз мельче рисуем, чтобы края были мягкими


def lash(art, root, sign, length, lean, curl, thick, ink):
    """Одна ресница: тонкая дуга, к кончику сходит на нет. Длина и толщина в точках картинки."""
    t = np.linspace(0, 1, 26)
    x = root + length * (lean * t + curl * t * t)
    y = UP + sign * length * np.sqrt(np.clip(1 - (lean * 0.6) ** 2, 0.2, 1)) * (t - 0.10 * t * t)
    half = 0.5 * thick * (1 - t) ** 0.7 + 0.06
    left, right = int((x.min() - 2) * FINE), int((x.max() + 2) * FINE)
    top, bottom = int((y.min() - 1) * FINE), int((y.max() + 1) * FINE)
    left, top, right, bottom = max(left, 0), max(top, 0), min(right, art.shape[1]), min(bottom, art.shape[0])
    if left >= right or top >= bottom:
        return
    gx, gy = np.meshgrid((np.arange(left, right) + 0.5) / FINE, (np.arange(top, bottom) + 0.5) / FINE)
    d = np.min(np.hypot(gx[..., None] - x, gy[..., None] - y) - half, axis=2)
    cover = np.clip(0.5 - d * FINE, 0, 1) * ink
    part = art[top:bottom, left:right]
    np.maximum(part, cover, out=part)


def draw(seed, count, length, ink, line, lower, shape=(0.45, 0.95, 1.0, 0.80), curl=0.10, spread=0.10, tufts=0, thick=0.95):
    """Вид ресниц. length: длина самых длинных в долях полосы, shape: длина у внутреннего угла,
    посередине, ближе к внешнему и в самом углу. lower: сколько нижних и какой длины."""
    random = np.random.default_rng(seed)
    upper, below = np.zeros(((UP + DOWN) * FINE, W * FINE)), np.zeros(((UP + DOWN) * FINE, W * FINE))
    profile = lambda a: np.interp(a, [0.06, 0.50, 0.78, 0.98], shape)
    for k in range(count):
        a = 0.06 + 0.92 * (k + random.uniform(-0.35, 0.35)) / max(count - 1, 1)
        if tufts:                                                     # пучки: корни сходятся по нескольку
            a += 0.5 * (np.round(a * tufts) / tufts - a)
        a = np.clip(a, 0.05, 0.985)
        own = length * UP * 0.98 * profile(a) * random.uniform(0.72, 1.0)
        lean = np.interp(a, [0, 0.35, 1], [-0.22, 0.02, 0.62]) + random.normal(0, spread)
        lash(upper, a * W, -1, own, lean, curl * np.interp(a, [0, 0.4, 1], [-0.6, 0.5, 1.6]), thick * random.uniform(0.8, 1.15), ink * random.uniform(0.75, 1.0))
    count, length = lower
    for k in range(count):
        a = np.clip(0.18 + 0.78 * (k + random.uniform(-0.3, 0.3)) / max(count - 1, 1), 0.12, 0.97)
        own = length * DOWN * 0.95 * np.interp(a, [0.15, 0.7, 1], [0.6, 1.0, 0.8]) * random.uniform(0.65, 1.0)
        lash(below, a * W, 1, own, np.interp(a, [0, 0.4, 1], [-0.20, 0.05, 0.55]) + random.normal(0, spread), 0.12, 0.75 * thick, 0.72 * ink * random.uniform(0.7, 1.0))
    # Край века темнеет от корней: мягкая полоска, а не подводка.
    y, x = np.mgrid[0:(UP + DOWN) * FINE, 0:W * FINE]
    y, x = (y + 0.5) / FINE, (x + 0.5) / FINE
    edge = np.clip(x / W / 0.18, 0, 1) * np.clip((1 - x / W) / 0.05, 0, 1)
    band = line * np.clip(1 - (UP - y) / (1.2 + 2.2 * line), 0, 1) * (y < UP) * edge
    upper = np.maximum(upper, band)
    upper[UP * FINE:] = 0
    below[:UP * FINE] = 0
    art = np.maximum(upper, below)
    return art.reshape(UP + DOWN, FINE, W, FINE).mean((1, 3))


MEN = [
    ("почти не видны", draw(1, 18, 0.36, 0.58, 0.18, (0, 0))),
    ("редкие", draw(2, 26, 0.50, 0.80, 0.28, (10, 0.28), thick=1.0)),
    ("короткие", draw(3, 44, 0.44, 0.92, 0.46, (14, 0.28), thick=1.0)),
    ("обычные", draw(4, 48, 0.60, 0.94, 0.48, (18, 0.34), thick=1.0)),
    ("прямые", draw(5, 48, 0.70, 0.95, 0.42, (18, 0.32), curl=-0.04, spread=0.04, thick=1.0)),
    ("густые", draw(6, 78, 0.60, 1.0, 0.68, (30, 0.38), thick=1.05)),
    ("длинные", draw(7, 50, 0.84, 0.97, 0.48, (22, 0.44), curl=0.14, thick=1.05)),
    ("густые длинные", draw(8, 82, 0.84, 1.0, 0.74, (34, 0.46), curl=0.12, thick=1.1)),
]
WOMEN = [
    ("скромные", draw(11, 42, 0.62, 0.92, 0.52, (16, 0.36))),
    ("обычные", draw(12, 60, 0.76, 1.0, 0.72, (26, 0.42), thick=1.1)),
    ("длинные", draw(13, 54, 0.90, 0.96, 0.66, (26, 0.46), curl=0.16, thick=1.05)),
    ("густые", draw(14, 86, 0.74, 1.0, 0.84, (36, 0.44), thick=1.05)),
    ("кошачьи", draw(15, 66, 0.98, 1.0, 0.76, (24, 0.44), shape=(0.28, 0.58, 1.0, 1.0), curl=0.22, thick=1.1)),
    ("распахнутые", draw(16, 64, 0.96, 1.0, 0.70, (34, 0.52), shape=(0.60, 1.0, 0.88, 0.62), curl=0.06, thick=1.1)),
    ("пушистые", draw(17, 104, 0.94, 1.0, 0.86, (44, 0.54), spread=0.17, thick=1.05)),
    ("кукольные", draw(18, 88, 1.0, 1.0, 1.0, (46, 0.66), curl=0.20, tufts=13, thick=1.35)),
]


def main():
    sheet = np.zeros(((UP + DOWN) * 2, W * len(MEN), 4), np.uint8)
    for row, kinds in enumerate((MEN, WOMEN)):
        for k, (_, art) in enumerate(kinds):
            sheet[row * (UP + DOWN):(row + 1) * (UP + DOWN), k * W:(k + 1) * W, 3] = np.round(np.clip(art, 0, 1) * 255)
    path = Path(__file__).resolve().parents[2] / "данные/ресницы.png"
    if path.exists():
        raise SystemExit(f"{path} уже есть. Чтобы не затереть правки, сначала убери файл сам.")
    Image.fromarray(sheet).save(path, optimize=True)
    print(path, path.stat().st_size, "байт")


main()

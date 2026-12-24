"""Рисует данные/ресницы.png: десять видов ресниц, от едва заметных до кукольных.

Это только первый набросок. Картинку можно перерисовать в любом редакторе пикселей, движок
берёт её прямо из файла, а этот скрипт больше не нужен. Правила:
- вид занимает 32 точки в ширину и 16 в высоту, виды стоят слева направо, от редких к пышным;
- одна точка это 1 мм, как пиксель глаза; справа внешний угол глаза;
- верхние 10 строк это верхние ресницы (нижняя из них лежит на краю века), 6 строк под ними нижние;
- важна только непрозрачность: цвет ресниц движок берёт от волос.
"""
from pathlib import Path

import numpy as np
from PIL import Image

W, UP, DOWN = 32, 10, 6


def kind(line, upper, lower=()):
    """line: сила линии по краю века (1 или 2 точки толщиной). Ресница: место корня, длина, наклон вбок."""
    art = np.zeros((UP + DOWN, W))
    for x in range(1, W - 1):
        edge = min(1, (x + 1) / 6, (W - x) / 3)                          # у внутреннего угла линия тает
        art[UP - 1, x] = min(line, 1) * edge
        if line > 1 and x > 5:
            art[UP - 2, x] = (line - 1) * edge
    for root, sign, lashes in ((UP - 1, -1, upper), (UP, 1, lower)):
        for x, length, lean in lashes:
            last = round(x)
            for step in range(int(np.ceil(length))):
                y, across = root + sign * step, round(x + lean * (step / max(length, 1)) ** 1.4 * length)
                ink = min(1, length - step) * (1 if step < length * 0.6 else 0.75)
                # Наклонную ресницу ведём ступенькой, а не через угол: иначе она рябит шахматкой.
                for column in range(min(last, across), max(last, across) + 1):
                    if 0 <= y < UP + DOWN and 0 <= column < W and (y < UP) == (root < UP):
                        art[y, column] = max(art[y, column], ink)
                last = across
    return art


def fan(count, start, end, short, long, power=1.0, lean=(-0.15, 0.75), every=lambda k: 1.0):
    """Веер: от внутреннего угла к внешнему ресницы длиннее и сильнее наклонены."""
    t = np.linspace(0, 1, count)
    return [(start + (end - start) * a, (short + (long - short) * a ** power) * every(k), lean[0] + (lean[1] - lean[0]) * a) for k, a in enumerate(t)]


def tufts(places, long, spread):
    """Пучки: у каждого общий корень, кончики расходятся."""
    return [(x + d * 0.6, (long if d == 0 else long * 0.7) * (0.75 + 0.35 * x / W), d * spread + 0.45 * x / W) for x in places for d in (-1, 0, 1)]


KINDS = [
    ("едва заметные", kind(0.38, [])),
    ("редкие короткие", kind(0.62, fan(6, 5, 28, 2, 3))),
    ("короткие", kind(1.0, fan(10, 4, 29, 2, 3.4))),
    ("обычные", kind(1.3, fan(9, 4, 28, 2.4, 5, 1.0), fan(5, 10, 27, 1.2, 2.2))),
    ("пучками", kind(1.3, tufts([6, 12, 18, 24, 28.5], 5.2, 0.55), tufts([13, 24], 2.2, 0.6))),
    ("к внешнему углу", kind(1.7, fan(8, 8, 28, 1.4, 7.5, 1.8, (0.0, 0.62)), fan(3, 22, 28, 1.4, 2.6, 1, (0.2, 0.5)))),
    ("длинные", kind(1.3, fan(9, 4, 28, 4.0, 8.2, 0.8, (-0.2, 0.6)), fan(6, 9, 28, 1.4, 2.6))),
    ("густые", kind(2.0, fan(13, 3, 29, 3, 5.4, 0.8, (-0.1, 0.45)), fan(9, 8, 29, 1.3, 2.4))),
    ("густые длинные", kind(2.0, fan(13, 3, 29, 4.4, 9.0, 0.8, (-0.1, 0.5), every=lambda k: 1 if k % 2 else 0.72), fan(9, 8, 29, 1.6, 3.2, every=lambda k: 1 if k % 2 else 0.7))),
    ("кукольные", kind(2.0, tufts([5, 10.5, 16, 21.5, 27], 8.6, 0.34) + fan(9, 4, 28, 2.6, 3.6, 1, (0, 0.2)), tufts([9, 15, 21, 27], 3.6, 0.5))),
]


def main():
    sheet = np.zeros((UP + DOWN, W * len(KINDS), 4), np.uint8)
    for k, (_, art) in enumerate(KINDS):
        sheet[:, k * W:(k + 1) * W, 3] = np.round(np.clip(art, 0, 1) * 255)
    path = Path(__file__).resolve().parents[2] / "данные/ресницы.png"
    if path.exists():
        raise SystemExit(f"{path} уже есть. Чтобы не затереть правки, сначала убери файл сам.")
    Image.fromarray(sheet).save(path, optimize=True)
    print(path, path.stat().st_size, "байт")


main()

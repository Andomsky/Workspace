"""Лицо против живых: 23 расстояния на нашей голове рядом со средними по обмерам.

python3 расчёты/лицо/линейка.py [народ: european, african, asian]

Живые: приложение к Gugliotta, Marcolin и др., 2026, таблицы S1–S138, в основном европейцы 18–40 лет. Взяты прямые замеры и трёхмерная
съёмка, среднее взвешено по числу людей. Плоские фотографии не брали: на них уши и щёки ближе к краю, чем на самом деле.
Здесь же место козелка и высота глаз: таких расстояний от уха MakeHuman не соблюдал, и уши стояли на сантиметр выше живых.
"""
import sys

import numpy as np
from scipy.optimize import least_squares

from общее import SEXES, Head, heads

# Мера: между какими точками, среднее и обычное отклонение у женщин и у мужчин, мм. «x2» это расстояние между двумя сторонами.
# n переносица, prn кончик носа, sn основание, sto линия рта, sl складка под губой, pg подбородок, gn его низ, ex и en уголки глаза,
# ch уголок рта, al крыло носа, zy скула, t выемка над козелком, g надпереносье.
NORMS = {
    "n-sn": ((51.9, 3.4), (55.0, 3.9)), "n-gn": ((113.7, 5.5), (123.0, 6.5)), "sn-gn": ((63.5, 4.5), (69.5, 5.3)),
    "n-sto": ((71.4, 3.5), (76.7, 4.1)), "sn-sto": ((20.1, 2.2), (22.0, 2.4)), "sto-gn": ((43.4, 3.1), (49.3, 4.8)),
    "sto-sl": ((17.8, 3.5), (19.3, 2.5)), "sl-gn": ((27.0, 2.5), (33.1, 3.0)), "n-prn": ((45.9, 3.4), (50.2, 3.8)),
    "sn-prn": ((19.7, 1.8), (20.5, 2.2)), "g-sn": ((58.2, 4.4), (60.5, 4.9)), "x2-ex": ((89.3, 4.0), (93.2, 4.0)),
    "x2-en": ((30.8, 2.4), (31.9, 2.8)), "x2-ch": ((48.1, 3.2), (51.7, 3.8)), "x2-al": ((32.2, 2.4), (35.6, 2.6)),
    "x2-zy": ((128.4, 5.3), (135.1, 6.0)), "x2-t": ((136.7, 4.9), (146.9, 5.6)), "t-n": ((116.6, 4.4), (126.5, 4.9)),
    "t-sn": ((120.8, 4.5), (132.4, 4.8)), "t-gn": ((136.3, 6.0), (149.7, 5.9)), "t-g": ((119.3, 4.9), (129.3, 5.8)),
    "ex-t": ((78.5, 3.6), (85.0, 3.2)), "ch-t": ((103.8, 4.8), (114.1, 4.9)), "en-gn": ((99.6, 5.1), (109.8, 6.3)),
    "ex-g": ((48.9, 2.8), (52.2, 2.8)),
}
# Угол челюсти: до уголка глаза и до подбородка, мм. Полуширина с мягкими тканями (NIOSH) за вычетом полноты.
JAW = {"female": (50.0, 92.7, 81.5), "male": (56.0, 103.8, 86.7)}


def landmarks(head):
    """Точки антропологов на нашей голове."""
    s, p = head.spots(), head.p
    names = dict(n="root", prn="tip", sn="base", sto="line", sl="fold", pg="chin", gn="low", ch="mouth", al="wing", en="inner", ex="outer")
    out = {k: s[v] for k, v in names.items()} | dict(t=s["tragus"] + [0, 5.5, 0], g=head.brow_line(8))
    side = np.flatnonzero((head.ears < 0.05) & (np.abs(p[:, 1]) < 14) & (p[:, 2] > 12) & (p[:, 0] > 0))
    side = side[side < 13380]
    return out | dict(zy=p[side[np.argmax(p[side, 0])]])


def gonion(head):
    """Где у этой головы должен быть угол челюсти."""
    wide, eye, chin = JAW[head.sex]
    p = landmarks(head)
    far = lambda v: [np.linalg.norm([wide, *v] - p["ex"]) - eye, np.linalg.norm([wide, *v] - p["gn"]) - chin]
    return np.array([wide, *least_squares(far, [-55, 10]).x])


def measured(code, p):
    a, b = code.split("-")
    return 2 * p[b][0] if a == "x2" else float(np.linalg.norm(p[a] - p[b]))


if __name__ == "__main__":
    kind = sys.argv[1] if len(sys.argv) > 1 else "european"
    made = heads()
    for k, sex in enumerate(SEXES):
        p = landmarks(Head(made, sex, kind))
        rows = [((measured(c, p) - n[k][0]) / n[k][1], c, measured(c, p), *n[k]) for c, n in NORMS.items()]
        print(f"{sex} {kind}: средний промах {np.mean([abs(r[0]) for r in rows]):.2f} обычного отклонения")
        for off, code, ours, mean, spread in sorted(rows, key=lambda r: -abs(r[0])):
            print(f"  {off:+.1f}  {code:7} наша {ours:6.1f}  живые {mean:6.1f} ± {spread}")

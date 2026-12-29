"""Как расходятся и связаны размеры тела у живых взрослых одного роста и веса. Пишет данные/обмеры.json для engine/src/tape.rs.

Запуск: python3 инструменты/обмеры.py мужчины.csv женщины.csv
Таблицы ANSUR II (4082 мужчины и 1986 женщин, все взрослые, открытые данные армии США) в репозиторий не кладём: только эти числа.
"""
import csv
import json
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
# Имена и порядок те же, что в engine/src/tape.rs.
MEASURES = {
    "плечи": lambda g: g("biacromialbreadth"), "дельты": lambda g: g("bideltoidbreadth"), "клетка ширина": lambda g: g("chestbreadth"), "клетка глубина": lambda g: g("chestdepth"),
    "талия ширина": lambda g: g("waistbreadth"), "талия глубина": lambda g: g("waistdepth"), "таз ширина": lambda g: g("hipbreadth"), "ягодицы глубина": lambda g: g("buttockdepth"),
    "шея обхват": lambda g: g("neckcircumference"), "бицепс обхват": lambda g: g("bicepscircumferenceflexed"), "предплечье обхват": lambda g: g("forearmcircumferenceflexed"),
    "бедро обхват": lambda g: g("thighcircumference"), "икра обхват": lambda g: g("calfcircumference"), "плечевая кость": lambda g: g("acromionradialelength"),
    "предплечье": lambda g: g("radialestylionlength"), "кисть": lambda g: g("handlength"), "стопа": lambda g: g("footlength"), "нога": lambda g: g("crotchheight"),
    "поясница": lambda g: g("tenthribheight") - g("iliocristaleheight"), "клетка высота": lambda g: g("suprasternaleheight") - g("tenthribheight"),
    "скат плеч": lambda g: g("cervicaleheight") - g("acromialheight"), "сосок над полом": lambda g: g("chestheight"),
}


def living(path):
    rows = list(csv.DictReader(open(path, encoding="latin-1")))
    g = lambda c: np.array([float(r[c]) for r in rows])
    tall, kg = g("stature"), g("weightkg") / 10
    mass = kg / (tall / 1000) ** 2
    usual = np.c_[np.ones(len(tall)), tall, mass, mass * mass]
    rest = np.stack([v - usual @ np.linalg.lstsq(usual, v, rcond=None)[0] for v in (f(g) for f in MEASURES.values())], 1)
    spread = rest.std(0)
    z = rest / spread
    inverse = np.linalg.inv(np.corrcoef(z.T))
    far = np.sqrt(np.einsum("ij,jk,ik->i", z, inverse, z))
    return dict(spread=[round(float(s), 2) for s in spread], inverse=[[round(float(v), 4) for v in row] for row in inverse],
                far=[round(float(v), 2) for v in (*np.percentile(far, [50, 99, 99.9]), far.max())])


if __name__ == "__main__":
    out = dict(names=list(MEASURES), male=living(sys.argv[1]), female=living(sys.argv[2]))
    (ROOT / "данные/обмеры.json").write_text(json.dumps(out, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    for who in ("male", "female"):
        print(who, "далеко от среднего: половина, 99%, 99,9%, дальше всех", out[who]["far"])

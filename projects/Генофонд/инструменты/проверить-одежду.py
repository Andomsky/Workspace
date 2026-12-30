"""Проверяет, не видно ли тело сквозь одежду: стоя, в шаге и в прыжке, с разных сторон и снизу под подол, у стройных,
толстых, сутулых и детей. Кожу делаем белой, ткань синей. Прорыв это пятнышко кожи вдали от головы и кистей,
со всех сторон окружённое тканью. Пятнышко на фоне почти всегда кончик пальца из-за подола: о нём пишем отдельно.

Запуск: cargo build --release -p genofond-engine --example snapshot && python3 инструменты/проверить-одежду.py [лист.png]
"""
import sys

import numpy as np
from scipy import ndimage

from картинки import person, picture

PEOPLE = [("female", 50, 100, {}), ("male", 72, 80, dict(belly=85)), ("male", 27, 95, {}), ("female", 25, 80, {}), ("male", 30, 40, {}), ("female", 27, 50, {}),
          ("male", 85, 30, dict(stoop=90)), ("female", 75, 90, {}), ("male", 8, 50, {}), ("male", 45, 75, dict(belly=65)), ("female", 62, 65, dict(belly=70)), ("male", 18, 20, {}),
          # Другие народы: у них своя ширина таза и ног. Без них проверка не увидела кожу между ног у полной азиатки (30.12).
          ("female", 35, 92, dict(folk=1)), ("male", 45, 98, dict(folk=1)), ("female", 40, 88, dict(folk=0)), ("male", 33, 60, dict(folk=0))]
MOVES = [("", 0), ("walk", 1.39), ("walk", 1.94), ("hop", 0.27), ("hop", 0.95)]
TURNS = (0, 60, 180, 90, -45, 30, 150)
BELOW = dict(pitch=-22, zoom=2.8, lift=-6)                       # снизу под подол: так владелец нашёл кожу между ног
W, H = 300, 420

shots, names = [], []
for sex, age, weight, more in PEOPLE:
    folk = more.pop("folk", 2)
    for activity, time in MOVES:
        someone = person(sex, age, folk, weight=weight, vitiligo=100, body_hair=0, **more) | {"clothes": [[20, 30, 60]] * 3}
        for where, look in (("", {}), (", снизу", BELOW)):
            yaw = TURNS[len(shots) % len(TURNS)]
            shots.append({"person": someone, "view": "body", "yaw": yaw, "activity": activity, "time": time, **look})
            names.append(f"{'женщина' if sex == 'female' else 'мужчина'} {age} лет, вес {weight}, {activity or 'стоит'} {time} с, поворот {yaw}{where}")
sheet = picture(shots, 10, (W, H))
if len(sys.argv) > 1:
    sheet.save(sys.argv[1])
pixels, found, fingers = np.asarray(sheet.convert("RGB")).astype(int), 0, 0
for i, name in enumerate(names):
    x, y = i % 10 * W, i // 10 * H
    cell = pixels[y:y + H, x:x + W]
    red, green, blue = cell[..., 0], cell[..., 1], cell[..., 2]
    warm = red > blue + 8
    skin, trim = warm & (blue > 105) & (red - green > green - blue), warm & (red - green <= green - blue)     # кайма желтее кожи
    spots, count = ndimage.label(skin, structure=np.ones((3, 3)))
    area = ndimage.sum(skin, spots, range(1, count + 1))
    # Пальцы и край шеи бывают отдельными пятнышками, но рядом с ними вся кисть, голова или манжета.
    whole = ndimage.binary_dilation(np.isin(spots, np.flatnonzero(area > 60) + 1), iterations=9)
    edges, kinds = ndimage.label(trim, structure=np.ones((3, 3)))
    small = np.flatnonzero(ndimage.sum(trim, edges, range(1, kinds + 1)) < 120) + 1
    whole |= ndimage.binary_dilation(np.isin(edges, small), iterations=5)
    behind = ~skin & ~trim & (red > 0.5 * blue)                 # фон серый, ткань тёмно-синяя
    for k in range(count):
        spot = spots == k + 1
        if not 3 < area[k] <= 60 or (whole & spot).any():
            continue
        around = ndimage.binary_dilation(np.pad(spot, 4), iterations=3) & ~np.pad(spot, 4)
        if np.pad(behind, 4, constant_values=True)[around].mean() > 0.15:
            fingers += 1
            continue
        y0, x0 = (int(v) for v in ndimage.center_of_mass(spot))
        found += int(area[k])
        print(f"{name}: {int(area[k])} точек у ({x0}, {y0})")
print(f"Кадров {len(shots)}, точек кожи сквозь одежду: {found}, пальцев на фоне: {fingers}")

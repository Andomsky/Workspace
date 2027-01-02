"""Свод черепа живых людей: снимает таблицу VAULT для инструменты/модель/living_head.py с двух средних голов по томографии.

python3 расчёты/лицо/свод.py
"""
import gzip
import struct
import warnings

import numpy as np
from scipy.interpolate import RegularGridInterpolator
from scipy.ndimage import gaussian_filter, map_coordinates

from общее import SCANS, fetched, living_head

# Козелковая выемка на ICBM152 (мм MNI) и наклон головы: при нём переносица выше выемки на столько же, на сколько у живых
# по расстояниям от уха (линейка.py).
NOTCH, TILT = np.array([0.0, -21.0, -50.0]), np.radians(10.5)
# fsaverage живёт в MNI305. Перевод в MNI152 из документации FreeSurfer.
TO_152 = np.array([[0.9975, -0.0073, 0.0176, -0.0429], [0.0146, 1.0009, -0.0024, 1.5496], [-0.0130, -0.0093, 0.9971, 1.1840], [0, 0, 0, 1]])
TO_305 = np.linalg.inv(TO_152)[:3]


def scan(url):
    """Снимок NIfTI: яркость и место нулевой клетки. Оси приведены к «вправо, вперёд, вверх», клетка миллиметр."""
    raw = gzip.decompress(fetched(url).read_bytes())
    e = "<" if struct.unpack("<i", raw[:4])[0] == 348 else ">"
    shape, kind = struct.unpack(e + "8h", raw[40:56])[1:4], struct.unpack(e + "h", raw[70:72])[0]
    start = int(struct.unpack(e + "f", raw[108:112])[0])
    place = np.array([struct.unpack(e + "4f", raw[280 + 16 * k: 296 + 16 * k]) for k in range(3)])
    data = np.frombuffer(raw[start:], {2: "u1", 4: e + "i2", 8: e + "i4", 16: e + "f4", 512: e + "u2"}[kind], count=int(np.prod(shape)))
    order = [int(np.abs(place[k, :3]).argmax()) for k in range(3)]
    out, zero = data.reshape(shape, order="F").astype(np.float32).transpose(order), place[:, 3].copy()
    for k in range(3):
        if place[k, order[k]] < 0:
            out, zero[k] = np.flip(out, k), zero[k] + place[k, order[k]] * (out.shape[k] - 1)
    return gaussian_filter(out, 0.7), zero


def rays(image, zero, bright, home):
    """Расстояние до кожи по лучам из середины мозговой коробки. Кожа: самый наружный яркий слой, край на половине его яркости."""
    r = np.arange(45, 150, 0.5)
    out = np.full((len(ELEVATION), len(TURN)), np.nan)
    for i, up in enumerate(np.radians(ELEVATION)):
        for j, turn in enumerate(np.radians(TURN)):
            both = []
            for side in (1, -1):
                x, y, z = living_head.MIDDLE[:, None] + r * np.array([[side * np.cos(up) * np.sin(turn)], [np.sin(up)], [np.cos(up) * np.cos(turn)]])
                at = NOTCH[:, None] + np.stack([x, z * np.cos(TILT) + y * np.sin(TILT), y * np.cos(TILT) - z * np.sin(TILT)])
                cell = home[:, :3] @ at + home[:, 3:] - zero[:, None]
                line = map_coordinates(image, cell, order=1)
                line[~((cell >= 0) & (cell <= np.array(image.shape)[:, None] - 1)).all(0)] = np.nan
                both.append(line)
            line = np.nanmean(both, 0)
            ok = np.isfinite(line)
            if ok.sum() < 60:
                continue
            last, line = np.flatnonzero(ok)[-1], np.where(ok, line, 0)
            over = np.flatnonzero(line > bright)
            if len(over) == 0 or over[-1] > last - 5:
                continue
            skin = line[max(over[-1] - 16, 0): over[-1] + 1].max()
            air = min(np.median(line[max(last - 10, 0): last + 1]), 0.4 * skin)
            out[i, j] = r[np.flatnonzero(line > (air + skin) / 2)[-1]]
    return out


def filled(table, soft=0.6):
    """Дыры закрываем соседями, шум сглаживаем."""
    ok, out = np.isfinite(table), table.copy()
    for wide in (0.7, 1.2, 2, 4, 8):
        weight = gaussian_filter(ok.astype(float), wide, mode="nearest")
        value = gaussian_filter(np.where(ok, table, 0), wide, mode="nearest") / np.maximum(weight, 1e-9)
        hole = ~np.isfinite(out) & (weight > 0.02)
        out[hole] = value[hole]
    return gaussian_filter(out, soft, mode="nearest")


ELEVATION, TURN = np.arange(-60, 91, 5.0), np.arange(0, 181, 5.0)

if __name__ == "__main__":
    warnings.filterwarnings("ignore")
    one = scan(SCANS + "tpl-MNI152NLin2009cAsym/tpl-MNI152NLin2009cAsym_res-01_T1w.nii.gz")
    two = scan(SCANS + "tpl-fsaverage/tpl-fsaverage_res-1_T1w.nii.gz")
    first, second = rays(*one, 16000, np.eye(3, 4)), rays(*two, 45, TO_305)
    # Уши и лицо сюда не входят: ухо торчит, а щёки лёжа стекают назад.
    ear = (np.abs(TURN[None] - 97) < 22) & (ELEVATION[:, None] <= -5) & (ELEVATION[:, None] >= -45)
    front = (TURN[None] < 75) & (ELEVATION[:, None] < -15)
    for table in (first, second):
        table[ear | front | (ELEVATION[:, None] < -50)] = np.nan
    print(f"две головы расходятся на {np.nanmedian(np.abs(first - second)):.1f} мм, на 95% свода не больше {np.nanpercentile(np.abs(first - second), 95):.1f}")
    whole = RegularGridInterpolator((ELEVATION, TURN), filled(np.nanmean([first, second], 0)))
    up, round_ = np.meshgrid(living_head.RISE, living_head.TURN, indexing="ij")
    table = np.round(whole((up, round_)) * 2) / 2
    print("VAULT = np.array([\n" + "\n".join("    [" + ", ".join(f"{v:g}" for v in row) + "]," for row in table) + "\n])")
    print("отличие от таблицы в living_head.py, мм:", np.abs(table - living_head.VAULT).max())

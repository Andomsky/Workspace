"""Проверяет, видны ли глазом 5 ступеней каждой врождённой черты.

Снимает каждую черту на значениях 0, 25, 50, 75, 100 и складывает снимки в листы. Решает глаз,
а не число: доля изменившихся точек нужна, чтобы найти ступени, которые почти совпали, и
сравнить одну и ту же черту до и после правки. У родинок она мала, хотя их видно сразу.

Запуск: cargo build --release -p genofond-engine --example snapshot && python3 инструменты/ступени.py папка
"""
import json
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
STEPS = [0, 25, 50, 75, 100]
SIZE = (260, 300)
# Что виднее сбоку, снимаем в профиль; что на теле, в полный рост.
SIDE = {"chin_forward": 80, "nose_bridge": 80, "nose_tip": 80, "ear_size": 60, "cheekbones": 35, "jaw_width": 0, "ear_out": 0}
LOOK = {"skin_tone": 74, "hair_dark": 55, "hair_red": 25, "eye_dark": 35}


def main_traits():
    text = (ROOT / "core/src/sliders.rs").read_text(encoding="utf-8")
    return re.findall(r'^    \w+ "(\w+)" (\w+) Main \w+ \d+ "([^"]+)"', text, re.M)


def shoot(folder, key, group, hair):
    view = "body" if group == "Body" and key != "neck_length" else "bust" if key == "neck_length" else "face"
    shots = [{"person": {"sex": sex, "age": 28, "hairstyle": hair, "moustache": "none", "values": {**LOOK, key: step}}, "view": view, "yaw": SIDE.get(key, 20)}
             for sex in ("female", "male") for step in STEPS]
    sheet, picture = folder / f"{key}.json", folder / f"{key}.png"
    sheet.write_text(json.dumps({"columns": 5, "size": SIZE, "shots": shots}))
    subprocess.run([ROOT / "target/release/examples/snapshot", sheet, picture], check=True, capture_output=True)
    sheet.unlink()
    return np.asarray(Image.open(picture).convert("RGB"), dtype=float)


def main():
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    traits = main_traits()
    with ThreadPoolExecutor(3) as pool:
        sheets = list(pool.map(lambda t: shoot(folder, t[0], t[1], "buzz"), traits))
    font = ImageFont.truetype(str(ROOT / "editor/fonts/GolosText-600.ttf"), 20)
    rows = []
    for (key, _, name), sheet in zip(traits, sheets):
        cells = [[sheet[r * SIZE[1]:(r + 1) * SIZE[1], c * SIZE[0]:(c + 1) * SIZE[0]] for c in range(5)] for r in range(2)]
        back = np.median(sheet[:, :8].reshape(-1, 3), axis=0)
        share = []
        for r in cells:
            body = np.mean([np.abs(c - back).max(2) > 60 for c in r])
            share.append([np.mean(np.abs(a - b).max(2) > 14) / body * 100 for a, b in zip(r, r[1:])])
        rows.append((min(map(min, share)), key, name, share, sheet))
    for worst, key, name, share, _ in sorted(rows, key=lambda r: r[0]):
        print(f"{worst:5.1f}%  {key:16}{name:24}" + "   ".join(" ".join(f"{v:5.1f}" for v in s) for s in share))
    # Листы для глаз: по 10 черт, у чётных женщина, у нечётных мужчина.
    for n in range(0, len(rows), 10):
        part = rows[n:n + 10]
        out = Image.new("RGB", (SIZE[0] * 10, SIZE[1] * 5))
        for i, (_, _, name, _, sheet) in enumerate(part):
            strip = Image.fromarray(sheet[(i % 2) * SIZE[1]:(i % 2 + 1) * SIZE[1]].astype("uint8"))
            at = (i % 2 * SIZE[0] * 5, i // 2 * SIZE[1])
            out.paste(strip, at)
            ImageDraw.Draw(out).text((at[0] + 10, at[1] + 8), name, font=font, fill="white")
        out.save(folder / f"ступени-{n // 10 + 1}.png")


if __name__ == "__main__":
    main()

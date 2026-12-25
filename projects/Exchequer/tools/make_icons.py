"""Готовит графику приложения из исходников владельца.

    python3 tools/make_icons.py <лист_иконок.png> <монета.png>

1. Режет лист 10 x 6 на 60 иконок с прозрачностью: res/drawable-nodpi/cat_*.webp
   и делает к каждой маску окантовки для стиля «Кольцо»: cat_*_edge.webp.
2. Вырезает монету с тёмного фона и собирает слои значка приложения
   (золотая монета и одноцветный слой).
3. Запасные значки, которые владелец просил сохранить на будущее, кладёт
   в «документы/значки»: готовые картинки 512 px и сами монеты без фона.

Исходные картинки в репозиторий не положены: они тяжёлые.
"""
import sys
from collections import deque
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
RES = ROOT / "app/src/main/res"
NODPI = RES / "drawable-nodpi"
PREVIEW = ROOT / "документы/значки"

NAMES = """bank wallet coins cards money_bag growth pie receipt calendar bell
house building keys bulb water wifi shield car bus plane
cart shopping_bag basket cutlery coffee dish wine drink_cup cake dumbbell
dress shoe perfume watch ring lotus books graduation first_aid pills
plant armchair paint_roller repair gamepad headphones clapper music camera gift
heart people baby paw sprout globe palm cocktail beach piggy""".split()

EDGE_PX = 3.4  # толщина окантовки на холсте иконки 141 px
LUMA = np.array([0.299, 0.587, 0.114])


def runs(values, min_gap):
    """Непрерывные отрезки True, разделённые промежутками не меньше min_gap."""
    found, start, end, gap = [], None, 0, 0
    for i, on in enumerate(values):
        if on:
            start = i if start is None else start
            end, gap = i, 0
        elif start is not None:
            gap += 1
            if gap >= min_gap:
                found.append((start, end))
                start = None
    if start is not None:
        found.append((start, end))
    return found


def slice_sheet(path):
    sheet = Image.open(path).convert("RGBA")
    mask = np.array(sheet)[..., 3] > 24
    boxes = []
    for y0, y1 in (r for r in runs(mask.sum(1) > 2, 8) if r[1] - r[0] > 40):
        row = mask[y0:y1 + 1]
        for x0, x1 in (c for c in runs(row.any(0), 14) if c[1] - c[0] > 20):
            ys = np.where(row[:, x0:x1 + 1].any(1))[0]
            boxes.append((x0, y0 + ys[0], x1 + 1, y0 + ys[-1] + 1))
    if len(boxes) != len(NAMES):
        raise SystemExit(f"На листе найдено {len(boxes)} иконок, ожидалось {len(NAMES)}")
    side = max(max(b[2] - b[0], b[3] - b[1]) for b in boxes) + 8
    icons = {}
    for name, box in zip(NAMES, boxes):
        part = sheet.crop(box)
        canvas = Image.new("RGBA", (side, side), (0, 0, 0, 0))
        canvas.paste(part, ((side - part.width) // 2, (side - part.height) // 2))
        pixels = np.array(canvas)
        pixels[pixels[..., 3] < 10] = 0
        icons[name] = Image.fromarray(pixels)
    return icons


def edge_mask(icon):
    """Белый силуэт иконки, расширенный на толщину окантовки: красится в приложении."""
    k = 3
    alpha = icon.resize((icon.width * k, icon.height * k), Image.LANCZOS).split()[3]
    for _ in range(int(EDGE_PX * k) // 2):
        alpha = alpha.filter(ImageFilter.MaxFilter(5))
    alpha = alpha.filter(ImageFilter.GaussianBlur(k * 0.5)).resize(icon.size, Image.LANCZOS)
    out = Image.new("RGBA", icon.size, (255, 255, 255, 0))
    out.putalpha(alpha)
    return out


def cut_coin(path):
    image = Image.open(path).convert("RGB")
    a = np.array(image).astype(int)
    gold = (a[..., 0] - a[..., 2]) > 34  # фон серый, у золота красный намного больше синего
    h, w = gold.shape
    outside = np.zeros((h, w), bool)
    queue = deque()
    for y, x in [(y, x) for y in range(h) for x in (0, w - 1)] + [(y, x) for x in range(w) for y in (0, h - 1)]:
        if not gold[y, x] and not outside[y, x]:
            outside[y, x] = True
            queue.append((y, x))
    while queue:
        y, x = queue.popleft()
        for ny, nx in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
            if 0 <= ny < h and 0 <= nx < w and not gold[ny, nx] and not outside[ny, nx]:
                outside[ny, nx] = True
                queue.append((ny, nx))
    solid = Image.fromarray((~outside * 255).astype("uint8")).filter(ImageFilter.MedianFilter(5))
    box = solid.getbbox()
    alpha = solid.filter(ImageFilter.MinFilter(3)).filter(ImageFilter.GaussianBlur(0.8))
    coin = image.convert("RGBA")
    coin.putalpha(alpha)
    return coin.crop((box[0] - 2, box[1] - 2, box[2] + 2, box[3] + 2))


def to_icon_tones(coin, icons):
    """Перекрашивает монету в палитру набора: цвет по яркости берётся из самих иконок."""
    px = np.concatenate([(a := np.array(i))[a[..., 3] > 245][:, :3][::7] for i in icons.values()]).astype(float)
    lum = px @ LUMA
    xs, ys = [], []
    for v in range(40, 250, 6):
        near = (lum >= v) & (lum < v + 6)
        if near.sum() > 60:
            xs.append(v + 3)
            ys.append(np.median(px[near], 0))
    lut = np.stack([np.interp(np.arange(257), xs, np.array(ys)[:, k]) for k in range(3)], 1)
    a = np.array(coin).astype(float)
    coin_lum = a[..., :3] @ LUMA
    lo, hi = np.percentile(coin_lum[a[..., 3] > 250], [1, 99.5])
    v = 62 + 170 * np.clip((coin_lum - lo) / (hi - lo), 0, 1) ** 0.86
    i = np.floor(v).astype(int)
    f = (v - i)[..., None]
    a[..., :3] = lut[i] * (1 - f) + lut[i + 1] * f
    return Image.fromarray(a.clip(0, 255).astype("uint8"))


def launcher_layer(coin, size=432):
    """Слой 108dp: видимая часть 72dp, монета занимает 78 % её высоты, под ней мягкая тень."""
    height = int(size * 72 / 108 * 0.78)
    c = coin.resize((round(coin.width * height / coin.height), height), Image.LANCZOS)
    x, y = (size - c.width) // 2, (size - height) // 2
    layer = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    shade = Image.new("RGBA", c.size, (0, 0, 0, 0))
    shade.putalpha(c.split()[3].point(lambda v: int(v * 0.42)))
    layer.paste(shade, (x + size // 125, y + size // 50))
    layer = layer.filter(ImageFilter.GaussianBlur(size * 0.0147))
    layer.alpha_composite(c, (x, y))
    return layer


def mono_layer(coin, size=432):
    """Одноцветный слой для тематических значков Android 13+: яркость переходит в прозрачность."""
    a = np.array(coin).astype(float)
    lum = a[..., :3] @ LUMA
    lo, hi = np.percentile(lum[a[..., 3] > 250], [3, 97])
    a[..., 3] *= 0.22 + 0.78 * np.clip((lum - lo) / (hi - lo), 0, 1)
    a[..., :3] = 255
    c = Image.fromarray(a.astype("uint8"))
    height = int(size * 72 / 108 * 0.78)
    c = c.resize((round(c.width * height / c.height), height), Image.LANCZOS)
    layer = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    layer.paste(c, ((size - c.width) // 2, (size - height) // 2))
    return layer


def background(kind, size):
    y, x = np.mgrid[0:size, 0:size]
    if kind == "malachite":
        # Как в res/drawable/launcher_cloth.xml: до половины радиуса ровный цвет, дальше мягко темнее.
        t, c1, c2 = np.clip(np.hypot(x - size * .5, y - size * .38) / (size * .861) * 2 - 1, 0, 1), (31, 74, 57), (19, 44, 34)
    elif kind == "cloth":
        t, c1, c2 = np.clip(np.hypot(x - size * .5, y - size * .38) / (size * .78), 0, 1), (48, 104, 80), (20, 52, 40)
    else:
        t, c1, c2 = y / (size - 1), (92, 124, 104), (58, 84, 72)
    t = t[..., None]
    return Image.fromarray((np.array(c1) * (1 - t) + np.array(c2) * t).astype("uint8")).convert("RGBA")


def preview(layer, kind, size=512):
    visible = layer.crop([round(layer.width * k / 108) for k in (18, 18, 90, 90)]).resize((size, size), Image.LANCZOS)
    icon = background(kind, size)
    icon.alpha_composite(visible)
    mask = Image.new("L", (size * 4, size * 4), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size * 4 - 1, size * 4 - 1), size, fill=255)
    icon.putalpha(mask.resize((size, size), Image.LANCZOS))
    return icon


def main(sheet, coin_path):
    NODPI.mkdir(parents=True, exist_ok=True)
    PREVIEW.mkdir(parents=True, exist_ok=True)
    icons = slice_sheet(sheet)
    for name, icon in icons.items():
        icon.save(NODPI / f"cat_{name}.webp", lossless=True, method=6)
        edge_mask(icon).save(NODPI / f"cat_{name}_edge.webp", lossless=True, method=6)
    gold = cut_coin(coin_path)
    beige = to_icon_tones(gold, icons)
    launcher_layer(gold).save(NODPI / "launcher_coin.webp", quality=95, method=6)
    for name, coin in (("золотая", gold), ("бежевая", beige)):
        coin.save(PREVIEW / f"монета-{name}.webp", quality=95, method=6)
    mono_layer(gold).save(NODPI / "launcher_coin_mono.webp", quality=95, method=6)
    big_gold, big_beige = launcher_layer(gold, 1200), launcher_layer(beige, 1200)
    for file, layer, kind in (("основной-сукно-золотая", big_gold, "malachite"), ("запасной-сукно-бежевая", big_beige, "cloth"), ("запасной-зелёный-бежевая", big_beige, "green")):
        preview(layer, kind).save(PREVIEW / f"{file}.png", optimize=True)
    total = sum(f.stat().st_size for f in NODPI.glob("*.webp"))
    print(f"Иконок: {len(icons)}, графика в приложении: {total // 1024} КБ")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])

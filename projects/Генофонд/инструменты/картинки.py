"""Снимает картинки к ДИАЛОГ.md и другим документам: так они не устаревают после правок вида.

Запуск: cargo build --release -p genofond-engine --example snapshot && python3 инструменты/картинки.py [имя ...]
Без имени снимает все. Старую картинку просто заменяет: нынешний вид пометка OUTDATE не нужна,
а «случайные-люди-было» лежит как память и здесь не снимается.
"""
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
AFRICAN = dict(skin_tone=20, hair_dark=95, eye_dark=92, hair_curl=88)
ASIAN = dict(skin_tone=70, hair_dark=95, eye_dark=90, hair_curl=5)
EUROPEAN = dict(skin_tone=80, hair_dark=58, eye_dark=28, hair_red=18, hair_curl=12)
LOOKS = {0: AFRICAN, 1: ASIAN, 2: EUROPEAN}
rust = lambda name: (ROOT / "core/src" / name).read_text(encoding="utf-8")


def person(sex="female", age=27, people=2, hair="bald", beard="none", weight=50, muscle=50, bases=None, **values):
    ancestry = people if isinstance(people, tuple) else tuple(float(k == people) for k in range(3))
    look = LOOKS[people] if isinstance(people, int) else {}
    return {"sex": sex, "age": age, "ancestry": ancestry, "hairstyle": hair, "beard": beard, "weight": weight, "muscle": muscle,
            "bases": bases or {}, "values": {**look, **values}}


def catalogue(text, name):
    """Список пар («id», «Название») из исходника на Rust."""
    return re.findall(r'\("(\w+)", "([^"]+)"\)', re.search(rf"const {name}[^=]*= \[(.*?)\n?\];", text, re.S)[1])


def words(text, name):
    return re.findall(r'"([^"]+)"', re.search(rf"const {name}[^=]*= \[(.*?)\];", text, re.S)[1])


def templates(part):
    """Готовые гены одной черты: название и ползунки."""
    ids = dict(re.findall(r'^    (\w+) "(\w+)" \w+ \w+', rust("sliders.rs"), re.M))
    found = re.findall(rf'gene\((?:Part::)?{part}, "([^"]+)", \w+, &\[(.*?)\]\)', rust("genes.rs"))
    return [(name, {ids[a]: float(b) for a, b in re.findall(r"\((?:Slider::)?(\w+), ([\d.]+)\)", spec)}) for name, spec in found]


def kind(k, count):
    """Ползунок, у которого вместо числа виды: середина нужного вида."""
    return (k + 0.5) / count * 100


def sheet(name, shots, columns, size, labels=()):
    with tempfile.TemporaryDirectory() as folder:
        task, picture = Path(folder) / "a.json", Path(folder) / "a.png"
        task.write_text(json.dumps({"columns": columns, "size": size, "shots": shots}))
        subprocess.run([ROOT / "target/release/examples/snapshot", task, picture], check=True, capture_output=True)
        out = Image.open(picture).convert("RGB")
    draw, font = ImageDraw.Draw(out), ImageFont.truetype(str(ROOT / "editor/fonts/GolosText-600.ttf"), 15)
    for i, text in enumerate(labels):
        if text:
            w = draw.textlength(text, font=font)
            x, y = (i % columns + 0.5) * size[0] - w / 2, (i // columns + 1) * size[1] - 26
            draw.rounded_rectangle([x - 7, y - 3, x + w + 7, y + 19], 5, fill=(25, 32, 38))
            draw.text((x, y), text, font=font, fill="white")
    path = ROOT / "картинки" / f"{name}.webp"
    out.save(path, quality=82, method=6)
    print(f"{path.name}: {out.width}×{out.height}, {path.stat().st_size // 1024} КБ")


def hairstyles():
    african, women = ("shortcurls", "shortafro", "afro", "puffs", "cornrows", "boxbraids", "locs"), ("pixie", "bob", "wav", "long", "half", "pony", "low", "highbun", "bun", "braid", "curl", "puffs", "afro")
    shots, names = [], []
    for k, (key, name) in enumerate(catalogue(rust("person.rs"), "HAIRSTYLES")[1:]):
        people = 0 if key in african else 1 if k % 3 == 1 else 2
        sex = "female" if any(w in key for w in women) and key not in ("shortafro", "backlong") else "male"
        colour = {} if people != 2 else dict(hair_dark=(58, 22, 40, 74)[k % 4], hair_red=(18, 8, 78, 30)[k % 4])
        shots.append({"person": person(sex, 27, people, key, **colour), "view": "bust" if k > 16 else "face", "yaw": 28 if k % 2 else -28, "zoom": 1.25 if k > 16 else 0.86, "lift": 2 if k > 16 else -0.8})
        names.append(name)
    sheet("причёски", shots, 9, (190, 220), names)


def beards():
    shots, names = [], []
    for k, (key, name) in enumerate(catalogue(rust("person.rs"), "BEARDS")[1:]):
        people = 1 if key in ("wisp", "pencil") else (2, 0, 2)[k % 3]
        shots.append({"person": person("male", 34, people, "crop" if people != 0 else "shortafro", key, beard_density=62), "yaw": 30, "zoom": 0.95, "lift": -4.5})
        names.append(name)
    sheet("бороды", shots, 6, (220, 290), names)


def lips():
    shots, names = [], []
    for k, (name, values) in enumerate(templates("Mouth") + [("обычные мужские", {})]):
        people = (2, 0, 1)[k % 3]
        shots.append({"person": person("male" if "муж" in name else "female", 25, people, **values), "zoom": 2.9, "lift": -5.8, "yaw": 12})
        names.append(name)
    sheet("губы", shots, 6, (230, 180), names)


def lashes():
    text, shots, names = rust("lashes.rs"), [], []
    for sex, of in (("female", words(text, "WOMEN")), ("male", words(text, "MEN"))):
        for k, name in enumerate(of):
            shots.append({"person": person(sex, 25, 2, lashes=kind(k, len(of))), "zoom": 3.4, "lift": 0.6, "yaw": 8})
            names.append(name + (", жен." if sex == "female" else ", муж."))
    for closed, name in ((0.55, "веки на полпути"), (1.0, "веки сомкнуты")):
        shots.append({"person": person("female", 25, 2, lashes=44), "zoom": 3.4, "lift": 0.6, "yaw": 8, "closed": closed})
        names.append(name)
    sheet("глаза-и-ресницы", shots, 6, (250, 170), names)


def marks():
    text, shots, names = rust("marks.rs"), [], []
    for k, name in enumerate(words(text, "MOLE_KINDS")):
        shots.append({"person": person("female", 28, 2, moles=55, mole_kind=kind(k, 6), mole_place=20 + 9 * k), "zoom": 1.45, "lift": -2.6})
        names.append("родинки: " + name.lower())
    for k, name in enumerate(words(text, "FRECKLE_KINDS")):
        shots.append({"person": person("female", 22, 2, hair_red=85, skin_tone=90, freckles=85, freckle_kind=kind(k, 6), mole_place=10 + k), "zoom": 1.45, "lift": -2.0})
        names.append("веснушки: " + name.lower())
    for k, name in enumerate(words(text, "VITILIGO_KINDS") + ["вся кожа"]):
        whole = name == "вся кожа"
        shots.append({"person": person("male" if k % 2 else "female", 30, 0, "buzz", vitiligo=100 if whole else (30, 5, 9, 32, 30)[k], vitiligo_kind=kind(min(k, 4), 5), vitiligo_place=12 + 7 * k), "yaw": 12, "zoom": 1.2, "lift": -1.5})
        names.append("витилиго: " + name.lower())
    sheet("отметины", shots, 6, (250, 250), names)


def belly():
    men = [("35 лет, 91 кг", 35, 66), ("40 лет, 112 кг", 40, 82), ("72 года, 105 кг", 72, 80), ("50 лет, 139 кг: ремня нет", 50, 100)]
    fat = dict(belly=88, sides=60, thighs=30, buttocks=30, limbs=40)
    shots = [{"person": person("male", age, 2, "crop", weight=w, **fat), "view": "body", "yaw": yaw, "zoom": 1.75, "lift": -3, "linen": linen} for yaw, linen in ((85, False), (25, False), (85, True)) for _, age, w in men]
    sheet("живот-и-ремень", shots, 4, (330, 330), [m[0] for m in men])


def fat_kinds():
    kinds = dict(templates("FatPlace"))
    shots, names = [], []
    for name in ("Равномерно", "Яблоко", "Пивной живот", "Груша", "Липедема", "Крупные ягодицы"):
        shots.append({"person": person("female", 32, 2, "bun", weight=76, **kinds[name]), "view": "body", "yaw": 60, "zoom": 1.02, "linen": True})
        names.append(name.lower())
    for name, age, yaw in (("Пивной живот", 30, 75), ("Пивной живот", 55, 75), ("Пивной живот", 75, 75), ("Яблоко", 30, 75), ("Яблоко", 70, 75), ("Яблоко", 70, 0)):
        shots.append({"person": person("male", age, 2, "crop", weight=80, **kinds[name]), "view": "body", "yaw": yaw, "zoom": 1.02})
        names.append(f"{name.lower()}, {age}")
    sheet("типы-полноты", shots, 6, (240, 330), names)


def aging():
    shots, names = [], []
    for sex, people, hair, values in (("male", 2, "side", dict(age_sag=70)), ("female", 1, "long", dict(age_wrinkle=60)), ("male", 0, "shortafro", dict(age_wrinkle=70, age_sag=60))):
        for age in (30, 50, 65, 80, 98):
            shots.append({"person": person(sex, age, people, hair, "short" if people == 0 and age > 40 else "none", graying=60, **values), "zoom": 0.92, "yaw": 15})
            names.append(f"{age} лет")
    sheet("старение", shots, 5, (270, 290), names)


def noses():
    nose = dict(nose_width=78, nose_bridge=36, nostrils=66, nose_tip_width=64)
    half = {k: (v + 50) / 2 for k, v in nose.items()}
    people = [("с кого снимаем нос", person("female", 27, 0, "shortafro", **nose)), ("кому даём", person("female", 27, 1, "bob")),
              ("с чужим носом", person("female", 27, 1, "bob", bases={"nose": (1, 0, 0)}, **nose)), ("нос посередине", person("female", 27, 1, "bob", bases={"nose": (0.5, 0.5, 0)}, **half))]
    sheet("пересадка-носа", [{"person": p, "yaw": yaw, "zoom": 1.05} for yaw in (0, 80) for _, p in people], 4, (320, 330), [n for n, _ in people])


def crowd():
    sheet("случайные-люди-стало", [{"random": 300 + i, "people": k, "zoom": 0.86, "lift": -0.8, "yaw": 12} for k in (2, 1, 0) for i in range(9)], 9, (175, 205))


ALL = {"причёски": hairstyles, "бороды": beards, "губы": lips, "глаза-и-ресницы": lashes, "отметины": marks, "живот-и-ремень": belly,
       "типы-полноты": fat_kinds, "старение": aging, "пересадка-носа": noses, "случайные-люди-стало": crowd}

if __name__ == "__main__":
    for name in sys.argv[1:] or ALL:
        ALL[name]()

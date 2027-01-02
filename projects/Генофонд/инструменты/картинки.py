"""Снимает картинки к ДИАЛОГ.md и другим документам: так они не устаревают после правок вида.

Запуск: cargo build --release -p genofond-engine --example snapshot && python3 инструменты/картинки.py [имя ...]
Без имени снимает все. Старую картинку просто заменяет: нынешний вид пометка OUTDATE не нужна,
а «случайные-люди-было» лежит как память и здесь не снимается.
"""
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

# Mesa хранит собранные шейдеры, а облако переезжает между процессорами, и чужие шейдеры роняют снимки (SIGILL). Поэтому у каждого
# процессора своя папка.
cpu = Path("/proc/cpuinfo")
if cpu.exists() and b"flags" in cpu.read_bytes():
    flags = hashlib.md5(cpu.read_bytes().split(b"flags")[1].split(b"\n")[0]).hexdigest()[:8]
    os.environ.setdefault("MESA_SHADER_CACHE_DIR", str(Path.home() / ".cache" / f"mesa-{flags}"))
ROOT = Path(__file__).resolve().parent.parent
AFRICAN = dict(skin_tone=20, hair_dark=95, eye_dark=92, hair_curl=88)
ASIAN = dict(skin_tone=70, hair_dark=95, eye_dark=90, hair_curl=5)
EUROPEAN = dict(skin_tone=80, hair_dark=58, eye_dark=28, hair_red=18, hair_curl=12)
LOOKS = {0: AFRICAN, 1: ASIAN, 2: EUROPEAN}
rust = lambda name: (ROOT / "core/src" / name).read_text(encoding="utf-8")


def person(sex="female", age=27, people=2, hair="bald", beard="none", weight=50, muscle=50, bases=None, moustache="none", unshaven=0, trimmed_brows=False, **values):
    ancestry = people if isinstance(people, tuple) else tuple(float(k == people) for k in range(3))
    look = LOOKS[people] if isinstance(people, int) else {}
    return {"sex": sex, "age": age, "ancestry": ancestry, "hairstyle": hair, "beard": beard, "moustache": moustache, "unshaven": unshaven, "trimmed_brows": trimmed_brows, "weight": weight, "muscle": muscle,
            "bases": bases or {}, "values": {**look, **values}}


def catalogue(name):
    """Причёски, бороды или усы из barber.rs: (имя, название, полка, чьё это: негроиды, монголоиды, европеоиды)."""
    text = re.search(rf"pub const {name}: [^=]*= \[(.*?)\n\];", rust("barber.rs"), re.S)[1]
    found = re.findall(r'\w+\("(\w+)", "([^"]+)", (\w+)(.*)', text)
    return [(id_, title, shelf, rest) for id_, title, shelf, rest in found]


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
    save(name, picture(shots, columns, size, labels))


def shelves(name, rows, columns, size):
    """Несколько листов друг под другом, у каждого заголовок. rows: (заголовок, снимки, подписи)."""
    parts = [(title, picture(shots, columns, size, labels)) for title, shots, labels in rows]
    font = ImageFont.truetype(str(ROOT / "editor/fonts/GolosText-600.ttf"), 24)
    out = Image.new("RGB", (columns * size[0], sum(p.height + 46 for _, p in parts)), (25, 32, 38))
    draw, y = ImageDraw.Draw(out), 0
    for title, part in parts:
        draw.text((12, y + 7), title, font=font, fill="white")
        out.paste(part, (0, y + 46))
        y += part.height + 46
    save(name, out)


def picture(shots, columns, size, labels=()):
    with tempfile.TemporaryDirectory() as folder:
        task, file = Path(folder) / "a.json", Path(folder) / "a.png"
        task.write_text(json.dumps({"columns": columns, "size": size, "shots": shots}))
        subprocess.run([ROOT / "target/release/examples/snapshot", task, file], check=True, capture_output=True)
        out = Image.open(file).convert("RGB")
    draw, font = ImageDraw.Draw(out), ImageFont.truetype(str(ROOT / "editor/fonts/GolosText-600.ttf"), 15)
    for i, text in enumerate(labels):
        if text:
            w = draw.textlength(text, font=font)
            x, y = (i % columns + 0.5) * size[0] - w / 2, (i // columns + 1) * size[1] - 26
            draw.rounded_rectangle([x - 7, y - 3, x + w + 7, y + 19], 5, fill=(25, 32, 38))
            draw.text((x, y), text, font=font, fill="white")
    # Пустые клетки последнего ряда красим под фон листа, а не чёрным.
    for i in range(len(shots), out.height // size[1] * columns):
        draw.rectangle([i % columns * size[0], i // columns * size[1], (i % columns + 1) * size[0], (i // columns + 1) * size[1]], fill=(25, 32, 38))
    return out


def save(name, out):
    path = ROOT / "картинки" / f"{name}.webp"
    out.save(path, quality=82, method=6)
    print(f"{path.name}: {out.width}×{out.height}, {path.stat().st_size // 1024} КБ")


SHELVES = [("Europe", "Европа", 2), ("Asia", "Азия", 1), ("Africa", "Африка", 0), ("Modern", "Современные: случайным людям не достаются", 2)]


def hairstyles():
    """Все причёски по полкам. Кому причёска идёт чаще, того и снимаем."""
    rows = []
    for shelf, title, people in SHELVES:
        shots, names = [], []
        for k, (key, name, own, rest) in enumerate(catalogue("HAIRSTYLES")):
            if own != shelf and not (own == "Common" and shelf == "Europe"):
                continue
            men, women = map(float, re.search(r"\(([\d.]+), ([\d.]+)\)", rest).groups())
            curls = "CURLS" in rest
            colour = dict(hair_dark=(58, 40, 74, 22)[k % 4], hair_red=(18, 70, 30, 8)[k % 4]) if people == 2 else {}
            shots.append({"person": person("male" if men >= women else "female", 28, people, key, **colour, **({"hair_curl": 60} if curls and people == 2 else {})),
                          "view": "bust", "yaw": 32 if k % 2 else -32, "zoom": 1.22, "lift": 0.5})
            names.append(name)
        rows.append((title, shots, names))
    shelves("причёски", rows, 9, (200, 240))


def beards():
    """Бороды по народам и отдельно усы. На бородах без своих усов показаны подходящие."""
    match = {"short": "moustache", "boxed": "trimmed", "medium": "moustache", "full": "moustache", "spade": "walrus", "long": "saxon", "forked": "moustache", "wedge": "handlebar",
             "curled": "moustache", "braided": "kozak", "twinbraids": "saxon", "goat": "bazi", "tuft": "wings", "scholar": "bazi", "coily": "trimmed", "twists": "trimmed", "chinbraid": "trimmed"}
    hair, rows = ("shortafro", "topknot", "crop"), []
    for shelf, title, people in SHELVES[:3]:
        of = [b for b in catalogue("BEARDS")[1:] if b[2] == shelf or (b[2] == "Common" and shelf != "Asia")]
        rows.append((f"{title}: бороды", [{"person": person("male", 36, people, hair[people], key, moustache=match.get(key, "none"), beard_density=70), "yaw": 25, "zoom": 0.80, "lift": -2.9} for key, *_ in of], [b[1] for b in of]))
    shots = []
    for key, _, shelf, _ in catalogue("MOUSTACHES")[1:]:
        people = {"Asia": 1, "Africa": 0}.get(shelf, 2)
        shots.append({"person": person("male", 36, people, hair[people], moustache=key, beard_density=70), "yaw": 25, "zoom": 1.15, "lift": -1.5})
    rows.append(("Усы выбираются отдельно", shots, [m[1] for m in catalogue("MOUSTACHES")[1:]]))
    shelves("бороды", rows, 9, (215, 250))


def children():
    """Одни и те же люди от года до взрослого."""
    shots, names = [], []
    for seed, people in ((102, 2), (109, 1), (107, 0)):
        for age in (1, 3, 6, 10, 14, 18, 26):
            shots.append({"random": seed, "people": people, "age": age, "view": "face", "yaw": 14})
            names.append("год" if age == 1 else f"{age} {'года' if age == 3 else 'лет'}")
    sheet("дети", shots, 7, (230, 250), names)


def balding():
    rows = [("обычные залысины", "crop", 2, 0), ("с макушки", "shoulder", 2, 100), ("пучок", "topknot", 1, 10), ("короткое афро", "shortafro", 0, 50)]
    shots, names = [], []
    for title, hair, people, where in rows:
        for age in (25, 34, 42, 50, 62):
            for yaw in (20, 155):
                shots.append({"person": person("male", age, people, hair, balding=95, balding_kind=where, graying=35), "view": "bust", "yaw": yaw, "pitch": 16, "zoom": 1.4, "lift": 2.2})
                names.append(f"{title}, {age}" if yaw == 20 else "")
    sheet("облысение", shots, 10, (175, 200), names)


def body():
    """Кожа тела: волосы, возраст, осанка и детский комбинезон."""
    linen = dict(view="body", linen=True, yaw=14)
    shots = [{"person": person("male", 34, 2, "crop", body_hair=80, body_hair_kind=kind(k, 6)), **linen, "yaw": 165 if k == 5 else 14} for k in range(6)]
    names = [f"волосы: {name.lower()}" for name in words(rust("pelt.rs"), "KINDS")]
    for title, p in (("30 лет", person("male", 30, 0, "shortafro")), ("78 лет, худой", person("male", 78, 2, "crop", weight=25, age_wrinkle=85, stoop=20)), ("82 года, полная", person("female", 82, 2, "lowbun", weight=62, age_sag=80, stoop=45)),
                     ("88 лет, с горбом", person("male", 88, 1, "topknot", stoop=95)), ("3 года", person("male", 3, 2, "crop")), ("9 лет", person("female", 9, 1, "twobraids"))):
        shots.append({"person": p, **linen, "yaw": 40 if "горб" in title else 14})
        names.append(title)
    sheet("тело", shots, 6, (270, 460), names)


def arms():
    """Руки в покое: пропорции, локоть, кисть. Образец естественной позы, снятый с живых людей (KNOWLEDGE.md)."""
    shots, names = [], []
    bare = lambda *a, **k: person(*a, body_hair=0, **k)
    for who, name in ((bare("male", 30, 2, "crop", weight=48), "мужчина, 30 лет"), (bare("female", 27, 2, "bun", weight=48), "женщина, 27 лет")):
        for yaw in (0, -40, -90, 180):
            shots.append({"person": who, "view": "body", "yaw": yaw, "zoom": 1.62, "lift": 12, "linen": True})
            names.append(name if yaw == 0 else "")
    for who, name in ((bare("male", 30, 2, "crop", weight=48), "локоть спереди и сзади"), (bare("male", 24, 0, "shortafro", weight=60, muscle=90), "мускулистый"),
                      (bare("male", 82, 1, "crop", weight=25), "82 года"), (bare("female", 50, 2, "bun", weight=95), "полная")):
        for yaw, pan in ((-35, -19), (-145, 19)):
            shots.append({"person": who, "view": "body", "yaw": yaw, "zoom": 2.9, "lift": 13, "pan": pan, "linen": True})
            names.append(name if yaw == -35 else "")
    sheet("руки", shots, 8, (220, 400), names)


def ends():
    """Кисти и ступни крупно: костяшки, ногти, сухожилия, слои под кожей."""
    bare = lambda *a, **k: person(*a, moles=0, freckles=0, **k)
    people = [(bare("male", 30, 2, "crop", weight=45), "мужчина, 30 лет"), (bare("female", 28, 2, "bun", weight=42), "женщина, 28 лет"), (bare("male", 30, 0, "shortafro", weight=8), "худой"),
              (bare("female", 35, 1, "bun", weight=92), "полная"), (bare("male", 82, 2, "crop", weight=30), "82 года")]
    high = {"полная": 5, "женщина, 28 лет": 2}
    shots, names = [], []
    for yaw, zoom, lift, pan, pitch in ((90, 6.2, -10, -4, 0), (180, 6.2, -10, 27, 0), (-28, 4.4, -82, -4, 24)):
        for who, name in people:
            aside = pan + (5 if name == "полная" and yaw == 180 else 0)
            shots.append({"person": who, "view": "body", "yaw": yaw, "zoom": zoom, "lift": lift + (high.get(name, 0) if yaw >= 0 else 0), "pan": aside, "pitch": pitch, "linen": True})
            names.append(name if yaw == 90 else "")
    sheet("кисти-и-ступни", shots, 5, (320, 300), names)


def heads():
    """Головы шести основ в двадцать пять лет со всех сторон и брови: одни у брата и сестры, естественные и подправленные."""
    rows, turns = [], ((0, "прямо"), (45, "вполоборота"), (90, "сбоку"))
    for title, k in (("Европа", 2), ("Азия", 1), ("Африка", 0)):
        rows.append((title, [{"person": person(sex, 25, k, "none"), "view": "face", "yaw": yaw} for sex in ("male", "female") for yaw, _ in turns], [name for _ in range(2) for _, name in turns]))
    brows = [(sex, trimmed) for sex in ("female", "male") for trimmed in (False, True)]
    looks = {"brow_thickness": 58, "brow_curve": 60}
    rows.append(("Брови брата и сестры", [{"person": person(sex, 25, 2, "none", trimmed_brows=trimmed, **looks), "zoom": 1.9, "lift": 1.0, "yaw": yaw} for sex, trimmed in brows for yaw in ((0, 40) if not trimmed else (0,))],
                 [("сестра" if sex == "female" else "брат") + (", подправленные" if trimmed else ", естественные") for sex, trimmed in brows for _ in range(1 if trimmed else 2)]))
    shelves("головы", rows, 6, (250, 290))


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


def trainings():
    """Типы нагрузки: название, прибавка к общей силе и восемь мест."""
    ids = re.findall(r'^    Train\w+ "(train_\w+)"', rust("sliders.rs"), re.M)
    found = re.findall(r'kind\("([^"]+)", \[[^\]]*\], (-?[\d.]+), \[([\d., ]*)\]\)', rust("training.rs"))
    return {name: (float(more), dict(zip(ids, map(float, places.split(","))))) for name, more, places in found}


def layers():
    """Тело по слоям: худоба, сила и полнота, типы нагрузки и телосложения."""
    look = dict(view="body", linen=True, zoom=1.12)
    bare = lambda sex, weight, muscle, **more: person(sex, 28, 2, "crop" if sex == "male" else "bun", weight=weight, muscle=muscle, body_hair=0, **more)
    men = [("худой", 8, 42), ("обычный", 45, 50), ("сильный", 40, 92), ("полный", 78, 50)]
    women = [("худая", 10, 45), ("обычная", 47, 50), ("сильная", 40, 90), ("полная", 78, 45)]
    rows = [("Худоба открывает кости и мышцы, жир их прячет", [{"person": bare(sex, w, m), "yaw": -25, **look} for sex, who in (("male", men), ("female", women)) for _, w, m in who], [n for who in (men, women) for n, *_ in who])]
    kinds = trainings()
    shown = [("male", n) for n in ("Пахарь", "Кузнец", "Лучник", "Всадник", "Акробат")] + [("female", n) for n in ("Жница", "Акробат", "Рукодельник")]
    rows.append(("Что человек качал", [{"person": bare(sex, 38, min(60 + kinds[n][0], 95), **kinds[n][1]), "yaw": -25, **look} for sex, n in shown], [n.lower() for _, n in shown]))
    builds = dict(templates("Body"))
    shown = ["Узкогрудое", "Широкогрудое", "Широкоплечее", "Широкобёдрое", "Длинноногое", "Коротконогое", "Тонкокостное", "Ширококостное"]
    rows.append(("Скелет", [{"person": bare("male" if i % 2 == 0 else "female", 42, 50, **builds[n]), "yaw": 0, **look} for i, n in enumerate(shown)], [n.lower() for n in shown]))
    shelves("тело-по-слоям", rows, 8, (200, 420))


def rare():
    """Альбинизм и косоглазие."""
    white = [("белый", 2, "female", "long", 0), ("белый", 1, "male", "crop", 0), ("золотистый", 0, "female", "afro", 1), ("золотистый", 0, "male", "crop", 1), ("рыжий", 0, "female", "bun", 2)]
    squint = [("внутрь", 2, "male", "crop", 0, 1), ("наружу", 1, "female", "bun", 1, 0), ("вверх", 2, "female", "bun", 2, 1), ("вниз", 0, "male", "crop", 3, 0), ("наружу", 2, "male", "side", 1, 1)]
    shots = [{"person": person(sex, 28, k, hair, albinism=100, albinism_kind=kind(own, 3)), "zoom": 1.15, "lift": -0.1} for _, k, sex, hair, own in white]
    shots += [{"person": person(sex, 28, k, hair, squint=55, squint_kind=kind(own, 4), squint_eye=kind(eye, 2)), "zoom": 1.15, "lift": -0.1} for _, k, sex, hair, own, eye in squint]
    sheet("альбинизм-и-косоглазие", shots, 5, (300, 330), [n for n, *_ in white + squint])


def relatives(seed, peoples=(2, 2, 2, 2), kids=6):
    """Бабушки с дедушками, родители и дети из core/examples/family.rs. Гены настоящие: считает ядро."""
    run = subprocess.run([ROOT / "target/release/examples/family", str(seed), str(kids), ",".join(map(str, peoples))], check=True, capture_output=True, text=True)
    return json.loads(run.stdout)


def family_tree(people, size=(250, 290)):
    """Три поколения друг под другом, каждое по центру."""
    w, h, rows = *size, [(people[:4], ["бабушка", "дедушка"] * 2), (people[4:6], ["мать", "отец"]), (people[6:], ["дочь" if p["sex"] == "female" else "сын" for p in people[6:]])]
    wide = max(len(r[0]) for r in rows)
    out = Image.new("RGB", (wide * w, 3 * h), (28, 35, 41))
    for k, (row, names) in enumerate(rows):
        out.paste(picture([{"person": p, "view": "face"} for p in row], len(row), size, names), ((wide - len(row)) * w // 2, k * h))
    return out


def families():
    """Две семьи: у темноволосых родителей рыжая дочь, и дети двух народов."""
    trees = [family_tree(relatives(6)), family_tree(relatives(5, (0, 0, 2, 2)))]
    out = Image.new("RGB", (trees[0].width, sum(t.height for t in trees) + 24), (28, 35, 41))
    out.paste(trees[0], (0, 0))
    out.paste(trees[1], (0, trees[0].height + 24))
    save("семьи", out)


def crowd():
    sheet("случайные-люди-стало", [{"random": 300 + i, "people": k, "zoom": 0.86, "lift": -0.8, "yaw": 12} for k in (2, 1, 0) for i in range(9)], 9, (175, 205))


ALL = {"головы": heads, "причёски": hairstyles, "бороды": beards, "дети": children, "облысение": balding, "тело": body, "руки": arms, "кисти-и-ступни": ends, "губы": lips, "глаза-и-ресницы": lashes, "отметины": marks, "живот-и-ремень": belly,
       "типы-полноты": fat_kinds, "старение": aging, "пересадка-носа": noses, "случайные-люди-стало": crowd, "семьи": families, "тело-по-слоям": layers, "альбинизм-и-косоглазие": rare}

if __name__ == "__main__":
    for name in sys.argv[1:] or ALL:
        ALL[name]()

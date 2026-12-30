"""Предыстория народов: почему они такие, какие есть, и почему не меняются.

Одни и те же предки 60 тысяч лет назад расходятся по разным землям. Дальше работает только то, что работает и в жизни:
отбор (у каждой земли своё лучшее значение черты), случай (чем меньше людей, тем сильнее), мутации (нужный ген сначала должен
появиться), переселения малой группой и смешение групп. Нынешние частоты сюда не вписаны, их даёт расчёт, а измеренные числа нужны
для сверки. Откуда даты и сила отбора: KNOWLEDGE.md, «Почему гены не вырождаются и почему народы такие, какие есть».

Запуск: python3 народы.py   (нужен numpy, около 20 секунд)
"""
import numpy as np

rng = np.random.default_rng(3)
GENERATION = 27


def size(group, years_ago):
    """Сколько людей заводило детей. Из Африки ушла малая группа, а земледелие потом всех умножило."""
    if years_ago > 50_000 or group == "Африка":
        return 14_000 if years_ago > 8_000 else 60_000
    if years_ago > 40_000:
        return 1_800
    return 5_000 if years_ago > 9_000 else 60_000


# --- Черты из сотен мелких генов: климат и случай -------------------------------------------------

LANDS = {"Африка": dict(warm=26, dry=0.0), "Европа": dict(warm=7, dry=0.75), "Восточная Азия": dict(warm=9, dry=0.70)}
# Что лучше для этой земли в обычных отклонениях (ноль: общие предки) и как строго следит отбор: меньше число, строже. None: решает случай.
TRAITS = {
    "ширина ноздрей": (lambda l: -1.9 * l["dry"], 500), "длина голеней": (lambda l: -0.055 * (26 - l["warm"]), 700),
    "спинка носа": (None, None), "высота лица": (None, None), "форма глаз": (None, None),
}
HEREDITY, MUTATION = 0.7, 0.0015                                               # доля генов в разбросе и сколько нового разброса дают мутации за поколение


def shape(land, start=60_000, end=0, state=None):
    """Средние значения черт народа. state: с чего начать, end меньше нуля это будущее."""
    now, names = LANDS[land], list(TRAITS)
    mean, spread = [a.copy() for a in state] if state else (np.zeros(len(names)), np.full(len(names), HEREDITY))
    path = []
    for t in range(start, end, -GENERATION):
        n = size(land, max(t, 0))
        for k, name in enumerate(names):
            best, strict = TRAITS[name]
            if best:
                mean[k] += spread[k] * (best(now) - mean[k]) / (strict + 1)
        mean += rng.normal(0, np.sqrt(spread / n))
        spread += MUTATION - spread / (2 * n) - spread * MUTATION / HEREDITY
        path.append(mean.copy())
    return np.array(path), (mean, spread)


# --- Кожа европейцев: немного крупных генов и смешение трёх групп -------------------------------------

# Ген: какую часть пути от тёмной кожи к светлой он даёт, если есть у всех. У SLC24A5 доля измерена (25–38%), у остальных приблизительная.
SKIN = {"SLC24A5": 0.30, "SLC45A2": 0.22, "TYR": 0.12, "HERC2": 0.10, "мелкие гены": 0.26}
# Частоты в древней ДНК: охотники и первые земледельцы 8,5 тысячи лет назад, степняки 4,8 тысячи. У степняков измерены точно, у остальных примерно.
HUNTERS = {"SLC24A5": 0.05, "SLC45A2": 0.05, "TYR": 0.0, "HERC2": 0.85, "мелкие гены": 0.25}
FARMERS = {"SLC24A5": 0.95, "SLC45A2": 0.20, "TYR": 0.08, "HERC2": 0.25, "мелкие гены": 0.40}
STEPPE = {"SLC24A5": 0.95, "SLC45A2": 0.43, "TYR": 0.04, "HERC2": 0.16, "мелкие гены": 0.40}
TODAY = {"SLC24A5": "99%", "SLC45A2": "94%", "TYR": "25–37%", "HERC2": "64%"}
# Польза одной копии гена, который дал бы весь путь сразу. Число одно на все гены: оно выведено из SLC24A5, у которого измерены 4%.
GAIN = 0.167


def tone(p):
    return sum(SKIN[g] * v for g, v in p.items())


def farm(p, years, end, people=60_000):
    """Народ, который живёт зерном под слабым солнцем: витамина D не хватает тем сильнее, чем темнее кожа. Охотникам его давали мясо и рыба,
    поэтому за 35 тысяч лет в Европе они так и не посветлели."""
    p, path = dict(p), {}
    for t in range(years, end, -GENERATION):
        lack = max(1 - tone(p), 0)
        for g in SKIN:
            s = GAIN * SKIN[g] * lack
            v = p[g] * (1 + s) / (1 + s * p[g])
            p[g] = rng.binomial(2 * people, v) / (2 * people)
        path[t] = tone(p)
    return p, path


def europe():
    """К смуглым голубоглазым охотникам 8,5 тысячи лет назад пришли земледельцы, а 4,8 тысячи лет назад степняки."""
    mix = lambda x, y, k: {g: x[g] * (1 - k) + y[g] * k for g in SKIN}
    middle, a = farm(mix(HUNTERS, FARMERS, 0.75), 8_500, 4_800)
    now, b = farm(mix(middle, STEPPE, 0.45), 4_800, 0)
    return now, {8_600: tone(HUNTERS)} | a | b


# --- Отчёт ----------------------------------------------------------------------------------------

def show_shape(tries=60):
    print("ФОРМА, в обычных отклонениях от общих предков (в скобках: насколько это дело случая)")
    print(f"{'':18}" + "".join(f"{l:>20}" for l in LANDS))
    ends = {l: np.array([shape(l)[1][0] for _ in range(tries)]) for l in LANDS}
    for k, name in enumerate(TRAITS):
        print(f"{name:18}" + "".join(f"{ends[l][:, k].mean():>12.1f} (±{ends[l][:, k].std():.1f})" for l in LANDS) + ("   климат" if TRAITS[name][0] else "   случай и основатели"))


def show_skin():
    print("\nКОЖА В ЕВРОПЕ: какая часть пути от тёмной к светлой пройдена")
    now, path = europe()
    at = lambda y: path[min(path, key=lambda t: abs(t - y))]
    print("   " + ", ".join(f"{y:,}".replace(",", " ") + f" лет назад {at(y):.0%}" for y in (8_600, 8_400, 5_000, 4_700, 3_000, 1_000, 0)))
    print("   гены сегодня: " + ", ".join(f"{g} {now[g]:.0%} (в жизни {TODAY[g]})" for g in TODAY))
    later, _ = farm(now, 0, -750)
    print(f"   ещё через 750 лет сдвиг {abs(tone(later) - tone(now)):.1%} пути")


def show_stability(tries=60):
    print("\nПОЧЕМУ НЕ МЕНЯЮТСЯ: сдвиг среднего в обычных отклонениях")
    for years in (750, 10_000):
        moves = []
        for land in LANDS:
            state = shape(land)[1]
            moves.append(np.abs([shape(land, 0, -years, state)[1][0] - state[0] for _ in range(tries)]).mean(0))
        print(f"   через {years} лет: " + ", ".join(f"{n} {v:.2f}" for n, v in zip(TRAITS, np.mean(moves, 0))))
    print("   чтобы заметить глазом, нужно около 1,0")


def show_moves():
    print("\nЧТО ИХ ИЗМЕНИТ")
    state = shape("Африка")[1]
    path, _ = shape("Европа", 0, -120_000, state)
    for k, name in enumerate(TRAITS):
        if TRAITS[name][0]:
            half = np.flatnonzero(path[:, k] < (state[0][k] + TRAITS[name][0](LANDS["Европа"])) / 2)
            print(f"   переезд из жары в холод, {name}: половина пути за {half[0] * GENERATION / 1000:.0f} тысяч лет")
    for people in (60, 500, 5000):
        print(f"   {people} человек без чужаков: случай за 750 лет сдвинет любую черту на {np.sqrt(HEREDITY * 28 / people):.2f}")
    print("   смешение двух народов поровну: дети посередине уже в первом поколении, а внуки разные")


if __name__ == "__main__":
    show_shape()
    show_skin()
    show_stability()
    show_moves()

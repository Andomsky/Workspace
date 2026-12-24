"""Сколько врождённых черт нужно, чтобы создать 5000 непохожих NPC одной расы.

Двойники: два человека, у которых заметно отличаются меньше трёх врождённых черт.
Отличие заметно, если оно не меньше одной ступени, то есть 1/5 всего размаха черты.
Генератор сверяет каждого нового NPC с уже созданными и перебрасывает похожих.
После старта проверки нет, поэтому отдельно считаем, что станет через 8 поколений.

Размах 1.0 = группа так же разнообразна, как всё человечество; 0.93 = реальные народы
(между регионами лежит около 13% разнообразия лиц: Relethford 2002).

Запуск: python3 двойники.py   (нужен numpy, около минуты)
"""
import numpy as np

N, STEPS, NEED, HALF = 5000, 5, 3, 1.9   # жителей, ступеней, отличий, полуразмах в сигмах
JND = np.float32(2 * HALF / STEPS)
rng = np.random.default_rng(11)


def similar(person, others):
    """Есть ли среди others кто-то, похожий на person."""
    return ((np.abs(others - person) >= JND).sum(1) < NEED).any()


def founders(traits, spread, cap=12):
    """Средние попытки на NPC или None, если непохожих людей не хватает."""
    city = np.empty((N, traits), np.float32)
    n = tried = 0
    while n < N:
        batch = np.clip(rng.normal(0, spread, (256, traits)), -HALF, HALF).astype(np.float32)
        for person in batch:
            tried += 1
            if n == 0 or not similar(person, city[:n]):
                city[n] = person
                n += 1
                if n == N:
                    break
        if tried > cap * N:
            return None
    return tried / N


def after_generations(traits, spread, generations=8, loci=4):
    """Пары двойников на 5000 жителей через несколько поколений без проверки."""
    genes = rng.normal(0, spread, (N, traits, loci, 2)).astype(np.float32)
    for _ in range(generations):
        mother, father = rng.integers(0, N, N), rng.integers(0, N, N)
        pick = lambda p: np.take_along_axis(genes[p], rng.integers(0, 2, (N, traits, loci, 1)), -1)
        genes = np.concatenate([pick(mother), pick(father)], -1)
    city = genes.sum((2, 3)) / np.sqrt(2 * loci)
    return sum(int(((np.abs(city[i + 1:] - city[i]) >= JND).sum(1) < NEED).sum()) for i in range(N - 1))


if __name__ == "__main__":
    groups = ((0.93, "как у реальных народов"), (0.65, "на треть уже"), (0.50, "вдвое уже"))
    for spread, name in groups:
        print(f"\nРазмах {name} ({spread})")
        for traits in (16, 20, 28):
            tries = founders(traits, spread)
            print(f"  {traits} черт: " + (f"{tries:.2f} попытки на NPC" if tries else "5000 непохожих не набрать"))
        print(f"  28 черт, через 8 поколений без проверки: {after_generations(28, spread)} пар двойников")

"""Минимум различающихся черт в группе, заданной списком разрешённого.

Все разрешённые значения встречаются одинаково часто. Группа годится, если 5000
непохожих NPC создаются в среднем не больше чем за 10 попыток на человека.
Здесь же видно, помогает ли цвет кожи: он считается отличием от 20 единиц из 100.

Запуск: python3 группы.py   (нужен numpy)
"""
import numpy as np

N, NEED, STEP = 5000, 3, 0.2


def alike(width):
    """Шанс, что два человека не отличаются чертой, если разрешена доля width её размаха."""
    r = min(STEP / width, 1.0)
    return 2 * r - r * r


def double(chances):
    """Шанс, что двое случайных людей окажутся двойниками."""
    ways = [1.0] + [0.0] * NEED                     # ways[k]: ровно k отличий, последнее: 3 и больше
    for q in chances:
        for k in range(NEED, 0, -1):
            ways[k] = (ways[k] if k == NEED else ways[k] * q) + ways[k - 1] * (1 - q)
        ways[0] *= q
    return sum(ways[:NEED])


def tries(p):
    return float(np.exp(np.minimum(np.arange(N) * p, 60)).mean())


def capacity(p):
    """На сколько непохожих жителей хватит группы (до 10 попыток на последнего)."""
    return 2.3 / p


if __name__ == "__main__":
    print("Доля размаха, разрешённая в каждой черте -> минимум черт")
    for width in (1.0, 0.8, 0.6, 0.4, 0.3):
        traits = next(m for m in range(3, 200) if tries(double([alike(width)] * m)) <= 10)
        print(f"  {width:.0%}: {traits}")
    print("\nЦвет кожи как ещё одна черта (20 черт по 60% размаха)")
    for skin in (0, 20, 30, 40, 60):
        p = double([alike(0.6)] * 20 + ([alike(skin / 100)] if skin else []))
        print(f"  размах тона {skin:2}: {tries(p):6.2f} попытки, хватит на {capacity(p):,.0f} жителей")
    print("\nСтартовые группы: 28 общих черт и 4 собственных")
    for width in (0.6, 0.7, 0.8):
        p = double([alike(width)] * 28 + [alike(1.0)] * 4 + [alike(0.3)])
        print(f"  общие черты по {width:.0%} размаха: {tries(p):.3f} попытки, хватит на {capacity(p):,.0f} жителей")

"""Как сдвигать генетические веса ребёнка и зачем нужен нижний порог.

Вес варианта черты у NPC = доля копий гена с этим вариантом (8 копий на черту).
  усреднение: вес ребёнка = среднее весов родителей
  копии генов: каждый родитель отдаёт по одной копии из каждой своей пары

Запуск: python3 веса.py   (нужен numpy)
"""
import numpy as np

COPIES = 8
rng = np.random.default_rng(5)


def children(genes, size):
    """Копии генов детей от случайных пар: форма (жители, 4 пары, [от матери, от отца])."""
    half = lambda p: np.take_along_axis(genes[p], rng.integers(0, 2, (size, COPIES // 2, 1)), -1)[..., 0]
    return np.stack([half(rng.integers(0, len(genes), size)), half(rng.integers(0, len(genes), size))], -1)


def differences(generations=8, people=5000, share=0.3):
    """Какая часть различий между людьми остаётся: (усреднение, копии генов)."""
    genes = rng.random((people, COPIES // 2, 2)) < share
    weight = genes.mean((1, 2))
    start, rows = weight.std(), []
    for _ in range(generations):
        weight = (weight[rng.integers(0, people, people)] + weight[rng.integers(0, people, people)]) / 2
        genes = children(genes, people)
        rows.append((weight.std() / start, genes.mean((1, 2)).std() / start))
    return rows


def dies_out(floor, people=500, generations=60, share=0.01):
    """Исчезла ли редкая черта в городке за много поколений."""
    genes = rng.random((people, COPIES // 2, 2)) < share
    for _ in range(generations):
        genes = children(genes, people)
        if genes.mean() < floor:                     # порог: у новорождённых появляется мутация
            missing = int(np.ceil((floor - genes.mean()) * genes.size))
            free = np.flatnonzero(~genes)
            genes.reshape(-1)[rng.choice(free, missing, replace=False)] = True
        elif not genes.any():
            return True
    return False


if __name__ == "__main__":
    rows = differences()
    print("Сколько различий между людьми остаётся")
    for generation in (1, 3, 5, 8):
        average, copies = rows[generation - 1]
        print(f"  поколение {generation}: усреднение {average:.0%}, копии генов {copies:.0%}")
    print("Редкая черта (1% генов) в городке на 500 жителей за 60 поколений")
    for floor in (0, 0.01):
        print(f"  порог {floor:.0%}: исчезла в {sum(dies_out(floor) for _ in range(40))} городках из 40")

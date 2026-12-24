"""Удача и спор предков: шансы победить и последствия для населения.

Удача: число 0-20 при рождении, из него модификатор от -2 до +2. Баффы могут вывести
число за 0-20, тогда на каждый следующий шаг модификатора нужно 8 единиц вместо 4.
Спор: оба бросают D20 + модификатор, побеждает больший итог. Ничья перебрасывается.
Чистая 20 побеждает всегда, чистая 1 проигрывает всегда; две 20 или две 1 перебрасываются.

Запуск: python3 удача.py   (нужен numpy)
"""
import numpy as np
from collections import Counter

rng = np.random.default_rng(9)


def modifier(luck):
    if luck >= 17:
        return 2 + (luck - 17) // 8
    if luck <= 3:
        return -2 - (3 - luck) // 8
    return -1 if luck <= 7 else 0 if luck <= 12 else 1


def chance(difference):
    """Точный шанс победить при такой разнице модификаторов."""
    won = lost = 0
    for a in range(1, 21):
        for b in range(1, 21):
            if a == b and a in (1, 20):
                continue
            if a == 20 or b == 1:
                won += 1
            elif b == 20 or a == 1:
                lost += 1
            else:
                won += a + difference > b
                lost += a + difference < b
    return won / (won + lost)


CHANCE = np.array([chance(d) for d in range(-4, 5)])


def generations(inherited, count=40, people=5000, pairs=4):
    """Средний модификатор удачи и доля жителей с +2, если удача случайна или наследуется."""
    of_genes = lambda g: np.clip(np.rint(g.mean((1, 2)) * 1.9), -2, 2).astype(int)
    at_birth = lambda: np.array([modifier(v) for v in rng.integers(0, 21, people)])
    genes = rng.normal(0, 1, (people, pairs, 2))
    luck = of_genes(genes) if inherited else at_birth()
    from_mother, from_father = rng.permutation(luck), rng.permutation(luck)   # удача родителей NPC
    for _ in range(count):
        mother, father = rng.integers(0, people, people), rng.integers(0, people, people)

        def half(parent):                            # спор бабушки и дедушки в каждой паре копий
            wins = rng.random((people, pairs)) < CHANCE[from_mother[parent] - from_father[parent] + 4][:, None]
            return np.where(wins, genes[parent][..., 0], genes[parent][..., 1])

        genes = np.stack([half(mother), half(father)], -1)
        from_mother, from_father = luck[mother], luck[father]
        luck = of_genes(genes) if inherited else at_birth()
    return luck.mean(), (luck == 2).mean()


if __name__ == "__main__":
    print("Модификатор по удаче:", ", ".join(f"{v}: {modifier(v):+d}" for v in (-13, -5, 0, 4, 8, 13, 17, 25, 33)))
    share = Counter(modifier(v) for v in range(21))
    print("Доля новорождённых:", ", ".join(f"{m:+d}: {n / 21:.0%}" for m, n in sorted(share.items())))
    print("Шанс победить при разнице модификаторов:", ", ".join(f"{d}: {chance(d):.0%}" for d in (0, 1, 2, 3, 4, 10, 30)))
    for inherited in (False, True):
        mean, top = generations(inherited)
        print(f"Через 40 поколений, удача {'наследуется' if inherited else 'случайна'}: "
              f"средний модификатор {mean:+.2f}, у {top:.0%} жителей +2")
    copies = rng.binomial(8, 0.5, 200_000)
    print("Спор «мать против отца» при равной удаче: 6 и больше копий от одного родителя у "
          f"{((copies >= 6) | (copies <= 2)).mean():.0%} детей")

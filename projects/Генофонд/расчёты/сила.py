"""Почему черты народа не вырождаются: сила генов, скрытые копии, деревни и родство.

У черты 8 копий (4 пары, в паре одна от матери и одна от отца). Родитель отдаёт из каждой пары одну копию: при равной удаче это
монетка. Видна черта, у которой сумма сил больше, при равенстве решает бросок. Вывод и источники: KNOWLEDGE.md, «Почему гены не вырождаются».

Запуск: python3 сила.py   (нужен numpy, около 40 секунд)
"""
import numpy as np

rng = np.random.default_rng(5)
# Черта: название, какая доля народа её носит на виду, сила одной копии. Европеоиды.
NOSES = [("прямой", 0.355, 1), ("точёный", 0.257, 1), ("курносый", 0.158, 1), ("римский", 0.118, 1), ("картошкой", 0.071, 1), ("орлиный", 0.041, 1)]
HAIR = [("тёмные", 0.60, 1.0), ("светлые", 0.35, 0.75), ("рыжие", 0.05, 0.60)]
EYES = [("карие", 0.40, 1.0), ("зелёные", 0.20, 0.85), ("голубые", 0.40, 0.70)]


def freq(look, kinds):
    return np.bincount(look, minlength=kinds) / len(look)


def seen(copies, strength):
    """Какая черта видна у каждого: сумма сил по видам, при равенстве случай."""
    flat, total = copies.reshape(-1, 8), np.zeros((len(copies), len(strength)))
    for k in range(8):
        total[np.arange(len(flat)), flat[:, k]] += strength[flat[:, k]]
    return (total + rng.random(total.shape) * 1e-3).argmax(1)


def half(copies, who):
    return np.take_along_axis(copies[who], rng.integers(0, 2, (len(who), 4, 1)), 2)[..., 0]


def children(copies, count):
    mother, father = rng.integers(0, len(copies), (2, count))
    return np.stack([half(copies, mother), half(copies, father)], 2), mother, father


def balance(share, strength, rounds=80, size=60000):
    """Какими должны быть доли копий, чтобы после перемешивания на виду было ровно share. Как у природы: слабых и редких больше, чем видно."""
    q = share.copy()
    for _ in range(rounds):
        now = freq(seen(rng.choice(len(q), (size, 4, 2), p=q), strength), len(q))
        q *= (share / np.maximum(now, 1e-4)) ** 0.25
        q /= q.sum()
    return q


def founders(share, people, hidden=0, pool=None):
    """Первые жители: на лице черта из списка народа, hidden копий из 8 скрытые, их берём из pool."""
    look = rng.choice(len(share), people, p=share)
    copies = np.repeat(look[:, None], 8, 1)
    if hidden:
        order = rng.permuted(np.tile(np.arange(8), (people, 1)), axis=1)[:, :hidden]
        np.put_along_axis(copies, order, rng.choice(len(share), (people, hidden), p=pool), 1)
    return copies.reshape(people, 4, 2)


def history(trait, hidden, people=8000, marks=(1, 3, 10, 30)):
    names, share, strength = [t[0] for t in trait], np.array([t[1] for t in trait]), np.array([t[2] for t in trait], float)
    share, pool = share / share.sum(), None
    if hidden:
        q = balance(share, strength)
        pool = np.clip((8 * q - (8 - hidden) * share) / hidden, 0, None)
        pool /= pool.sum()
        print("   скрытые копии: " + ", ".join(f"{n} {x:.0%}" for n, x in zip(names, pool)))
    copies = founders(share, people, hidden, pool)
    look = seen(copies, strength)
    print("    0: " + ", ".join(f"{n} {x:.1%}" for n, x in zip(names, freq(look, len(share)))))
    for g in range(1, max(marks) + 1):
        copies, mother, father = children(copies, people)
        now = seen(copies, strength)
        if g in marks:
            like = (now == look[mother]) | (now == look[father])
            rare = now == len(share) - 1
            print(f"   {g:>2}: " + ", ".join(f"{n} {x:.1%}" for n, x in zip(names, freq(now, len(share)))) + f" | в родителя {like.mean():.0%}"
                  + (f" | {names[-1]} не в родителей {(~like[rare]).mean():.0%}" if rare.sum() > 20 else ""))
        look = now


def villages(generations=30, tries=16):
    """Сколько видов носа из шести живо в деревне через 30 поколений."""
    share = np.array([t[1] for t in NOSES])
    share, start = share / share.sum(), 1 - ((share / share.sum()) ** 2).sum()
    for people in (60, 150, 500):
        for strangers in (0, 1):
            kinds, mix = [], []
            for _ in range(tries):
                copies = founders(share, people)
                for _ in range(generations):
                    copies, _, _ = children(copies, people)
                    if strangers:
                        copies[:strangers] = rng.choice(len(share), strangers, p=share)[:, None, None]
                p = np.bincount(copies.ravel(), minlength=len(share)) / copies.size
                kinds.append((p > 0).sum())
                mix.append((1 - (p ** 2).sum()) / start)
            print(f"   {people} жителей, пришлых за поколение {strangers}: видов {np.mean(kinds):.1f} из 6, различий {np.mean(mix):.0%}")


def kin(chance, size=3_000_000):
    """Скрытая болезнь, которая видна, только если пришла от обоих родителей. Дети чужих и дети двоюродных."""
    q = chance ** 0.5 / 4                                                       # доля больных копий: 16 q² = chance
    person = lambda: rng.random((size, 4, 2)) < q
    every = np.arange(size)
    child = lambda a, b: np.stack([half(a, every), half(b, every)], 2)
    ill = lambda c: c[:, :, 0].any(1) & c[:, :, 1].any(1)
    grandpa, grandma = person(), person()
    cousins = [child(child(grandpa, grandma), person()) for _ in range(2)]
    alone, close = ill(child(person(), person())).mean(), ill(child(*cousins)).mean()
    carriers = person().any((1, 2)).mean()
    print(f"   больных 1 из {1 / chance:.0f}: носителей {carriers:.1%}; у чужих болен 1 ребёнок из {1 / alone:.0f}, у двоюродных 1 из {1 / close:.0f}")


if __name__ == "__main__":
    for title, trait in (("НОСЫ, сила у всех равная", NOSES), ("ВОЛОСЫ, светлые и рыжие слабее", HAIR), ("ГЛАЗА, голубые слабее", EYES)):
        print(title)
        for hidden in (0, 3):
            print("  Все 8 копий как на лице" if not hidden else "  Видны 5 копий, 3 скрыты")
            history(trait, hidden)
    print("ДЕРЕВНИ через 30 поколений")
    villages()
    print("РОДСТВО")
    kin(1 / 1000)
    kin(1 / 4000)

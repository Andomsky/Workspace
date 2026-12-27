"""Проверка правил наследования на многих поколениях.

Правило: у черты 8 копий (4 пары: от матери и от отца). Из каждой пары родитель отдаёт одну копию,
её выбирает спор предков (D20 и удача). Проигравший бросает ещё раз с преимуществом и, если выбросил
больше, сдвигает ползунки копии на 10% к себе. Потом мелкая личная мутация. С шансом 1% копия
возвращается к чистому шаблону своего предка. Видна черта, чьих копий больше.

Запуск: python3 наследование.py   (нужен numpy, около 10 секунд)
"""
import numpy as np

rng = np.random.default_rng(12)
LUCK = np.array([-2] * 4 + [-1] * 4 + [0] * 5 + [1] * 4 + [2] * 4)     # модификатор по удаче 0..20
NOSES, SLIDERS, PEOPLE = 12, 4, 2500
SHIFT, MUTATION, RETURN = 0.10, 5.0, 0.01


def duel(size, advantage=False):
    """Победил ли первый. Чистая 20 побеждает, чистая 1 проигрывает, ничьи перебрасываются.
    С преимуществом первый берёт лучший из двух кубиков, и ничья ничего не меняет."""
    won, open_ = np.zeros(size, np.int8), np.arange(size)
    mine, other = LUCK[rng.integers(0, 21, size)], LUCK[rng.integers(0, 21, size)]
    while len(open_):
        a, b = rng.integers(1, 21, len(open_)), rng.integers(1, 21, len(open_))
        if advantage:
            a = np.maximum(a, rng.integers(1, 21, len(open_)))
        s = np.sign(a + mine[open_] - b - other[open_])
        s = np.select([(a == 20) & (b == 20), (a == 1) & (b == 1), a == 20, b == 20, a == 1, b == 1], [0, 0, 1, -1, -1, 1], s)
        won[open_] = s
        open_ = open_[s == 0] if not advantage else open_[:0]
    return won > 0


def children(copies, tags, shift, mutation):
    """Новое поколение: спор, сдвиг к проигравшему, мутация. Метки идут вместе с копией победителя."""
    def half():
        who, won = rng.integers(0, PEOPLE, PEOPLE), duel(PEOPLE * 4).reshape(PEOPLE, 4, 1)
        pick = lambda x, w: np.where(w, x[who][:, :, 0], x[who][:, :, 1])
        winner, loser = pick(copies, won), pick(copies, ~won)
        again = duel(PEOPLE * 4, advantage=True).reshape(PEOPLE, 4, 1)
        return winner + again * shift * (loser - winner), pick(tags, won)
    (a, ta), (b, tb) = half(), half()
    copies = np.stack([a, b], 2)
    return np.clip(copies + rng.normal(0, mutation, copies.shape), 0, 100), np.stack([ta, tb], 2)


def founders():
    """Шаблоны носов, копии первых жителей и номер шаблона у каждой копии."""
    template = np.clip(rng.normal(50, 26, (NOSES, SLIDERS)), 0, 100)
    line = rng.integers(0, NOSES, (PEOPLE, 4, 2, 1))
    return template, np.clip(template[line[..., 0]] + rng.uniform(-20, 20, (PEOPLE, 4, 2, SLIDERS)), 0, 100), line


def kinds(template, copies):
    """К какому виду ближе каждая копия."""
    return ((copies.reshape(-1, 1, SLIDERS) - template) ** 2).sum(-1).argmin(-1)


def generations(shift=SHIFT, mutation=MUTATION, back=RETURN, marks=(8, 20, 40)):
    """Доля различий между копиями и сколько видов носа живо через несколько поколений."""
    template, copies, line = founders()                                    # line: чей это нос по линии победителей
    start, out = copies.reshape(-1, SLIDERS).std(0).mean(), []
    for g in range(1, max(marks) + 1):
        copies, line = children(copies, line, shift, mutation)
        hit = rng.random(line.shape[:3]) < back
        copies[hit] = template[line[hit][:, 0]]
        if g in marks:
            alive = (np.bincount(kinds(template, copies), minlength=NOSES) / copies[..., 0].size > 0.005).sum()
            out.append(f"{g} поколений: {copies.reshape(-1, SLIDERS).std(0).mean() / start:.0%}, видов {alive}")
    return "; ".join(out)


def heirloom(shift, mutation, gens=5):
    """Родовой нос: сколько от его формы остаётся у потомков и остаётся ли он носом того же вида."""
    template, copies, _ = founders()
    first = copies                                                         # каким этот нос был у основателя
    for _ in range(gens):
        copies, first = children(copies, first, shift, mutation)
    form = np.mean([np.polyfit(first[..., k].ravel(), copies[..., k].ravel(), 1)[0] for k in range(SLIDERS)])
    same = (kinds(template, copies) == kinds(template, first)).mean()
    return f"форма {form:.0%}, вид тот же у {same:.0%}, ползунки ушли на {np.abs(copies - first).mean():.0f}"


def resemblance(size=40000):
    """В кого ребёнок, если видна черта, чьих копий больше (при равенстве сильнейшая), или другая."""
    strength = rng.permutation(NOSES)
    half = lambda p: np.take_along_axis(p, rng.integers(0, 2, (size, 4, 1)), -1)[..., 0]
    child = lambda a, b: np.stack([half(a), half(b)], -1)
    flat = lambda g: g.reshape(size, 8)
    rows = np.arange(size)
    rules = {
        "случайная копия": lambda g: flat(g)[rows, rng.integers(0, 8, size)],
        "самая сильная": lambda g: flat(g)[rows, strength[flat(g)].argmax(1)],
        "чьих копий больше": lambda g: flat(g)[rows, ((flat(g)[:, :, None] == flat(g)[:, None]).sum(2) * 100 + strength[flat(g)]).argmax(1)],
    }
    for name, see in rules.items():
        old = [rng.integers(0, NOSES, (size, 4, 2)) for _ in range(4)]
        mother, father = child(old[0], old[1]), child(old[2], old[3])
        kid = see(child(mother, father))
        parents = (kid == see(mother)) | (kid == see(father))
        family = parents | np.any([kid == see(g) for g in old], 0)
        common = np.bincount(kid, minlength=NOSES).max() / size
        print(f"  {name}: в родителя {parents.mean():.0%}, в родителя, деда или бабку {family.mean():.0%}, самый частый нос виден у {common:.0%}")


def skin_and_height(size=300000):
    """Кожа и рост складываются из 8 копий. Рост на 69% от генов, остальное условия жизни."""
    pool = np.where(rng.random((8000, 1, 1)) < 0.5, 17.0, 82.0) * np.ones((1, 4, 2))
    for _ in range(8):
        half = lambda q: np.take_along_axis(pool[q], rng.integers(0, 2, (8000, 4, 1)), -1)[..., 0]
        pool = np.stack([half(rng.integers(0, 8000, 8000)), half(rng.integers(0, 8000, 8000))], -1)
    tone = pool.mean((1, 2))
    print(f"  кожа через 8 поколений смешения: промежуточных {((tone > 30) & (tone < 70)).mean():.0%}, разброс {tone.std():.0f} единиц")
    for genes in (1.0, 0.8, 0.69):
        copies = rng.normal(0, 8 ** 0.5, (size, 4, 2))                     # тогда сумма имеет обычный разброс
        see = lambda c: genes ** 0.5 * c.mean((1, 2)) + (1 - genes) ** 0.5 * rng.normal(0, 1, size)
        height, i, j = see(copies), rng.integers(0, size, size), rng.integers(0, size, size)
        half = lambda q: np.take_along_axis(copies[q], rng.integers(0, 2, (size, 4, 1)), -1)[..., 0]
        kid, short = see(np.stack([half(i), half(j)], -1)), (height[i] < -1) & (height[j] < -1)
        print(f"  рост, гены {genes:.0%}: у двух низких родителей высок 1 ребёнок из {1 / max((kid > 1)[short].mean(), 1e-9):.0f}")


def base_of_face(town=5000, back=0.01):
    """Основа лица: среднее родителей, с шансом 1% раздел возвращается к чистой основе."""
    share = np.tile((rng.random(town) < 0.5).astype(float)[:, None], (1, 8))
    for g in range(1, 21):
        share = (share[rng.integers(0, town, town)] + share[rng.integers(0, town, town)]) / 2
        share = np.where(rng.random(share.shape) < back, np.round(share + rng.uniform(-1e-6, 1e-6, share.shape)), share)
        if g in (1, 5, 20):
            print(f"  основа лица, {g} поколений свободного смешения: различий {share.std() / 0.5:.0%}")


def family_moles(chance, new=0.2, people=4000, limit=10):
    """Родовые родинки: сколько их в среднем у человека через 6 и 25 поколений."""
    moles, fresh, out = [[] for _ in range(people)], 0, []
    for g in range(1, 26):
        born = []
        for _ in range(people):
            pool = list(set(moles[rng.integers(0, people)] + moles[rng.integers(0, people)]))
            kid = [m for m, r in zip(pool, rng.random(len(pool))) if r < chance]
            if rng.random() < new:
                kid.append(fresh)
                fresh += 1
            born.append(kid[:limit])
        moles = born
        if g in (6, 25):
            out.append(f"{np.mean([len(m) for m in moles]):.1f}")
    return " и ".join(out)


if __name__ == "__main__":
    print(f"Проигравший с преимуществом сдвигает ползунки в {duel(300000, True).mean():.0%} случаев")
    print("Различия между людьми и живые виды носа из 12:")
    for _ in range(3):
        print("  сдвиг 10%, мутация 5, возврат 1%:", generations())
    print("  без мутации:", generations(mutation=0))
    print("  без мутации и возврата:", generations(mutation=0, back=0))
    print("Что выбрать: различия через 40 поколений и родовой нос через 5:")
    for shift, mutation in ((0.10, 5), (0.10, 8), (0.05, 5), (0.05, 0), (0.20, 8)):
        print(f"  сдвиг {shift:.0%}, мутация {mutation}: {generations(shift, mutation, marks=(40,))}; {heirloom(shift, mutation)}")
    print("В кого ребёнок, 12 носов:")
    resemblance()
    print("Что складывается из копий:")
    skin_and_height()
    base_of_face()
    print("Родовые родинки, новая у 1 ребёнка из 5, в среднем через 6 и 25 поколений:")
    for chance in (0.4, 0.5, 0.65):
        print(f"  переходит с шансом {chance:.0%}: {family_moles(chance)}")

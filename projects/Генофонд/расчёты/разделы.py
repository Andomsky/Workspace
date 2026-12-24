"""Сколько генов нужно в каждом разделе, если нос передаётся целиком.

Человек собирается из генов: лицо, глаза, брови, нос, рот, уши, кожа, тело. Двойники отличаются
меньше чем тремя основными чертами из 28 (отличие от 20 единиц).

Запуск: python3 разделы.py   (нужен numpy, около 20 секунд)
"""
import numpy as np

SECTIONS = [6, 4, 3, 4, 2, 2, 2, 5]                      # основных черт в разделах, всего 28
PEOPLE, NEED, STEP = 5000, 3, 20
rng = np.random.default_rng(4)


def fill(genes, personal, cap=6):
    """Сколько непохожих людей набралось и сколько попыток ушло на человека."""
    library = [np.clip(rng.normal(50, 26, (genes, n)), 0, 100) for n in SECTIONS]
    town, made, tried = np.zeros((PEOPLE, sum(SECTIONS)), np.float32), 0, 0
    while made < PEOPLE and tried < cap * PEOPLE:
        tried += 1
        person = np.concatenate([part[rng.integers(genes)] for part in library])
        person = np.clip(person + rng.uniform(-personal, personal, len(person)), 0, 100)
        if made == 0 or (np.abs(town[:made] - person) >= STEP).sum(1).min() >= NEED:
            town[made] = person
            made += 1
    return made, tried / made


if __name__ == "__main__":
    for personal in (0, 20):
        print(f"Личное отклонение от шаблона до {personal} единиц")
        for genes in (3, 5, 6, 8):
            made, tries = fill(genes, personal)
            print(f"  генов в разделе {genes}: непохожих людей {made}, попыток на человека {tries:.1f}")

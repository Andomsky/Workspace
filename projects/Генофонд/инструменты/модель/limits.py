"""Проверяет, что ползунки не выходят за пределы человеческой анатомии.

Меряет лицо в миллиметрах на краях каждого ползунка и сравнивает с тем, что бывает
у людей: среднее плюс-минус три стандартных отклонения (так укладываются 99,7% людей).
Отклонения: средний разброс внутри 26 народов (Farkas и др., 2005), остальное округлено. Те же числа в core/src/race.rs.

Запуск: python3 limits.py
"""
import numpy as np

import build
import makehuman as mh

# Точка лица -> место на нейтральном человеке (левая сторона).
MARKS = {
    "n": (0, 7.39, 1.41), "sn": (0, 6.93, 1.50), "gn": (0, 6.30, 1.25), "tr": (0, 8.02, 1.30), "pg": (0, 6.42, 1.42),
    "zy": (0.70, 7.12, 0.70), "go": (0.62, 6.52, 0.45), "al": (0.17, 7.00, 1.38), "en": (0.145, 7.36, 1.28),
    "ex": (0.445, 7.375, 1.12), "ch": (0.215, 6.75, 1.36), "prn": (0, 7.02, 1.59), "ft": (0.60, 7.62, 0.95), "v": (0, 8.42, 0.50), "fix": (0, 8.00, 1.30),
}
# Ползунок -> (измерение, как мерить, отклонение у людей в мм).
LIMITS = {
    "face_length": ("высота лица", lambda m: m("n", "gn", 1), 6.4), "jaw_width": ("ширина челюсти", lambda m: m.widest(6.38, 6.80), 5.6),
    "forehead_height": ("темя над переносицей", lambda m: m("v", "n", 1), 7.0), "cheekbones": ("ширина скул", lambda m: m.widest(6.95, 7.20), 5.6),
    "chin_forward": ("выступ подбородка", lambda m: m("pg", "sn", 2), 4.0), "nose_length": ("высота носа", lambda m: m("n", "sn", 1), 3.9),
    "nose_width": ("ширина носа", lambda m: m.wide("al"), 2.6), "eye_size": ("длина глазной щели", lambda m: m("ex", "en", 0), 2.2),
    "eye_spacing": ("между глазами", lambda m: m.wide("en"), 2.9), "mouth_width": ("ширина рта", lambda m: m.wide("ch"), 3.9),
    "ear_size": ("длина уха", lambda m: m.ear(1), 3.8), "ear_height": ("сдвиг уха вверх", lambda m: m.ear_place(1), 1.7),
    "ear_position": ("сдвиг уха вперёд", lambda m: m.ear_place(2), 1.4), "nose_forward": ("вылет носа", lambda m: m("prn", "fix", 2), 1.9),
    "head_width": ("ширина лба", lambda m: m.wide("ft"), 4.5), "eye_height": ("высота глаз", lambda m: m.lids(), 1.8),
    "mouth_height": ("высота рта", lambda m: m("ch", "fix", 1), 1.8), "nose_height": ("высота кончика носа", lambda m: m("prn", "fix", 1), 2.0),
}


class Measure:
    def __init__(self, neutral, points):
        self.neutral, self.ear_mask = neutral[:13380], mh.uv_mask("ears")[:13380] > 0.2
        points = points[:13380]
        self.points, self.at = points, {k: int(np.linalg.norm(neutral[:13380] - v, axis=1).argmin()) for k, v in MARKS.items()}
        ears = mh.uv_mask("ears")[:13380] > 0.6
        self.ears = np.flatnonzero(ears & (neutral[:13380, 0] > 0))

    def __call__(self, a, b, axis):
        return 100 * (self.points[self.at[a]] - self.points[self.at[b]])[axis]

    def wide(self, a):
        return 200 * self.points[self.at[a]][0]

    def widest(self, low, high):
        """Ширина лица спереди от уха на этой высоте: средняя по самым широким точкам."""
        return 200 * np.sort(self.points[self.band(low, high)][:, 0])[-6:].mean()

    def band(self, low, high):
        n = self.neutral
        return (n[:, 1] > low) & (n[:, 1] < high) & (n[:, 2] > 0.55) & (n[:, 2] < 1.25) & ~self.ear_mask

    def lids(self):
        return 100 * self.points[mh.uv_mask("eyelids")[:13380] > 0.5][:, 1].mean()

    def ear(self, axis):
        return 100 * np.ptp(self.points[self.ears][:, axis])

    def ear_place(self, axis):
        return 100 * self.points[self.ears].mean(0)[axis]


def main():
    neutral, _ = build.whole_shapes()
    base = Measure(neutral, neutral)
    print(f"{'ползунок':16}{'что меряем':22}{'обычно':>8}{'от 0':>8}{'до 100':>8}{'предел':>9}")
    for key, (name, size, sd) in LIMITS.items():
        low, high = (size(Measure(neutral, neutral + shape)) - size(base) for shape in build.slider_shapes(neutral, key))
        worst = max(abs(low), abs(high)) / sd
        print(f"{key:16}{name:22}{size(base):8.1f}{low:+8.1f}{high:+8.1f}{3 * sd:8.1f}  {'за пределом ×%.1f' % (worst / 3) if worst > 3.3 else 'мало ×%.1f' % (worst / 3) if worst < 2 else 'ок'}")


if __name__ == "__main__":
    main()

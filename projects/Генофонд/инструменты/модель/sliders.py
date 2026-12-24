"""Черты и тонкие настройки: какие регулировки MakeHuman стоят за каждым ползунком.

Ползунок идёт от 0 до 100, середина 50 = средний человек. LOW действует ниже
середины, HIGH выше. «@» в имени означает обе стороны лица или тела.
Имена id совпадают с каталогом в core/src/traits.rs, это проверяет тест движка.
"""

# id: (LOW, HIGH), каждая сторона: список (регулировка, сила)
SLIDERS = {
    # Врождённые черты: по ним сравнивают двойников.
    "face_length": ([("head/head-scale-vert-decr", 0.45)], [("head/head-scale-vert-incr", 0.5)]),
    "jaw_width": ([("chin/chin-bones-decr", 1.4)], [("chin/chin-bones-incr", 1.0)]),
    "chin_shape": ([("chin/chin-width-decr", 1.2), ("chin/chin-triangle", 0.8)], [("chin/chin-width-incr", 0.9)]),
    "chin_forward": ([("chin/chin-prominent-decr", 1.0)], [("chin/chin-prominent-incr", 0.8)]),
    "forehead_height": ([("forehead/forehead-scale-vert-decr", 0.5)], [("forehead/forehead-scale-vert-incr", 0.4)]),
    "cheekbones": ([("cheek/@-cheek-bones-decr", 1.6)], [("cheek/@-cheek-bones-incr", 0.7)]),
    "nose_length": ([("nose/nose-scale-vert-decr", 1.2)], [("nose/nose-scale-vert-incr", 1.2)]),
    "nose_width": ([("nose/nose-scale-horiz-decr", 0.9)], [("nose/nose-scale-horiz-incr", 1.08)]),
    "nose_bridge": ([("nose/nose-hump-decr", 1.0), ("nose/nose-curve-concave", 1.2)],
                    [("nose/nose-hump-incr", 0.85), ("nose/nose-curve-convex", 0.7)]),
    "nose_tip": ([("nose/nose-point-down", 0.5), ("nose/nose-base-down", 0.4)],
                 [("nose/nose-point-up", 1.2), ("nose/nose-base-up", 0.6)]),
    "eye_size": ([("eyes/@-eye-scale-decr", 1.35)], [("eyes/@-eye-scale-incr", 1.45)]),
    "eye_spacing": ([("eyes/@-eye-trans-in", 1.7)], [("eyes/@-eye-trans-out", 1.1)]),
    "eye_tilt": ([("eyes/@-eye-corner1-up", 1.2), ("eyes/@-eye-corner2-down", 1.2)],
                 [("eyes/@-eye-corner1-down", 1.2), ("eyes/@-eye-corner2-up", 1.2)]),
    "eyelid": ([("eyes/@-eye-height2-incr", 0.7), ("eyes/@-eye-eyefold-concave", 1.0)],
               [("eyes/@-eye-eyefold-down", 1.0), ("eyes/@-eye-eyefold-convex", 1.0),
                ("eyes/@-eye-height2-decr", 0.5)]),
    "brow_height": ([("eyebrows/eyebrows-trans-down", 0.6)], [("eyebrows/eyebrows-trans-up", 0.8)]),
    "mouth_width": ([("mouth/mouth-scale-horiz-decr", 1.0)], [("mouth/mouth-scale-horiz-incr", 1.1)]),
    "lip_fullness": ([("mouth/mouth-upperlip-height-decr", 1.0), ("mouth/mouth-lowerlip-height-decr", 1.0),
                      ("mouth/mouth-upperlip-volume-decr", 0.7), ("mouth/mouth-lowerlip-volume-decr", 0.7)],
                     [("mouth/mouth-upperlip-height-incr", 0.8), ("mouth/mouth-lowerlip-height-incr", 0.7),
                      ("mouth/mouth-upperlip-volume-incr", 0.8), ("mouth/mouth-lowerlip-volume-incr", 0.8)]),
    "lip_shape": ([("mouth/mouth-cupidsbow-decr", 1.3), ("mouth/mouth-angles-down", 0.35)],
                  [("mouth/mouth-cupidsbow-incr", 1.5), ("mouth/mouth-angles-up", 0.45)]),
    "ear_size": ([("ears/@-ear-scale-decr", 0.75)], [("ears/@-ear-scale-incr", 0.70)]),
    "ear_out": ([("ears/@-ear-wing-decr", 0.7)], [("ears/@-ear-wing-incr", 1.1)]),
    "shoulders": ([("torso/measure-shoulder-dist-decr", 1.4)], [("torso/measure-shoulder-dist-incr", 1.4)]),
    "hips": ([("hip/hip-scale-horiz-decr", 1.4)], [("hip/hip-scale-horiz-incr", 1.4)]),
    "leg_length": ([("legs/upperlegs-height-decr", 1.0), ("legs/lowerlegs-height-decr", 1.0)],
                   [("legs/upperlegs-height-incr", 1.0), ("legs/lowerlegs-height-incr", 1.0)]),
    "neck_length": ([("neck/neck-scale-vert-decr", 0.55)], [("neck/neck-scale-vert-incr", 0.5)]),

    # Тонкие настройки: видны в точном режиме, в сравнении двойников не участвуют.
    "head_width": ([("head/head-scale-horiz-decr", 0.6)], [("head/head-scale-horiz-incr", 0.6)]),
    "head_depth": ([("head/head-scale-depth-decr", 0.6)], [("head/head-scale-depth-incr", 0.6)]),
    "head_back": ([("head/head-back-scale-depth-decr", 0.8)], [("head/head-back-scale-depth-incr", 0.8)]),
    "face_oval": ([("head/head-square", 0.8)], [("head/head-oval", 0.8)]),
    "face_triangle": ([("head/head-triangular", 0.7)], [("head/head-invertedtriangular", 0.7)]),
    "forehead_slope": ([("forehead/forehead-trans-backward", 0.8)], [("forehead/forehead-trans-forward", 0.8)]),
    "forehead_bulge": ([("forehead/forehead-nubian-decr", 0.8)], [("forehead/forehead-nubian-incr", 0.8)]),
    "temples": ([("forehead/forehead-temple-decr", 1.0)], [("forehead/forehead-temple-incr", 1.0)]),
    "cheek_volume": ([("cheek/@-cheek-volume-decr", 0.9)], [("cheek/@-cheek-volume-incr", 0.9)]),
    "cheek_inner": ([("cheek/@-cheek-inner-decr", 1.0)], [("cheek/@-cheek-inner-incr", 1.0)]),
    "chin_height": ([("chin/chin-height-decr", 0.8)], [("chin/chin-height-incr", 0.8)]),
    "chin_cleft": ([], [("chin/chin-cleft-incr", 2.2)]),
    "jaw_drop": ([("chin/chin-jaw-drop-decr", 0.8)], [("chin/chin-jaw-drop-incr", 0.8)]),
    "prognathism": ([("chin/chin-prognathism-decr", 0.8)], [("chin/chin-prognathism-incr", 0.8)]),
    "eye_depth": ([("eyes/@-eye-push1-in", 1.0)], [("eyes/@-eye-push1-out", 1.0)]),
    "eye_height": ([("eyes/@-eye-trans-down", 0.8)], [("eyes/@-eye-trans-up", 0.8)]),
    "eye_open": ([("eyes/@-eye-height2-decr", 1.0)], [("eyes/@-eye-height2-incr", 1.0)]),
    "epicanthus": ([("eyes/@-eye-epicanthus-in", 1.0)], [("eyes/@-eye-epicanthus-out", 1.3)]),
    "eye_bags": ([], [("eyes/@-eye-bag-incr", 1.2), ("eyes/@-eye-bag-out", 0.6)]),
    "brow_ridge": ([("eyebrows/eyebrows-trans-backward", 0.9)], [("eyebrows/eyebrows-trans-forward", 0.9)]),
    "brow_angle": ([("eyebrows/eyebrows-angle-down", 1.0)], [("eyebrows/eyebrows-angle-up", 1.0)]),
    "nose_depth": ([("nose/nose-scale-depth-decr", 0.8)], [("nose/nose-scale-depth-incr", 0.8)]),
    "nose_height": ([("nose/nose-trans-down", 0.8)], [("nose/nose-trans-up", 0.8)]),
    "nose_volume": ([("nose/nose-volume-decr", 1.0)], [("nose/nose-volume-incr", 1.0)]),
    "nose_bridge_width": ([("nose/nose-width1-decr", 1.0), ("nose/nose-width2-decr", 0.8)],
                          [("nose/nose-width1-incr", 1.0), ("nose/nose-width2-incr", 0.8)]),
    "nose_tip_width": ([("nose/nose-point-width-decr", 1.8)], [("nose/nose-point-width-incr", 2.4)]),
    "nostrils": ([("nose/nose-nostrils-width-decr", 1.0)], [("nose/nose-nostrils-width-incr", 1.0)]),
    "nostril_flare": ([("nose/nose-flaring-decr", 1.0)], [("nose/nose-flaring-incr", 1.0)]),
    "nose_greek": ([("nose/nose-greek-decr", 1.7)], [("nose/nose-greek-incr", 1.3)]),
    "mouth_height": ([("mouth/mouth-trans-down", 0.6)], [("mouth/mouth-trans-up", 0.7)]),
    "mouth_forward": ([("mouth/mouth-trans-backward", 0.8)], [("mouth/mouth-trans-forward", 0.8)]),
    "mouth_corners": ([("mouth/mouth-angles-down", 0.9)], [("mouth/mouth-angles-up", 0.9)]),
    "upper_lip": ([("mouth/mouth-upperlip-height-decr", 1.0)], [("mouth/mouth-upperlip-height-incr", 1.0)]),
    "lower_lip": ([("mouth/mouth-lowerlip-height-decr", 1.0)], [("mouth/mouth-lowerlip-height-incr", 1.0)]),
    "philtrum": ([("mouth/mouth-philtrum-volume-decr", 2.8)], [("mouth/mouth-philtrum-volume-incr", 2.8)]),
    "laugh_lines": ([], [("mouth/mouth-laugh-lines-in", 1.7)]),
    "dimples": ([], [("mouth/mouth-dimples-in", 2.4)]),
    "ear_lobe": ([("ears/@-ear-lobe-decr", 1.0)], [("ears/@-ear-lobe-incr", 1.0)]),
    "ear_tilt": ([("ears/@-ear-rot-backward", 0.8)], [("ears/@-ear-rot-forward", 0.8)]),
    "ear_pointed": ([("ears/@-ear-shape-round", 1.0)], [("ears/@-ear-shape-pointed", 1.0)]),
    "neck_width": ([("neck/neck-scale-horiz-decr", 0.7)], [("neck/neck-scale-horiz-incr", 0.7)]),
    "torso_length": ([("torso/torso-scale-vert-decr", 0.5)], [("torso/torso-scale-vert-incr", 0.5)]),
    "chest_depth": ([("torso/torso-scale-depth-decr", 0.7)], [("torso/torso-scale-depth-incr", 0.7)]),
    "torso_vshape": ([("torso/torso-vshape-decr", 0.8)], [("torso/torso-vshape-incr", 0.8)]),
    "arm_length": ([("arms/measure-upperarm-length-decr", 0.8), ("arms/measure-lowerarm-length-decr", 0.8)],
                   [("arms/measure-upperarm-length-incr", 0.8), ("arms/measure-lowerarm-length-incr", 0.8)]),
    "hand_size": ([("hands/@-hand-scale-decr", 0.8)], [("hands/@-hand-scale-incr", 0.8)]),

    # Положение, наклон и выпирание отдельных частей.
    "eye_bulge": ([("eyes/@-eye-push2-in", 1.0)], [("eyes/@-eye-push2-out", 1.2)]),
    "eye_inner_corner": ([("eyes/@-eye-corner1-down", 0.9)], [("eyes/@-eye-corner1-up", 0.9)]),
    "eye_outer_corner": ([("eyes/@-eye-corner2-down", 0.9)], [("eyes/@-eye-corner2-up", 0.9)]),
    "eye_inner_open": ([("eyes/@-eye-height1-decr", 1.0)], [("eyes/@-eye-height1-incr", 1.0)]),
    "eye_outer_open": ([("eyes/@-eye-height3-decr", 1.0)], [("eyes/@-eye-height3-incr", 1.0)]),
    "lid_angle": ([("eyes/@-eye-eyefold-angle-down", 1.2)], [("eyes/@-eye-eyefold-angle-up", 1.2)]),
    "nose_forward": ([("nose/nose-trans-backward", 0.9)], [("nose/nose-trans-forward", 0.7)]),
    "nostril_angle": ([("nose/nose-nostrils-angle-down", 1.0)], [("nose/nose-nostrils-angle-up", 1.0)]),
    "septum": ([("nose/nose-septumangle-decr", 1.2)], [("nose/nose-septumangle-incr", 1.0)]),
    "nose_pinch": ([("nose/nose-compression-uncompress", 1.0)], [("nose/nose-compression-compress", 1.0)]),
    "mouth_tall": ([("mouth/mouth-scale-vert-decr", 1.0)], [("mouth/mouth-scale-vert-incr", 1.0)]),
    "lips_out": ([("mouth/mouth-scale-depth-decr", 0.6)], [("mouth/mouth-scale-depth-incr", 0.9)]),
    "upper_lip_middle": ([("mouth/mouth-upperlip-middle-down", 1.0)], [("mouth/mouth-upperlip-middle-up", 1.0)]),
    "cheek_height": ([("cheek/@-cheek-trans-down", 1.2)], [("cheek/@-cheek-trans-up", 1.2)]),
    # Слуховой проход закреплён в черепе, поэтому ухо почти не двигается.
    "ear_height": ([("ears/@-ear-trans-down", 0.25)], [("ears/@-ear-trans-up", 0.25)]),
    "ear_position": ([("ears/@-ear-trans-backward", 0.40)], [("ears/@-ear-trans-forward", 0.32)]),
    "head_forward": ([("head/head-trans-backward", 0.5)], [("head/head-trans-forward", 0.35)]),
    "neck_forward": ([("neck/neck-trans-backward", 0.8)], [("neck/neck-trans-forward", 0.6)]),
    "nape": ([("neck/neck-back-scale-depth-decr", 1.0)], [("neck/neck-back-scale-depth-incr", 1.0)]),
    "waist": ([("torso/measure-waist-circ-decr", 0.6)], [("torso/measure-waist-circ-incr", 0.6)]),
    "waist_height": ([("hip/hip-waist-down", 0.8)], [("hip/hip-waist-up", 0.8)]),

    # Полнота. Сам жир между местами делит core/src/fat.rs по маскам fat_places, здесь только то,
    # чего простым «больше или меньше» не показать: круглый живот, складка под подбородком.
    "belly": ([("stomach/stomach-tone-incr", 0.4)], []),
    "sides": ([], [("stomach/stomach-tone-decr", 0.6)]),
    "thighs": ([("legs/measure-thigh-circ-decr", 0.3)], [("legs/measure-thigh-circ-incr", 0.4)]),
    "buttocks": ([("buttocks/buttocks-volume-decr", 1.0)], [("buttocks/buttocks-volume-incr", 1.7)]),
    "limbs": ([("legs/measure-calf-circ-decr", 0.6)], [("legs/measure-calf-circ-incr", 1.1), ("legs/@-lowerleg-fat-incr", 1.0), ("arms/@-upperarm-fat-incr", 0.8)]),
    "face_fat": ([], [("neck/neck-double-incr", 0.7)]),
    "breast": ([("breast/female-young-averagemuscle-averageweight-mincup-averagefirmness", 1.0)],
               [("breast/female-young-averagemuscle-averageweight-maxcup-averagefirmness", 0.9)]),
    "leg_stance": ([("legs/@-leg-valgus-decr", 0.8)], [("legs/@-leg-valgus-incr", 0.8)]),
    "finger_length": ([("hands/@-hand-fingers-length-decr", 0.8)], [("hands/@-hand-fingers-length-incr", 0.8)]),
    "finger_width": ([("hands/@-hand-fingers-diameter-decr", 0.8)], [("hands/@-hand-fingers-diameter-incr", 0.8)]),

    # Старение: силу задаёт возраст и правила из core/src/aging.rs, а не сам ползунок.
    # Кости и усохшие ткани: глазницы шире, верхняя челюсть отступает, рот западает.
    "skin_aging": ([], [
        ("cheek/@-cheek-volume-decr", 1.1), ("cheek/@-cheek-inner-decr", 0.5), ("cheek/@-cheek-bones-incr", 0.22),
        ("forehead/forehead-temple-decr", 1.2), ("eyes/@-eye-push1-in", 1.3),
        ("mouth/mouth-trans-backward", 0.7), ("mouth/mouth-upperlip-height-decr", 0.7), ("mouth/mouth-lowerlip-height-decr", 0.7),
        ("mouth/mouth-upperlip-volume-decr", 0.6), ("mouth/mouth-lowerlip-volume-decr", 0.6),
        ("chin/chin-prominent-incr", 0.40), ("nose/nose-scale-vert-incr", 0.10), ("nose/nose-point-down", 0.07),
        ("nose/nose-nostrils-width-incr", 0.20),
        ("ears/@-ear-scale-incr", 0.10), ("neck/neck-scale-horiz-decr", 0.45),
        ("hands/@-hand-fingers-diameter-decr", 0.7), ("torso/measure-shoulder-dist-decr", 0.9),
        ("arms/measure-upperarm-circ-decr", 0.6), ("legs/measure-thigh-circ-decr", 0.45), ("legs/measure-calf-circ-decr", 0.5),
    ]),
    # Обвисание: щёки, брыли, подбородок, шея.
    "age_sag": ([], [
        ("cheek/@-cheek-trans-down", 1.4), ("cheek/@-cheek-inner-decr", 0.5), ("neck/neck-double-incr", 0.35),
        ("ears/@-ear-lobe-incr", 0.10), ("stomach/stomach-tone-decr", 0.5),
    ]),
    # Усталость: мешки, нависшие веки, опущенные уголки, складки от носа ко рту.
    "age_droop": ([], [
        ("eyes/@-eye-bag-incr", 1.4), ("eyes/@-eye-bag-out", 0.8), ("eyes/@-eye-eyefold-down", 1.3), ("eyes/@-eye-corner2-down", 0.75),
        ("eyebrows/eyebrows-trans-down", 0.5), ("mouth/mouth-angles-down", 0.75), ("mouth/mouth-laugh-lines-in", 0.85),
    ]),

    # Асимметрия: ниже середины сдвиг в одну сторону, выше в другую.
    "asym_brows": ([("asym/asym-brown-1-l", 1.0)], [("asym/asym-brown-1-r", 1.0)]),
    "asym_eyes": ([("asym/asym-eye-2-l", 0.7)], [("asym/asym-eye-2-r", 0.7)]),
    "asym_eye_size": ([("asym/asym-eye-6-l", 1.6)], [("asym/asym-eye-6-r", 1.6)]),
    "asym_nose": ([("asym/asym-nose-2-l", 1.0)], [("asym/asym-nose-2-r", 1.0)]),
    "asym_mouth": ([("asym/asym-mouth-1-l", 1.1)], [("asym/asym-mouth-1-r", 1.1)]),
    "asym_jaw": ([("asym/asym-jaw-3-l", 0.8)], [("asym/asym-jaw-3-r", 0.8)]),
    "asym_cheeks": ([("asym/asym-cheek-1-l", 1.0)], [("asym/asym-cheek-1-r", 1.0)]),
    "asym_ears": ([("asym/asym-ear-1-l", 0.8)], [("asym/asym-ear-1-r", 0.8)]),
}

# Общая стилизация: крупнее глаза, мягче черты. Добавляется всем.
STYLE = [
    ("eyes/@-eye-scale-incr", 0.55), ("eyes/@-eye-height2-incr", 0.12),
    ("mouth/mouth-angles-up", 0.42), ("cheek/@-cheek-inner-incr", 0.35),
    ("nose/nose-scale-horiz-decr", 0.12), ("mouth/mouth-scale-horiz-decr", 0.10),
]
# Половые различия черепа поверх тех, что уже есть в MakeHuman. У женщин лоб круглее, надбровья
# гладкие, подбородок острее; у мужчин надбровные дуги и углы челюсти выступают, лоб скошен.
SKULL = {
    "female": [("forehead/forehead-nubian-incr", 0.30), ("eyebrows/eyebrows-trans-backward", 0.35), ("chin/chin-width-decr", 0.30),
               ("chin/chin-bones-decr", 0.30), ("cheek/@-cheek-volume-incr", 0.15)],
    "male": [("eyebrows/eyebrows-trans-forward", 0.22), ("forehead/forehead-trans-backward", 0.18), ("chin/chin-width-incr", 0.35),
             ("chin/chin-bones-incr", 0.30), ("chin/chin-prominent-incr", 0.20), ("neck/neck-scale-horiz-incr", 0.20)],
}

# Чего нет в MakeHuman: мягкие вмятины и выпуклости на нейтральном лице.
# (центр, радиус по осям, сдвиг), справа и слева одинаково.
SAG = [
    ((0.44, 6.54, 0.92), (0.20, 0.18, 0.32), (0.030, -0.100, 0.010)),    # брыли
    ((0.30, 6.95, 1.20), (0.16, 0.18, 0.25), (0.010, -0.050, 0.020)),    # щека над складкой
    ((0.00, 6.19, 0.88), (0.22, 0.17, 0.26), (0.000, -0.075, 0.020)),    # складка под подбородком
    ((0.16, 5.98, 0.78), (0.09, 0.26, 0.16), (0.000, -0.015, 0.018)),    # тяжи на шее
    ((0.74, 3.98, 1.10), (0.56, 0.58, 0.70), (0.020, -0.420, 0.030)),    # грудь
    ((0.74, 4.70, 0.95), (0.50, 0.40, 0.50), (0.000, 0.000, -0.110)),    # верх груди становится площе
    ((0.00, 0.55, 1.10), (1.00, 0.55, 0.80), (0.000, -0.200, 0.110)),    # низ живота
]

# То же для дряхления: ямы под скулами, тяжи и складки на шее.
WITHER = [
    ((0.44, 6.86, 1.02), (0.13, 0.17, 0.25), (-0.055, 0.000, -0.045)),   # яма под скулой
    ((0.44, 6.40, 0.86), (0.15, 0.13, 0.28), (0.020, -0.085, 0.000)),    # брыли ниже
    ((0.11, 6.02, 0.80), (0.055, 0.30, 0.16), (0.000, -0.030, 0.075)),   # тяжи на шее
    ((0.00, 6.02, 0.80), (0.060, 0.28, 0.16), (0.000, 0.000, -0.050)),   # впадина между ними
]

# Дополнение к SLIDERS: (сдвиги ниже середины, выше середины).
BUMPS = {
    # Скуловая дуга, выступ скулы и впадина под ней.
    "cheekbones": ([((0.66, 7.12, 0.86), (0.22, 0.17, 0.36), (-0.056, 0.000, 0.000)),
                    ((0.46, 7.08, 1.10), (0.17, 0.14, 0.24), (-0.008, 0.000, -0.034)),
                    ((0.47, 6.84, 1.02), (0.16, 0.15, 0.25), (0.016, 0.000, 0.012))],
                   [((0.66, 7.12, 0.86), (0.22, 0.17, 0.36), (0.058, 0.000, 0.000)),
                    ((0.46, 7.08, 1.10), (0.17, 0.14, 0.24), (0.016, 0.004, 0.034)),
                    ((0.47, 6.84, 1.02), (0.16, 0.15, 0.25), (-0.030, 0.000, -0.022))]),
    # Углы нижней челюсти.
    "jaw_width": ([((0.60, 6.60, 0.58), (0.24, 0.24, 0.42), (-0.062, 0.008, 0.000))],
                  [((0.60, 6.58, 0.55), (0.24, 0.22, 0.40), (0.058, -0.006, 0.000))]),
    # «Пивной» живот твёрдый: круглая выпуклость с верхом под рёбрами, без складки внизу.
    "belly": ([], [((0.00, 2.00, 1.20), (1.30, 1.45, 1.50), (0.000, 0.080, 1.000)),
                   ((0.00, 0.25, 1.10), (1.15, 0.80, 1.20), (0.000, -0.260, 0.480)),
                   ((0.95, 1.70, 0.75), (0.70, 1.30, 0.80), (0.300, 0.000, 0.120))]),
    "skin_aging": ([], WITHER),
    "age_sag": ([], SAG),
}


def sides(spec):
    """Раскрывает «@» в пару l и r."""
    for name, strength in spec:
        for side in ("l", "r") if "@" in name else ("",):
            yield name.replace("@", side), strength

"""Общее для расчётов лица: наши головы без волос, точки на них, источники из сети.

Источники, обе лицензии разрешают брать и менять с указанием авторов:
- средние головы по томографии, TemplateFlow: ICBM152 2009c (Фонов и др., 2011) и fsaverage (Фишль и др., 1999);
- средние лица молодых и обзор обмеров: Gugliotta, Marcolin и др., 2026, J Clin Med 15:7518, CC BY, PMC13666107.
В репозитории лежат только числа, снятые с них. Сами файлы скачиваются в .cache и в git не попадают.
"""
import os
import pickle
import sys
import urllib.request
from pathlib import Path

import numpy as np

HERE = Path(__file__).parent
ROOT = HERE.parents[1]
CACHE = HERE / ".cache"
MODEL = ROOT / "инструменты" / "модель"
sys.path[:0] = [str(HERE), str(MODEL)]
os.chdir(MODEL)

import build  # noqa: E402
import face  # noqa: E402
import living_head  # noqa: E402
import makehuman as mh  # noqa: E402

ARTICLE = "https://pmc-oa-opendata.s3.amazonaws.com/PMC13666107.1/jcm-15-07518-"
SCANS = "https://templateflow.s3.amazonaws.com/"
SEXES = ("female", "male")


def fetched(url):
    """Файл из сети. Скачивается один раз."""
    path = CACHE / url.rsplit("/", 1)[1]
    if not path.exists():
        CACHE.mkdir(exist_ok=True)
        path.write_bytes(urllib.request.urlopen(url, timeout=300).read())
    return path


def heads(cheeks=True):
    """Нейтральная голова, сдвиги всех основ и уголки глаза. cheeks: вместе со щеками и челюстью из таблицы."""
    path = CACHE / "тела.pickle"                             # тела считаются полминуты, лица каждый раз заново
    if not path.exists():
        CACHE.mkdir(exist_ok=True)
        path.write_bytes(pickle.dumps(build.bodies()))
    here, socket, shapes, corners = pickle.loads(path.read_bytes())
    sides = living_head.sides
    if not cheeks:
        living_head.sides = lambda points, marks, sex, k: np.zeros_like(points)
    at, out = build.faces(here, socket, shapes, corners)
    living_head.sides = sides
    return here, at, out, corners


class Head:
    """Одна взрослая основа в миллиметрах живого человека. Начало в середине козелка уха: вбок, вверх, вперёд."""

    def __init__(self, heads_, sex, kind="european", age="young"):
        here, at, shapes, corners = heads_
        own = {k: shapes[f"{k}-{sex}-{age}"] for k in ("asian", "african")}
        own["european"] = -sum(own.values())
        self.sex, self.marks = sex, face.Marks(here, corners, build.mouth_rings()[1])
        points = at + shapes[f"base-{sex}-{age}"] + own[kind]
        self.p = (points - points[self.marks.tragus].mean(0) * [0, 1, 1]) * face.MM[sex] / face.BIG
        q = build.triangles(mh.quads("body"))
        near = (here[:, 1] > 5.25) & (np.abs(here[:, 0]) < 1.15)  # голова и шея: плечи закрыли бы профиль
        self.triangles = q[(q < 13380).all(1) & near[q].all(1)]
        self.ears = mh.uv_mask("ears")

    def spots(self):
        """Точки лица: имя из face.Marks или из словаря антропологов -> место."""
        m, p = self.marks, self.p
        out = {name: p[getattr(m, name)] for name in ("brow", "root", "tip", "base", "upper", "line", "lower", "fold", "chin", "low", "throat")}
        ear, wing = p[m.ear], p[m.wings]
        return out | dict(mouth=p[m.mouth], wing=wing[np.argmax(wing[:, 0])], tragus=p[m.tragus].mean(0), lobe=ear[np.argmin(ear[:, 1])], inner=p[m.inner], outer=p[m.outer])

    def brow_line(self, up):
        """Кожа лба на середине, на столько миллиметров выше переносицы."""
        m, p = self.marks, self.p
        root = p[m.root]
        mid = sorted((v for v in m.middle if p[v, 1] > root[1] + 2 and p[v, 2] > 60), key=lambda v: p[v, 1])
        return np.array([0, root[1] + up, np.interp(root[1] + up, p[mid, 1], p[mid, 2])])

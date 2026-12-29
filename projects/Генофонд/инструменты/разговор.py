"""Собирает личную страницу «Разговор о Генофонде» из ДИАЛОГ.md: тот же текст, а картинки и вложения стоят рядом с репликами.

    python3 инструменты/разговор.py папка-с-вложениями

Результат: `сборка/разговор`. Вложения владельца (чужие фото, снимки экрана) в git не лежат, поэтому их папку указываем руками. Чего в ней нет,
то остаётся на странице с прошлого раза: публикуй в режиме patch. Как обновить страницу: KNOWLEDGE.md, «Сборка в облаке».
"""
import html
import re
import shutil
import sys
from pathlib import Path
from urllib.parse import quote

from PIL import Image

PROJECT = Path(__file__).resolve().parent.parent
PAGE = "https://claude.ai/artifact/1dXRuytdQ2ptGKghQBYLbr"
GITHUB = "https://github.com/Andomsky/Workspace/blob/ccr-c5ad77fd-kt5sf8/"

# Разделы по номерам в ДИАЛОГ.md: якорь и короткое имя в меню.
SECTIONS = [("idea", "Замысел"), ("doubles", "Двойники"), ("genes", "Гены"), ("editor", "Редактор"), ("conflicts", "Допрос"), ("clothes", "Одежда"),
            ("belly", "Полнота"), ("faces", "Лица"), ("program", "Программа"), ("second", "Вторая порция"), ("third", "Волосы и дети"),
            ("touch", "Живот и касание"), ("order", "Порядок"), ("hands", "Руки"), ("own", "Свой человек"), ("compare", "Лица и CK3"),
            ("waist", "Силуэт"), ("nature", "Пределы"), ("neck", "Шея")]

# Картинки проекта: имя файла на странице и подпись.
OURS = {
    "старение": ("aging", "Старение трёх человек, от молодости до глубокой старости."),
    "глаза-и-ресницы": ("eyes", "Глаза и рисованные ресницы, мужские и женские."),
    "типы-полноты": ("fat-types", "Типы полноты и живот в разном возрасте."),
    "живот-и-ремень": ("belt", "Ремень ровный, живот лежит поверх, у самого полного ремня нет."),
    "пересадка-носа": ("nose", "Пересадка носа: лицо подстраивается, у ребёнка нос средний."),
    "случайные-люди-было": ("people-before", "Было: первые случайные люди, без отбора."),
    "случайные-люди-стало": ("people", "Стало: случайные люди трёх народов."),
    "причёски": ("hair", "Причёски: общие, трёх народов и современные."),
    "бороды": ("beards", "Бороды и усы по народам."),
    "облысение": ("balding", "Облысение по возрасту и генам."),
    "дети": ("children", "Дети от года до взрослых."),
    "тело": ("body", "Волосы на теле, возраст, горб, детский комбинезон."),
    "контуры-живота": ("belly-outlines", "Контуры животов, снятые с фото."),
    "руки": ("hands-now", "Руки по обмерам живых людей."),
    "тело-по-слоям": ("layers", "Скелет, мышцы, жир и кожа: как меняется тело."),
    "альбинизм-и-косоглазие": ("albinism", "Альбинизм и косоглазие."),
    "губы": ("lips", "Виды губ."),
}

# Вложения владельца и листы, которых нет в git: якорь, подпись, файлы с шириной и высотой.
THEIRS = {
    "form-answers": ("Ответы владельца на форму.", [("answers-1.jpg", 907, 2000), ("answers-2.jpg", 907, 2000), ("answers-3.jpg", 907, 2000)]),
    "photos-age": ("Образец морщин «как трещины».", [("age-1.jpg", 611, 900), ("age-2.jpg", 342, 512)]),
    "photos-belt": ("Образцы живота и пояса. На последнем фото пояс отмечен красной линией.",
                    [("belt-1.jpg", 520, 780), ("belt-2.jpg", 401, 520), ("belt-3.jpg", 532, 641), ("belt-4.jpg", 800, 541), ("belt-5.jpg", 744, 992)]),
    "photo-suit": ("Образец закрытого комбинезона.", [("suit.jpg", 640, 830)]),
    "photos-bellies": ("Образцы больших животов.", [("belly-1.jpg", 642, 350), ("belly-2.jpg", 240, 320), ("belly-3.jpg", 320, 320)]),
    "drawing-belly": ("Рисунок владельца: живот сбоку и спереди.", [("belly-drawing.jpg", 640, 830)]),
    "red-line": ("Правка владельца: каким должен быть живот сбоку. Сами тела старые.", [("red-line.jpg", 1100, 892)]),
    "cloth-fold": ("Нависание ткани, похожее на дефект.", [("cloth-fold.jpg", 375, 1080)]),
    "phone-28": ("Восемь снимков с телефона, 28 декабря. Дефекты с них исправлены.", [("phone-28.jpg", 1384, 1508)]),
    "old-man-29": ("Старик, у которого грудь висела лоскутом, 29 декабря. Исправлено.", [("old-man-29.jpg", 1384, 750)]),
    "photos-torsos": ("Образцы: люди разного сложения.", [("torso-1.jpg", 1000, 667), ("torso-2.jpg", 1000, 1020), ("torso-3.jpg", 636, 382), ("torso-4.jpg", 610, 610)]),
    "ck3": ("Лица, причёски и бороды из CK3.", [("ck3-1.jpg", 1300, 740), ("ck3-2.jpg", 400, 400), ("ck3-3.jpg", 1300, 731), ("ck3-4.jpg", 1300, 731), ("ck3-5.jpg", 1300, 949)]),
    "ck3-queen": ("Королева из CK3: фигура в одежде.", [("queen.jpg", 878, 1200)]),
    "silhouettes": ("Силуэты от полной до худой.", [("silhouettes.jpg", 514, 379)]),
    "photos-waist": ("Образцы самой тонкой талии.", [("waist-1.jpg", 960, 960), ("waist-2.jpg", 960, 960), ("waist-3.jpg", 1000, 1174)]),
    "defects-29": ("Дефекты при выкрученных ползунках, 29 декабря. Исправлены.", [("defects-29.jpg", 1384, 750)]),
    "photo-back": ("Самые покатые плечи: ниже не бывает.", [("back.jpg", 640, 480)]),
    "sheets-29": ("Проверочные листы с телами, 29 декабря. Исправлено.", [("sheets-29.jpg", 1396, 2038)]),
    "photo-old": ("Как держит голову горбатый старик.", [("old-photo.jpg", 640, 401), ("caricature.jpg", 740, 681)]),
    "neck-sheet": ("Старики и шея: сверху было, снизу стало.", [("neck.jpg", 1700, 728)]),
    "limbs-sheet": ("Руки и ноги на краях ползунков и пределы живых людей.", [("limbs.jpg", 1700, 1076)]),
}
ROWS = {"Владелец": "owner", "Claude": "claude", "Решили": "agreed", "Отброшено": "dropped", "Заменено": "changed"}


def picture(files, anchor, caption):
    shots = "".join(f'<button type="button" data-src="img/{n}"><img src="img/{n}" width="{w}" height="{h}" alt="" loading="lazy"></button>' for n, w, h in files)
    return f'<figure id="{anchor}">{shots}<figcaption>{html.escape(caption)}</figcaption></figure>'


class Text:
    """Строка из markdown в html. Картинки, на которые она ссылается, копятся в `figures`."""

    def __init__(self, out):
        self.out, self.shown, self.figures = out, set(), []

    def show(self, anchor, files, caption, words):
        if anchor not in self.shown:
            self.shown.add(anchor)
            self.figures.append(picture(files, anchor, caption))
        return f'<a href="#{anchor}" data-show="{anchor}">{words}</a>'

    def link(self, found):
        words, to = found[1], html.unescape(found[2])
        if to.startswith(PAGE + "#"):
            caption, files = THEIRS[to.split("#")[1]]
            return self.show(to.split("#")[1], files, caption, words)
        if to.startswith("картинки/"):
            source = PROJECT / to
            name, caption = OURS[source.stem]
            shutil.copy(source, self.out / "img" / (name + source.suffix))
            size = Image.open(source).size if source.suffix != ".svg" else [round(float(v)) for v in re.search(r'viewBox="0 0 ([\d.]+) ([\d.]+)"', source.read_text(encoding="utf-8")).groups()]
            return self.show(name, [(name + source.suffix, *size)], caption, words)
        if to.startswith("#"):
            to = "#next"
        elif not to.startswith("https://"):
            path, _, mark = to.partition("#")
            to = GITHUB + quote("CLAUDE.md" if path == "../../CLAUDE.md" else "projects/Генофонд/" + path) + ("#" + quote(mark) if mark else "")
        return f'<a href="{html.escape(to)}">{words}</a>'

    def line(self, text):
        text = html.escape(text.strip(), quote=False)
        text = re.sub(r"`([^`]+)`", r"<code>\1</code>", text)
        text = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", text)
        text = re.sub(r"\[([^\]]+)\]\(([^)]+)\)", self.link, text)
        return re.sub(r"(\d) (?=(?:мм|см|кг|лет|года?|декабря|копий|черт|человек|жителей|живых)\b)", "\\1\u00a0", text)

    def items(self, text):
        """Отброшенное и заменённое: пункты через точку с запятой, причина в скобках в конце."""
        out = []
        for item in re.split(r";\s+(?![^(]*\))", text.strip().rstrip(".")):
            what, why = re.fullmatch(r"(.*?)(?: \(([^()]*(?:\([^()]*\)[^()]*)*)\))?", item, re.S).groups()
            out.append(f"<li><s>{self.line(what)}</s>" + (f" <span>{self.line(why)}</span>" if why else "") + "</li>")
        return "<ul>" + "".join(out) + "</ul>"


def rows(text, blocks, plan=False):
    """Абзацы раздела в строки «кто сказал — что сказал»."""
    out = []                                             # [вид, имя, html]
    for block in blocks:
        quoted = block.startswith("> ")
        block = block[2:] if quoted else block
        head = re.match(r"\*\*([^*:]+?):?\*\*( \([^)]*\))?:? ?(.*)", block, re.S)
        if head and (head[1] in ROWS or plan):
            kind, body = ROWS.get(head[1], "plan"), head[3].strip()
            if quoted:
                body = text.items(body)
            elif body:
                aside = f"<i>{head[2].strip(' ()').capitalize()}.</i> " if head[2] else ""
                body = f"<p>{aside}{text.line(body[0].upper() + body[1:])}</p>"
            out.append([kind, head[1], body])
        elif re.match(r"(- |1\. )", block):
            tag = "ul" if block.startswith("- ") else "ol"
            out[-1][2] += f"<{tag}>" + "".join(f"<li>{text.line(i)}</li>" for i in re.split(r"\n(?:- |\d+\. )", "\n" + block)[1:]) + f"</{tag}>"
        else:
            out[-1][2] += f"<p>{text.line(block)}</p>"
        out[-1][2] += "".join(text.figures)
        text.figures = []
    return "".join(f'<div class="row {kind}"><h3>{name}</h3><div>{body}</div></div>' for kind, name, body in out)


def main(theirs):
    out = PROJECT / "сборка" / "разговор"
    shutil.rmtree(out, ignore_errors=True)
    (out / "img").mkdir(parents=True)
    text = Text(out)
    top, *parts = re.split(r"^## ", (PROJECT / "ДИАЛОГ.md").read_text(encoding="utf-8"), flags=re.M)
    title, *intro = [b.strip() for b in top.split("\n\n") if b.strip()]
    intro[-1] = intro[-1][:intro[-1].index("Фото и снимки, которые присылал")] + "Картинки и фото стоят рядом с репликами, нажмите, чтобы увеличить."
    intro.append("Тот же текст лежит в проекте: [ДИАЛОГ.md](ДИАЛОГ.md).")
    menu, sections = [], []
    for part in parts:
        name, _, body = part.partition("\n")
        blocks = [b.strip() for b in body.split("\n\n") if b.strip()]
        number = re.match(r"(\d+)\. (.+?)(?: \((.*декабря.*)\))?$", name.strip())
        if number:
            anchor, short = SECTIONS[int(number[1]) - 1]
            when = f"<small>{number[3][0].upper() + number[3][1:]}</small>" if number[3] else ""
            sections.append(f'<section id="{anchor}"><h2>{html.escape(number[2])}{when}</h2>{rows(text, blocks)}</section>')
        elif name.startswith("Коротко"):
            anchor, short = "short", "Коротко"
            facts = re.findall(r"- \*\*(.+?)\.\*\* (.+)", body)
            sections.append('<section id="short" class="facts">' + "".join(f"<div><h2>{a}</h2><p>{text.line(b)}</p></div>" for a, b in facts) + "</section>")
        else:
            anchor, short = "next", "Что дальше"
            sections.append(f'<section id="next"><h2>{html.escape(name.strip())}</h2>{rows(text, blocks, plan=True)}</section>')
        menu.append(f'<a href="#{anchor}">{short}</a>')
    page = (Path(__file__).parent / "разговор.html").read_text(encoding="utf-8")
    for key, value in {"title": text.line(title[2:]), "intro": "".join(f"<p>{text.line(p)}</p>" for p in intro), "nav": "".join(menu), "sections": "\n".join(sections)}.items():
        page = page.replace(f"@@{key}@@", value)
    (out / "index.html").write_text(page, encoding="utf-8")
    missing = []
    for name, width, height in [f for _, files in THEIRS.values() for f in files] + [("faces.webp", 2000, 436)]:
        if (theirs / name).exists():
            assert Image.open(theirs / name).size == (width, height), f"{name}: размер в списке {width}×{height}, а у файла {Image.open(theirs / name).size}"
            shutil.copy(theirs / name, out / "img" / name)
        else:
            missing.append(name)
    print(f"{out}: {len(sections)} разделов, картинок {len(list((out / 'img').iterdir()))}. Останутся с прошлого раза: {', '.join(missing) or 'нет'}")


if __name__ == "__main__":
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/нет"))

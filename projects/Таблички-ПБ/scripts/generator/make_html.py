#!/usr/bin/env python3
"""Собирает «Генератор.html» (офлайн, без установки) и zip-архив для рабочего ПК.

Генератор — перенос build.py на JavaScript: правила и геометрия берутся отсюда же
(из build.py), шаблон оформления — из примера SVG, шрифт фамилий — подмножество
DejaVu Sans (свободная лицензия, текст лицензии кладётся в архив).

Запуск из папки проекта:  python3 scripts/generator/make_html.py
Результат:
  инструменты/Генератор.html             — в git;
  .cache/Таблички-ПБ-рабочий-ПК.zip      — архив (в git не кладём, большой).
"""
import base64
import io
import json
import re
import sys
import zipfile
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from lxml import etree

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import build as B  # noqa: E402

ROOT = B.ROOT
TOOLS = ROOT / 'инструменты'
HTML_OUT = TOOLS / 'Генератор.html'
ZIP_OUT = B.CACHE / 'Таблички-ПБ-рабочий-ПК.zip'
DEJAVU_LICENSE = Path('/usr/share/doc/fonts-dejavu-core/copyright')


def font_b64():
    """Подмножество DejaVu Sans: латиница, кириллица, цифры, знаки. Переименовано в PBNames."""
    opts = subset.Options()
    opts.flavor = 'woff'
    opts.name_IDs = ['*']
    opts.layout_features = ['*']
    font = TTFont(str(B.DEJAVU))
    unicodes = (list(range(0x20, 0x7F)) + list(range(0xA0, 0x100)) + list(range(0x400, 0x460))
                + list(range(0x2010, 0x2028)) + [0x2116])
    s = subset.Subsetter(opts)
    s.populate(unicodes=unicodes)
    s.subset(font)
    for rec in font['name'].names:
        if rec.nameID in (1, 4, 6, 16):
            rec.string = 'PBNames' if rec.nameID != 6 else 'PBNames-Regular'
    buf = io.BytesIO()
    font.flavor = 'woff'
    font.save(buf)
    return base64.b64encode(buf.getvalue()).decode()


def svg_head():
    """Шапка SVG ровно как в build.py, со вставками __PAGES__ и __DOCNAME__."""
    tree, static = B.load_template()
    dummy = [dict(header='X', title='X', lines=None, size=None, cat='', cls='', person='')]
    svg = B.build_svg(dummy, tree, static)
    head = svg[len('<?xml version="1.0" encoding="UTF-8" standalone="no"?>\n'):]
    head = head[:head.index('\n<g id="plate1"')]
    head, n = re.subn(r'<inkscape:page x="0"[^>]*id="page1"/>', '__PAGES__', head)
    assert n == 1, 'не нашёл страницу-образец в шапке'
    head = head.replace(f'sodipodi:docname="{B.OUT_NAME}.svg"', 'sodipodi:docname="__DOCNAME__"')
    assert '__DOCNAME__' in head
    return head, static


def config():
    return dict(
        HDR=B.HDR, TTL=B.TTL, TWO={str(k): v for k, v in B.TWO.items()}, VAL=B.VAL,
        VAL_SIZE=B.VAL_SIZE, NAME=B.NAME, NAME_INLINE=B.NAME_INLINE,
        NAME_CENTER_X=B.NAME_CENTER_X, BLUE=B.BLUE, TITLE_MAX_W=B.TITLE_MAX_W,
        PAGE_STEP=int(B.PAGE_STEP), PAGE_W=int(B.PAGE_W), PAGE_H_STR=f'{B.PAGE_H}',
        special=B.SPECIAL)


def js(obj):
    # </script> внутри данных не должен закрыть тег
    return json.dumps(obj, ensure_ascii=False).replace('</', '<\\/')


def make_html():
    head, static = svg_head()
    t = (HERE / 'template.html').read_text(encoding='utf-8')
    rep = {
        '__FONT__': font_b64(),
        '__CONFIG__': js(config()),
        '__STATIC__': js(static),
        '__HEAD__': js(head),
        '__TEMPLATE_NAME__': B.TEMPLATE.name,
        '__OUT_NAME__': B.OUT_NAME,
        '__SECTIONS__': ', '.join(sorted(B.SECTIONS)),
        '__ABBR__': ', '.join(B.HEADER_ABBR),
    }
    for k, v in rep.items():
        assert k in t, k
        t = t.replace(k, v)
    TOOLS.mkdir(exist_ok=True)
    HTML_OUT.write_text(t, encoding='utf-8')
    return HTML_OUT


INSTRUCTION = '''ТАБЛИЧКИ ПБ — КАК ПОЛЬЗОВАТЬСЯ НА РАБОЧЕМ ПК
(ничего устанавливать не нужно: нужны Chrome или Edge и Inkscape)

1. Распакуйте архив в любую папку.
2. Откройте «Генератор.html» двойным щелчком (откроется в Chrome/Edge).
   Интернет не нужен, файл никуда ничего не отправляет.
3. Нажмите «1. Выбрать Excel…» и выберите перечень (как «исходники/таблички.xlsx»:
   строки-разделы «Участок … УРЛ», шапка «НАИМЕНОВАНИЕ ПОМЕЩЕНИЯ | КАТЕГОРИЯ |
   КЛАСС | Ответственный», затем строки помещений).
4. Проверьте таблицу. Красные строки — текст не влезает, жёлтые — проверить
   (например, длинное название разбито на 2 строки автоматически). Любую ячейку
   можно исправить прямо в таблице; ниже сразу видны все таблички.
5. Нажмите «2. Скачать SVG» — получите один многостраничный SVG.
6. PDF (основной путь, точный размер 1698×1131 pt): откройте SVG в Inkscape →
   Файл → Сохранить копию… → тип «Portable Document Format (*.pdf)» → Сохранить.
   В Inkscape 1.2 и новее все страницы попадают в один PDF, шрифты встраиваются.
   Или командой:  inkscape --export-type=pdf --export-filename="Таблички.pdf" "Таблички.svg"
7. Запасной путь без Inkscape: «3. Печать в PDF» → принтер «Сохранить как PDF»,
   поля «Нет». Размер страницы получится 1698×1131,12 pt (браузер округляет).

ЧТО В АРХИВЕ
  Генератор.html            — генератор (правила и оформление вшиты).
  исходники/                — Excel-перечень и пример (SVG, PDF).
  результат/                — готовые SVG и PDF по этому перечню (60 табличек).
  ПРОМПТ-для-других-ИИ.md   — промпт, чтобы повторить задачу с другим ИИ.
  Правила-и-знания.md       — все принятые решения и технические находки.
  шрифты/DejaVu-LICENSE.txt — лицензия шрифта фамилий, вшитого в генератор.

ЕСЛИ ЧТО-ТО НЕ ТАК
  • Имена файлов в архиве «кракозябрами» — распакуйте через 7-Zip.
  • «Браузер слишком старый» — нужен Chrome/Edge 2022 года или новее.
  • Новый перечень с другими участками: «Правила разбора Excel» в генераторе —
    там списки участков и аббревиатур для заголовка.
  • Фамилии и значения категорий в SVG не имеют явного шрифта (как в примере):
    Inkscape рисует их своим шрифтом по умолчанию (у автора примера DejaVu Sans).
'''


def make_zip(html_path):
    files = {
        'Генератор.html': html_path,
        'ПРОМПТ-для-других-ИИ.md': ROOT / 'ПРОМПТ-для-других-ИИ.md',
        'Правила-и-знания.md': ROOT / 'KNOWLEDGE.md',
        'шрифты/DejaVu-LICENSE.txt': DEJAVU_LICENSE,
    }
    for d in ('исходники', 'результат'):
        for f in sorted((ROOT / d).iterdir()):
            if f.is_file() and f.name != 'README.md':
                files[f'{d}/{f.name}'] = f
    B.CACHE.mkdir(exist_ok=True)
    with zipfile.ZipFile(ZIP_OUT, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for arc, src in files.items():
            z.write(src, 'Таблички-ПБ/' + arc)
        z.writestr('Таблички-ПБ/ИНСТРУКЦИЯ.txt', INSTRUCTION.replace('\n', '\r\n').encode('utf-8-sig'))
    return ZIP_OUT


if __name__ == '__main__':
    h = make_html()
    z = make_zip(h)
    print(f'{h}  ({h.stat().st_size // 1024} КБ)\n{z}  ({z.stat().st_size // 1024} КБ)')

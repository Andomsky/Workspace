#!/usr/bin/env python3
"""Генерация табличек ПБ: один многостраничный SVG и один PDF.

Источники (только файлы пользователя):
  исходники/таблички.xlsx  — перечень, порядок, данные;
  исходники/*.svg          — пример: страница 1 служит шаблоном оформления.

Запуск из папки проекта:  python3 scripts/build.py
Правила разбора Excel и оформления описаны в KNOWLEDGE.md (решения 2026-12-11).
"""
import hashlib
import html
import json
import os
import re
import shutil
import subprocess
import sys
import urllib.request
from pathlib import Path

import openpyxl
from lxml import etree
from PIL import ImageFont

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / 'исходники'
OUT = ROOT / 'результат'
CACHE = ROOT / '.cache'
XLSX = SRC / 'таблички.xlsx'
TEMPLATE = SRC / 'Таблички на двери пожарка-ЦРПС Вигберг Помещения.svg'
OUT_NAME = 'Таблички пожарка'

NS = {'svg': 'http://www.w3.org/2000/svg',
      'inkscape': 'http://www.inkscape.org/namespaces/inkscape',
      'sodipodi': 'http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd'}
SVGNS = '{%s}' % NS['svg']

# --- Геометрия страницы (из примера) -------------------------------------
PAGE_W, PAGE_H, PAGE_STEP = 1698.0, 1131.0001, 1708.0
# Элементы страницы 1 примера, которые не меняются (в порядке документа берутся сами).
STATIC_IDS = ['text5098', 'text5104', 'text5108', 'path5110', 'path5112', 'path5114',
              'path5116', 'text5136', 'text5136-7', 'path5138', 'path5140', 'path5142',
              'path5144', 'path5146', 'path5148', 'text5152', 'text5156', 'path5158',
              'path5160']
BLUE = '#0066cc'
TITLE_MAX_W = 1600      # шире этого однострочное название в 70px не ставим
NAME_CENTER_X = 848.5   # центр фамилий на странице 1 примера (замер)

# Заголовок (участок): text1035-6 страницы 1
HDR = dict(x=2513.1587, y=566.58319, tx=-2483.4621, ty=-40.035671, inline=1660.05, size=90)
# Название в одну строку: text5086 страницы 1 (первая строка пустая, текст во второй)
TTL = dict(x=2513.1587, y0=566.58319, y1=654.08321, tx=-2484.6401, ty=-53.417935,
           inline=1660.05, size=70)
# Название в 2 строки: по примеру «абразивные круги» (60px) и «ОТНиЗиС» (50px)
TWO = {60: dict(x=2513.1587, y0=566.58319, y1=654.08321, y2=733.27021,
                tx=-2500.856, ty=-120.57228, inline=1660.05),
       50: dict(x=2513.1587, y0=566.58319, y1=654.08321, y2=724.14691,
                tx=-2571.933, ty=-120.65297, inline=1859.98)}
# Двустрочные названия поднимаем (решение 2026-12-11): верх прописных первой
# строки = верх прописных заголовка; нижний блок остаётся как на странице 1.
CAP = 1466 / 2048       # высота прописных Arial (глиф «Р»)
HDR_TOP = HDR['y'] + HDR['ty'] - CAP * HDR['size']
for _size, _g in TWO.items():
    _g['ty'] = HDR_TOP + CAP * _size - _g['y1']
# Значения категории/класса: text5166 / text5178 страницы 1 (выравнивание влево)
VAL = [dict(x=936.92371, y=694.30225), dict(x=939.836, y=793.36304)]
VAL_SIZE = 68.0315
# Фамилии: text5192 / text5192-9 страницы 1
NAME = [dict(x=594.7182, y=1088.3402, ty=-130.40978),
        dict(x=594.7182, y=1088.3402, ty=2.6484563)]
NAME_INLINE = 995.665

# --- Шрифты --------------------------------------------------------------
ARIAL_URL = ('https://sourceforge.net/projects/corefonts/files/the%20fonts/final/'
             'arial32.exe/download')
ARIAL_SHA256 = '85297a4d146e9c87ac6f74822734bdee5f4b2a722d7eaa584b7f2cbf76f478f6'
DEJAVU = Path('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf')

# --- Разбор Excel --------------------------------------------------------
SECTIONS = {'УРЛ', 'УКРТ', 'УРВ'}          # участок раздела = последнее слово строки-раздела
HEADER_ABBR = ['ЦРПиК УРП', 'УКРТ', 'УРЛ', 'УРВ', 'РСУ', 'МЭУ']  # уходят в заголовок
# Особые строки: ключ = начало названия в Excel (без учёта регистра и пробелов)
SPECIAL = {
    'склад отнизис': dict(header=None, size=50, lines=[
        'СКЛАД ОТДЕЛА ТЕХНИЧЕСКОГО НАДЗОРА И ЭКСПЛУАТАЦИИ', 'ЗДАНИЙ И СООРУЖЕНИЙ']),
    'производственное помещение для испытания абразивных кругов мэу': dict(
        header=None, size=60, lines=['ПРОИЗВОДСТВЕННОЕ ПОМЕЩЕНИЕ ДЛЯ',
                                     'ИСПЫТАНИЯ АБРАЗИВНЫХ КРУГОВ МЭУ']),
    'автоматическая установка пожаротушени': dict(header=None, size=60, lines=[
        'АВТОМАТИЧЕСКАЯ УСТАНОВКА ПОЖАРОТУШЕНИЯ', 'ОБСЛУЖИВАЮЩАЯ ОРГАНИЗАЦИЯ РМСТ «НЭР»']),
    'выведено из эксплуатации доступ запрещен': dict(header=None, size=60, lines=[
        'ВЫВЕДЕНО ИЗ ЭКСПЛУАТАЦИИ,', 'ДОСТУП ЗАПРЕЩЕН']),
    'отделение промывки главных резервуаров': dict(header=None, size=60, lines=[
        'ОТДЕЛЕНИЕ ПРОМЫВКИ', 'ГЛАВНЫХ РЕЗЕРВУАРОВ']),
    'участок по ремонту вагонов производственный цех': dict(
        header='УЧАСТОК ПО РЕМОНТУ ВАГОНОВ', title='ПРОИЗВОДСТВЕННЫЙ ЦЕХ'),
}


def norm(s):
    return re.sub(r'\s+', ' ', str(s or '')).strip()


def upper(s):
    return s.upper().replace('ЦРПИК', 'ЦРПиК')


def quotes(s):
    return re.sub(r'"([^"]*)"', r'«\1»', s)


def fio(s):
    """«В.С. Панасенко» -> «Панасенко В.С.»"""
    s = norm(s)
    if not s:
        return ''
    m = re.fullmatch(r'((?:[А-ЯЁ]\.\s*)+)\s*([А-ЯЁ][а-яё-]+)', s)
    if not m:
        sys.exit(f'Не разобрал ФИО ответственного: {s!r}')
    return f'{m.group(2)} {m.group(1).replace(" ", "")}'


def value(v):
    if v is None:
        return ''
    if isinstance(v, float) and v.is_integer():
        v = int(v)
    return norm(v)


def read_plates():
    ws = openpyxl.load_workbook(XLSX).active
    section, plates = None, []
    for row in ws.iter_rows(min_row=1):
        a = norm(row[0].value)
        if not a:
            continue
        if all(c.value is None for c in row[1:4]) and a.split()[-1] in SECTIONS:
            section = a.split()[-1]
            continue
        if a.upper() == 'НАИМЕНОВАНИЕ ПОМЕЩЕНИЯ':
            continue
        if section is None:
            sys.exit(f'Строка {row[0].row} до первого раздела: {a!r}')
        p = dict(row=row[0].row, section=section, excel=a,
                 cat=value(row[1].value), cls=value(row[2].value),
                 person=fio(row[3].value), lines=None, size=None)
        key = a.lower()
        spec = next((v for k, v in SPECIAL.items() if key.startswith(k)), None)
        if spec:
            p['header'] = spec['header']
            if 'lines' in spec:
                p['lines'], p['size'] = spec['lines'], spec['size']
            else:
                p['title'] = spec['title']
        else:
            hdr, title = section, a
            for ab in HEADER_ABBR:
                if re.search(r'(^|\s)' + re.escape(ab) + r'(\s|$)', a):
                    hdr = ab
                    title = norm(re.sub(r'(^|\s)' + re.escape(ab) + r'(?=\s|$)', ' ', a))
                    break
            p['header'], p['title'] = hdr, quotes(upper(title))
        plates.append(p)
    return plates


# --- Шрифты --------------------------------------------------------------
def arial_path():
    ttf = CACHE / 'Arial.TTF'
    if ttf.exists():
        return ttf
    CACHE.mkdir(exist_ok=True)
    exe = CACHE / 'arial32.exe'
    if not exe.exists():
        print('Скачиваю Arial (Microsoft Core Fonts) с SourceForge…')
        with urllib.request.urlopen(ARIAL_URL) as r:
            exe.write_bytes(r.read())
    if hashlib.sha256(exe.read_bytes()).hexdigest() != ARIAL_SHA256:
        exe.unlink()
        sys.exit('arial32.exe: контрольная сумма не совпала, файл удалён.')
    if not shutil.which('cabextract'):
        sys.exit('Нужен cabextract: apt-get install -y cabextract')
    subprocess.run(['cabextract', '-q', '-d', str(CACHE), '-F', 'Arial.TTF', str(exe)],
                   check=True)
    return ttf


def check_widths(plates, arial):
    f = ImageFont.truetype(str(arial), 700)
    width = lambda t, size: f.getlength(t) / 700 * size
    for p in plates:
        if p['lines']:
            lim = TWO[p['size']]['inline']
            for ln in p['lines']:
                if width(ln, p['size']) > lim:
                    sys.exit(f'Строка {p["row"]}: «{ln}» не влезает в {p["size"]}px')
        elif width(p['title'], TTL['size']) > TITLE_MAX_W:
            sys.exit(f'Строка {p["row"]}: название «{p["title"]}» не влезает в одну строку. '
                     'Добавьте его в SPECIAL (2 строки) и уточните разбивку.')


# --- SVG (как в примере, Inkscape inline-size) ---------------------------
def e(s):
    return html.escape(s, quote=True)


def svg_page_texts(p, n):
    """Переменные тексты страницы в координатах страницы 1 (структура как в примере)."""
    out = []
    if p['header']:
        h = HDR
        out.append(
            f'<text x="{h["x"]}" y="{h["y"]}" id="hdr{n}" xml:space="preserve" '
            f'style="font-size:{h["size"]}px;white-space:pre;inline-size:{h["inline"]};display:inline" '
            f'transform="translate({h["tx"]},{h["ty"]})"><tspan x="{h["x"]}" y="{h["y"]}">'
            f'<tspan style="font-family:Arial;text-align:center;text-anchor:middle">{e(p["header"])}'
            f'</tspan></tspan></text>')
    # В режиме inline-size Inkscape сам раскладывает строки: координаты tspan
    # он игнорирует, первая строка встаёт на y текста, следующие через
    # line-height, разрыв строки = символ перевода строки (как в примере).
    if p['lines']:
        g = TWO[p['size']]
        lh = (g['y2'] - g['y1']) / p['size']
        al = 'text-align:center;text-anchor:middle'
        out.append(
            f'<text x="{g["x"]}" y="{g["y1"]}" id="ttl{n}" xml:space="preserve" '
            f'style="font-size:{p["size"]}px;line-height:{lh:.4f};font-family:Arial;'
            f'white-space:pre;inline-size:{g["inline"]};display:inline;fill:{BLUE};'
            f'fill-opacity:1;stroke:{BLUE};stroke-opacity:1" '
            f'transform="translate({g["tx"]:.4f},{g["ty"]:.4f})">'
            f'<tspan x="{g["x"]}" y="{g["y1"]}"><tspan style="{al}">{e(p["lines"][0])}\n'
            f'</tspan></tspan><tspan x="{g["x"]}" y="{g["y2"]}"><tspan style="{al}">'
            f'{e(p["lines"][1])}</tspan></tspan></text>')
    else:
        t = TTL
        st = f'font-size:{t["size"]}px;font-family:Arial;text-align:center;text-anchor:middle;fill:{BLUE}'
        out.append(
            f'<text x="{t["x"]}" y="{t["y0"]}" id="ttl{n}" xml:space="preserve" '
            f'style="white-space:pre;inline-size:{t["inline"]};display:inline" '
            f'transform="translate({t["tx"]},{t["ty"]})">'
            f'<tspan x="{t["x"]}" y="{t["y0"]}"><tspan style="{st}">\n</tspan></tspan>'
            f'<tspan x="{t["x"]}" y="{t["y1"]}"><tspan style="{st}">{e(" " + p["title"])}'
            f'</tspan></tspan></text>')
    for i, (v, pos) in enumerate(zip((p['cat'], p['cls']), VAL)):
        if v:
            out.append(f'<text x="{pos["x"]}" y="{pos["y"]}" id="val{n}_{i}" '
                       f'style="font-size:{VAL_SIZE}px">{e(v)}</text>')
    if p['person']:
        for i, pos in enumerate(NAME):
            tx = NAME_CENTER_X - NAME_INLINE / 2 - pos['x']
            out.append(
                f'<text x="{pos["x"]}" y="{pos["y"]}" id="name{n}_{i}" xml:space="preserve" '
                f'style="font-size:{VAL_SIZE}px;white-space:pre;inline-size:{NAME_INLINE};display:inline" '
                f'transform="translate({tx:.4f},{pos["ty"]})"><tspan x="{pos["x"]}" y="{pos["y"]}">'
                f'<tspan style="fill:{BLUE};text-align:center;text-anchor:middle">{e(p["person"])}'
                f'</tspan></tspan></text>')
    return out


def load_template():
    """Шаблон: дерево примера и строки XML статических элементов страницы 1.

    Строки снимаются сразу, пока элементы в документе: иначе lxml при
    сериализации отсоединённых узлов выдумывает префиксы пространств имён.
    """
    tree = etree.parse(str(TEMPLATE))
    root = tree.getroot()
    ids = {el.get('id') for el in root}
    missing = [i for i in STATIC_IDS if i not in ids]
    if missing:
        sys.exit(f'В шаблоне нет элементов: {missing}')
    static = []
    for el in root:                       # порядок документа = порядок наложения
        if el.get('id') in STATIC_IDS:
            x = etree.tostring(el, encoding='unicode', with_tail=False)
            static.append(re.sub(r'\s+xmlns(:\w+)?="[^"]*"', '', x))
    return tree, static


def static_xml(static, suffix):
    """Копии статических элементов с уникальными id для страницы suffix."""
    return [re.sub(r'\bid="([^"]+)"', lambda m: f'id="{m.group(1)}-p{suffix}"', x)
            for x in static]


def build_svg(plates, tree, static):
    root = tree.getroot()
    nv = root.find('sodipodi:namedview', NS)
    for pg in nv.findall('inkscape:page', NS):
        nv.remove(pg)
    for i in range(len(plates)):
        etree.SubElement(nv, '{%s}page' % NS['inkscape'], x=f'{i * PAGE_STEP:g}', y='0',
                         width=f'{PAGE_W:g}', height=f'{PAGE_H}', id=f'page{i + 1}')
    nv.set('{%s}current-layer' % NS['inkscape'], root.get('id'))
    for el in list(root):
        if el.tag in (SVGNS + 'path', SVGNS + 'text'):
            root.remove(el)
    head = etree.tostring(tree, encoding='unicode', xml_declaration=False)
    head = head[:head.rindex('</svg>')]
    head = head.replace(f'sodipodi:docname="{TEMPLATE.name}"', f'sodipodi:docname="{OUT_NAME}.svg"')
    body = []
    for n, p in enumerate(plates, 1):
        body.append(f'<g id="plate{n}" inkscape:label="{n:02d} {e(p["header"] or "")} '
                    f'{e(" ".join(p["lines"]) if p["lines"] else p["title"])}" '
                    f'transform="translate({(n - 1) * PAGE_STEP:g},0)">')
        body += ['  ' + s for s in static_xml(static, n)]
        body += ['  ' + s for s in svg_page_texts(p, n)]
        body.append('</g>')
    return ('<?xml version="1.0" encoding="UTF-8" standalone="no"?>\n' + head + '\n'
            + '\n'.join(body) + '\n</svg>\n')


# --- PDF (через Chromium из копии с обычной разметкой текста) ------------
def pdf_page_svg(p, static_parts):
    """Та же страница, но тексты без inline-size: x = центр, text-anchor:middle."""
    out = list(static_parts)
    if p['header']:
        h = HDR
        out.append(f'<text x="{h["x"] + h["tx"] + h["inline"] / 2}" y="{h["y"] + h["ty"]}" '
                   f'style="font-family:Arial;font-size:{h["size"]}px;text-anchor:middle">'
                   f'{e(p["header"])}</text>')
    if p['lines']:
        g = TWO[p['size']]
        cx = g['x'] + g['tx'] + g['inline'] / 2
        for t, y in zip(p['lines'], (g['y1'], g['y2'])):
            out.append(f'<text x="{cx}" y="{y + g["ty"]}" style="font-family:Arial;'
                       f'font-size:{p["size"]}px;text-anchor:middle;fill:{BLUE};stroke:{BLUE}">'
                       f'{e(t)}</text>')
    else:
        t = TTL
        out.append(f'<text x="{t["x"] + t["tx"] + t["inline"] / 2}" y="{t["y1"] + t["ty"]}" '
                   f'style="font-family:Arial;font-size:{t["size"]}px;text-anchor:middle;'
                   f'white-space:pre;fill:{BLUE}">{e(" " + p["title"])}</text>')
    for v, pos in zip((p['cat'], p['cls']), VAL):
        if v:
            out.append(f'<text x="{pos["x"]}" y="{pos["y"]}" style="font-family:\'DejaVu Sans\';'
                       f'font-size:{VAL_SIZE}px">{e(v)}</text>')
    if p['person']:
        for pos in NAME:
            out.append(f'<text x="{NAME_CENTER_X}" y="{pos["y"] + pos["ty"]}" '
                       f'style="font-family:\'DejaVu Sans\';font-size:{VAL_SIZE}px;'
                       f'text-anchor:middle;fill:{BLUE}">{e(p["person"])}</text>')
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{PAGE_W:g}pt" height="1131pt" '
            f'viewBox="0 0 {PAGE_W:g} 1131">' + ''.join(out) + '</svg>')


def build_pdf(plates, static, arial, pdf_path):
    static_parts = static_xml(static, 'x')
    pages = ''.join(f'<div class="page">{pdf_page_svg(p, static_parts)}</div>' for p in plates)
    doc = f'''<!DOCTYPE html><html><head><meta charset="utf-8"><style>
@font-face {{ font-family: Arial; src: url("{arial.as_uri()}"); }}
@font-face {{ font-family: 'DejaVu Sans'; src: url("{DEJAVU.as_uri()}"); }}
@page {{ size: {PAGE_W:g}pt 1131pt; margin: 0; }}
html, body {{ margin: 0; padding: 0; }}
.page {{ width: {PAGE_W:g}pt; height: 1131pt; overflow: hidden; page-break-after: always; }}
.page:last-child {{ page-break-after: auto; }}
.page svg {{ display: block; width: {PAGE_W:g}pt; height: 1131pt; }}
</style></head><body>{pages}</body></html>'''
    html_path = CACHE / 'pdf.html'
    html_path.write_text(doc, encoding='utf-8')
    js = Path(__file__).with_name('pdf.js')
    node_path = subprocess.run(['npm', 'root', '-g'], capture_output=True, text=True).stdout.strip()
    subprocess.run(['node', str(js), str(html_path), str(pdf_path)], check=True,
                   env={**os.environ, 'NODE_PATH': node_path})
    fix_page_size(pdf_path)


def fix_page_size(pdf_path):
    """Chromium округляет размер до 0,01 дюйма (1131,12 pt). Возвращаем 1698x1131,
    обрезая лишнее снизу: верх страницы и всё содержимое остаются на месте."""
    from pypdf import PdfReader, PdfWriter
    from pypdf.generic import RectangleObject
    w = PdfWriter(clone_from=PdfReader(str(pdf_path)))
    for page in w.pages:
        top = float(page.mediabox.top)
        box = RectangleObject([0, top - 1131, PAGE_W, top])
        page.mediabox = box
        page.cropbox = box
    with open(pdf_path, 'wb') as f:
        w.write(f)


def main():
    plates = read_plates()
    arial = arial_path()
    check_widths(plates, arial)
    tree, static = load_template()
    OUT.mkdir(exist_ok=True)
    svg_path, pdf_path = OUT / f'{OUT_NAME}.svg', OUT / f'{OUT_NAME}.pdf'
    svg_path.write_text(build_svg(plates, tree, static), encoding='utf-8')
    build_pdf(plates, static, arial, pdf_path)
    (CACHE / 'plates.json').write_text(json.dumps(plates, ensure_ascii=False, indent=1),
                                       encoding='utf-8')
    print(f'Табличек: {len(plates)}\n  {svg_path}\n  {pdf_path}')


if __name__ == '__main__':
    main()

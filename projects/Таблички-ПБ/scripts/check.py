#!/usr/bin/env python3
"""Проверка результата: SVG, отрисованный Inkscape, совпадает с PDF постранично.

Нужны: inkscape (1.2+), pdftoppm (poppler-utils), Arial в системе
(build.py кладёт его в .cache/; скопируйте в ~/.local/share/fonts/) и
sans-serif → DejaVu Sans в fontconfig (так рисует Inkscape у автора примера).

Запуск из папки проекта:  python3 scripts/check.py
Печатает страницы с наибольшим расхождением. Норма: доли процента
(сглаживание краёв). Сдвиг строки даёт заметно больше.
"""
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parent.parent
SVG = ROOT / 'результат' / 'Таблички пожарка.svg'
PDF = ROOT / 'результат' / 'Таблички пожарка.pdf'
STEP, W, H, DPI = 1708, 1698, 1131, 48
K = 4 / 3   # единица документа = pt, а --export-area задаётся в px


def main():
    n = int(subprocess.run(['pdfinfo', str(PDF)], capture_output=True, text=True)
            .stdout.split('Pages:')[1].split()[0])
    tmp = Path(tempfile.mkdtemp())
    acts = ''.join(
        f'export-area:{i * STEP * K}:0:{(i * STEP + W) * K}:{H * K};export-dpi:{DPI};'
        f'export-background:white;export-background-opacity:1;'
        f'export-filename:{tmp}/ink-{i + 1:02d}.png;export-do;' for i in range(n))
    subprocess.run(['inkscape', f'--actions={acts}', str(SVG)], check=True,
                   stderr=subprocess.DEVNULL)
    subprocess.run(['pdftoppm', '-r', str(DPI), '-png', str(PDF), str(tmp / 'pdf')], check=True)
    res = []
    for i in range(1, n + 1):
        a = Image.open(tmp / f'ink-{i:02d}.png').convert('RGB')
        b = Image.open(sorted(tmp.glob(f'pdf-*{i:02d}.png'))[0]).convert('RGB')
        a = a.resize(b.size) if a.size != b.size else a
        d = ImageChops.difference(a, b).convert('L').point(lambda v: 255 if v > 100 else 0)
        share = sum(1 for v in d.get_flattened_data() if v) / (b.width * b.height)
        res.append((share, i))
    res.sort(reverse=True)
    print(f'Страниц: {n}. Худшие расхождения SVG↔PDF:')
    for share, i in res[:5]:
        print(f'  стр. {i}: {share:.2%}')
    if res[0][0] > 0.03:
        sys.exit('Расхождение больше 3%: посмотрите эту страницу глазами.')
    print('OK')


if __name__ == '__main__':
    main()

"""Превращает значки Lucide (лицензия ISC) в VectorDrawable: res/drawable/ic_*.xml.

    python3 tools/make_ui_icons.py <папка icons из пакета lucide-static>
"""
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

RES = Path(__file__).resolve().parent.parent / "app/src/main/res/drawable"
ICONS = {
    "menu": "menu", "calendar": "calendar-days", "search": "search", "finance": "chart-pie", "accounts": "wallet-cards",
    "thanks": "heart", "plus": "plus", "minus": "minus", "back": "arrow-left", "close": "x", "check": "check",
    "trash": "trash-2", "edit": "pencil", "settings": "settings", "right": "chevron-right", "left": "chevron-left",
    "down": "chevron-down", "up": "chevron-up", "drag": "move-vertical", "backspace": "delete", "reset": "rotate-cw", "repeat": "repeat",
    "note": "notebook-pen", "pie": "chart-pie", "columns": "chart-column", "pyramid": "triangle", "bell": "bell",
    "palette": "palette", "backup": "archive-restore", "table": "file-spreadsheet", "share": "share-2", "archive": "archive",
    "info": "info", "remove": "circle-minus", "filter": "list-filter", "planned": "calendar-clock", "numbers": "hash",
    "widget": "layout-grid", "budget": "piggy-bank", "percent": "percent", "balance": "scale", "repay": "hand-coins",
    "arrow": "arrow-right", "sun": "sun", "moon": "moon", "phone": "smartphone", "folder": "folder-open", "download": "download",
    "alert": "triangle-alert", "period": "calendar-range", "wallet": "wallet", "transfer": "arrow-left-right",
}


def num(value):
    return f"{value:.3f}".rstrip("0").rstrip(".")


def path_of(e):
    tag = e.tag.split("}")[-1]
    f = lambda key, default=0.0: float(e.get(key, default))
    if tag == "path":
        return e.get("d")
    if tag == "line":
        return f"M{e.get('x1')},{e.get('y1')}L{e.get('x2')},{e.get('y2')}"
    if tag in ("polyline", "polygon"):
        p = e.get("points").replace(",", " ").split()
        return "M" + "L".join(f"{x},{y}" for x, y in zip(p[::2], p[1::2])) + ("Z" if tag == "polygon" else "")
    if tag in ("circle", "ellipse"):
        rx, ry = (f("r"), f("r")) if tag == "circle" else (f("rx"), f("ry"))
        x, y = f("cx"), f("cy")
        return f"M{num(x - rx)},{num(y)}a{num(rx)},{num(ry)} 0 1,0 {num(2 * rx)},0a{num(rx)},{num(ry)} 0 1,0 {num(-2 * rx)},0Z"
    if tag == "rect":
        x, y, w, h = f("x"), f("y"), f("width"), f("height")
        r = min(f("rx", e.get("ry", 0)), w / 2, h / 2)
        if r == 0:
            return f"M{num(x)},{num(y)}h{num(w)}v{num(h)}h{num(-w)}Z"
        a = lambda dx, dy: f"a{num(r)},{num(r)} 0 0,1 {num(dx)},{num(dy)}"
        return (f"M{num(x + r)},{num(y)}h{num(w - 2 * r)}{a(r, r)}v{num(h - 2 * r)}{a(-r, r)}"
                f"h{num(2 * r - w)}{a(-r, -r)}v{num(2 * r - h)}{a(r, -r)}Z")
    raise SystemExit(f"Неизвестный элемент {tag}")


def main(source):
    for name, lucide in ICONS.items():
        svg = ET.parse(Path(source) / f"{lucide}.svg").getroot()
        paths = "\n".join(
            f'    <path android:pathData="{path_of(e)}" android:strokeColor="#FF000000" android:strokeWidth="1.8"\n'
            f'        android:strokeLineCap="round" android:strokeLineJoin="round" />' for e in svg)
        (RES / f"ic_{name}.xml").write_text(
            f'<?xml version="1.0" encoding="utf-8"?>\n<!-- Lucide «{lucide}», лицензия ISC -->\n'
            f'<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="24dp" android:height="24dp"\n'
            f'    android:viewportWidth="24" android:viewportHeight="24">\n{paths}\n</vector>\n', encoding="utf-8")
    print(f"Значков: {len(ICONS)}")


if __name__ == "__main__":
    main(sys.argv[1])

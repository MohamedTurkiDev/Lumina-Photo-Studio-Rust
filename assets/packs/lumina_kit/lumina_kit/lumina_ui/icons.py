"""Lumina icon set: 24x24 outline SVGs, recolored at runtime (no files, fully offline)."""
from PySide6.QtCore import QByteArray, QRectF, Qt
from PySide6.QtGui import QIcon, QImage, QPainter, QPixmap
from PySide6.QtSvg import QSvgRenderer
from PySide6.QtWidgets import QApplication

_P = {  # inner SVG content, drawn with stroke="currentColor"
 # --- sidebar (16 sections) ---
 "photos": '<rect x="3" y="4" width="18" height="16" rx="3.5"/><circle cx="9" cy="10" r="1.7"/><path d="M3.5 17l5-4.5 4 3.5 3-2.5 5 4"/>',
 "videos": '<rect x="3" y="5.5" width="13.5" height="13" rx="3.5"/><path d="M16.5 10.5l4.2-2.4a.6.6 0 01.9.5v6.8a.6.6 0 01-.9.5l-4.2-2.4"/>',
 "recent": '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
 "albums": '<rect x="3" y="7" width="18" height="13" rx="3"/><path d="M6.5 4h11M8.5 1.8h7" transform="translate(0 .7)"/>',
 "favorites": '<path d="M12 20.3s-7.6-4.6-8.7-9.7C2.6 7.4 4.700 5 7.400 5c1.900 0 3.400 1 4.600 2.800C13.200 6 14.700 5 16.600 5c2.700 0 4.800 2.400 4.100 5.600-1.100 5.100-8.700 9.700-8.700 9.700z"/>',
 "archive": '<rect x="3" y="4" width="18" height="5" rx="1.800"/><path d="M4.500 9v8.500A2.500 2.500 0 007 20h10a2.500 2.500 0 002.500-2.500V9M10 13h4"/>',
 "trash": '<path d="M4 7h16M9.500 7V4.800c0-.4.4-.8.8-.8h3.400c.4 0 .8.4.8.8V7M6.500 7l.8 11.500A2 2 0 009.300 20.400h5.400a2 2 0 002-1.900L17.500 7M10 11v5M14 11v5"/>',
 "people": '<circle cx="9" cy="8.500" r="3.300"/><path d="M2.800 19.500c.5-3.400 3-5.300 6.200-5.300s5.700 1.900 6.200 5.300"/><path d="M16 5.500a3.100 3.100 0 010 6M18 14.600c1.900.7 3.100 2.300 3.400 4.600"/>',
 "search": '<circle cx="10.500" cy="10.500" r="6.500"/><path d="M15.500 15.500L20.500 20.500"/>',
 "documents": '<path d="M6.500 3h7.200L19 8.300V19a2 2 0 01-2 2H6.500a2 2 0 01-2-2V5a2 2 0 012-2z"/><path d="M13.500 3.200V8.500H19M8 13h8M8 16.500h5.500"/>',
 "places": '<path d="M12 21s-6.800-5.700-6.800-11.200a6.800 6.800 0 0113.600 0C18.800 15.300 12 21 12 21z"/><circle cx="12" cy="9.800" r="2.500"/>',
 "events": '<rect x="3.500" y="5" width="17" height="15.500" rx="3.500"/><path d="M3.500 10h17M8 3v4M16 3v4"/><circle cx="8.500" cy="14.500" r=".6"/><circle cx="12" cy="14.500" r=".6"/>',
 "memories": '<path d="M12 3.500l1.900 4.700 4.800.4-3.700 3.200 1.200 4.800L12 14l-4.200 2.600L9 11.800 5.300 8.600l4.800-.4z" transform="translate(0 1.500)"/><path d="M19 3v3M17.500 4.500h3"/>',
 "creations": '<path d="M12 3l1.800 4.700L18.500 9.500l-4.700 1.800L12 16l-1.800-4.700L5.500 9.500l4.700-1.800z"/><path d="M18.500 15.500l.8 2 2 .8-2 .8-.8 2-.8-2-2-.8 2-.8z"/>',
 "locked": '<rect x="4.500" y="10.500" width="15" height="10" rx="3"/><path d="M8 10.500V8a4 4 0 018 0v2.500"/><circle cx="12" cy="15.500" r="1.200"/>',
 "settings": '<circle cx="12" cy="12" r="3"/><path d="M12 3v2.300M12 18.700V21M3 12h2.300M18.700 12H21M5.600 5.600l1.600 1.600M16.800 16.800l1.600 1.600M5.600 18.400l1.600-1.600M16.800 7.200l1.600-1.600"/>',
 # --- actions ---
 "add": '<path d="M12 5v14M5 12h14"/>',
 "close": '<path d="M6 6l12 12M18 6L6 18"/>',
 "check": '<path d="M5 12.500l4.500 4.500L19 7.500"/>',
 "chevron_right": '<path d="M9.500 5.500l6.500 6.500-6.500 6.500"/>',
 "chevron_left": '<path d="M14.500 5.500L8 12l6.500 6.500"/>',
 "chevron_down": '<path d="M5.500 9.500l6.500 6.500 6.500-6.500"/>',
 "more": '<circle cx="5.500" cy="12" r="1.100"/><circle cx="12" cy="12" r="1.100"/><circle cx="18.500" cy="12" r="1.100"/>',
 "edit": '<path d="M4 20l1-4.200L16.300 4.500a2 2 0 012.800 0l.4.400a2 2 0 010 2.800L8.200 19z"/><path d="M14.500 6.300l3.200 3.200"/>',
 "share": '<path d="M12 15V3.500M7.500 8L12 3.500 16.500 8M6 11.500H5.500A1.500 1.500 0 004 13v6a1.500 1.500 0 001.500 1.500h13A1.500 1.500 0 0020 19v-6a1.500 1.500 0 00-1.500-1.500H18"/>',
 "info": '<circle cx="12" cy="12" r="8.500"/><path d="M12 11v5.500"/><circle cx="12" cy="7.800" r=".5"/>',
 "import": '<path d="M12 3.500v11M7.500 10.500l4.500 4.500 4.500-4.500M4.500 16v2.500A2 2 0 006.500 20.500h11a2 2 0 002-2V16"/>',
 "export": '<path d="M12 14.500v-11M7.500 8L12 3.500 16.500 8M4.500 16v2.500A2 2 0 006.500 20.500h11a2 2 0 002-2V16"/>',
 "rotate": '<path d="M19.500 12a7.500 7.500 0 11-2.300-5.400M19.500 4v4.500H15"/>',
 "crop": '<path d="M7 3v13a2 2 0 002 2h12M3 7h13a2 2 0 012 2v12"/>',
 "sliders": '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
 "filter": '<path d="M4 6h16M7 12h10M10 18h4"/>',
 "grid": '<rect x="4" y="4" width="6.500" height="6.500" rx="1.800"/><rect x="13.500" y="4" width="6.500" height="6.500" rx="1.800"/><rect x="4" y="13.500" width="6.500" height="6.500" rx="1.800"/><rect x="13.500" y="13.500" width="6.500" height="6.500" rx="1.800"/>',
 "list": '<path d="M9 6.500h11M9 12h11M9 17.500h11"/><circle cx="4.700" cy="6.500" r=".6"/><circle cx="4.700" cy="12" r=".6"/><circle cx="4.700" cy="17.500" r=".6"/>',
 "play": '<path d="M7.500 5.300v13.400a.8.8 0 001.200.7l10.600-6.700a.8.8 0 000-1.400L8.700 4.600a.8.8 0 00-1.200.7z"/>',
 "pause": '<rect x="6.500" y="5" width="3.800" height="14" rx="1.300"/><rect x="13.700" y="5" width="3.800" height="14" rx="1.300"/>',
 "zoom_in": '<circle cx="10.500" cy="10.500" r="6.500"/><path d="M15.500 15.500l5 5M10.500 7.800v5.400M7.800 10.500h5.400"/>',
 "zoom_out": '<circle cx="10.500" cy="10.500" r="6.500"/><path d="M15.500 15.500l5 5M7.800 10.500h5.400"/>',
 "sun": '<circle cx="12" cy="12" r="4"/><path d="M12 3v1.800M12 19.200V21M3 12h1.800M19.200 12H21M5.600 5.600l1.300 1.300M17.100 17.100l1.300 1.300M5.600 18.400l1.300-1.300M17.100 6.900l1.300-1.300"/>',
 "moon": '<path d="M20 14.500A8.500 8.500 0 019.500 4a8.500 8.500 0 1010.500 10.500z"/>',
 "undo": '<path d="M9 14L4 9l5-5"/><path d="M4 9h10.500a5.500 5.500 0 010 11H11"/>',
 "redo": '<path d="M15 14l5-5-5-5"/><path d="M20 9H9.500a5.500 5.500 0 000 11H13"/>',
 "select": '<circle cx="12" cy="12" r="8.500"/><path d="M8.300 12.300l2.700 2.700 4.700-5"/>',
 "tag": '<path d="M3.500 12.500V5.500a2 2 0 012-2h7l8 8a2 2 0 010 2.800l-6.900 6.900a2 2 0 01-2.800 0z"/><circle cx="8.500" cy="8.500" r="1.200"/>',
 "wand": '<path d="M5 19L16 8M14.500 4.500l1 2 2 1-2 1-1 2-1-2-2-1 2-1zM19 14l.6 1.400L21 16l-1.400.6L19 18l-.6-1.400L17 16l1.400-.6z"/>',
 "download": '<path d="M12 4v11M7.500 11l4.500 4.500 4.500-4.500M5 20h14"/>',
 "image_off": '<path d="M3 3l18 18M8 4h9a3 3 0 013 3v9M20 17.500V17M4 8v9a3 3 0 003 3h10"/><circle cx="9" cy="9" r="1.500"/>',
 "folder": '<path d="M3.500 7.500a2 2 0 012-2h4l2 2.500h7a2 2 0 012 2v7.500a2 2 0 01-2 2h-13a2 2 0 01-2-2z"/>',
 "face": '<circle cx="12" cy="12" r="8.500"/><path d="M8.500 14.200c.9 1.100 2 1.600 3.500 1.600s2.600-.5 3.500-1.600"/><circle cx="9.200" cy="9.800" r=".5"/><circle cx="14.800" cy="9.800" r=".5"/>',
 "bell": '<path d="M6 16.500V11a6 6 0 1112 0v5.500l1.500 2h-15zM10 20.500a2 2 0 004 0"/>',
 "alert": '<path d="M12 3.800l9 15.700H3z"/><path d="M12 10v4.500"/><circle cx="12" cy="17.200" r=".5"/>',
 "success": '<circle cx="12" cy="12" r="8.500"/><path d="M8.200 12.300l2.700 2.700 5-5.300"/>',
 "fullscreen": '<path d="M4 9V5.500A1.500 1.500 0 015.500 4H9M15 4h3.500A1.500 1.500 0 0120 5.500V9M20 15v3.500a1.500 1.500 0 01-1.500 1.500H15M9 20H5.500A1.500 1.500 0 014 18.500V15"/>',
 "flip": '<path d="M12 3v18M8 7L3.500 17H8zM16 7l4.500 10H16z"/>',
 "brightness": '<circle cx="12" cy="12" r="8.500"/><path d="M12 3.500v17" /><path d="M12 3.500a8.500 8.500 0 010 17z" fill="currentColor"/>',
 "scissors": '<circle cx="6" cy="6.500" r="2.500"/><circle cx="6" cy="17.500" r="2.500"/><path d="M8 8l12 9.500M8 16l12-9.500"/>',
}
_cache = {}

def svg(name: str, color: str, stroke: float = 1.7) -> bytes:
    body = (_P.get(name) or _P["info"]).replace("currentColor", color)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" '
            f'stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{body}</svg>').encode()

def names():
    return list(_P)

def pixmap(name: str, color: str = "#000000", size: int = 20, stroke: float = 1.7) -> QPixmap:
    app = QApplication.instance()
    dpr = app.devicePixelRatio() if app else 1.0
    key = (name, color, size, stroke, dpr)
    if key in _cache:
        return _cache[key]
    px = int(size * dpr)
    img = QImage(px, px, QImage.Format_ARGB32_Premultiplied)
    img.fill(Qt.transparent)
    p = QPainter(img)
    p.setRenderHints(QPainter.Antialiasing | QPainter.SmoothPixmapTransform)
    QSvgRenderer(QByteArray(svg(name, color, stroke))).render(p, QRectF(0, 0, px, px))
    p.end()
    pm = QPixmap.fromImage(img)
    pm.setDevicePixelRatio(dpr)
    _cache[key] = pm
    return pm

def icon(name: str, color: str = "#000000", size: int = 20, stroke: float = 1.7) -> QIcon:
    return QIcon(pixmap(name, color, size, stroke))

def export_svgs(folder: str, color: str = "#1D1D1F"):
    """Write every icon as a .svg file (for Qt resources / packaging)."""
    import os
    os.makedirs(folder, exist_ok=True)
    for n in _P:
        with open(os.path.join(folder, f"{n}.svg"), "wb") as f:
            f.write(svg(n, color))

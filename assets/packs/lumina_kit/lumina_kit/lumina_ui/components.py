"""Lumina UI components: buttons, sidebar, cards, dialogs, toasts, grid delegate, empty states."""
from PySide6.QtCore import (Qt, Signal, QSize, QRect, QRectF, QPointF, QPropertyAnimation, QEasingCurve,
                            QTimer, QVariantAnimation, QParallelAnimationGroup, QEvent)
from PySide6.QtGui import (QPainter, QColor, QPainterPath, QPen, QBrush, QLinearGradient, QPixmap, QIcon)
from PySide6.QtWidgets import (QPushButton, QFrame, QLabel, QHBoxLayout, QVBoxLayout, QWidget, QLineEdit,
                               QStyledItemDelegate, QStyle, QGraphicsDropShadowEffect, QGraphicsOpacityEffect,
                               QDialog, QListView, QAbstractItemView, QSizePolicy, QScrollArea, QButtonGroup)
from . import icons
from .theme import ThemeManager
from .tokens import SIDEBAR_WIDTH, SIDEBAR_COMPACT, ANIM_FAST, ANIM_MED, Radius

def _c(): return ThemeManager.instance().c
def _q(col: str) -> QColor:
    """Parse '#rrggbb' or 'rgba(r,g,b,a)' into QColor."""
    if col.startswith("rgba"):
        r, g, b, a = [float(x) for x in col[col.index("(")+1:col.index(")")].split(",")]
        return QColor(int(r), int(g), int(b), int(a * 255))
    return QColor(col)

def polish(w: QWidget):
    w.style().unpolish(w); w.style().polish(w); w.update()

def label(text="", role=None, wrap=False) -> QLabel:
    l = QLabel(text)
    if role: l.setProperty("role", role)
    l.setWordWrap(wrap)
    return l

def card(layout_cls=QVBoxLayout, margins=16, spacing=10) -> QFrame:
    f = QFrame(); f.setProperty("card", True)
    lay = layout_cls(f); lay.setContentsMargins(margins, margins, margins, margins); lay.setSpacing(spacing)
    return f

def divider() -> QFrame:
    f = QFrame(); f.setProperty("divider", True); f.setFixedHeight(1); return f

def shadow(w: QWidget, blur=40, dy=10, alpha=60):
    e = QGraphicsDropShadowEffect(w); e.setBlurRadius(blur); e.setOffset(0, dy); e.setColor(QColor(0, 0, 0, alpha))
    w.setGraphicsEffect(e)

class _IconHost:
    """Mixin: keeps a named icon recolored when the theme or state changes."""
    def _init_icon(self, name, size=18):
        self._icon_name, self._icon_size = name, size
        ThemeManager.instance().changed.connect(self._refresh_icon)
        self._refresh_icon()
    def _icon_color(self) -> str: return _c().text
    def _refresh_icon(self, *_):
        if self._icon_name:
            self.setIcon(icons.icon(self._icon_name, self._icon_color(), self._icon_size))
            self.setIconSize(QSize(self._icon_size, self._icon_size))

# ---------------------------------------------------------------- Buttons
class Button(_IconHost, QPushButton):
    """variant: primary | secondary | tinted | plain | danger"""
    def __init__(self, text="", variant="secondary", icon=None, parent=None):
        super().__init__(text, parent)
        self.setProperty("variant", variant); self.setCursor(Qt.PointingHandCursor)
        self._init_icon(icon, 16)
    def _icon_color(self):
        v, c = self.property("variant"), _c()
        return {"primary": c.on_accent, "danger": "#FFFFFF", "tinted": c.accent, "plain": c.accent}.get(v, c.text)

class IconButton(_IconHost, QPushButton):
    def __init__(self, icon, tooltip="", checkable=False, parent=None):
        super().__init__(parent)
        self.setProperty("variant", "icon"); self.setCursor(Qt.PointingHandCursor)
        self.setToolTip(tooltip); self.setCheckable(checkable)
        self.toggled.connect(self._refresh_icon)
        self._init_icon(icon, 19)
    def _icon_color(self): return _c().accent if self.isChecked() else _c().text_secondary

class SearchField(QLineEdit):
    def __init__(self, placeholder="Search", parent=None):
        super().__init__(parent)
        self.setPlaceholderText(placeholder); self.setProperty("search", True); self.setClearButtonEnabled(True)
        self._ic = QLabel(self); self._ic.setAttribute(Qt.WA_TransparentForMouseEvents)
        self._ic.setGeometry(12, 8, 18, 18)
        ThemeManager.instance().changed.connect(self._refresh); self._refresh()
    def _refresh(self, *_):
        self._ic.setPixmap(icons.pixmap("search", _c().text_tertiary, 16))

# ---------------------------------------------------------------- Sidebar
SIDEBAR_SECTIONS = [
    (None,          [("search", "Search")]),
    ("LIBRARY",     [("photos", "Photos"), ("videos", "Videos"), ("recent", "Recently Added")]),
    ("COLLECTIONS", [("albums", "Albums"), ("favorites", "Favorites"), ("archive", "Archive"), ("trash", "Trash")]),
    ("DISCOVER",    [("people", "People & Pets"), ("places", "Places"), ("events", "Events"),
                     ("memories", "Memories"), ("documents", "Documents")]),
    ("CREATE",      [("creations", "Creations")]),
    ("PRIVATE",     [("locked", "Locked Folder")]),
]

class SidebarItem(_IconHost, QPushButton):
    def __init__(self, key, text, parent=None):
        super().__init__(parent)
        self.key, self.full_text = key, text
        self.setProperty("sidebarItem", True); self.setCheckable(True); self.setCursor(Qt.PointingHandCursor)
        self.setText("  " + text.replace("&", "&&")); self.toggled.connect(self._refresh_icon)
        self._init_icon(key, 19)
    def _icon_color(self): return _c().accent if self.isChecked() else _c().text_secondary

class LogoMark(QWidget):
    def __init__(self, size=30):
        super().__init__(); self.setFixedSize(size, size)
    def paintEvent(self, _):
        p = QPainter(self); p.setRenderHint(QPainter.Antialiasing)
        r = QRectF(self.rect()); g = QLinearGradient(r.topLeft(), r.bottomRight())
        g.setColorAt(0, QColor("#5AC8FA")); g.setColorAt(0.55, QColor("#0A74F0")); g.setColorAt(1, QColor("#AF52DE"))
        p.setBrush(g); p.setPen(Qt.NoPen); p.drawRoundedRect(r, r.width() * .28, r.width() * .28)
        p.drawPixmap(int(r.width() * .2), int(r.height() * .2), icons.pixmap("creations", "#FFFFFF", int(r.width() * .6), 1.9))

class Sidebar(QFrame):
    selected = Signal(str)
    def __init__(self, parent=None):
        super().__init__(parent); self.setObjectName("Sidebar"); self.setFixedWidth(SIDEBAR_WIDTH)
        self._items, self._labels, self._compact = {}, [], False
        self._group = QButtonGroup(self); self._group.setExclusive(True)
        root = QVBoxLayout(self); root.setContentsMargins(12, 16, 12, 12); root.setSpacing(2)
        head = QHBoxLayout(); head.setContentsMargins(6, 0, 0, 10); head.setSpacing(10); head.addWidget(LogoMark())
        self._brand = label("Lumina", "headline"); head.addWidget(self._brand); head.addStretch(); root.addLayout(head)
        scroll = QScrollArea(); scroll.setWidgetResizable(True); scroll.setFrameShape(QFrame.NoFrame)
        inner = QWidget(); inner.setStyleSheet("background: transparent;"); lay = QVBoxLayout(inner)
        lay.setContentsMargins(0, 0, 0, 0); lay.setSpacing(2)
        for title, entries in SIDEBAR_SECTIONS:
            if title:
                l = label(title, "section"); lay.addWidget(l); self._labels.append(l)
            for key, text in entries: lay.addWidget(self._add(key, text))
        lay.addStretch(); scroll.setWidget(inner); root.addWidget(scroll, 1)
        root.addWidget(divider()); root.addWidget(self._add("settings", "Settings"))
        self.select("photos")
    def _add(self, key, text):
        it = SidebarItem(key, text); self._items[key] = it; self._group.addButton(it)
        it.clicked.connect(lambda _=False, k=key: self.selected.emit(k)); return it
    def select(self, key, emit=False):
        self._items[key].setChecked(True)
        if emit: self.selected.emit(key)
    def set_compact(self, compact: bool):
        if compact == self._compact: return
        self._compact = compact
        anim = QPropertyAnimation(self, b"minimumWidth", self); anim.setDuration(ANIM_MED)
        target = SIDEBAR_COMPACT if compact else SIDEBAR_WIDTH
        anim.setEndValue(target); anim.setEasingCurve(QEasingCurve.OutCubic)
        anim.valueChanged.connect(lambda v: self.setFixedWidth(int(v))); anim.start(); self._anim = anim
        for l in self._labels + [self._brand]: l.setVisible(not compact)
        for it in self._items.values():
            it.setText("" if compact else "  " + it.full_text.replace("&", "&&")); it.setToolTip(it.full_text if compact else "")

# ---------------------------------------------------------------- Headers, empty states, loaders
class SectionHeader(QWidget):
    """Large title + subtitle on the left, action widgets on the right."""
    def __init__(self, title, subtitle="", parent=None):
        super().__init__(parent)
        lay = QHBoxLayout(self); lay.setContentsMargins(0, 0, 0, 0)
        col = QVBoxLayout(); col.setSpacing(2)
        self.title = label(title, "large_title"); self.subtitle = label(subtitle, "secondary")
        col.addWidget(self.title); col.addWidget(self.subtitle); lay.addLayout(col); lay.addStretch()
        self.actions = QHBoxLayout(); self.actions.setSpacing(8); lay.addLayout(self.actions)
    def add_action(self, w): self.actions.addWidget(w)

class EmptyState(QWidget):
    def __init__(self, icon, title, message="", button_text=None, parent=None):
        super().__init__(parent); self._icon = icon
        lay = QVBoxLayout(self); lay.setAlignment(Qt.AlignCenter); lay.setSpacing(10)
        self._badge = QLabel(); self._badge.setFixedSize(84, 84); self._badge.setAlignment(Qt.AlignCenter)
        lay.addWidget(self._badge, 0, Qt.AlignHCenter)
        t = label(title, "title"); t.setAlignment(Qt.AlignCenter); lay.addWidget(t)
        m = label(message, "secondary", True); m.setAlignment(Qt.AlignCenter); m.setMaximumWidth(360)
        lay.addWidget(m, 0, Qt.AlignHCenter)
        self.button = None
        if button_text:
            self.button = Button(button_text, "primary"); lay.addSpacing(6); lay.addWidget(self.button, 0, Qt.AlignHCenter)
        ThemeManager.instance().changed.connect(self._refresh); self._refresh()
    def _refresh(self, *_):
        c = _c(); self._badge.setPixmap(icons.pixmap(self._icon, c.accent, 38, 1.5))
        self._badge.setStyleSheet(f"background:{c.accent_tint}; border-radius:42px;")

class Spinner(QWidget):
    def __init__(self, size=28, parent=None):
        super().__init__(parent); self.setFixedSize(size, size); self._a = 0
        self._anim = QVariantAnimation(self, startValue=0, endValue=360, duration=900, loopCount=-1)
        self._anim.valueChanged.connect(self._tick)
    def _tick(self, v): self._a = v; self.update()
    def showEvent(self, e): self._anim.start()
    def hideEvent(self, e): self._anim.stop()
    def paintEvent(self, _):
        p = QPainter(self); p.setRenderHint(QPainter.Antialiasing); c = _c(); w = 3
        r = QRectF(self.rect()).adjusted(w, w, -w, -w)
        p.setPen(QPen(_q(c.separator), w)); p.drawEllipse(r)
        pen = QPen(_q(c.accent), w); pen.setCapStyle(Qt.RoundCap); p.setPen(pen)
        p.drawArc(r, int(-self._a * 16), 100 * 16)

class LoadingView(QWidget):
    def __init__(self, text="Loading…", parent=None):
        super().__init__(parent); lay = QVBoxLayout(self); lay.setAlignment(Qt.AlignCenter); lay.setSpacing(14)
        lay.addWidget(Spinner(34), 0, Qt.AlignHCenter)
        self.text = label(text, "secondary"); self.text.setAlignment(Qt.AlignCenter); lay.addWidget(self.text)

class Toggle(QWidget):
    toggled = Signal(bool)
    def __init__(self, checked=False, parent=None):
        super().__init__(parent); self.setFixedSize(46, 28); self.setCursor(Qt.PointingHandCursor)
        self._on, self._t = checked, 1.0 if checked else 0.0
        self._anim = QVariantAnimation(self, duration=ANIM_FAST); self._anim.valueChanged.connect(self._set_t)
    def isChecked(self): return self._on
    def setChecked(self, v): self._on = v; self._t = 1.0 if v else 0.0; self.update()
    def _set_t(self, v): self._t = v; self.update()
    def mouseReleaseEvent(self, e):
        self._on = not self._on; self._anim.setStartValue(self._t); self._anim.setEndValue(1.0 if self._on else 0.0)
        self._anim.start(); self.toggled.emit(self._on)
    def paintEvent(self, _):
        p = QPainter(self); p.setRenderHint(QPainter.Antialiasing); c = _c()
        off, on = _q(c.surface_hover), _q(c.success)
        mix = QColor(int(off.red() + (on.red() - off.red()) * self._t), int(off.green() + (on.green() - off.green()) * self._t),
                     int(off.blue() + (on.blue() - off.blue()) * self._t))
        p.setPen(Qt.NoPen); p.setBrush(mix); p.drawRoundedRect(self.rect(), 14, 14)
        x = 3 + self._t * 18; p.setBrush(QColor("white")); p.drawEllipse(QRectF(x, 3, 22, 22))

class Segmented(QFrame):
    changed = Signal(int)
    def __init__(self, options, current=0, parent=None):
        super().__init__(parent); self._btns = []
        lay = QHBoxLayout(self); lay.setContentsMargins(3, 3, 3, 3); lay.setSpacing(2)
        for i, o in enumerate(options):
            b = QPushButton(o); b.setCheckable(True); b.setCursor(Qt.PointingHandCursor)
            b.clicked.connect(lambda _=False, k=i: self.set_current(k, True)); lay.addWidget(b); self._btns.append(b)
        ThemeManager.instance().changed.connect(self._style); self.set_current(current); self._style()
    def set_current(self, i, emit=False):
        for k, b in enumerate(self._btns): b.setChecked(k == i)
        if emit: self.changed.emit(i)
    def _style(self, *_):
        c = _c(); self.setStyleSheet(f"""Segmented {{ background:{c.surface_alt}; border-radius:12px; }}
          Segmented QPushButton {{ background:transparent; border-radius:9px; padding:6px 14px; color:{c.text_secondary}; }}
          Segmented QPushButton:checked {{ background:{c.surface}; color:{c.text}; font-weight:600; }}""")

# ---------------------------------------------------------------- Toasts
class Toast(QFrame):
    def __init__(self, text, kind, parent):
        super().__init__(parent); self.setObjectName("Toast"); c = _c()
        lay = QHBoxLayout(self); lay.setContentsMargins(14, 10, 18, 10); lay.setSpacing(10)
        name, col = {"success": ("success", c.success), "error": ("alert", c.danger),
                     "warning": ("alert", c.warning)}.get(kind, ("info", c.accent))
        ic = QLabel(); ic.setPixmap(icons.pixmap(name, col, 22, 1.8)); lay.addWidget(ic); lay.addWidget(QLabel(text))
        shadow(self, 30, 8, 50); self.adjustSize()

class ToastManager:
    """tm = ToastManager(main_window); tm.show('Photo moved to Trash', 'success')"""
    def __init__(self, host: QWidget): self.host, self.live = host, []
    def show(self, text, kind="info", ms=2800):
        t = Toast(text, kind, self.host); t.adjustSize(); t.show(); t.raise_()
        x = (self.host.width() - t.width()) // 2; y0 = 18 + sum(o.height() + 8 for o in self.live)
        t.move(x, y0 - 24); self.live.append(t)
        fx = QGraphicsOpacityEffect(t); t.setGraphicsEffect(None); t.setGraphicsEffect(fx)
        a1 = QPropertyAnimation(t, b"pos", t); a1.setDuration(ANIM_MED); a1.setEndValue(QPointF(x, y0).toPoint()); a1.setEasingCurve(QEasingCurve.OutCubic)
        a2 = QPropertyAnimation(fx, b"opacity", t); a2.setDuration(ANIM_MED); a2.setStartValue(0.0); a2.setEndValue(1.0)
        g = QParallelAnimationGroup(t); g.addAnimation(a1); g.addAnimation(a2); g.start(); t._g = g
        QTimer.singleShot(ms, lambda: self._hide(t, fx))
    def _hide(self, t, fx):
        a = QPropertyAnimation(fx, b"opacity", t); a.setDuration(ANIM_MED); a.setEndValue(0.0)
        a.finished.connect(lambda: (self.live.remove(t) if t in self.live else None, t.deleteLater())); a.start(); t._h = a

# ---------------------------------------------------------------- Dialog
class ModernDialog(QDialog):
    def __init__(self, parent, title, message, confirm="OK", cancel="Cancel", destructive=False, icon=None):
        super().__init__(parent); self.setWindowFlags(Qt.Dialog | Qt.FramelessWindowHint)
        self.setAttribute(Qt.WA_TranslucentBackground); self.setModal(True)
        outer = QVBoxLayout(self); outer.setContentsMargins(28, 20, 28, 36)
        box = QFrame(); box.setObjectName("DialogCard"); box.setMinimumWidth(340); box.setMaximumWidth(420); shadow(box, 60, 18, 90)
        outer.addWidget(box); lay = QVBoxLayout(box); lay.setContentsMargins(26, 26, 26, 22); lay.setSpacing(8)
        c = _c()
        if icon:
            b = QLabel(); b.setFixedSize(52, 52); b.setAlignment(Qt.AlignCenter)
            col = c.danger if destructive else c.accent
            b.setPixmap(icons.pixmap(icon, col, 26, 1.8)); tint = "rgba(229,52,43,0.12)" if destructive else c.accent_tint
            b.setStyleSheet(f"background:{tint}; border-radius:26px;"); lay.addWidget(b, 0, Qt.AlignHCenter)
        t = label(title, "headline"); t.setAlignment(Qt.AlignCenter); lay.addWidget(t)
        m = label(message, "secondary", True); m.setAlignment(Qt.AlignCenter); lay.addWidget(m); lay.addSpacing(14)
        row = QHBoxLayout(); row.setSpacing(10)
        if cancel:
            cb = Button(cancel, "secondary"); cb.clicked.connect(self.reject); row.addWidget(cb, 1)
        ob = Button(confirm, "danger" if destructive else "primary"); ob.clicked.connect(self.accept); ob.setDefault(True); row.addWidget(ob, 1)
        lay.addLayout(row)
    @staticmethod
    def confirm(parent, title, message, confirm="OK", destructive=False, icon=None) -> bool:
        win = parent.window() if parent else None; dim = None
        if win:
            dim = QWidget(win); dim.setGeometry(win.rect()); dim.setStyleSheet(f"background:{_c().overlay};"); dim.show(); dim.raise_()
        d = ModernDialog(win, title, message, confirm, destructive=destructive, icon=icon); d.adjustSize()
        if win: d.move(win.mapToGlobal(win.rect().center()) - d.rect().center())
        ok = d.exec() == QDialog.Accepted
        if dim: dim.deleteLater()
        return ok
    @staticmethod
    def info(parent, title, message, icon="info"):
        win = parent.window() if parent else None
        d = ModernDialog(win, title, message, "OK", cancel=None, icon=icon); d.adjustSize()
        if win: d.move(win.mapToGlobal(win.rect().center()) - d.rect().center())
        d.exec()

# ---------------------------------------------------------------- Photo grid
class PhotoGridDelegate(QStyledItemDelegate):
    """Rounded thumbnails, hover lift, accent selection ring + check badge. Item icon via DecorationRole (QPixmap/QIcon)."""
    def __init__(self, parent=None, radius=12, selection_mode=lambda: False):
        super().__init__(parent); self.radius = radius; self.selection_mode = selection_mode
    def sizeHint(self, option, index): return option.decorationSize
    def paint(self, p: QPainter, opt, index):
        c = _c(); p.save(); p.setRenderHints(QPainter.Antialiasing | QPainter.SmoothPixmapTransform)
        r = QRectF(opt.rect).adjusted(4, 4, -4, -4); sel = bool(opt.state & QStyle.State_Selected); hov = bool(opt.state & QStyle.State_MouseOver)
        if hov and not sel: r = r.adjusted(-1.5, -1.5, 1.5, 1.5)
        path = QPainterPath(); path.addRoundedRect(r, self.radius, self.radius)
        data = index.data(Qt.DecorationRole); pm = None
        if isinstance(data, QPixmap): pm = data
        elif isinstance(data, QIcon): pm = data.pixmap(opt.rect.size())
        p.setClipPath(path); p.fillPath(path, _q(c.surface_alt))
        if pm and not pm.isNull():
            s = pm.scaled(r.size().toSize(), Qt.KeepAspectRatioByExpanding, Qt.SmoothTransformation)
            p.drawPixmap(int(r.x() + (r.width() - s.width()) / 2), int(r.y() + (r.height() - s.height()) / 2), s)
        if hov or sel:
            g = QLinearGradient(r.topLeft(), r.bottomLeft()); g.setColorAt(0, QColor(0, 0, 0, 55 if hov else 0)); g.setColorAt(.35, QColor(0, 0, 0, 0))
            p.fillRect(r, g)
        p.setClipping(False)
        if sel:
            p.setPen(QPen(_q(c.accent), 3)); p.setBrush(Qt.NoBrush); p.drawRoundedRect(r.adjusted(1.5, 1.5, -1.5, -1.5), self.radius, self.radius)
        if sel or (hov and self.selection_mode()):
            b = QRectF(r.right() - 28, r.top() + 8, 20, 20)
            p.setPen(QPen(QColor(255, 255, 255, 230), 1.5)); p.setBrush(_q(c.accent) if sel else QColor(0, 0, 0, 70)); p.drawEllipse(b)
            if sel: p.drawPixmap(int(b.x() + 3), int(b.y() + 3), icons.pixmap("check", "#FFFFFF", 14, 2.6))
        p.restore()

def configure_photo_grid(view: QListView, thumb=190, gap=6, selection_mode=lambda: False):
    view.setViewMode(QListView.IconMode); view.setResizeMode(QListView.Adjust); view.setMovement(QListView.Static)
    view.setUniformItemSizes(True); view.setSpacing(gap); view.setMouseTracking(True)
    view.setSelectionMode(QAbstractItemView.ExtendedSelection); view.setFrameShape(QFrame.NoFrame)
    view.setIconSize(QSize(thumb, thumb)); view.setVerticalScrollMode(QAbstractItemView.ScrollPerPixel)
    d = PhotoGridDelegate(view, selection_mode=selection_mode); d._cell = thumb + 8
    d.sizeHint = lambda o, i: QSize(d._cell, d._cell)
    view.setItemDelegate(d); view._delegate = d
    view._fitter = _GridFitter(view, d, thumb, gap); return d

class _GridFitter(QWidget):
    """Resizes cells so each row is filled edge to edge (like Apple Photos). target = preferred thumbnail size."""
    def __init__(self, view, delegate, target, gap):
        super().__init__(view); self.v, self.d, self.target, self.gap = view, delegate, target, gap
        view.viewport().installEventFilter(self); self.hide()
    def eventFilter(self, obj, ev):
        if ev.type() == QEvent.Resize:
            w = max(1, self.v.viewport().width() - 1); cols = max(2, round(w / (self.target + 8 + 2 * self.gap)))
            cell = int(w / cols) - 2 * self.gap; cell = max(60, cell)
            if cell != self.d._cell:
                self.d._cell = cell; self.v.setIconSize(QSize(cell, cell)); self.v.scheduleDelayedItemsLayout()
        return False

class AlbumCard(QFrame):
    clicked = Signal()
    def __init__(self, title, count, cover: QPixmap = None, width=200, parent=None):
        super().__init__(parent); self.setCursor(Qt.PointingHandCursor); self._cover, self._w = cover, width
        lay = QVBoxLayout(self); lay.setContentsMargins(0, 0, 0, 0); lay.setSpacing(8)
        self.cover = QLabel(); self.cover.setFixedSize(width, width); lay.addWidget(self.cover)
        self.title = label(title, "headline"); self.title.setStyleSheet("font-size:13px;font-weight:600;"); lay.addWidget(self.title)
        lay.addWidget(label(f"{count:,} items", "caption")); self._refresh()
        ThemeManager.instance().changed.connect(self._refresh)
    def _refresh(self, *_):
        w = self._w; out = QPixmap(w, w); out.fill(Qt.transparent); p = QPainter(out); p.setRenderHints(QPainter.Antialiasing | QPainter.SmoothPixmapTransform)
        path = QPainterPath(); path.addRoundedRect(0, 0, w, w, 16, 16); p.setClipPath(path)
        if self._cover and not self._cover.isNull():
            s = self._cover.scaled(w, w, Qt.KeepAspectRatioByExpanding, Qt.SmoothTransformation); p.drawPixmap((w - s.width()) // 2, (w - s.height()) // 2, s)
        else:
            p.fillPath(path, _q(_c().surface_alt)); p.setClipping(False)
            p.drawPixmap(w // 2 - 20, w // 2 - 20, icons.pixmap("albums", _c().text_tertiary, 40, 1.3))
        p.end(); self.cover.setPixmap(out)
    def mouseReleaseEvent(self, e):
        if e.button() == Qt.LeftButton: self.clicked.emit()

class FloatingBar(QFrame):
    """Pill toolbar for the viewer/editor: bar = FloatingBar(); bar.add(IconButton('rotate','Rotate'))"""
    def __init__(self, parent=None):
        super().__init__(parent); self.setObjectName("FloatingBar")
        self._lay = QHBoxLayout(self); self._lay.setContentsMargins(10, 6, 10, 6); self._lay.setSpacing(2); shadow(self, 30, 8, 60)
    def add(self, w): self._lay.addWidget(w)
    def add_separator(self):
        s = QFrame(); s.setFixedSize(1, 20); s.setStyleSheet(f"background:{_c().separator};"); self._lay.addSpacing(4); self._lay.addWidget(s); self._lay.addSpacing(4)

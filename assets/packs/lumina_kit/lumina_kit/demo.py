"""Lumina UI kit live preview.  python demo.py   (add --shot to save light/dark PNGs)"""
import sys, random
from PySide6.QtCore import Qt, QSize
from PySide6.QtGui import QPixmap, QPainter, QLinearGradient, QColor, QStandardItemModel, QStandardItem
from PySide6.QtWidgets import (QApplication, QMainWindow, QWidget, QHBoxLayout, QVBoxLayout, QListView,
                               QStackedWidget, QMenu, QSlider)
from lumina_ui import *
from lumina_ui import icons

def fake_photo(seed, size=240):
    rnd = random.Random(seed); pm = QPixmap(size, size); p = QPainter(pm)
    g = QLinearGradient(0, 0, size, size)
    h = rnd.randint(0, 359); g.setColorAt(0, QColor.fromHsv(h, 120, 235)); g.setColorAt(1, QColor.fromHsv((h + 60) % 360, 160, 150))
    p.fillRect(pm.rect(), g); p.end(); return pm

class Demo(QMainWindow):
    def __init__(self):
        super().__init__(); self.setWindowTitle("Lumina Photo Studio"); self.resize(1280, 800)
        root = QWidget(); root.setObjectName("Canvas"); self.setCentralWidget(root)
        h = QHBoxLayout(root); h.setContentsMargins(0, 0, 0, 0); h.setSpacing(0)
        self.sidebar = Sidebar(); h.addWidget(self.sidebar)
        self.stack = QStackedWidget(); h.addWidget(self.stack, 1)
        self.toasts = ToastManager(root)
        # --- Photos page
        page = QWidget(); v = QVBoxLayout(page); v.setContentsMargins(32, 28, 32, 0); v.setSpacing(16)
        hd = SectionHeader("Photos", "12,480 photos · 214 videos")
        self.seg = Segmented(["Years", "Months", "All"], 2); hd.add_action(self.seg)
        hd.add_action(IconButton("filter", "Filter")); hd.add_action(IconButton("select", "Select", True))
        hd.add_action(Button("Import", "primary", "import")); v.addWidget(hd)
        v.addWidget(label("December 2026", "headline"))
        self.view = QListView(); m = QStandardItemModel()
        for i in range(60):
            it = QStandardItem(); it.setData(fake_photo(i), Qt.DecorationRole); m.appendRow(it)
        self.view.setModel(m); configure_photo_grid(self.view, 180); v.addWidget(self.view, 1); self.stack.addWidget(page)
        # --- Albums page
        alb = QWidget(); av = QVBoxLayout(alb); av.setContentsMargins(32, 28, 32, 0); av.addWidget(SectionHeader("Albums", "6 albums"))
        row = QHBoxLayout(); row.setSpacing(24)
        for i, t in enumerate(["Family", "Tunisia 2026", "Screenshots", "Work"]):
            row.addWidget(AlbumCard(t, 120 + i * 340, fake_photo(i + 99, 400) if i % 2 == 0 else None))
        row.addStretch(); av.addLayout(row); av.addStretch(); self.stack.addWidget(alb)
        # --- Empty / loading / controls
        emp = EmptyState("trash", "Trash is empty", "Deleted photos stay here for 30 days before being permanently removed.", "Restore all")
        self.stack.addWidget(emp)
        ctl = QWidget(); cv = QVBoxLayout(ctl); cv.setContentsMargins(32, 28, 32, 28); cv.setSpacing(14)
        cv.addWidget(SectionHeader("Settings", "Appearance & components"))
        c1 = card(QVBoxLayout); r = QHBoxLayout()
        for txt, var, ic in [("Primary", "primary", "check"), ("Secondary", "secondary", None), ("Tinted", "tinted", "wand"), ("Plain", "plain", None), ("Delete", "danger", "trash")]:
            r.addWidget(Button(txt, var, ic))
        r.addStretch(); c1.layout().addLayout(r)
        r2 = QHBoxLayout()
        for n in ["rotate", "crop", "sliders", "wand", "share", "info", "more"]: r2.addWidget(IconButton(n, n))
        r2.addSpacing(20); r2.addWidget(Toggle(True)); r2.addWidget(Toggle(False)); r2.addSpacing(20)
        s = QSlider(Qt.Horizontal); s.setValue(40); s.setFixedWidth(160); r2.addWidget(s); r2.addWidget(Spinner()); r2.addStretch(); c1.layout().addLayout(r2)
        c1.layout().addWidget(SearchField("Search people, places, things…"))
        cv.addWidget(c1)
        r3 = QHBoxLayout(); b1 = Button("Show toast", "tinted"); b1.clicked.connect(lambda: self.toasts.show("Moved to Trash", "success"))
        b2 = Button("Confirm dialog", "secondary"); b2.clicked.connect(lambda: ModernDialog.confirm(self, "Delete 12 photos?", "They will be moved to Trash and deleted after 30 days.", "Delete", True, "trash"))
        b3 = Button("Toggle theme", "primary", "moon"); b3.clicked.connect(self.flip)
        for b in (b1, b2, b3): r3.addWidget(b)
        r3.addStretch(); cv.addLayout(r3)
        cv.addWidget(LoadingView("Analyzing faces…")); cv.addStretch(); self.stack.addWidget(ctl)
        self.sidebar.selected.connect(self.nav)
    def nav(self, key): self.stack.setCurrentIndex({"photos": 0, "albums": 1, "trash": 2, "settings": 3}.get(key, 0))
    def flip(self):
        tm = ThemeManager.instance(); tm.apply(QApplication.instance(), "light" if tm.c.name == "dark" else "dark")
    def resizeEvent(self, e):
        super().resizeEvent(e); self.sidebar.set_compact(self.width() < 900)

if __name__ == "__main__":
    app = QApplication(sys.argv); tm = ThemeManager.instance(); tm.apply(app, "system")
    w = Demo(); w.show()
    if "--shot" in sys.argv:
        for mode in ("light", "dark"):
            tm.apply(app, mode)
            for k, idx in (("photos", 0), ("albums", 1), ("settings", 3)):
                w.sidebar.select(k); w.nav(k); app.processEvents()
                w.toasts.show("Moved to Trash", "success"); app.processEvents()
                import time
                for _ in range(25): time.sleep(0.03); app.processEvents()
                w.grab().save(f"shot_{mode}_{k}.png")
        sys.exit(0)
    sys.exit(app.exec())

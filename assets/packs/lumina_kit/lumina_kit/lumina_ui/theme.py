"""ThemeManager + QSS generator. Call ThemeManager.instance().apply(app, "system"|"light"|"dark")."""
from PySide6.QtCore import QObject, Qt, Signal
from PySide6.QtGui import QFont, QPalette, QColor
from PySide6.QtWidgets import QApplication, QMenu
from .tokens import LIGHT, DARK, Palette, FONT_FAMILIES, Radius as R


def build_qss(c: Palette) -> str:
    return f"""
* {{ outline: none; }}
QWidget {{ color: {c.text}; font-size: 13px; }}
QMainWindow, QDialog, QWidget#Canvas {{ background: {c.window}; }}
QLabel {{ background: transparent; }}
QLabel[role="large_title"] {{ font-size: 30px; font-weight: 700; }}
QLabel[role="title"] {{ font-size: 22px; font-weight: 650; }}
QLabel[role="headline"] {{ font-size: 15px; font-weight: 600; }}
QLabel[role="secondary"] {{ color: {c.text_secondary}; }}
QLabel[role="caption"] {{ color: {c.text_secondary}; font-size: 11px; }}

/* ---- Buttons ---- */
QPushButton {{ background: {c.surface_alt}; border: none; border-radius: {R.md}px; padding: 8px 16px; font-weight: 500; min-height: 20px; }}
QPushButton:hover {{ background: {c.surface_hover}; }}
QPushButton:pressed {{ background: {c.separator}; }}
QPushButton:disabled {{ color: {c.text_tertiary}; background: {c.surface_alt}; }}
QPushButton[variant="primary"] {{ background: {c.accent}; color: {c.on_accent}; font-weight: 600; }}
QPushButton[variant="primary"]:hover {{ background: {c.accent_hover}; }}
QPushButton[variant="primary"]:disabled {{ background: {c.accent_tint}; color: {c.text_tertiary}; }}
QPushButton[variant="tinted"] {{ background: {c.accent_tint}; color: {c.accent}; font-weight: 600; }}
QPushButton[variant="tinted"]:hover {{ background: {c.accent_tint}; border: 1px solid {c.accent}; }}
QPushButton[variant="plain"] {{ background: transparent; color: {c.accent}; }}
QPushButton[variant="plain"]:hover {{ background: {c.accent_tint}; }}
QPushButton[variant="danger"] {{ background: {c.danger}; color: white; font-weight: 600; }}
QPushButton[variant="danger"]:hover {{ background: {c.danger}; border: 1px solid rgba(255,255,255,0.35); }}
QPushButton[variant="icon"] {{ background: transparent; border-radius: 17px; padding: 0; min-width: 34px; max-width: 34px; min-height: 34px; max-height: 34px; }}
QPushButton[variant="icon"]:hover {{ background: {c.surface_alt}; }}
QPushButton[variant="icon"]:checked {{ background: {c.accent_tint}; }}

/* ---- Sidebar ---- */
QFrame#Sidebar {{ background: {c.sidebar}; border: none; border-right: 1px solid {c.separator}; }}
QPushButton[sidebarItem="true"] {{ background: transparent; text-align: left; padding: 7px 12px; border-radius: 10px; font-weight: 500; color: {c.text}; }}
QPushButton[sidebarItem="true"]:hover {{ background: {c.surface_hover}; }}
QPushButton[sidebarItem="true"]:checked {{ background: {c.accent_tint}; color: {c.accent}; font-weight: 600; }}
QLabel[role="section"] {{ color: {c.text_tertiary}; font-size: 11px; font-weight: 600; padding: 10px 12px 3px 12px; }}

/* ---- Inputs ---- */
QLineEdit, QPlainTextEdit, QTextEdit, QSpinBox, QDoubleSpinBox {{ background: {c.surface_alt}; border: 1px solid transparent; border-radius: {R.md}px; padding: 8px 12px; selection-background-color: {c.accent_tint}; selection-color: {c.text}; }}
QLineEdit:focus, QTextEdit:focus, QPlainTextEdit:focus, QSpinBox:focus {{ border: 1px solid {c.accent}; background: {c.surface}; }}
QLineEdit[search="true"] {{ border-radius: 18px; padding: 8px 14px 8px 36px; }}
QComboBox {{ background: {c.surface_alt}; border-radius: {R.md}px; padding: 7px 12px; min-height: 20px; }}
QComboBox:hover {{ background: {c.surface_hover}; }}
QComboBox::drop-down {{ border: none; width: 24px; }}
QComboBox QAbstractItemView {{ background: {c.surface}; border: 1px solid {c.separator}; border-radius: 10px; padding: 4px; selection-background-color: {c.accent_tint}; selection-color: {c.text}; }}
QCheckBox {{ spacing: 8px; }}
QCheckBox::indicator {{ width: 18px; height: 18px; border-radius: 9px; border: 1.5px solid {c.text_tertiary}; background: transparent; }}
QCheckBox::indicator:checked {{ background: {c.accent}; border-color: {c.accent}; }}
QRadioButton::indicator {{ width: 18px; height: 18px; border-radius: 9px; border: 1.5px solid {c.text_tertiary}; }}
QRadioButton::indicator:checked {{ border: 5px solid {c.accent}; background: {c.on_accent}; }}

/* ---- Slider / progress ---- */
QSlider::groove:horizontal {{ height: 4px; background: {c.surface_hover}; border-radius: 2px; }}
QSlider::sub-page:horizontal {{ background: {c.accent}; border-radius: 2px; }}
QSlider::handle:horizontal {{ background: white; border: 1px solid {c.separator}; width: 18px; height: 18px; margin: -8px 0; border-radius: 9px; }}
QProgressBar {{ background: {c.surface_alt}; border: none; border-radius: 3px; max-height: 6px; text-align: center; color: transparent; }}
QProgressBar::chunk {{ background: {c.accent}; border-radius: 3px; }}

/* ---- Scrollbars: slim, rounded ---- */
QScrollArea, QAbstractScrollArea {{ background: transparent; border: none; }}
QScrollBar:vertical {{ background: transparent; width: 12px; margin: 2px; }}
QScrollBar::handle:vertical {{ background: {c.text_tertiary}; border-radius: 4px; min-height: 36px; margin: 0 2px; }}
QScrollBar::handle:vertical:hover {{ background: {c.text_secondary}; }}
QScrollBar:horizontal {{ background: transparent; height: 12px; margin: 2px; }}
QScrollBar::handle:horizontal {{ background: {c.text_tertiary}; border-radius: 4px; min-width: 36px; margin: 2px 0; }}
QScrollBar::add-line, QScrollBar::sub-line, QScrollBar::add-page, QScrollBar::sub-page {{ background: none; border: none; width: 0; height: 0; }}

/* ---- Lists / tabs / tooltips / menus ---- */
QListView, QListWidget, QTreeView {{ background: transparent; border: none; }}
QListView::item:selected, QListWidget::item:selected {{ background: {c.accent_tint}; color: {c.text}; border-radius: 8px; }}
QTabBar::tab {{ background: transparent; padding: 8px 14px; color: {c.text_secondary}; border-radius: 10px; margin-right: 4px; }}
QTabBar::tab:selected {{ background: {c.accent_tint}; color: {c.accent}; font-weight: 600; }}
QTabWidget::pane {{ border: none; }}
QToolTip {{ background: {c.surface}; color: {c.text}; border: 1px solid {c.separator}; border-radius: 8px; padding: 6px 10px; }}
QMenu {{ background: {c.surface}; border: 1px solid {c.separator}; border-radius: 14px; padding: 6px; }}
QMenu::item {{ padding: 8px 14px 8px 12px; border-radius: 8px; margin: 1px 0; }}
QMenu::item:selected {{ background: {c.accent}; color: {c.on_accent}; }}
QMenu::item:disabled {{ color: {c.text_tertiary}; }}
QMenu::separator {{ height: 1px; background: {c.separator}; margin: 5px 8px; }}

/* ---- Cards / dialogs ---- */
QFrame[card="true"] {{ background: {c.surface}; border-radius: {R.lg}px; border: 1px solid {c.separator}; }}
QFrame#DialogCard {{ background: {c.surface}; border-radius: {R.xl}px; border: 1px solid {c.separator}; }}
QFrame#Toast {{ background: {c.surface}; border-radius: 16px; border: 1px solid {c.separator}; }}
QFrame#FloatingBar {{ background: {c.surface}; border-radius: 24px; border: 1px solid {c.separator}; }}
QFrame[divider="true"] {{ background: {c.separator}; max-height: 1px; border: none; }}
"""


class ThemeManager(QObject):
    changed = Signal(object)          # emits the active Palette
    _inst = None

    @classmethod
    def instance(cls):
        if cls._inst is None:
            cls._inst = ThemeManager()
        return cls._inst

    def __init__(self):
        super().__init__()
        self.palette_ = LIGHT
        self.mode = "system"

    @property
    def c(self) -> Palette:
        return self.palette_

    def _system_is_dark(self, app) -> bool:
        try:
            return app.styleHints().colorScheme() == Qt.ColorScheme.Dark
        except Exception:
            return False

    def apply(self, app: QApplication, mode: str = "system"):
        self.mode = mode
        dark = mode == "dark" or (mode == "system" and self._system_is_dark(app))
        self.palette_ = DARK if dark else LIGHT
        c = self.palette_
        app.setStyle("Fusion")
        f = QFont(); f.setFamilies(FONT_FAMILIES); f.setPixelSize(13)
        f.setHintingPreference(QFont.PreferNoHinting)
        app.setFont(f)
        pal = QPalette()
        for role, col in [(QPalette.Window, c.window), (QPalette.Base, c.surface), (QPalette.Text, c.text),
                          (QPalette.WindowText, c.text), (QPalette.Button, c.surface_alt),
                          (QPalette.ButtonText, c.text), (QPalette.Highlight, c.accent),
                          (QPalette.HighlightedText, c.on_accent)]:
            pal.setColor(role, QColor(col))
        app.setPalette(pal)
        app.setStyleSheet(build_qss(c))
        self.changed.emit(c)


def style_menu(menu: QMenu) -> QMenu:
    """Rounded, shadowless native-looking context menu. Call on every QMenu you create."""
    menu.setWindowFlags(menu.windowFlags() | Qt.FramelessWindowHint | Qt.NoDropShadowWindowHint)
    menu.setAttribute(Qt.WA_TranslucentBackground, True)
    return menu

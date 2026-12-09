# Lumina UI Kit (PySide6 / Qt 6, 100 % offline)

Run the live preview:  `pip install PySide6` then `python demo.py`

## What's inside `lumina_ui/`
| File | Role |
|---|---|
| `tokens.py` | Colors (light + dark, designed separately), spacing, radii, type scale, font stack |
| `icons.py`  | 56 outline icons (all 16 sidebar sections + editor/viewer/actions), recolored at runtime, HiDPI-safe |
| `theme.py`  | `ThemeManager` (system/light/dark, live switch) + one global stylesheet + `style_menu()` for rounded context menus |
| `components.py` | Button, IconButton, SearchField, Sidebar (16 sections, auto-compact), SectionHeader, EmptyState, Spinner, LoadingView, Toggle, Segmented, ToastManager, ModernDialog, PhotoGridDelegate + `configure_photo_grid`, AlbumCard, FloatingBar |

`icons_svg/` = every icon as a plain .svg file (for Qt resources / packaging).

## Quick start in Lumina
```python
from lumina_ui import *
app = QApplication(sys.argv)
ThemeManager.instance().apply(app, "system")      # or "light" / "dark"

sidebar = Sidebar();  sidebar.selected.connect(your_switch_page)   # keys: search, photos, videos, recent,
                                                                   # albums, favorites, archive, trash, people,
                                                                   # places, events, memories, documents,
                                                                   # creations, locked, settings
btn  = Button("Import", "primary", "import")     # primary | secondary | tinted | plain | danger
tools = IconButton("rotate", "Rotate")
toasts = ToastManager(main_window);  toasts.show("Photo moved to Trash", "success")
if ModernDialog.confirm(self, "Delete 12 photos?", "They go to Trash for 30 days.", "Delete", True, "trash"): ...
menu = style_menu(QMenu(self))                  # rounded context menu
configure_photo_grid(my_QListView, thumb=190)   # rounded thumbs, selection ring, fills each row
```
Dark/light switch at runtime: `ThemeManager.instance().apply(app, "dark")` — icons and custom widgets recolor automatically.

## Notes
* Font: uses *Segoe UI Variable* (Windows 11) → *Segoe UI* (Win 10). Apple's SF Pro can't be bundled (license); to ship a free lookalike, add Inter (OFL) and keep it first in `FONT_FAMILIES`.
* Nothing here touches your database, AI, import, encryption or backup code — it is UI only.
* Not included (needs your real screens): date-separator rows between photo groups, the viewer/editor layouts. Use `SectionHeader`, `FloatingBar`, `label(..., "headline")` for the date headers.

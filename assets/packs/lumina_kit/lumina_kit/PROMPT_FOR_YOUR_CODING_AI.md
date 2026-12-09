Use the attached `lumina_ui/` package as the ONLY design system for Lumina Photo Studio (PySide6). Do not invent new colors, fonts or icons.

Rules
1. Call `ThemeManager.instance().apply(app, "system")` once at startup; add a light/dark/system choice in Settings.
2. Replace the existing sidebar with `Sidebar` (16 sections, keys listed in README) and connect `selected` to the current page switching.
3. Replace every QPushButton/QToolButton with `Button` / `IconButton`; every QMessageBox/QInputDialog with `ModernDialog` or a custom card dialog; every status/notification message with `ToastManager`; every QMenu with `style_menu(QMenu())`.
4. Photo grids -> `configure_photo_grid`; albums -> `AlbumCard`; page titles -> `SectionHeader`; empty pages -> `EmptyState`; busy states -> `LoadingView`/`Spinner`; viewer & editor tool rows -> `FloatingBar`.
5. Need an icon that doesn't exist? Add it to `icons._P` in the same 24x24 outline style (stroke 1.7, round caps).
6. Spacing multiples of 4, corner radii only from `tokens.Radius`, no hard-coded colors outside `tokens.py`.
7. Keep ALL existing features, DB, AI models, import, encryption, backup and media logic untouched. Only UI code changes. Keep it offline.
8. Do it section by section (all 16, then viewer, photo editor, video editor, import windows, settings), run the app after each, and check light AND dark mode and window resizing (900px -> 4K).

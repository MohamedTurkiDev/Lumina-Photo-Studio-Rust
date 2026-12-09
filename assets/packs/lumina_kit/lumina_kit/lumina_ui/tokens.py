"""Lumina design tokens: colors, type, spacing, radii. Single source of truth."""
from dataclasses import dataclass

FONT_FAMILIES = ["Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI", "Inter", "Arial"]

class Space:      # 4-pt grid
    xs, sm, md, lg, xl, xxl = 4, 8, 12, 16, 24, 32

class Radius:
    sm, md, lg, xl, pill = 8, 12, 16, 22, 999

class Type:       # (pixel size, weight)
    large_title = (30, 700)
    title       = (22, 650)
    headline    = (15, 600)
    body        = (13, 400)
    callout     = (13, 500)
    caption     = (11, 400)

SIDEBAR_WIDTH = 248
SIDEBAR_COMPACT = 68
ANIM_FAST, ANIM_MED = 140, 240

@dataclass(frozen=True)
class Palette:
    name: str
    window: str        # main canvas
    sidebar: str
    surface: str       # cards, dialogs
    surface_alt: str   # inputs, hover fills
    surface_hover: str
    text: str
    text_secondary: str
    text_tertiary: str
    separator: str
    accent: str
    accent_hover: str
    accent_tint: str   # translucent accent for selected states
    on_accent: str
    danger: str
    success: str
    warning: str
    overlay: str       # modal dim
    shadow: str

LIGHT = Palette(
    name="light", window="#F5F5F7", sidebar="#ECECF1", surface="#FFFFFF",
    surface_alt="#EEEEF3", surface_hover="#E4E4EA",
    text="#1D1D1F", text_secondary="#6E6E73", text_tertiary="#A1A1A6",
    separator="rgba(60,60,67,0.14)", accent="#0A74F0", accent_hover="#0866D6",
    accent_tint="rgba(10,116,240,0.12)", on_accent="#FFFFFF",
    danger="#E5342B", success="#2DB84D",
    warning="#F59E0B", overlay="rgba(0,0,0,0.28)", shadow="rgba(0,0,0,0.16)")

# Dark is designed, not inverted: warm-neutral layered greys, slightly brighter/softer accent.
DARK = Palette(
    name="dark", window="#141416", sidebar="#1C1C1F", surface="#232326",
    surface_alt="#2C2C30", surface_hover="#36363B",
    text="#F5F5F7", text_secondary="#9A9AA2", text_tertiary="#636368",
    separator="rgba(255,255,255,0.09)", accent="#3D93FF", accent_hover="#5AA4FF",
    accent_tint="rgba(61,147,255,0.18)", on_accent="#FFFFFF",
    danger="#FF6259", success="#4ADE70", warning="#FFB340",
    overlay="rgba(0,0,0,0.55)", shadow="rgba(0,0,0,0.5)")

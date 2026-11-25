# /// script
# requires-python = ">=3.10"
# dependencies = ["PySide6>=6.7"]
# ///
"""Builds Heritara's brand images from the icon master (assets/icon/heritara.svg) and assets/brand.json.

Writes:
  assets/icon/heritara.png, .ico, .icns   the app icon in every format
  src-tauri/icons/                        the icons the Tauri build uses
  static/favicon.png                      the window page icon
  assets/banner.png                       README banner, 1280 x 320 px at 2x
  assets/social-card.png                  GitHub social preview, 1280 x 640 px
  assets/brand-board.png                  brand board, 1600 x 1250 px at 2x
  docs/icon.svg, social-card.png, apple-touch-icon.png   copies for the GitHub Pages site

Run from the repo root (needs uv, https://docs.astral.sh/uv/):
  uv run assets/make_assets.py
Works on Windows, macOS and Linux. If the colours in src/routes/+layout.svelte change,
update assets/brand.json to match, then run this again.
"""

import json
import struct
import sys
from pathlib import Path

from PySide6.QtCore import QBuffer, QByteArray, QIODevice, QPointF, QRectF, Qt
from PySide6.QtGui import (
    QColor,
    QFont,
    QFontDatabase,
    QFontMetrics,
    QGuiApplication,
    QImage,
    QPainter,
    QPainterPath,
    QPen,
)
from PySide6.QtSvg import QSvgRenderer

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
MASTER = ASSETS / "icon" / "heritara.svg"

BRAND = json.loads((ASSETS / "brand.json").read_text(encoding="utf-8"))
NAME = BRAND["name"]
TAGLINE = BRAND["tagline"]
SUBLINE = BRAND["subline"]

# The app's dark theme (src/routes/+layout.svelte), through brand.json.
DARK = BRAND["themes"]["dark"]
BG, BORDER, TEXT, TEXT_SECONDARY = DARK["bg"], DARK["border"], DARK["text"], DARK["text_secondary"]
TEXT_MUTED = "#6E6E73"  # social card subline only; the app has no third text colour.

# The app uses the system UI font and has no monospace font of its own.
SANS = BRAND["fonts"]["ui"]
MONO = BRAND["fonts"]["mono"]

ICO_SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
# macOS .icns entries: type code and pixel size (including the @2x sizes).
ICNS_TYPES = [
    # 16 and 32 px at 1x are left out: their types need raw ARGB, not PNG. macOS scales ic11 and ic12.
    (b"ic07", 128), (b"ic08", 256),
    (b"ic09", 512), (b"ic10", 1024), (b"ic11", 32), (b"ic12", 64), (b"ic13", 256),
    (b"ic14", 512),
]
# Tauri build icons kept in the repo, with their pixel sizes.
TAURI_PNGS = {
    "32x32.png": 32, "128x128.png": 128, "128x128@2x.png": 256, "icon.png": 512,
    "Square30x30Logo.png": 30, "Square44x44Logo.png": 44, "Square71x71Logo.png": 71,
    "Square89x89Logo.png": 89, "Square107x107Logo.png": 107, "Square142x142Logo.png": 142,
    "Square150x150Logo.png": 150, "Square284x284Logo.png": 284,
    "Square310x310Logo.png": 310, "StoreLogo.png": 50,
}


def svg_renderer() -> QSvgRenderer:
    renderer = QSvgRenderer(QByteArray(MASTER.read_bytes()))
    if not renderer.isValid():
        sys.exit(f"Cannot read the icon master: {MASTER}")
    return renderer


def icon_image(size: int) -> QImage:
    image = QImage(size, size, QImage.Format.Format_ARGB32_Premultiplied)
    image.fill(Qt.GlobalColor.transparent)
    painter = QPainter(image)
    painter.setRenderHint(QPainter.RenderHint.Antialiasing)
    svg_renderer().render(painter, QRectF(0, 0, size, size))
    painter.end()
    return image


def png_bytes(image: QImage) -> bytes:
    data = QByteArray()
    buffer = QBuffer(data)
    buffer.open(QIODevice.OpenModeFlag.WriteOnly)
    image.save(buffer, "PNG")
    return bytes(data)


def write_ico(path: Path, sizes: list[int]) -> None:
    pngs = [png_bytes(icon_image(s)) for s in sizes]
    out = struct.pack("<HHH", 0, 1, len(pngs))
    offset = 6 + 16 * len(pngs)
    for size, data in zip(sizes, pngs):
        side = 0 if size >= 256 else size
        out += struct.pack("<BBBBHHII", side, side, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    path.write_bytes(out + b"".join(pngs))


def write_icns(path: Path) -> None:
    chunks = b""
    for code, size in ICNS_TYPES:
        data = png_bytes(icon_image(size))
        chunks += code + struct.pack(">I", len(data) + 8) + data
    path.write_bytes(b"icns" + struct.pack(">I", len(chunks) + 8) + chunks)


def font(families: list[str], px: float, weight: QFont.Weight) -> QFont:
    available = set(QFontDatabase.families())
    match = [f for f in families if f in available]
    if sys.platform == "darwin" and families is SANS:
        match = []  # SF Pro, the app's font on macOS, is only reachable as the system font.
    result = QFont() if match else QFontDatabase.systemFont(QFontDatabase.SystemFont.GeneralFont)
    if match:
        result.setFamilies(match)
    if families is MONO and not match:
        result = QFontDatabase.systemFont(QFontDatabase.SystemFont.FixedFont)
    result.setPixelSize(round(px))
    result.setWeight(weight)
    return result


def fit(base: QFont, text: str, max_width: float) -> QFont:
    """Shrink the font 2 px at a time until the text fits max_width."""
    result = QFont(base)
    while QFontMetrics(result).horizontalAdvance(text) > max_width - 8 and result.pixelSize() > 12:
        result.setPixelSize(result.pixelSize() - 2)
    if result.pixelSize() < base.pixelSize():
        print(f'Warning: "{text}" shrank to {result.pixelSize()} px to fit.')
    return result


def make_banner(path: Path, scale: int = 2) -> None:
    """README banner: rounded dark panel, icon left, name and tagline right, centred as one group."""
    w, h = 1280, 320
    image = QImage(w * scale, h * scale, QImage.Format.Format_ARGB32_Premultiplied)
    image.fill(Qt.GlobalColor.transparent)
    p = QPainter(image)
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    p.setRenderHint(QPainter.RenderHint.TextAntialiasing)
    p.scale(scale, scale)

    panel = QPainterPath()
    panel.addRoundedRect(QRectF(0.5, 0.5, w - 1, h - 1), 24, 24)
    p.fillPath(panel, QColor(BG))
    p.setPen(QPen(QColor(BORDER), 1))
    p.drawPath(panel)

    icon_size, gap = 176, 44
    name_font = font(SANS, 96, QFont.Weight.DemiBold)
    tag_font = font(MONO, 24, QFont.Weight.Normal)
    name_m, tag_m = QFontMetrics(name_font), QFontMetrics(tag_font)
    text_w = max(name_m.horizontalAdvance(NAME), tag_m.horizontalAdvance(TAGLINE))
    left = (w - (icon_size + gap + text_w)) / 2
    svg_renderer().render(p, QRectF(left, (h - icon_size) / 2, icon_size, icon_size))

    # Name cap height and tagline x-height block, centred on the panel.
    line_gap = 30
    block = name_m.capHeight() + line_gap + tag_m.capHeight()
    name_base = (h - block) / 2 + name_m.capHeight()
    tag_base = name_base + line_gap + tag_m.capHeight()
    x = left + icon_size + gap
    p.setFont(name_font)
    p.setPen(QColor(TEXT))
    p.drawText(QPointF(x - name_font.pixelSize() * 0.035, name_base), NAME)
    p.setFont(tag_font)
    p.setPen(QColor(TEXT_SECONDARY))
    p.drawText(QPointF(x, tag_base), TAGLINE)
    p.end()
    image.save(str(path))


def make_social_card(path: Path) -> None:
    """GitHub social card in the fixed repo-card layout (same values as the standards script)."""
    width, height, safe = 1280, 640, 80
    icon_size, icon_top, icon_gap = 168, 150, 40
    image = QImage(width, height, QImage.Format.Format_ARGB32)
    image.fill(QColor(BG))
    p = QPainter(image)
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    p.setRenderHint(QPainter.RenderHint.TextAntialiasing)
    safe_w = width - 2 * safe

    name_font = font(SANS, 112, QFont.Weight.DemiBold)
    name_font.setLetterSpacing(QFont.SpacingType.PercentageSpacing, 98)
    icon_part = icon_size + icon_gap
    name_font = fit(name_font, NAME, safe_w - icon_part)
    name_w = QFontMetrics(name_font).horizontalAdvance(NAME)
    left = (width - (icon_part + name_w)) / 2
    svg_renderer().render(p, QRectF(left, icon_top, icon_size, icon_size))
    baseline = icon_top + icon_size / 2 + QFontMetrics(name_font).capHeight() / 2
    p.setFont(name_font)
    p.setPen(QColor(TEXT))
    p.drawText(QPointF(left + icon_part - name_font.pixelSize() * 0.035, baseline), NAME)

    for text, px, colour, y in ((TAGLINE, 34, TEXT_SECONDARY, 420), (SUBLINE, 24, TEXT_MUTED, 476)):
        f = fit(font(MONO, px, QFont.Weight.Normal), text, safe_w)
        p.setFont(f)
        p.setPen(QColor(colour))
        p.drawText(QPointF((width - QFontMetrics(f).horizontalAdvance(text)) / 2, y), text)
    p.end()
    image.save(str(path))


def main() -> None:
    app = QGuiApplication(sys.argv[:1])  # noqa: F841 - Qt needs an application object for fonts.
    icon_dir = ASSETS / "icon"
    tauri = ROOT / "src-tauri" / "icons"

    icon_image(1024).save(str(icon_dir / "heritara.png"))
    write_ico(icon_dir / "heritara.ico", ICO_SIZES)
    write_icns(icon_dir / "heritara.icns")
    for name, size in TAURI_PNGS.items():
        icon_image(size).save(str(tauri / name))
    (tauri / "icon.ico").write_bytes((icon_dir / "heritara.ico").read_bytes())
    (tauri / "icon.icns").write_bytes((icon_dir / "heritara.icns").read_bytes())
    icon_image(64).save(str(ROOT / "static" / "favicon.png"))
    print("Icons written: assets/icon/, src-tauri/icons/, static/favicon.png")

    make_banner(ASSETS / "banner.png")
    make_social_card(ASSETS / "social-card.png")
    print("Banner and social card written: assets/banner.png, assets/social-card.png")

    # Copies for the GitHub Pages site, which can only serve files inside docs/.
    docs = ROOT / "docs"
    if docs.is_dir():
        (docs / "icon.svg").write_bytes(MASTER.read_bytes())
        (docs / "social-card.png").write_bytes((ASSETS / "social-card.png").read_bytes())
        icon_image(180).save(str(docs / "apple-touch-icon.png"))
        print("Site copies written: docs/icon.svg, docs/social-card.png, docs/apple-touch-icon.png")

    sys.path.insert(0, str(ASSETS))
    from brand_board import Board, contrast

    board = Board(BRAND, ASSETS)
    board.render().save(str(ASSETS / "brand-board.png"))
    print("Brand board written: assets/brand-board.png")
    for key, t in board.themes.items():
        for token in ("text", "text_secondary"):
            if (ratio := contrast(t[token], t["bg"])) < 4.5:
                print(f"Warning: {key} {token} is {ratio:.1f}:1 on the background (below 4.5:1)")


if __name__ == "__main__":
    main()

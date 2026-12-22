#!/usr/bin/env python3
"""Generate Ompong brand assets (SVG + PNG) from the locked geometry.

Geometry (design spec, viewBox 512): ring mean radius 140, stroke 72,
diagonal slit width 34 at -45 degrees, teal enamel segment from -40 to -14
degrees directly below the slit (visual audit: a wider slit read as letter C,
not O). Small-size optical variant (<=32 px): mean radius 168, stroke 88,
slit 42, so the glyph fills the tile and stays readable at 16 px. PNGs are
rendered with Pillow at 4x supersampling using the same numbers; the brand
sheet is generated here too. No external assets.
"""
import math
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "brand"
OUT.mkdir(parents=True, exist_ok=True)

PETROL = (12, 43, 46, 255)
TEAL = (14, 124, 107, 255)
BONE = (244, 241, 232, 255)
DARK_BG = (11, 29, 31, 255)
TEAL_DARK = (53, 183, 158, 255)
BLACK = (0, 0, 0, 255)
WHITE = (255, 255, 255, 255)
TRANSPARENT = (0, 0, 0, 0)


def svg(ring: str, accent: str, bg: str | None, small: bool = False) -> str:
    r, stroke, slit = (168, 88, 42) if small else (140, 72, 34)
    # Slit centre on the ring at -45 degrees.
    cx = 256 + r * math.cos(math.radians(-45))
    cy = 256 + r * math.sin(math.radians(-45))
    # Teal segment endpoints at -40 and -14 degrees.
    x1 = 256 + r * math.cos(math.radians(-40)); y1 = 256 + r * math.sin(math.radians(-40))
    x2 = 256 + r * math.cos(math.radians(-14)); y2 = 256 + r * math.sin(math.radians(-14))
    bg_rect = f'<rect width="512" height="512" rx="112" fill="{bg}"/>\n  ' if bg else ""
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" role="img" aria-label="Ompong Browser">
  <defs>
    <mask id="celah" maskUnits="userSpaceOnUse" x="0" y="0" width="512" height="512">
      <rect width="512" height="512" fill="#fff"/>
      <rect x="{cx - slit / 2:.1f}" y="{cy - 80:.1f}" width="{slit}" height="160" fill="#000" transform="rotate(45 {cx:.1f} {cy:.1f})"/>
    </mask>
  </defs>
  {bg_rect}<g mask="url(#celah)" fill="none" stroke-width="{stroke}">
    <circle cx="256" cy="256" r="{r}" stroke="{ring}"/>
    <path d="M{x1:.1f} {y1:.1f} A{r} {r} 0 0 1 {x2:.1f} {y2:.1f}" stroke="{accent}" stroke-linecap="butt"/>
  </g>
</svg>
'''


def render(size: int, ring, accent, bg, small: bool = False) -> Image.Image:
    """Render at 4x then downscale. bg=None means transparent glyph."""
    ss = 4
    canvas = 512 * ss
    im = Image.new("RGBA", (canvas, canvas), bg if bg else TRANSPARENT)
    if bg:
        # Rounded app-icon tile.
        tile = Image.new("RGBA", (canvas, canvas), TRANSPARENT)
        ImageDraw.Draw(tile).rounded_rectangle([0, 0, canvas - 1, canvas - 1], radius=112 * ss, fill=bg)
        im = tile
    glyph = Image.new("RGBA", (canvas, canvas), TRANSPARENT)
    d = ImageDraw.Draw(glyph)
    r, stroke, slit = (168, 88, 42) if small else (140, 72, 34)
    box = [(256 - r) * ss, (256 - r) * ss, (256 + r) * ss, (256 + r) * ss]
    d.ellipse(box, outline=ring, width=stroke * ss)
    d.arc(box, start=-40, end=-14, fill=accent, width=stroke * ss)
    # Cut the diagonal slit with a rotated rectangle mask.
    mask = Image.new("L", (canvas, canvas), 255)
    md = ImageDraw.Draw(mask)
    cx = (256 + r * math.cos(math.radians(-45))) * ss
    cy = (256 + r * math.sin(math.radians(-45))) * ss
    # Tangential direction at -45deg is (sin45, cos45); radial is (cos-45, sin-45).
    tx, ty = math.sin(math.radians(45)), math.cos(math.radians(45))
    rx, ry = math.cos(math.radians(-45)), math.sin(math.radians(-45))
    hw, hl = slit / 2 * ss, 80 * ss
    pts = [
        (cx + tx * hw + rx * hl, cy + ty * hw + ry * hl),
        (cx - tx * hw + rx * hl, cy - ty * hw + ry * hl),
        (cx - tx * hw - rx * hl, cy - ty * hw - ry * hl),
        (cx + tx * hw - rx * hl, cy + ty * hw - ry * hl),
    ]
    md.polygon(pts, fill=0)
    glyph.putalpha(ImageChops.multiply(glyph.getchannel("A"), mask))
    im.alpha_composite(glyph)
    return im.resize((size, size), Image.LANCZOS)



def _font(size: int, bold: bool = False) -> ImageFont.ImageFont:
    candidates = [
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf" if bold else "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf" if bold else "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]
    for path in candidates:
        if Path(path).exists():
            return ImageFont.truetype(path, size)
    return ImageFont.load_default()


def brand_sheet() -> None:
    """1600x1120 sheet with safe margins; every label fully inside the canvas."""
    W, H, M = 1600, 1120, 72
    sheet = Image.new("RGBA", (W, H), BONE)
    d = ImageDraw.Draw(sheet)
    # Hero tiles: light + dark app icon.
    tile = 520
    sheet.alpha_composite(render(tile, PETROL, TEAL, BONE), (M, 64))
    sheet.alpha_composite(render(tile, BONE, TEAL_DARK, DARK_BG), (W - M - tile, 64))
    d.rounded_rectangle([M, 64, M + tile - 1, 64 + tile - 1], radius=112, outline=(216, 210, 194, 255), width=2)
    # Wordmark + tagline.
    d.text((M, 640), "Ompong", font=_font(64, bold=True), fill=PETROL)
    d.text((M, 724), "Ringan di RAM. Tertutup untuk pelacak.", font=_font(34), fill=TEAL)
    # Actual-size row, baseline-aligned, labels below with bottom margin.
    baseline = 980
    x = M
    for size in (16, 32, 48, 128):
        icon = render(size, PETROL, TEAL, BONE, small=size <= 32)
        cell_w = max(size + 20, 96)
        ix = x + (cell_w - size) // 2
        # Thin cell outline so the tiny 16 px icon is locatable at actual size.
        d.rounded_rectangle([x, baseline - 140, x + cell_w, baseline + 8], radius=10, fill=(255, 252, 245, 255), outline=(216, 210, 194, 255), width=2)
        sheet.alpha_composite(icon, (ix, baseline - 140 + (148 - size) // 2))
        label = f"{size}px"
        tw = d.textlength(label, font=_font(28))
        d.text((x + (cell_w - tw) / 2, baseline + 22), label, font=_font(28), fill=PETROL)
        x += cell_w + 44
    # 16 px magnified x8 with nearest-neighbour so pixels are honest.
    mag = render(16, PETROL, TEAL, BONE, small=True).resize((128, 128), Image.NEAREST)
    mx = W - M - 128
    d.rounded_rectangle([mx - 10, baseline - 140, mx + 138, baseline + 8], radius=10, fill=(255, 252, 245, 255), outline=(216, 210, 194, 255), width=2)
    sheet.alpha_composite(mag, (mx, baseline - 140 + (148 - 128) // 2))
    label = "16px x8"
    tw = d.textlength(label, font=_font(28))
    d.text((mx + (128 - tw) / 2, baseline + 22), label, font=_font(28), fill=PETROL)
    sheet.convert("RGB").save(OUT / "brand-sheet.png")


def main() -> None:
    files = {
        "ompong-logo.svg": svg("#0C2B2E", "#0E7C6B", None),
        "ompong-logo-dark.svg": svg("#F4F1E8", "#35B79E", None),
        "ompong-logo-mono-black.svg": svg("#000000", "#000000", None),
        "ompong-logo-mono-white.svg": svg("#FFFFFF", "#FFFFFF", None),
        "ompong-app-icon.svg": svg("#0C2B2E", "#0E7C6B", "#F4F1E8"),
        "ompong-app-icon-dark.svg": svg("#F4F1E8", "#35B79E", "#0B1D1F"),
        "favicon.svg": svg("#0C2B2E", "#0E7C6B", None, small=True),
    }
    for name, text in files.items():
        (OUT / name).write_text(text)

    for size in (16, 32, 48, 128, 256, 512):
        small = size <= 32
        render(size, PETROL, TEAL, BONE, small).save(OUT / f"ompong-icon-{size}.png")
        render(size, PETROL, TEAL, None, small).save(OUT / f"ompong-logo-{size}.png")
    render(512, BONE, TEAL_DARK, DARK_BG).save(OUT / "ompong-icon-dark-512.png")
    render(512, BLACK, BLACK, None).save(OUT / "ompong-logo-mono-black-512.png")
    render(512, WHITE, WHITE, None).save(OUT / "ompong-logo-mono-white-512.png")
    # Multi-size ICO for Windows.
    ico_sizes = [(16, 16), (32, 32), (48, 48), (128, 128), (256, 256)]
    render(256, PETROL, TEAL, BONE).save(OUT / "ompong.ico", sizes=ico_sizes)
    brand_sheet()
    print("brand assets written to", OUT)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""
Generate the complete LDive / Landdive brand asset suite with 4x supersampling:
  - src/brand/mark.png (128x128 RGBA) & src/brand/mark.svg
  - src/brand/wordmark.png (390x100 RGBA) & src/brand/wordmark.svg
  - src/brand/wordmark-dark.png (390x100 RGBA) & src/brand/wordmark-dark.svg
  - packaging/landdive.png (256x256 RGBA), packaging/landdive.ico (multi-size), packaging/landdive.svg
"""

from __future__ import annotations

import os
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
BRAND_DIR = ROOT / "src" / "brand"
PKG_DIR = ROOT / "packaging"
PREVIEW_DIR = Path(os.environ.get("TEMP", ".")) / "landdive-brand-preview"

FONT_BOLD = r"C:\Windows\Fonts\segoeuib.ttf"
FONT_SEMI = r"C:\Windows\Fonts\seguisb.ttf"
FONT_MONO_BOLD = r"C:\Windows\Fonts\consolab.ttf"


def get_font(path: str, size: int) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(path, size)


def make_gradient_squircle(size: int) -> Image.Image:
    """Create a 4x supersampled deep-navy to electric-cyan rounded badge with LDive monogram."""
    S = 4
    W = size * S
    img = Image.new("RGBA", (W, W), (0, 0, 0, 0))

    # Build diagonal gradient
    grad = Image.new("RGBA", (W, W), (0, 0, 0, 255))
    gd = ImageDraw.Draw(grad)
    # Smooth diagonal bands
    for y in range(W):
        t = y / max(1, W - 1)
        r = int(10 + 4 * t)
        g = int(31 + 115 * t)
        b = int(78 + 150 * t)
        gd.line([(0, y), (W, y)], fill=(r, g, b, 255))

    # Add subtle radial cyan highlight top-right
    glow = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    gld = ImageDraw.Draw(glow)
    cx, cy = int(W * 0.78), int(W * 0.20)
    max_r = int(W * 0.72)
    for step in range(18, 0, -1):
        rad = int(max_r * (step / 18.0))
        a = int(18 * (1.0 - step / 19.0) * 1.8)
        gld.ellipse([cx - rad, cy - rad, cx + rad, cy + rad], fill=(56, 189, 248, a))
    grad = Image.alpha_composite(grad, glow)

    # Rounded square mask
    pad = int(W * 0.04)
    radius = int(W * 0.24)
    mask = Image.new("L", (W, W), 0)
    md = ImageDraw.Draw(mask)
    md.rounded_rectangle([pad, pad, W - pad, W - pad], radius=radius, fill=255)
    img.paste(grad, (0, 0), mask)

    d = ImageDraw.Draw(img)
    # Crisp inner rim highlight
    d.rounded_rectangle(
        [pad + int(S * 1.2), pad + int(S * 1.2), W - pad - int(S * 1.2), W - pad - int(S * 1.2)],
        radius=radius - int(S * 1.2),
        outline=(186, 230, 253, 95),
        width=max(2, int(W * 0.015)),
    )

    # Top kinetic dive chevron / cursor swoop emblem
    wing_pts = [
        (W * 0.22, W * 0.20),
        (W * 0.56, W * 0.20),
        (W * 0.43, W * 0.34),
        (W * 0.74, W * 0.34),
        (W * 0.62, W * 0.45),
        (W * 0.28, W * 0.45),
    ]
    d.polygon(wing_pts, fill=(224, 242, 254, 240))
    # Vibrant orange dive-point dot at top-right of the swoop
    dr = W * 0.068
    dx, dy = W * 0.76, W * 0.24
    d.ellipse([dx - dr, dy - dr, dx + dr, dy + dr], fill=(255, 107, 44, 255))

    # Crisp centered "LDive" monogram
    f_ld = get_font(FONT_BOLD, int(W * 0.285))
    text = "LDive"
    bbox = d.textbbox((0, 0), text, font=f_ld)
    tw = bbox[2] - bbox[0]
    th = bbox[3] - bbox[1]
    tx = (W - tw) / 2.0 - bbox[0]
    ty = W * 0.52 - bbox[1]
    # Subtle drop shadow for legibility at small sizes
    d.text((tx, ty + W * 0.016), text, font=f_ld, fill=(6, 20, 48, 165))
    d.text((tx, ty), text, font=f_ld, fill=(255, 255, 255, 255))

    # Thin bottom electric-cyan accent bar
    d.rounded_rectangle(
        [W * 0.24, W * 0.855, W * 0.76, W * 0.89],
        radius=W * 0.018,
        fill=(125, 211, 252, 220),
    )

    return img.resize((size, size), Image.Resampling.LANCZOS)


def make_wordmark(dark: bool, width: int = 390, height: int = 100) -> Image.Image:
    """Create 4x supersampled horizontal LDive / LANDDIVE wordmark for light or dark theme."""
    S = 4
    W, H = width * S, height * S
    img = Image.new("RGBA", (W, H), (0, 0, 0, 0))

    # Left badge icon
    badge_sz = int(H * 0.84)
    badge = make_gradient_squircle(badge_sz // S).resize((badge_sz, badge_sz), Image.Resampling.LANCZOS)
    img.alpha_composite(badge, (int(H * 0.08), (H - badge_sz) // 2))

    d = ImageDraw.Draw(img)
    text_x = int(H * 0.08) + badge_sz + int(H * 0.18)

    # Primary "LDive" bold title (two-tone)
    f_main = get_font(FONT_BOLD, int(H * 0.52))
    col_ld = (56, 189, 248, 255) if dark else (2, 132, 199, 255)
    col_ive = (248, 250, 252, 255) if dark else (15, 23, 42, 255)
    col_dot = (255, 107, 44, 255)
    col_sub = (148, 163, 184, 255) if dark else (71, 85, 105, 255)

    y_main = int(H * 0.04)
    d.text((text_x, y_main), "LD", font=f_main, fill=col_ld)
    w_ld = d.textlength("LD", font=f_main)
    d.text((text_x + w_ld, y_main), "ive", font=f_main, fill=col_ive)
    w_ive = d.textlength("ive", font=f_main)

    # Orange precision dot after LDive
    dot_r = int(H * 0.068)
    dot_x = text_x + w_ld + w_ive + int(H * 0.06)
    dot_y = y_main + int(H * 0.44)
    d.ellipse([dot_x, dot_y, dot_x + dot_r * 2, dot_y + dot_r * 2], fill=col_dot)

    # Subtle tracked subtitle "LANDDIVE · WINDOWS"
    f_sub = get_font(FONT_SEMI, int(H * 0.175))
    sub = "L A N D D I V E"
    d.text((text_x + int(S * 1.5), int(H * 0.69)), sub, font=f_sub, fill=col_sub)

    return img.resize((width, height), Image.Resampling.LANCZOS)


def write_svgs() -> None:
    mark_svg = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" width="128" height="128" role="img" aria-label="LDive — Landdive">
  <defs>
    <linearGradient id="ldive-bg" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#0A1F4E"/>
      <stop offset="55%" stop-color="#0284C7"/>
      <stop offset="100%" stop-color="#06B6D4"/>
    </linearGradient>
    <radialGradient id="ldive-glow" cx="78%" cy="20%" r="65%">
      <stop offset="0%" stop-color="#7DD3FC" stop-opacity="0.45"/>
      <stop offset="100%" stop-color="#38BDF8" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect x="5" y="5" width="118" height="118" rx="30" fill="url(#ldive-bg)"/>
  <rect x="5" y="5" width="118" height="118" rx="30" fill="url(#ldive-glow)"/>
  <rect x="6.5" y="6.5" width="115" height="115" rx="28.5" fill="none" stroke="#BAE6FD" stroke-opacity="0.38" stroke-width="2"/>
  <polygon points="28,25 72,25 55,43 95,43 79,57 36,57" fill="#E0F2FE"/>
  <circle cx="97" cy="30" r="8.5" fill="#FF6B2C"/>
  <text x="64" y="96" text-anchor="middle" font-family="'Segoe UI', -apple-system, BlinkMacSystemFont, sans-serif" font-weight="800" font-size="35" letter-spacing="-0.5" fill="#FFFFFF">LDive</text>
  <rect x="31" y="109" width="66" height="4.5" rx="2.25" fill="#7DD3FC" fill-opacity="0.88"/>
</svg>
"""

    def wordmark_svg(dark: bool) -> str:
        ld_col = "#38BDF8" if dark else "#0284C7"
        ive_col = "#F8FAFC" if dark else "#0F172A"
        sub_col = "#94A3B8" if dark else "#475569"
        return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 468 120" width="468" height="120" role="img" aria-label="LDive — Landdive">
  <defs>
    <linearGradient id="wm-bg" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#0A1F4E"/>
      <stop offset="55%" stop-color="#0284C7"/>
      <stop offset="100%" stop-color="#06B6D4"/>
    </linearGradient>
    <radialGradient id="wm-glow" cx="78%" cy="20%" r="65%">
      <stop offset="0%" stop-color="#7DD3FC" stop-opacity="0.45"/>
      <stop offset="100%" stop-color="#38BDF8" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <g transform="translate(8 8) scale(0.8125)">
    <rect x="5" y="5" width="118" height="118" rx="30" fill="url(#wm-bg)"/>
    <rect x="5" y="5" width="118" height="118" rx="30" fill="url(#wm-glow)"/>
    <rect x="6.5" y="6.5" width="115" height="115" rx="28.5" fill="none" stroke="#BAE6FD" stroke-opacity="0.38" stroke-width="2"/>
    <polygon points="28,25 72,25 55,43 95,43 79,57 36,57" fill="#E0F2FE"/>
    <circle cx="97" cy="30" r="8.5" fill="#FF6B2C"/>
    <text x="64" y="96" text-anchor="middle" font-family="'Segoe UI', -apple-system, BlinkMacSystemFont, sans-serif" font-weight="800" font-size="35" letter-spacing="-0.5" fill="#FFFFFF">LDive</text>
    <rect x="31" y="109" width="66" height="4.5" rx="2.25" fill="#7DD3FC" fill-opacity="0.88"/>
  </g>
  <text x="132" y="72" font-family="'Segoe UI', -apple-system, BlinkMacSystemFont, sans-serif" font-weight="800" font-size="64" letter-spacing="-1.5">
    <tspan fill="{ld_col}">LD</tspan><tspan fill="{ive_col}">ive</tspan>
  </text>
  <circle cx="314" cy="64" r="8.5" fill="#FF6B2C"/>
  <text x="136" y="103" font-family="'Segoe UI', -apple-system, BlinkMacSystemFont, sans-serif" font-weight="600" font-size="20" letter-spacing="7.5" fill="{sub_col}">LANDDIVE</text>
</svg>
"""

    (BRAND_DIR / "mark.svg").write_text(mark_svg, encoding="utf-8")
    (BRAND_DIR / "wordmark.svg").write_text(wordmark_svg(dark=False), encoding="utf-8")
    (BRAND_DIR / "wordmark-dark.svg").write_text(wordmark_svg(dark=True), encoding="utf-8")
    (PKG_DIR / "landdive.svg").write_text(mark_svg, encoding="utf-8")


def main() -> None:
    BRAND_DIR.mkdir(parents=True, exist_ok=True)
    PKG_DIR.mkdir(parents=True, exist_ok=True)
    PREVIEW_DIR.mkdir(parents=True, exist_ok=True)

    mark_128 = make_gradient_squircle(128)
    mark_256 = make_gradient_squircle(256)
    wm_light = make_wordmark(dark=False, width=390, height=100)
    wm_dark = make_wordmark(dark=True, width=390, height=100)

    mark_128.save(BRAND_DIR / "mark.png")
    wm_light.save(BRAND_DIR / "wordmark.png")
    wm_dark.save(BRAND_DIR / "wordmark-dark.png")
    mark_256.save(PKG_DIR / "landdive.png")
    mark_256.save(
        PKG_DIR / "landdive.ico",
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    write_svgs()

    # Build side-by-side preview sheet (light & dark canvas)
    sheet = Image.new("RGBA", (860, 290), (248, 250, 252, 255))
    sd = ImageDraw.Draw(sheet)
    sd.rectangle([430, 0, 860, 290], fill=(15, 23, 42, 255))
    sheet.alpha_composite(mark_128, (30, 26))
    sheet.alpha_composite(wm_light, (20, 168))
    sheet.alpha_composite(mark_128, (460, 26))
    sheet.alpha_composite(wm_dark, (450, 168))
    preview_path = PREVIEW_DIR / "ldive_brand_sheet.png"
    sheet.convert("RGB").save(preview_path)
    print(f"Generated LDive brand assets! Preview: {preview_path}")


if __name__ == "__main__":
    main()

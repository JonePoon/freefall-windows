#!/usr/bin/env python3
"""
Generate crisp, antialiased animated GIF demos for Freefall Windows Multi-LLM.
Zero emoji glyph fallback issues: all badges, checkboxes, and accents are vector-drawn.
Outputs into docs/assets/:
  1. demo-hero-windows.gif    - End-to-end Windows desktop agent: UIA + Unicode typing + click-through ink
  2. demo-providers-ui.gif    - Settings -> Model / LLM preset switching & Test Connection
  3. demo-modes-safety.gif    - Guide / Dry-run / Drive confirm gate & Global Esc x2 emergency stop
"""

from __future__ import annotations

import math
import os
from pathlib import Path
from typing import Sequence

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
ASSETS_DIR = ROOT / "docs" / "assets"
PREVIEW_DIR = Path(os.environ.get("TEMP", ".")) / "freefall-demo-previews"

FONT_CN_REG = r"C:\Windows\Fonts\msyh.ttc"
FONT_CN_BOLD = r"C:\Windows\Fonts\msyhbd.ttc"
FONT_MONO = r"C:\Windows\Fonts\consola.ttf"
FONT_MONO_BOLD = r"C:\Windows\Fonts\consolab.ttf"

_FONT_CACHE: dict[tuple[str, int], ImageFont.FreeTypeFont] = {}


def font(path: str, size: int) -> ImageFont.FreeTypeFont:
    key = (path, size)
    if key not in _FONT_CACHE:
        _FONT_CACHE[key] = ImageFont.truetype(path, size)
    return _FONT_CACHE[key]


def ease_in_out(t: float) -> float:
    t = max(0.0, min(1.0, t))
    return t * t * (3.0 - 2.0 * t)


def ease_out(t: float) -> float:
    t = max(0.0, min(1.0, t))
    return 1.0 - (1.0 - t) ** 3


def lerp(a: float, b: float, t: float) -> float:
    return a + (b - a) * t


def draw_rounded_box(
    draw: ImageDraw.ImageDraw,
    xy: tuple[float, float, float, float],
    radius: float,
    fill=None,
    outline=None,
    width: int = 1,
) -> None:
    draw.rounded_rectangle(xy, radius=radius, fill=fill, outline=outline, width=width)


def draw_checkbox(draw: ImageDraw.ImageDraw, x: float, y: float, size: int = 14) -> None:
    draw_rounded_box(
        draw,
        (x, y, x + size, y + size),
        radius=3,
        fill=(14, 165, 233, 255),
        outline=(125, 211, 252, 255),
        width=1,
    )
    # Crisp vector checkmark
    draw.line(
        [
            (x + size * 0.22, y + size * 0.52),
            (x + size * 0.44, y + size * 0.74),
            (x + size * 0.80, y + size * 0.28),
        ],
        fill=(255, 255, 255, 255),
        width=2,
    )


def draw_shield_icon(draw: ImageDraw.ImageDraw, x: float, y: float, color=(56, 189, 248, 255)) -> None:
    pts = [
        (x + 7, y),
        (x + 14, y + 3),
        (x + 13, y + 10),
        (x + 7, y + 15),
        (x + 1, y + 10),
        (x, y + 3),
    ]
    draw.polygon(pts, fill=(color[0], color[1], color[2], 60), outline=color)
    draw.line([(x + 4, y + 7), (x + 6.5, y + 10), (x + 10.5, y + 5)], fill=color, width=2)


def draw_warn_icon(draw: ImageDraw.ImageDraw, x: float, y: float, color=(253, 224, 71, 255)) -> None:
    pts = [(x + 8, y), (x + 16, y + 14), (x, y + 14)]
    draw.polygon(pts, fill=(color[0], color[1], color[2], 55), outline=color)
    draw.line([(x + 8, y + 4), (x + 8, y + 9)], fill=color, width=2)
    draw.ellipse([x + 7, y + 11, x + 9, y + 13], fill=color)


def draw_dashed_rect(
    draw: ImageDraw.ImageDraw,
    xy: tuple[float, float, float, float],
    color,
    width: int = 2,
    dash: int = 8,
    gap: int = 5,
) -> None:
    x0, y0, x1, y1 = xy
    x = x0
    while x < x1:
        nx = min(x + dash, x1)
        draw.line([(x, y0), (nx, y0)], fill=color, width=width)
        draw.line([(x, y1), (nx, y1)], fill=color, width=width)
        x += dash + gap
    y = y0
    while y < y1:
        ny = min(y + dash, y1)
        draw.line([(x0, y), (x0, ny)], fill=color, width=width)
        draw.line([(x1, y), (x1, ny)], fill=color, width=width)
        y += dash + gap


def draw_dashed_circle(
    draw: ImageDraw.ImageDraw,
    cx: float,
    cy: float,
    r: float,
    color,
    width: int = 3,
    segments: int = 24,
) -> None:
    step = 360.0 / segments
    for i in range(0, segments, 2):
        start = i * step
        end = start + step * 0.65
        draw.arc([cx - r, cy - r, cx + r, cy + r], start=start, end=end, fill=color, width=width)


def draw_cursor(draw: ImageDraw.ImageDraw, x: float, y: float) -> None:
    pts = [
        (x, y),
        (x, y + 20),
        (x + 5, y + 15),
        (x + 9, y + 23),
        (x + 12, y + 21),
        (x + 8, y + 13),
        (x + 14, y + 13),
    ]
    draw.polygon(pts, fill=(255, 255, 255, 255), outline=(15, 23, 42, 255))


def draw_arrow(
    draw: ImageDraw.ImageDraw,
    x0: float,
    y0: float,
    x1: float,
    y1: float,
    progress: float,
    color=(250, 204, 21, 245),
    width: int = 5,
) -> None:
    p = max(0.0, min(1.0, progress))
    if p <= 0.01:
        return
    cx = lerp(x0, x1, p)
    cy = lerp(y0, y1, p)
    draw.line([(x0, y0), (cx, cy)], fill=color, width=width)
    if p > 0.25:
        angle = math.atan2(y1 - y0, x1 - x0)
        head = 15.0 * min(1.0, (p - 0.25) / 0.45)
        a1 = angle + math.pi * 0.82
        a2 = angle - math.pi * 0.82
        p1 = (cx + math.cos(a1) * head, cy + math.sin(a1) * head)
        p2 = (cx + math.cos(a2) * head, cy + math.sin(a2) * head)
        draw.line([(cx, cy), p1], fill=color, width=width)
        draw.line([(cx, cy), p2], fill=color, width=width)


def fit_text(draw: ImageDraw.ImageDraw, text: str, fnt: ImageFont.FreeTypeFont, max_w: float) -> str:
    if draw.textlength(text, font=fnt) <= max_w:
        return text
    out = text
    while out and draw.textlength(out + "…", font=fnt) > max_w:
        out = out[:-1]
    return out + "…"


def make_win11_wallpaper(w: int, h: int) -> Image.Image:
    """Create a sleek dark Windows 11 Bloom-inspired background."""
    img = Image.new("RGBA", (w, h), (13, 18, 30, 255))
    overlay = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    od = ImageDraw.Draw(overlay)

    blobs = [
        (w * 0.78, h * 0.25, 290, (29, 78, 216, 48)),
        (w * 0.70, h * 0.40, 210, (56, 189, 248, 34)),
        (w * 0.22, h * 0.72, 260, (99, 102, 241, 36)),
        (w * 0.50, h * 0.55, 230, (14, 165, 233, 24)),
    ]
    for cx, cy, rad, col in blobs:
        for step in range(8, 0, -1):
            r = rad * (step / 8.0)
            a = int(col[3] * (1.0 - step / 9.0) * 1.4)
            od.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(col[0], col[1], col[2], a))

    img = Image.alpha_composite(img, overlay)
    d = ImageDraw.Draw(img)
    for gx in range(0, w, 48):
        d.line([(gx, 0), (gx, h)], fill=(255, 255, 255, 6), width=1)
    for gy in range(0, h, 48):
        d.line([(0, gy), (w, gy)], fill=(255, 255, 255, 6), width=1)

    # Windows 11 taskbar
    tb_h = 38
    d.rectangle([0, h - tb_h, w, h], fill=(17, 24, 39, 238))
    d.line([(0, h - tb_h), (w, h - tb_h)], fill=(71, 85, 105, 120), width=1)

    cx = w // 2
    iy = h - tb_h + 8
    sx = cx - 72
    for dx, dy in [(0, 0), (11, 0), (0, 11), (11, 11)]:
        draw_rounded_box(d, (sx + dx, iy + dy, sx + dx + 9, iy + dy + 9), 2, fill=(56, 189, 248, 255))
    draw_rounded_box(d, (cx - 38, iy, cx + 18, iy + 22), 11, fill=(30, 41, 59, 230), outline=(71, 85, 105, 160))
    d.text((cx - 26, iy + 4), "搜索", font=font(FONT_CN_REG, 11), fill=(148, 163, 184, 255))
    draw_rounded_box(d, (cx + 30, iy, cx + 52, iy + 22), 5, fill=(37, 99, 235, 255))
    d.line([(cx + 35, iy + 7), (cx + 47, iy + 7)], fill=(224, 242, 254, 255), width=2)
    d.line([(cx + 35, iy + 12), (cx + 47, iy + 12)], fill=(224, 242, 254, 255), width=2)
    d.line([(cx + 35, iy + 17), (cx + 43, iy + 17)], fill=(224, 242, 254, 255), width=2)
    # LDive badge icon on taskbar
    ldive_tb = Image.open(ROOT / "src" / "brand" / "mark.png").convert("RGBA").resize((24, 24), Image.Resampling.LANCZOS)
    img.alpha_composite(ldive_tb, (cx + 61, iy - 1))

    d.text((w - 116, h - tb_h + 6), "中文  23:58", font=font(FONT_CN_REG, 11), fill=(203, 213, 225, 255))
    d.text((w - 116, h - tb_h + 20), "2026/12/17", font=font(FONT_CN_REG, 10), fill=(148, 163, 184, 255))
    return img


def draw_floating_bar(
    img: Image.Image,
    x: int,
    y: int,
    w: int,
    prompt_text: str,
    model_chip: str,
    mode_chip: str,
    mode_color: tuple[int, int, int, int],
    status_text: str,
    status_dot: tuple[int, int, int, int],
    cursor_blink: bool = False,
) -> None:
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    h = 52
    draw_rounded_box(d, (x + 2, y + 6, x + w + 2, y + h + 6), 26, fill=(0, 0, 0, 120))
    draw_rounded_box(
        d,
        (x, y, x + w, y + h),
        26,
        fill=(18, 24, 38, 242),
        outline=(71, 85, 105, 195),
        width=2,
    )
    # LDive brand badge (real mark.png + crisp pill)
    ldive_icon = Image.open(ROOT / "src" / "brand" / "mark.png").convert("RGBA").resize((36, 36), Image.Resampling.LANCZOS)
    layer.alpha_composite(ldive_icon, (x + 10, y + 8))

    # Model chip
    mx0 = x + 54
    f_chip = font(FONT_CN_BOLD, 12)
    mw = int(d.textlength(model_chip, font=f_chip)) + 26
    draw_rounded_box(d, (mx0, y + 13, mx0 + mw, y + 39), 13, fill=(30, 41, 59, 255), outline=(56, 189, 248, 165))
    d.ellipse([mx0 + 9, y + 22, mx0 + 17, y + 30], fill=status_dot)
    d.text((mx0 + 21, y + 18), model_chip, font=f_chip, fill=(226, 232, 240, 255))

    # Mode chip
    bx0 = mx0 + mw + 8
    bw = int(d.textlength(mode_chip, font=f_chip)) + 18
    draw_rounded_box(d, (bx0, y + 13, bx0 + bw, y + 39), 13, fill=mode_color)
    d.text((bx0 + 9, y + 18), mode_chip, font=f_chip, fill=(255, 255, 255, 255))

    # Prompt box with strict text clipping
    px0 = bx0 + bw + 10
    px1 = x + w - 110
    draw_rounded_box(d, (px0, y + 10, px1, y + 42), 14, fill=(15, 23, 42, 245), outline=(51, 65, 85, 220))
    f_prompt = font(FONT_CN_REG, 13)
    shown = fit_text(d, prompt_text + ("|" if cursor_blink else ""), f_prompt, px1 - px0 - 22)
    d.text((px0 + 12, y + 17), shown, font=f_prompt, fill=(241, 245, 249, 255))

    # Right action pill
    ax0 = px1 + 8
    ax1 = x + w - 10
    draw_rounded_box(d, (ax0, y + 11, ax1, y + 41), 15, fill=(16, 185, 129, 245))
    st_w = d.textlength(status_text, font=font(FONT_CN_BOLD, 12))
    d.text(((ax0 + ax1 - st_w) / 2, y + 18), status_text, font=font(FONT_CN_BOLD, 12), fill=(255, 255, 255, 255))

    img.alpha_composite(layer)


def save_gif(frames: Sequence[Image.Image], out_path: Path, durations_ms: Sequence[int]) -> None:
    out_path.parent.mkdir(parents=True, exist_ok=True)
    paletted = [f.convert("RGB").quantize(colors=256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE) for f in frames]
    paletted[0].save(
        out_path,
        save_all=True,
        append_images=paletted[1:],
        duration=list(durations_ms),
        loop=0,
        optimize=True,
    )
    size_kb = out_path.stat().st_size / 1024.0
    print(f"Saved {out_path} ({len(frames)} frames, {size_kb:.1f} KB)")


# =============================================================================
# Demo 1: Hero Windows Multi-LLM End-to-End Flow
# =============================================================================
def build_demo_hero() -> None:
    W, H = 960, 540
    bg = make_win11_wallpaper(W, H)

    prompt_full = "把发布待办写入记事本，并标出保存按钮"
    notepad_lines = [
        "【Landdive (LDive) v0.8.1 发布待办】",
        "1. [OK] 多 LLM 视觉闭环 (Qwen / DeepSeek / Claude / Gemini)",
        "2. [OK] Windows UIA 控件感知 + Win32 Unicode 中文输入",
        "3. [GO] 换新 LDive 品牌 Logo 并发布到 GitHub Release",
    ]
    full_note_text = "\n".join(notepad_lines)

    frames: list[Image.Image] = []
    durations: list[int] = []

    def render_frame(
        typed_prompt: str,
        status_chip: str,
        status_banner: str | None,
        scan_progress: float,
        show_uia: bool,
        uia_alpha: float,
        note_chars: int,
        cursor_pos: tuple[float, float] | None,
        click_ripple: float,
        ink_progress: float,
        show_done_card: bool,
        blink: bool = False,
    ) -> Image.Image:
        img = bg.copy()
        d = ImageDraw.Draw(img)

        top_y = 108
        bot_y = 486

        # Left terminal reference window
        draw_rounded_box(d, (24, top_y, 286, bot_y), 12, fill=(17, 24, 39, 232), outline=(51, 65, 85, 195), width=1)
        draw_rounded_box(d, (24, top_y, 286, top_y + 32), 12, fill=(30, 41, 59, 248))
        d.text((38, top_y + 8), "Windows 终端 · landdive --probe", font=font(FONT_CN_BOLD, 12), fill=(203, 213, 225, 255))
        term_lines = [
            ("os/arch   ", "windows/x86_64", (148, 163, 184)),
            ("overlay   ", "Win32 layered window", (56, 189, 248)),
            ("provider  ", "OpenAI 兼容 (qwen)", (52, 211, 153)),
            ("model     ", "qwen-vl-max", (250, 204, 21)),
            ("agent_mode", "Drive 自动操控", (52, 211, 153)),
            ("win_uia   ", "已启用 (密码框屏蔽)", (56, 189, 248)),
            ("esc_stop  ", "WH_KEYBOARD_LL Ready", (192, 132, 252)),
            ("chatgpt   ", "无需登录 (已解除锁)", (52, 211, 153)),
        ]
        ty = top_y + 44
        for k, v, vc in term_lines:
            d.text((36, ty), k, font=font(FONT_MONO, 11), fill=(100, 116, 139, 255))
            d.text((114, ty), v, font=font(FONT_CN_REG, 11), fill=(*vc, 255))
            ty += 23

        d.line([(36, top_y + 236), (274, top_y + 236)], fill=(51, 65, 85, 165), width=1)
        d.text((36, top_y + 245), "[Agent 实时执行轨迹]", font=font(FONT_CN_BOLD, 12), fill=(148, 163, 184, 255))
        logs = []
        if scan_progress > 0:
            logs.append("• DXGI 捕获 1920x1080 物理帧")
        if show_uia:
            logs.append("• UIA 提取 3 个前台可见控件")
        if note_chars > 0:
            logs.append("• SendInput UNICODE 输入中文")
        if ink_progress > 0.05:
            logs.append("• Win32 透明穿透画布渲染标注")
        if show_done_card:
            logs.append("✓ 任务完成 (2 steps · 1.4s)")
        ly = top_y + 269
        for log in logs:
            col = (52, 211, 153, 255) if log.startswith("✓") else (203, 213, 225, 255)
            d.text((36, ly), log, font=font(FONT_CN_REG, 11), fill=col)
            ly += 19

        # Right main window: Windows 11 Notepad
        nx0, ny0, nx1, ny1 = 308, top_y, 936, bot_y
        draw_rounded_box(d, (nx0 + 3, ny0 + 6, nx1 + 3, ny1 + 6), 12, fill=(0, 0, 0, 95))
        draw_rounded_box(d, (nx0, ny0, nx1, ny1), 12, fill=(24, 28, 39, 250), outline=(71, 85, 105, 210), width=1)
        draw_rounded_box(d, (nx0, ny0, nx1, ny0 + 34), 12, fill=(32, 38, 52, 255))
        d.text((nx0 + 18, ny0 + 9), "发布清单.txt - 记事本 (Windows 11)", font=font(FONT_CN_BOLD, 13), fill=(226, 232, 240, 255))
        for idx, sym in enumerate(["—", "□", "×"]):
            d.text((nx1 - 84 + idx * 26, ny0 + 8), sym, font=font(FONT_CN_REG, 13), fill=(148, 163, 184, 255))

        my0 = ny0 + 34
        d.rectangle([nx0 + 1, my0, nx1 - 1, my0 + 30], fill=(28, 33, 46, 255))
        d.line([(nx0, my0 + 30), (nx1, my0 + 30)], fill=(51, 65, 85, 180), width=1)
        menus = [("文件(F)", nx0 + 18), ("编辑(E)", nx0 + 82), ("查看(V)", nx0 + 146), ("保存 (Ctrl+S)", nx0 + 216)]
        for label, mx in menus:
            is_save = "保存" in label
            if is_save:
                draw_rounded_box(d, (mx - 8, my0 + 4, mx + 92, my0 + 26), 6, fill=(30, 58, 138, 190), outline=(59, 130, 246, 210))
            d.text((mx, my0 + 7), label, font=font(FONT_CN_BOLD if is_save else FONT_CN_REG, 12), fill=(226, 232, 240, 255))

        # Editor text
        ex0, ey0 = nx0 + 24, my0 + 50
        visible_text = full_note_text[:note_chars]
        lines = visible_text.split("\n") if visible_text else [""]
        for i, line in enumerate(lines):
            f_line = font(FONT_CN_BOLD if i == 0 else FONT_CN_REG, 15)
            col = (56, 189, 248, 255) if i == 0 else (241, 245, 249, 255)
            d.text((ex0, ey0 + i * 32), line, font=f_line, fill=col)
        if note_chars > 0:
            last = lines[-1]
            f_last = font(FONT_CN_BOLD if len(lines) == 1 else FONT_CN_REG, 15)
            cx_caret = ex0 + int(d.textlength(last, font=f_last)) + 2
            cy_caret = ey0 + (len(lines) - 1) * 32
            if blink:
                d.line([(cx_caret, cy_caret), (cx_caret, cy_caret + 20)], fill=(56, 189, 248, 255), width=2)

        # Scan sweep
        if 0.0 < scan_progress < 1.0:
            scan_layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
            sd = ImageDraw.Draw(scan_layer)
            sy = int(lerp(ny0, ny1, scan_progress))
            sd.rectangle([nx0, max(ny0, sy - 26), nx1, sy], fill=(56, 189, 248, 35))
            sd.line([(nx0, sy), (nx1, sy)], fill=(56, 189, 248, 220), width=2)
            img.alpha_composite(scan_layer)

        # UIA bounding boxes (non-overlapping tags)
        if show_uia and uia_alpha > 0.02:
            uia_layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
            ud = ImageDraw.Draw(uia_layer)
            a = int(235 * uia_alpha)
            fill_a = int(30 * uia_alpha)
            uia_boxes = [
                ((nx0 + 10, my0 + 3, nx0 + 70, my0 + 27), "#1 [Menu] 文件", "top"),
                ((nx0 + 206, my0 + 3, nx0 + 310, my0 + 27), "#2 [Button] 保存", "top"),
                ((nx0 + 14, my0 + 40, nx1 - 14, ny1 - 16), "#3 [Edit] 文本编辑区", "inside"),
            ]
            for rect, tag, pos in uia_boxes:
                ud.rectangle(rect, fill=(6, 182, 212, fill_a))
                draw_dashed_rect(ud, rect, color=(34, 211, 238, a), width=2)
                tw = int(ud.textlength(tag, font=font(FONT_CN_BOLD, 11))) + 12
                if pos == "top":
                    ty0 = rect[1] - 21
                    draw_rounded_box(ud, (rect[0], ty0, rect[0] + tw, ty0 + 18), 4, fill=(8, 145, 178, a))
                    ud.text((rect[0] + 6, ty0 + 2), tag, font=font(FONT_CN_BOLD, 11), fill=(255, 255, 255, a))
                else:
                    tx0 = rect[2] - tw - 8
                    ty0 = rect[1] + 6
                    draw_rounded_box(ud, (tx0, ty0, tx0 + tw, ty0 + 18), 4, fill=(8, 145, 178, a))
                    ud.text((tx0 + 6, ty0 + 2), tag, font=font(FONT_CN_BOLD, 11), fill=(255, 255, 255, a))
            img.alpha_composite(uia_layer)

        # Click ripple
        if click_ripple > 0.0:
            rl = Image.new("RGBA", img.size, (0, 0, 0, 0))
            rd = ImageDraw.Draw(rl)
            r = 8 + click_ripple * 28
            ra = int(220 * (1.0 - click_ripple))
            rd.ellipse([ex0 + 20 - r, ey0 + 10 - r, ex0 + 20 + r, ey0 + 10 + r], outline=(56, 189, 248, ra), width=3)
            img.alpha_composite(rl)

        # Click-through Win32 Ink Overlay
        if ink_progress > 0.0:
            ink_layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
            kd = ImageDraw.Draw(ink_layer)
            p_box = min(1.0, ink_progress / 0.45)
            p_arrow = max(0.0, min(1.0, (ink_progress - 0.25) / 0.45))
            p_card = max(0.0, min(1.0, (ink_progress - 0.55) / 0.45))

            if p_box > 0:
                bx0, by0, bx1, by1 = nx0 + 204, my0 + 1, nx0 + 312, my0 + 29
                alpha = int(250 * ease_out(p_box))
                draw_rounded_box(kd, (bx0, by0, bx1, by1), 8, fill=(250, 204, 21, int(38 * p_box)), outline=(250, 204, 21, alpha), width=4)

            if p_arrow > 0:
                draw_arrow(kd, nx0 + 390, my0 + 202, nx0 + 272, my0 + 35, ease_out(p_arrow), color=(250, 204, 21, 250), width=5)

            if p_card > 0:
                ca = int(248 * ease_out(p_card))
                cx0, cy0, cx1, cy1 = nx0 + 320, my0 + 206, nx0 + 606, my0 + 292
                draw_rounded_box(kd, (cx0, cy0, cx1, cy1), 12, fill=(15, 23, 42, int(236 * p_card)), outline=(56, 189, 248, ca), width=2)
                draw_rounded_box(kd, (cx0 + 14, cy0 + 12, cx0 + 56, cy0 + 29), 5, fill=(14, 165, 233, ca))
                kd.text((cx0 + 21, cy0 + 14), "INK", font=font(FONT_MONO_BOLD, 11), fill=(255, 255, 255, ca))
                kd.text((cx0 + 64, cy0 + 13), "透明穿透标注 (Click-Through)", font=font(FONT_CN_BOLD, 12), fill=(56, 189, 248, ca))
                kd.text((cx0 + 14, cy0 + 38), "已通过 Win32 Unicode 写入中文待办清单", font=font(FONT_CN_REG, 13), fill=(241, 245, 249, ca))
                kd.text((cx0 + 14, cy0 + 61), "点上方【保存】或按 Ctrl+S 即可保存", font=font(FONT_CN_BOLD, 12), fill=(250, 204, 21, ca))

            img.alpha_composite(ink_layer)

        # Top Floating Control Bar
        draw_floating_bar(
            img,
            x=24,
            y=14,
            w=912,
            prompt_text=typed_prompt,
            model_chip="Qwen · qwen-vl-max",
            mode_chip="Drive",
            mode_color=(37, 99, 235, 240),
            status_text=status_chip,
            status_dot=(52, 211, 153, 255),
            cursor_blink=blink and len(typed_prompt) < len(prompt_full),
        )

        # Status pill cleanly centered in the 36px gap between bar (y=66) and windows (y=108)
        if status_banner:
            sl = Image.new("RGBA", img.size, (0, 0, 0, 0))
            sd = ImageDraw.Draw(sl)
            bw = int(sd.textlength(status_banner, font=font(FONT_CN_BOLD, 12))) + 28
            bx = (W - bw) // 2
            draw_rounded_box(sd, (bx, 74, bx + bw, 98), 12, fill=(15, 23, 42, 232), outline=(56, 189, 248, 175))
            sd.text((bx + 14, 78), status_banner, font=font(FONT_CN_BOLD, 12), fill=(224, 242, 254, 255))
            img.alpha_composite(sl)

        if cursor_pos is not None:
            cd = ImageDraw.Draw(img)
            draw_cursor(cd, cursor_pos[0], cursor_pos[1])

        return img

    for i in range(18):
        n = int(len(prompt_full) * ((i + 1) / 16.0))
        frames.append(
            render_frame(
                typed_prompt=prompt_full[:n],
                status_chip="Ready",
                status_banner=None,
                scan_progress=0.0,
                show_uia=False,
                uia_alpha=0.0,
                note_chars=0,
                cursor_pos=(700, 310),
                click_ripple=0.0,
                ink_progress=0.0,
                show_done_card=False,
                blink=(i % 2 == 0),
            )
        )
        durations.append(75)

    for i in range(16):
        t = i / 15.0
        uia_a = ease_out((t - 0.35) / 0.45) if t > 0.35 else 0.0
        frames.append(
            render_frame(
                typed_prompt=prompt_full,
                status_chip="Thinking",
                status_banner="正在截取 Windows 画面并解析 UIA 控件树...",
                scan_progress=t,
                show_uia=(t > 0.35),
                uia_alpha=uia_a,
                note_chars=0,
                cursor_pos=(700, 310),
                click_ripple=0.0,
                ink_progress=0.0,
                show_done_card=False,
            )
        )
        durations.append(70)

    for i in range(12):
        t = ease_in_out(i / 11.0)
        cx = lerp(700, 352, t)
        cy = lerp(310, 206, t)
        ripple = max(0.0, (i - 7) / 4.0) if i >= 7 else 0.0
        uia_a = max(0.0, 1.0 - t * 1.4)
        frames.append(
            render_frame(
                typed_prompt=prompt_full,
                status_chip="Acting",
                status_banner="Step 1/2 · 点击记事本编辑区并写入中文",
                scan_progress=1.0,
                show_uia=(uia_a > 0.05),
                uia_alpha=uia_a,
                note_chars=0,
                cursor_pos=(cx, cy),
                click_ripple=ripple,
                ink_progress=0.0,
                show_done_card=False,
            )
        )
        durations.append(65)

    total_chars = len(full_note_text)
    for i in range(26):
        c = int(total_chars * ((i + 1) / 26.0))
        frames.append(
            render_frame(
                typed_prompt=prompt_full,
                status_chip="Typing",
                status_banner="Step 1/2 · Win32 SendInput KEYEVENTF_UNICODE 稳定写入",
                scan_progress=1.0,
                show_uia=False,
                uia_alpha=0.0,
                note_chars=c,
                cursor_pos=(352, 206),
                click_ripple=0.0,
                ink_progress=0.0,
                show_done_card=False,
                blink=(i % 2 == 0),
            )
        )
        durations.append(60)

    for i in range(18):
        p = (i + 1) / 18.0
        frames.append(
            render_frame(
                typed_prompt=prompt_full,
                status_chip="Drawing",
                status_banner="Step 2/2 · 在 Win32 透明穿透画布标注保存位置",
                scan_progress=1.0,
                show_uia=False,
                uia_alpha=0.0,
                note_chars=total_chars,
                cursor_pos=(352, 206),
                click_ripple=0.0,
                ink_progress=p,
                show_done_card=(p >= 0.9),
            )
        )
        durations.append(65)

    final_frame = render_frame(
        typed_prompt=prompt_full,
        status_chip="Done ✓",
        status_banner="✓ 任务完成 · 任意时刻双按 Esc 急停/清屏 · 鼠标点击直接穿透画布",
        scan_progress=1.0,
        show_uia=False,
        uia_alpha=0.0,
        note_chars=total_chars,
        cursor_pos=(352, 206),
        click_ripple=0.0,
        ink_progress=1.0,
        show_done_card=True,
    )
    frames.append(final_frame)
    durations.append(2400)

    save_gif(frames, ASSETS_DIR / "demo-hero-windows.gif", durations)
    PREVIEW_DIR.mkdir(parents=True, exist_ok=True)
    frames[25].save(PREVIEW_DIR / "hero_uia.png")
    final_frame.save(PREVIEW_DIR / "hero_final.png")


# =============================================================================
# Demo 2: Multi-LLM Provider Presets & Test Connection UI
# =============================================================================
def build_demo_providers() -> None:
    W, H = 920, 520
    bg = make_win11_wallpaper(W, H)

    presets = [
        ("deepseek", "DeepSeek", "OpenAI 兼容", "https://api.deepseek.com/v1", "deepseek-chat", "DEEPSEEK_API_KEY", "已就绪", (52, 211, 153)),
        ("qwen", "通义千问", "OpenAI 兼容", "https://dashscope.aliyuncs.com/compatible-mode/v1", "qwen-vl-max", "DASHSCOPE_API_KEY", "已就绪", (52, 211, 153)),
        ("anthropic", "Claude", "Anthropic", "https://api.anthropic.com", "claude-sonnet-4-20250514", "ANTHROPIC_API_KEY", "已就绪", (52, 211, 153)),
        ("gemini", "Gemini", "Google Gemini", "https://generativelanguage.googleapis.com", "gemini-2.5-flash", "GEMINI_API_KEY", "已就绪", (52, 211, 153)),
        ("ollama", "Ollama 本地", "OpenAI 兼容", "http://127.0.0.1:11434/v1", "qwen2.5vl:7b", "本地回环免 Key", "免 Key", (56, 189, 248)),
    ]

    all_chips = [
        ("openai", "OpenAI"),
        ("deepseek", "DeepSeek"),
        ("qwen", "通义千问"),
        ("glm", "智谱 GLM"),
        ("siliconflow", "硅基流动"),
        ("openrouter", "OpenRouter"),
        ("anthropic", "Claude"),
        ("gemini", "Gemini"),
        ("ollama", "Ollama 本地"),
        ("lmstudio", "LM Studio"),
        ("custom", "自定义兼容"),
        ("skydive", "Skydive"),
    ]

    chip_rects: dict[str, tuple[int, int, int, int]] = {}
    px0, py0 = 86, 146
    for idx, (cid, _) in enumerate(all_chips):
        row = idx // 6
        col = idx % 6
        cx0 = px0 + col * 124
        cy0 = py0 + row * 38
        chip_rects[cid] = (cx0, cy0, cx0 + 116, cy0 + 30)

    test_btn_rect = (678, 410, 834, 446)

    def render_ui(
        active_idx: int,
        cursor_pos: tuple[float, float],
        test_state: str,
        pulse: float = 0.0,
    ) -> Image.Image:
        img = bg.copy()
        d = ImageDraw.Draw(img)

        pid, pname, proto, base_url, model, key_env, key_badge, status_col = presets[active_idx]

        x0, y0, x1, y1 = 58, 22, 862, 468
        draw_rounded_box(d, (x0 + 4, y0 + 8, x1 + 4, y1 + 8), 16, fill=(0, 0, 0, 125))
        draw_rounded_box(d, (x0, y0, x1, y1), 16, fill=(18, 24, 38, 246), outline=(71, 85, 105, 200), width=2)

        ldive_hdr = Image.open(ROOT / "src" / "brand" / "mark.png").convert("RGBA").resize((34, 34), Image.Resampling.LANCZOS)
        img.alpha_composite(ldive_hdr, (x0 + 20, y0 + 13))
        d.text((x0 + 62, y0 + 19), "LDive · Landdive Settings · 多大模型与 Windows 控制配置", font=font(FONT_CN_BOLD, 15), fill=(241, 245, 249, 255))
        d.text((x1 - 202, y0 + 22), "自动保存至 %APPDATA%\\landdive", font=font(FONT_CN_REG, 11), fill=(148, 163, 184, 255))

        tabs = ["Model / LLM", "General", "Audio & STT", "Wake", "Actions", "Diagnostics"]
        tx = x0 + 24
        ty = y0 + 56
        for idx, tlabel in enumerate(tabs):
            active = idx == 0
            tw = int(d.textlength(tlabel, font=font(FONT_CN_BOLD, 12))) + 24
            draw_rounded_box(
                d,
                (tx, ty, tx + tw, ty + 30),
                10,
                fill=(37, 99, 235, 255) if active else (30, 41, 59, 210),
                outline=(96, 165, 250, 220) if active else (51, 65, 85, 160),
            )
            d.text((tx + 12, ty + 7), tlabel, font=font(FONT_CN_BOLD, 12), fill=(255, 255, 255, 255) if active else (148, 163, 184, 255))
            tx += tw + 8

        d.line([(x0 + 20, y0 + 96), (x1 - 20, y0 + 96)], fill=(51, 65, 85, 160), width=1)
        d.text((x0 + 28, y0 + 104), "一键厂商预设（点击自动填入协议、Base URL 与推荐视觉模型）：", font=font(FONT_CN_BOLD, 12), fill=(203, 213, 225, 255))

        for cid, clabel in all_chips:
            r = chip_rects[cid]
            is_sel = cid == pid
            fill = (14, 165, 233, 240) if is_sel else (30, 41, 59, 225)
            out = (125, 211, 252, 255) if is_sel else (51, 65, 85, 180)
            draw_rounded_box(d, r, 8, fill=fill, outline=out, width=2 if is_sel else 1)
            f_c = font(FONT_CN_BOLD if is_sel else FONT_CN_REG, 12)
            tw = d.textlength(clabel, font=f_c)
            d.text(((r[0] + r[2] - tw) / 2, r[1] + 7), clabel, font=f_c, fill=(255, 255, 255, 255) if is_sel else (203, 213, 225, 255))

        fy = 232

        def field_row(label: str, value: str, fx0: int, fx1: int, y: int, mono: bool = False, badge: tuple[str, tuple[int, int, int]] | None = None):
            d.text((fx0, y), label, font=font(FONT_CN_BOLD, 11), fill=(148, 163, 184, 255))
            draw_rounded_box(d, (fx0, y + 18, fx1, y + 48), 8, fill=(15, 23, 42, 245), outline=(56, 189, 248, 145) if badge else (51, 65, 85, 220))
            f_val = font(FONT_MONO if mono else FONT_CN_REG, 12)
            avail = (fx1 - fx0 - 20)
            if badge:
                bt, bc = badge
                bw = int(d.textlength(bt, font=font(FONT_CN_BOLD, 11))) + 16
                avail -= bw + 12
                draw_rounded_box(d, (fx1 - bw - 6, y + 23, fx1 - 6, y + 43), 8, fill=(*bc, 45), outline=(*bc, 210))
                d.text((fx1 - bw + 2, y + 26), bt, font=font(FONT_CN_BOLD, 11), fill=(*bc, 255))
            d.text((fx0 + 12, y + 26), fit_text(d, value, f_val, avail), font=f_val, fill=(241, 245, 249, 255))

        field_row("协议类型 (Provider)", proto, 86, 294, fy)
        field_row("视觉模型名称 (Model)", model, 310, 610, fy, mono=True)
        field_row("控制模式 (Agent Mode)", "Drive · 自动操控", 626, 834, fy)

        field_row("接口地址 (Base URL)", base_url, 86, 514, fy + 62, mono=True)
        key_display = key_env if pid == "ollama" else f"••••••  |  {key_env}"
        field_row("API Key / 环境变量（日志全程脱敏）", key_display, 530, 834, fy + 62, mono=False, badge=(key_badge, status_col))

        # Vector checkboxes (zero emoji fallback!)
        cy = fy + 130
        checks = [
            "Windows UIA 控件感知 (跳过密码框)",
            "高危操作弹窗确认 (删除/支付/Alt+F4)",
            "WASAPI 语音转文字 (STT)",
        ]
        cx = 86
        f_chk = font(FONT_CN_REG, 11)
        for ctext in checks:
            draw_checkbox(d, cx, cy, 14)
            d.text((cx + 20, cy - 1), ctext, font=f_chk, fill=(186, 230, 253, 255))
            cx += 20 + int(d.textlength(ctext, font=f_chk)) + 20

        # Bottom status bar with strict text fitting
        s_x0, s_y0, s_x1, s_y1 = 86, 410, 666, 446
        f_st = font(FONT_CN_BOLD, 12)
        if test_state == "idle":
            draw_rounded_box(d, (s_x0, s_y0, s_x1, s_y1), 10, fill=(30, 41, 59, 210), outline=(51, 65, 85, 180))
            msg = fit_text(d, f"当前预设：{pname} · {key_env} · 无需 ChatGPT 登录", font(FONT_CN_REG, 12), s_x1 - s_x0 - 24)
            d.text((s_x0 + 14, s_y0 + 10), msg, font=font(FONT_CN_REG, 12), fill=(203, 213, 225, 255))
        elif test_state == "testing":
            draw_rounded_box(d, (s_x0, s_y0, s_x1, s_y1), 10, fill=(30, 58, 138, 185), outline=(59, 130, 246, 225))
            dots = "." * (1 + int(pulse * 3) % 3)
            msg = fit_text(d, f"正在测试 {base_url} ({model}){dots}", f_st, s_x1 - s_x0 - 24)
            d.text((s_x0 + 14, s_y0 + 10), msg, font=f_st, fill=(191, 219, 254, 255))
        else:
            draw_rounded_box(d, (s_x0, s_y0, s_x1, s_y1), 10, fill=(6, 78, 59, 220), outline=(16, 185, 129, 245), width=2)
            msg = fit_text(d, f"✓ 连接成功 · {pname} ({model}) · 184 ms · 已自动保存", f_st, s_x1 - s_x0 - 24)
            d.text((s_x0 + 14, s_y0 + 10), msg, font=f_st, fill=(167, 243, 208, 255))

        btn_fill = (16, 185, 129, 250) if test_state == "ok" else ((37, 99, 235, 250) if test_state == "testing" else (14, 165, 233, 245))
        draw_rounded_box(d, test_btn_rect, 10, fill=btn_fill)
        btn_txt = "✓ 已连通" if test_state == "ok" else ("测试中..." if test_state == "testing" else "测试连接 Test")
        bw = d.textlength(btn_txt, font=font(FONT_CN_BOLD, 13))
        d.text(((test_btn_rect[0] + test_btn_rect[2] - bw) / 2, test_btn_rect[1] + 9), btn_txt, font=font(FONT_CN_BOLD, 13), fill=(255, 255, 255, 255))

        draw_cursor(d, cursor_pos[0], cursor_pos[1])
        return img

    frames: list[Image.Image] = []
    durations: list[int] = []

    def center_of(r: tuple[int, int, int, int]) -> tuple[float, float]:
        return ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0)

    cur = center_of(chip_rects["deepseek"])
    for idx in range(len(presets)):
        pid = presets[idx][0]
        target = center_of(chip_rects[pid])
        if idx > 0:
            for s in range(6):
                t = ease_in_out((s + 1) / 6.0)
                pos = (lerp(cur[0], target[0], t), lerp(cur[1], target[1], t))
                frames.append(render_ui(idx - 1 if s < 4 else idx, pos, "idle"))
                durations.append(55)
        cur = target
        frames.append(render_ui(idx, cur, "idle"))
        durations.append(700)

    t_btn = center_of(test_btn_rect)
    for s in range(8):
        t = ease_in_out((s + 1) / 8.0)
        pos = (lerp(cur[0], t_btn[0], t), lerp(cur[1], t_btn[1], t))
        frames.append(render_ui(len(presets) - 1, pos, "idle"))
        durations.append(55)

    for s in range(8):
        frames.append(render_ui(len(presets) - 1, t_btn, "testing", pulse=s * 0.4))
        durations.append(95)

    ok_frame = render_ui(len(presets) - 1, t_btn, "ok")
    frames.append(ok_frame)
    durations.append(2200)

    save_gif(frames, ASSETS_DIR / "demo-providers-ui.gif", durations)
    ok_frame.save(PREVIEW_DIR / "providers_ok.png")


# =============================================================================
# Demo 3: Three Modes (Guide / Dry-run / Drive Confirm & Esc x2 Stop)
# =============================================================================
def build_demo_modes() -> None:
    W, H = 960, 470
    bg = make_win11_wallpaper(W, H)

    frames: list[Image.Image] = []
    durations: list[int] = []

    def render_scene(scene: int, p: float) -> Image.Image:
        img = bg.copy()
        d = ImageDraw.Draw(img)

        # Top mode switcher
        draw_rounded_box(d, (24, 14, 936, 62), 14, fill=(18, 24, 38, 244), outline=(71, 85, 105, 195), width=2)
        mode_defs = [
            ("1. Guide 仅标注指导", (14, 165, 233, 245)),
            ("2. Dry-run 演练预览", (245, 158, 11, 245)),
            ("3. Drive 安全确认 + 全局 Esc×2", (16, 185, 129, 245)),
        ]
        mx = 38
        for idx, (label, col) in enumerate(mode_defs):
            active = idx == scene
            mw = 288
            draw_rounded_box(
                d,
                (mx, 22, mx + mw, 54),
                10,
                fill=col if active else (30, 41, 59, 215),
                outline=(255, 255, 255, 185) if active else (51, 65, 85, 160),
                width=2 if active else 1,
            )
            f_m = font(FONT_CN_BOLD, 13)
            tw = d.textlength(label, font=f_m)
            d.text((mx + (mw - tw) / 2, 29), label, font=f_m, fill=(255, 255, 255, 255) if active else (148, 163, 184, 255))
            mx += mw + 10

        # Left Windows App window
        ax0, ay0, ax1, ay1 = 24, 78, 610, 416
        draw_rounded_box(d, (ax0, ay0, ax1, ay1), 12, fill=(24, 30, 44, 248), outline=(71, 85, 105, 200))
        draw_rounded_box(d, (ax0, ay0, ax1, ay0 + 34), 12, fill=(32, 40, 58, 255))
        d.text((ax0 + 16, ay0 + 9), "Windows 系统设置 / 工作台", font=font(FONT_CN_BOLD, 13), fill=(226, 232, 240, 255))

        # Search input (no emoji)
        sbox = (ax0 + 26, ay0 + 52, ax0 + 340, ay0 + 88)
        draw_rounded_box(d, sbox, 8, fill=(15, 23, 42, 240), outline=(71, 85, 105, 200))
        d.ellipse([sbox[0] + 12, sbox[1] + 11, sbox[0] + 22, sbox[1] + 21], outline=(148, 163, 184, 255), width=2)
        d.line([(sbox[0] + 21, sbox[1] + 20), (sbox[0] + 25, sbox[1] + 24)], fill=(148, 163, 184, 255), width=2)
        d.text((sbox[0] + 32, sbox[1] + 10), "搜索配置项...", font=font(FONT_CN_REG, 12), fill=(148, 163, 184, 255))

        # Export button
        ebtn = (ax0 + 368, ay0 + 52, ax0 + 556, ay0 + 88)
        draw_rounded_box(d, ebtn, 8, fill=(37, 99, 235, 240))
        d.text((ebtn[0] + 42, ebtn[1] + 10), "导出配置 JSON", font=font(FONT_CN_BOLD, 12), fill=(255, 255, 255, 255))

        # Settings rows
        for row_i, item in enumerate(["自动启动配置：已开启", "多显示器 DPI 适配：Per-Monitor V2", "隐私规则：跳过所有密码框 (IsPassword)"]):
            ry = ay0 + 106 + row_i * 34
            draw_rounded_box(d, (ax0 + 26, ry, ax0 + 556, ry + 26), 6, fill=(30, 41, 59, 175))
            d.text((ax0 + 38, ry + 5), item, font=font(FONT_CN_REG, 12), fill=(203, 213, 225, 255))

        # Dangerous Delete button inside bottom-right of app window
        dbtn = (ax0 + 368, ay0 + 220, ax0 + 556, ay0 + 256)
        draw_rounded_box(d, dbtn, 8, fill=(185, 28, 28, 235), outline=(248, 113, 113, 210))
        d.text((dbtn[0] + 34, dbtn[1] + 9), "[×] 清空历史记录", font=font(FONT_CN_BOLD, 12), fill=(255, 255, 255, 255))

        # Right Safety Gate Panel
        rx0, ry0, rx1, ry1 = 626, 78, 936, 416
        draw_rounded_box(d, (rx0, ry0, rx1, ry1), 12, fill=(15, 23, 42, 244), outline=(51, 65, 85, 200))
        draw_shield_icon(d, rx0 + 16, ry0 + 14)
        d.text((rx0 + 38, ry0 + 13), "安全门控 & 执行器状态", font=font(FONT_CN_BOLD, 13), fill=(56, 189, 248, 255))
        d.line([(rx0 + 14, ry0 + 40), (rx1 - 14, ry0 + 40)], fill=(51, 65, 85, 165), width=1)

        overlay = Image.new("RGBA", img.size, (0, 0, 0, 0))
        od = ImageDraw.Draw(overlay)

        if scene == 0:
            p1 = ease_out(min(1.0, p / 0.55))
            p2 = ease_out(max(0.0, (p - 0.35) / 0.65))
            draw_rounded_box(od, (ebtn[0] - 4, ebtn[1] - 4, ebtn[2] + 4, ebtn[3] + 4), 10, fill=(250, 204, 21, int(35 * p1)), outline=(250, 204, 21, int(250 * p1)), width=4)
            draw_arrow(od, ax0 + 305, ay0 + 216, ebtn[0] + 72, ebtn[3] + 10, p1, color=(250, 204, 21, 250), width=5)
            if p2 > 0:
                a = int(248 * p2)
                draw_rounded_box(od, (ax0 + 40, ay0 + 216, ax0 + 336, ay0 + 292), 10, fill=(15, 23, 42, int(238 * p2)), outline=(56, 189, 248, a), width=2)
                od.text((ax0 + 54, ay0 + 229), "Guide 仅指引模式（穿透画布）", font=font(FONT_CN_BOLD, 12), fill=(56, 189, 248, a))
                od.text((ax0 + 54, ay0 + 254), "请点击右上角「导出配置 JSON」按钮", font=font(FONT_CN_REG, 13), fill=(241, 245, 249, a))

            logs = [
                ("模型输出动作：", (148, 163, 184)),
                ("  click(462, 70) + ink_arrow", (203, 213, 225)),
                ("", (0, 0, 0)),
                ("[×] 已硬拦截：computer.click", (248, 113, 113)),
                ("  Guide 模式禁止一切键鼠注入", (252, 165, 165)),
                ("", (0, 0, 0)),
                ("[✓] 已允许：computer.ink", (52, 211, 153)),
                ("  黄色箭头与指引卡片渲染完成", (167, 243, 208)),
            ]
            ly = ry0 + 56
            for text, col in logs:
                if text:
                    od.text((rx0 + 16, ly), text, font=font(FONT_CN_BOLD if text.startswith("[") else FONT_CN_REG, 12), fill=(*col, 255))
                ly += 25

        elif scene == 1:
            p1 = ease_out(min(1.0, p / 0.5))
            p2 = ease_out(max(0.0, (p - 0.4) / 0.6))
            if p1 > 0:
                c1 = (sbox[0] + 92, (sbox[1] + sbox[3]) / 2)
                draw_dashed_circle(od, c1[0], c1[1], 24 * p1, color=(251, 146, 60, int(250 * p1)), width=3)
                draw_rounded_box(od, (c1[0] + 28, c1[1] - 14, c1[0] + 198, c1[1] + 14), 8, fill=(124, 45, 18, int(235 * p1)), outline=(251, 146, 60, int(250 * p1)))
                od.text((c1[0] + 38, c1[1] - 8), "① 预览：点击搜索框", font=font(FONT_CN_BOLD, 11), fill=(255, 237, 213, int(255 * p1)))
            if p2 > 0:
                c2 = (ebtn[0] + 94, (ebtn[1] + ebtn[3]) / 2)
                draw_dashed_circle(od, c2[0], c2[1], 26 * p2, color=(251, 146, 60, int(250 * p2)), width=3)
                draw_rounded_box(od, (ebtn[0] - 16, ebtn[3] + 14, ebtn[2] + 6, ebtn[3] + 44), 8, fill=(124, 45, 18, int(235 * p2)), outline=(251, 146, 60, int(250 * p2)))
                od.text((ebtn[0] - 4, ebtn[3] + 21), "② 预览：点击导出配置", font=font(FONT_CN_BOLD, 11), fill=(255, 237, 213, int(255 * p2)))

            logs = [
                ("[模式] Dry-run 演练预览", (251, 146, 60)),
                ("", (0, 0, 0)),
                ("→ click(118, 70) 转为橙色圆圈 ①", (253, 186, 116)),
                ("→ text(\"proxy\") 转为预览标签", (253, 186, 116)),
                ("→ click(462, 70) 转为橙色圆圈 ②", (253, 186, 116)),
                ("", (0, 0, 0)),
                ("[✓] SendInput 调用次数：0", (52, 211, 153)),
                ("  确认步骤安全后再切换 Drive", (203, 213, 225)),
            ]
            ly = ry0 + 56
            for text, col in logs:
                if text:
                    od.text((rx0 + 16, ly), text, font=font(FONT_CN_BOLD if text.startswith("[") else FONT_CN_REG, 12), fill=(*col, 255))
                ly += 25

        else:
            p_confirm = ease_out(min(1.0, p / 0.45))
            p_esc = max(0.0, (p - 0.55) / 0.45)

            draw_rounded_box(od, (dbtn[0] - 4, dbtn[1] - 4, dbtn[2] + 4, dbtn[3] + 4), 10, outline=(248, 113, 113, int(255 * p_confirm)), width=3)

            if p_confirm > 0:
                a = int(250 * p_confirm)
                draw_rounded_box(od, (ax0 + 26, ay0 + 104, ax1 - 26, ay0 + 202), 12, fill=(69, 26, 3, int(244 * p_confirm)), outline=(245, 158, 11, a), width=2)
                draw_warn_icon(od, ax0 + 44, ay0 + 118, (253, 224, 71, a))
                od.text((ax0 + 68, ay0 + 117), "高危操作人工确认 (computer.confirm)", font=font(FONT_CN_BOLD, 13), fill=(253, 224, 71, a))
                od.text((ax0 + 44, ay0 + 143), "检测到不可逆/删除操作：点击「清空历史记录」/ Shift+Delete", font=font(FONT_CN_REG, 12), fill=(254, 243, 199, a))
                draw_rounded_box(od, (ax0 + 44, ay0 + 168, ax0 + 162, ay0 + 192), 6, fill=(16, 185, 129, a))
                od.text((ax0 + 58, ay0 + 173), "Alt+A 允许", font=font(FONT_CN_BOLD, 11), fill=(255, 255, 255, a))
                draw_rounded_box(od, (ax0 + 176, ay0 + 168, ax0 + 294, ay0 + 192), 6, fill=(220, 38, 38, a))
                od.text((ax0 + 190, ay0 + 173), "Alt+D 拒绝", font=font(FONT_CN_BOLD, 11), fill=(255, 255, 255, a))

            logs = [
                ("[拦截] 命中删除 / 高危快捷键规则", (251, 191, 36)),
                ("[暂停] 等待人工确认，禁止自动执行", (253, 224, 71)),
                ("  非交互模式自动 Fail-Closed 拒绝", (203, 213, 225)),
            ]
            if p_esc > 0.05:
                logs += [
                    ("", (0, 0, 0)),
                    ("[急停] WH_KEYBOARD_LL 捕获 Esc×2", (248, 113, 113)),
                    ("[✓] 立即终止循环 + 释放全部按键", (52, 211, 153)),
                    ("[✓] 已清空透明画布与队列", (52, 211, 153)),
                ]
            ly = ry0 + 56
            for text, col in logs:
                if text:
                    od.text((rx0 + 16, ly), text, font=font(FONT_CN_BOLD if text.startswith("[") else FONT_CN_REG, 12), fill=(*col, 255))
                ly += 25

            # Fit Esc x2 banner cleanly inside app window bottom (ay0 + 274 .. ay0 + 322, well inside ay1=416 -> ay0+338)
            if p_esc > 0.05:
                ea = int(250 * ease_out(min(1.0, p_esc * 2.0)))
                by0 = ay0 + 276
                by1 = ay0 + 324
                draw_rounded_box(od, (ax0 + 26, by0, ax1 - 26, by1), 10, fill=(127, 29, 29, int(238 * min(1.0, p_esc * 2.0))), outline=(248, 113, 113, ea), width=2)
                draw_rounded_box(od, (ax0 + 42, by0 + 10, ax0 + 86, by0 + 38), 6, fill=(248, 250, 252, ea), outline=(148, 163, 184, ea))
                od.text((ax0 + 52, by0 + 17), "Esc", font=font(FONT_MONO_BOLD, 12), fill=(15, 23, 42, ea))
                od.text((ax0 + 93, by0 + 16), "+", font=font(FONT_MONO_BOLD, 14), fill=(254, 202, 202, ea))
                draw_rounded_box(od, (ax0 + 109, by0 + 10, ax0 + 153, by0 + 38), 6, fill=(248, 250, 252, ea), outline=(148, 163, 184, ea))
                od.text((ax0 + 119, by0 + 17), "Esc", font=font(FONT_MONO_BOLD, 12), fill=(15, 23, 42, ea))
                od.text((ax0 + 168, by0 + 16), "全局双 Esc 急停已触发 · 焦点在任意窗口均生效", font=font(FONT_CN_BOLD, 12), fill=(254, 226, 226, ea))

        img.alpha_composite(overlay)
        return img

    for scene in range(3):
        steps = 18
        for i in range(steps):
            frames.append(render_scene(scene, (i + 1) / steps))
            durations.append(70)
        hold = render_scene(scene, 1.0)
        frames.append(hold)
        durations.append(1650)
        hold.save(PREVIEW_DIR / f"modes_scene_{scene}.png")

    save_gif(frames, ASSETS_DIR / "demo-modes-safety.gif", durations)


def main() -> None:
    ASSETS_DIR.mkdir(parents=True, exist_ok=True)
    PREVIEW_DIR.mkdir(parents=True, exist_ok=True)
    build_demo_hero()
    build_demo_providers()
    build_demo_modes()
    print("All demo GIFs regenerated successfully.")


if __name__ == "__main__":
    main()

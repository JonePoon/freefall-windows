#!/usr/bin/env python3
"""
Generate a ready-to-upload 9:16 (1080x1920, 30fps, H.264 + AAC) Douyin promo video
for Landdive (LDive) — https://github.com/JonePoon/landdive

Features:
  - Douyin safe-zone layout (respects top tabs, right action column, and bottom caption bar)
  - Microsoft Edge Neural TTS Chinese voiceover (zh-CN-YunxiNeural) with automatic duration sync
  - Synthesized subtle tech ambient synth BGM + scene transition chimes (auto-ducked under voice)
  - Real LDive brand assets + embedded real animated GIF demos from docs/assets/
  - Crisp high-contrast dynamic subtitles with keyword accents
"""

from __future__ import annotations

import asyncio
import math
import os
import subprocess
import tempfile
import wave
from pathlib import Path
from typing import Sequence

import edge_tts
import imageio_ffmpeg
import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
ASSETS_DIR = ROOT / "docs" / "assets"
BRAND_DIR = ROOT / "src" / "brand"
OUT_VIDEO = ROOT / "dist" / "landdive-douyin-promo.mp4"
PREVIEW_DIR = Path(os.environ.get("TEMP", ".")) / "landdive-douyin-preview"

W, H = 1080, 1920
FPS = 30

FONT_CN_REG = r"C:\Windows\Fonts\msyh.ttc"
FONT_CN_BOLD = r"C:\Windows\Fonts\msyhbd.ttc"
FONT_ENG_BOLD = r"C:\Windows\Fonts\segoeuib.ttf"
FONT_MONO_BOLD = r"C:\Windows\Fonts\consolab.ttf"

_FONT_CACHE: dict[tuple[str, int], ImageFont.FreeTypeFont] = {}


def font(path: str, size: int) -> ImageFont.FreeTypeFont:
    key = (path, size)
    if key not in _FONT_CACHE:
        _FONT_CACHE[key] = ImageFont.truetype(path, size)
    return _FONT_CACHE[key]


def ease_out(t: float) -> float:
    t = max(0.0, min(1.0, t))
    return 1.0 - (1.0 - t) ** 3


def ease_in_out(t: float) -> float:
    t = max(0.0, min(1.0, t))
    return t * t * (3.0 - 2.0 * t)


def lerp(a: float, b: float, t: float) -> float:
    return a + (b - a) * t


SCENES = [
    {
        "id": "hook",
        "tag": "BREAKING · 开源突破",
        "title": "AI 接管 Windows 桌面",
        "subtitle_top": "以前只能买 GPT？",
        "voice": "AI 直接帮你看屏幕、点鼠标、操作 Windows，以前只能花钱用 GPT，现在彻底打破限制！",
        "captions": [
            "AI 直接帮你看屏幕、点鼠标操作 Windows",
            "以前只能用 GPT，现在彻底打破限制！",
        ],
    },
    {
        "id": "intro",
        "tag": "LANDDIVE · LDive v0.8.1",
        "title": "纯 Rust 单文件原生神器",
        "subtitle_top": "专为微软 Windows 深度打造",
        "voice": "今天推荐这款开源工具 Landdive，纯 Rust 打造的 Windows 原生桌面 Agent，零 Python 依赖，一个 EXE 双击就能跑！",
        "captions": [
            "推荐开源神器 Landdive (LDive)",
            "纯 Rust 单文件 EXE，零 Python 双击即用！",
        ],
    },
    {
        "id": "providers",
        "tag": "MULTI-LLM · 12 大一键预设",
        "title": "任意大模型随心切换",
        "subtitle_top": "免 ChatGPT 登录 · 密钥全程脱敏",
        "voice": "内置十二个厂商一键预设，通义千问、DeepSeek、Claude、Gemini，甚至本地 Ollama 离线免密钥都能直接驱动！",
        "captions": [
            "内置 12 大厂商一键预设，全模型通吃",
            "通义千问 / DeepSeek / Claude / 本地 Ollama",
        ],
    },
    {
        "id": "demo_hero",
        "tag": "LIVE DEMO · 视觉闭环",
        "title": "看得准 · 写得稳 · 还能画标注",
        "subtitle_top": "Win32 UIA 控件树 + 透明穿透画布",
        "voice": "它会结合微软 UIA 控件树精准定位，稳定输入中文，还能在点击穿透的透明画布上直接画框、画箭头标注重点！",
        "captions": [
            "微软 UIA 控件精准定位 + Unicode 稳定输中文",
            "Win32 点击穿透透明画布，边操作边画箭头标注！",
        ],
    },
    {
        "id": "safety",
        "tag": "SAFETY · 三重安全防线",
        "title": "绝不乱点 · 随时毫秒急停",
        "subtitle_top": "Guide 仅指引 / Dry-run 预览 / Drive 确认",
        "voice": "担心 AI 乱点？它自带仅指引、演练预览和自动操控三种模式，高危操作弹窗确认，任意窗口连按两次 Esc 毫秒急停！",
        "captions": [
            "仅指引 / 演练预览 / 自动操控 三种安全模式",
            "高危弹窗确认 + 任意窗口双按 Esc 毫秒急停！",
        ],
    },
    {
        "id": "cta",
        "tag": "OPEN SOURCE · MIT 免费开源",
        "title": "成品已上线 GitHub",
        "subtitle_top": "解压双击 landdive.exe 立即可用",
        "voice": "项目完全 MIT 开源，Windows 成品包已发布在 GitHub。快去搜 JonePoon 斜杠 landdive 下载体验，点赞收藏防走丢！",
        "captions": [
            "MIT 免费开源，Windows 成品包已上线",
            "GitHub 搜索 JonePoon/landdive · 点赞收藏防走丢！",
        ],
    },
]


def load_gif_frames(path: Path, target_w: int) -> list[Image.Image]:
    gif = Image.open(path)
    out: list[Image.Image] = []
    idx = 0
    while True:
        try:
            gif.seek(idx)
        except EOFError:
            break
        frame = gif.convert("RGBA")
        scale = target_w / frame.width
        th = int(round(frame.height * scale))
        out.append(frame.resize((target_w, th), Image.Resampling.LANCZOS))
        idx += 1
    return out


async def synthesize_voice(text: str, out_mp3: Path, voice: str = "zh-CN-YunxiNeural", rate: str = "+12%") -> None:
    comm = edge_tts.Communicate(text=text, voice=voice, rate=rate)
    await comm.save(str(out_mp3))


def get_audio_duration(ffmpeg_exe: str, audio_path: Path) -> float:
    # Decode to null and parse duration from ffmpeg stderr reliably (no ffprobe dependency needed)
    proc = subprocess.run(
        [ffmpeg_exe, "-i", str(audio_path), "-f", "null", "-"],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="ignore",
    )
    for line in proc.stderr.splitlines():
        if "Duration:" in line:
            part = line.split("Duration:", 1)[1].split(",", 1)[0].strip()
            h, m, s = part.split(":")
            return int(h) * 3600 + int(m) * 60 + float(s)
    return 5.0


def generate_bgm_wav(out_wav: Path, total_sec: float, scene_starts: Sequence[float], sample_rate: int = 44100) -> None:
    """Synthesize a clean, modern subtle electronic tech ambient bed with soft beat & scene chimes."""
    n = int(total_sec * sample_rate)
    t = np.linspace(0.0, total_sec, n, endpoint=False, dtype=np.float32)

    # Chord progression (Am9 -> Fmaj7 -> Cmaj7 -> G6) every 4 seconds
    chords = [
        (220.00, 261.63, 329.63, 392.00),
        (174.61, 220.00, 261.63, 329.63),
        (130.81, 196.00, 246.94, 329.63),
        (196.00, 246.94, 293.66, 329.63),
    ]
    pad = np.zeros(n, dtype=np.float32)
    bar_len = 4.0
    for i in range(int(math.ceil(total_sec / bar_len))):
        s0 = int(i * bar_len * sample_rate)
        s1 = min(n, int((i + 1) * bar_len * sample_rate))
        if s0 >= s1:
            break
        lt = t[s0:s1] - i * bar_len
        env = np.minimum(1.0, lt / 0.35) * np.minimum(1.0, (bar_len - lt) / 0.35)
        freqs = chords[i % len(chords)]
        seg = np.zeros(s1 - s0, dtype=np.float32)
        for f in freqs:
            seg += 0.22 * np.sin(2.0 * np.pi * f * lt) + 0.06 * np.sin(4.0 * np.pi * f * lt)
        pad[s0:s1] += seg * env * 0.14

    # Soft rhythmic tech pulse (120 BPM = 0.5s beat)
    beat = np.zeros(n, dtype=np.float32)
    beat_dt = 0.5
    for b in range(int(total_sec / beat_dt)):
        s0 = int(b * beat_dt * sample_rate)
        dur = int(0.14 * sample_rate)
        s1 = min(n, s0 + dur)
        lt = np.linspace(0.0, (s1 - s0) / sample_rate, s1 - s0, endpoint=False, dtype=np.float32)
        if b % 2 == 0:
            # Soft sub kick
            freq = 110.0 * np.exp(-lt * 22.0) + 48.0
            phase = 2.0 * np.pi * np.cumsum(freq) / sample_rate
            beat[s0:s1] += np.sin(phase) * np.exp(-lt * 20.0) * 0.18
        else:
            # Crisp subtle pluck
            p_freq = 880.0 if (b % 4 == 1) else 659.25
            beat[s0:s1] += np.sin(2.0 * np.pi * p_freq * lt) * np.exp(-lt * 32.0) * 0.055

    # Subtle scene-transition whoosh/chime
    chimes = np.zeros(n, dtype=np.float32)
    for st in scene_starts[1:]:
        s0 = int(st * sample_rate)
        dur = int(0.28 * sample_rate)
        s1 = min(n, s0 + dur)
        if s0 >= s1:
            continue
        lt = np.linspace(0.0, (s1 - s0) / sample_rate, s1 - s0, endpoint=False, dtype=np.float32)
        chimes[s0:s1] += (
            0.09 * np.sin(2.0 * np.pi * 1046.5 * lt)
            + 0.06 * np.sin(2.0 * np.pi * 1318.5 * lt)
        ) * np.exp(-lt * 12.0)

    mix = pad + beat + chimes
    # Fade in & fade out
    fade_in = int(0.8 * sample_rate)
    fade_out = int(1.4 * sample_rate)
    if fade_in < n:
        mix[:fade_in] *= np.linspace(0.0, 1.0, fade_in, dtype=np.float32)
    if fade_out < n:
        mix[-fade_out:] *= np.linspace(1.0, 0.0, fade_out, dtype=np.float32)

    mix = np.clip(mix, -0.95, 0.95)
    pcm = (mix * 32767.0).astype(np.int16)
    with wave.open(str(out_wav), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(sample_rate)
        wf.writeframes(pcm.tobytes())


def make_vertical_bg() -> Image.Image:
    """Create sleek dark cyber-fluent 9:16 portrait backdrop."""
    img = Image.new("RGBA", (W, H), (8, 13, 25, 255))
    glow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)

    blobs = [
        (W * 0.85, H * 0.16, 460, (14, 165, 233, 44)),
        (W * 0.18, H * 0.42, 420, (37, 99, 235, 38)),
        (W * 0.72, H * 0.74, 480, (6, 182, 212, 34)),
        (W * 0.50, H * 0.25, 320, (99, 102, 241, 24)),
    ]
    for cx, cy, rad, col in blobs:
        for step in range(10, 0, -1):
            r = rad * (step / 10.0)
            a = int(col[3] * (1.0 - step / 11.0) * 1.45)
            gd.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(col[0], col[1], col[2], a))

    img = Image.alpha_composite(img, glow)
    d = ImageDraw.Draw(img)
    for gx in range(0, W, 60):
        d.line([(gx, 0), (gx, H)], fill=(148, 163, 184, 10), width=1)
    for gy in range(0, H, 60):
        d.line([(0, gy), (W, gy)], fill=(148, 163, 184, 10), width=1)
    return img


def draw_centered_text(
    draw: ImageDraw.ImageDraw,
    y: float,
    text: str,
    fnt: ImageFont.FreeTypeFont,
    fill,
    x_center: float = W / 2.0,
    shadow: bool = True,
) -> float:
    tw = draw.textlength(text, font=fnt)
    x = x_center - tw / 2.0
    if shadow:
        draw.text((x, y + 3), text, font=fnt, fill=(4, 9, 20, 190))
    draw.text((x, y), text, font=fnt, fill=fill)
    return tw


def draw_top_header(img: Image.Image, mark_small: Image.Image, tag: str, title: str, subtitle: str, enter_p: float) -> None:
    layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    dy = int((1.0 - ease_out(enter_p)) * 34)

    # Top brand mini pill (below Douyin top tab bar, y >= 155)
    pill_y = 155 + dy
    f_tag = font(FONT_CN_BOLD, 24)
    tw = int(d.textlength(tag, font=f_tag))
    pw = tw + 86
    px0 = (W - pw) // 2
    d.rounded_rectangle(
        [px0, pill_y, px0 + pw, pill_y + 52],
        radius=26,
        fill=(15, 23, 42, 225),
        outline=(56, 189, 248, 210),
        width=2,
    )
    layer.alpha_composite(mark_small, (px0 + 12, pill_y + 8))
    d.text((px0 + 58, pill_y + 11), tag, font=f_tag, fill=(125, 211, 252, 255))

    # Main bold headline
    draw_centered_text(d, 232 + dy, title, font(FONT_CN_BOLD, 62), (248, 250, 252, 255))
    # Subheadline
    draw_centered_text(d, 314 + dy, subtitle, font(FONT_CN_REG, 32), (148, 163, 184, 255))

    img.alpha_composite(layer)


def draw_subtitle_bar(img: Image.Image, captions: Sequence[str], scene_progress: float) -> None:
    """High-impact Douyin-style dual-line subtitle box placed cleanly above bottom UI safe zone."""
    idx = 0 if scene_progress < 0.50 else min(1, len(captions) - 1)
    line = captions[idx]
    local_p = scene_progress * 2.0 if idx == 0 else (scene_progress - 0.50) * 2.0
    pop = ease_out(min(1.0, local_p * 5.0))

    layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    f_sub = font(FONT_CN_BOLD, 38)
    tw = d.textlength(line, font=f_sub)
    # Auto-shrink if wide
    if tw > 900:
        f_sub = font(FONT_CN_BOLD, 33)
        tw = d.textlength(line, font=f_sub)

    pad_x = 34
    box_w = min(980, int(tw + pad_x * 2))
    bx0 = (W - box_w) // 2
    by0 = 1418 + int((1.0 - pop) * 14)
    by1 = by0 + 84

    d.rounded_rectangle(
        [bx0, by0, bx0 + box_w, by1],
        radius=20,
        fill=(8, 13, 25, int(225 * pop)),
        outline=(56, 189, 248, int(190 * pop)),
        width=2,
    )
    # Subtle yellow-cyan accent dot on left
    d.rounded_rectangle([bx0 + 12, by0 + 20, bx0 + 18, by1 - 20], radius=3, fill=(250, 204, 21, int(255 * pop)))
    draw_centered_text(d, by0 + 17, line, f_sub, (254, 240, 138, int(255 * pop)), x_center=W / 2.0 + 4)

    img.alpha_composite(layer)


def draw_progress_bar(img: Image.Image, overall_p: float) -> None:
    d = ImageDraw.Draw(img)
    y = 1542
    x0, x1 = 90, W - 90
    d.rounded_rectangle([x0, y, x1, y + 8], radius=4, fill=(30, 41, 59, 180))
    fill_x = int(lerp(x0, x1, max(0.0, min(1.0, overall_p))))
    if fill_x > x0 + 6:
        d.rounded_rectangle([x0, y, fill_x, y + 8], radius=4, fill=(56, 189, 248, 245))
    # Subtle footer credit inside safe zone
    draw_centered_text(
        d,
        1566,
        "GitHub: JonePoon/landdive  ·  Windows 10/11 原生多 LLM 桌面 Agent",
        font(FONT_CN_REG, 22),
        (148, 163, 184, 215),
        shadow=False,
    )


def render_scene_frame(
    scene_idx: int,
    t_rel: float,
    dur: float,
    overall_p: float,
    bg: Image.Image,
    assets: dict,
) -> Image.Image:
    img = bg.copy()
    sc = SCENES[scene_idx]
    p = max(0.0, min(1.0, t_rel / max(0.01, dur)))
    enter = min(1.0, t_rel / 0.45)

    draw_top_header(img, assets["mark_36"], sc["tag"], sc["title"], sc["subtitle_top"], enter)

    layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    sid = sc["id"]

    if sid == "hook":
        # Big LDive emblem with animated pulse rings
        pulse = 0.5 + 0.5 * math.sin(t_rel * 5.0)
        cx, cy = W // 2, 650
        for ring_i in range(3):
            rr = 148 + ring_i * 42 + int(pulse * 18)
            ra = max(0, int(110 - ring_i * 32 - pulse * 25))
            d.ellipse([cx - rr, cy - rr, cx + rr, cy + rr], outline=(56, 189, 248, ra), width=3)

        sz = int(lerp(180, 244, ease_out(min(1.0, t_rel / 0.5))))
        mark_big = assets["mark_256"].resize((sz, sz), Image.Resampling.LANCZOS)
        layer.alpha_composite(mark_big, (cx - sz // 2, cy - sz // 2))

        # Before vs After comparison cards
        c1_p = ease_out(max(0.0, min(1.0, (t_rel - 0.35) / 0.45)))
        c2_p = ease_out(max(0.0, min(1.0, (t_rel - 0.95) / 0.45)))

        if c1_p > 0:
            y1 = int(lerp(940, 895, c1_p))
            d.rounded_rectangle([96, y1, W - 96, y1 + 148], radius=24, fill=(69, 10, 10, int(215 * c1_p)), outline=(248, 113, 113, int(220 * c1_p)), width=2)
            d.text((138, y1 + 26), "[×] 旧限制：只能连 GPT / OpenAI Skydive", font=font(FONT_CN_BOLD, 34), fill=(254, 202, 202, int(255 * c1_p)))
            d.text((138, y1 + 82), "需要 ChatGPT Pro 账号 · 生态封闭 · macOS 优先", font=font(FONT_CN_REG, 26), fill=(252, 165, 165, int(235 * c1_p)))

        if c2_p > 0:
            y2 = int(lerp(1130, 1075, c2_p))
            d.rounded_rectangle([96, y2, W - 96, y2 + 190], radius=24, fill=(6, 78, 59, int(225 * c2_p)), outline=(52, 211, 153, int(245 * c2_p)), width=3)
            d.text((138, y2 + 26), "[✓] 现在：Landdive (LDive) 全模型解放", font=font(FONT_CN_BOLD, 36), fill=(167, 243, 208, int(255 * c2_p)))
            d.text((138, y2 + 88), "OpenAI / Claude / Gemini / DeepSeek / 通义千问 / Ollama", font=font(FONT_CN_BOLD, 22), fill=(240, 253, 244, int(255 * c2_p)))
            d.text((138, y2 + 132), "纯 Rust 单文件 EXE · 完全适配微软 Windows 10/11", font=font(FONT_CN_REG, 25), fill=(110, 231, 183, int(255 * c2_p)))

    elif sid == "intro":
        # Full dark wordmark showcase
        wm = assets["wordmark_dark"]
        wm_s = wm.resize((624, 160), Image.Resampling.LANCZOS)
        wy = int(lerp(460, 420, ease_out(enter)))
        layer.alpha_composite(wm_s, ((W - 624) // 2, wy))

        cards = [
            ("01", "纯 Rust 单文件 EXE", "无需安装 Python / Node / VC++，双击 landdive.exe 即用", (14, 165, 233)),
            ("02", "原生 Win32 透明穿透画布", "WS_EX_LAYERED 分层窗口，画圈画箭头不挡鼠标点击", (56, 189, 248)),
            ("03", "高 DPI 多屏 & 中文深度优化", "Per-Monitor V2 精准定位 + SendInput Unicode 稳输中文", (16, 185, 129)),
            ("04", "语音 + 文本双驱动", "内置 WASAPI 录音 + Whisper 兼容转写，说话就能控电脑", (245, 158, 11)),
        ]
        for i, (num, head, desc, col) in enumerate(cards):
            cp = ease_out(max(0.0, min(1.0, (t_rel - 0.25 - i * 0.35) / 0.45)))
            if cp <= 0:
                continue
            cy0 = 626 + i * 180 + int((1.0 - cp) * 32)
            a = int(245 * cp)
            d.rounded_rectangle([84, cy0, W - 84, cy0 + 150], radius=22, fill=(17, 24, 39, int(235 * cp)), outline=(*col, a), width=2)
            d.rounded_rectangle([110, cy0 + 34, 192, cy0 + 116], radius=18, fill=(*col, int(55 * cp)), outline=(*col, a), width=2)
            d.text((128, cy0 + 51), num, font=font(FONT_MONO_BOLD, 38), fill=(*col, a))
            d.text((218, cy0 + 30), head, font=font(FONT_CN_BOLD, 34), fill=(248, 250, 252, a))
            d.text((218, cy0 + 84), desc, font=font(FONT_CN_REG, 24), fill=(203, 213, 225, a))

    elif sid == "providers":
        # Embedded real providers demo GIF inside glowing showcase frame
        frames = assets["gif_providers"]
        gf = frames[int(p * len(frames) * 1.15) % len(frames)]
        fx = (W - gf.width) // 2
        fy = 440
        d.rounded_rectangle([fx - 12, fy - 12, fx + gf.width + 12, fy + gf.height + 12], radius=24, fill=(15, 23, 42, 235), outline=(56, 189, 248, 230), width=3)
        layer.alpha_composite(gf, (fx, fy))

        # Vendor badge grid below GIF
        vendors = [
            ("通义千问 Qwen", (14, 165, 233)),
            ("DeepSeek", (59, 130, 246)),
            ("Anthropic Claude", (245, 158, 11)),
            ("Google Gemini", (16, 185, 129)),
            ("智谱 GLM", (99, 102, 241)),
            ("硅基流动", (236, 72, 153)),
            ("OpenRouter", (139, 92, 246)),
            ("Ollama 本地离线", (6, 182, 212)),
            ("LM Studio 免Key", (34, 197, 94)),
        ]
        gy0 = fy + gf.height + 44
        cols = 3
        cw, ch = 294, 68
        gap_x, gap_y = 22, 20
        start_x = (W - (cols * cw + (cols - 1) * gap_x)) // 2
        for idx, (vname, vcol) in enumerate(vendors):
            vp = ease_out(max(0.0, min(1.0, (t_rel - 0.3 - idx * 0.14) / 0.35)))
            if vp <= 0:
                continue
            r = idx // cols
            c = idx % cols
            vx0 = start_x + c * (cw + gap_x)
            vy0 = gy0 + r * (ch + gap_y) + int((1.0 - vp) * 18)
            d.rounded_rectangle([vx0, vy0, vx0 + cw, vy0 + ch], radius=16, fill=(*vcol, int(42 * vp)), outline=(*vcol, int(230 * vp)), width=2)
            f_v = font(FONT_CN_BOLD, 24)
            vw = d.textlength(vname, font=f_v)
            d.text((vx0 + (cw - vw) / 2, vy0 + 18), vname, font=f_v, fill=(248, 250, 252, int(255 * vp)))

    elif sid == "demo_hero":
        # Embedded real Hero Windows demo GIF (980px wide!)
        frames = assets["gif_hero"]
        gf = frames[int(p * (len(frames) - 1))]
        fx = (W - gf.width) // 2
        fy = 435
        d.rounded_rectangle([fx - 12, fy - 12, fx + gf.width + 12, fy + gf.height + 12], radius=24, fill=(15, 23, 42, 240), outline=(56, 189, 248, 240), width=3)
        layer.alpha_composite(gf, (fx, fy))

        # 3 live technical highlight cards underneath
        hl_y = fy + gf.height + 44
        highlights = [
            ("Step 1 · 视觉 + UIA 双感知", "DXGI 捕获物理帧 + Win32 IUIAutomation 控件树（自动屏蔽密码框）", (56, 189, 248)),
            ("Step 2 · Unicode 稳定中文输入", "SendInput KEYEVENTF_UNICODE 逐字发送，Win11 记事本/微信零吞字", (52, 211, 153)),
            ("Step 3 · 点击穿透透明画布", "在任意应用上方画框、画箭头、写中文卡片，鼠标直接穿透操作", (250, 204, 21)),
        ]
        for idx, (ht, hd, hcol) in enumerate(highlights):
            hp = ease_out(max(0.0, min(1.0, (t_rel - 0.25 - idx * 0.45) / 0.45)))
            if hp <= 0:
                continue
            y_cur = hl_y + idx * 108 + int((1.0 - hp) * 18)
            d.rounded_rectangle([64, y_cur, W - 64, y_cur + 92], radius=16, fill=(17, 24, 39, int(235 * hp)), outline=(*hcol, int(215 * hp)), width=2)
            d.text((92, y_cur + 14), ht, font=font(FONT_CN_BOLD, 27), fill=(*hcol, int(255 * hp)))
            d.text((92, y_cur + 52), hd, font=font(FONT_CN_REG, 22), fill=(226, 232, 240, int(255 * hp)))

    elif sid == "safety":
        frames = assets["gif_modes"]
        gf = frames[int(p * (len(frames) - 1))]
        fx = (W - gf.width) // 2
        fy = 435
        d.rounded_rectangle([fx - 12, fy - 12, fx + gf.width + 12, fy + gf.height + 12], radius=24, fill=(15, 23, 42, 240), outline=(245, 158, 11, 235), width=3)
        layer.alpha_composite(gf, (fx, fy))

        sy0 = fy + gf.height + 46
        pillars = [
            ("Guide 仅指引", "底层硬拦截所有点击/打字，只画箭头教你怎么点", (14, 165, 233)),
            ("Dry-run 演练", "不发真实键鼠，用橙色虚线圆圈先给你预览步骤", (245, 158, 11)),
            ("高危确认 + Esc×2", "删除/支付/Alt+F4 弹窗确认，任意窗口双按 Esc 急停", (239, 68, 68)),
        ]
        for idx, (pt, pd, pcol) in enumerate(pillars):
            pp = ease_out(max(0.0, min(1.0, (t_rel - 0.2 - idx * 0.4) / 0.4)))
            if pp <= 0:
                continue
            y_cur = sy0 + idx * 116 + int((1.0 - pp) * 18)
            d.rounded_rectangle([64, y_cur, W - 64, y_cur + 98], radius=18, fill=(17, 24, 39, int(238 * pp)), outline=(*pcol, int(225 * pp)), width=2)
            d.rounded_rectangle([84, y_cur + 24, 94, y_cur + 74], radius=5, fill=(*pcol, int(255 * pp)))
            d.text((114, y_cur + 14), pt, font=font(FONT_CN_BOLD, 30), fill=(*pcol, int(255 * pp)))
            d.text((114, y_cur + 56), pd, font=font(FONT_CN_REG, 23), fill=(226, 232, 240, int(255 * pp)))

    elif sid == "cta":
        # Hero LDive mark + GitHub repository card
        cx, cy = W // 2, 600
        pulse = 0.5 + 0.5 * math.sin(t_rel * 6.0)
        rr = 165 + int(pulse * 22)
        d.ellipse([cx - rr, cy - rr, cx + rr, cy + rr], outline=(56, 189, 248, int(140 - pulse * 55)), width=4)
        layer.alpha_composite(assets["mark_256"], (cx - 128, cy - 128))

        # Wordmark
        wm = assets["wordmark_dark"].resize((546, 140), Image.Resampling.LANCZOS)
        layer.alpha_composite(wm, ((W - 546) // 2, 765))

        # GitHub Repo Card
        card_p = ease_out(max(0.0, min(1.0, (t_rel - 0.35) / 0.45)))
        if card_p > 0:
            gy0 = 945 + int((1.0 - card_p) * 26)
            d.rounded_rectangle([78, gy0, W - 78, gy0 + 250], radius=26, fill=(15, 23, 42, int(242 * card_p)), outline=(56, 189, 248, int(245 * card_p)), width=3)
            draw_centered_text(d, gy0 + 28, "GitHub 开源仓库 · 免费下载成品包", font(FONT_CN_BOLD, 30), (125, 211, 252, int(255 * card_p)))
            d.rounded_rectangle([128, gy0 + 86, W - 128, gy0 + 162], radius=16, fill=(2, 132, 199, int(55 * card_p)), outline=(56, 189, 248, int(220 * card_p)), width=2)
            draw_centered_text(d, gy0 + 104, "github.com/JonePoon/landdive", font(FONT_MONO_BOLD, 36), (255, 255, 255, int(255 * card_p)))
            draw_centered_text(d, gy0 + 186, "v0.8.1 Windows x64 ZIP  ·  MIT License  ·  零依赖", font(FONT_CN_REG, 26), (167, 243, 208, int(255 * card_p)))

        # Engagement pill
        cta_y = 1236
        glow_w = int(6 + pulse * 4)
        d.rounded_rectangle([84, cta_y, W - 84, cta_y + 92], radius=46, fill=(14, 165, 233, 240), outline=(186, 230, 253, 230), width=glow_w)
        draw_centered_text(d, cta_y + 26, "点赞 + 收藏防走丢 · 评论区扣 1 看教程", font(FONT_CN_BOLD, 31), (255, 255, 255, 255))

    img.alpha_composite(layer)
    draw_subtitle_bar(img, sc["captions"], p)
    draw_progress_bar(img, overall_p)
    return img.convert("RGB")


async def build_video() -> None:
    ffmpeg_exe = imageio_ffmpeg.get_ffmpeg_exe()
    OUT_VIDEO.parent.mkdir(parents=True, exist_ok=True)
    PREVIEW_DIR.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="landdive-video-") as tmp:
        tmp_dir = Path(tmp)

        # 1. Generate Edge-TTS voiceovers & measure exact durations
        scene_mp3s: list[Path] = []
        scene_durs: list[float] = []
        for idx, sc in enumerate(SCENES):
            mp3 = tmp_dir / f"voice_{idx}.mp3"
            print(f"[TTS] Synthesizing scene {idx+1}/{len(SCENES)} ({sc['id']})...")
            await synthesize_voice(sc["voice"], mp3)
            dur = get_audio_duration(ffmpeg_exe, mp3)
            # Add brief breathing tail between scenes
            padded = dur + (0.45 if idx < len(SCENES) - 1 else 1.2)
            scene_mp3s.append(mp3)
            scene_durs.append(padded)
            print(f"      voice={dur:.2f}s -> scene={padded:.2f}s")

        total_sec = sum(scene_durs)
        scene_starts: list[float] = []
        acc = 0.0
        for d_s in scene_durs:
            scene_starts.append(acc)
            acc += d_s
        print(f"[VIDEO] Total duration: {total_sec:.2f}s ({int(round(total_sec * FPS))} frames @ {FPS}fps)")

        # 2. Build padded voice track aligned exactly with scene starts
        voice_wav = tmp_dir / "voice_full.wav"
        filter_parts = []
        inputs: list[str] = []
        for idx, (mp3, st) in enumerate(zip(scene_mp3s, scene_starts)):
            inputs += ["-i", str(mp3)]
            ms = int(round(st * 1000))
            filter_parts.append(f"[{idx}:a]adelay={ms}|{ms},apad[a{idx}]")
        mix_inputs = "".join(f"[a{i}]" for i in range(len(scene_mp3s)))
        filter_parts.append(
            f"{mix_inputs}amix=inputs={len(scene_mp3s)}:duration=longest:normalize=0,atrim=0:{total_sec:.3f}[vout]"
        )
        subprocess.run(
            [ffmpeg_exe, "-y", *inputs, "-filter_complex", ";".join(filter_parts), "-map", "[vout]", "-ar", "44100", "-ac", "1", str(voice_wav)],
            check=True,
            capture_output=True,
        )

        # 3. Synthesize subtle tech BGM & mix cleanly with voiceover
        bgm_wav = tmp_dir / "bgm.wav"
        generate_bgm_wav(bgm_wav, total_sec, scene_starts)

        final_audio = tmp_dir / "audio_mix.aac"
        subprocess.run(
            [
                ffmpeg_exe,
                "-y",
                "-i",
                str(voice_wav),
                "-i",
                str(bgm_wav),
                "-filter_complex",
                "[0:a]volume=1.15[v];[1:a]volume=0.38[b];[v][b]amix=inputs=2:duration=first:dropout_transition=2,loudnorm=I=-15:TP=-1.5:LRA=10[out]",
                "-map",
                "[out]",
                "-c:a",
                "aac",
                "-b:a",
                "192k",
                str(final_audio),
            ],
            check=True,
            capture_output=True,
        )

        # 4. Preload visual assets once
        print("[ASSETS] Loading LDive brand & demo GIFs...")
        mark_256 = Image.open(ROOT / "packaging" / "landdive.png").convert("RGBA").resize((256, 256), Image.Resampling.LANCZOS)
        assets = {
            "mark_256": mark_256,
            "mark_36": mark_256.resize((36, 36), Image.Resampling.LANCZOS),
            "wordmark_dark": Image.open(BRAND_DIR / "wordmark-dark.png").convert("RGBA"),
            "gif_providers": load_gif_frames(ASSETS_DIR / "demo-providers-ui.gif", 960),
            "gif_hero": load_gif_frames(ASSETS_DIR / "demo-hero-windows.gif", 980),
            "gif_modes": load_gif_frames(ASSETS_DIR / "demo-modes-safety.gif", 980),
        }
        bg = make_vertical_bg()

        # 5. Stream raw RGB24 frames directly into FFmpeg H.264 encoder (fast, low RAM, zero temp PNGs)
        print("[ENCODE] Streaming 1080x1920 frames to FFmpeg H.264 + AAC...")
        cmd = [
            ffmpeg_exe,
            "-y",
            "-f",
            "rawvideo",
            "-vcodec",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-s",
            f"{W}x{H}",
            "-r",
            str(FPS),
            "-i",
            "-",
            "-i",
            str(final_audio),
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            "20",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "copy",
            "-movflags",
            "+faststart",
            "-shortest",
            str(OUT_VIDEO),
        ]
        proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stderr=subprocess.PIPE)
        assert proc.stdin is not None

        total_frames = int(round(total_sec * FPS))
        saved_preview_scenes: set[int] = set()
        for f_idx in range(total_frames):
            t_abs = f_idx / FPS
            # Find active scene
            sc_i = len(SCENES) - 1
            for i, st in enumerate(scene_starts):
                if t_abs < st + scene_durs[i]:
                    sc_i = i
                    break
            t_rel = t_abs - scene_starts[sc_i]
            frame = render_scene_frame(sc_i, t_rel, scene_durs[sc_i], f_idx / max(1, total_frames - 1), bg, assets)
            proc.stdin.write(frame.tobytes())

            # Save one mid-scene keyframe per scene for visual audit
            if sc_i not in saved_preview_scenes and t_rel >= scene_durs[sc_i] * 0.62:
                saved_preview_scenes.add(sc_i)
                frame.save(PREVIEW_DIR / f"scene_{sc_i}_{SCENES[sc_i]['id']}.png")

        proc.stdin.close()
        stderr_bytes = proc.stderr.read() if proc.stderr else b""
        ret = proc.wait()
        if ret != 0:
            raise RuntimeError(f"FFmpeg exited with {ret}:\n{stderr_bytes.decode('utf-8', errors='ignore')}")

        # Build 3x2 contact sheet of all 6 scenes for instant QA
        sheet_imgs = [
            Image.open(PREVIEW_DIR / f"scene_{i}_{SCENES[i]['id']}.png").resize((360, 640), Image.Resampling.LANCZOS)
            for i in range(len(SCENES))
        ]
        sheet = Image.new("RGB", (360 * 3, 640 * 2), (8, 13, 25))
        for i, im in enumerate(sheet_imgs):
            sheet.paste(im, ((i % 3) * 360, (i // 3) * 640))
        sheet_path = PREVIEW_DIR / "douyin_contact_sheet.png"
        sheet.save(sheet_path)

        size_mb = OUT_VIDEO.stat().st_size / (1024 * 1024)
        print(f"SUCCESS: {OUT_VIDEO} ({size_mb:.2f} MB, {total_sec:.1f}s)")
        print(f"CONTACT SHEET: {sheet_path}")


if __name__ == "__main__":
    asyncio.run(build_video())

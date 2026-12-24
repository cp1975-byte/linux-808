#!/usr/bin/env python3
"""Draws LINUX-8080's app icon and the GitHub social preview.

    python3 -I tools/make_images.py <panel screenshot.png>

Writes packaging/linux8080.png (256×256) and docs/social-preview.png (1280×640). The screenshot is
made with `linux808 --screenshot <file>`. Needs Pillow and the DejaVu fonts.
"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent.parent
BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
REG = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
ORANGE = (236, 96, 40)
KEYS = [(240, 85, 69), (249, 138, 58), (229, 204, 79), (232, 222, 196)]
BG = (30, 31, 32)


def icon(size=256):
    s = size / 256
    im = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle([8 * s, 8 * s, 248 * s, 248 * s], radius=36 * s, fill=(36, 37, 37), outline=(70, 72, 72), width=max(1, int(3 * s)))
    f = ImageFont.truetype(BOLD, int(62 * s))
    d.text((128 * s, 84 * s), "8080", font=f, fill=ORANGE, anchor="mm")
    d.line([28 * s, 130 * s, 228 * s, 130 * s], fill=(214, 216, 216), width=max(1, int(3 * s)))
    w, gap, x = 44 * s, 8 * s, 30 * s
    for c in KEYS:
        d.rounded_rectangle([x, 150 * s, x + w, 214 * s], radius=6 * s, fill=c)
        d.ellipse([x + w / 2 - 5 * s, 158 * s, x + w / 2 + 5 * s, 168 * s], fill=(80, 20, 16))
        x += w + gap
    return im


def social(shot):
    im = Image.new("RGB", (1280, 640), (24, 25, 26))
    d = ImageDraw.Draw(im)
    panel = Image.open(shot).convert("RGB")
    panel.thumbnail((900, 560))
    px, py = 1280 - panel.width - 24, (640 - panel.height) // 2
    d.rectangle([px - 4, py - 4, px + panel.width + 3, py + panel.height + 3], fill=(70, 72, 72))
    im.paste(panel, (px, py))
    ic = icon(112)
    im.paste(ic, (36, 120), ic)
    d.text((36, 270), "LINUX-8080", font=ImageFont.truetype(BOLD, 46), fill=ORANGE)
    f = ImageFont.truetype(REG, 22)
    for i, line in enumerate(["Analog rhythm machine", "VST3 + CLAP plug-in", "and stand-alone app", "for Linux"]):
        d.text((38, 344 + i * 32), line, font=f, fill=(225, 225, 225))
    d.text((38, 500), ".deb · .rpm · Arch · .tar.gz", font=ImageFont.truetype(REG, 17), fill=(140, 142, 142))
    return im


if __name__ == "__main__":
    icon().save(HERE / "packaging" / "linux8080.png")
    social(sys.argv[1]).save(HERE / "docs" / "social-preview.png")
    print("wrote packaging/linux8080.png and docs/social-preview.png")

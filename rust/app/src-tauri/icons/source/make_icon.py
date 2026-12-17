"""Draws the placeholder DevBoys app icon (a "DB" monogram) from plain shapes, so no font license is involved.

Run: python3 make_icon.py, then `pnpm tauri icon src-tauri/icons/source/icon.png` from rust/app.
"""
from PIL import Image, ImageDraw

SCALE = 4
SIZE = 1024 * SCALE
STROKE = 88 * SCALE


def letter_d(draw, left, top, height):
    radius = height // 2
    draw.rectangle([left, top, left + STROKE, top + height], fill="white")
    draw.line([left, top + STROKE // 2, left + radius * 0.35, top + STROKE // 2], fill="white", width=STROKE)
    draw.line([left, top + height - STROKE // 2, left + radius * 0.35, top + height - STROKE // 2], fill="white", width=STROKE)
    box = [left + radius * 0.35 - radius, top, left + radius * 0.35 + radius, top + height]
    draw.arc(box, -90, 90, fill="white", width=STROKE)


def letter_b(draw, left, top, height):
    half = height // 2
    draw.rectangle([left, top, left + STROKE, top + height], fill="white")
    for bowl_top, bowl_height, reach in ((top, half + STROKE // 2, 0.30), (top + half - STROKE // 2, half + STROKE // 2, 0.45)):
        radius = bowl_height // 2
        straight = left + bowl_height * reach
        draw.line([left, bowl_top + STROKE // 2, straight, bowl_top + STROKE // 2], fill="white", width=STROKE)
        draw.line([left, bowl_top + bowl_height - STROKE // 2, straight, bowl_top + bowl_height - STROKE // 2], fill="white", width=STROKE)
        draw.arc([straight - radius, bowl_top, straight + radius, bowl_top + bowl_height], -90, 90, fill="white", width=STROKE)


image = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
draw = ImageDraw.Draw(image)
margin = 100 * SCALE
draw.rounded_rectangle([margin, margin, SIZE - margin, SIZE - margin], radius=190 * SCALE, fill=(111, 66, 193, 255))
height = 420 * SCALE
top = (SIZE - height) // 2
letter_d(draw, 250 * SCALE, top, height)
letter_b(draw, 555 * SCALE, top, height)
image.resize((1024, 1024), Image.LANCZOS).save("icon.png")

# Draws src-tauri/icons/filetypes/*.ico: a red play mark over a badge naming the type. The same picture is the file
# icon at every size and the corner of its thumbnail. Needs Pillow.
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

OUT = Path(__file__).resolve().parent.parent / "src-tauri" / "icons" / "filetypes"
BIG = 1024  # drawn at this size, then scaled down
MARK, BADGE, WHITE = (255, 90, 95, 255), (217, 45, 58, 255), (255, 255, 255, 255)
# Explorer's lists show 16 to 24 pixels, where a real font blurs: these letters are placed pixel by pixel
LETTERS = {
    "M": "#...# ##.## #.#.# #.#.# #...# #...# #...#",
    "K": "#..# #.#. ##.. ##.. ##.. #.#. #..#",
    "V": "#...# #...# #...# #...# .#.#. .#.#. ..#..",
    "O": ".##. #..# #..# #..# #..# #..# .##.",
    "P": "###. #..# #..# ###. #... #... #...",
    "4": "..#. .##. #.#. #.#. #### ..#. ..#.",
    "A": ".##. #..# #..# #### #..# #..# #..#",
    "I": "### .#. .#. .#. .#. .#. ###",
}


def large(size, extension):
    image = Image.new("RGBA", (BIG, BIG))
    draw = ImageDraw.Draw(image)
    points = [(330, 70), (330, 420), (720, 245)]
    draw.polygon(points, fill=MARK)
    draw.line(points + points[:2], fill=MARK, width=110, joint="curve")
    draw.rounded_rectangle([0, 500, BIG - 1, BIG - 1], 150, fill=BADGE)
    font = ImageFont.truetype("C:/Windows/Fonts/seguibl.ttf", 385)
    draw.text((BIG / 2, 750), extension.upper(), font=font, fill=WHITE, anchor="mm")
    return image.resize((size, size), Image.Resampling.LANCZOS)


def small(size, extension):
    image = Image.new("RGBA", (size, size))
    draw = ImageDraw.Draw(image)
    top = size - 9 if size == 16 else size - 11
    half = (top - 1) / 2
    draw.polygon([(size * 0.31, 0), (size * 0.31, top - 1), (size * 0.31 + half * 2, half)], fill=MARK)
    draw.rounded_rectangle([0, top, size - 1, size - 1], 2, fill=BADGE)
    glyphs = [LETTERS[c].split() for c in extension.upper()]
    x = (size - sum(len(g[0]) for g in glyphs) - len(glyphs) + 1) // 2
    y = top + (size - top - 7) // 2
    for glyph in glyphs:
        for row, line in enumerate(glyph):
            for column, dot in enumerate(line):
                if dot == "#":
                    image.putpixel((x + column, y + row), WHITE)
        x += len(glyph[0]) + 1
    return image


for extension in ["mp4", "mkv", "avi", "mov"]:
    images = [small(s, extension) for s in (16, 20, 24)] + [large(s, extension) for s in (32, 40, 48, 64, 128, 256)]
    images[-1].save(OUT / f"{extension}.ico", sizes=[i.size for i in images], append_images=images[:-1])

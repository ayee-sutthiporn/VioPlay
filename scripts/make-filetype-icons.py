# Draws src-tauri/icons/filetypes/*.ico: a large play mark in the type's colour with a badge naming it. Needs Pillow.
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageFont

OUT = Path(__file__).resolve().parent.parent / "src-tauri" / "icons" / "filetypes"
BIG = 1024  # drawn at this size, then scaled down
BADGE, WHITE = (28, 25, 52, 255), (255, 255, 255, 255)
COLOURS = {
    "mp4": ((139, 92, 255), (98, 60, 220)),
    "mkv": ((59, 150, 255), (35, 100, 220)),
    "avi": ((255, 160, 67), (230, 108, 40)),
    "mov": ((38, 198, 170), (15, 148, 140)),
}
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
    first, second = COLOURS[extension]
    ramp = Image.linear_gradient("L").resize((BIG, BIG))
    across = ImageChops.add(ramp, ramp.transpose(Image.Transpose.ROTATE_90).transpose(Image.Transpose.FLIP_LEFT_RIGHT), 2)
    fill = Image.composite(Image.new("RGBA", (BIG, BIG), second + (255,)), Image.new("RGBA", (BIG, BIG), first + (255,)), across)

    # the play triangle, its corners rounded by a thick joined outline
    mark = Image.new("L", (BIG, BIG), 0)
    draw = ImageDraw.Draw(mark)
    height, round_by = 880, 97
    left, right = 512 - height * 0.86 * 0.40, 512 + height * 0.86 * 0.56 - round_by
    points = [(left, 460 - height / 2 + round_by), (left, 460 + height / 2 - round_by), (right, 460)]
    draw.polygon(points, fill=255)
    draw.line(points + points[:2], fill=255, width=round_by * 2, joint="curve")
    # a clear gap around the badge
    draw.rounded_rectangle([196, 610, 1024, 1024], 190, fill=0)

    image = Image.new("RGBA", (BIG, BIG))
    image.paste(fill, (0, 0), mark)
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle([236, 650, 1008, 990], 150, fill=BADGE)
    font = ImageFont.truetype("C:/Windows/Fonts/seguibl.ttf", 245)
    draw.text((622, 818), extension.upper(), font=font, fill=WHITE, anchor="mm")
    return image.resize((size, size), Image.Resampling.LANCZOS)


def small(size, extension):
    image = Image.new("RGBA", (size, size))
    draw = ImageDraw.Draw(image)
    top = size - 9 if size == 16 else size - 11
    half = (top + 1) / 2
    draw.polygon([(size * 0.25, 0), (size * 0.25, top), (size * 0.25 + half * 2.1, half - 0.5)], fill=COLOURS[extension][0])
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


for extension in COLOURS:
    images = [small(s, extension) for s in (16, 20, 24)] + [large(s, extension) for s in (32, 40, 48, 64, 128, 256)]
    images[-1].save(OUT / f"{extension}.ico", sizes=[i.size for i in images], append_images=images[:-1])

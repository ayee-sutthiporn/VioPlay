# Draws src-tauri/icons/filetypes/*.ico: the logo's play mark over the extension. Needs Pillow.
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageFont

OUT = Path(__file__).resolve().parent.parent / "src-tauri" / "icons" / "filetypes"
BAND, PAGE, EDGE = (37, 119, 214, 255), (245, 245, 250, 255), (165, 165, 180, 255)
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


def mark(size):
    """The play triangle of logo.svg, on its own."""
    big = size * 8
    shape = Image.new("L", (big, big), 0)
    draw = ImageDraw.Draw(shape)
    points = [(big * 0.19, big * 0.11), (big * 0.19, big * 0.89), (big * 0.88, big * 0.5)]
    width = big * 0.16
    draw.polygon(points, fill=255)
    draw.line(points + points[:1], fill=255, width=int(width), joint="curve")
    for x, y in points:
        draw.ellipse([x - width / 2, y - width / 2, x + width / 2, y + width / 2], fill=255)
    ramp = Image.linear_gradient("L").resize((big, big))
    across = ImageChops.add(ramp, ramp.transpose(Image.Transpose.ROTATE_90).transpose(Image.Transpose.FLIP_LEFT_RIGHT), 2)
    colour = Image.composite(Image.new("RGBA", (big, big), (79, 140, 255, 255)), Image.new("RGBA", (big, big), (124, 92, 255, 255)), across)
    colour.putalpha(shape)
    return colour.resize((size, size), Image.Resampling.LANCZOS)


def small(size, word):
    image = Image.new("RGBA", (size, size))
    draw = ImageDraw.Draw(image)
    top = size - 9 if size == 16 else size - 11
    image.alpha_composite(mark(top), ((size - top) // 2, 0))
    draw.rectangle([0, top, size - 1, size - 1], fill=BAND)
    glyphs = [LETTERS[c].split() for c in word]
    x = (size - sum(len(g[0]) for g in glyphs) - len(glyphs) + 1) // 2
    y = top + (size - top - 7) // 2
    for glyph in glyphs:
        for row, line in enumerate(glyph):
            for column, dot in enumerate(line):
                if dot == "#":
                    image.putpixel((x + column, y + row), (255, 255, 255, 255))
        x += len(glyph[0]) + 1
    return image


def large(size, word):
    big = size * 4
    image = Image.new("RGBA", (big, big))
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle([big * 0.11, 0, big * 0.89, big * 0.98], radius=big * 0.07, fill=PAGE, outline=EDGE, width=max(4, big // 100))
    side = int(big * 0.46)
    image.alpha_composite(mark(side), ((big - side) // 2 + int(big * 0.03), int(big * 0.09)))
    draw.rounded_rectangle([0, big * 0.57, big - 1, big * 0.91], radius=big * 0.06, fill=BAND)
    font = ImageFont.truetype("C:/Windows/Fonts/arialbd.ttf", int(big * 0.31))
    draw.text((big / 2, big * 0.745), word, font=font, fill="white", anchor="mm")
    return image.resize((size, size), Image.Resampling.LANCZOS)


for extension in ["mp4", "mkv", "avi", "mov"]:
    word = extension.upper()
    images = [small(s, word) for s in (16, 20, 24)] + [large(s, word) for s in (32, 40, 48, 64, 128, 256)]
    images[-1].save(OUT / f"{extension}.ico", sizes=[i.size for i in images], append_images=images[:-1])

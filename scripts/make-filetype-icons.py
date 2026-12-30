# Draws src-tauri/icons/filetypes/*.ico: a play mark over a badge naming the type, one colour per type. The same picture is the file
# icon at every size and the corner of its thumbnail. Needs Pillow.
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

OUT = Path(__file__).resolve().parent.parent / "src-tauri" / "icons" / "filetypes"
BIG = 1024  # drawn at this size, then scaled down
WHITE = (255, 255, 255, 255)
# the play mark, then the badge under it
COLOURS = {
    "mp4": ((255, 157, 67, 255), (229, 106, 18, 255)),
    "mkv": ((255, 90, 95, 255), (217, 45, 58, 255)),
    "avi": ((62, 207, 142, 255), (20, 138, 90, 255)),
    "mov": ((167, 123, 255, 255), (122, 69, 224, 255)),
    # songs carry a note in place of the play mark
    "mp3": ((77, 163, 255, 255), (30, 111, 217, 255)),
    "flac": ((45, 212, 191, 255), (13, 135, 123, 255)),
    "m4a": ((244, 114, 182, 255), (207, 50, 132, 255)),
    "aac": ((250, 190, 36, 255), (178, 118, 0, 255)),
    "wav": ((56, 205, 232, 255), (8, 130, 160, 255)),
    "ogg": ((163, 210, 57, 255), (92, 130, 16, 255)),
    "opus": ((129, 140, 248, 255), (79, 85, 214, 255)),
    "wma": ((214, 158, 108, 255), (150, 96, 52, 255)),
}
AUDIO = ["mp3", "flac", "m4a", "aac", "wav", "ogg", "opus", "wma"]
# four letters only fit a 16 pixel badge when each is three wide
NARROW = {
    "F": "### #.. #.. ##. #.. #.. #..",
    "L": "#.. #.. #.. #.. #.. #.. ###",
    "A": ".#. #.# #.# ### #.# #.# #.#",
    "C": ".## #.. #.. #.. #.. #.. .##",
    "O": ".#. #.# #.# #.# #.# #.# .#.",
    "P": "##. #.# #.# ##. #.. #.. #..",
    "U": "#.# #.# #.# #.# #.# #.# ###",
    "S": ".## #.. #.. .#. ..# ..# ##.",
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
    "3": "###. ...# ...# .##. ...# ...# ###.",
    "C": ".### #... #... #... #... #... .###",
    "W": "#...# #...# #...# #.#.# #.#.# ##.## #...#",
    "G": ".### #... #... #.## #..# #..# .###",
}


def large(size, extension):
    mark, badge = COLOURS[extension]
    image = Image.new("RGBA", (BIG, BIG))
    draw = ImageDraw.Draw(image)
    if extension in AUDIO:  # two joined notes
        draw.polygon([(390, 90), (760, 20), (760, 130), (390, 200)], fill=mark)
        for x, y in ((390, 100), (700, 40)):
            draw.rectangle([x, y, x + 60, y + 300], fill=mark)
        for x, y in ((250, 320), (560, 260)):
            draw.ellipse([x, y, x + 200, y + 150], fill=mark)
    else:
        points = [(330, 70), (330, 420), (720, 245)]
        draw.polygon(points, fill=mark)
        draw.line(points + points[:2], fill=mark, width=110, joint="curve")
    draw.rounded_rectangle([0, 500, BIG - 1, BIG - 1], 150, fill=badge)
    font, points_size = None, 385
    while font is None or draw.textlength(extension.upper(), font=font) > BIG - 70:  # the widest names are set smaller
        font, points_size = ImageFont.truetype("C:/Windows/Fonts/seguibl.ttf", points_size), points_size - 10
    draw.text((BIG / 2, 750), extension.upper(), font=font, fill=WHITE, anchor="mm")
    return image.resize((size, size), Image.Resampling.LANCZOS)


def small(size, extension):
    mark, badge = COLOURS[extension]
    image = Image.new("RGBA", (size, size))
    draw = ImageDraw.Draw(image)
    top = size - 9 if size == 16 else size - 11
    half = (top - 1) / 2
    if extension in AUDIO:
        left, right, head = size // 4, size * 3 // 4, max(1, top // 4)
        draw.rectangle([left + head, 0, right, 1], fill=mark)
        for x in (left + head, right):
            draw.line([(x, 0), (x, top - 2)], fill=mark)
        for x in (left + head, right):
            draw.rectangle([x - head, top - 2 - head, x - 1, top - 2], fill=mark)
    else:
        draw.polygon([(size * 0.31, 0), (size * 0.31, top - 1), (size * 0.31 + half * 2, half)], fill=mark)
    draw.rounded_rectangle([0, top, size - 1, size - 1], 2, fill=badge)
    font = NARROW if len(extension) > 3 else LETTERS
    glyphs = [font[c].split() for c in extension.upper()]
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

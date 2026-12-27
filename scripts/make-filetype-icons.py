# Draws src-tauri/icons/filetypes/*.ico: a play mark in the type's colour, from 32 pixels up with a badge naming it. Needs Pillow.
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


# Explorer's lists show 16 to 24 pixels: no room for a name that looks good, so the play mark alone fills the icon
def small(size, extension):
    image = Image.new("RGBA", (256, 256))
    draw = ImageDraw.Draw(image)
    points = [(62, 40), (62, 216), (214, 128)]
    draw.polygon(points, fill=COLOURS[extension][0])
    draw.line(points + points[:2], fill=COLOURS[extension][0], width=52, joint="curve")
    return image.resize((size, size), Image.Resampling.LANCZOS)


# The corner of a thumbnail: Explorer draws it at about 32 pixels, so the name takes half of it
def badge(size, extension):
    first, second = COLOURS[extension]
    image = Image.new("RGBA", (BIG, BIG))
    draw = ImageDraw.Draw(image)
    points = [(330, 70), (330, 420), (720, 245)]
    draw.polygon(points, fill=first)
    draw.line(points + points[:2], fill=first, width=110, joint="curve")
    draw.rounded_rectangle([0, 500, BIG - 1, BIG - 1], 150, fill=second)
    font = ImageFont.truetype("C:/Windows/Fonts/seguibl.ttf", 385)
    draw.text((BIG / 2, 750), extension.upper(), font=font, fill=WHITE, anchor="mm")
    return image.resize((size, size), Image.Resampling.LANCZOS)


for extension in COLOURS:
    badges = [badge(s, extension) for s in (16, 20, 24, 32, 40, 48, 64, 128, 256)]
    badges[-1].save(OUT / f"{extension}-badge.ico", sizes=[i.size for i in badges], append_images=badges[:-1])
    images = [small(s, extension) for s in (16, 20, 24)] + [large(s, extension) for s in (32, 40, 48, 64, 128, 256)]
    images[-1].save(OUT / f"{extension}.ico", sizes=[i.size for i in images], append_images=images[:-1])

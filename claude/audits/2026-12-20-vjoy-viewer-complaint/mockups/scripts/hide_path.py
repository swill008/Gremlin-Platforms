import sys

from PIL import Image, ImageDraw, ImageFont

p = sys.argv[1]
im = Image.open(p).convert("RGB")
d = ImageDraw.Draw(im)
bg = im.getpixel((1000, 999))
d.rectangle((210, 988, 900, 1010), fill=bg)
f = ImageFont.truetype(r"C:\Windows\Fonts\segoeui.ttf", 15)
d.text(
    (215, 999),
    "Saved the profile to C:\\Users\\<user>\\Gremlin Platforms\\profiles\\New test 122026.xml",
    font=f,
    fill=(200, 200, 200),
    anchor="lm",
)
im.save(p)

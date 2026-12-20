import sys

from PIL import Image, ImageDraw, ImageFont

src, out = sys.argv[1], sys.argv[2]
im = Image.open(src).convert("RGB")
d = ImageDraw.Draw(im)
bg = im.getpixel((1300, 375))  # inside the action's name field, right of the text
# The action's name field: "Change Mode" becomes the user's name "Boost".
d.rectangle((745, 364, 900, 388), fill=bg)
font = ImageFont.truetype(r"C:\Windows\Fonts\segoeui.ttf", 17)
fg = im.getpixel((760, 376))
d.text((748, 376), "Boost", font=font, fill=(225, 225, 225), anchor="lm")
im.save(out)

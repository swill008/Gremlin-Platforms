from PIL import Image
s=Image.open("setup.png")
s.crop((1900,90,1995,130)).resize((380,160),Image.NEAREST).save("z3.png")
print([s.getpixel((x,110)) for x in range(1905,1925)])
print([s.getpixel((1940,y)) for y in range(90,130)])
s.crop((1925,30,2000,58)).resize((300,112)).save("z4.png")
print(s.getpixel((100,1237)), s.getpixel((100,300)), s.getpixel((100,100)))

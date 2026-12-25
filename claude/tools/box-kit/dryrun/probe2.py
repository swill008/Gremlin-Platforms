from PIL import Image
a=Image.open("arr.png")
bg=(9,9,11)
print([ (y,a.getpixel((1600,y))) for y in range(50,1178) if a.getpixel((1600,y))!=bg][:30])
print([ (y,a.getpixel((350,y))) for y in range(350,700) if a.getpixel((350,y))!=bg][:30])

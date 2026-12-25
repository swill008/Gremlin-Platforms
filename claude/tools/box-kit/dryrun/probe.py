from PIL import Image
R="/srv/ai/z/projects/program-plugins/review"
a=Image.open(f"{R}/leaders/real-menu-arrange.png").convert("RGB")
a.save("arr.png")
print("bg",a.getpixel((800,800)),"menubar",a.getpixel((600,16)),"hl",a.getpixel((220,8)),"status",a.getpixel((600,1190)))
print([ (y,a.getpixel((300,y))) for y in range(50,1178) if a.getpixel((300,y))!=a.getpixel((800,800)) ][:40])
print([ (x,a.getpixel((x,800))) for x in range(262,1700) if a.getpixel((x,800))!=a.getpixel((800,800)) ][:40])
s=Image.open("setup.png")
print("setup menubar",s.getpixel((600,44)),"status",s.getpixel((900,1279)),s.getpixel((50,1270)))

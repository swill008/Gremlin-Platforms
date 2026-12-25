from PIL import Image
mp=Image.open("/srv/ai/z/projects/program-plugins/review/layout/map-central-initial.png").convert("RGB")
def span(cy,x0,x1):
    cols=[x for x in range(x0,x1) if sum(1 for y in range(cy-15,cy+16) if sum(mp.getpixel((x,y)))>60)>14]
    return min(cols),max(cols)+1
a,b=span(449,40,139); print("ctrl",a,b)
col=a+15
ys=[y for y in range(420,480) if sum(mp.getpixel((col,y)))>60]; print(min(ys),max(ys))
rows=[y for y in range(420,480) if sum(mp.getpixel((470,y)))>60]; cy=(min(rows)+max(rows))//2
a2,b2=span(cy,400,570); print("map",a2,b2,cy, min(rows),max(rows))
c=mp.crop((a-4,min(ys)-4,b+8,max(ys)+5)).resize(((b-a+12)*4,(max(ys)-min(ys)+9)*4),Image.NEAREST); c.save("ch1.png")
m=mp.crop((a2-4,min(rows)-4,b2+4,max(rows)+5)); m.resize((m.width*4,m.height*4),Image.NEAREST).save("ch2.png")
print([mp.getpixel((a+15,y)) for y in range(min(ys),min(ys)+6)])

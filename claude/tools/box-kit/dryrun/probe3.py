from PIL import Image
a=Image.open("arr.png")
a.crop((250,330,300,480)).resize((200,600),Image.NEAREST).save("z1.png")
a.crop((200,0,420,60)).resize((660,180)).save("z2.png")

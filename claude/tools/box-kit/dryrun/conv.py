from PIL import Image
R="/srv/ai/z/projects/program-plugins/review"
for s,n in [("layout/setup-panel-and-map.webp","setup.png"),("leaders/map-now.webp","mapnow.png")]:
    im=Image.open(f"{R}/{s}"); print(n,im.size); im.convert("RGB").save(n)
for s in ["layout/map-central-initial.png","gates/LG1-gates-apart.png","leaders/real-row-menu.png","leaders/real-menu-arrange.png","gates/LG4-menu-sliver.png"]:
    print(s,Image.open(f"{R}/{s}").size)

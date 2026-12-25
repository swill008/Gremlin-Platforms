s=open("dryrun.py").read()
s=s.replace('''            d.text((x, y), "·  " + why, fill=(190, 190, 195), font=font(14), anchor="lm")''','''            d.text((x, y), "·", fill=(190, 190, 195), font=font(14), anchor="lm")
            x += 14
            for i, part in enumerate(why.split(" → ")):
                if i:
                    d.text((x, y), "→", fill=(190, 190, 195), font=sym(13), anchor="lm"); x += 26
                d.text((x, y), part, fill=(190, 190, 195), font=font(14), anchor="lm")
                x += int(font(14).getlength(part)) + 2''')
open("dryrun.py","w").write(s)

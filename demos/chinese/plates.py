"""Cut six transparent animation planes per scroll and proof them at menu size.
Run with Python + Pillow in demos/chinese. Neither is needed at runtime.
"""
from math import sin, cos, pi, exp
from random import Random
from PIL import Image, ImageDraw, ImageFilter, ImageOps

rng = Random(81)
r = rng.uniform
S = 2.5
W, H = 1600, 1000


def sheet():
    global d
    layers.append(Image.new('RGBA', (W, H)))
    d = ImageDraw.Draw(layers[-1])


def pts(a):
    return [(round(S*x), round(S*y)) for x, y in a]


def line(a, c, w=1):
    d.line(pts(a), fill=c, width=max(1, round(w*S)), joint='curve')


def poly(a, c, edge=None):
    d.polygon(pts(a), c, edge, width=3)


def oval(x, y, a, b, c, edge=None, w=1):
    d.ellipse(pts([(x-a, y-b), (x+a, y+b)]), c, edge, round(w*S))


def mix(a, b, t):
    return tuple(round(x+(y-x)*t) for x, y in zip(a, b))


def sky(a, b):
    layers.clear()
    sheet()
    for y in range(H):
        d.line([(0, y), (W, y)], mix(a, b, y/H))


def proof(work, name, light):
    atlas = Image.new('RGBA', (W, H*6))
    im = layers[0].copy()
    for i, plate in enumerate(layers):
        atlas.paste(plate, (0, i*H))
        im.alpha_composite(plate)
    atlas.save('src/'+work+'.png')
    if work == 'ink':
        shore = round(S*287)
        mirror = ImageOps.flip(im.crop((0, 2*shore-H, W, shore)))
        mirror = Image.blend(mirror, Image.new('RGBA', mirror.size, '#f1e9d1'), .52)
        for y in range(H-shore):
            im.paste(mirror.crop((0, y, W, y+1)), (int(y*r(-.03, .03)), shore+y))
        im.alpha_composite(layers[4])
    else:
        bloom = layers[light].filter(ImageFilter.GaussianBlur(25))
        im.alpha_composite(bloom)
        im.alpha_composite(layers[light])
    im.convert('RGB').resize((640, 400), Image.Resampling.LANCZOS).save('thumbs/thumb-'+name+'.png')


layers = []
sky((223, 214, 189), (255, 252, 231))
oval(433, 103, 34, 34, '#da6844')
ink = '#1b2c29'


def pine(x, y, size):
    def branch(x, y, angle, n, length):
        for i in range(4):
            a = angle+r(-.32, .32)
            u, v = x+length*cos(a)/4, y-length*sin(a)/4
            line([(x, y), (u, v)], ink, length*(6-i)*.021)
            x, y = u, v
            if n and i in (1, 3):
                branch(x, y, angle+(1 if i == 1 else -1)*r(.3, .94), n-1, length*.68)
        if not n:
            for _ in range(48):
                dx = r(-1, 1)*length
                line([(x, y), (x+dx, y-r(.05, .5)*length)], ink, .64)
    branch(x, y, 1.21, 4, size)


for j, hills in enumerate([
        [(40, 115, 92), (126, 78, 55), (216, 26, 78), (299, 55, 36), (364, 135, 64), (586, 75, 86)],
        [(42, 61, 64), (144, 134, 73), (281, 115, 41), (380, 202, 46), (524, 152, 54), (622, 102, 75)],
        [(17, 175, 95), (118, 247, 70), (622, 211, 62)]]):
    sheet()
    for x, top, width in hills:
        shade = [(138, 150, 143), (75, 102, 101), (31, 52, 51)][j]
        drift = 0
        for k in range(round((288-top)*S)):
            y = top+k/S
            t = (y-top)/(288-top)
            drift += r(-.86, .86)
            a = width*(.18+.84*t**.67)+4*sin(t*27)+r(-2, 2)
            left = x-a+drift
            for i in range(22):
                u = i/22
                color = mix(shade, (245, 242, 221), min(1, .14*u+.69*t*t+r(0, .09)+.07*sin(i*9+t*6)))
                line([(left+2*a*u, y), (left+2*a*(u+1/22)+r(0, 2), y)], color, .4)
            if k%9 == 0:
                oval(left, y, r(1, 5), r(.6, 2), shade)
        for _ in range(135):
            u, y = x+r(-.25, .25)*width, r(top, 275)
            line([(u, y), (u+r(-5, 5), min(286, y+r(1, 24)))], shade, .4)
    if j == 2:
        pine(92, 265, 56)
        pine(50, 228, 38)
        pine(589, 261, 24)
sheet()
poly([(395, 312), (450, 313), (437, 318), (406, 317)], ink)
line([(416, 310), (423, 299), (433, 313)], ink, 3)
oval(423, 298, 2, 3, ink)
poly([(414, 298), (423, 293), (430, 298)], ink)
line([(417, 304), (390, 320)], ink)
sheet()
red = '#bb2b1c'
# Two intaglio seals, mountain above water (山水).
for y in (42, 81):
    d.rounded_rectangle(pts([(550, y), (584, y+34)]), 9, red)
    d.rounded_rectangle(pts([(552, y+2), (582, y+32)]), 8, outline='#ffdfac', width=3)
for a in [[(557, 52), (557, 69), (577, 69), (577, 52)], [(567, 48), (567, 69)],
          [(566, 87), (569, 95), (565, 102), (567, 109)], [(558, 88), (562, 97), (557, 107)],
          [(578, 88), (573, 97), (578, 107)]]:
    line(a, '#ffdfac', 2.6)
proof('ink', 'shanshui', 5)

sky((8, 10, 18), (112, 37, 16))
sheet()
for side in [0, 1]:
    outline = [(42, 335), (24, 192), (58, 86), (131, 41), (170, 60), (204, 192), (164, 354), (89, 367)]
    poly([(640-x if side else x, y) for x, y in outline], '#976848', '#d9a365')
for i in range(7500):
    x = r(59, 159)
    oval(rng.choice([x, 640-x]), r(92, 340), r(.3, 1.4), .45, rng.choice(['#bd8a56', '#745339']))
sheet()
for x in (83, 159, 481, 557):
    for y in range(92, 330, 51):
        u, v = x, y
        for k in range(9):
            a, b = u+r(-7, 7), v+r(3, 8)
            line([(u, v), (a, b)], '#ffaf41', 1.1)
            if k%3==0:
                line([(u, v), (u+r(-23, 23), v+r(-14, 14))], '#ed7536', .7)
            u, v = a, b
sheet()
metal, gold, dark = '#236558', '#e4b060', '#11282b'
for x in [320, 217, 423]:
    poly([(x-25, 250), (x+25, 250), (x+14, 362), (x-17, 362)], metal, gold)
    for k in range(6):
        line([(x-16, 305+k*7), (x+14, 305+k*7)], dark, 3)
for x in (215, 425):
    d.rounded_rectangle(pts([(x-28, 27), (x+28, 139)]), 42, outline=gold, width=45)
    d.rounded_rectangle(pts([(x-26, 29), (x+26, 137)]), 38, outline=metal, width=33)
d.pieslice(pts([(173, 60), (467, 304)]), 0, 180, metal, dark, 10)
poly([(174, 113), (466, 113), (466, 181), (174, 181)], metal)
for i in range(16000):
    x, y = r(-145,145), r(114, 302)
    if y < 181 or (x/146)**2+((y-182)/122)**2 < .99:
        oval(x+320, y, r(.2, 2), r(.3, 1), rng.choice(['#326b57', '#469077', '#143632', '#374c39']))
oval(320, 111, 157, 25, dark, gold, 6)
oval(320, 108, 149, 16, '#160e0d', metal, 5)
sheet()
# Mirrored taotie mask on a leiwen spiral ground.
for sign in (-1, 1):
    def relief(a, w=2):
        b = [(320+x*sign, y) for x, y in a]
        line(b, dark, w+3)
        line(b, gold, w)
    for i in range(6):
        for y in (145, 244):
            relief([(i*23+x, y+dy) for x, dy in [(1,19),(1,1),(21,1),(21,18),(7,18),(7,7),(15,7),(15,12)]], 1.5)
    relief([(5,248),(5,176),(29,194),(71,170),(119,171),(137,189),(105,197),(83,186),(95,179)], 5)
    relief([(19,207),(42,195),(76,195),(109,216),(129,209),(129,225),(110,237),(64,235),(20,220),(20,236),(44,244)], 4)
    x = 320+sign*59
    oval(x,213,22,19,dark,gold,3)
    oval(x,213,12,12,gold)
    oval(x,213,7,8,dark)
    oval(x-2,210,2,2,'#ffffab')
    relief([(10,286),(61,278),(91,270)], 3)
sheet()
# Sun, tree, mountain, person: incised pictographs on either scapula.
for x in (121, 519):
    oval(x,110,17,17,None,'#ffda87',3)
    oval(x,110,3,3,'#ffda87')
    for a in [[(0,143),(0,191)], [(-14,160),(0,151),(14,160)], [(-15,188),(0,172),(15,188)],
              [(-16,212),(-16,241),(16,241),(16,212)],[(0,200),(0,241)],[(5,264),(-3,284),(-16,300)], [(-3,284),(15,300)]]:
        line([(x+u,y) for u,y in a], '#ffda87', 3)
proof('bronze', 'oracle', 5)

sky((29, 33, 73), (251, 130, 82))
oval(529, 85, 32, 32, '#ffdc96')
for _ in range(400):
    x, y = r(0,640), r(0,200)
    oval(x,y,.49,.49,'#ffd294')
sheet()
lacquer, shade, edge = '#bc291a', '#591627', '#efb556'
for x in (155, 320, 485):
    for i in range(-26, 27):
        line([(x+i, 252), (x+i, 400)], mix((87,16,32),(225,46,20),exp(-((i+8)/14)**2)),1.3)
    for y in (261,274,285,370):
        line([(x-27,y),(x+27,y)],edge,3)
sheet()
for x in (155,320,485):
    poly([(x-46,216),(x+46,216),(x+46,240),(x+27,266),(x-27,266),(x-46,240)],lacquer,edge)
    for y in (222,229,242,253):
        a=45-max(0,y-237)*.8
        line([(x-a,y),(x+a,y)],shade,3)
    oval(x,239,14,14,shade,edge,2)
    oval(x,239,7,7,edge)
sheet()
for x in (155,320,485):
    for i in range(3):
        a=45+i*16
        y=221-i*25
        for sign in (-1,1):
            poly([(x+sign*u,y+v) for u,v in [(0,0),(27,0),(a,-16),(a,-35),(a-16,-35),(a-16,-24),(0,-19)]],lacquer,edge)
            line([(x,y-9),(x+sign*(a-8),y-20)],shade,3)
        poly([(x-17,y),(x+17,y),(x+21,y-23),(x-21,y-23)],shade,edge)
        line([(x-12,y-11),(x+12,y-11)],edge,3)
sheet()
# Parallel cylindrical tile runs fan out from the ridge to the swept lip.
for y, span, h in [(160,300,67),(83,184,58)]:
    def eave(t,b):
        return (320+span*t*(.42+.58*b),y-h*(1-b)-43*abs(t)**4*b-11*t*t)
    lip=[eave(i/100,1) for i in range(-100,101)]
    poly([eave(-1,0),eave(1,0)]+lip[::-1],'#123241')
    line(lip,shade,17)
    line(lip,edge,4)
    for i in range(-47,48):
        t=i/47
        line([eave(t,0),eave(t,1)],'#447c7a',4)
        line([eave(t,0),eave(t,1)],'#73aba0',1)
        x,v=eave(t,1)
        oval(x,v,3,3,shade,edge,.8)
    line([eave(i/50,0) for i in range(-50,51)],edge,5)
    for sign in (-1,1):
        x,v=eave(sign,1)
        line([(x-sign*25,v+16),(x,v),(x+sign*8,v-20)],edge,4)
sheet()
for x in (95,545):
    line([(x,128),(x,202)],edge,1.6)
    oval(x,228,25,35,'#ff4516',edge,2)
    for a in (7,14,21):
        oval(x,228,a,34,None,'#ffb938',1)
    oval(x,228,9,28,'#ffe783')
    for y in (196,260):
        line([(x-12,y),(x+12,y)],edge,6)
    for i in range(-4,5):
        line([(x+i,264),(x+i*1.5,297-abs(i))],lacquer)
proof('timber','dougong',5)

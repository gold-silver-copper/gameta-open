"""Run with Pillow to re-engrave the relief maps (RGB pigment, A height).
All dimensions in an 800 x 500 design space; no fonts or external artwork.
"""
from math import cos, sin, pi, tau
from pathlib import Path
from random import Random
from PIL import Image, ImageDraw, ImageFilter, ImageChops

ROOT = Path(__file__).parent
S = 3
rng = Random(1792)


def points(path):
    return [(round(S*x), round(S*y)) for x, y in path]


def poly(path, colour):
    d.polygon(points(path), colour)


def line(path, colour, width=1):
    d.line(points(path), colour, max(1, round(S*width)), joint='curve')


def disk(x, y, r, colour, ry=None):
    ry = ry or r
    d.ellipse(points([(x-r,y-ry),(x+r,y+ry)]), colour)


def radial(x, y, r, a):
    return x+r*cos(a), y+r*sin(a)


def wedge(x,y,r,a,colour):
    # Broad triangular stylus head and trailing stem.
    poly([radial(x,y,r*f,a+b) for f,b in
          [(.22,-1.8),(.29,-.21),(1,0),(.29,.21),(.22,1.8),(0,0)]],colour)


cut = (26,22,22,40)
stone = (68,65,64,119)
ridge = (92,85,78,170)
edge = (139,115,80,199)
sun = (241,177,66,220)


def stele():
    disk(400,115,111,stone,104)
    poly([(289,115),(511,115),(533,478),(527,489),(275,489),(268,481)],stone)
    for i in range(5):
        x = 304+39*i
        line([(x-3,174),(x-3,475)],cut,1.2)
        for j in range(25):
            y = 177+j*12
            line([(x-3,y-2),(x+36,y-2)],cut,.65)
            for k in range(3):
                u=x+k*12+rng.uniform(-.5,.5)
                # Combinations of horizontal, vertical and oblique impressions.
                for a,b,n,z in rng.choice([
                    [(1,2,9,0),(1,6,9,0),(5,0,9,2)],
                    [(1,1,9,2),(5,1,9,2),(9,1,9,2)],
                    [(1,1,7,1),(1,8,7,-1),(7,1,8,2)],
                    [(1,4,9,0),(5,0,9,2),(2,1,9,1),(2,7,9,-1)],
                    [(1,1,9,0),(1,4,5,0),(1,7,5,0),(8,3,6,2)] ]):
                    wedge(u+a,y+b,n,z*pi/4,cut)
    for y in [164,168,172,477]:
        line([(296,y),(504,y)],ridge,2)
    # Solar disk, four cardinal points and undulating intervening rays.
    for i in range(32):
        a = i*tau/32
        line([radial(433,69,r,a+.017*sin(.65*r)) for r in range(20,52-i%4*3)],sun,1.1)
    disk(433,69,29,sun)
    disk(433,69,26,cut)
    disk(433,69,25,ridge)
    # Throne, seated Shamash, standing Hammurabi. Profiles face the rod and ring.
    poly([(427,115),(474,115),(474,160),(427,160)],ridge)
    for i in range(6):
        line([(432+7*i,120),(432+7*i,155)],cut,3)
    poly([(431,77),(448,76),(461,116),(423,118),(413,153),(391,153),(402,146),(404,109),(427,100)],edge)
    poly([(338,87),(351,81),(366,86),(374,150),(384,159),(321,159)],ridge)
    for i in range(7):
        line([(342+i*3,99),(325+i*8,154)],cut,1.25)
        line([(406+i*2,117),(404+i*1.6,146)],cut,.9)
    for x,y,m in [(353,70,1),(433,64,-1)]:
        disk(x,y,12,edge,14)
        poly([(x+9*m,y-3),(x+16*m,y+4),(x+10*m,y+4)],edge)
        disk(x+7*m,y-1,1.6,cut)
        poly([(x-9*m,y+2),(x+11*m,y+6),(x+14*m,y+21),(x+2*m,y+19)],cut)
        for i in range(4):
            line([(x+m*i,y+6+3*i),(x+m*11,y+9+3*i)],ridge,1.2)
        disk(x,y-10,14,cut,6)
        line([(x-13,y-9),(x+13,y-9)],edge,2)
    for i in range(3):
        y = 53-i*5
        poly([(418+i*2,y-7),(433,y-2),(448-i*2,y-7),(442,y),(424,y)],sun)
    for path in [[(343,92),(365,108),(380,77)],[(438,87),(423,99),(397,88)]]:
        line(path,cut,11)
        line(path,edge,7)
    disk(398,96,8,sun)
    disk(398,96,6,cut)
    line([(395,70),(395,114)],sun,2)


lapis=(22,73,164,103)
gold=(242,173,63,169)
cream=(255,231,164,207)
teal=(34,193,191,175)
ink=(14,39,73,87)


def rosette(x,y,r):
    disk(x,y,r,gold)
    disk(x,y,r*.92,ink)
    for i in range(16):
        a=i*tau/16
        poly([radial(x,y,r*f,a+b) for f,b in [(.23,0),(.62,-.16),(.91,0),(.62,.16)]],cream)
    disk(x,y,r*.27,teal)
    disk(x,y,r*.16,gold)


def beast(x,y,m,dragon):
    def path(coords):
        return [(x+m*u,y+v) for u,v in coords]
    skin = teal if dragon else gold
    tail=path([(-28,0),(-44,-7),(-49,-19),(-44,-23),(-41,-20)])
    line(tail,skin,3)
    for root,step in [(-27,-11),(-14,14),(14,-10),(23,14)]:
        leg=path([(root,4),(root+step*.65,14),(root+step,27),(root+step+7,27)])
        line(leg,ink,9)
        line(leg,cream,6)
        line(leg,skin,3)
    disk(x-4*m,y,31,skin,10)
    for i in range(7):
        for j in range(2):
            disk(x+m*(i*6-23+3*j),y-3+j*5,2,cream,1)
    if dragon:
        line(path([(18,2),(27,-8),(26,-24),(36,-28)]),cream,12)
        line(path([(18,2),(27,-8),(26,-24),(36,-28)]),teal,7)
        poly(path([(32,-31),(24,-42),(38,-30)]),gold)
        line(path([(47,-26),(53,-22),(58,-25)]),gold,1.5)
    else:
        disk(x+21*m,y-5,14,cream,16)
        for i in range(5):
            line(path([(13,-12+i*4),(21,-7+i*4),(28,-11+i*4)]),gold,2)
    h=-28 if dragon else -13
    disk(x+34*m,y+h,10,skin,8)
    disk(x+29*m,y+h-6,4,skin)
    disk(x+41*m,y+h+3,8,cream,5)
    disk(x+37*m,y+h-2,1.8,ink)
    line(path([(39,h+3),(48,h+3)]),ink,2)


def ishtar():
    for a,b,top in [(0,800,145),(250,550,77),(100,290,32),(510,700,32)]:
        poly([(a,top),(b,top),(b,446),(a,446)],lapis)
        for x in range(a,b-28,38):
            poly([(x,top),(x,top-17),(x+21,top-17),(x+21,top)],lapis)
            line([(x,top-16),(x+21,top-16)],gold,3)
        for y in [top+4,top+10,top+44,top+48,412,423]:
            line([(a,y),(b,y)],gold,4)
        for x in range(a+19,b,38):
            rosette(x,top+27,15)
        for x in [a+5,b-5]:
            line([(x,top+48),(x,412)],teal,6)
            line([(x,top+48),(x,412)],cream,2)
    for x in [47,195,605,753]:
        for i,y in enumerate([132,214,296,378]):
            if y>203 or 100<x<700:
                beast(x,y,1 if x<400 else -1,i%2==0)
                line([(x-53,y+32),(x+53,y+32)],gold,3)
    for r,c in [(105,gold),(99,teal),(95,ink),(77,gold),(72,(0,0,0,0))]:
        disk(400,250,r,c)
        poly([(400-r,250),(400+r,250),(400+r,449),(400-r,449)],c)
    for i in range(13):
        rosette(*radial(400,250,86,pi+i*pi/12),8)
    for x in [314,486]:
        for y in range(272,440,23):
            rosette(x,y,8)
    # Mortar crosses relief as well as field. Multiply to keep apertures empty.
    mortar=Image.new('RGBA',im.size,(255,)*4)
    md=ImageDraw.Draw(mortar)
    for j in range(34):
        y=j*14
        md.line(points([(0,y),(800,y)]),(140,)*4,3)
        for x in range(16*(j%2),800,32):
            md.line(points([(x,y),(x,y+14)]),(155,)*4,2)
    im.paste(ImageChops.multiply(im,mortar))


clay=(205,125,73,145)
slip=(241,167,99,180)
scribe=(96,46,32,53)


def mulapin():
    for r,c in [(215,scribe),(212,clay),(208,slip),(205,scribe),(202,clay)]:
        disk(400,250,r,c)
    for i in range(60):
        a=tau*i/60
        wedge(*radial(400,250,198,a),17 if i%5==0 else 11,a+pi,scribe)
    for i in range(12):
        a=i*tau/12
        line([radial(400,250,r,a) for r in (25,179)],scribe,2)
        for r in (50,100,150):
            x,y=radial(400,250,r,a+pi/12)
            for k in range(4):
                wedge(*radial(x,y,9,k*pi/4),18,k*pi/4+pi,scribe)
            for k in range(1+i%4):
                wedge(x-6+k*4,y+12,8,pi/2,scribe)
    for r in [25,75,125,179]:
        for z,c in [(3,slip),(0,scribe),(-3,slip)]:
            d.ellipse(points([(400-r-z,250-r-z),(400+r+z,250+r+z)]),outline=c,width=S*2)
    for i in range(8):
        a=tau*i/8
        poly([radial(400,250,r,a+b) for r,b in [(22,0),(6,.39),(0,0),(6,-.39)]],scribe)


for fn in (stele,ishtar,mulapin):
    im=Image.new('RGBA',(800*S,500*S))
    d=ImageDraw.Draw(im)
    fn()
    im.putalpha(im.getchannel('A').filter(ImageFilter.GaussianBlur(1.15)))
    im.save(ROOT/'relief'/f'{fn.__name__}.png')


def thumbnail(name):
    # A diffuse preview under a high, raking sun. Render the same height field.
    art = Image.open(ROOT/'relief'/f'{name}.png')
    sky = Image.new('RGB',art.size)
    pen = ImageDraw.Draw(sky)
    for y in range(500*S):
        t=y/(500*S)
        colours={'stele':((11,13,19),(78,38,17)),
                 'ishtar':((30,93,173),(255,192,103)),
                 'mulapin':((4,9,31),(109,53,50))}
        high,low=colours[name]
        pen.line([(0,y),(800*S,y)],tuple(int(a+(b-a)*t*t) for a,b in zip(high,low)))
    if name=='mulapin':
        for i in range(2300):
            x,y=rng.randrange(800*S),rng.randrange(450*S)
            pen.ellipse([(x,y),(x+i%6,y+i%6)],rng.choice(['#efc099','#a8b8df','#ffffff']))
        for j in range(2):
            pen.polygon(points([(x,398+38*j+19*sin(x/60+j)+6*cos(x/21)) for x in range(801)]+[(800,500),(0,500)]),['#311d2c','#161324'][j])
    if name=='ishtar':
        for y in range(392,500):
            pen.line(points([(0,y),(800,y)]),(198,137,82),S)
        for x in range(-400,1300,80):
            pen.line(points([(400,375),(x,500)]),(119,70,48),2*S)
    if name=='stele':
        for x in (117,683):
            light=Image.new('RGB',sky.size)
            brush=ImageDraw.Draw(light)
            brush.ellipse(points([(x-16,232),(x+16,296)]),(255,134,40))
            for blur in [10,40,85]:
                sky=ImageChops.add(sky,light.filter(ImageFilter.GaussianBlur(blur)))
            pen=ImageDraw.Draw(sky)
            pen.polygon(points([(x-14,282),(x-9,259),(x+2,269),(x+5,222),(x+16,270),(x+12,286)]),"#fff1ad")
            pen.polygon(points([(x-33,284),(x+33,284),(x+6,312),(x+4,500),(x-4,500),(x-6,312)]),'#1a1317')
        for i in range(800):
            x,y=rng.randrange(800*S),rng.randrange(500*S)
            pen.ellipse([(x,y),(x+i%4,y+i%4)],rng.choice(['#be6125','#fcbe58']))
    h=art.getchannel('A')
    shade=h.filter(ImageFilter.EMBOSS).convert('RGB')
    lit=ImageChops.add(art.convert('RGB'),shade,1,-117)
    sky.paste(lit,(0,0),h.point(lambda a:min(255,a*10)))
    sky.resize((640,400),Image.Resampling.LANCZOS).save(ROOT/'thumbs'/f'thumb-{name}.png')


for name in ('stele','ishtar','mulapin'):
    thumbnail(name)

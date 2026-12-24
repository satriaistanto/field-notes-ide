from pathlib import Path
import cairo as ca, numpy as np, random, math
from math import sin,cos,pi,exp
from PIL import Image,ImageDraw,ImageFont
D=Path('rendered-prints');D.mkdir(exist_ok=False)
W,H=2880,1800
R=random.Random(178); U=R.uniform; rng=np.random.default_rng(1357)
ink='263d34'; red='c45131'; paper='f4efdb'; sage='d7ddc9'
def col(h,a=1):c.set_source_rgba(*(v/255 for v in bytes.fromhex(h)),a)
def begin(bg):
 global c,s
 s=ca.ImageSurface(ca.FORMAT_RGB24,W,H); c=ca.Context(s);c.scale(2,2);col(bg);c.paint();c.set_line_join(ca.LINE_JOIN_ROUND);c.set_line_cap(ca.LINE_CAP_ROUND)
def line(pts,h=ink,w=1,a=1,fill=False):
 c.new_path();c.move_to(*pts[0]);
 for p in pts[1:]:c.line_to(*p)
 col(h,a);c.set_line_width(w)
 if fill:c.close_path();c.fill()
 else:c.stroke()
def dot(x,y,r,h=red,a=1):
 c.new_path();c.arc(x,y,r,0,2*pi);col(h,a);c.fill()
def oval(x,y,rx,ry,angle,h,w=1,a=1):
 c.save();c.translate(x,y);c.rotate(angle);c.scale(rx,ry);c.new_path();c.arc(0,0,1,0,pi*2);c.restore();col(h,a);c.set_line_width(w);c.stroke()
def finish(name,noise=3.2):
 s.flush();im=Image.frombuffer('RGB',(W,H),s.get_data(),'raw','BGRX',0,1);v=np.asarray(im).astype('int16');n=rng.normal(0,noise,(H,W)).astype('float32')
 for f,amp in [(3,1.4),(12,.9),(70,1.1)]:n+=np.asarray(Image.fromarray(rng.normal(0,amp,(H//f,W//f)).astype('float32')).resize((W,H),Image.Resampling.BILINEAR))
 v+=np.rint(n).astype('int16')[:,:,None];im=Image.fromarray(v.clip(0,255).astype('uint8')); im.save(D/(name+'.png'),compress_level=3)
 print(name,im.size,flush=True)
def birds(x,y):
 for dx,dy,z in [(0,0,1),(38,-17,.65),(59,2,.46),(-26,17,.52),(-44,-9,.72)]:
  c.save();c.translate(x+dx,y+dy);c.scale(z,z);c.rotate(U(-.31,.21));c.move_to(-11,-4);c.curve_to(-5,-3,-3,-3,0,0);c.curve_to(4,-6,7,-6,12,-7);c.curve_to(7,-5,4,-4,0,3);c.curve_to(-2,0,-7,-3,-11,-4);col(ink);c.fill();c.restore()
# 01. Continuous engraved curves: the original swatch, extended to a full print.
begin(sage);dot(1062,325,164,'c95332'); birds(720,362)
for i in range(41):
 t=i/40; c.new_path();c.move_to(-30,541+14*i);c.curve_to(265,598+10*i,466+160*t,768+8*i,801+175*t,606+10*i);c.curve_to(1102+28*t,469+11*i,1146+120*t,394+15*i,1470,449+12*i);col('344b3e',.96);c.set_line_width(1.55 if i%6==0 else 1.05);c.stroke()
finish('01-Tidal-Lines',2.35)
# 02. Layers of volcanic terrain, cut by mist.
begin('f1e9d3');dot(951,320,155,'ca5938')
xs=np.arange(-4,1446,1.)
def fractal(seed,scale):
 g=np.random.default_rng(seed);return sum(np.interp(xs,np.linspace(-4,1445,k),g.normal(size=k))*(scale*(5/k)**.62) for k in [5,12,25,58,111,216,444,800,1450])
def ridge(ys,h):line(list(zip(xs,ys))+[(1446,920),(-4,920)],h,1,1,True)
def cloud(x,y,w,h):
 for i in range(12):
  dy=U(-1,1);ww=w*(1-abs(dy)*.61)*U(.34,1);xx=x+U(-w*.3,w*.3);yy=y+dy*13;line([(xx-ww,yy),(xx+ww,yy)],h,U(.7,3.4),.75)
cloud(1106,242,170,'f1e9d3');cloud(789,329,160,'f1e9d3');cloud(263,405,246,'faf4e3')
ridge(519-110*np.exp(-((xs-1200)/267)**2)-68*np.exp(-((xs-160)/254)**2)+fractal(1,21),'c4c7ab')
ys=607-314*np.exp(-(np.abs(xs-777)/234)**1.32)+fractal(3,11);ys=np.maximum(ys,314+fractal(2,3));ridge(ys,'728574')
for i in range(185):
 x=U(565,915);y=np.interp(x,xs,ys);v=(x-767)*U(.55,1.93)-19;length=U(42,179);width=U(2,16);pts=[(x+v*(j/23)**1.37+U(-3,3),y+length*j/23) for j in range(24)];line(pts+[(xx+width*sin(j/23*pi)*U(.1,1),yy) for j,(xx,yy) in reversed(list(enumerate(pts)))],R.choice(['425f53','e9e2bd'] if x<752 else ['334d43']),1,U(.16,.5),True)
for i in range(55):
 y=U(480,610);line([(0,y),(1440,y)],'e8e5ca',U(.7,6),.19*(y-475)/135)
cloud(431,518,276,'e3dfc4');cloud(1161,493,266,'e7e2ca');birds(435,284)
for k,(y,z,h) in enumerate([(594,56,'a6b299'),(646,84,'788d76'),(710,102,'506d5e'),(805,126,'2c493e')]):
 ys=y+z*np.sin(xs/380+1.2+k*2.9)+fractal(k+12,19);ridge(ys,h)
 for x in range(0,1445,2):
  yy=ys[x+4]+2;l=U(2,6+k**2*3.2);width=l*U(.095,.21);pts=[(x,yy-l)]
  for side in (1,-1):
   for q in (range(1,6) if side>0 else range(5,0,-1)):
    pts.extend([(x+side*width*q/5,yy-l+q*l/5),(x+side*.26*width*q/5,yy-l+(q-.3)*l/5)])
  line(pts,h,1,1,True)
finish('02-Volcanic-Haze',4.9)
# 03. A celestial chart, drawn like an instrument engraving.
begin('203b35');sand='e7dfbc';copper='ed7547';cx,cy=874,425
for _ in range(500):
 x,y=U(0,1440),U(0,900);r=U(.24,.86);dot(x,y,r,sand,U(.2,.76))
for x,y in [(118,327),(304,187),(1217,596),(622,771),(1346,142),(417,684)]:
 line([(x-5,y),(x+5,y)],sand,.85);line([(x,y-5),(x,y+5)],sand,.85)
for r in (242,315,322,491):oval(cx,cy,r,r,0,sand,.61,.42)
for i in range(180):
 t=i*2*pi/180; end=338 if i%5==0 else 326;line([(cx+r*cos(t),cy+r*sin(t)) for r in (322,end)],sand,.83,.67)
for x,y in [(cx,cy),(cx-410,cy+234)]:
 c.set_dash([3,6]);line([(x-580,y+256),(x+580,y-256)],sand,.75,.66);c.set_dash([])
for i in range(6):oval(cx,cy,439+23*i,99+21*i,-.43,sand,.82,.68)
dot(cx,cy,174,copper);dot(cx-44,cy-23,155,'203b35');oval(cx,cy,174,174,0,sand,1.15)
c.save();c.arc(cx-44,cy-23,154,0,pi*2);c.clip();
for i in range(-62,63):
 y=cy-23+i*2.6;line([(cx-250,y+92),(cx+210,y-110)],sand,.87,.36)
c.restore()
for i in range(6):
 c.save();c.translate(cx,cy);c.rotate(-.43);c.scale(439+23*i,99+21*i);c.new_path();c.arc(0,0,1,0,pi);c.restore();col(sand,.9);c.set_line_width(.98);c.stroke()
for r,t,rad,h in [(315,3.6,15,sand),(242,5.41,9,copper),(491,2.66,27,sand),(315,1.36,6,sand)]:
 x,y=cx+r*cos(t),cy+r*sin(t);dot(x,y,rad+4,'203b35');dot(x,y,rad,h);oval(x,y,rad+8,rad+8,0,h,.7,.8)
finish('03-Ephemeris',3.3)
# 04. Fan-shaped ginkgo specimens, with fine forked veins.
begin('f2edd9');dot(1015,373,248,'d4744c')
def leaf(x,y,theta,l,h):
 c.save();c.translate(x,y);c.rotate(theta);c.scale(l,l);p=U(0,6);wide=U(.81,1.21)
 def pt(u,f=1):
  t=u*wide; r=(1+.037*sin(8*t+p)+.016*cos(32*t)+.009*sin(87*t+p)-.22*exp(-((u-.02)/.079)**2)-.067*exp(-((u+.62)/.045)**2)-.062*exp(-((u-.58)/.04)**2))*f
  return (r*cos(t*(.53+.47*f)),r*sin(t*(.53+.47*f)))
 edge=[pt(-1+2*i/210) for i in range(211)];outline=[pt(-1,i/24) for i in range(25)]+edge+[pt(1,i/24) for i in range(24,-1,-1)];line(outline,h,1,1,True)
 for i in range(60):
  u=-.98+i/30.2;line([pt(u,j/14) for j in range(2,15)],'f6f0cf',U(.32,.84)/l,U(.22,.47))
 c.restore()
branches=[(1510,807,1293,779,834,691,600,511),(1510,808,1320,693,1152,488,1165,120),(1321,721,1084,606,978,466,844,349),(1140,703,969,682,809,764,638,812),(1398,743,1291,587,1394,425,1500,332)]
for k,b in enumerate(branches):
 x0,y0,x1,y1,x2,y2,x3,y3=b
 def xy(t):return np.array([x0,y0])*(1-t)**3+3*np.array([x1,y1])*t*(1-t)**2+3*np.array([x2,y2])*t*t*(1-t)+np.array([x3,y3])*t**3
 for i in range(100):line([xy(i/100),xy((i+1)/100)],'404b34',(7 if k<2 else 4)*(1-i/115)+.6)
 for i in range(1,9):
  t=i/8;pos=xy(t);dx,dy=xy(t+.001)-pos;theta=math.atan2(dy,dx)+(-1 if i%2 else 1)*U(.56,1.19);l=U(59,119);end=pos+np.array([cos(theta),sin(theta)])*l*.62
  c.move_to(*pos);c.curve_to(*xy(t+.056),*end,*end);col('48543a');c.set_line_width(1.85);c.stroke();leaf(*end,theta,l,R.choice(['73815c','3d5948','294b40','a2a365','556944','69754d']))
leaf(328,614,-2.11,86,'9c9c5b');line([(328,614),(356,655),(388,681)],'737849',1.8)
finish('04-Ginkgo',4)
paths=sorted(D.glob('0[1234]-*.png'));assert len(paths)==4
board=Image.new('RGB',(1640,1140),'#fbf8ed');dr=ImageDraw.Draw(board);font=ImageFont.truetype('/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf',24)
for i,f in enumerate(paths):
 im=Image.open(f);assert im.size==(W,H);im.load(); x,y=20+810*(i%2),20+556*(i//2);board.paste(im.resize((790,494),Image.Resampling.LANCZOS),(x,y));dr.text((x,y+505),f.stem[:2]+'   '+f.stem[3:].replace('-',' '),font=font,fill='#273e34')
board.save(D/'Proofs.jpg',quality=95,subsampling=0)
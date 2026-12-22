import subprocess,sys
from fontTools.ttLib import TTFont
def rng(*r):
    s=set()
    for a,b in r: s|=set(range(a,b+1))
    return s
B='v/bin/'
subprocess.run([B+'fonttools','varLib.instancer','NotoSans%5Bwdth,wght%5D.ttf','wdth=100','-o','ns.ttf'],check=True,capture_output=True)
o=set(TTFont('onest.ttf').getBestCmap())
def corta(src,quero,saida):
    s=quero&set(TTFont(src).getBestCmap())
    subprocess.run([B+'pyftsubset',src,'--unicodes='+','.join('%X'%c for c in s),'--output-file='+saida,'--layout-features=ccmp,mark,mkmk,kern','--no-hinting','--name-IDs=*'],check=True)
    print(saida,len(s)); return s
s=corta('ns.ttf',rng((0xA0,0x24F),(0x2B0,0x2FF),(0x300,0x36F),(0x370,0x3FF),(0x1E00,0x1EFF),(0x2000,0x209F),(0x2100,0x214F),(0x2150,0x218F))-o,'noto-sans.ttf')
m=corta('NotoSansMath-Regular.ttf',(rng((0x2190,0x21FF),(0x2200,0x22FF),(0x25A0,0x25FF),(0x2640,0x2642))|{0x2605,0x2606})-o-s,'noto-math.ttf')
corta('NotoSansSymbols2-Regular.ttf',rng((0x2300,0x23FF),(0x2460,0x24FF),(0x25A0,0x25FF),(0x2600,0x26FF),(0x2700,0x27BF))-o-s-m,'noto-simbolos.ttf')

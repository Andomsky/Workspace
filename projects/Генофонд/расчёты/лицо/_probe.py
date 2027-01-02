"""черновик: профиль лба и бровей против среднего живого лица"""
import sys
import numpy as np
from PIL import Image
from общее import *
from щёки import Camera, WINDOWS, PICTURE
made=heads()
for sex in SEXES:
    H=Head(made,sex); cam=Camera(H); a=np.array(Image.open(fetched(ARTICLE+PICTURE[sex])).convert('RGB')).astype(np.float32); skin=(np.ptp(a,axis=2)<22)&(a.mean(2)>60)
    fr=(0,100,480,400); mine=cam.draw(H.p,H.triangles,np.ones(len(H.p)),1,fr,(480,400))[...,1]>0
    s=cam.views[1][1]; print(sex,'масштаб пикс/мм',round(s,2),'наклон',np.degrees(cam.tilt).round(1))
    row=[]
    for y in range(130,420,10):
        t=np.flatnonzero(skin[y,8:480]); m=np.flatnonzero(mine[y-100]); up=(cam.views[1][3]-y)/s
        row.append((y,round(up),int(t[0]+8),int(m[0]),round((t[0]+8-m[0])/s,1)))
    print('строка снимка: выше козелка мм, край снимка, край наш, наш впереди на мм'); print(' '.join(f'{y}:{u}:{t}/{m}:{d:+}' for y,u,t,m,d in row))

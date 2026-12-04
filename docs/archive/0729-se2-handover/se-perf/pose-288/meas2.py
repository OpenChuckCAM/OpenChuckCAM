import numpy as np, sys
S=sys.argv[1]
T=np.loadtxt(S+"/refine/mesh_0.0625.stl.txt")
A,B,C,E=T[:,0:3],T[:,3:6],T[:,6:9],T[:,9]
LAYER,ACC=0.0125,0.01
def run(tip,axis,label,r=1.500078125):
    axis=axis/np.linalg.norm(axis); c=tip+axis*r
    cen=(A+B+C)/3
    m=np.linalg.norm(cen-c,axis=1)<r+0.25
    a,b,cc,e=A[m],B[m],C[m],E[m]
    n=np.cross(b-a,cc-a); n/=np.linalg.norm(n,axis=1)[:,None]
    # ball surface samples: directions near the nearest surface point
    d=np.linalg.norm(cen[m]-c,axis=1); i0=int(np.argmin(d)); u=(cen[m][i0]-c); u/=np.linalg.norm(u)
    e1=np.cross(u,[1.0,0,0]); e1/=np.linalg.norm(e1); e2=np.cross(u,e1)
    g=np.linspace(-0.33,0.33,901)
    X,Y=np.meshgrid(g,g); 
    dirs=u[None,:]+X.reshape(-1,1)*e1[None,:]+Y.reshape(-1,1)*e2[None,:]
    dirs/=np.linalg.norm(dirs,axis=1)[:,None]
    P=c+dirs*r
    # vertex adjacency by welded position
    key=lambda p: tuple(np.round(p,7))
    vmap={}
    for k in range(len(a)):
        for p in (a[k],b[k],cc[k]): vmap.setdefault(key(p),[]).append(k)
    res={}
    for mode,ACCX in (("mesh-convex (zero tolerance)",0.01),("real edges convex, clip at 0.0100",0.01),("real edges convex, clip at 0.0070",0.007)):
        best=(0.0,None,None)
        for k in range(len(a)):
            h=(P-a[k])@n[k]
            sel=(h<0)&(h>=-LAYER-1e-9)
            if not sel.any(): continue
            idx=np.nonzero(sel)[0]; Q=P[idx]; hh=h[idx]
            foot=Q-np.outer(hh,n[k])
            ins=np.ones(len(idx),bool)
            for (x,y) in ((a[k],b[k]),(b[k],cc[k]),(cc[k],a[k])):
                ins&=(np.cross(y-x,foot-x)@n[k])>=-1e-9
            if not ins.any(): continue
            idx=idx[ins]; Q=Q[ins]; hh=hh[ins]
            if mode!="no clips":
                nb=set()
                for p in (a[k],b[k],cc[k]): nb.update(vmap[key(p)])
                nb.discard(k)
                keep=np.ones(len(idx),bool)
                for j in nb:
                    tk=np.array([a[k],b[k],cc[k]]); tj=np.array([a[j],b[j],cc[j]])
                    above_j=((tj-a[k])@n[k]).max(); above_k=((tk-a[j])@n[j]).max()
                    if mode.startswith("mesh"):
                        convex = above_j<=1e-9 and above_k<=1e-9 and (above_j<-1e-9 or above_k<-1e-9 or True)
                    else:
                        ang=np.degrees(np.arccos(np.clip(n[k]@n[j],-1,1)))
                        cj=tj.mean(0); ck=tk.mean(0)
                        convex = ang>20 and ((cj-a[k])@n[k])<0 and ((ck-a[j])@n[j])<0
                        if ang<=20: convex = above_j<=1e-9 and above_k<=1e-9
                    if convex:
                        keep&=((Q-a[j])@n[j])<=-ACCX
                idx=idx[keep]; Q=Q[keep]; hh=hh[keep]
            if len(hh) and hh.min()<best[0]:
                i=int(np.argmin(hh)); best=(float(hh[i]),Q[i],k)
        res[mode]=best
        print(label,"|",mode,"| deepest counted %.5f"%best[0], "at", None if best[1] is None else np.round(best[1],4), "tri err", None if best[2] is None else e[best[2]])
for l in open(sys.argv[2]):
    v=list(map(float,l.split()))
    run(np.array(v[0:3]),np.array(v[3:6]),"logged [%.5f,%.5f]"%(v[6],v[7]))

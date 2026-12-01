import numpy as np, sys
S=sys.argv[1]
T=np.loadtxt(S+"/refine/mesh_0.0625.stl.txt")
A,B,C,E=T[:,0:3],T[:,3:6],T[:,6:9],T[:,9]
v=list(map(float,open(sys.argv[2]).readline().split()))
tip=np.array(v[0:3]); axis=np.array(v[3:6]); axis/=np.linalg.norm(axis); r=1.500078125; c=tip+axis*r
cen=(A+B+C)/3
m=np.linalg.norm(cen-np.array([70.4561,19.1517,5.7403]),axis=1)<0.6
a,b,cc=A[m],B[m],C[m]
n=np.cross(b-a,cc-a); n/=np.linalg.norm(n,axis=1)[:,None]
rad=np.hypot(cen[m][:,1],cen[m][:,2])
side=np.nonzero(rad<19.95)[0]   # side-face triangles (below the tip radius)
print("side triangles near:",len(side))
u=np.array([70.4561,19.1517,5.7403])-c; u/=np.linalg.norm(u)
e1=np.cross(u,[1.0,0,0]); e1/=np.linalg.norm(e1); e2=np.cross(u,e1)
g=np.linspace(-0.12,0.12,2401)
X,Y=np.meshgrid(g,g)
d=u[None,:]+X.reshape(-1,1)*e1[None,:]+Y.reshape(-1,1)*e2[None,:]; d/=np.linalg.norm(d,axis=1)[:,None]
P=c+d*r
ta=20.0-np.hypot(P[:,1],P[:,2])          # depth below the exact tip surface (radius 20 about X)
# depth inside the side: least over the nearby side triangles' planes (the surface is their lower envelope locally convex? use nearest by centroid)
cs=cen[m][side]
best=np.full(len(P),-1e9)
# depth below the nearest side triangle's plane
from numpy.linalg import norm
chunk=200000
tb=np.empty(len(P))
for s in range(0,len(P),chunk):
    Q=P[s:s+chunk]
    j=np.argmin(((Q[:,None,:]-cs[None,:,:])**2).sum(2),axis=1)
    k=side[j]
    tb[s:s+chunk]=-((Q-a[k])*n[k]).sum(1)
inside=(ta>0)&(tb>0)
print("ball points inside the material near the edge: max depth below tip %.5f, max depth inside side %.5f"%(ta[inside].max(), tb[inside].max()))
for acc in (0.0100,0.0095,0.0090,0.0105):
    s1=inside&(tb>=acc); s2=inside&(ta>=acc)
    print("threshold %.4f: tip face counts up to %.5f ; side face counts up to %.5f"%(acc, ta[s1].max() if s1.any() else 0.0, tb[s2].max() if s2.any() else 0.0))
i=np.argmax(np.where(inside,np.minimum(ta,tb),-1)); print("deepest in both senses: below tip %.5f inside side %.5f"%(ta[i],tb[i]))
print("edge point depth along the ball's radius: %.5f"%(0.010729))

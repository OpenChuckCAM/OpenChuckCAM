import numpy as np, sys
S=sys.argv[1]
T=np.loadtxt(S+"/refine/mesh_0.0625.stl.txt")
A,B,C,E=T[:,0:3],T[:,3:6],T[:,6:9],T[:,9]
v=list(map(float,open(sys.argv[2]).readline().split()))
tip=np.array(v[0:3]); axis=np.array(v[3:6]); axis/=np.linalg.norm(axis); r=1.500078125; c=tip+axis*r
cen=(A+B+C)/3
m=np.linalg.norm(cen-c,axis=1)<r+0.25
a,b,cc,e=A[m],B[m],C[m],E[m]
n=np.cross(b-a,cc-a); n/=np.linalg.norm(n,axis=1)[:,None]
p=np.array([70.4561,19.1517,5.7403])
print("point: dist from ball centre",np.linalg.norm(p-c)-r, "radius about X",np.hypot(p[1],p[2]))
key=lambda q: tuple(np.round(q,7))
rows=[]
for k in range(len(a)):
    h=(p-a[k])@n[k]
    foot=p-h*n[k]
    edge=min((np.cross(y-x,foot-x)@n[k])/np.linalg.norm(y-x) for (x,y) in ((a[k],b[k]),(b[k],cc[k]),(cc[k],a[k])))
    if abs(h)<0.05 and edge>-0.3:
        rows.append((edge,h,k))
rows.sort(reverse=True)
ref=n[rows[0][2]]
for edge,h,k in rows[:14]:
    ang=np.degrees(np.arccos(np.clip(n[k]@ref,-1,1)))
    tri=np.array([a[k],b[k],cc[k]])
    print("tri %d inside-by %.4f h %.5f ang %.1f err %.5f size %.3f radii %s x %s"%(k,edge,h,ang,e[k],max(np.linalg.norm(tri[i]-tri[(i+1)%3]) for i in range(3)),np.round(np.hypot(tri[:,1],tri[:,2]),4),np.round(tri[:,0],3)))
# pairwise convexity of the containing triangle with its vertex-neighbours
k0=rows[0][2]
vm={}
for k in range(len(a)):
    for q in (a[k],b[k],cc[k]): vm.setdefault(key(q),[]).append(k)
nb=set()
for q in (a[k0],b[k0],cc[k0]): nb.update(vm[key(q)])
nb.discard(k0)
t0=np.array([a[k0],b[k0],cc[k0]])
for j in sorted(nb):
    tj=np.array([a[j],b[j],cc[j]])
    ang=np.degrees(np.arccos(np.clip(n[k0]@n[j],-1,1)))
    print(" nb %d ang %.2f j-above-k0 %.6f k0-above-j %.6f point-below-j %.5f"%(j,ang,((tj-a[k0])@n[k0]).max(),((t0-a[j])@n[j]).max(),(p-a[j])@n[j]))

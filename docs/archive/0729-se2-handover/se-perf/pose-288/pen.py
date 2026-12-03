import numpy as np, sys
S=sys.argv[1]
T=np.loadtxt(S+"/refine/mesh_0.0625.stl.txt")
A,B,C,E=T[:,0:3],T[:,3:6],T[:,6:9],T[:,9]
def pt_tri(p,a,b,c):
    # closest point on triangles to point p (vectorised), Ericson
    ab=b-a; ac=c-a; ap=p-a
    d1=(ab*ap).sum(1); d2=(ac*ap).sum(1)
    bp=p-b; d3=(ab*bp).sum(1); d4=(ac*bp).sum(1)
    cp=p-c; d5=(ab*cp).sum(1); d6=(ac*cp).sum(1)
    vc=d1*d4-d3*d2; vb=d5*d2-d1*d6; va=d3*d6-d5*d4
    res=np.empty_like(a)
    denom=va+vb+vc
    denom=np.where(np.abs(denom)<1e-300,1e-300,denom)
    v=vb/denom; w=vc/denom
    res=a+ab*v[:,None]+ac*w[:,None]
    # edge regions and vertices
    m=(d1<=0)&(d2<=0); res[m]=a[m]
    m=(d3>=0)&(d4<=d3); res[m]=b[m]
    m=(vc<=0)&(d1>=0)&(d3<=0); t=d1/np.where((d1-d3)==0,1,(d1-d3)); res[m]=(a+ab*t[:,None])[m]
    m=(d6>=0)&(d5<=d6); res[m]=c[m]
    m=(vb<=0)&(d2>=0)&(d6<=0); t=d2/np.where((d2-d6)==0,1,(d2-d6)); res[m]=(a+ac*t[:,None])[m]
    m=(va<=0)&((d4-d3)>=0)&((d5-d6)>=0); t=(d4-d3)/np.where(((d4-d3)+(d5-d6))==0,1,((d4-d3)+(d5-d6))); res[m]=(b+(c-b)*t[:,None])[m]
    return res
def run(tip,axis,r=1.500078125,top=16.000078125):
    axis=axis/np.linalg.norm(axis)
    c0=tip+axis*r; c1=tip+axis*top
    lo=np.minimum(c0,c1)-r-0.5; hi=np.maximum(c0,c1)+r+0.5
    cen=(A+B+C)/3
    m=np.all((cen>=lo)&(cen<=hi),axis=1)
    a,b,c,e=A[m],B[m],C[m],E[m]
    n=np.cross(b-a,c-a); n/=np.linalg.norm(n,axis=1)[:,None]
    best=(1e9,None)
    # sample axis points densely near the ball, coarser up the shank; refine around the minimum
    ss=np.concatenate([np.linspace(0,0.5,26),np.linspace(0.5,top-r,60)])
    out=[]
    for s in ss:
        p=c0+axis*s
        q=pt_tri(p,a,b,c)
        d=np.linalg.norm(q-p,axis=1)
        i=int(np.argmin(d))
        # signed: is p on the outside of that nearest triangle?
        side=float(((p-q[i])*n[i]).sum())
        out.append((d[i],s,q[i],side,e[i]))
    dmin=min(out,key=lambda x:x[0])
    return dmin, r, len(a)
if __name__=="__main__":
    for l in open(sys.argv[2]):
        v=list(map(float,l.split()))
        (d,s,q,side,e),r,n=run(np.array(v[0:3]),np.array(v[3:6]))
        print("logged [%.5f,%.5f] capsule: nearest surface point to the axis at s=%.3f dist %.6f -> penetration %.6f (mesh err there %.5f) side %+.4f at (%.3f,%.3f,%.3f) tris %d"%(v[6],v[7],s,d,r-d,e,side,q[0],q[1],q[2],n))

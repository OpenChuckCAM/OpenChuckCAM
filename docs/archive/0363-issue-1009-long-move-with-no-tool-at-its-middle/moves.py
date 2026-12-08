# SPDX-License-Identifier: AGPL-3.0-or-later
# Which moves of a program cut deepest at given places of the part.
# Usage: moves.py PROGRAM.ngc "x,y,z" ...   (places in the part's frame)
# Machine: tool along +Z, the part turns about X by A. A fed move is taken
# as linear in X, Y, Z and A (as the simulation replays it), sampled every
# 0.05 mm or 0.2 degrees. The ball's centre is 1.5 mm above the tip; the cut
# depth at a place is 1.5 mm less the centre's distance to it.
import sys, re, numpy as np
R=1.5
import os
DX=float(os.environ.get("DX","0"))
def parse(path):
    pos={'X':0.0,'Y':0.0,'Z':0.0,'A':0.0}; g=0; out=[]
    for ln,l in enumerate(open(path),1):
        l=re.sub(r'\(.*?\)','',l).strip()
        if not l: continue
        w=dict((m.group(1),float(m.group(2))) for m in re.finditer(r'([XYZAGF])(-?\d+\.?\d*)',l))
        for m in re.finditer(r'G(\d+)',l):
            if m.group(1) in ('0','1'): g=int(m.group(1))
        new=dict(pos); 
        for k in 'XYZA':
            if k in w: new[k]=w[k]
        if any(k in w for k in 'XYZA'):
            out.append((ln,g,[pos[k] for k in 'XYZA'],[new[k] for k in 'XYZA']))
        pos=new
    return out
def centre_part(q,sign):
    # q: n x 4 machine X,Y,Z,A of the tip; centre in the part frame
    a=np.radians(q[:,3])*sign; y=q[:,1]; z=q[:,2]+R
    return np.stack([q[:,0]+DX, y*np.cos(a)-z*np.sin(a), y*np.sin(a)+z*np.cos(a)],axis=1)
mv=parse(sys.argv[1]); places=[np.array(list(map(float,s.split(',')))) for s in sys.argv[2:]]
fed=[m for m in mv if m[1]==1]
print("moves: %d fed, %d rapid; rapids at lines %s ..."%(len(fed),len(mv)-len(fed),[m[0] for m in mv if m[1]==0][:12]))
# first rapid after the first long run of fed moves ends the main pass
rap=[m[0] for m in mv if m[1]==0]
for sign in (-1,):
    for P in places:
        best=[]
        for ln,g,a,b in fed:
            a=np.array(a); b=np.array(b)
            if min(a[0],b[0])+DX-R>P[0] or max(a[0],b[0])+DX+R<P[0]: continue
            n=int(max(np.linalg.norm(b[:3]-a[:3])/0.05,abs(b[3]-a[3])/0.2))+1
            t=np.linspace(0,1,n+1)[:,None]; q=a+(b-a)*t
            d=np.linalg.norm(centre_part(q,sign)-P,axis=1); i=int(np.argmin(d))
            if R-d[i]>0.2: best.append((R-d[i],ln,float(t[i,0]),np.linalg.norm(b[:3]-a[:3]),b[3]-a[3],a,b))
        best.sort(key=lambda x:-x[0])
        print(" place (%.3f, %.3f, %.3f): %d moves cut over 0.2 mm there"%(P[0],P[1],P[2],len(best)))
        for dep,ln,t,L,dA,a,b in best[:4]:
            after=sum(1 for r in rap if r<ln)
            print("   depth %.3f line %d at %.2f of the move; XYZ length %.3f mm, A change %.3f deg; from X%.3f Y%.3f Z%.3f A%.3f to X%.3f Y%.3f Z%.3f A%.3f; rapids before it: %d"%(dep,ln,t,L,dA,*a,*b,after))

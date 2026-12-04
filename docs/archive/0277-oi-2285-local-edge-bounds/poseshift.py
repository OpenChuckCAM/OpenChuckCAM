import re,sys,glob
def load(d):
    out=[]
    for f in sorted(glob.glob(d+'/out/*.ngc')):
        out+=open(f).read().split('\n')
    return out
a,b=load(sys.argv[1]),load(sys.argv[2])
print(sys.argv[1],sys.argv[2],'lines',len(a),len(b))
if len(a)!=len(b): print('DIFFERENT LINE COUNTS'); sys.exit()
w=re.compile(r'([A-Z])(-?\d+\.?\d*)')
mx={}; nd=0; ns=0; first=None
for i,(x,y) in enumerate(zip(a,b)):
    if x==y: continue
    nd+=1
    wx,wy=w.findall(x),w.findall(y)
    if [k for k,_ in wx]!=[k for k,_ in wy]:
        ns+=1
        if first is None: first=(i,x,y)
        continue
    for (k,p),(_,q) in zip(wx,wy):
        d=abs(float(p)-float(q))
        if d>mx.get(k,(0,))[0]: mx[k]=(d,i+1,x,y)
print('lines differing',nd,'with different words',ns)
for k,v in sorted(mx.items()): print(' max',k,'%.6f'%v[0],'line',v[1],'|',v[2],'|',v[3])
if first: print(' first structural:',first)

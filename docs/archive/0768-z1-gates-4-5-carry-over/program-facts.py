# SPDX-License-Identifier: AGPL-3.0-or-later
"""Print the facts of a Z1 program that the protocol of decision 0768 quotes.

Usage: program-facts.py FILE.nc... Read-only; counts moves, ranges, tool lines, unwinds.
"""
import re,sys
for path in sys.argv[1:]:
    L=open(path).read().splitlines()
    mode=None; pos={}
    env={'G0':{}, 'G1':{}}; nf={'G0':0,'G1':0}; fmax=0; fmaxline=None
    unw=[]; tools=[]; ops=[]; longest=0; g0z=set(); minrapidz=None
    for i,l in enumerate(L,1):
        longest=max(longest,len(l))
        if l.startswith('('):
            if 'operation' in l: ops.append((i,l))
            continue
        if 'G92.4' in l: unw.append(i); continue
        if re.match(r'^(M5|M2|M3|T\d|S\d|G28|G53|G54|G90)',l):
            if re.match(r'^(M5|T\d|S\d)',l): tools.append((i,l))
            continue
        m=re.match(r'^(G0|G1)\b',l)
        if m: mode=m.group(1)
        w=dict((k,float(v)) for k,v in re.findall(r'([XYZAF])(-?\d+\.?\d*)',l))
        if not w: continue
        if 'F' in w and w['F']>fmax: fmax=w['F']; fmaxline=(i,l)
        mv=[k for k in 'XYZA' if k in w]
        if not mv: continue
        nf[mode]+=1
        pos.update({k:w[k] for k in mv})
        for k in 'XYZA':
            if k in pos:
                e=env[mode].setdefault(k,[pos[k],pos[k]])
                e[0]=min(e[0],pos[k]); e[1]=max(e[1],pos[k])
        if mode=='G0' and 'Z' in w: g0z.add(w['Z'])
    print('==',path.split('/')[-2], 'lines',len(L),'longest',longest)
    print(' rapids',nf['G0'],'fed',nf['G1'],'Fmax',fmax,fmaxline)
    for m in ('G0','G1'): print(' ',m,{k:tuple(v) for k,v in env[m].items()})
    print('  unwinds',len(unw),unw[:3],unw[-2:])
    print('  tool lines',tools[:8], '...' if len(tools)>8 else '')
    print('  ops',ops)
    print('  G0 Z values (count)',len(g0z), sorted(g0z)[:6], sorted(g0z)[-3:])
    print('  HEAD'); [print('   ',x) for x in L[:16]]
    print('  TAIL'); [print('   ',x) for x in L[-7:]]

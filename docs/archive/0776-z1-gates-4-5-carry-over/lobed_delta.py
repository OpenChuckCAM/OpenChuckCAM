# SPDX-License-Identifier: AGPL-3.0-or-later
import sys, math, re
sys.path.insert(0, sys.argv[3])
from classify import parse
from pathlib import Path
_, ob = parse(Path(sys.argv[1])); _, nb = parse(Path(sys.argv[2]))
om = [b for b in ob if b["kind"] in ("G0","G1")]; nm = [b for b in nb if b["kind"] in ("G0","G1")]
def part(p):
    a = math.radians(p["A"]); y, z = p["Y"], p["Z"]
    # tool tip in the part frame: undo the rotation A about X
    return (p["X"], y*math.cos(a)+z*math.sin(a), -y*math.sin(a)+z*math.cos(a))
ds=[]; rs=[]
for i,(a,b) in enumerate(zip(om,nm)):
    if a["kind"]!="G1" or b["kind"]!="G1": continue
    pa, pb = part(a["to"]), part(b["to"])
    d = math.dist(pa,pb)
    ra = math.hypot(a["to"]["Y"],a["to"]["Z"]); rb = math.hypot(b["to"]["Y"],b["to"]["Z"])
    ds.append((d,i,a["raw"],b["raw"])); rs.append((rb-ra, b["to"]["X"]-a["to"]["X"], b["to"]["A"]-a["to"]["A"], i))
ds.sort()
n=len(ds)
print("fed blocks compared", n)
print("tip distance in part frame, block for block: median %.3f  p90 %.3f  p99 %.3f  max %.3f mm" % (ds[n//2][0], ds[int(n*.9)][0], ds[int(n*.99)][0], ds[-1][0]))
print("largest:", ds[-1][1:], )
print("radius change (new-old): min %.3f max %.3f; X change min %.3f max %.3f; A change min %.3f max %.3f" % (min(r[0] for r in rs), max(r[0] for r in rs), min(r[1] for r in rs), max(r[1] for r in rs), min(r[2] for r in rs), max(r[2] for r in rs)))
# by tenths of the program
for k in range(10):
    seg=[r for r in rs if k*n//10 <= rs.index(r) < (k+1)*n//10]
    print("  decile %d: X change %.3f..%.3f  radius change %.3f..%.3f  A change %.3f..%.3f" % (k, min(s[1] for s in seg), max(s[1] for s in seg), min(s[0] for s in seg), max(s[0] for s in seg), min(s[2] for s in seg), max(s[2] for s in seg)))

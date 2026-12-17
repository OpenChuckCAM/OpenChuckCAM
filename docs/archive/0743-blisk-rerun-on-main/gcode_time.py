# SPDX-License-Identifier: AGPL-3.0-or-later
# gcode_time.py FILE: the feed time of a LinuxCNC program's G1 moves (XYZ length over F, or the
# A turn where only A moves), the straight Z lifts and plunges over 1 mm among them, and the time
# and the moves written below F100 by the tip's distance from the rotary axis (2 mm bands).
import math, re, sys
pos = {"X": 0.0, "Y": 0.0, "Z": 0.0, "A": 0.0}
feed = 0.0; mode = 0; total = 0.0; lifts = 0; lift_time = 0.0; bands = {}
for line in open(sys.argv[1]):
    if line.startswith("("):
        continue
    for g in re.findall(r"G(\d+)", line):
        if g in ("0", "1"):
            mode = int(g)
    new = dict(pos)
    for k, v in re.findall(r"([XYZAF])(-?[\d.]+)", line):
        if k == "F":
            feed = float(v)
        else:
            new[k] = float(v)
    if new != pos and mode == 1 and feed > 0:
        d = math.dist([pos[k] for k in "XYZ"], [new[k] for k in "XYZ"])
        if d < 1e-9:
            d = abs(new["A"] - pos["A"])
        t = d / feed * 60; total += t
        if all(new[k] == pos[k] for k in "XYA") and d > 1:
            lifts += 1; lift_time += t
        b = int(math.hypot(new["Y"], new["Z"]) // 2) * 2
        s = bands.setdefault(b, [0.0, 0, 0]); s[0] += t; s[1] += 1; s[2] += feed < 100
    pos = new
print("feed time %.0f s; straight Z lifts and plunges over 1 mm: %d moves, %.0f s" % (total, lifts, lift_time))
for b in sorted(bands):
    print("tip %2d-%2d mm from the axis: %5.0f s, %5d moves, %5d below F100" % (b, b + 2, *bands[b]))

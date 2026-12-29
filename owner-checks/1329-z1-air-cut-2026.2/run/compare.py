#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Compares the committed Makera Z1 programs of two commits, for carrying an air cut over.

Usage, from a checkout: python3 compare.py <old commit or tag> <new commit or tag>
IDENTICAL: the same commands. FEEDS ONLY: the same commands apart from F words, with the
range of the change of the feed in force on each line. MOTION CHANGED: anything else.
Comments are left out. It compares text; it does not show that a program is safe.
"""
import re
import subprocess
import sys

REFERENCE = ("sphere cone groove lobed cone_axial cone_axial_lead cone_indexed "
             "cone_held_tabs drilling swarf face_flow").split()
FILES = [f"testdata/golden/reference/{j}_makera-z1.nc" for j in REFERENCE]
FILES.append("testdata/golden/first_cut/first_cut_makera-z1.nc")
FEED = re.compile(r"\s*F([\d.]+)")


def commands(commit, path):
    text = subprocess.run(["git", "show", f"{commit}:{path}"], capture_output=True,
                          text=True, check=True).stdout
    lines = (re.sub(r"\(.*?\)", "", l).strip() for l in text.splitlines())
    return [l for l in lines if l]


def feeds(lines):
    now, out = None, []
    for l in lines:
        m = FEED.search(l)
        now = float(m[1]) if m else now
        out.append(now)
    return out


old, new = sys.argv[1:3]
for path in FILES:
    a, b = commands(old, path), commands(new, path)
    name = path.split("/")[-1]
    if a == b:
        print(f"{name}: IDENTICAL")
    elif [FEED.sub("", l) for l in a] == [FEED.sub("", l) for l in b]:
        pct = [(y / x - 1) * 100 for x, y in zip(feeds(a), feeds(b)) if x]
        print(f"{name}: FEEDS ONLY, {min(pct):.3f} % to {max(pct):.3f} %, "
              f"{sum(p > 0 for p in pct)} raised")
    else:
        print(f"{name}: MOTION CHANGED, {len(a)} -> {len(b)} command lines")

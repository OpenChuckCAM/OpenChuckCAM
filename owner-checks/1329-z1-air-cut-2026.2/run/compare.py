#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Compares the committed Makera Z1 programs of two commits, for carrying an air cut over.

Usage, from a checkout: python3 compare.py <old> <new> [job ...]
where old and new are commits or tags. Without jobs, all twelve are compared.

IDENTICAL: the same commands. FEEDS ONLY: the same apart from F words. SMALL POSITION CHANGES:
the same number of lines, with every changed axis word listed (old -> new, how many times, on a
rapid or a fed move) when there are few different ones. MOTION CHANGED: anything else, so also
any other word added, dropped, changed or moved within its line (G53, G90, G21, M and S words).
Feeds are compared by the feed in force on each fed move; "RAISED" marks a program with any
higher feed. Comments are left out. It compares text; it does not show that a program is safe.
"""
import collections
import re
import subprocess
import sys

REFERENCE = ("sphere cone groove lobed cone_axial cone_axial_lead cone_indexed "
             "cone_held_tabs drilling swarf face_flow").split()
WORD = re.compile(r"([A-Z])(-?[\d.]+)")
FEED = re.compile(r"\s*F[\d.]+")
AXIS = re.compile(r"([XYZA])-?[\d.]+")
MOTION = {"G0", "G1", "G2", "G3"}
FEW = 8  # more different axis-word changes than this is a changed motion


def commands(commit, job):
    folder = "first_cut" if job == "first_cut" else "reference"
    path = f"testdata/golden/{folder}/{job}_makera-z1.nc"
    text = subprocess.run(["git", "show", f"{commit}:{path}"], capture_output=True,
                          text=True, check=True).stdout
    lines = (re.sub(r"\(.*?\)", "", l).strip() for l in text.splitlines())
    return [l for l in lines if l]


def skeleton(line):
    """The whole line in order, without its F word and without the values of X, Y, Z and A."""
    return " ".join(AXIS.sub(r"\1", FEED.sub("", line)).split())


def state(lines):
    """Each line's X, Y, Z, A and F words, the motion mode and the feed in force on it."""
    mode, feed, out = None, None, []
    for l in lines:
        mode = next((g for g in l.split() if g in MOTION), mode)
        d = {k: v for k, v in WORD.findall(l) if k in "XYZAF"}
        feed = float(d["F"]) if "F" in d else feed
        out.append((d, mode, feed))
    return out


def compare(old, new, job):
    a, b = commands(old, job), commands(new, job)
    if a == b:
        return "IDENTICAL"
    if len(a) != len(b):
        return f"MOTION CHANGED, {len(a)} -> {len(b)} command lines"
    moves, pct = collections.Counter(), []
    if any(skeleton(x) != skeleton(y) for x, y in zip(a, b)):
        return "MOTION CHANGED, the lines do not match one to one"
    for line, (da, ma, fa), (db, _, fb) in zip(a, state(a), state(b)):
        for k in "XYZA":
            if da.get(k) != db.get(k):
                kind = "rapid" if ma == "G0" else "fed"
                where = " in machine coordinates (G53)" if "G53" in line.split() else ""
                moves[f"{k}{da[k]} -> {k}{db[k]} on a {kind} move{where}"] += 1
        if ma != "G0" and fa and fb and da.keys() & set("XYZA"):
            pct.append((fb / fa - 1) * 100)
    raised = sum(p > 0 for p in pct)
    feeds = (f"feeds {min(pct):.3f} % to {max(pct):.3f} %, {raised} of {len(pct)} fed moves higher"
             + (", RAISED" if raised else ""))
    if not moves:
        return "FEEDS ONLY, " + feeds
    if len(moves) > FEW:
        return f"MOTION CHANGED, {sum(moves.values())} axis words differ; {feeds}"
    return ("SMALL POSITION CHANGES, "
            + "; ".join(f"{k} ({n} times)" for k, n in moves.items()) + "; " + feeds)


if __name__ == "__main__":
    old, new, *jobs = sys.argv[1:]
    for job in jobs or REFERENCE + ["first_cut"]:
        print(f"{job}: {compare(old, new, job)}")

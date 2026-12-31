#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Classify the differences between two versions of a G-code program.

Usage: classify.py OLD_DIR NEW_DIR [suffix]
Read-only analysis of text files; no file is executed.
"""
import re
import sys
from pathlib import Path

WORD = re.compile(r"([A-Z])(-?\d+(?:\.\d+)?)")
COMMENT = re.compile(r"\(.*?\)")


def parse(path):
    """Return (comments, blocks). A block is (raw, words dict list, modal motion, state)."""
    comments, blocks = [], []
    motion = None
    pos = {"X": None, "Y": None, "Z": None, "A": None}
    feed = None
    for raw in path.read_text().splitlines():
        line = raw.strip()
        if not line:
            continue
        if line.startswith("("):
            comments.append(line)
            continue
        body = COMMENT.sub("", line)
        words = WORD.findall(body)
        gs = [w for w in words if w[0] == "G"]
        ms = [w for w in words if w[0] == "M"]
        special = any(g[1] in ("53", "28", "92.4", "92", "10") for g in gs)
        for g in gs:
            if g[1] in ("0", "1", "2", "3"):
                motion = "G" + g[1]
        axes = {w[0]: float(w[1]) for w in words if w[0] in "XYZA"}
        f = [float(w[1]) for w in words if w[0] == "F"]
        if f:
            feed = f[0]
        is_move = bool(axes) and not special
        if is_move:
            new = dict(pos)
            new.update(axes)
            blocks.append({"raw": line, "kind": motion, "from": dict(pos), "to": new,
                           "axes": axes, "F": feed, "fword": f[0] if f else None})
            pos = new
        else:
            blocks.append({"raw": line, "kind": "other", "words": words})
    return comments, blocks


def strip_f(line):
    return re.sub(r"\s*F-?\d+(\.\d+)?", "", line)


def summarize(blocks):
    moves = [b for b in blocks if b["kind"] in ("G0", "G1")]
    fed = [b for b in moves if b["kind"] == "G1"]
    rap = [b for b in moves if b["kind"] == "G0"]
    env = {}
    for ax in "XYZA":
        vals = [b["to"][ax] for b in moves if b["to"][ax] is not None]
        env[ax] = (min(vals), max(vals)) if vals else None
    fenv = {}
    for ax in "XYZA":
        vals = [b["to"][ax] for b in fed if b["to"][ax] is not None]
        fenv[ax] = (min(vals), max(vals)) if vals else None
    fs = [b["fword"] for b in fed if b["fword"] is not None]
    a_travel = 0.0
    last = None
    for b in moves:
        a = b["to"]["A"]
        if a is not None and last is not None:
            a_travel += abs(a - last)
        if a is not None:
            last = a
    codes = sorted({w[0] + w[1] for b in blocks if b["kind"] == "other" for w in b["words"] if w[0] in "GMTS"})
    others = [b["raw"] for b in blocks if b["kind"] == "other"]
    # lowest rapid end Z and whether any rapid ends below the lowest safe retract level
    rz = [b["to"]["Z"] for b in rap if b["to"]["Z"] is not None]
    return {"n_moves": len(moves), "n_fed": len(fed), "n_rapid": len(rap), "env": env, "fenv": fenv,
            "fmax": max(fs) if fs else None, "fmin": min(fs) if fs else None,
            "a_travel": a_travel, "codes": codes, "others": others,
            "rapid_zmin": min(rz) if rz else None, "safe_z": max(rz) if rz else None}


def main():
    old_dir, new_dir = Path(sys.argv[1]), Path(sys.argv[2])
    suffix = sys.argv[3] if len(sys.argv) > 3 else "_makera-z1.nc"
    for new in sorted(new_dir.glob("*" + suffix)):
        old = old_dir / new.name
        name = new.name[: -len(suffix)]
        print(f"=== {name}")
        if not old.exists():
            print("  NEW program (not in old)")
            continue
        oc, ob = parse(old)
        nc, nb = parse(new)
        if old.read_text() == new.read_text():
            print("  byte-identical")
            continue
        o_lines = [b["raw"] for b in ob]
        n_lines = [b["raw"] for b in nb]
        print(f"  comments equal: {oc == nc}   code lines old/new: {len(o_lines)}/{len(n_lines)}")
        if oc != nc:
            import difflib
            for d in difflib.unified_diff(oc, nc, lineterm="", n=0):
                if d[:1] in "+-" and d[:3] not in ("+++", "---"):
                    print("    " + d)
        if o_lines == n_lines:
            print("  code lines identical (only comments differ)")
            continue
        o_nf = [strip_f(l) for l in o_lines]
        n_nf = [strip_f(l) for l in n_lines]
        if o_nf == n_nf:
            # F only
            deltas = []
            added = removed = 0
            for a, b in zip(ob, nb):
                if a["kind"] in ("G0", "G1"):
                    fa, fb = a["fword"], b["fword"]
                    if fa is None and fb is not None:
                        added += 1
                    elif fa is not None and fb is None:
                        removed += 1
                    if a["kind"] == "G1" and a["F"] and b["F"] and a["F"] != b["F"]:
                        deltas.append((b["F"] - a["F"], (b["F"] - a["F"]) / a["F"] * 100, a["raw"], b["raw"]))
            print(f"  DIFF CLASS: F words only. changed effective F on {len(deltas)} fed blocks; F words added {added}, removed {removed}")
            if deltas:
                up = [d for d in deltas if d[0] > 0]
                dn = [d for d in deltas if d[0] < 0]
                print(f"    higher on {len(up)}, lower on {len(dn)}; abs change min {min(d[0] for d in deltas):+.1f} max {max(d[0] for d in deltas):+.1f}; pct min {min(d[1] for d in deltas):+.3f}% max {max(d[1] for d in deltas):+.3f}%")
                w = max(deltas, key=lambda d: abs(d[1]))
                print(f"    largest: {w[2]}  ->  {w[3]}")
        else:
            print("  DIFF CLASS: positions or structure differ (beyond F words)")
            if len(o_nf) == len(n_nf):
                nd = 0
                mx = {ax: 0.0 for ax in "XYZA"}
                kinds = 0
                for a, b in zip(ob, nb):
                    if a["kind"] != b["kind"]:
                        kinds += 1
                        continue
                    if a["kind"] in ("G0", "G1"):
                        ch = False
                        for ax in "XYZA":
                            va, vb = a["to"][ax], b["to"][ax]
                            if va is not None and vb is not None and va != vb:
                                mx[ax] = max(mx[ax], abs(va - vb))
                                ch = True
                        nd += ch
                    elif a["raw"] != b["raw"]:
                        kinds += 1
                print(f"    same block count; blocks with a position change: {nd}; kind/other changes: {kinds}; max |delta| {mx}")
        so, sn = summarize(ob), summarize(nb)
        for k in ("n_moves", "n_fed", "n_rapid", "fmin", "fmax", "a_travel", "rapid_zmin", "safe_z"):
            flag = "" if so[k] == sn[k] else "   <-- differs"
            print(f"    {k:11s} old {so[k]}  new {sn[k]}{flag}")
        for k in ("env", "fenv"):
            for ax in "XYZA":
                flag = "" if so[k][ax] == sn[k][ax] else "   <-- differs"
                print(f"    {k:4s} {ax} old {so[k][ax]}  new {sn[k][ax]}{flag}")
        if so["codes"] != sn["codes"]:
            print(f"    G/M/T/S codes old {so['codes']}\n                  new {sn['codes']}")
        if so["others"] != sn["others"]:
            import difflib
            print("    non-motion block changes:")
            for d in difflib.unified_diff(so["others"], sn["others"], lineterm="", n=0):
                if d[:1] in "+-" and d[:3] not in ("+++", "---"):
                    print("      " + d)


if __name__ == "__main__":
    main()

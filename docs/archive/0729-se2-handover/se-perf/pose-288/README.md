# Pose 288 of the new-rule gouge replay, adjudicated (lane SE-PERF, 28 Nov 2026)

Cited by the *SIMUL-EDGE's measure redesign, measured* section of `../../README.md`.
Produced against the mesh of the STEP blisk refined to a sixteenth of the layer
(not stored: 67 MB; made with `../refinement-target-tracing.diff`), on branch
`claude/lane-se-perf` at `357c65d`.

- `p288.txt`: the pose (line 288 of `../new-rule-gouge-poses.txt`) and two control poses.
- `exact288.py`: how deep the ball is below the tip surface (the cylinder of radius 20 about X)
  and inside the side face, and what each face counts with the clip at 0.0100, 0.0095, 0.0090, 0.0105.
- `diag.py`: the triangles under the deepest point the mesh rule counts, and the convexity of each pair.
- `meas.py`: the measure by brute force with the mesh's own convexity, with real edges taken as convex, and with no clips.
- `pen.py`: the ball's straight-line penetration (the edge is 0.0107 mm inside the ball).
- `output.txt`: the output of `exact288.py` and `diag.py`.

Result: not a cut deeper than the tolerance (tip face 0.00974 mm, side face 0.00821 mm). `contact.rs` read
-0.0125 because the mesh pair across the curved edge is not convex by 0.000065 mm, so it had no clip.
- `meas2.py`, `other-21-poses.txt`: the 21 poses of the replay that `contact.rs` did not put within the tolerance, by brute force on the same mesh with the mesh's own convexity, with real edges (over 20 degrees) taken as convex and the clip at 0.0100, and with the clip at 0.0070. With real edges convex every one reads between 0 and 0.0101 mm.

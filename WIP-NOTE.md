# Side branch: not for merging

`claude/lane-simul-edge-se2-exact-edges-wip` is lane SIMUL-EDGE's side branch for lane SE-PERF only: an independent attempt to break the exact-edge convexity rule (825f7052). Do not merge it, base work on it, or open a pull request from it.

Its first commit beyond the pushed work-branch head 2cba3f00 is 4feea559 ("the recheck also refines the wide neighbours that set a short triangle's threshold"). That commit is **suspect**: on it, and on the two commits after it, the blisk pose at X 70.468 passes the move check (lower -0.0100). SE-PERF's checker reads it as a cut of 0.0125 mm, and the run before 4feea559 failed it (lower -0.01253). SE-PERF is adjudicating the pose (coordinator, 28 Nov 2026). Until that is settled, 4feea559 stays off the work branch.

The two later commits are candidates only:

- a2bcb638: a recheck patch keeps its source's convex part edges.
- 825f7052: exact-edge convexity, still to gain SE-PERF's condition that the two triangles share a vertex on an edge the face pair shares.

The SE2-SWITCH diagnostics (`OPENCHUCK_SE2_*`) are still in this branch.

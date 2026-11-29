# Issue #1010: the flank test that was measured and rejected

For lane SIMUL-EDGE's comparison of its fitter reading with the rule of issue #1010 (the follow-up of 29 Nov 2026 to [decision 0368](../../decisions/0368-simultaneous-finishing-of-hidden-surfaces.md), which is on branch `claude/lane-se-perf-1010-hidden-surface-jump`). Produced by lane SE-PERF on 29 Nov 2026. This branch is evidence only and is never merged.

| File | What it is |
| --- | --- |
| `flank-test-variant.diff` | A patch against `crates/openchuck-path/src/simultaneous.rs` at the #1010 branch's first commit (`03ac3e51`), in place of its rule: on a hidden-surface pass, a move is split, then broken, where the surface comes nearer the tool's axis than its radius less the tolerance at poses a quarter of the reach apart. Measured on the STL blisk with a 3 mm flat end: 0.4178 mm deepest overcut at 136,317 samples beyond one 0.1 mm cell, and the two-blade test still fails. Not built in. |

Not a verification of generated G-code (NFR-12).

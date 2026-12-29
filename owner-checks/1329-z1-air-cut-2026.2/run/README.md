# Run output for the #1329 pack

Made on 29 Dec 2026 with the nightly build of `main` at `b9ab133dd` (0.94.0, `openchuckcam-nightly-20261229-b9ab133dd-x86_64-unknown-linux-gnu.tar.gz`), Linux x86_64. Nothing here ran on a machine.

| File | What it is |
| --- | --- |
| `compare.py` | Compares the committed Makera Z1 programs of two commits, with the changed positions and feeds. Rerun it with the release candidate's tag |
| `compare-with-last-run.txt` | Its output for each program against the version that last ran on the machine: 0.55.0-rc3 (`aa735400`) for four, 0.55.0-rc2 (`bc1df28b`) for six. What ran is in the rc3 test record (`docs/archive/0653-release-0-55-verification/`, part 1) and the rc2 record on issue #586 |
| `regenerated-against-committed.txt` | Each of the 12 projects written by the nightly's `openchuck-cli`, against its committed program (version and operation comments left out), with the first 12 digits of the written file's SHA-256 and its programmed times |
| `<job>.regen.txt`, `<job>.sim.txt` | Output of `regenerate` (Makera Z1 post) and `simulate` (0.1 mm cell) for the three programs whose motion changed |

The projects came from `cargo run -p openchuck-cli --example sample_projects -- projects` at the same commit.

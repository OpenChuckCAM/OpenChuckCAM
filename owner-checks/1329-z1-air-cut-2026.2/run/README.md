# Run output for the #1329 pack

Made on 29 Dec 2026 with the nightly build of `main` at `b9ab133dd` (0.94.0, `openchuckcam-nightly-20261229-b9ab133dd-x86_64-unknown-linux-gnu.tar.gz`), Linux x86_64. Nothing here ran on a machine.

| File | What it is |
| --- | --- |
| `compare.py` | Compares the committed Makera Z1 programs of two commits. Rerun it with the release candidate's tag |
| `compare-0.55.0-to-b9ab133dd.txt` | Its output for 0.55.0. The programs of 0.55.0-rc3 (`aa735400`), the last ones run on the machine, are the same files as 0.55.0's |
| `regenerated-against-committed.txt` | Each of the 12 projects written by the nightly's `openchuck-cli`, against its committed program (version and operation comments left out), with the first 12 digits of the written file's SHA-256 and its programmed times |
| `<job>.regen.txt`, `<job>.sim.txt` | Output of `regenerate` (Makera Z1 post) and `simulate` (0.1 mm cell) for the three programs whose motion changed |

The projects came from `cargo run -p openchuck-cli --example sample_projects -- projects` at the same commit.

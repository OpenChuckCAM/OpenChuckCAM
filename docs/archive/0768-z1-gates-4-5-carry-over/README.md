# Evidence for decision record 0768

Raw evidence cited by [decision record 0768](../../decisions/0768-z1-gates-4-and-5-carry-over-and-protocol.md) (lane VERIFY-CARRYOVER): the comparison of the Makera Z1 reference programs at 0.55.0 with the nightly of 18 Dec 2026, the firmware 1.1.3 to 1.1.4 diff, and the logs behind the protocol's expected values. The session's own evidence (console logs, photos, the filled forms' attachments) is added here when the protocol has been run.

| File | What it is |
| --- | --- |
| `z1-0.55.0-vs-nightly.txt` | Output of `classify.py` for the twelve committed Z1 programs, `app-v0.55.0` (`57b8ac1`) against the nightly commit `11814e879b996dce20e831335e071faa247ad6a4`: for each program the changed comment lines, the class of the difference (F words only, or motion), the F changes, and the move counts, axis ranges, A travel and safe Z of both. |
| `z1-0.55.1-vs-nightly.txt` | The same against `app-v0.55.1` (`7dbae3a`). |
| `classify.py` | The script that made the two files. Usage: `python3 classify.py OLD_DIR NEW_DIR`, each folder holding the `*_makera-z1.nc` files of one commit (for example from `git show <commit>:testdata/golden/reference/<file>`). It only reads text. |
| `lobed_delta.py` | The block-for-block distance between two versions of `lobed` in the part's frame (the figures 0.35 mm at the median and 0.68 mm at most). Usage: `python3 lobed_delta.py OLD.nc NEW.nc <folder holding classify.py>`. |
| `predicted-times.txt` | Each program at both commits timed with `docs/archive/0647-z1-a-limit/fwtime.py` at the A limit of 1800 deg/min. |
| `program-facts.py`, `program-facts.txt` | The counts, ranges, tool lines, unwinds and first and last lines of `sphere`, `lobed`, `face_flow` and the first-cut program as the nightly's release archive posted them; the protocol's expected values come from this file. |
| `post-warnings.log` | The output of `openchuck-cli regenerate ... --post makera-z1` for `drilling`, `face_flow` and `first_cut`, with and without `--acknowledge-collision-warnings` (nightly archive, 0.92.0). |
| `first-cut-simulate.log` | The output of `openchuck-cli simulate` on the nightly's first-cut project, with the Finish tool-load warning. |
| `firmware-1.1.3-to-1.1.4.diff` | `git diff v1.1.3 v1.1.4` in a clone of `github.com/MakeraInc/MakeraZ1Firmware` (tags `8ae81f3b1b092ca55842cf4f875c8169631de9e2` and `a9918d95db6f6023cbf5dd87e32480cd0eba8c11`), the whole difference. The firmware is Makera's, derived from Smoothieware, under the GNU GPL; the excerpt is quoted for analysis. |

The Python files are one-off analysis helpers that produced this evidence, kept so it can be reproduced. They are not repository checks or release helpers (those are written in xtask); the check the protocol asks an operator to run is a plain `git diff` (step PRE-03).

The programs compared are the committed golden files. The nightly's own Linux archive (`openchuckcam-nightly-20261218-11814e879-x86_64-unknown-linux-gnu`, sha256 `e34b00c9e562732a24a87bb110ed0f67a274d77970af5e2cea2e28cc224751a4`) posted the same programs, the version line and the operation comment lines apart. SHA-256 of the four programs as that archive posted them (they carry the nightly's version line, so a release candidate's files have other hashes): `sphere` `db8433a2ace9a97e46bf2939b82f081d3a4833011a4bc3be59168e06054f3041`, `lobed` `e1d96f8a3326eab19cf376433fe86e03db0721c3107641eacc657d7233e35ad5`, `face_flow` `e2ce5a26c81350805e60c455e680045af09520793aaea3f97e49a00f4627a66b`, `first_cut` `727d28b8cb69987708c04ea1c7881aaa6ebdf3549f2efb7800e304a6c59dd248`.

This folder was added on `claude/ecstatic-brown-owkzyv` from `main` at `a46940fc`.

Generated G-code is the user's to verify before it is run on a machine (NFR-12). These files state what was compared and do not verify any program as safe.

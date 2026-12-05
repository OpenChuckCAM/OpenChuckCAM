# 0727: Gate 3 samples the simulator's position every servo period (lane CI-HYGIENE)

- **Status:** Accepted by the project owner on 29 Nov 2026, relayed by the coordinator (decision 0049). Proposed by lane CI-HYGIENE on 29 Nov 2026. The coordinator agreed the change on 29 Nov 2026, after the local spike. No requirement or behaviour of the product changes.
- **Number:** 0727, assigned by the coordinator on 29 Nov 2026 from the lane's allocation 0721 to 0727. It closes OI-2030 and opens OI-2299. No schema number.
- **Date:** 29 Nov 2026.
- **Lane:** CI-HYGIENE, branch `claude/lane-ci-hygiene-gate3`, from `main` at `d9fd5dd`.
- **Issues:** #771 (OI-2030).
- **Requirements:** GC-10 (the LinuxCNC replay of every golden program, verification plan section 6, gate 3). Nothing in `docs/requirements.md` or `docs/architecture.md` changes.

## Context

Gate 3 runs every LinuxCNC golden program in the headless simulator. It then checks that the machine reached each target of the replay, in order (`openchuck-gcode`'s `compare_path`).

`tools/linuxcnc/sim_driver.py` polled the commanded position from Python, sleeping 1 ms between polls. A busy machine leaves longer gaps than that:
- this lane measured 78.5 ms on an idle 4-core container;
- 65.6 ms under extra load;
- 50 to 102 ms over the 15 chunks of `first_cut`.

The comparison bridges a gap only when the target lies on the straight line between two samples. So a corner that falls inside a gap was "never reached". This happened to `first_cut_linuxcnc` chunk 8 (on both attempts) and to `cone_axial_lead_linuxcnc` (CI, #769), and a re-run cleared it.

## Decision

1. **Every servo period is recorded.** At start, the driver loads HAL's `sampler` into the servo thread, wired to the commanded X, Y, Z, A (`axis.*.pos-cmd`) and the program line (`motion.program-line`). It runs `halsampler -t` to a file. The report's path, per-line rows and largest gap come from those samples (`tools/linuxcnc/servo_samples.py`), one every 1 ms.
2. **A lost sample fails the run.** The FIFO holds 65,536 samples, about 65 s. A full FIFO refuses a sample before numbering it (LinuxCNC 2.9, `hal_stream_write`), so a refused sample leaves no gap in the numbers. The driver therefore reads the sampler's `overruns` pin before it stops halsampler. A count above 0, or one it cannot read, is an error in the report; so are a gap in the numbers, an overrun line from halsampler, and no samples at all. A gap is never passed over. The sampler joins the servo thread only after all five pins are connected, so no sample records unconnected pins as [0, 0, 0, 0].
3. **Line 0 is no program line.** Samples taken before the program starts or after it ends are not a row.
4. **No image change.** The published image `openchuck-linuxcnc:2.9.10` already has `sampler.so` and `halsampler`.
5. **Not in this change.** Packing the five shares onto fewer runners needs the share times of a few runs with the new sampling, so it is OI-2299.

## Alternatives considered

- **Poll faster or at a higher priority from Python.** A busy runner still deschedules the poller, so the gaps remain.
- **Widen the comparison's tolerance across gaps.** That would accept a path that misses a corner.
- **Re-run failing shares.** That is today's one-re-run rule, which hides the cause and costs runner time.

## Verification

Environment: the lane's cloud container, 4 cores, Docker 29.9.3, image `ghcr.io/openchuckcam/openchuckcam-linuxcnc:2.9.10`. The image was pulled after `pkg-containers.githubusercontent.com` was added to the environment's allowed hosts; the owner was shown the prompt.

- **Spike** (a worktree of `main` at `d9fd5dd`, `cargo xtask replay --docker ... --keep-reports`):
  - `cone_axial_lead_linuxcnc.ngc` with the old driver: passed; largest gap 78.5 ms; largest difference 0.0118.
  - The same with servo samples: passed; gap 1 ms; difference 0.0041; 290,187 samples.
  - Both together, with six busy loops on 4 cores: both passed. The old driver's gap was 65.6 ms, the new one's 1 ms. Motion seconds were 285.0 with the old driver and 286.5 with the new.
  - `first_cut_linuxcnc.ngc` (15 chunks), old driver: chunks 1 to 8 passed, gaps 50 to 102 ms. The rest was not run.
  - The same with servo samples: chunks 1 to 8 passed on the first attempt, each with a 1 ms gap. Chunk 8 had 211,514 samples (184,506 polled) and no errors.
  - A later run of the whole program with servo samples: all 15 chunks, chunks 9 to 15 included, passed on the first attempt, each with a 1 ms gap and no errors (`replay: ok`).
- **Not reproduced:** chunk 8's CI failure did not happen here with either driver. The evidence is the gap the comparison depends on (50 to 100 ms down to 1 ms), not a failure turned into a pass.
- **Unit tests:** `python3 -m unittest discover -s tools/linuxcnc/tests` passes 7 tests, 4 of them for `servo_samples.parse`: samples at the servo period, a numbering gap counted as lost, malformed lines skipped, no lines.
- **This branch:** `cargo xtask replay --docker ... testdata/golden/reference/cone_axial_lead_linuxcnc.ngc` passed. The simulator reached all 1,344 moves; the largest difference was 0.0041 over 286.5 s of motion; the largest gap 1 ms over 290,185 samples; no errors.
- **After the review of #1075** (the two points above, checked against LinuxCNC 2.9's `sampler.c`, `hal_lib.c` and `sampler_usr.c`): `python3 -m unittest discover -s tools/linuxcnc/tests` passes 11 tests, four of them new and written first: no overruns, an overrun, an unreadable count, and the order of the sampler's setup. `cargo xtask replay --docker ... testdata/golden/reference/drilling_linuxcnc.ngc` passed with the new driver: `getp` read the count, 0, and there were no errors, 24,067 samples and a 1 ms gap. Before the change, chunk 8's report began at [0, 0, 0, 0] and then jumped to X 81.619, a position the machine was never at.
- **CI:** pull request #1075's own heavy run, on its final head `6ffd1cc9` (with the two review fixes), passed all five Gate 3 shares with the new sampler. `first_cut_linuxcnc.chunk-011-of-015.ngc`, the chunk that failed twice with main's driver, passed on the first attempt in 224 s (relayed by the coordinator, 30 Nov 2026). The pull request merged as `287ea68c`.
- **The failure mode in CI, with main's driver.** On 30 Nov 2026, Gate 3 share 1 of 5 of run 46355963616 (pull request #1041, which changes no post, G-code or path code) failed twice on `first_cut_linuxcnc.chunk-011-of-015.ngc`, line 9418: "the simulator never reached [95.912, 0.0, 19.542, 82800.0]". That line is `G0 Z19.542`, a 1.033 mm rapid lift under `G61` that takes about 37 ms at the simulator's 3000 mm/s² and is within the 0.1 mm tolerance for about 13 ms, so Python polling with gaps of tens of milliseconds can miss it: this is the #771 mode that sampling every servo period removes.

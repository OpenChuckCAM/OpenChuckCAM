# 0776: Makera Z1 gates 4 and 5 for the release after 0.55: what carries over from 0.55, firmware 1.1.4, and the test protocol and record (GC-09, OP-13, NFR-12; lane VERIFY-CARRYOVER)

- **Status:** Accepted by the project owner on 31 Dec 2026, in the lane session, as the plan: the protocol has not been run, and its results are added to this record when it has. Proposed by lane VERIFY-CARRYOVER on 19 Dec 2026. The owner answered the owner decisions on 19, 20 and 31 Dec 2026 (*Owner decisions*). It changes no requirement and no architecture. On the owner's decision OD-1 it changes one test project, the first-cut setup's clearance, and that project's two golden programs. It was reviewed against the release candidate 0.94.0-rc2 on 31 Dec 2026 (*The release candidate 0.94.0-rc2*), and renumbered from 0768 to 0776 that day because `main` had passed the number. The record sections are empty until the session is run; the results are then added to this record.
- **Date:** 19 Dec 2026; reviewed against 0.94.0-rc2 on 31 Dec 2026.
- **Commits compared:** release 0.55.0, tag `app-v0.55.0`, `57b8ac1bf468c8a714b780a9c38c9694dcecc299` (its Z1 programs are those of `v0.55.0-rc3`, `aa73540`, which ran on the machine), against the nightly of 18 Dec 2026, `11814e879b996dce20e831335e071faa247ad6a4` (OpenChuckCAM 0.92.0, pre-release channel). The release candidate, tag `app-v0.94.0-rc2`, `68917235db7f6478d39716724b4c8b33bf0df3bc` (31 Dec 2026, OpenChuckCAM 0.94.0, the head of `main` that day), has the same Z1 programs, posts, Z1 profile, Z1 tools and reference projects as that nightly (*The release candidate 0.94.0-rc2*). The first-cut program is the one exception, changed on this record's branch by the owner's decision OD-1 (safe Z 35 mm): it is the nightly's program with 55 rapid lines changed (*The first-cut program after OD-1*). **That change is not in the 0.94.0-rc2 tag**; it is on this record's branch (pull request #1310) until that is merged, which the owner decided on 31 Dec 2026 (OD-7).
- **Release candidate covered:** not built yet. Steps PRE-03 and PRE-03a repeat the comparison on its commit before anything runs on the machine.
- **Open items:** adds OI-2378 (the first-cut Finish tool-load warning), and adds and closes OI-2380 (the firmware 1.1.4 confirmation, waived by OD-5) and OI-2379 (the first-cut tool's stick-out against safe Z 45, settled by OD-1). Names OI-2152, OI-992, OI-933, OI-2144 and OI-2154 as still open. See *Open items* below.
- **Raw evidence:** [archive/0776-z1-gates-4-5-carry-over](../archive/0776-z1-gates-4-5-carry-over/README.md): the comparison output, the scripts that made it, the firmware diff and the simulation and posting logs.

Generated G-code is the user's to verify before it is run on a machine (NFR-12). This record says what was compared and what was observed. It does not verify any program as safe, for the owner's Makera Z1 or any other machine. Every program is read before it is run.

## Decision

Accepted by the owner on 31 Dec 2026:

1. **Nine air-cut results carry over from 0.55.** `sphere`, `cone`, `groove`, `cone_held_tabs`, `drilling`, `cone_axial`, `cone_axial_lead`, `cone_indexed` and `swarf` are not air cut again. Their Z1 programs differ from the programs that ran on the machine only in comment lines and in F words, and no F word is higher (*The Z1 programs against 0.55.0*). The carry-over holds only if the release candidate has the same programs as the nightly analysed here. For 0.94.0-rc2 that was checked on 31 Dec 2026 (*The release candidate 0.94.0-rc2*); steps PRE-01a, PRE-03 and PRE-07 check it again on the day, on the installed candidate.
2. **Three programs are air cut:** `lobed` (every cutting position moved), `face_flow` (new stay-down links, and never air cut; the owner may strike it, decision OD-3) and the first-cut program (a new program).
3. **Gate 5 is run in full** on the stepped first-cut part. It has never passed: the 0.55.0 result was partial and waived for that release only ([decision 0653](0653-verification-report-for-release-0-55-0.md)), and OI-2152 is the repeat.
4. **Firmware 1.1.4.** The machine facts measured on firmware 1.1.2 and 1.1.3 are carried over on the evidence of the source diff (*Firmware 1.1.3 to 1.1.4*): no code that reads or runs G-code changed. The shipped binary cannot be compared with the source, and the safe-practice checklist asks for the recheck on any firmware other than 1.1.2 or 1.1.3, so a short confirmation on the machine was offered (Part FW). **The owner waived it on the basis of the diff** (decision OD-5, 20 Dec 2026). Part FW is not run, and the first program run on 1.1.4 is the `lobed` air cut.
5. **The first-cut setup's clearance is 35 mm** (the owner's decision OD-1, 19 Dec 2026): a safe cylinder and safe Z of 35 mm, with 35 mm as that setup's own minimum clearance. The Z1 profile's 45 mm is a conservative limit for the chuck fully open and stays the default for every other project. At 35 mm tool 104 fits under the Z travel at its library stick-out, and the project posts with nothing to acknowledge. The first-cut program changes in its rapid heights only and goes through gates 1 to 3 again before its air cut.
6. **This record is the test protocol and the test record.** Its *Verification* section is filled in at the computer and at the machine. The release's verification report cites it.
7. **0.94.0-rc2 is covered by the analysis, the first-cut program apart.** Items 1 to 4 hold for 0.94.0-rc2 unchanged: its programs are the ones analysed, and a build of its commit posts them. The first-cut program of item 5 is not in that tag. The program that is air cut and cut is the one the installed candidate posts from this record's first-cut project (safe Z 35), and it is run only after gate 3 has passed on it (step PRE-02a). The owner decided on 31 Dec 2026 that pull request #1310 is merged (OD-7), so a candidate cut after the merge holds that project.

## Context

- The verification plan (section 6) gives five gates for G-code. Gates 1 to 3 are automated and ran in CI on the nightly commit (`CI required checks` green; the five shares of *Gate 3 (LinuxCNC simulator)* green), and again on the 0.94.0-rc2 commit in its merge-queue run (*The release candidate 0.94.0-rc2*). Gate 4 is an attended air cut on the Z1 with no tool and no material. Gate 5 is a first cut in soft material, compared with the simulated part.
- "A change to a post-processor or kinematics model sends affected programs back to gate 1" (verification plan section 6). A program whose motion is unchanged has not been affected.
- 0.55.0 is the baseline. Its gate 4 ran all ten reference programs on firmware 1.1.3 (rc2, 11 to 14 Nov 2026), re-timed four of them and air cut the first-cut program of the time (rc3, 16 to 22 Nov 2026). The record is [archive/0653-release-0-55-verification](../archive/0653-release-0-55-verification/README.md).
- [Decision 0692](0692-a-move-timed-for-the-shift-from-writing-a.md) set the precedent for 0.55.1: its programs differed from 0.55.0 in F words only, none higher, and the 0.55.0 air cut was carried over.
- 204 commits lie between 0.55.0 and the nightly. The first-cut part changed from a cone to stepped cylinders ([decision 0680](0680-the-gate-5-reference-part-is-a-stepped-cylinder.md)).

## The Z1 programs against 0.55.0

### Method

1. The committed Z1 programs (`testdata/golden/reference/*_makera-z1.nc` and `testdata/golden/first_cut/first_cut_makera-z1.nc`) were taken from git at `app-v0.55.0`, `app-v0.55.1` and the nightly commit.
2. `v0.55.0-rc3` and `app-v0.55.0` were compared first: no difference in the programs, the posts or the Z1 tools. So the 0.55.0 programs are the programs that ran on the machine.
3. Each pair was classified by `classify.py` (in the evidence folder): comment lines apart, are the two programs the same block for block except for F words? If not, what moved? It also compares the move counts, the range of every axis, the A travel and the safe Z.
4. The nightly's own release archive (Linux, `openchuck-cli` 0.92.0, commit `11814e8`, no uncommitted changes) posted all twelve reference projects with the Makera Z1 post. Every program is the committed one, the version line and the operation comment lines apart, and every one reports "replay matches the toolpath".
5. Each program was timed with the firmware feed model of [decision 0647](0647-the-z1-turns-a-at-most-1800-deg-per-min.md) (`docs/archive/0647-z1-a-limit/fwtime.py`, A limit 1800 deg/min).

### Result by program

Every program has two more lines than at 0.55.0: the notice comment is wrapped from two lines into four so that no line is longer than 63 characters ([decision 0656](0656-post-line-length-limit.md)). That is the "comments" column.

| Program | Code lines | What differs from 0.55.0 | Fed time by the firmware model, 0.55.0 / nightly | Class |
| --- | --- | --- | --- | --- |
| `sphere` | same | Comments. F on 346 fed blocks, each 0.1 lower | 126.3 / 126.3 s | F words only, none higher |
| `cone` | same | Comments. F on 536 fed blocks, each 0.1 lower | 183.6 / 183.7 s | F words only, none higher |
| `groove` | same | Comments. F on 470 fed blocks, each 0.1 lower | 182.2 / 182.3 s | F words only, none higher |
| `cone_held_tabs` | same | Comments. F on 895 fed blocks, each 0.1 lower | 265.2 / 265.2 s | F words only, none higher |
| `drilling` | same | Comments. F on 1 block, 0.1 lower | 19.8 / 19.8 s | F words only, none higher |
| `cone_axial` | same | Comments. F on 224 fed blocks, 0.1 to 1.1 lower (0.09 % at most) | 235.7 / 235.8 s | F words only, none higher |
| `cone_axial_lead` | same | Comments. F on 604 fed blocks, 0.1 to 1.1 lower (0.09 % at most) | 248.3 / 248.4 s | F words only, none higher |
| `cone_indexed` | same | Comments. F on 168 fed blocks; 124 of them more than 0.1 lower, the largest F1128.1 to F1106.0 (2.0 % lower) | 34.8 / 34.8 s | F words only, none higher |
| `swarf` | same | Comments only | 94.4 / 94.4 s | Identical code |
| `lobed` | same count (1802 fed blocks) | **Every cutting position moved.** Block for block the tool tip is 0.35 mm away in the part's frame at the median, 0.68 mm at most. X now 0.000 to 20.000 (was -0.330 to 20.331), Y ±2.893 (was -2.915 to 2.923), lowest Z 9.076 (was 8.994), A 14.057 to 3614.057 (was 16.949 to 3616.427) | 138.6 / 138.4 s | **Motion changed** |
| `face_flow` | 1528 fed blocks become 1522; 10 rapids become 4 | **Six of the seven links between the eight passes now stay down as fed moves:** four A-only moves and two Y-and-A moves (for example `A91.102 F599.8`). The seventh lifts to Z 22, turns A by a rapid and plunges again. Largest F 476.2 becomes 599.8 | 111.8 / 64.3 s | **Motion changed** |
| first cut | 15,966 lines become 12,896 | **A new program:** the stepped part, one tool where there were two, roughing links changed | 3163.6 / 2922.3 s fed | **New program** |

For the nine programs in the first rows the move counts, the range of X, Y, Z and A, the A travel and the safe Z (45) are unchanged, block for block.

### Why each thing changed

| Change | Cause |
| --- | --- |
| The notice comment wrapped (all programs) | #840, the post's line-length limit of 63 characters |
| F words 0.1 lower (all F-word programs) | #1007: an F word is rounded down to four significant figures, never up |
| `cone_axial`, `cone_axial_lead`: up to 1.1 lower | #939 (in 0.55.1, [decision 0692](0692-a-move-timed-for-the-shift-from-writing-a.md)) |
| `cone_indexed`: up to 22.1 lower | #1082 (decision 0692, amendment 3) |
| `lobed` positions | #1194: the pass ends at the ends of the part and the contact points are placed differently |
| `face_flow` links | #1185 and #1214: links between neighbouring passes stay down |
| First cut | #845 (the stepped part, decision 0680), then #1188 and #1275 (roughing links). The fed moves are the same in number as when the stepped part was built (Rough 10,730, Finish 853); only the rapids between roughing passes changed (537 then, 1262 now) |

No post template change alters a motion word: for the reference jobs the Z1 post's output changed only in the wrapped comment. The Z1 machine profile changed only in its file-format number. Tool 104 gained a stick-out value in the library (29.3 mm), which changes a warning and no program.

### The programs to be run

Facts the protocol quotes (`program-facts.txt` in the evidence folder): `sphere`, `lobed` and `face_flow` as the nightly posted them, and the first-cut program as it is after OD-1 (safe Z 35), posted by the nightly's CLI from the changed project. The release candidate's programs must show the same (step PRE-07).

| | `sphere` (not run: Part FW waived) | `lobed` | `face_flow` | first cut |
| --- | --- | --- | --- | --- |
| Lines | 742 | 1822 | 1542 | 12,896 |
| Rapids / fed moves | 3 / 722 | 3 / 1802 | 4 / 1522 | 1274 / 11,583 |
| Tool lines | `M5`, `T1 M6`, `S12000 M3` | the same | the same | `M5`, `T1 M6`, `S10000 M3`; `S10000 M3` again at line 12,026 |
| First rapid | `G0 X-10.000 Y0.000 Z45.000 A0.000` | `G0 X0.000 Y-2.816 Z45.000 A14.057` | `G0 X21.518 Y0.172 Z45.000 A101.692` | `G0 X70.469 Y0.000 Z35.000 A135.000` |
| Rapid down, then plunge | `Z12.000`, `G1 Z4.177 F150.0` | `Z14.230`, `G1 Z9.748 F150.0` | `Z21.999`, `G1 Z14.788 F149.9` | `Z25.618`, `G1 Z23.761 F300.1` |
| X range | -10 to 10 | 0 to 20 | 21.518 to 60.223 | 70.093 to 95.912 |
| Y range | 0 | -2.893 to 2.893 | 0 to 1.212 | 0 |
| Lowest Z (fed) | 4.177 | 9.076 | 8.983 | 5.000 |
| A range | 0 to 3600 | 14.057 to 3614.057 | 64.628 to 216.849 | -166.419 to 6120 |
| Largest F | 464.0 | 542.5 | 599.8 | 865.2 |
| `G92.4 A0 S0` lines | 1 | 1 | none | 21 |
| Safe Z (every full retract) | 45 | 45 | 45 | 35 |
| Time on the setup sheet | 2:13 | 2:25 | 1:09 | Rough 1:03:00, Finish 3:39, 1:06:39 in all |
| End block | `G0 Z45.000`, `G92.4 A0 S0`, `M5`, `G53 G0 Z-3`, `G28`, `M2` | the same | the same without the `G92.4` line | as `sphere`, with `G0 Z35.000` |

Two things in the first-cut program that a reader will notice:

- **Rapids go below the stock's surface.** 1274 rapids, the lowest at Z 6.037, where the stock's corners reach 24.7 mm from the axis. They re-enter space that roughing has already cleared. The 0.55.0 program did the same (lowest rapid Z 6.003) and was cut at rc3. The check is the simulation (step PRE-11): it fails if a rapid removes material.
- **Unwinds below the safe Z.** 19 of the 21 `G92.4 A0 S0` lines come between roughing layers, after a lift to a link height between Z 19.5 and Z 25.6, not after a full retract. The 0.55.0 program that ran at rc3 did the same.

Posting `drilling` and `face_flow` needs an acknowledgement: each stops at a possible-collision warning until it is acknowledged (`post-warnings.log`). The first-cut project needed one too until OD-1 (its tool's stick-out, below); it now posts with none.

### Two findings on the first-cut program

1. **Safe Z against tool 104, settled by OD-1.** As the nightly builds it, the program rapids at Z 45. The tool library gives tool 104 a stick-out of 29.3 mm, and with that the tip can rise only 42.7 mm above the axis before the Z travel ends. With a stick-out of L mm the machine Z at a safe Z of S is -73.000 + L + S, which must stay below the -1.0 soft limit ([decision 0649](0649-the-z1-profile-takes-the-firmware-1-1-3-measurements.md), Verification). At S 45, L must be 27 mm or less, so the project posted only with the warning acknowledged. At rc3 the safe Z was lowered to 35 after the air cut, so the program cut was not the program air cut. The owner's decision (OD-1): the setup's clearance is 35 mm. At S 35, L may be up to 37 mm, the library's 29.3 mm puts the collet face at machine Z -8.7, and the warning is gone. See *The first-cut program after OD-1*.
2. **A tool-load warning on Finish, not recorded anywhere.** `openchuck-cli simulate` on the first-cut project (the nightly's, and the same after OD-1) warns that 26 stretches of the Finish path have a cut section above the 6.35 mm² limit; the heaviest is 13.09 mm² at X 70.309, with 19.71 mm of the 25 mm flute in the material (`first-cut-simulate.log`). The cutting moves are the same as when the stepped part was built; the warning arrived later with the tool-load check. From the G-code: roughing starts its turn beside the held stock at A 60 (X 70.104) and finishing starts its turn at A 194 (X 70.093), and both move along X as they turn, so over its first turn the finishing pass runs up to 0.73 mm nearer the held stock than roughing reached at the same angle. It takes a thin slice the full height of the groove beside the tab, at X 68.5 to 72. That is not at any measuring station. The other simulation figures are as the instructions expect (most material left 0.50 mm, deepest overcut 0.046 mm). Whether a single-flute 3.175 mm tool should take a slice 19.7 mm high in tooling board was the owner's call: accepted for tooling board (decision OD-2, OI-2378).

### The first-cut program after OD-1

The change is to the committed project only: the first-cut setup file gains a clearance of radius 35 mm and safe Z 35 mm, and a minimum clearance radius of 35 mm set for this setup (the CLI's `setup "Setup 1" --clearance 35,35 --min-clearance 35`; with the clearance alone the setup is flagged, because the safe cylinder is inside the machine's 45 mm minimum). The Z1 profile is not changed, so no other program changes.

| | Before (the nightly) | After OD-1 |
| --- | --- | --- |
| Setup check | no problems found | no problems found |
| Posting | stops at the Tool length warning until acknowledged | writes with nothing to acknowledge |
| Lines; rapids / fed moves | 12,896; 1274 / 11,583 | the same |
| Fed moves (every `G1` and its F word) | | unchanged, line for line |
| Full retracts | 5 x `G0 Z45.000`, and the first rapid at Z45.000 | 5 x `G0 Z35.000`, and the first rapid at Z35.000 |
| Roughing link rapids | | 49 of them move by 0.001 or 0.002 mm, 46 up and 3 down (for example 31 x `G0 Z19.741` become `G0 Z19.742`) |
| Operation comments | about 3782 s, about 227 s | about 3780 s, about 219 s |
| Setup-sheet times | 1:03:02, 3:47, 1:06:49 | 1:03:00, 3:39, 1:06:39 |
| Simulation | most left 0.5018 mm, deepest overcut 0.0457 mm, Finish tool-load warning | the same figures and the same warning |

55 program lines change in each of the two golden programs (Makera Z1 and LinuxCNC), all of them `G0` lines, and the two operation comments. Why the link rapids move by a thousandth or two was not traced; they are rapids in space roughing has already cleared, and the simulation result is unchanged.

What 35 mm rests on: the stock is 35 mm square, so its corners are 24.7 mm from the axis and the tool passes 10.3 mm above them at safe Z. The chuck grips the stock's own section, so its jaws are not opened wider than the stock needs, where the profile's 45 mm assumes them reversed and fully open. The software does not know the chuck's or the tailstock's real shape: the clearance over them at Z 35 is checked on the machine by hand before the air cut and before the cut (steps MS-10 and FC-22). The rc3 cut already ran at safe Z 35.

Because the program changed, it goes back to gate 1. Gates 1 and 2 (the golden comparison at 1, 2 and all threads, and the replay against the toolpath) passed locally (*Verification of the first-cut change*). Gate 3, the LinuxCNC replay of its thirteen bounded chunks, runs in CI and is read at step PRE-02 on the release candidate's commit.

## The release candidate 0.94.0-rc2

Reviewed on 31 Dec 2026. The tag `app-v0.94.0-rc2` is commit `68917235db7f6478d39716724b4c8b33bf0df3bc`, the head of `main` (pull request #1349). The workspace version is 0.94.0. 15 commits lie between the `main` this record last merged (`e5f7a812`, 20 Dec) and the tag, among them changes to toolpaths (#1314, #1315, #1321, #1322, #1342) and to the tool-load check and its texts (#1313, #1340). The raw output is in the evidence folder (`rc2-review.txt`, `rc2-first-cut-simulate.log`).

| Checked | How | Result |
| --- | --- | --- |
| The Z1 programs, posts, Z1 profile, Z1 tools and reference projects | `git diff --stat 11814e879b996dce20e831335e071faa247ad6a4 68917235db7f6478d39716724b4c8b33bf0df3bc` on the paths of step PRE-03, and on all posts, machine profiles and defaults | **Nothing printed.** Every file compared with 0.55.0 in this record is byte for byte the same at rc2. The classification, the timings and the carry-over rationale stand as written |
| A build of the rc2 commit posts those programs | The nightly Linux archive of 31 Dec 2026, `openchuck-cli` 0.94.0, commit `68917235db7f6478d39716724b4c8b33bf0df3bc`, uncommitted changes: no. All twelve reference projects posted with the Makera Z1 post | Every program is the committed one, the version line and the operation comment lines apart. Every log has "replay matches the toolpath". `drilling` and `face_flow` need the acknowledgement, with the warnings step PRE-06 quotes; nothing else is blocked |
| The first-cut project of this record (safe Z 35) on the rc2 build | The same archive on the project built by this branch's `sample_projects` | Posts with nothing to acknowledge; the program is this branch's golden program, the version line apart; "replay matches the toolpath". Times 1:03:00, 3:39, 1:06:39 in all |
| The first-cut project as the rc2 tag has it (safe Z 45) | The same archive on the tag's setup file | Stops for the Tool length acknowledgement, as before OD-1; the program is the tag's golden program. **The tag does not hold the OD-1 change** |
| The branch against the tag | `git diff --stat 68917235db7f6478d39716724b4c8b33bf0df3bc HEAD -- . ':!docs'` on this record's branch with `main` merged | Four files: the first-cut setup file, its two golden programs and `apps/openchuck-cli/tests/e2e.rs`. No product code differs, so the rc2 build is the build of this branch's code |
| The simulation of the first cut | `openchuck-cli simulate` with the rc2 build | Every figure as on 18 Dec: 0.5018 mm most material left, 0.0457 mm deepest overcut, Rough 3.46 mm² with 0 stretches past the limit, the Finish warning of 26 stretches with 13.09 mm² at X 70.309. Two texts changed: the warning now says "with the tool tip at X 70.309", and the two worst points are printed as `X 98.000, Y 4.957, Z 0.653` and `X 76.007, Y -11.946, Z -1.135` (program coordinates) where the nightly printed model coordinates. Step PRE-11 quotes the new text |
| The setup sheets | The sheets of `lobed`, `face_flow` and the first cut from the rc2 build against those of 18 and 19 Dec, as text | The same but for the program hash, the two dates and the version. The project fingerprints are unchanged |
| `openchuck-cli machine` and `setup` | On the first-cut project | The values step PRE-10 quotes |
| Gates 1 to 3 on the rc2 commit | GitHub Actions | The merge-queue CI run for #1349 (52878799608, the commit that became the tag): `CI required checks` passed and all five shares of *Gate 3 (LinuxCNC simulator)* passed; its one job that did not finish is a cancelled macOS build. The CI run on the push to `main` (52884161055) passed; gate 3 does not run on a push. The nightly long tests and the 13 one-hour fuzz targets passed on this commit (run 52939383239; its Windows beta-toolchain job and the coverage run were still running when this was written) |
| Gate 3 on the first-cut program at safe Z 35 | GitHub Actions on pull request #1310 | **Not run.** The pull request is a draft, and the heavy jobs skip on a draft. Step PRE-02a stops the first-cut air cut until it has passed |
| The Release workflow for the tag | Run 52960197364 | **Failed at the Release gate, before anything was built or published**: `cargo xtask changelog check-release 0.94.0` found one entry still under *Development version* (the entry of #1349, merged after the release notes of #1344). The gate's LinuxCNC replay step did not run. No rc2 archive or installer exists. The run for `app-v0.94.0-rc1` (a tag since removed) failed in its Windows archive build |
| The firmware | `git ls-remote` on `github.com/MakeraInc/MakeraZ1Firmware` | `v1.1.4` (`a9918d95`) is still the newest tag and the head of `main`. *Firmware 1.1.3 to 1.1.4* stands |
| The documents this protocol leans on | `git diff` from the nightly to the tag | The safe-practice checklist, the air-cut procedure, the gate 4 and 5 instructions, `docs/releasing.md` and `docs/reference-jobs.md` are unchanged. The verification plan gained OP-30 and a clause in OP-14; neither touches gates 4 and 5. OI-2373, opened since, is about the checklist's wording on the assumed stick-out (the checks use a tool's own stick-out where the library gives one, as tool 104's does) and changes no step here |

What follows from it:

1. **The nine carry-overs and the three air cuts are as decided.** Nothing in the analysis changes for 0.94.0-rc2.
2. **There is no rc2 build to install.** The only build of the rc2 commit is the nightly of 31 Dec 2026 (`openchuckcam-nightly-20261231-68917235d-...`), which the next nightly replaces once `main` moves. A candidate that can be published needs a new commit on `main` (the changelog entry moved into the 0.94.0 section), so a further candidate follows rc2 in any case.
3. **The first-cut change has to reach the candidate, or be tested beside it** (OD-7; the owner chose the merge). The protocol is written so that either works: Part PRE runs from a checkout that holds this record, checks that its code is the candidate's (PRE-01a), and posts with the installed candidate.
4. **The program hashes are fixed for version 0.94.0.** The version line is the only line that names the build, so any 0.94.0 candidate with these programs gives the hashes in the table *Program files*.

## What carries over, and why

| Item | The 0.55 evidence | Why it carries over | What would void it |
| --- | --- | --- | --- |
| Positions, clearances, end states and A direction of `sphere`, `cone`, `groove`, `cone_held_tabs`, `drilling`, `cone_axial`, `cone_axial_lead`, `cone_indexed` and `swarf` | rc2 gate 4: all ten programs ran, motion as simulated, no alarm, no refused line | Every motion word is the same, block for block. The machine is sent to the same positions in the same order | PRE-03 finds a changed program; a change to the Z1 profile or post |
| Timing of those nine | rc2: ratios 0.97 to 1.10. rc3: `sphere` 127 s, `groove` 185 s, `cone_held_tabs` 266 s, `cone_axial` 467 s | F words are 0.1 lower (at most 1.1, and 22.1 on 124 short blocks of `cone_indexed`). The firmware model moves by 0.1 s at most on any program. A lower F cannot make a block shorter in time, so the 7 ms block-time floor is not approached | An F word higher than at 0.55.0 |
| The wrapped notice comment | All programs ran with comment lines | A comment line causes no motion. The lines are now shorter than the firmware's 63-character cut (OI-933), where the two old lines were 76 and 82 characters, longer than the firmware source says it keeps | None |
| Tool change `M5`, `T<n> M6` with a real tool; `G28` end position | Owner's test, 14 Nov 2026 (OI-41, closed) | The post's tool-change and end lines are unchanged. The first-cut program now has one tool change where it had two | The first-cut program's tool lines differ from `M5`, `T1 M6`, `S10000 M3` (PRE-07) |
| Machine facts in the Z1 profile: travel, feed limits, A at most 1800 deg/min, safe Z 45, collet face 73.000 mm above the axis at machine Z 0, rotary reference, spindle range, 7 ms block time | Decisions 0647, 0649 and 0651, measured on firmware 1.1.3 | Facts of the machine, not of the software. The profile's values are unchanged | Firmware 1.1.4 behaving differently in an air cut of Part AC; the rotary module or chuck changed |
| SP-12 conventions (A direction, the `G92.4` unwind, the feed rule, `G93` ignored) | Hold on 1.1.2 and 1.1.3 | No firmware source that implements them changed in 1.1.4. The recheck on the machine is waived by the owner (OD-5) | An air cut of Part AC shows otherwise |
| A-only moves with F above 1200; the block-rate result | 14 Nov 2026 | Controller behaviour; no program now has a higher F | None |

**Not carried over, and run in this record:**

| Item | Why |
| --- | --- |
| `lobed` air cut | Every cutting position moved, by up to 0.68 mm. It is the one reference program that moves X, Y, Z and A together, and its timing was not re-run at rc3 (step B-05 was skipped) |
| `face_flow` air cut | New fed links, among them A-only moves; the program was never air cut (it was not one of the ten). Owner's choice (OD-3) |
| First-cut air cut | A new program, and changed again by OD-1. The 0.55.0 air cut was of the cone program |
| Gate 5 | Never passed. The part, the tool plan and the measuring method are new (decision 0680, OI-2152) |

**Offered and waived:** the firmware 1.1.4 confirmation on the machine (Part FW). The checklist's rule asks for it and the binary cannot be checked against the source; the owner waived it on the basis of the diff (OD-5, 20 Dec 2026).

**Not in this record:** the short-block slowdown check on the Z1 (issue #693, OI-992), which is a separate release check with its own programs; and the issues labelled owner-to-check, which the owner resolves before the release.

## Firmware 1.1.3 to 1.1.4

Source: `github.com/MakeraInc/MakeraZ1Firmware`, tags `v1.1.3` (`8ae81f3b`, 21 Oct 2026) and `v1.1.4` (`a9918d95`, 18 Nov 2026, the head of `main`). The whole difference is four files, seven lines added and four removed (`firmware-1.1.3-to-1.1.4.diff`). Makera's note in `version.txt`: "Optimization: Fix memory leak issues to improve stability."

| File | Change | What it does |
| --- | --- | --- |
| `src/libs/Kernel.h` | `VERSION "1.1.3"` becomes `"1.1.4"` | The version text |
| `src/libs/Kernel.cpp`, `read_Factory_data` | `memcpy(factory_set, &i2c_buffer[2], size)` becomes `memcpy(..., sizeof(FACTORY_SET))` | `size` was the structure's 4 bytes plus 4. The old line copied 8 bytes into a 4-byte allocation, so it wrote 4 bytes past it at start-up. The 4 bytes that are the factory settings (machine model and function bits) are copied as before |
| `src/modules/utils/player/Player.cpp` | `queue_storage[14336]` becomes `[14560]`; the queue's item-size argument 64 becomes 65 | The queue of G-code lines waiting to run has 224 items of 65 bytes (64 of text and a flag), which is 14,560 bytes. The old storage was 224 bytes short, so the last items of the queue lay past the end of the array. The item-size argument is not used by the queue's code |
| `version.txt` | The 1.1.4 note | Text |

**What did not change.** No file of the motion planner, the feed calculation, the A-axis handling (`G92.4`, the 1800 deg/min cap when the 4th-axis function bit is set), the soft limits, `G28`, the tool change, the tool-length measurement, the probe or the G-code parser. `Player.h` is unchanged: a line is still stored with `strncpy(..., 63)`, so the 63-character cut (OI-933) stands and the post's limit of 63 is still right.

**Reading.** Both faults are in 1.1.2 and 1.1.3 too, the versions every Z1 fact in this project was measured on. The fix removes two writes outside their memory. It should not change how a program runs. The owner's expectation, that the change does not affect the testing, agrees with the source.

**Limits of that reading, which is why Part FW was offered:**

1. The source cannot be matched to the binary on the machine. `FirmwareBin/lpc1768.bin` in the repository is still the 1.1.2 binary, and the ESP32 firmware, which holds the file and feeds the lines, is closed.
2. On 1.1.3 the line queue could write past its storage whenever more than about 220 lines were waiting, which a program of any length can cause. What sat in the 224 bytes after it is not known from the source (the link order is not in the repository). Anything that depended on that damage could behave differently on 1.1.4. Two open observations are candidates, as hypotheses only: the cost of blocks shorter than 5 ms and the refusal of the whole 28,000-line block-rate file (OI-2144). Neither is tested here.
3. The owner-accepted safe-practice checklist (section 1) and the air-cut procedure say that on a firmware other than 1.1.2 or 1.1.3 the SP-12 conventions and `G93` are rechecked before anything else.

Part FW would have met point 3 with the SP-12 program (about 10 minutes of motion) and one unchanged program, `sphere`, as a timing control against the 127 s measured on rc2 and rc3. The owner waived it on 20 Dec 2026 on the basis of the diff (OD-5), with these limits stated. What the session still shows on 1.1.4, without Part FW: the three air cuts show the direction A turns, that nothing moves at a `G92.4 A0 S0` line, and run times within 10 % of the setup sheets, which the feed rule decides. A difference in any of these stops the session (the stop rule). `G93` is not tested; the Z1 post never writes it.

## Owner decisions before the machine session

Each had a proposed default. The owner answered OD-1 to OD-4 and OD-6 on 19 Dec 2026 and OD-5 on 20 Dec 2026. OD-7 was raised by the review of 0.94.0-rc2 on 31 Dec 2026 and answered the same day. All seven are decided.

| ID | Question | Proposed default | Owner's decision, date |
| --- | --- | --- | --- |
| OD-1 | Tool 104's stick-out against safe Z 45 for gate 5 (OI-2379) | Fit it at a measured 22.0 to 26.0 mm from the collet face and cut the air-cut program unchanged, with the posting warning acknowledged. The alternative, a lower safe Z in the project, makes a new program that goes through gates 1 to 4 again | **Move the Z height to 35 mm; 45 mm is a conservative limit assuming a fully open chuck.** 19 Dec 2026. Applied to the first-cut setup (clearance radius and safe Z 35, minimum clearance 35 for that setup); the Z1 profile's default stays 45. The tool is fitted at the library's stick-out, 29.3 mm |
| OD-2 | The Finish tool-load warning (OI-2378) | Accept it for this cut in tooling board, hold the feed override at the controller's lowest setting through the first turn of Finish (step FC-33), and record what the cut sounded like there. The alternative is a project change and gates 1 to 4 again | **Accept for tooling board.** 19 Dec 2026. Step FC-33 keeps the override at 50 % through the first turn of Finish and records the cut there |
| OD-3 | Is `face_flow` air cut? | Yes: 1 minute 9 seconds, and it is the only reference program with the new stay-down links | **Yes.** 19 Dec 2026 |
| OD-4 | Feed override for the first run of a program that has not been air cut (`lobed`, `face_flow`, first cut) | The checklist asks for 10 % or less. Default: the controller's lowest setting for the first 20 lines, then 100 % if nothing is unexpected, with the setting recorded | **The lowest that Makera offers is 50 %.** 19 Dec 2026. First runs start at 50 % for the first 20 lines, then 100 % if nothing is unexpected. This is a standing deviation from the safe-practice checklist's "10 % or less", recorded here; the checklist itself is not edited in this change |
| OD-5 | Part FW (firmware confirmation) | Run it. To waive it, write the reason here; the firmware analysis above is then the only evidence for 1.1.4 | **Waive on the basis of the diff.** 20 Dec 2026, after asking on 19 Dec what it involves. Part FW is not run; `sphere` is not run. The source diff is the evidence for 1.1.4, and the checklist's recheck on a new firmware is waived by the owner for this release's session |
| OD-6 | G54 Y and Z for gate 5 | Measure the axis at the middle of the part with the probe on the 10 mm rod, at A0 and A180, and set G54 Y and Z from it (steps FC-05 to FC-11, about 25 minutes). The rc3 values are compared, not reused. The alternative, Makera's own routine alone, left the axis 0.067 mm from work Z 0 at the part at rc3, which is more than the ±0.05 mm limit on a radius | **As proposed.** 19 Dec 2026 |
| OD-7 | The first-cut change (safe Z 35, OD-1) is not in the 0.94.0-rc2 tag. Which commit is released and tested? | **Merge pull request #1310 and cut the next candidate from that `main`.** A further candidate is needed anyway, because the rc2 release run stopped at its gate. The release's own tree then holds the first-cut project and program that were cut, and its merge-queue run is their gate 3. The other way: test 0.94.0-rc2 as tagged, with the first-cut project from this record's branch (PRE-01a then lists four files, and PRE-02a reads gate 3 on the pull request). The release's tree would then keep the safe Z 45 first-cut program, which was not cut | **Merge pull request #1310.** 31 Dec 2026: the owner accepted this record and asked for the pull request to be taken up for merging. A candidate cut from `main` after the merge holds the change, and step PRE-01a then prints nothing |

## Alternatives considered

- **Air cut all twelve programs again on the release candidate.** About 40 minutes more at the machine for nine programs whose every motion word is unchanged. It would show nothing the comparison does not. It stays the fallback for any program that step PRE-03 finds changed.
- **Carry `lobed` over as well.** Rejected: its positions moved by up to 0.68 mm, and gate 4 is a check of motion. The envelope is nearly the same, but "nearly the same motion" is not what ran on the machine.
- **Run the firmware confirmation on the machine** (Part FW, the default first offered for OD-5, because the binary cannot be compared with the source and the owner-accepted checklist asks for the recheck). Not chosen: the owner waived it on the basis of the diff, which changes no code that reads or runs G-code.
- **Keep safe Z 45 and fit tool 104 shorter** (the default first offered for OD-1). Not chosen by the owner: 45 mm is a conservative figure for a fully open chuck, and a tool fitted 22 to 26 mm out for a 19.7 mm deep cut leaves little room above the stock.
- **Lower the Z1 profile's default safe Z to 35.** Not done: the owner's reason is about this set-up (the chuck closed on a 35 mm stock). A profile change would move the retract height of all eleven reference programs and void the nine carry-overs. It is the owner's to ask for if 35 mm is meant as the machine's default.
- **Reuse the G54 Y and Z set at rc3.** Rejected: the Z value belongs to the probe as it sat in the collet that day. Measuring the axis again at one station takes 25 minutes and removes the assumption.
- **A protocol document of its own at the `docs/` root.** The rule is that verification notes live in the task's decision record and raw evidence in `docs/archive/` (AGENTS.md, "Verification notes and raw evidence"), so the protocol and the record are this record's Verification section.

## Consequences

- The first-cut project's setup file and its two golden programs change (OD-1), with the end-to-end test that builds and checks them (`apps/openchuck-cli/tests/e2e.rs`). No product code, post or machine profile changes.
- The first-cut project now posts without `--acknowledge-collision-warnings`. The step-by-step gate instructions (W4, P2) and `docs/reference-jobs.md` describe the older state; the reference-jobs page is updated in this change and the instructions stay with OI-2154.
- When the session has run, its results are written into this record and its evidence added to the folder. On a gate 5 pass OI-2152 closes. OI-2380 is closed by the owner's waiver (OD-5). The safe-practice checklist and the air-cut procedure still ask for the SP-12 recheck on a firmware other than 1.1.2 or 1.1.3; they are owner-reviewed documents and are not edited here. The waiver is a recorded deviation from them for this session (*Deviations*), and whether they should name 1.1.4 after it is the owner's to say (noted with OI-2154).
- The release's verification report (work breakdown slice 20 item 13) cites this record for gates 4 and 5, and the release checklist's line "The Makera Z1 air cut has been run" (`docs/releasing.md`) is answered by it.
- The step-by-step gate instructions are not edited here (OI-2154). Where they differ from this record's protocol, the protocol has the current values.

## Verification

### How to use this protocol

- Work through the parts in order. Do one step at a time. Each step says what to do, what to expect and what to write down.
- Write the result of every step in its **Recorded** cell: the value asked for, then one of **passed**, **failed**, **waived** (with who waived it and why), **not run** or **not applicable**. Do not leave a cell empty.
- A command in `code` is typed exactly as shown, in the Makera Controller's console (machine steps) or in PowerShell at the root of the checkout (computer steps). Text in `<angle brackets>` is replaced with your own value.
- Save the controller's console log for every machine step that sends a command. The `[PRB:...]` lines are the measurements.
- **Stop rule.** Stop at the first of: motion you did not expect, an alarm, a refused or cut-off line, a soft-limit message, a result outside its limit, or anything else unexpected. Press feed hold or the stop button, wait until everything is still, and fill in a row of the *Stops and findings* table. Do not go on to the next part. A pass from before the stop is not reused for the program that stopped.
- To clear a halt, send `M999` or `$X`, then home the machine.
- The protocol does not spell out two things, because they are Makera's own: how to use the Makera Controller (connect, upload a file, start it, jog, feed hold, feed override, the console), and Makera's 4-axis set-up routine that sets G54 (the owner's choice, OI-917). The operator must already be able to do both.

**What you need.** The Makera Z1 with the 4th-axis module, chuck and tailstock; the Makera 3D Probe; tool 104 (Z1 O-flute 3.175 x 25, single flute, flat end) and its collet; a ground 10 mm rod at least 110 mm long; a tooling-board block 35 x 35 x 100 mm; a 0 to 25 mm micrometer (0.01 mm or better); a caliper (0.01 mm); a stopwatch or a phone filming with sound; tape for a jaw; eye and ear protection and dust extraction or a mask; a computer with the release candidate installed and, with Rust 1.97.0, a checkout of the commit that holds this record (step PRE-01a).

**Time.** Part PRE about 1 hour. Part MS 20 minutes. Part FW is waived. Part AC 1 hour 40 minutes (the first-cut air cut is 67 minutes). Part FC about 4 hours (axis check 25 minutes, set-up 40 minutes, the cut 67 minutes or more, measuring 75 minutes).

### Session flow

```mermaid
flowchart TD
    PRE["Part PRE: at the computer.<br/>Build, programs, comparison, reading, simulation"] --> same{"PRE-01a to PRE-03a: the candidate, its gate 3<br/>and the programs analysed in this record?"}
    same -- no --> redo["Stop. Classify the changed programs again<br/>and amend this record"]
    same -- yes --> MS["Part MS: start of each machine session.<br/>Checklist, firmware version, G54"]
    MS --> AC["Part AC: air cuts, no tool, no material.<br/>lobed, face_flow, first cut.<br/>(Part FW, the firmware confirmation, is waived: OD-5)"]
    AC --> acok{"First-cut air cut passed?"}
    acok -- no --> stop2["Stop. No gate 5 with this program"]
    acok -- yes --> FC["Part FC: gate 5.<br/>Axis check, stock, work zero, tool,<br/>cut, probe, micrometer"]
    FC --> RES["Results, deviations, sign-off"]
```

### Record header

| Item | Record |
| --- | --- |
| Operator; dates of the computer part and of each machine session | |
| Release candidate: version, tag, commit, build date, how installed (PRE-01) | |
| Workflow run that built it (Release; or Nightly build, for a nightly archive of the candidate's commit) and the archive's file name | |
| Checkout used for Part PRE: branch and commit (PRE-01a) | |
| Controller firmware / ESP32 firmware (MS-03) | |
| How files reach the machine (WiFi upload or USB) | |
| Makera Controller version | |
| Chuck and jaws fitted; tailstock fitted for Part FC | |
| Owner decisions OD-1 to OD-7 filled in on | |

### Part PRE: at the computer

Run in PowerShell at the root of a checkout of the commit that holds this record (step PRE-01a); `HEAD` in the commands is that commit. The programs are posted by the installed release candidate, not by the checkout. A failure here stops everything: no machine session until it is resolved.

| Step | Do | Expect | Recorded |
| --- | --- | --- | --- |
| PRE-01 | Open the release candidate. Choose **Help > About OpenChuckCAM**, press **Copy build information** and paste it into the record header. In a terminal run the installed `openchuck-cli --version` | The same text from both. The version and commit are the release candidate's (for 0.94.0-rc2: `OpenChuckCAM 0.94.0`, commit `68917235db7f6478d39716724b4c8b33bf0df3bc`). **Uncommitted changes: no**. The About window shows the notice that generated G-code must be verified by the user | |
| PRE-01a | The checkout against the candidate (block *PRE-01a commands* below; `<commit of PRE-01>` is the 40-character commit from PRE-01). Write the branch and the commit of the checkout in the record header | The second command prints `0`: the checkout contains the candidate's commit. The third prints **nothing** (the candidate already holds this record's first-cut change), **or exactly four files** (it does not, as with 0.94.0-rc2): `apps/openchuck-cli/tests/e2e.rs` (69 changed lines: 53 added, 16 removed), `testdata/golden/first_cut/first_cut_linuxcnc.ngc` (114: 57 added, 57 removed), `testdata/golden/first_cut/first_cut_makera-z1.nc` (the same) and `testdata/projects/first_cut/setups/99cdebaf-7021-42c1-82f4-1d7339902e4c.toml` (7 added; git may shorten this path with `...`). Write down which. If the second command prints `1`, or the third lists any other file: stop. The checkout's code is not the candidate's; get the checkout named on this copy's first page, or a copy of this record made for the candidate | |
| PRE-02 | Gates 1 to 3 on the candidate. On GitHub, open the commit of PRE-01 and read its checks. Gate 3 does not run on a push to `main`: read it in the CI run of the merge queue for the same commit (Actions, workflow **CI**, event `merge_group`) | `CI required checks` passed in both runs. All five shares of `Gate 3 (LinuxCNC simulator)` passed in the merge-queue run. For 0.94.0-rc2 these are runs 52884161055 (push) and 52878799608 (merge queue; that run shows one cancelled macOS build and is marked failed for it, with `CI required checks` passed). Write down the run numbers and any job that did not run and why | |
| PRE-02a | Gate 3 on the first-cut program at safe Z 35. If PRE-01a printed nothing, write "covered by PRE-02". If it listed the four files: `git rev-parse HEAD`, then on GitHub open pull request #1310 and read the checks of that commit | All five shares of `Gate 3 (LinuxCNC simulator)` passed on that commit, and so did every share of `Ubuntu / Tests`. **If Gate 3 shows as skipped (the pull request is a draft) or did not pass: the first-cut program is not air cut and not cut.** `lobed` and `face_flow` may still be air cut. Fill in a row of *Stops and findings* and tell the project owner | |
| PRE-03 | In the checkout: `git fetch origin` then `git diff --stat 11814e879b996dce20e831335e071faa247ad6a4 HEAD -- testdata/golden/reference testdata/golden/first_cut testdata/projects crates/openchuck-post/posts/makera-z1 crates/openchuck-project/machines/makera-z1.toml crates/openchuck-project/defaults/z1` | **It lists exactly three files, all of the first cut (OD-1):** `testdata/golden/first_cut/first_cut_linuxcnc.ngc` (114 changed lines: 57 added, 57 removed), `testdata/golden/first_cut/first_cut_makera-z1.nc` (the same) and `testdata/projects/first_cut/setups/99cdebaf-7021-42c1-82f4-1d7339902e4c.toml` (7 added; git may shorten this path with `...`). The checkout has the programs, post, Z1 profile, Z1 tools and reference projects analysed in this record, and by PRE-01a so has the candidate, the first cut apart. If it lists any other file, or other counts: stop. The carry-over is not established for that file; classify it again (`classify.py`, evidence folder) and amend this record before the machine session | |
| PRE-03a | The first-cut program against the nightly's, which is also 0.94.0-rc2's (block *PRE-03a commands* below) | The first command prints 7 added lines: `[clearance]`, `radius = 35.0`, `safe_z = 35.0`, `[clearance_rules]`, `min_radius = 35.0` and two empty lines. The second prints the two operation comment lines, old and new (four lines), and nothing else: every other changed line of the program is a `G0` rapid. If it prints any other line: stop | |
| PRE-04 | `git diff --stat app-v0.55.0 HEAD -- "testdata/golden/reference/*_makera-z1.nc" testdata/golden/first_cut/first_cut_makera-z1.nc` | Twelve files listed, as in the table *Result by program*: nothing new to classify once PRE-03 has passed. This step records that the baseline tag is the one compared | |
| PRE-05 | Write the reference projects to a new, empty folder: `cargo run -p openchuck-cli --example sample_projects -- .\rc-projects` | Twelve project folders: `sphere`, `cone`, `groove`, `lobed`, `cone_axial`, `cone_indexed`, `cone_axial_lead`, `cone_held_tabs`, `drilling`, `swarf`, `face_flow`, `first_cut` | |
| PRE-06 | Post every project with the installed release candidate (block *PRE-06 commands* below). For `drilling` and `face_flow` the first command stops with "possible collision that must be acknowledged": read the warning, then run the second command | Ten projects post at once, `first_cut` among them: its log has no line with "possible collision" or "Tool length". Two need the acknowledgement, with these warnings and no other blocking message: `drilling`, Tool length (an assumed 45 mm stick-out); `face_flow`, the 3 mm ball's 8 mm flute against stock up to 12.017 mm above the tip. Every log has a line "replay matches the toolpath". Each `rc-out\<job>` holds `01-setup-1.nc` and a setup sheet (HTML and PDF) | |
| PRE-07 | Compare each posted program with its committed file (block *PRE-07 commands*) | Under every name, no line is printed: only the version line and the operation comment lines differ, and the command leaves those out | |
| PRE-08 | Read the three programs to be run, in a text editor: `lobed`, `face_flow` and `first_cut`. (`sphere` is not run: Part FW is waived.) Check every item of the table *PRE-08: reading a program* for each | Every item as the table says, with the values of the table *The programs to be run* above. Read `lobed` and `face_flow` from the first line to the last. Read `first_cut` to line 220 (through the first unwind), lines 12,015 to 12,040 (the change from Rough to Finish) and the last 10 lines, and search it as the table says | |
| PRE-09 | Read the setup sheet of each of the three (table *PRE-09: reading a setup sheet*). Then compute the hash of each program file: `certutil -hashfile .\rc-out\<job>\01-setup-1.nc SHA256` | Every item as the table says. The hash is the **SHA-256** on the sheet's *Program files* section, all 64 characters. Write the three hashes in the table *Program files*. When the version of PRE-01 is 0.94.0 they are the hashes printed under that table; a 0.94.0 candidate that gives another hash: stop | |
| PRE-10 | `openchuck-cli machine .\rc-projects\first_cut`, then `openchuck-cli setup .\rc-projects\first_cut "Setup 1"` (with no other option it only prints the setup) | machine Makera Z1; travel machine X -207.000 to -1.000, Y -160 to -1, Z -102 to -1 mm; feeds X and Y 1200 mm/min, Z 600 mm/min, A 1800 deg/min; safe cylinder radius 45 mm, safe Z 45 mm; spindle 4000 to 13000 rpm; spindle to axis 72 mm; reference machine X -198.39 Y -124.39 Z -48.6; short blocks 7 ms over 32 blocks. Every value listed is marked confirmed. The setup prints "clearance: safe cylinder radius 35 mm, safe Z 35 mm above the axis", "minimum: clearance radius 35 mm (set for this setup)" and "checks: no problems found" | |
| PRE-11 | `openchuck-cli simulate .\rc-projects\first_cut` (about 20 seconds). Keep the output | It ends with exit code 0 (`$LASTEXITCODE` prints 0). No line says OVERCUT or that a rapid removes material. The lines "most material left: 0.5018 mm at X 98.000, Y 4.957, Z 0.653" and "deepest overcut: 0.0457 mm at X 76.007, Y -11.946, Z -1.135". Rough: heaviest cut section 3.46 mm², 0 stretches past the limit. Finish: the tool-load warning of 26 stretches, heaviest 13.09 mm² at X 70.309: expected, decided by OD-2. Estimate 1:06:39 in all. Any other warning: write it down and stop | |
| PRE-12 | Open `rc-projects\first_cut` in the application and press **Simulate**. Check the held regions and the tab, play the program through, and with the simulation's probe read the deviation at each station of the table *Simulated part* below. Use **Go to largest left**. Save a screenshot of the coloured part with the histogram and the worst values | No out-of-date banner. The tab and both held regions stay whole. No fed move below X 70.1 or above X 95.9. Finishing is one helical pass from X 70.1 to X 95.9, then one turn without moving along X at each of X 71.41, 81.59 and 89.59. The deviation at every station is about 0 (within ±0.05 mm). The largest material left is about 0.5 mm at the end of step 3, against the held end (X 98) | |
| PRE-13 | Copy the three program files to a transfer folder under new names: `lobed_<version>.nc`, `face_flow_<version>.nc`, `first_cut_<version>.nc`. Do not open and save them in an editor after PRE-09 | Three files. Renaming does not change a file's hash | |
| PRE-14 | Not applicable: Part FW is waived (OD-5). (If the waiver is withdrawn: get the SP-12 conventions program: `git fetch origin spike/sp-12-z1-conventions`, then `cmd /c "git show 4b1ea01d5eb772e2663e6e6d8698ae671b2ff898:spikes/sp12/z1_conventions_test.cnc > z1_conventions_test.cnc"`, then `certutil -hashfile z1_conventions_test.cnc SHA256`. Read all 72 lines Expected: The hash is `957a3d9eed751622dee89c6cf9b12b895213fd78c4dd505f433b5fa5599293c3`. The program is hand-written, has no tool change and never starts the spindle. It uses X 0 to 60, Z 30 and Z 60, pauses with `M600` before each step, and ends `G92.4 A0 S0`, `G1 A0 F600`, `G53 G0 Z-3`, `M5`, `G28`, `M2`) | Nothing to do | not applicable: waived (OD-5, 20 Dec 2026) |

**PRE-06 commands** (PowerShell; `openchuck-cli` is the installed release candidate's):

```powershell
foreach ($p in 'sphere','cone','groove','lobed','cone_axial','cone_indexed','cone_axial_lead','cone_held_tabs','swarf','first_cut') {
  openchuck-cli regenerate ".\rc-projects\$p" --post makera-z1 --tool-numbers keep --out ".\rc-out\$p" --setup-sheet *> ".\rc-out-$p.log"
}
foreach ($p in 'drilling','face_flow') {
  openchuck-cli regenerate ".\rc-projects\$p" --post makera-z1 --tool-numbers keep --out ".\rc-out\$p" --setup-sheet *> ".\rc-out-$p.log"
  Get-Content ".\rc-out-$p.log"      # read the warning it stops at
  openchuck-cli regenerate ".\rc-projects\$p" --post makera-z1 --tool-numbers keep --out ".\rc-out\$p" --setup-sheet --acknowledge-collision-warnings *> ".\rc-out-$p.ack.log"
}
Select-String -Path .\rc-out-*.log -Pattern 'replay matches the toolpath'
Select-String -Path .\rc-out-first_cut.log -Pattern 'possible collision|Tool length'   # prints nothing
```

**PRE-01a commands** (put the commit of PRE-01 in the first line):

```powershell
$rc = '<commit of PRE-01>'
git fetch origin --tags
git merge-base --is-ancestor $rc HEAD; $LASTEXITCODE
git diff --stat $rc HEAD -- . ':!docs'
git rev-parse --abbrev-ref HEAD; git rev-parse HEAD
```

**PRE-03a commands:**

```powershell
$n = '11814e879b996dce20e831335e071faa247ad6a4'
git diff $n HEAD -- testdata/projects/first_cut
git diff -U0 $n HEAD -- testdata/golden/first_cut/first_cut_makera-z1.nc |
  Select-String -Pattern '^[-+][^-+]' | Select-String -NotMatch -Pattern '^[-+]G0 '
```

**PRE-07 commands:**

```powershell
foreach ($p in 'sphere','cone','groove','lobed','cone_axial','cone_indexed','cone_axial_lead','cone_held_tabs','drilling','swarf','face_flow','first_cut') {
  $golden = if ($p -eq 'first_cut') { ".\testdata\golden\first_cut\first_cut_makera-z1.nc" } else { ".\testdata\golden\reference\${p}_makera-z1.nc" }
  $g = Get-Content $golden | Where-Object { $_ -notmatch '\(operation' -and $_ -notmatch '^\(OpenChuckCAM' }
  $n = Get-Content ".\rc-out\$p\01-setup-1.nc" | Where-Object { $_ -notmatch '\(operation' -and $_ -notmatch '^\(OpenChuckCAM' }
  "== $p"; Compare-Object $g $n
}
```

**PRE-08: reading a program.** Tick each item for each program in the last three columns. `sphere` is not run (Part FW is waived), so its column is filled in already.

| # | Look for | Expect | Stop if | sphere | lobed | face_flow | first_cut |
| --- | --- | --- | --- | --- | --- | --- | --- |
| R1 | Lines 1 and 2 | `(<job> - Setup 1)` and `(OpenChuckCAM <the version of PRE-01>)` | Another project or version | n/a | | | |
| R2 | Lines 3 to 6 | The four notice comment lines, from "(This program has not been run on your machine. Check it)" to "(what the machine does.)" | Missing | n/a | | | |
| R3 | Lines 7 and 8 | `G90 G21 G17`, then `G54`, before any motion | Missing, `G20`, or another work offset | n/a | | | |
| R4 | `Select-String -Path <file> -Pattern 'G93'` | No match | Any `G93` | n/a | | | |
| R5 | Operation comments: `Select-String -Path <file> -Pattern '\(operation'` | One for `sphere`, `lobed` and `face_flow` (line 9). Two for `first_cut`: Rough at line 9, "about 3780 s", and Finish at line 12,025, "about 219 s", both tool T1 Z1 O-flute 3.175x25 | An operation missing or extra | n/a | | | |
| R6 | Tool lines: `Select-String -Path <file> -Pattern '^(M5$\|M6\|T[0-9]\|S[0-9])'` | The *Tool lines* row of the table above, then a last `M5` in the end block. `first_cut` has exactly one `T1 M6` and no other tool number | Another tool number, `M6` with no `M5` before it, a speed of 0 | n/a | | | |
| R7 | The first `G0` | The *First rapid* row: at the program's safe Z, Z45.000 (Z35.000 for `first_cut`) | A first rapid at any other height | n/a | | | |
| R8 | The next two lines | The *Rapid down, then plunge* row: the plunge has F 150 (F 300 for `first_cut`). In `first_cut` the Finish plunge at line 12,029, `G1 Z5.000`, has no F word: the feed in force is the `F300.0` of line 12,022 | A plunge with a larger F | n/a | | | |
| R9 | Largest F: scroll, or search for `F1[0-9][0-9][0-9]` | No match (the largest F is in the table; all are below 1200) | An F of 1200 or more | n/a | | | |
| R10 | `Select-String -Path <file> -Pattern 'G92.4' -Context 1,0` (it prints each match with the line before it) | The count in the table; each is `G92.4 A0 S0`. In `sphere` and `lobed` the line before it is `G0 Z45.000`. In `first_cut` the last two (lines 12,024 and 12,892) follow `G0 Z35.000`; the other 19 are between roughing layers and follow a move of Z alone, upward, clear of the cut: 12 are `G0 Z19.563`, one is `G0 Z23.354` and six are fed lifts to between Z 19.570 and Z 25.618. The 0.55.0 program that ran at rc3 had the same pattern. The line itself causes no motion | An unwind whose line before is not a move of Z alone | n/a | | | |
| R11 | Longest line | No line longer than 63 characters: `(Get-Content <file> \| Measure-Object -Property Length -Maximum).Maximum` prints 59 (60 for `first_cut`) | A longer line | n/a | | | |
| R12 | The last lines | The *End block* row | Anything else | n/a | | | |
| R12a | `first_cut` only, the safe Z: `Select-String -Path <file> -Pattern 'Z(35\.[0-9]*[1-9]\|3[6-9]\.\|[4-9][0-9]\.\|[0-9]{3})'`, then `(Select-String -Path <file> -Pattern '^G0 Z35\.000$').Count` | The first prints nothing: no Z word is above 35. The second prints 5 (lines 12,023, 12,873, 12,879, 12,885 and 12,891) | A Z word above 35, or another count | n/a | n/a | n/a | |
| R13 | `first_cut` only: rapids below the stock | Rapids with Z between 6.037 and 25.618 are expected (1274 rapids in all). They are checked by PRE-11, which fails if a rapid removes material | PRE-11 did not end with exit code 0 | n/a | n/a | n/a | |

**PRE-09: reading a setup sheet.**

| # | Look for | Expect (first cut; the others give their own job's values) |
| --- | --- | --- |
| S1 | Traceability | Software version as PRE-01; the project fingerprint (copy it to *Program files*) |
| S2 | Job | Machine Makera Z1; Operations 2; Tools used 1; Estimated time 1:06:39 |
| S3 | Work offset | "G54, work zero 17.99 mm from the rotary reference point, on the rotary axis" |
| S3a | Clearance | "radius 35 mm, safe Z 35 mm"; Minimum clearance "radius 35 mm (set for this setup)". (`lobed` and `face_flow`: 45 mm, from the machine) |
| S4 | Stock | box, X 0.000 to 100.000 mm, Y -17.5 to 17.5, Z -17.5 to 17.5 mm; material Plastic. Part offset "part moved 90.99 mm" |
| S5 | Workholding | Held at the start: 68 mm of the stock, X 0.000 to 68.000 mm, at the stock's own section. Held at the end: 2 mm of the stock, X 98.000 to 100.000 mm, at diameter 10 mm. One tab: X 68.000 to 73.000, cylinder, 10 mm, on the axis |
| S6 | Tools | T1, Z1 O-flute 3.175x25, flat end, 3.175 mm, 1 flute, flute 25 mm, overall 42 mm |
| S7 | Operations | Rough, rotary roughing, 10000 rpm, "tool data: Plastic", 1:03:00. Finish, helical finishing, 10000 rpm, "tool data: Plastic", 3:39 |
| S8 | Short blocks | Moves below the limit 0, for both operations |
| S9 | Notes | The statement that generated G-code must be verified by the user |
| S10 | Other sheets | `lobed` 2:25, `face_flow` 1:09, each one operation with T1 3 mm ball at 12000 rpm |

**Program files** (filled at PRE-09; the hash identifies the file at the machine):

| Program | File name on the machine | SHA-256 (64 characters) | Project fingerprint | Setup-sheet time |
| --- | --- | --- | --- | --- |
| `sphere` | not run (waived (OD-5, 20 Dec 2026)) | n/a | n/a | n/a |
| `lobed` | | | | |
| `face_flow` | | | | |
| `first_cut` | | | | |

Expected for OpenChuckCAM 0.94.0 (posted on 31 Dec 2026 by the Linux build of commit `68917235`; the programs are byte-identical on every platform, GC-07). The hash covers the version line, so another version number gives other hashes, and step PRE-07 is then the check:

| Program | SHA-256 for version 0.94.0 | Project fingerprint |
| --- | --- | --- |
| `lobed` | `64cc730a1af5b663fdd47794795718d1abe03f8f39269289eecd392fcb9b63bd` | `blake3:68a066b10b235172c752cc6ad3e97136a7bd2edd6331dbe9dbd30acf360fd498` |
| `face_flow` | `983996a021f605de710d3b29ba5fd1009b84482b3fa59542c584a16a30c4d119` | `blake3:ec642d41f4b67cbb39ba5e0b4c9daac122a019175c12486281a7bbc27d95464a` |
| `first_cut` (safe Z 35) | `b89db6c9266eab33bf5842ad93e150a1d0dca0ed61e3038a1d86dbace7ea1a60` | `blake3:8fc1bf60e7b87e1412655b3694b4699755b2616da89d44b20bad30a3f55d8218` |

**Simulated part** (filled at PRE-12). The simulated radius is the model radius plus the deviation read.

| Station (program X) | Model radius, mm | Simulated deviation, mm | Simulated radius, mm |
| --- | --- | --- | --- |
| 74.5 | 12.000 | | |
| 76.5 | 12.000 | | |
| 78.5 | 12.000 | | |
| 82 | 8.500 | | |
| 84 | 8.500 | | |
| 86 | 8.500 | | |
| 90 | 5.000 | | |
| 93 | 5.000 | | |
| 96 | 5.000 | | |

### Part MS: the start of every machine session

Do this at the start of each day at the machine, before Part AC or FC.

| Step | Do | Expect | Recorded |
| --- | --- | --- | --- |
| MS-01 | Read the safe-practice checklist's section 1 aloud and confirm each line: I know which program I will run, which version made it and that the post is Makera Z1. I have read it (PRE-08). Its header, units, tool number and safe Z are as expected. The machine profile matches the machine (PRE-10). I am attended and stay beside the machine for the whole run. The emergency stop is in reach. The enclosure is closed and nothing loose is on the bed or in the machine. I know how to stop (stop button, feed hold) and what the machine does for each | Every line true | |
| MS-02 | Switch on, connect the Makera Controller and home the machine | Homed, no alarm | |
| MS-03 | Read the controller firmware version and the ESP32 version in the Makera Controller. (The console command `version` prints nothing on this firmware.) | Both written down. 1.1.4 is expected (the recheck on it is waived, OD-5). 1.1.3 is also covered. If it is neither, stop: this record and the waiver do not cover it | |
| MS-04 | Send `M203.1` | It prints `X: 20`, `Y: 20`, `Z: 10`, `A: 30` (millimetres and degrees a second: 1200, 1200 and 600 mm/min and 1800 deg/min) | |
| MS-05 | For Part AC only: take any tool or probe out of the spindle. Empty the chuck and close the jaws on nothing. Withdraw the tailstock to the end of its travel. Clear the bed. Put a strip of tape on one jaw. Photograph the empty spindle and chuck | No tool, no material | |
| MS-06 | For Part AC only: set G54 with Makera's 4-axis set-up as for the rc2 and rc3 air cuts (Y0 Z0 on the A axis, X0 at the headstock face plus the X0 offset, the tool length offset set with no tool fitted). Turn A so the tape is on top and set A0 there | Done as at rc2 and rc3 | |
| MS-07 | Send `$#` and copy the G54 line and the tool length offset line into the record | G54 Y is -124.39. G54 X is -118.39 (the firmware's 80.000 mm X0 offset) or -115.34 (the owner's 83.050 mm). Write G54 Z as **gz** and the tool length offset as **t** | |
| MS-08 | For Part AC only: work out **H = gz + t**, the machine Z of work Z 0 with nothing fitted. (At rc2: -48.567 + -24.433 = -73.000, the collet face on the axis line.) | H is between -73.1 and -61.1. Then the collet face is never below the programmed tip position, and work Z 45 is machine Z H + 45, below the -1.0 soft limit. If H is outside that range, stop | |
| MS-09 | For Part AC only: work out the machine X the programs reach: G54 X + the X range of each program to be run (table *The programs to be run*) | Every value is between -207 and -1. The lowest is at least 30 mm to the +X side of the chuck face (the chuck face was at machine X -172 at rc3) | |
| MS-10 | For Part AC only: clearance by hand. Jog Z up near the top. Send `G90`, `G54`, `G0 Z45`. Read machine Z (the machine-coordinate display, or `M114.2`). Jog X slowly over the whole range of MS-09 and jog A a full turn. Then, at the X of the lowest programmed Z of the programs to be run, send `G1 Z10 F300` and look, then `G0 Z45`. If the first-cut program is to be run today: send `G0 X70 Z35`, jog X slowly from 70 to 96 and A a full turn at that height (the first-cut program's safe Z, OD-1), then `G0 Z45` | Machine Z at work Z 45 is H + 45 within 0.05. The spindle nose clears the chuck, the jaws, the rotary module and the tailstock over the whole X range, at Z 45 and at Z 10, and over X 70 to 96 at Z 35 | |

### Part FW: firmware 1.1.4 confirmation (waived, not run)

**Waived by the owner on 20 Dec 2026, on the basis of the source diff (OD-5). Skip this part: go from Part MS to Part AC.** Every Recorded cell below is filled in already. The steps are kept as written so that they can be run if the waiver is withdrawn or the firmware changes again; they would then run once, on the first session on that firmware, before any generated program, and PRE-14 and a `sphere` program file would be needed.

**What it would involve (the answer given for OD-5).** About 25 minutes at the machine, with no tool and no material, in the set-up the air cuts need anyway (Part MS). Beforehand, at the computer, one git command fetches a 72-line hand-written program and one command checks its hash (PRE-14). At the machine that program runs once: it stops at a pause before each of its steps, the operator resumes it 12 times, watches which way A turns and that nothing moves at the two unwind lines, and times six moves with a stopwatch (FW-03 to FW-16, about 10 minutes of motion). Then `sphere`, an unchanged program, runs once and is timed against the 127 s measured twice on 1.1.3 (FW-17, about 2 minutes 20 seconds). It needs nothing that Parts MS and AC do not already need. As it is waived, the source diff is the only evidence, before the air cuts, that 1.1.4 runs programs as 1.1.3 did, and the safe-practice checklist's recheck on a new firmware is recorded as waived by the owner.

| Step | Do | Expect | Recorded |
| --- | --- | --- | --- |
| FW-01 | Confirm MS-01 to MS-10 passed today, with no tool and no material. Set the feed override to 100 %. Have the stopwatch ready | Done | waived (OD-5, 20 Dec 2026) |
| FW-02 | Upload `z1_conventions_test.cnc` (PRE-14). Send `G90 G0 X60 Y0 Z60` and check that nothing is in the way between X 0 and X 60 at Z 30 and Z 60 | Clear. If Z 60 is not clear, stop at the pause before step 4 of the program and do not resume | waived (OD-5, 20 Dec 2026) |
| FW-03 | Start the program. It pauses at each `M600`; resume from the Makera Controller when ready. Step 0 | No surprise move. The display shows X0 Y0 Z30 A0 | waived (OD-5, 20 Dec 2026) |
| FW-04 | Resume: `G1 A90` | Display A90. The tape on top moves **toward the front** (toward you, -Y) and ends facing you | waived (OD-5, 20 Dec 2026) |
| FW-05 | Resume: `G1 A0` | Back to A0, tape on top | waived (OD-5, 20 Dec 2026) |
| FW-06 | Resume: `G1 A370 F1200`, then `G92.4 A0 S0` | One turn and 10 degrees, the same way as FW-04. At the `G92.4` line **nothing moves** and the display changes to A10 | waived (OD-5, 20 Dec 2026) |
| FW-07 | Resume: `G1 A0`, `G1 A-370 F1200`, `G92.4 A0 S0` | A turns 10 degrees back, not 370. Then a turn and 10 degrees the other way. Nothing moves at `G92.4`; the display reads A-10 | waived (OD-5, 20 Dec 2026) |
| FW-08 | Resume: `G1 A0` | 10 degrees forward | waived (OD-5, 20 Dec 2026) |
| FW-09 | T3a. Resume and time `G1 X60 F300` | 12.0 s (10.8 to 13.2) | waived (OD-5, 20 Dec 2026) |
| FW-10 | T3b. Resume and time `G1 A360 F600` (A alone) | 21.8 s (19.6 to 24.0). 36 s would mean the feed rule has changed | waived (OD-5, 20 Dec 2026) |
| FW-11 | T3c. Resume and time `G1 X20 A540 F600` | 10.9 s (9.8 to 12.0). 2 s would mean the feed rule has changed | waived (OD-5, 20 Dec 2026) |
| FW-12 | T3d. Resume and time `G1 X60 A570 F300` | 12.0 s (10.8 to 13.2). The display then reads A210 after the `G92.4` line, with no motion | waived (OD-5, 20 Dec 2026) |
| FW-13 | T4. The program rises to Z 60. Resume and time `G1 A570 F600` | 36.0 s (32.4 to 39.6) | waived (OD-5, 20 Dec 2026) |
| FW-14 | T5, `G93`. Resume and time `G1 X10 F6` for 20 seconds | X is still crawling after 20 s (the move takes 100 s): `G93` is ignored, as on 1.1.2 and 1.1.3. Feed hold is not needed; let it finish. If the move ends in about 10 s, `G93` now works: record it. It changes no generated program, because the Z1 post never writes `G93` | waived (OD-5, 20 Dec 2026) |
| FW-15 | The end of the program | A unwinds to A0 by less than a turn; Z rises to machine Z -3; `G28` goes to machine X -11.6, Y -14.6 (the display's machine coordinates) | waived (OD-5, 20 Dec 2026) |
| FW-16 | Any alarm, message or line the controller did not accept, in the whole run | None | waived (OD-5, 20 Dec 2026) |
| FW-17 | Timing control with an unchanged program. Upload `sphere_<version>.nc`. Check its hash on the machine's copy if the controller shows one; otherwise confirm it is the file of PRE-13. Feed override 100 %. Start it. At `T1 M6` the controller asks for a tool change: confirm it with no tool fitted, as at the rc2 and rc3 air cuts. Time from the start of the plunge (the first slow move down after the rapid to Z 12) to the start of the retract to Z 45 | Motion as at rc2 and rc3: the first move is to Z 45; X, Z and A move together; 10 turns of A; at `G92.4 A0 S0` A does not move. **Measured time 114 to 140 s** (rc2 and rc3: 127 s; the firmware model gives 126.3 s; the setup sheet says 2:13). No stutter, pause or alarm | waived (OD-5, 20 Dec 2026) |
| FW-18 | Decide Part FW | **Passed** when FW-03 to FW-17 are all as expected. Then the machine facts of the Z1 profile and the SP-12 conventions are recorded as holding on 1.1.4. If any step differs: stop, run nothing else, and report (the carry-over of the machine facts fails) | waived (OD-5, 20 Dec 2026) |

### Part AC: gate 4, the air cuts (no tool, no material)

Conditions for every run: MS-01 to MS-10 passed today; no tool, no material; the enclosure closed; a hand near feed hold and the stop for the first 20 lines and in reach after that; film each run with sound if you can. The feed override is as OD-4 decides. Run one program at a time. The timed span is from the start of the first plunge to the start of the last retract to the program's safe Z (45; 35 for the first cut). By OD-4 each program starts at a feed override of 50 %, the lowest the Makera Controller offers. Part FW is waived, so `lobed` is the first program run on firmware 1.1.4: watch AC-02 to AC-05 as the first sight of that firmware (which way A turns, no motion at the unwind, the time), and stop at any difference.

| Step | Do | Expect | Recorded |
| --- | --- | --- | --- |
| AC-01 | Confirm the conditions above. Set the feed override to 50 % (OD-4) and write the setting the controller shows | 50 % | |
| AC-02 | **`lobed`.** Upload `lobed_<version>.nc` (the file of PRE-13). Start it at 50 % override (OD-4). At `T1 M6` confirm the tool change with no tool fitted. Watch the first 20 lines | The spindle starts (`S12000 M3`). The first move goes to Z 45 at X 0, Y -2.816, A 14.057 before anything else. Then down to Z 14.230, then a slow plunge | |
| AC-03 | `lobed`, the pass. After the first 20 lines raise the override from 50 % to 100 % if nothing was unexpected, and note when | X, Y, Z and A move together. Y swings between about -2.9 and +2.9 once every third of a turn. A turns so that the tape on top moves **toward the front** (toward you, -Y), as on firmware 1.1.2 and 1.1.3, 10 turns. If it turns the other way: stop. X goes from 0 to 20 | |
| AC-04 | `lobed`, the end | The tool retracts to Z 45. At `G92.4 A0 S0` **A does not move**; the display's A changes from 3614.057 to 14.057. The spindle stops. Z rises to machine Z -3. `G28` goes to machine X -11.6, Y -14.6. The program ends | |
| AC-05 | `lobed`, time. If the whole run was at 100 %: the measured time. If the override was changed during the run, run the program once more at 100 % and time that run | **131 to 160 s** (the setup sheet's 145 s within 10 %; the firmware model gives 138.4 s of fed moves). No stutter or pause | |
| AC-06 | `lobed`, result | Passed when AC-02 to AC-05 were as expected, with no alarm and no refused line | |
| AC-07 | **`face_flow`** (OD-3: yes). Upload `face_flow_<version>.nc` and start it at 50 % override, as AC-02. Watch the first 20 lines | The first move goes to Z 45 at X 21.518, Y 0.172, A 101.692. Then down to Z 21.999 and a slow plunge to Z 14.788 | |
| AC-08 | `face_flow`, the passes | Eight passes, back and forth along X between 21.5 and 60.2; A turns about 115 degrees along each pass and stays between 64.6 and 216.8 degrees. At the end of the first pass the tool lifts to Z 22 at the feed rate, A turns 5 degrees by a rapid, and the tool plunges again. **At the other six pass ends the tool stays down:** A turns about 5 degrees with X and Z still (four times A alone, twice with a small Y move), then the next pass starts. The tool does not go up to Z 45 until the end | |
| AC-09 | `face_flow`, the end and the time | A fed lift to Z 21.999, then the retract to Z 45; there is **no** `G92.4` line in this program; spindle stop; machine Z -3; `G28`; end. Measured time **62 to 76 s** at 100 % (the setup sheet's 69 s within 10 %; the firmware model gives 64.3 s of fed moves). No stutter at the stay-down links | |
| AC-10 | `face_flow`, result | Passed when AC-07 to AC-09 were as expected, with no alarm and no refused line | |
| AC-11 | **First cut.** Upload `first_cut_<version>.nc`. Confirm it is the file whose hash is in *Program files*. Start it at 50 % override (OD-4). At `T1 M6` confirm the tool change with no tool fitted. Watch the first 20 lines | The spindle starts (`S10000 M3`). The first move goes to Z 35 at X 70.469, Y 0, A 135, coming down from the top of the Z travel. Then down to Z 25.618, a plunge to Z 23.761 and back up | |
| AC-12 | First cut, roughing. After the first 20 lines raise the override to 100 % if nothing was unexpected. Note the clock time when the first plunge starts | Layers from the outside in, X between 70.1 and 95.9. A turns continuously, up to 17 turns (A 6120) between unwinds. Rapids between passes, some of them low (down to Z 6): expected. At each `G92.4 A0 S0` (19 times during roughing, then once at its end) the tool has first lifted clear of the cut, to a height between Z 19.5 and Z 25.6 during roughing and to Z 35 at its end, and **A does not move**: only the display's A changes | |
| AC-13 | First cut, the far end and the tab end (OI-993) | Smooth motion at X 70 to 73 and X 94 to 96; no jerking, no pause | |
| AC-14 | First cut, the change to Finish. Note the clock time when the Finish plunge starts | After the last roughing retract and its `G92.4` the spindle is commanded again (`S10000 M3`) with no tool change. At Z 35 the tool moves by a rapid to X 70.093, A -166.419, comes down to Z 19.326 and plunges to Z 5.000 at the plunge feed. One helical pass winds from X 70.1 to X 95.9. Then three single turns, each entered from Z 35 and left to Z 35: at X 71.411 (Z 5.000), X 81.589 (Z 8.500) and X 89.589 (Z 5.000) | |
| AC-15 | First cut, the end. Note the clock time when the last retract starts | Retract to Z 35; `G92.4 A0 S0` with no A motion; spindle stop; machine Z -3; `G28` to machine X -11.6, Y -14.6; end | |
| AC-16 | First cut, time at 100 % (subtract nothing; if part of the run was below 100 %, say how long) | Rough: **56:42 to 69:18** (1:03:00 within 10 %). Finish: **3:17 to 4:01** (3:39 within 10 %). At rc3 the cone program's roughing ran 4.5 % over its estimate | |
| AC-17 | First cut, result | Passed when AC-11 to AC-16 were as expected, with no alarm, no refused line and no stutter | |
| AC-18 | Decide gate 4 | **Passed** when AC-06 and AC-17 passed, AC-10 passed (Part FW is waived, OD-5). Keep the videos, the console log and the photo of MS-05 | |

### Part FC: gate 5, the first cut

Only after AC-17 passed for the same file. The limits are those of [decision 0221](0221-gate-5-first-cut-project-and-limit.md) and decision 0680: ±0.05 mm on a radius by probe, ±0.1 mm on a diameter by micrometer, ±0.1 mm on a position along X or a step length, each against the simulated part (table *Simulated part*).

The part, in program X ([side view](0680-the-gate-5-reference-part-is-a-stepped-cylinder.svg)): the stock is X 0 to 100; the chuck grips at most 10 mm of it; X 0 to 68 is left uncut; a groove with a 10 mm tab at X 68.5 to 73; step 1, 24 mm diameter, X 73 to 80; step 2, 17 mm, X 80 to 88; step 3, 10 mm, X 88 to 97.5; the stock's full section again from X 97.5 to 100, with the tailstock centre in its end.

**Probe rules for every touch in this part.** The probe commands come from the Z1 firmware source and the rc3 record. The Z touches and Y touches ran on the owner's Z1 on 21 Nov 2026, at machine X -84 and X -144; the X touches have not been run on a Z1. Nothing here says they are safe: run each attended and stop at anything unexpected.

- `G38.2` only, with F 20 to 60. Its X, Y and Z words are **relative distances** from where the probe is, 5 mm at most, 8 mm for a side touch on the rod. Soft limits are not checked during a probe move.
- Before each touch send `M119` and check that it prints `Probe: 0`.
- The reply `[PRB:x,y,z:1]` is the touch position in machine coordinates. `M114` sent straight after a touch prints the work (G54) position.
- Back off with `G91`, a short `G0`, then `G90` before any other move.
- **The probe's safe height is `G53 G0 Z-3`** (machine Z -3, the top of the travel), not work Z 45. The Makera 3D Probe reaches about 33 mm below the collet face, so with it the spindle cannot reach work Z 45: at rc3 work Z 0 was machine Z -39.710 for the probe, which puts work Z 45 above the top of the Z travel. At machine Z -3 the tip is about 36 mm above the axis, 11 mm above the stock's corners.
- Turn A only with the probe at that height.
- After FC-10, do not use the Makera Controller's work-origin, 4th-axis set-up or probing buttons, and do not send `M495`: they set G54 again. Selecting a tool or the probe so that it is measured on the tool setter is allowed, and needed.
- A `G10 L2` with a Z word makes the active tool the reference tool and clears the tool length offset. This part sends it once, at FC-10, with the probe active. Do not send it at any other step.
- After a halt: `M999` or `$X`, home, then start that block again from its first line.

**Preparation**

| Step | Do | Expect | Recorded |
| --- | --- | --- | --- |
| FC-01 | Confirm AC-17 passed for `first_cut_<version>.nc`, and that the file has not been changed since (it is the file of *Program files*). Confirm OD-1, OD-2 and OD-6 are filled in | Yes to all | |
| FC-02 | Read the safe-practice checklist's section 3 and confirm each line: the air cut passed and its record is kept; the limits are those above; the material is tooling board; the stock is no larger than the project's; the tool is the project's tool 104; the tool change has been tested with a real tool (OI-41, 14 Nov 2026); speeds and feeds are as expected (10000 rpm, plunge 300 mm/min, largest F 865.2); the override starts low; protection is on; I stay for the whole cut | Every line true | |
| FC-03 | Measure the stock with the caliper: its length at two places, and across each pair of faces at X 40 and X 90. Mark one face "0" | Length 99.0 to 100.0 mm (never longer than 100.0). Each section 35.0 mm or less. Write the length **Ls** and the two thicknesses | |
| FC-04 | MS-01 to MS-04 done today. Read `M203.1` and the firmware version again into the record | As MS-03 and MS-04 | |

**The axis position (OD-6)**, before the stock is loaded. The probe touches a ground rod at the X of the middle of the part, at A0 and at A180. The rod sits off centre in the chuck and that offset turns with A, so the mean of the two angles is the axis itself, whatever the rod's offset (the method of the rc3 record, part 2). G54 Y and Z are then set to the axis as measured today. At rc3 the same quantities, worked out for the middle of the part from two stations, were machine Y -124.136 and machine Z -39.710 with the probe measuring `cur` -68.626 on the tool setter, which puts the axis 28.916 mm above the height at which the tool setter triggers. Those figures are a comparison here, not the setting.

| Step | Do | Expect | Recorded |
| --- | --- | --- | --- |
| FC-05 | Grip the 10 mm rod in the chuck (the chuck and jaws that will hold the stock), tight, reaching at least 85 mm from the chuck face. Do not bring up the tailstock. Fit the Makera 3D Probe and select it as the tool in the Makera Controller, so that the machine measures it on the tool setter. Send `G21`, `G90`, `M220 S100`, then `M499`, then `$#` | `M499` prints `tool:9999 ref:<r> cur:<c> offset:<o>`. Write the line; **c** is `cur`, the machine Z at which this probe, as it sits now, triggers the tool setter. Work out **d = c + 68.626**. If d is outside ±0.5, add d to every `G53 G0 Z` value in the block below and in FC-11 before sending it (the probe sits that much higher or lower than at rc3). Write G54 X, Y, Z and the tool length offset from `$#` | |
| FC-06 | With the micrometer measure the rod's diameter at the point 76 mm from the chuck face. Halve it: **R** | About 5.0 (5.005 to 5.015 at rc3) | |
| FC-07 | Send the block *Axis check at A180* below, line by line. Watch the probe against the rod and the jaws on every move | Two slow top touches that agree within 0.02 mm. Two side touches. Write every `[PRB:...]` line and the `M114` Z after each slow top touch | |
| FC-08 | Send the block *Axis check at A0* below | The same | |
| FC-09 | Work out: **Yc** at each angle = (Ya + Yb) / 2. **Zt** at each angle = the mean of the two slow top touches (machine Z from the PRB lines). **Axis Z** = (Zt at A0 + Zt at A180) / 2 - R. **Axis Y** = (Yc at A0 + Yc at A180) / 2. **Axis height** = Axis Z - c. **Tip diameter** = the mean over both angles of (Yb - Ya) - 2 R; **rt** is half of it | Compare with rc3: the axis height is 28.916 and Axis Y is -124.136, each expected within 0.05. rt is about 0.9 (0.88 and 0.91 at rc3). Write all five values and the two differences from rc3. If the axis height differs from rc3 by more than 0.05, select the probe again in the Makera Controller so that it is measured again, send `M499`, and work the axis height out with the new c: a tool's height in the cut depends on c being this probe's true reading. If it still differs by more than 0.05, or Axis Y by more than 0.1, write it in *Stops and findings*; the owner decides whether to go on with today's values. **Stop** if either differs by more than 0.3 mm: that is not a small shift of the machine but a mistake in a reading, in R or in how the probe was measured | |
| FC-10 | Set G54 Y and Z to the axis as measured. With the probe still the active tool, send `G10 L2 P1 Y<Axis Y>`, then `G10 L2 P1 Z<Axis Z>`, each with three decimals, then `$#`, then `M499`. Do not send `M500` | `$#` shows G54 Y = Axis Y and Z = Axis Z, X unchanged, and the tool length offset 0.0000. `M499` now prints `ref` equal to `cur` (both c) and offset 0.000: in the firmware source a `G10 L2` with a Z word makes the active tool the reference tool and clears the tool length offset (`Robot.cpp`, lines 576 to 579 at v1.1.4), which is what was seen at rc3. Every tool measured after this is offset from the probe. If X changed, send `G10 L2 P1 X<the X of FC-05>`. If `M499` does not show offset 0.000 with `ref` = `cur`, stop | |
| FC-11 | Check the setting on the rod (A is at 0 after FC-08). Send `G53 G0 Z-19.618`, `G53 G0 Y<Axis Y>`, `G91`, `G0 Z-12`, `G90`, `M119`, `G38.2 Z-5 F60`, `M114`, `G91`, `G0 Z3`, `G90`, `G53 G0 Z-19.618` | The `M114` Z is the PRB Z less Axis Z, within 0.002, and it is within 0.02 of Zt at A0 (FC-08) less Axis Z: the top of the rod at A0, measured from the axis. Work Z 0 is now on the axis at the middle of the part, for the probe and, through the tool setter, for any tool measured after it | |

*Axis check at A180* (station at machine X -96.000, about 76 mm from the chuck face, the middle of the part; the heights are those of the rc3 record):

```
G53 G0 Z-19.618            (about 15 mm above the rod)
G53 G0 X-96.000
G53 G0 Y-124.136
G0 A180
M114.4                     (A must read 180)
G91
G0 Z-12
G90
M119                       (must print Probe: 0)
G38.2 Z-5 F60              (rough top touch)
G91
G0 Z1
G90
G38.2 Z-2 F20              (record PRB Z: first slow touch)
M114                       (record the work Z)
G91
G0 Z3
G90
G38.2 Z-4 F20              (record PRB Z: second slow touch)
M114                       (record the work Z)
G91
G0 Z3
G90
G53 G0 Z-19.618
G53 G0 Y-133.2
G53 G0 Z-39.71             (the tip at about the axis height: watch the rod and the jaws)
M119
G38.2 Y8 F30               (record PRB Y: Ya)
G91
G0 Y-2
G90
G53 G0 Z-19.618
G53 G0 Y-115.0
G53 G0 Z-39.71
M119
G38.2 Y-8 F30              (record PRB Y: Yb)
G91
G0 Y2
G90
G53 G0 Z-19.618
```

*Axis check at A0:* send `G0 A0`, then `M114.4` (A must read 0), then `G53 G0 Y-124.136`, then every line of the block above from the first `G91` to the end.

**Stock and work zero**

| Step | Do | Expect | Recorded |
| --- | --- | --- | --- |
| FC-12 | Send `G53 G0 Z-3`. Take the rod out. Load the stock in the same chuck with 8 to 10 mm in the jaws and the face marked "0" up at A0, level by eye. Tighten. Measure from the chuck face to the stock's tail end with the caliper | The stock does not move when you pull and twist it by hand. Gripped length = Ls - the measured overhang: 10 mm or less. Write it | |
| FC-13 | X0 from the tail end face, tailstock still withdrawn. Send `G90`, `G53 G0 Z-3`, `G0 Y0`. Jog X until the probe is about 3 mm beyond the tail end of the stock (to the +X side of it). Send `G1 Z10 F300` so the tip is about 10 mm above the axis, facing the end face. Then send the block *End-face touch* below | Three touches; the two slow ones agree within 0.02 mm. **Xf** is their mean (machine X from the PRB lines) | |
| FC-14 | Work out **X0 = Xf - rt - 100.000** (rt from FC-09). Send `G10 L2 P1 X<X0>` with three decimals, then `$#` | `$#` shows G54 X = X0, with Y, Z and the tool length offset (0.0000) as FC-10 left them. X0 + 95.912 is below -1 and X0 + 70.093 is above -207. The stock's head end is then at program X 100 - Ls (0 to 1 mm) | |
| FC-15 | Probe-to-stock check. Send `G53 G0 Z-3`, `G0 A0`, `G0 X40 Y0`, then `G1 Z28 F300` and look: the "0" face must be on top and level, with the tip about 10 mm above it. Then `G1 Z21 F300`, `M119`, `G38.2 Z-5 F60`, `M114`, `G91`, `G0 Z3`, `G90`, `G53 G0 Z-3` | The `M114` Z is half the stock's thickness across the "0" face (FC-03), within 0.5 mm: about 17.5. A larger difference means work Z 0 is not on the axis or the stock is far off centre: stop. If a corner of the stock is on top at Z 28, do not go lower: turn the stock in the chuck (FC-12) | |
| FC-16 | Bring up the tailstock centre into the stock's end and lock it. Look first: the probe's tip must reach the stock's end face beside the tailstock centre with at least 2 mm to spare all round. If it cannot, write "not reachable" and go on. If it can, jog the probe by hand to about 3 mm to the +X side of the end face, at a height above the axis that clears the centre (12 to 15 mm, by the display's Z), write that height, and send the block *End-face touch* | The new Xf is within 0.05 mm of FC-13's: the tailstock did not push the stock along. If it moved more, set X0 again from the new Xf (FC-14). "Not reachable" is recorded, not a failure: the first two rows of the table *Faces* then cannot be filled | |
| FC-17 | Send `G53 G0 Z-3`, then jog A a full turn at low feed, and return to A0 with `G0 A0` | The stock turns true by eye; nothing touches the tailstock or the jaws | |

*End-face touch* (the probe starts about 3 mm to the +X side of the end face, tip about 10 mm above the axis, clear of the tailstock centre):

```
M119                       (must print Probe: 0)
G38.2 X-5 F30              (rough touch)
G91
G0 X1
G90
G38.2 X-2 F20              (record PRB X: first slow touch)
G91
G0 X1
G90
G38.2 X-2 F20              (record PRB X: second slow touch)
G91
G0 X3
G90
G53 G0 Z-3
```

**The tool**

| Step | Do | Expect | Recorded |
| --- | --- | --- | --- |
| FC-18 | Send `G53 G0 Z-3`. Take the probe out. Fit tool 104 (Z1 O-flute 3.175 x 25, single flute, flat end) with the tool library's stick-out, 29.3 mm (OD-1): the tip 29.3 mm from the collet face. Measure it with the caliper: **L**. Tighten. Show the owner the setup sheet's Tools and Operations tables | L is 28.3 to 30.3 mm. (The tool is 42 mm long, so about 12.7 mm of shank is in the collet.) The tool fitted is the sheet's T1. Write who checked it | |
| FC-19 | Tool change with the real tool, no cutting: send `M5`, then `T1 M6`, and follow the controller's tool-change prompts. Watch the length measurement. Then send `M499` and `$#` | The machine touches the tool off on the tool length switch and returns to the `G28` position, as on 14 Nov 2026. `M499` prints `tool:1`, `ref` still c, a new `cur` and offset = `cur` - `ref`. `$#` shows that offset as the tool length offset; G54 X, Y and Z are unchanged. Write both lines | |
| FC-20 | Safe-Z check (air-cut procedure). Send `G90`, `G54`, `G0 Z35` and read machine Z (the machine-coordinate display, or `M114.2`) | Machine Z = -73.000 + L + 35, within 0.5 mm (for L 29.3: -8.7). It is below -1.0. No soft-limit message. A difference of several millimetres means the tool length offset and G54 Z do not belong together: stop | |
| FC-21 | Tip-to-stock check, spindle stopped. The tool is at Z 35 from FC-20. Send `G0 X40 Y0` and look at the gap between the tip and the "0" face. If it is plainly about 17 mm, send `G1 Z25 F100` and measure the gap with the caliper's depth rod or a drill shank of known size. Then `G0 Z35` | Gap at Z 35: 35 less half the thickness, about 17.5 mm. Gap at Z 25: about 7.5 mm, within 0.5 mm. If the gap at Z 35 looks less than 10 mm, do not go lower: stop | |
| FC-22 | Clearance at both ends, spindle stopped. Clearance at safe Z 35 and at both ends, spindle stopped (OD-1: this is the check that 35 mm clears this set-up). Send `G0 X70.469 Y0 Z35 A135` (the program's first rapid) and look. Turn A a full turn by jog and look at the jaws against the tool and the spindle nose. Then `G0 X95.9` and look at the tip against the tailstock; then `G1 Z30 F300` and look at the tool, the collet nut and the spindle nose against the tailstock body. Then `G0 Z35` | At Z 35 the tip is about 10 mm above the stock's corners as they turn under it, and 17.5 mm above its faces. At X 70.469 the spindle nose clears the jaws at every A. At X 95.9 the tip at Z 35 is above every part of the tailstock that lies under it, and the tailstock's body clears the tool, the nut and the nose, with room for the tool to go down to Z 5. If anything is within 5 mm of the tool or the nose at Z 35: stop | |
| FC-23 | Protection: eye and ear protection on; loose clothing, hair and jewellery secured; dust extraction on or a mask | Done | |

**The cut**

| Step | Do | Expect | Recorded |
| --- | --- | --- | --- |
| FC-30 | Start `first_cut_<version>.nc` (the file of AC-11) with the feed override at 50 % (OD-4, the controller's lowest) and a hand on feed hold. Write the override | `M5`, the tool change `T1 M6` (the tool is measured again), `S10000 M3`: the spindle runs | |
| FC-31 | Watch the first rapid and the first plunge | To Z 35 at X 70.469, A 135; down to Z 25.618; the tool comes down at the plunge feed, no faster, and meets the stock's corner near Z 24.7 | |
| FC-32 | Raise the override in steps (for example 75 %, then 100 %) only while the cut sounds and looks steady. Write each step and the clock time | A steady cut. No tearing, no movement of the stock, no smell or smoke | |
| FC-33 | At the change to Finish (the tool retracts to Z 35 after the last roughing pass and moves to X 70.1): set the override to 50 % before the Finish plunge, and keep it there for the first turn of A (OD-2: the warning is accepted for tooling board; this is the care taken with it). Listen. Then raise it again | The first turn of Finish takes a slice the full height of the groove beside the tab (the tool-load warning). Write what it sounded and looked like, and the override | |
| FC-34 | Stop at any unexpected sound, vibration, smell, smoke or motion, at the stock moving, or at the piece at the tailstock breaking | None | |
| FC-35 | At the end wait until the spindle has stopped and everything is still. Write the clock times of the first plunge, the Finish plunge and the last retract | Rough and Finish times as AC-16 scaled by the override used. Compare with the air cut | |

**Measure with the probe, before the stock leaves the chuck**

| Step | Do | Expect | Recorded |
| --- | --- | --- | --- |
| FC-40 | Open the enclosure. Do not loosen the chuck or the tailstock. Clear the dust with a brush or the extractor. Photograph the part from four sides (jog A to 0, 90, 180 and 270) | The tab and the piece at the tailstock are whole. No marks on the uncut stock at X 10 to 68. No gouges | |
| FC-41 | Take the tool out. Fit the Makera 3D Probe and select it as the tool in the Makera Controller, so that the machine measures it on the tool setter. Do **not** send `G10` and do not use the set-up buttons. Send `M499`, then `$#` | `M499` prints `tool:9999` with `ref` still the c of FC-05 and a small offset (how much higher or lower the probe sits now; within ±0.5). `$#` shows G54 X, Y and Z as FC-10 and FC-14 set them, and a tool length offset equal to `M499`'s offset. If G54 or `ref` has changed, something has reset them: stop and record it (setting Z again with `G10` would make this probe the reference at its new seating and lose the link to the cut) | |
| FC-42 | Radii. For each of the nine stations, at A0: send the block *Station touch* with that station's X and start height. Then send `G53 G0 Z-3`, `G0 A180` and repeat all nine. Before each descent look that the probe's body clears the uncut stock at both ends (X below 68 and X above 97.5) and the tailstock; if it does not, write "not reachable" for that station and do not go down | Two slow touches at each station and angle, agreeing within 0.02 mm. Write the `M114` Z after each in the table *Radii* | |
| FC-43 | Faces. At A0, send the block *Face touch* twice: for the face at X 80 (start `X83`, height `Z9.4`) and for the face at X 88 (start `X91`, height `Z5.9`). Then, if FC-16 reached the tail end face, jog the probe to the same place as in FC-16 and send the block *End-face touch*. Write the mean of the two slow PRB X values for each: **X80m**, **X88m**, **X100m** | See the table *Faces*. At height Z 9.4 the tip is between step 2 (radius 8.5) and the top of the face (radius 12); at Z 5.9 it is between step 3 (radius 5) and the top of that face (radius 8.5): about 0.9 mm to spare below and above for a tip of radius 0.9 | |
| FC-44 | Send `G53 G0 Z-3`, `G0 A0`. Take the probe out | Done | |

*Station touch* (replace `<X>` and `<Zs>` from the table *Radii*):

```
G90
G53 G0 Z-3                 (the probe's safe height)
G0 X<X> Y0
G1 Z<Zs> F300              (3 mm above the step)
M119                       (must print Probe: 0)
G38.2 Z-5 F60              (rough touch)
G91
G0 Z1
G90
G38.2 Z-2 F20              (first slow touch)
M114                       (record the work Z)
G91
G0 Z1
G90
G38.2 Z-2 F20              (second slow touch)
M114                       (record the work Z)
G91
G0 Z3
G90
G53 G0 Z-3
```

*Face touch* (replace `<Xs>` and `<Zf>`; the probe comes down 3 mm to the +X side of the face, then moves toward -X):

```
G90
G53 G0 Z-3                 (the probe's safe height)
G0 X<Xs> Y0
G1 Z<Zf> F300              (watch the tip against the step below and the face)
M119                       (must print Probe: 0)
G38.2 X-5 F30              (rough touch)
G91
G0 X1
G90
G38.2 X-2 F20              (record PRB X: first slow touch)
G91
G0 X1
G90
G38.2 X-2 F20              (record PRB X: second slow touch)
G91
G0 X3
G90
G53 G0 Z-3
```

**Radii** (FC-42). Measured radius = (mean of the two slow touches at A0 + the same at A180) / 2. Limit: within ±0.05 mm of the simulated radius.

| Station X | Start height Zs | A0: touch 1, touch 2 | A180: touch 1, touch 2 | Measured radius | Simulated radius (PRE-12) | Difference | Within ±0.05? |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 74.5 | 15 | | | | | | |
| 76.5 | 15 | | | | | | |
| 78.5 | 15 | | | | | | |
| 82 | 11.5 | | | | | | |
| 84 | 11.5 | | | | | | |
| 86 | 11.5 | | | | | | |
| 90 | 8 | | | | | | |
| 93 | 8 | | | | | | |
| 96 | 8 | | | | | | |

**Faces** (FC-43). The tip's size cancels in a difference of two touches made the same way.

| Quantity | How | Expected | Limit | Measured | Within? |
| --- | --- | --- | --- | --- | --- |
| Tail end face to the face at X 80 | X100m - X80m | 20.000 | ±0.1 | | |
| Tail end face to the face at X 88 | X100m - X88m | 12.000 | ±0.1 | | |
| Step 2 length | X88m - X80m | 8.000 | ±0.1 | | |
| Face at X 80 in program X | X80m - rt - X0 | 80.000 | ±0.1 | | |
| Face at X 88 in program X | X88m - rt - X0 | 88.000 | ±0.1 | | |

The program places the part from X0, and X0 was taken as the tail end face less 100.000, so the tail end face is at program X 100.000 whatever the stock's length, and the first two rows expect 20.000 and 12.000. If the two positions are off by the same amount while the three lengths are right, the cause is the work zero (FC-13, FC-14), not the program.

**Measure with the micrometer**

| Step | Do | Expect | Recorded |
| --- | --- | --- | --- |
| FC-50 | Withdraw the tailstock, open the chuck and take the stock out with the part still on it. Do not cut the part off. With the 0 to 25 mm micrometer measure across each step at its middle station (X 76.5, 84, 93), once across the "0" face direction and once at a quarter turn from it. Write the instrument and its resolution | Table *Diameters*: each within ±0.1 mm of twice the simulated radius (24.00, 17.00 and 10.00 if the simulated deviation is 0) | |
| FC-51 | Compare each micrometer diameter with twice the probe's radius at the same station | They agree within 0.04 mm on the diameter. A larger difference is a finding: the work Z 0 of the probe is not on the axis, or the probe itself | |
| FC-52 | With the caliper's blade tips measure the tab's diameter in the groove (X 68.5 to 73), and the groove's width | Tab 10.0 mm within ±0.1. Groove about 4.5 mm wide. Write both, and the caliper's resolution | |
| FC-53 | Look at X 97.5 to 100 | The stock's full section is still there (the fed moves stop at X 95.912 and the tool's radius is 1.59 mm), with up to 0.5 mm of extra material at the very end of step 3. Write what is there | |
| FC-54 | Compare with the simulation's picture (PRE-12) | Material is left where the simulation showed it and about as much; none where it showed none. A difference over 0.1 mm is a finding | |
| FC-55 | Surface | Write down steps, chatter, a seam where A wraps, tearing, and the finish on the three faces | |

**Diameters** (FC-50):

| Step | Station X | Twice the simulated radius | Across "0" | A quarter turn on | Difference from simulated (each) | Within ±0.1? | Twice the probe radius | Micrometer less probe |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 76.5 | | | | | | | |
| 2 | 84 | | | | | | | |
| 3 | 93 | | | | | | | |

**Reading the results** (recorded, not a pass condition). The radius differences between steps (step 1 less step 2, step 2 less step 3; 3.500 each in the model) do not depend on where work Z 0 was. If all three radii are off by the same amount and the differences are right, the cause is the same at every radius: the tool length measurement (about ±0.02 mm) or work Z 0 against the axis. If the error grows with the radius it is a scale error. The contributions known from rc3 are written beside the result: the axis tilt in Z (0.0004 to 0.0007 mm per mm along X, about 0.01 mm over this part once G54 is set for its middle), the tilt in Y (0.002 to 0.004 mm per mm, second order on a round section), and the tool length measurement.

| Step | Do | Expect | Recorded |
| --- | --- | --- | --- |
| FC-60 | Decide gate 5 | **Passed** when FC-01 to FC-23 passed, the cut ran with no unexpected event (FC-30 to FC-35), every reachable row of *Radii* is within ±0.05 mm, every row of *Faces* within ±0.1 mm, every row of *Diameters* within ±0.1 mm, and FC-52 to FC-54 are as expected. Otherwise **failed**: a cause on the machine side (the stock slipped, a wrong offset) is recorded and the cut repeated with a new block; a cause in the program is a defect, reported with the program and the commit | |

### Results

| Gate | Step that decides it | Result (passed / failed / waived / not run) | Date | Notes |
| --- | --- | --- | --- | --- |
| Comparison on the release candidate | PRE-03, PRE-03a | | | |
| Firmware 1.1.4 confirmation | FW-18 | waived | 20 Dec 2026 | Waived by the project owner on the basis of the source diff (OD-5). Not run |
| Gate 4: `lobed` | AC-06 | | | |
| Gate 4: `face_flow` | AC-10 | | | |
| Gate 4: first cut | AC-17 | | | |
| Gate 4 for the release | AC-18 | | | |
| Gate 5 | FC-60 | | | |

**Carried over, confirmed at sign-off** (tick each: PRE-03 listed only the three first-cut files, so its condition held):

| Item | Confirmed |
| --- | --- |
| Gate 4 of `sphere`, `cone`, `groove`, `cone_held_tabs`, `drilling`, `cone_axial`, `cone_axial_lead`, `cone_indexed`, `swarf` from the rc2 and rc3 records | |
| The Z1 profile's machine facts and the SP-12 conventions, on firmware 1.1.4: carried over on the source diff, the recheck waived by the owner (OD-5), and no air cut of Part AC showed otherwise | |

### Stops and findings

| # | Step | Program, line or command | What happened | Firmware, override | Disposition (who, when) | Issue |
| --- | --- | --- | --- | --- | --- | --- |
| | | | | | | |

### Deviations from this protocol

| # | Step | What was done instead, and why | Agreed by |
| --- | --- | --- | --- |
| D1 | Every first run (AC-02, AC-07, AC-11, FC-30) | Standing, from the safe-practice checklist's "10 % or less": the first run of a program starts at 50 % feed override, the lowest the Makera Controller offers | The project owner, OD-4, 19 Dec 2026 |
| D2 | Part FW | Standing, from the safe-practice checklist (section 1) and the air-cut procedure, which ask for the SP-12 recheck on a firmware other than 1.1.2 or 1.1.3: not run on 1.1.4, on the basis of the source diff | The project owner, OD-5, 20 Dec 2026 |
| | | | |

### Evidence kept

Add to the evidence folder, and list here: the build information (PRE-01); the posting logs and the comparison output (PRE-06, PRE-07); the simulation output and screenshot (PRE-11, PRE-12); the three program files and their setup sheets; the controller console logs of every session; the photos (MS-05, FC-40, the set-up in the machine); the videos, or where they are kept.

### Sign-off

| | Name | Date |
| --- | --- | --- |
| Operator | | |
| Project owner | | |

### What is not verified

- The nine carried-over programs are not run on the release candidate or on firmware 1.1.4. They rest on the comparison and, for the firmware, on the source diff alone: no unchanged program is run on 1.1.4.
- Firmware 1.1.4 is not confirmed on the machine by a test of its own (Part FW is waived). The feed rule is seen only through the air cuts' run times, and `G93` is not tested.
- The firmware analysis is of the published source. The binary on the machine and the ESP32 firmware were not examined.
- The machine facts are those of one Makera Z1 with one chuck and probe. Nothing here holds for another machine.
- The probe sequences were written from the firmware source and the rc3 record. The X touches have not been run on a Z1 before this session.
- 0.94.0-rc2 was compared on 31 Dec 2026 through a Linux nightly build of its commit. No build made by the Release workflow exists for it, and no Windows build was run here. The build the operator installs is checked by PRE-01 to PRE-07.
- A candidate after 0.94.0-rc2 has not been compared. PRE-01a and PRE-03 are the check on the day, and they stop the session if any file but the first-cut ones differs.
- That a safe Z of 35 mm clears the chuck, its jaws and the tailstock in the gate 5 set-up is the owner's statement and the rc3 cut's experience. The software checks 35 mm only against the setup's own minimum, which was set to 35. Steps MS-10 and FC-22 look at it on the machine.
- The changed first-cut LinuxCNC program has not been replayed in LinuxCNC (gate 3): that runs in CI only, and pull request #1310 was still a draft on 31 Dec 2026. Step PRE-02a holds the first-cut air cut until it has passed (OI-2381).
- The cause of the Finish tool-load warning was worked out from the G-code, not from the tool-load check's own output, and is not confirmed.
- The short-block slowdown (OI-992), the 63-character limit on the machine (OI-933) and the block-rate observations (OI-2144) are not tested here.
- The scripts in the evidence folder are one-off analysis helpers. They are not repository checks; the checks an operator runs are PRE-01a, PRE-03 and PRE-03a, which are plain git.

### Verification of the first-cut change (OD-1)

Done on 19 Dec 2026 on this record's branch, `main` at `d72f4920` merged in, OpenChuckCAM 0.93.0 debug build, Linux container, 4 vCPU. `cargo nextest` is not installed in that container, so the tests ran with `cargo test -p openchuck-cli --test e2e`.

| What | How | Result |
| --- | --- | --- |
| The new test fails first | `first_cut::req_set_06_req_op_14_the_first_cut_program_retracts_to_its_setup_safe_z_of_35_mm` against the unchanged golden program | Failed: the first rapid was `G0 X70.469 Y0.000 Z45.000 A135.000` |
| The setup change | The seven lines the nightly's CLI writes for `setup "Setup 1" --clearance 35,35 --min-clearance 35`, added to the committed setup file | "checks: no problems found" |
| The golden programs | `OPENCHUCK_BLESS=1` on `first_cut::req_gc_07_req_nfr_06_req_nfr_08_the_committed_project_writes_the_golden_programs_at_1_thread` | Two files rewritten; 57 lines changed in each: 55 `G0` lines and the two operation comments. No `G1` line and no F word changed |
| Gates 1 and 2, determinism (GC-07, NFR-06) | The ten `first_cut::` tests of `e2e`, among them the committed project at 1, 2 and all threads, the simulation at the stations, the one-tool check and the setup sheet | 10 passed, 103.75 s for the module side by side |
| No acknowledgement (GC-16) | The committed-project test now posts with no `--acknowledge-collision-warnings` and asserts no line "A possible collision" | Passed |
| The builder | `OPENCHUCK_BLESS_PROJECTS=1` rebuilt the project from `build_first_cut` with the new `--clearance` and `--min-clearance` arguments | The rebuilt setup file differs from the committed one only in its two random IDs; the programs are byte-identical. The committed folder was restored with its IDs |
| The nightly's CLI on the changed project | `openchuck-cli regenerate` and `simulate` (`post-warnings.log`, `first-cut-simulate.log`) | The same program as the golden file, the version line apart; "replay matches the toolpath"; simulation as before OD-1 |
| The gate 3 chunks | `cargo test -p xtask replay` (the bounded first-cut chunks keep every line and boundary state) | 12 passed |

Repeated on 31 Dec 2026 with `main` at the 0.94.0-rc2 commit merged in (OpenChuckCAM 0.94.0 debug build, the same container): the ten `first_cut::` tests of `e2e` passed (104.31 s), the safe Z test among them; `cargo fmt --all --check` is clean. The rc2 build posts the same program from this project (*The release candidate 0.94.0-rc2*).

Not verified here: the LinuxCNC replay of the changed program (gate 3, CI only; step PRE-02a, OI-2381); the clearance at Z 35 on the machine (MS-10, FC-22).

### Environment of the analysis

Linux container, 19 Dec 2026. Repository at `a46940fc` (`main`); tags `app-v0.55.0`, `app-v0.55.1`, `v0.55.0-rc3` and the nightly tag. The nightly's Linux archive `openchuckcam-nightly-20261218-11814e879-x86_64-unknown-linux-gnu` (sha256 `e34b00c9e562732a24a87bb110ed0f67a274d77970af5e2cea2e28cc224751a4`), whose `openchuck-cli --version` gives OpenChuckCAM 0.92.0, commit `11814e879b996dce20e831335e071faa247ad6a4`, uncommitted changes: no. Commands: `sample_projects` at that commit; `openchuck-cli regenerate <project> --post makera-z1 --tool-numbers keep --out <folder> --setup-sheet` (with `--acknowledge-collision-warnings` for three projects, two after OD-1); `openchuck-cli simulate` and `openchuck-cli machine` on the first-cut project; `classify.py`, `lobed_delta.py` and `fwtime.py` on the committed programs; `git diff v1.1.3 v1.1.4` in a clone of the firmware repository. The PowerShell forms of the commands in Part PRE were not run here; their `openchuck-cli` arguments are the ones that were.

The review of 31 Dec 2026: the same kind of container. Repository at `68917235` (`main`, tag `app-v0.94.0-rc2`), merged into this record's branch. The nightly Linux archive `openchuckcam-nightly-20261231-68917235d-x86_64-unknown-linux-gnu` (sha256 `e24654ccdf752624d1011f26108dea7f52062680954460530689e2c1cddbfa2a`), whose `openchuck-cli --version` gives OpenChuckCAM 0.94.0, channel Pre-release, commit `68917235db7f6478d39716724b4c8b33bf0df3bc`, uncommitted changes: no, built 2026-12-31T08:39:50Z with Rust 1.97.0. The projects were written by `sample_projects` on the merged branch; the tag's own first-cut setup file was put in a copy for the safe Z 45 row. The same `regenerate`, `simulate`, `machine` and `setup` commands as on 19 Dec. The GitHub Actions runs were read through the API. The `git` commands of step PRE-01a were run here with `HEAD` as the merged branch; the PowerShell forms were not.

## Open items

This record was numbered 0768 until 31 Dec 2026, and its evidence folder with it; `main` had by then reached 0775, so it is 0776. Copies handed out before that day carry the old number. Its open items have been renumbered as `main` and other branches took their numbers, the last time on 31 Dec 2026. They are now OI-2378 (the tool-load warning; before that OI-2363, OI-2366 and OI-2374), OI-2379 (the stick-out; before that OI-2364, OI-2367 and OI-2375), OI-2380 (the firmware confirmation; before that OI-2362, OI-2365, OI-2368 and OI-2376) and OI-2381 (the first-cut change against 0.94.0-rc2; first OI-2377). Copies of this record made before commit `730975ad` or at it carry the older numbers.

| ID | Item | State |
| --- | --- | --- |
| OI-2380 | The Z1 facts were measured on firmware 1.1.2 and 1.1.3; the machine is now on 1.1.4. Part FW would confirm them, or the owner waives it (OD-5) | closed by this record: the owner waived Part FW on the basis of the source diff (OD-5, 20 Dec 2026) |
| OI-2378 | The first-cut program's Finish operation raises a tool-load warning (26 stretches, 13.09 mm² against 6.35) that no record mentions. The owner accepted it for the cut in tooling board (OD-2, 19 Dec 2026). Why finishing takes that slice, and whether to change it, stay open; a fix to the project or to where finishing starts is a separate change that sends the program through gates 1 to 4 | open, added by this record |
| OI-2379 | Tool 104's library stick-out (29.3 mm) did not fit under safe Z 45 on the Z1 (27 mm at most), so the first-cut project posted only with an acknowledgement | closed by this record: the owner's decision OD-1 (19 Dec 2026) sets the first-cut setup's clearance to 35 mm, where a stick-out of up to 37 mm fits |
| OI-2381 | The first-cut change (safe Z 35) is not in the 0.94.0-rc2 tag, and its program has not been through gate 3, because pull request #1310 is a draft. The owner decided on 31 Dec 2026 that the pull request is merged (OD-7). Still needed before the first-cut air cut: gate 3 green on the program (step PRE-02a), which runs when the pull request is marked ready and again in the merge queue | open, added by this record on 31 Dec 2026 |
| OI-2152 | The repeat of the gate 5 first cut. Part FC is its protocol and record | open |
| OI-2154 | The step-by-step gate instructions still give values the rc3 findings replaced. This record's protocol uses the current values and does not edit the instructions. They also lack the acknowledgement at posting for `drilling` and `face_flow` (P2), give the first cut a safe Z of 45 and a 30 mm stick-out warning (W4) where OD-1 made it 35, and name firmware 1.1.2 only. The checklist and the air-cut procedure ask for the SP-12 recheck on a firmware other than 1.1.2 or 1.1.3, which the owner waived for 1.1.4 (OD-5); whether they should name 1.1.4 is the owner's to say | open |
| OI-992 | The short-block slowdown check on the Z1 (issue #693): not part of this record | open |
| OI-933, OI-2144 | The 63-character limit and the block-rate observations: see *Firmware 1.1.3 to 1.1.4*, limit 2 | open |

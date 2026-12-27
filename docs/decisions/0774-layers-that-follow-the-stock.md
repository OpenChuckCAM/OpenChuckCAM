# 0774: Limit tool load's layers follow the stock: each layer is the same share of the stock at every point (OP-29, SIM-16, GC-07, NFR-06, NFR-07, NFR-12; issue #844)

- **Status:** Accepted by the project owner on 27 Dec 2026 (relayed; decision 0049), with its amendment of decision 0698. Item 3's limit is the owner's answer of the same day (relayed).
- **Date:** 26 Dec 2026.
- **Issue:** [#844](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/844): the owner's test of 26 Dec 2026 found the layers running far above the material, and the review after it recommended this change. The issue stays open for the owner's check (OI-2340).
- **Requirements:** OP-29 (Limit tool load), SIM-16 (the tool-load measure), GC-07 and NFR-06 (determinism), NFR-07 (bounded, clear errors), NFR-12 (the user verifies the G-code). `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:** [decision 0698](0698-managing-tool-load.md) (accepted), Q4 *TL-2 makes smooth paths*: rule 5, and rule 6 beside a step in the stock; and the bound on points in its *As built (TL-2a)*. Rules 1 to 4, 7 and 8 stand.
- **Open items:** none added. OI-2340 stays open.
- **Library API:** no public change; the output changes. The Maximum ramp angle's description says the layers use it, and the application's form no longer calls it inactive when Limit tool load is on and Entry is not Ramp.

## Context

Rule 5 of decision 0698 raised a whole pass by the same amount for each layer: an equal share of the deepest stock anywhere in the heavy stretch. It also said that a layer that leaves the stock stays down and cuts air. Where a stretch is 21 mm deep in one place and 2 mm in another, every layer over the shallow part then runs in the air. On the public crankshaft, simultaneous finishing run first on the bar had its first cutting move 18 mm above the bar, and 29% of its cutting length was above the uncut bar.

Roughing first makes this rarer but does not cure it: the one stretch still relieved after roughing climbed 13.8 mm above the bar. The rule is the cause, so the rule changes.

## Decision

![Layers before and now, and a layer beside a step in the stock](0774-layers-that-follow-the-stock.svg)

1. **A layer is a share of the stock at each point (replaces rule 5's equal raise, in finishing).** With `n` layers over a stretch, layer `k` stands `(n - k) / n` of the way from the pass to the top of the stock, at every point along it. The pass itself is still the last. The number of layers does not change: the deepest stock over the least depth allowed, rounded up, the same all along the stretch. So no layer takes more than before, and where the stock is equally deep all along, the layers are the same as before.
2. **The top of the stock** at a point is the highest reading within a tenth of the tool's diameter along the pass. A layer is therefore already up when it meets taller stock, instead of running into its side, and this is the only place it stands above the stock. Where there is no stock over the pass at all (past the end of the bar, or a gap), the layer runs on level from the stock beside it: nothing is cut there.
3. **How a layer goes down (amends rule 6).** On level stock a layer goes down into the material no steeper than the operation's Ramp angle, as before. Where the stock falls, it goes down no steeper than the operation's **Maximum ramp angle** (15 degrees by default, and never less than the Ramp angle). This is the project owner's answer of 27 Dec 2026 (relayed): *Cap at max ramp*.
   - Up to that angle the tool follows the stock down. On a steeper fall, or beside a step however small, it goes down at the Maximum ramp angle until it has made up the fall, then at the Ramp angle again. What it leaves above the layer is cut on the next traverse, coming back.
   - Through what is already cut it may come straight down, because it cuts nothing there.
   - The angle is measured along the way the tool tip travels at the layer's height, the turn of the part included.
   - Climbing is not limited, and where the pass goes down a wall into deeper stock, the layer takes its share there at once, as the pass itself goes straight down. That share is within the depth allowed.
4. **When a layer is done.** The tool goes back and forth until, at every point, the layer is reached or what is left is no more than the next cut may take within the depth allowed. Without the second part, the foot of every steep dip would be gone over again for nothing: with the cap alone the simultaneous program below took 1:42:25, against 1:15:32 with it, for the same heaviest cut. A dip shorter than a tool diameter would take many traverses at the ramp angle, which is the pecking the owner ruled out, so the traverses of a layer are bounded by what a dip one diameter long needs. The next layer then passes level over the dip from the stock beside it, so the cut there stays within what is allowed, but for the ramp's fall across the dip.
5. **Points are counted as they are made** against Most points for layers, because the number of traverses now depends on the stock's shape. A stretch where one traverse for each layer is already too many is refused before any are made. The messages are the same.

```mermaid
flowchart TD
  Z["Heavy stretch: depth of the stock at each point (rules 1 to 4, unchanged)"] --> N["n = deepest / least allowed, rounded up"]
  N --> L["Layer k: height = (n - k) / n of the stock at each point"]
  L --> T["Traverse: on level stock down at the Ramp angle; where the stock falls, no steeper than the Maximum ramp angle; straight down only through what is cut"]
  T --> Q{"Reached, or the rest within what the next cut may take, at every point?"}
  Q -- "no, and within the bound" --> T
  Q -- yes --> M{"Last layer?"}
  M -- no --> L
  M -- yes --> P["The pass itself"]
```

All the finishing strategies with Limit tool load (helical, axial, indexed and simultaneous) make their layers in this one place, so they all change. Rotary roughing is left as it is: its one extra layer stands level at half the stock's deepest, at most half a Stepdown up, and its programs do not change.

## Consequences

- **The layers still go over the whole stretch.** Over shallow stock they are thin cuts instead of air, so the program gets only a little shorter, or no shorter, from this change alone (see the figures below). Roughing first is still the way to a short program, and the guide says so.
- **A layer's height changes along the pass** where the stock's does, so 0698's acceptance criteria on smoothness (turns between moves, and reversals along the tool axis) are to be read against the stock's own shape as well as the final pass's.
- **Programs change** only for finishing operations with Limit tool load on, and only where the depth of the stock varies along a heavy stretch. No project or library schema changes.
- **NFR-12:** a layer that follows the stock is not a statement that the cut is safe. The simulation's measure afterwards is the check, and the G-code is the user's to verify.

## Alternatives considered

- **Trim the layers where they leave the stock.** It would save the most time, but it lifts inside a stretch, which rule 7 forbids.
- **Hold each layer level and clamp it to the top of the stock.** It also stays within the stock, but over shallow stock the first layers would only rub along the surface, and the stock there would then be cut in few, uneven layers.
- **Limit every descent to the Ramp angle, in air too.** At 3 degrees a 10 mm step takes 190 mm to come down, all of it above the stock: the fault again.
- **Follow falls of up to 60 degrees into uncut material.** This was first proposed here, and measured, because it keeps the traverses few. The owner chose the Maximum ramp angle instead: a tool should not enter material more steeply than the operation's own setting says.
- **Come down only to what is already cut on every fall, gradual or not.** Built first and measured. On a box blank the stock rises and falls four times a turn, and the foot of each dip then needs many traverses at the ramp angle: the crankshaft test's path was five times as long (296,076 stretches measured, against 56,487 before the change).

## Verification

On `main` `bc7662f` (0.94.0) and this branch, in a Linux cloud container (4 cores). Only the public crankshaft and synthetic parts were used; nothing was cut or air-cut.

**The public crankshaft, uncut bar, limit 6.35 mm².** The example project (STEP, 38 mm bar, Z1 ball 3.175x22) with one new finishing operation and no roughing, as in the check pack, through `openchuck-cli regenerate` and `simulate`, release builds. "Above the bar" is read from the G-code: cutting moves (the fed links and entries included) whose tool tip ends more than 0.05 mm above the bar under the tool's disc, by length of travel. It is not the review's measure of length, so its percentages differ from the review's.

| Finish | Limit tool load | Furthest above the bar | Length above the bar | Programmed time |
| --- | --- | --- | --- | --- |
| Simultaneous | off | 0.9 mm | 2.1% | 28:34 |
| | on, before | 15.9 mm | 10.9% | 1:19:43 |
| | **on, now** | **1.0 mm** | **2.0%** | **1:15:32** |
| Axial | off | 1.0 mm | 8.5% | 44:41 |
| | on, before | 18.1 mm | 11.9% | 1:20:38 |
| | **on, now** | **1.0 mm** | **9.7%** | **1:19:27** |
| Helical | off | 1.0 mm | 16.5% | 41:33 |
| | on, before | 17.8 mm | 17.9% | 52:40 |
| | **on, now** | **1.0 mm** | **13.4%** | **48:55** |
| Indexed | off | 1.0 mm | 16.3% | 1:31 |
| | on, before | 18.4 mm | 30.3% | 6:34 |
| | **on, now** | **1.0 mm** | **5.2%** | **4:29** |

What is left above the bar is up to 1.0 mm, as with the limit off: the fed links and entries at the approach distance, not the layers.

- **The load.** The heaviest cut section is the same or a little lower in all four: simultaneous 17.38 before and 17.26 mm² now, axial 45.50, helical 55.40, indexed 48.18. The deepest overcut is unchanged in all four (0.0427 to 0.0459 mm).
- **Stretches past the limit:** simultaneous 116 before and 108 now, helical 2,223 and 2,249, axial 1,082 and 1,240, indexed 94 and 307. **Axial and indexed count more.** The simulation counts one stretch for each move, so a path of more moves counts more for the same load. By travel, measured with the 60 degree version (1,281 and 305 stretches) and not again since, axial had 416 mm past the limit before and 470 mm after, and indexed 101 and 149 mm. Of the increase, all of indexed's and 46 of axial's 54 mm is between 6.35 and 7.0 mm², within about a tenth of the limit. The likely reason is that where the pass goes down a wall into a pocket, a layer now takes its whole share there in one traverse, where before the ramp often split it over two. The Tool load warning still names them.
- **After roughing,** the simultaneous finish takes 28:28 (28:59 before; 18,802 moves, 19,437 before) and the roughing's program is the same length, moves and time as before.
- **The tutorial's example project** has Limit tool load on, so its program changes: the roughing is the same byte for byte, and the Finish (helical) has 19,955 moves instead of 20,091 and takes 26:23 instead of 26:34. Its layers make one fewer traverse, so every A position after them is one turn (360 degrees) lower and the line numbers shift; that apart, 19,053 of its 19,667 positions are the same. Its heaviest cut section is 4.34 mm² (4.33 before, limit 6.35), and it still has no stretch past the limit. The golden file `testdata/golden/examples/baluster_makera-z1.nc` was written again after this review of the difference.
- For every run but the simultaneous programs on the uncut bar, the simulations included, the tools' flute length and stick-out were changed in scratch copies (25 mm and 26 mm), because the example's own tools raise a warning that must be acknowledged before a program is written.

**Tests, by name:**

- `openchuck-path`, `load_relief::req_op_29_no_layer_runs_above_the_stock`: helical, axial, indexed and simultaneous finishing over a square bar and over a bar with a step half way along; no layer move ends above the stock within a tenth of a diameter of it. Against the old code it fails, 4.8 mm above the stock. It takes about 30 s.
- `openchuck-path`, unit tests in `load_relief`: `req_op_29_each_layer_is_its_share_of_the_stock_at_every_point`, `req_op_29_gradual_dips_in_the_stock_take_no_more_traverses_than_level_stock`, `req_op_29_a_layer_enters_falling_stock_no_steeper_than_the_maximum_ramp_angle` (a steep wave and 0.2 mm steps; it failed against the 60 degree version), `req_op_29_a_layer_goes_into_material_no_steeper_than_the_maximum_ramp_angle_beside_a_step`, `req_op_29_a_dip_too_short_to_ramp_into_is_not_pecked_at`, `req_op_29_over_a_gap_in_the_stock_a_layer_runs_on_level` and `req_op_29_req_nfr_07_the_layers_stop_at_the_points_they_may_make` (which replaces the test of the estimate made before).
- `load_relief::req_op_29_a_stock_read_by_rays_is_read_across_the_tool` now looks for raised cuts where the rib is under the tool's edge, not on the shallow turns before it, whose layers no longer stand high.
- `openchuck-app`, `flute_check::req_op_29_req_sim_16_a_new_simultaneous_finish_on_the_crankshaft_blank_is_relieved` (STL, box blank): with the limit on, 56 of 35,571 stretches past it, the heaviest 21.61 mm² (74 of 56,487 on 22 Dec 2026, the heaviest 21.07 mm²).
- `openchuck-app`, `operation::req_op_29_req_op_11_the_maximum_ramp_angle_is_active_with_limit_tool_load`: the form's label.
- `cargo nextest run -p openchuck-path -p openchuck-cli`: 1,614 tests, all passed, in two parts because the container restarted after 1,366. `cargo nextest run -p openchuck-app`: 1,209 run, all passed, 1 skipped by the default profile. `cargo clippy --workspace --all-targets` is clean, and `cargo xtask deps`, `licences`, `records`, `numbering`, `trace` and `testdata` pass.

**Not verified:** how the layers look in the application's Simulate step, and generation time on the owner's computer (OI-2340); a leaned tool's layers against the shank and holder beyond what generation checks; coverage (it runs nightly). The guide's screenshots were not taken again.

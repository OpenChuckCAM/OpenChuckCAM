# 0761: Simultaneous finishing reads its contacts where they are: the gap's face normal, the probe where a ray misses, raised tools in the region, and the contact angle (OP-05, OP-06, OP-12; issues #1206, #1221, #1222, #1223, #1224)

- **Status:** Proposed on 14 Dec 2026, for the project owner's review.
- **Date:** 14 Dec 2026.
- **Issues:** [#1206](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1206) (gouge depth at a mesh edge), [#1221](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1221) (adaptive spacing where the drive ray misses), [#1222](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1222) (raised cut points and the region), [#1223](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1223) (the seed's continuity test and comments, with #1225 folded in), [#1224](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1224) (the round tip's contact angle). All five were raised in the reviews of #1057 and #1194.
- **Requirements:** OP-05 and OP-06 (simultaneous finishing, the axis following the normal), OP-12 (never cut into the model beyond the tolerance), OI-138's region constraint, NFR-06 and GC-07 (determinism), NFR-12 (the user verifies the G-code). `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Builds on:** [decision 0729](0729-continuous-seed-and-whole-tool-clearance.md) (the continuous seed, Q1 A; the gouge confirmed by the tool point's own depth), [decision 0363](0363-simultaneous-finishing-off-axis-sections-walls-and-held-ends.md) item 2 (the raised tool), [decision 0759](0759-split-a-move-with-no-middle-at-a-pivot.md) (the tool dropped at a move's middle), [decision 0239](0239-adaptive-pass-spacing.md) (adaptive spacing's probe and query limit).
- **Open items:** closes OI-2327 (#1206). None added.
- **Library API:** breaking. `openchuck-path`'s `ToolGap` gains a public field, so the workspace goes to 0.91.0 ([decision 0048](0048-pre-1-0-api-changes.md)).

## Context

Five review findings on `crates/openchuck-path/src/simultaneous.rs`, each a place where the code read a contact somewhere other than where it is:

1. **#1206.** A move the Thorough gouge check cannot prove is called a gouge only when the tool point it found is confirmed inside the part by its own distance to the surface (decision 0729; `depth_inside`). The tool point was rebuilt from the face point `at` along the normal `project` gives there. The gap is measured along one triangle's own normal, but at a mesh's edge or corner `project` gives the mean of the faces meeting there, so the rebuilt point can be off the tool. Only the gouge warning's wording depends on it: the move is left out either way.
2. **#1221.** For a ball or tapered ball the drive drops the tool along the drive ray's line first (decision 0729), so a pass can rest on a rim beside a gap narrower than the tool where the bare ray meets nothing. Adaptive spacing's probe (`Stations::probe`) cast the ray first and returned nothing on a miss, so a station whose passes rested only on such contacts measured no excess and got no pass added.
3. **#1222.** After the last halving a move that still cuts in is kept as two moves through the tool raised at its middle (`raised_on`); a move with no tool at its middle is split at the tool dropped there (decision 0759, `pivot`, through `raised_on`). That tool comes from the drop on the straight move's line, which was not checked against the region, unlike the seeded tools (`node_or_lost`), so a cut point could rest outside the selection.
4. **#1223.** The mesh case of `req_op_05_seed_is_continuous_over_a_sharp_edge_of_a_mesh` checked only that each contact is not outside the bar, so a contact inside it passed. The comments on `ray_line` and `rolling_seed` said the placed tool is continuous because its line is; the shoulder of `req_op_12_a_long_move_with_no_tool_at_its_middle_is_not_fed_across` shows two tools as close as wanted on the track more than 4 mm apart.
5. **#1224.** For a round tip on a mesh the drive's normal is smoothed from four rays about the contact (`smoothed_normal`), cast at the contact's X about the section's centre there (OP-26). The contact's polar angle was taken about the centre at the drive ray's X, so where the centre moves along X the four rays straddled another point.

![The three geometric cases: the face normal at a mesh edge, a round tip resting on a rim where its ray misses, and the contact angle about the centre at the contact's X](0761-simultaneous-contact-and-spacing-fixes.svg)

## Decision

1. **The gap carries its face's normal (#1206).** `ToolGap` gains `normal: Option<UnitVec3>`: with a real value, the outward unit normal of the face (a triangle of the surface's tessellation) the found value was measured along, so the tool point found is `at + normal * upper`; `None` with no real value. `ToolGap::min` keeps it with its point. `depth_inside` rebuilds the tool point along it, and confirms nothing for an answer without one. Carrying the normal rather than the tool point keeps `at` as it is for every other reader. It is a breaking change of the library API, so the workspace takes 0.91.0 (decision 0048).
2. **The probe where the ray misses (#1221).** Where the drive ray meets nothing, the probe drops a round tip along the ray's line, as the drive does, turns it with the normal at that contact (towards the tool's centre) and drops the turned tool, with the region check as before. Where the ray meets the part the probe is unchanged (the facet normal at the ray's point), so adaptive spacing's measurements change only where they were missing. A flat bottom still finds nothing where the ray misses, as its drive does. The probe makes at most three geometry queries either way (one ray and two drops), so `probe_cost` stays 3 and the query reservation of decision 0239 item 8 is unchanged.
3. **Raised tools are checked against the region (#1222).** `raised_on`, which places both the raised tool and the tool dropped at a move's middle, returns nothing where the region forbids cutting with that tool (`RegionConstraint::allows`, as for the seeded tools). The move is then kept unraised only if its cut in is within the tolerance; otherwise the pass breaks there, as at the region's edge (the move becomes a link), with the Thorough gouge check off and on. With the check off, such a move at the region's edge no longer refuses the operation. In the proof's split (check on), a raised or dropped tool the region forbids is no split, and the move is left out and listed as before.

   ```mermaid
   flowchart TD
     A[Move still cuts in after the last halving] --> B{Raised or dropped tool at its middle?}
     B -- none found --> E{Cut in within the tolerance?}
     B -- found --> C{Region allows it?}
     C -- yes --> D[Two moves through it]
     C -- no --> E
     E -- yes --> F[Kept unraised]
     E -- "no, region forbade it" --> G[Pass breaks there]
     E -- "no, nothing found" --> H[As before: refused, or left out and listed]
   ```

4. **The seed's test and comments (#1223).** The mesh test asserts every contact lies on a face of the bar to 1e-9 mm, for both tools and both tilts. The comments say what holds: the ray's line moves continuously where the ray's first surface point jumps, so the seed does not jump with the drive point and the tool rolls round a sharp convex edge; the placed tool can still jump where the part it rests on changes in a step (beside a shoulder), and those moves are tested as any other.
5. **The contact angle about the centre at the contact's X (#1224).** The round tip's contact angle is taken about `centre_at(contact.x)`, the centre `smoothed_normal`'s rays are cast from at that X. Where the centre is the same at both X values (on the axis, or constant along X) nothing changes.
6. **Programs.** Items 2, 3 and 5 change programs, for new and saved operations alike, only where they apply: adaptive spacing with a round tip where rays miss; operations limited to a region, at its edge, where a raise or a dropped tool would rest outside it; and round tips on a mesh whose drive aims at section centres that move along X. Item 1 changes only the wording of a gouge warning; item 4 changes nothing. The same project and version still give the same program on any thread count (NFR-06).

## Alternatives considered

- **#1206: carry the tool point instead of the normal.** Equivalent for `depth_inside`, but a point with no meaning when there is no real value, and the normal is what the search already holds. **Rebuild without changing the API** (find the triangles through `at` in the tessellation and take the one whose rebuilt point lies on the tool): no public change, but it searches the mesh again, cannot tell two triangles apart at a flat edge, and guesses what the search knew. Not chosen.
- **#1221: make the probe read the drive itself (`Plan::drive`), with its smoothed normal.** Closer to the passes, but on a mesh it costs four more rays a probe (`probe_cost` 3 to 7), so adaptive spacing would meet its query limit sooner on every part, and it would change the probe's angle where the ray meets the part, so every adaptive program would change. **Drop first for every round tip**: changes the angle everywhere too. Not chosen.
- **#1222: refuse the operation, or leave the move out and list it, when the raise rests outside the region.** The region's edge is not a gouge: breaking the pass there is what the strategy does at the region's edge elsewhere (`edge`), and no move cutting past the tolerance is kept. Not chosen.

## Consequences

- `openchuck-path` 0.91.0: a host building a `ToolGap` literal adds `normal` (the crate's changelog says how). The library family's other crates take the version with no change.
- The user guide's release notes list the four fixes users can notice; the user guide's pages need no change, as they already describe what the operation now does.
- OI-2327 closes.

## Verification

Environment: debug test builds (`cargo nextest run`), 4-core container; base `main` `ee327ab`; the change is the pull request's head commit.

**Tests (by requirement ID), written first; each new behavioural test was seen to fail before its fix, for the reason the issue gives.**

- #1206: `simultaneous::tests::req_op_12_req_nfr_12_a_cut_found_at_a_mesh_edge_is_measured_along_its_face_s_normal`: on the cube, a found value 0.02 mm under the top face at its edge with the side is measured along the top's normal; its tool point lies on the side face, so no cut is confirmed (the mean normal `project` gives there is 45 degrees off, and the point rebuilt along it was 0.014 mm inside); in the face's middle the depth is 0.02 mm as before; an answer with no real value confirms nothing. `simultaneous::tests::req_op_12_the_tool_gap_carries_the_normal_its_value_was_measured_along`: a real `MeshSurface::tool_gap` answer for a ball 0.011 mm into the cube's top, and into its side with the tool along X, carries that face's normal, and `at + normal * upper` is the ball's tip to 1e-9 mm. `gap::tests::req_op_12_a_search_that_found_nothing_within_its_bound_has_not_shown_the_tool_clear` checks the normal is kept with a real value and dropped without one.
- #1221: `simultaneous::tests::req_op_05_adaptive_spacing_measures_a_round_tip_where_its_ray_misses`: two discs with a 0.6 mm gap and no core; at X 5.3 the ray meets nothing, the drive rests a 3 mm ball on a rim, and the probe now returns that contact (before: nothing), with exactly `probe_cost` (3) queries counted; on a disc, as before, within `probe_cost`.
- #1222: `simultaneous::tests::req_op_12_a_raised_tool_where_the_region_is_not_selected_is_not_a_cut_point`: round the edge of the square bar of decision 0759, X 5.5 to 6.5, 41 to 49 degrees, the region the bar less a strip across the edge at X 5.9 to 6.1; after the last halving, with a middle tool (the raise) and without one (the dropped tool), with the check off and on: every cut point rests where the region allows, every kept move reaches no more than the 0.01 mm tolerance into the bar (101 poses a move), and the last point is the move's end. Before the fix a cut point rested at X 6, Y 5, Z 5, in the strip.
- #1223: `simultaneous::tests::req_op_05_seed_is_continuous_over_a_sharp_edge_of_a_mesh`, strengthened; it passes: no contact was inside the bar.
- #1224: `simultaneous::tests::req_op_06_req_op_26_a_round_tip_s_drive_normal_is_read_at_its_contact`: a sphere's mesh (radius 8) with the drive aiming at a centre moving 0.5 mm in Y per mm of X, a 3 mm ball at X 11 to 16, its contact 0.16 to 0.94 mm from the ray's X: the drive's normal is within 0.5 degrees of the sphere's at the contact (0.03 to 0.42 degrees; before, 0.60 to 3.83), and the same with the centre on the axis.
- Existing tests: RESULTS_PLACEHOLDER

**Not verified.** RESULTS_NOT_VERIFIED

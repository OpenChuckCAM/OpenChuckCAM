# 0748: Imported stock is a model reference the host resolves (lane CLAW; SET-04)

- **Status:** Proposed by lane CLAW.
- **Date:** 29 Nov 2026; items 4, 5 and 7 rewritten on 1 Dec 2026.
- **Lane:** CLAW. This record's work alone, rebuilt from `main` `5a5d7b7d` on 1 Dec 2026; the lane's other records (0742 to 0744) are not in this branch.
- **Issue:** the owner's request of 29 Nov 2026: machine a closed-loop part on the Makera Z1 from a square blank whose corners have been chamfered off by hand, so the blank is not any of the shapes `Stock` offers.
- **Requirements:** SET-04 (use an imported model as custom stock), SET-03, SET-05, SET-09, IMP-03, IMP-05, PRJ-02, SIM-03, NFR-05, NFR-07. Generated G-code remains the user's to verify before running it on a machine (NFR-12).
- **Amends:** [decision 0160](0160-held-region-is-the-stock-section.md) item 1, for imported stock only: its held region is the blank itself over the gripped length, not the box round it, and a mesh becomes a kind of `Solid` (item 5; the owner's direction of 1 Dec 2026, in the lane session). SET-04 is built as written; no requirement or architecture edit.
- **Numbers:** decision 0748, project schema 31 (30 is lane SIMUL-EDGE's, not yet merged), and OI-2323 and OI-2329: each the next free on 2 Dec 2026 across `main` (`5a5d7b7d`), every remote branch and the local lane branches. This record was first drafted as 0741; unmerged branches hold 0741 to 0744 (lane PATH-QUALITY) and lane CLAW's later local records 0745 to 0747, of which 0745 is taken on `main` and will itself be renumbered.

## Context

`Stock` has had an `Imported { mesh }` variant since slice 1, but nothing implemented it. The setup checks warned "imported stock is not available yet, so it is not checked", `Stock::bounds` and `Stock::radius` returned `None` for it, and both `AnalyticStock::from_stock` and `DexelStock::from_stock` refused it. The setup form showed the shape but did not offer it.

The owner's blank is a square bar with a 10 mm x 10 mm chamfer taken off each corner by hand. The chamfers matter: on a 66.8 mm square the corners stand 47.2 mm from the rotary axis, and chamfering brings that to 40.8 mm, under the Makera Z1's 45 mm clearance radius. No `Cylinder`, `Box` or `OffsetBoundingBox` describes that solid, and a `Box` that encloses it would put 6 mm of material that is not there above the clearance, so the links would be refused.

## Decision (proposed)

![Why the owner's blank needs imported stock](0748-imported-stock-is-a-model-reference.svg)

1. **The stored form and the resolved form are different types.** `openchuck-types` may not depend on `openchuck-project` (architecture section 12), so it cannot hold a `ModelId`; and geometry does not belong in the project's TOML at any size. So:
   - `openchuck-project` gains `StockSpec`, the stored form: `Shape(Stock)` for a cylinder, a box and the offset bounding box, which write exactly the table they always wrote, and `Imported { model: ModelId }`. `Setup::stock` becomes `Option<StockSpec>`. A stock table that holds a mesh is refused when the file is read, and `StockSpec::validate` refuses one built in code.
   - `openchuck-types::Stock` stays the resolved form the libraries see, with `Imported { mesh: TriangleMesh }` unchanged.
   - `openchuck-app` resolves one to the other, loading and placing the mesh exactly as it already does for the part (item 7).
2. **The stock model is a full model reference (the owner's choice of 29 Nov 2026).** The stock file is a `ModelRef` like the part: copied into the project's `models/` folder under its content hash, with the file name it was added under, its own units override (IMP-03) and its own placement steps (IMP-05). It is placed independently of the part, so a blank that was not aligned with the part in CAD can be aligned in Setup.
3. **What learns to measure a mesh.**
   - `TriangleMesh::bounds` and `radius_about_x` measure the vertices, and `Stock::bounds` and `Stock::radius` use them. `SetupWarningKind::ImportedStock` is removed, with the two filters that skipped imported stock in the setup checks.
   - `openchuck-path` gains `MeshStock`, a `StockModel` over the bounding-volume hierarchy `MeshSurface` already builds: `contains`, `ray_entry`, `max_radius`, `x_extent`, `reach_profile`, and `spans_along`, the stretches of a ray that are inside the solid. `stock_model` gives the right model for any `Stock`.
   - `DexelStock::from_stock` gains an `Imported` arm: each column's material is `spans_along` down the dexel axis.
4. **A mesh that is not a closed solid is refused, not guessed (NFR-07).** The surface is checked once, when the stock is built: every edge must be used as often one way round as the other, which is what it means for the faces on its two sides to agree which side is out. Where one is not, the stock is refused, saying how many edges are open and where one of them is, and no path is made. It never assumes the missing face.

   With the surface known closed, the material along a ray is read stretch by stretch: the crossings divide the ray, and each stretch between two of them is material when its middle is inside the solid. A ray that only touches an edge on its way past reads a crossing that is neither in nor out; the stretches on either side of it are still each read for what they are, so nothing is dropped and air is never taken for material.
5. **The held region is the blank itself over the gripped length.** On imported stock, with no holding diameter, the held region is the part of the blank between the two ends of the gripped length: the blank's mesh cut at those two planes and closed across each cut with the blank's own section there (`Solid::between`). It is exact for any blank: a section that curves inward, has a hole through it or is in several pieces is closed as it is. A box and the offset bounding box keep their box (decision 0160), and a holding diameter gives a cylinder as before.

   For this a closed mesh becomes a kind of `Solid`, beside the cylinder, the frustum and the box (`Solid::from_mesh`). It answers every query a solid answers, from its triangles through their hierarchy as the model's own mesh does, so the strategies' target, the facing protection, the simulation, the comparison with the part, the selection notes and the drawing all take it as they take any held region. The facing proofs that reason about a round solid's radius ask `Solid::is_round` and leave a mesh, like a box, to their general bound. `Solid` is no longer `Copy`: a mesh solid shares its triangles, so copying one is still cheap, but it is cloned explicitly.

   This settles OI-551. An earlier draft held the blank by the convex hull of its section, with at most sixteen sides; that held more than the blank wherever the section was not convex, and needed an exception in the comparison with the part for the faces that ran where the blank never had material. Neither is needed now.
6. **How the held region is drawn.** The viewport shades the held length of the blank and draws its feature edges, the cut ends included; the Setup panes show it by its extent, as they show a box.
7. **Project schema 31.** The three existing shapes serialise exactly as before, so the 30-to-31 step changes only the number and refuses a schema 30 file that already holds `type = "imported"`, as schemas 12 and 29 did for their additions. Schema 30 is lane SIMUL-EDGE's and not yet merged: this lane passes through it with a step that changes nothing, which that lane's merge replaces (the claims table's rule 2). A setup whose imported stock names a model the project does not hold is refused when the project is loaded.
8. **One blank, read once, and handed on.** An imported blank is read from its file and is a mesh of any size, so it is read in one place and shared as an `Arc<Stock>`:
   - `model::resolved_stock` is the only code that turns a stored stock into a resolved one.
   - The application calls it: once per setup for each change of the project, and not even then for a blank whose model (file, content hash, units and placement) is as it was when it was last read. `Application::setup_stock` gives the result, or why the stock could not be read, and `setup_blank` the stock alone.
   - Everything the application starts is handed that result and reads no file itself: the scene, the workholding checks and default tabs, the project checks, the forms and panes, the setup sheet, and generation. A run keeps the stocks it was handed beside the project it was made from, so playback, the deviation colours, posting and the export checks measure what the run measured.
   - A single operation generated without an application (`generate_operation`) reads its setup's stock once for that operation.
9. **Where it is chosen.** The Setup section offers Imported beside Cylinder, Box and Bounds; choosing it takes the first model that is not the part, and a Solid row names it. With no such model the stock stays as it was and the section says the blank's model is needed, until another shape is chosen or the blank is imported; it offers to import the blank, and the model added from the dialog it opens becomes the setup's stock, as its own undoable step after the import (the owner's request of 2 Dec 2026). An import that is cancelled, or started any other way, leaves the stock alone. Since an imported blank has no numbers to edit, the section shows what it measures: its size along and across the axis, and how far it reaches from the axis. The command line takes `--stock imported=MODEL`. The setup sheet names the model and then measures the blank.
10. **How the blank is drawn.** In the viewport and the end view an imported blank is drawn by its own feature edges (the edges where its faces meet at more than the crease angle), not by the box round it: a chamfered bar shows its chamfers.
11. **Library version.** `Setup::stock` changes type, `SetupWarningKind::ImportedStock` goes and `Solid` stops being `Copy`, so this is a breaking change under decision 0048: the workspace goes to 0.86.0, with changelog entries.

## Alternatives considered

- **Keep the mesh in `Stock` and write it into the project file.** Size does not rule this out: the owner's own blank is about 28 triangles. It is rejected for what it cannot do. SET-04 asks for "a casting or a pre-cut blank", and a casting is a surface of any size. And a stock chosen from a file wants everything the part already gets: the file copied into `models/` under its content hash, so the project notices it changing on disk; a units override (IMP-03); and placement steps (IMP-05). Geometry pasted into the project file has none of those.
- **A chamfered-box stock shape beside `Cylinder` and `Box`.** This would cover the owner's blank with four numbers and no import. It is rejected because it answers this blank and not the requirement: SET-04 is for any imported solid, and the next blank cut by hand will not be a chamfered box either.
- **An opaque string key in `openchuck-types::Stock`.** Avoids the second enum, but puts a project concept in the base crate and leaves `Stock::bounds` unable to measure its own stock. Rejected.
- **Place the imported stock by the part's own placement steps.** One less thing to set, but a blank modelled in its own file cannot then be aligned at all. The owner chose independent placement.
- **Hold the blank by a simpler solid round its section** (its bounding box, as decision 0160 had it, or the convex hull of the section). Either keeps material the chuck does not hold and leaves faces in the target where the blank never was. Rejected for the blank itself (item 5).
- **Carry "a solid or a mesh" in the list of held regions** instead of making a mesh a `Solid`. Every consumer of that list, in `openchuck-path` and `openchuck-app`, would then need a second arm. Rejected: one type that answers the same queries is the smaller change and leaves nothing to forget.

## Consequences

- `crates/openchuck-types`: `TriangleMesh::bounds` and `radius_about_x`, `Stock::bounds` and `radius`, the setup checks and the removed warning.
- `crates/openchuck-project`: `StockSpec`, schema 31 and its migration step, the example projects' `schema = 31`.
- `crates/openchuck-path`: `MeshStock` and `stock_model` (`stock.rs`); the mesh kind of `Solid`, `Solid::from_mesh`, `between`, `as_mesh` and `is_round` (`solid.rs`); cutting a closed mesh between two planes (`slab.rs`).
- `crates/openchuck-sim`: the `Imported` arm of `DexelStock::from_stock`.
- `crates/openchuck-app`, `apps/openchuck-ui`, `apps/openchuck-cli`: resolution, the setup form and panes, the drawing, `--stock imported=MODEL`.
- `user-docs/src/`: the Stock page gains the Imported shape and the command-line reference its option; a changelog line under *Development version*.

## Open items

- **OI-551:** closed by item 5.
- **OI-2323:** a mesh that is not a closed solid is refused when a setup first uses it as stock (item 4). Refusing it when the model is imported, with the open edges shown in the viewport, would catch it sooner.
- **OI-2329:** `MeshStock`'s reach profile bounds each triangle by its box, so it is no tighter than the box about the axis. It never makes the flute check worse (that check takes the smaller of it and the bound from `max_radius`), and its value is the extent along the rotary axis.

## Verification

Run on this branch (Linux x86-64, rustc 1.97.0, 1 Dec 2026), with `cargo test`, since `cargo nextest` is not installed on this machine.

What was verified, by test:

- **Measuring a mesh (item 3).** `openchuck-types` `setup`: `req_set_04_imported_stock_is_measured_from_its_mesh`, `req_set_04_req_set_06_imported_stock_is_checked_against_the_clearance`, `req_set_04_req_nfr_07_a_bad_imported_mesh_is_refused`. `openchuck-path` `mesh_stock`: a mesh stock holds its own material, its radius follows the chamfer, its reach profile bounds the material, an unusable mesh is refused. `openchuck-sim` `imported_stock`: an imported box matches the same box as stock, and the simulated blank has no material at a chamfered corner.
- **A surface that is not closed (item 4).** `mesh_stock`: `req_set_04_req_nfr_07_a_surface_that_is_not_closed_is_refused` (a missing face, a face turned inside out, and two boxes that share an edge, which is accepted), `req_set_04_req_sim_03_the_material_along_a_ray_is_each_stretch_inside`, `req_set_04_req_nfr_07_a_ray_that_grazes_an_edge_still_reads_the_material_after_it`. `imported_stock`: `req_set_04_req_nfr_07_a_mesh_that_is_not_closed_is_refused`.
- **The held region (items 5 and 6).** `openchuck-path` `slab`: a bar cut between two planes is the bar over that length; a cut at or past the blank's end keeps the end; a section that curves inward is closed as it is; a hole and a taper are kept; an inside-out mesh and an empty length. `solids`: `req_set_09_a_held_length_of_a_blank_is_the_blank_there_and_nothing_more` (volume, area, containment, the ray, the closest point and the tool drop meet the chamfer, not the box's corner), `req_set_09_a_mesh_solid_answers_as_its_own_surface_does`, `req_set_09_req_nfr_07_a_round_blank_is_cut_and_an_open_one_is_refused`. `openchuck-app` `workholding`: `req_sim_05_req_set_09_a_held_length_of_an_imported_blank_is_compared_as_the_blank`; `workholding_view`: `req_set_09_req_ui_03_an_imported_blank_is_held_and_drawn_as_itself`.
- **The stored form (items 1 and 7).** `openchuck-project` `persistence`: `req_set_04_req_prj_04_imported_stock_is_saved_as_a_model_reference`, `req_set_03_req_gc_07_a_shaped_stock_is_written_as_before`, `req_set_04_req_nfr_07_a_premature_or_dangling_imported_stock_is_refused`, `req_set_04_req_nfr_07_a_mesh_in_a_stock_table_is_refused`.
- **End to end, and read once (item 8).** `openchuck-app` `simulation`: `req_set_04_req_sim_06_a_job_on_an_imported_blank_generates_and_posts`, which also checks that the run measured the very blank the application read and that an unrelated change does not read it again.
- **Choosing it (item 9).** `openchuck-ui` `req_set_04_req_ui_07_choosing_imported_stock_takes_a_model_or_says_what_it_needs`: clicking Imported with only the part in the project leaves the stock and says the blank's model is needed (the owner's report of 2 Dec 2026: the click did nothing), and with a blank in the project it takes it. `req_set_04_req_ui_07_the_stock_section_offers_to_import_the_blank`: the offer opens the import dialog, a cancelled import leaves the stock, the model added becomes the stock, and a later ordinary import does not replace it. `openchuck-cli` `req_set_04_cli_takes_an_imported_model_as_the_stock`.
- **Drawing (item 10).** `openchuck-app` `scene`: `req_set_04_req_ui_03_an_imported_blank_is_drawn_by_its_own_edges`; `setup_panes`: `req_set_04_req_ui_03_an_imported_blank_is_drawn_by_its_own_edges_in_the_end_view`.

Results, on 1 and 2 Dec 2026, Linux x86-64, rustc 1.97.0, the working tree of this record's commit:

- `cargo test -p openchuck-types -p openchuck-path -p openchuck-project -p openchuck-sim -p openchuck-app -p openchuck-ui -p openchuck-cli --no-fail-fast` (`cargo nextest` is not installed here): every test passes. In the one full run four failed: three in `openchuck-app` `operation` whose expectations were wrong (two had another record's values, one an old wording of the refusal), corrected and run again with the whole `operation` module (72 pass); and `openchuck-ui` `req_prj_08_equivalent_path_forms_name_the_same_project`, a wait that ran out while the machine was loaded, which passes on its own. The full run took 40 minutes for `openchuck-app` and 19 for `openchuck-path`; no test this record adds takes more than a few seconds.
- The full run was on `main` `0c66abb8`. After the rebase onto `5a5d7b7d` (three conflicts, each keeping both sides: `pipeline.rs`, where lane REGEN-GAPS and this record each added a field to `Regeneration`, a changelog and a test file) the same test command was run again in full and every test passed, with nothing run a second time, and the checks below were run again.
- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets`: clean.
- `cargo xtask deps`, `licences`, `messages`, `records` and `trace` (106 of 106 P1 requirements have tests), and `cargo xtask changelog check-pr --base origin/main`: ok.

Not verified on this branch:

- The owner's own job (the claw in a chamfered 58 mm bar). The lane's earlier branch generated, simulated and posted it, but with the hull held region and with the lane's other three records present, so those figures are not carried here.
- The interface by hand, which is the owner's end-to-end test before any pull request.
- Line coverage of the changed crates (`cargo llvm-cov` is not installed on this machine) and `cargo-semver-checks` (not installed either; the family is bumped to 0.86.0 for the breaking changes named in item 11).
- CI: nothing has been pushed.

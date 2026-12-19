# Changelog

## Unreleased (issue #1305; not breaking)

- **Fixed:** the setup check's advice on the stock's Start X says that the field is measured from the work zero, so the distance measured from the rotary reference point is entered minus Zero at X.

## 0.93.0

- **Family release (0.93.0; issue #1255):** no change to this crate; `openchuck-path`'s `RegionConstraint` gains `placed_on`, the surfaces its contacts are dropped on.

## 0.92.0 (machining time estimate; issue #1001; decision 0751)

- **Added (breaking):** the optional `MachineProfile::max_rotary_acceleration` (`units::RotaryAcceleration`, deg/s², SET-08) and `MachineProfile::tool_change_time` (`Seconds`), each written only when set; `validate` refuses an acceleration that is not finite and above zero and a negative or non-finite tool-change time. `ProfileField` gains `RotaryAcceleration` and `ToolChangeTime` (`ProfileField::ALL` has 17 entries). The struct's fields are public, so a literal of `MachineProfile` needs the new fields, and an exhaustive `match` on `ProfileField` the new variants.
- **Added:** the module `timing` (SIM-08): `TimeLimits` (from a profile with `TimeLimits::of`), `GroupTime` and `group_time`, a group's estimated time as its moves, the time the A axis loses to its acceleration limit and a tool change, and `rotary_acceleration_seconds`, which plans the A speeds over the group as a look-ahead planner does, so a move too short for its ramp is charged only for the speed it reaches.

## 0.91.0

- **Family release (0.91.0; issue #1206):** no change to this crate; `openchuck-path`'s `ToolGap` gains `normal`, the normal of the face its found value was measured along.

## 0.90.0 (TOOL-LOAD, TL-1b; issue #844; decision 0698, accepted)

- **Added (breaking):** the optional `CuttingData::largest_cut_section` (mm²), the most material the tool should remove per millimetre it travels in a material. It is written only when set, must be finite and above zero (`CuttingData::validate` names `<field>.largest_cut_section`), and an entry without it takes the fallback rule of the record. The struct's fields are public, so a literal of `CuttingData` needs the new field.

## 0.89.0

- **Family release (0.89.0; SE-PERF; issues #1014, #1043 and #1070):** `openchuck-path` splits a B-spline piece that closes on itself across, bounds a trim segment from the hull cells it crosses, and keeps a ray's crossing on a face's edge; `openchuck-gcode`'s replay check accepts poses one written unit of A apart when the words are held as binary32 floats; no change to this crate.

## 0.88.0

- **Added:** `MemoryLimit { bytes }` and the field `JobContext::memory`, the most memory a job may account for, as its host sets it; `JobContext::new` gives none. Not breaking: `JobContext` already has a private field, so it is built only through its constructors. `JobContext::with_memory` sets it, and `JobContext::with_progress` gives the same context reporting elsewhere, keeping its cancel token and memory limit (PATH-QUALITY; issue #847).

## 0.87.0

- **Family release (0.87.0; PATH-QUALITY; issue #1099):** `openchuck-path` faces a free end's angle to the layer a ray-measured sample allows, where a nearer sample only the probe found would have held it a Stepdown up; no change to this crate.

## 0.86.0

- **Family release (0.86.0; SIMUL-EDGE; issues #914, #710, #1017 and #1009):** `openchuck-path` gains the tool gap query and simultaneous finishing's Thorough gouge check (a breaking change to `SurfaceSource` and `UnreachedReason`), and reads a move's cut in at the face the tool rests on; no change to this crate.

## 0.85.0

- **Family release (0.85.0; PATH-QUALITY; issues #1076 and #1083):** `openchuck-path` keeps an end the probe alone meets a Stepdown off the rotary axis and refines face flow's notes on a face that closes round on itself; no change to this crate.

## 0.84.0

- **Family release (0.84.0; PATH-QUALITY; issue #1013):** `openchuck-path` clips Round facing's unfaced stretches to the faced span and measures them there; no change to this crate.

## 0.83.0

- **Family release (0.83.0; PATH-QUALITY; issue #1011):** `openchuck-path` no longer faces a free end down to the rotary axis where a ray finds no material under the probe; no change to this crate.

## 0.82.0

- **Family release (0.82.0; SEV1-929; issue #940):** `openchuck-path` times each axis's own change of a fed move as written (changed output: some F words of short Z-limited moves lower); no change to this crate.

## 0.81.0

- **Family release (0.81.0; PATH-QUALITY, issue #1029):** `openchuck-path` changes how face flow cuts a face that closes round on itself and adds two notes; no change to this crate.

## 0.80.0

- **Family release (0.80.0; SE-PERF; issue #1023):** `openchuck-gcode`'s replay check accepts a combined rotation whose poses are one written unit of A apart; no change to this crate.

## 0.79.0 (WORK-FRAME, WF-1; decision 0699, accepted; breaking)

- **Breaking, added:** a position along the rotary axis in a message is written from the setup's work zero (decision 0699).
  - New module `position`: `WorkFrame` (the work zero as a setup-frame X; `x`, `number`, `x_span`, `to_work`, `to_setup`, `of_setup`), the three labels of `position::label` ("machine X", "from the rotary reference point", "model X") and `machine_x`, `model_x` and `x_and_machine_x`.
  - `JobContext` gains a private field for the frame: `JobContext::new` is unchanged and writes a zero of 0, `with_work_frame` and `work_frame` set and read it. A `JobContext` can no longer be built with a struct literal.
  - `SetupWarning::text(frame)` writes a setup warning from the work zero; `Display` is the same as `text` for a zero of 0. `SetupWarningKind::OutsideTravel` gains the field `setup_x` (the place along the axis, in the setup frame, `None` across it), so a travel warning along the axis reads "the end of the stock is at X 217.010 (machine X 235.000), outside the travel ...".
  - `validate_workholding` takes the work frame (`WorkFrame`) before the field name, for the positions in its error.
- **Changed output:** the warning for a stock or part behind the rotary reference point reads "the stock starts at X -1.000 from the rotary reference point, 1.000 mm inside the headstock (that point is the headstock face on the Makera Z1)". Nothing else changes for a work zero of 0.

## 0.78.0

- **Family release (0.78.0; PATH-QUALITY; issues #880 and #996):** `openchuck-path` adds `Pass::turn_above` and `FacingGeometry::Round::above` (breaking), raises Round facing's links that turn A above the setup, and leaves Round unfaced where the part stands above the finished radius; no change to this crate.

## 0.77.0

- **Family release (0.77.0; PATH-QUALITY; issues #967 and #971):** `openchuck-path` faces an end with a lip down to the lip, reads whether a tab meets an end against the part alone, and counts indexed finishing's run-outs and the steps between rings past a point towards the most points; no change to this crate.

## 0.76.0

- **Family release (0.76.0; SEV1-929; issue #998):** `openchuck-post` writes each fed F word rounded down, never up, to at least four significant figures (changed output: F words below 100 gain a digit, and no F word is above the exact feed); no change to this crate.

## 0.75.0

- **Family release (0.75.0; PATH-QUALITY; issue #957):** `openchuck-path` measures a lead or helix entry of an operation limited to a selection against the part's faces outside the selection that it comes near, and refuses one that would cut them; no change to this crate.

## 0.74.0

- **Family release (0.74.0; PATH-QUALITY; issue #834):** `openchuck-path` faces the ends that do not reach round the rotary axis in arcs, with a new Cutting direction setting, and warns where a tab misses an end; no change to this crate.

## 0.73.0

- **Family release (0.73.0; PATH-QUALITY; issues #951 and #959):** `openchuck-path` refines how ramps are measured and fitted, measures a plunge's depth from where the stock begins, and refuses a stretch past a point that would make too many points; no change to this crate.

## 0.72.0

- **Family release (0.72.0; MOPUP-1, PR M4; issue #896):** `openchuck-path` spaces face flow's Follow the outline with a scallop height for the face's largest principal curvature (changed output on faces that curve most between their parameter directions). No change to this crate.

## 0.71.0

- **Family release (0.71.0; PATH-QUALITY, PQ-3; issue #779; decision 0695, Q2, accepted):** `openchuck-path` adds the parameter Finish to a point (helical, axial and indexed finishing; off for saved operations) and changes output only where it is on; no change to this crate.

## 0.70.0

- **Family release (0.70.0; PATH-QUALITY, PQ-2b; issue #786; decision 0695, Q9 part 3, accepted):** `openchuck-path` changes ramp output (a whole ring whose one turn would descend more than the largest depth per traverse is ramped back and forth over itself). No change in this crate.

## 0.69.0

- **Family release (0.69.0; PATH-QUALITY, PQ-4; issue #826, OI-2198; decision 0695, Q6, accepted):** `openchuck-path` changes output only for helical finishing as a spiral with adaptive spacing on (it measures the helix only outside the held regions' bands and the face turns); no API change; no change to this crate.

## 0.68.0

- **Family release (0.68.0; PATH-QUALITY, PQ-2; issue #786; decision 0695, accepted):** `openchuck-path` breaks its API (`Strategy::ramps_round_the_part` is removed, and `params::EntryParameters` gains the public field `ramp_depth_per_traverse`) and changes ramp output; no change to this crate.

## 0.67.0

- **Family release (0.67.0; SEV1-929, #948 follow-up; decision 0692 amendment 2, accepted):** `openchuck-path` changes output (on a controller that counts A in its F word, a fed turn of A with the tool tip fixed is timed for A's counted travel where an end's A is not on three decimals). No change in this crate.

## 0.66.0

- **Family release (0.66.0; SEV1-929 follow-up; issue #943; decision 0692 amendment 1, accepted):** `openchuck-path` changes output (a fed turn of A with the tool tip fixed is timed for the line the post may write for it, and every fed move whose change of X and Y is below the written band, none included, is timed for the lower of the linear and Z limits). No change in this crate.

## 0.65.0

- **Family release (0.65.0; MOPUP-1, PR M3; issues #887 and #895):** `openchuck-path` breaks its API (`swarf::Limits` gains the public field `least_lift_along_axis`) and changes the swarf face note's reach past the rulings for a tapered tool; restricted Facing refuses a host keep-out with a span the grip does not give. No change in this crate.

## 0.64.0

- **Family release (0.64.0; SEV1-929; issue #929; decision 0692, accepted):** `openchuck-path` changes output (a fed move whose small X or Y change can be lost when the post writes A to three decimals is timed for the lower of the linear and Z limits, and the line's written allowance grows by the shift writing A gives its end points, so the F word stays within the limit gate 1 applies). No change in this crate.

## 0.63.0

- **Family release (0.63.0; lane FACEFLOW; issues #791 and #854; decisions 0675 and 0686, accepted):** `openchuck-path`'s `UnreachedReason` gains the variant `TooShort`, a breaking change; no change to this crate.

## 0.62.0

- **Family release (0.62.0; lane FACING-GRIP; issue #500; decision 0685, accepted):** `openchuck-path`'s `FaceDescription` gains the public field `unfaced` and `FacingGeometry::Round` the field `unfaced`, a breaking change; no change to this crate.

## 0.61.0

- **Family release (0.61.0; SWARF-LEADS; issues #572 and #624; decisions 0682 and 0683, accepted):** `openchuck-path` changes output (a swarf lead or helix that would cut a face next to the face set deeper than the pass is refused; swarf's note gives the reach past the rulings after the lift); no public API change and no change to this crate.

## 0.60.0

- **Family release (0.60.0; POST-COMMENTS; issue #851; decision 0681, accepted):** `openchuck-post`'s `PostOptions` gains the public field `active_comment_prefixes` and `PostOutput` the public field `guarded_comments`, a breaking change; no change to this crate.

## Unreleased (FUZZ-NFR07; issues #628, #627; decision 0679, accepted)

- **Added:** `tool::profile::MAX_PROFILE_SIZE` (1000 mm). A profile point, arc centre or arc radius given by size further than that from the tip is refused naming the segment; `Tool::profile` refuses a diameter or shank diameter above twice it and a flute or overall length above it, naming the field. A finite but huge size (the nightly `tool_profile_toml` input, 7.8e307 mm) used to be accepted and overflow the lower envelope.

## 0.59.0

- **Breaking (0.59.0; lane Z1-SETUP, PR 2; issue #692; decision 0673):** `tool::Tool` gains the public field `stick_out: Option<Millimetres>`, how far the tool sticks out of the collet from its tip to the collet face, written only when set; `Tool::validate` and `Tool::profile` refuse one below the flute length or above the overall length. A struct literal of `Tool` must add `stick_out: None`. Tool files and project tool snapshots carry it from project schema 29.

## 0.56.0

- **Family release (0.56.0, POST-SAFETY; issue #703; decision 0656, accepted):** `openchuck-post`'s `PostOptions` gains the public field `max_line_length` and `openchuck-gcode`'s `FindingKind` gains `LineTooLong`, a breaking change; no change to this crate.

### Unreleased entries merged into 0.56.0

- **`setup::starts_behind_reference` and `SetupWarningKind::StartsBehindReference`** (lane Z1-SETUP; issue #812; decision 0672, accepted): the stock, or with no stock the part, starting behind X 0, for a host to raise on a machine whose rotary reference point is its headstock face (the Makera Z1); `check_setup` does not raise it. A new function and a new variant of a `non_exhaustive` enum, so not a breaking change. The doc comment of `MachineProfile::rotary_origin` names the headstock face, the Z1's, in place of the chuck face.

## 0.54.0

- **Family release (0.54.0, or the next free version, as the Merge Manager sequences it; RAMPENTRY; issues #639, #642; decision 0543, accepted):** `openchuck-path`'s `EntryParameters` gains `allow_single_point_plunge` and loses `back_and_forth`, and `StrategyInput::entry_safety` and the `entry_safety` module are removed (decision 0543 D10), a breaking change; no change to this crate.

## 0.52.0

- **Family release (0.52.0, or the next free version, as the Merge Manager sequences it; PATHFEED; issue #641; decision 0547, accepted):** `openchuck-path`'s `Pass` gains the public field `plunge_fed` and `facing::end::EndPassPlan` the public field `passes_above_area`, a breaking change; no change to this crate.

## 0.51.0

- **Family release (0.51.0, or the next free version, as the Merge Manager sequences it; MSGREVIEW step 3; issue #567; decision 0536, accepted):** `openchuck-path` removes `flutes::WARNING_LEAD` and adds the `topic` module, a breaking change; no change to this crate.

## 0.50.0

- **Family release (0.50.0, or the next free version, as the Merge Manager sequences it; MSGREVIEW step 1; issue #567; decision 0536, accepted):** `openchuck-path` replaces `PathNote` and `PathWarning` with one `Notice` type, a breaking change; no change to this crate.

## 0.49.0

- **Family release (0.49.0, SAFETYNOTICE; OI-2000; decision 0533, accepted):** `openchuck-post`'s `PostOptions` gains the public field `safety_notice`, a breaking change; no change to this crate.

## 0.47.0

- **Family release (0.47.0, TABCUT; issue #555; decision 0527, accepted):** `openchuck-path`'s `RegionConstraint` gains the public field `outside`, a breaking change; no change to this crate.

## 0.46.0

- **Family release (0.46.0, STEPALL-CLOSE; issue #351; decision 0526, accepted):** `openchuck-path`'s `Strategy::exact_contact` returns the kind of Exact STEP surface contact a strategy offers, a breaking change; no change to this crate.

## 0.34.0

- **Breaking family release (0.34.0, lane CLEARANCE, issue #336; decision 0495, accepted):** `MachineProfile` gains the optional `min_clearance_radius` with `ProfileField::MinClearanceRadius` (`ALL` has 15 entries); `setup` gains `ClearanceRules`, `DEFAULT_STOCK_MARGIN`, `MinimumSource`, `EffectiveClearance` and `effective_clearance`; `SetupCheck` gains `rules`; `SetupWarningKind::ClearanceBelowMinimum` is new. With no rules set the clearance and the G-code are unchanged.

## 0.33.0

- **Family release (0.33.0, SWARF-FLOOR; issue #435; decision 0491, accepted, relayed by the coordinator):** on swarf, Cut short lifts the tool's tip off an avoid or check set before it cuts the pass short, and Tip extension takes a negative value; `openchuck-path`'s `swarf::Pose` and `swarf::Limits` gain fields (an API break) and saved swarf operations with such a set can be made differently. No change in this crate; all family crates advance together under 0048.

## 0.32.0

- **Family release (0.32.0, CRANKEXCESS; issue #439; decision 0410, accepted):** simultaneous finishing's turn at a face beside a section off the rotary axis goes round that section's own centre, which changes `openchuck-path`'s output for such parts, so the family moves together. No change in this crate.

## 0.31.0

- **Family release (0.31.0, ENDFACE stage 3 second pull request, OI-1453; decision 0239, accepted):** adaptive spacing for rotary roughing's two axial forms and flat Facing, on for a new operation, changes their output (decision 0239 item 13, which extends decision 0048 beyond API breaks). No change in this crate; all family crates advance together under 0048.

## 0.30.0

- **Breaking family release (0.30.0, OP20, decision 0368):** `openchuck_path` gains `StrategyInput::shank`, `StrategyOutput::unreached` and `shank_breaks`, and `GeneratedPath::unreached` and `shank_breaks`. No change in this crate; all family crates advance together under 0048.

## 0.29.0

- **Breaking family release (0.29.0, ENDFACE stage 3, decision 0239, accepted):** `openchuck_path::PathWarning` gains `requires_acknowledgement` and `Strategy::passes_in_zones` returns `StrategyOutput`, and adaptive spacing on for a new operation changes its output (decision 0239 item 13). No change in this crate; all family crates advance together under 0048.

## 0.28.0

- **Breaking (0.28.0, Z1AXIS, decision 0317):** `machine::MachineProfile` has three new public fields: `automatic_tool_length` (`bool`, the controller measures each tool on a tool setter), `spindle_to_axis` (`Option<Millimetres>`, from the spindle at the top of the Z travel down to the rotary axis) and `recommended_min_safe_z` (`Option<Millimetres>`, advice, never a limit). `ProfileField` gains `ToolLengthMeasurement`, `SpindleToAxis` and `RecommendedMinSafeZ` (`ProfileField::ALL` has 14 entries); `fields` lists the first two when the machine measures tool lengths and the third when it is given. `validate` refuses a value that is not above zero. Profiles without them read with none and write them only when set. Struct literals add `automatic_tool_length: false, spindle_to_axis: None, recommended_min_safe_z: None`.

## 0.27.0

- **Breaking family release (0.27.0, BUG-SWARF4, decision 0272):** `openchuck_path::swarf::FacePath::overcut_warning` takes a checked `Clearing`. No change in this crate; all family crates advance together under 0048. No project-schema migration.

## 0.26.0

- **Breaking (0.26.0):** `ToolpathGroup` carries explicit `rotary_reset_after` segment indices for certified clear helical-pass boundaries (accepted 0247, #337). Host struct literals supply `Vec::new()` unless they certify eligible boundaries; copies retain the indices. Empty metadata defaults on deserialization and is omitted on serialization. Library family advances together to 0.26.0 under decision 0048.

## 0.23.0

- STEPALL-M release integration: optional host stage timing (types/path) and corrected XYZ rounding at the written rotary angle (post/replay, issue #324); retain main’s GC-17 block-time and rotary-boundary APIs. Library family advances together after 0.22.0.

## 0.22.0

- GC-17 (accepted decision 0222): minimum block-time profile/post fields and deterministic Report mode. The built-in Z1 uses the gate-4 measured 7 ms with window 32. Existing project copies remain Off, and Report leaves G-code unchanged. No Slow down or Merge.

All notable changes to `openchuck-types` are recorded here.

## Unreleased

- **Breaking family release (0.25.0, FACING, decision 0252):** `StrategyInput::facing` adds the optional whole-setup context. Host struct literals supply the new field; use `None` for other strategies and legacy whole-stock Facing. All family crates advance together under 0048. No project-schema migration.

- Breaking (0.24.0): `ShortBlockMode` adds `SlowDown`; the profile window uses `usize` and is bounded to 4096. Confirmation lists omit disabled timing settings and the software mode policy.

- Version 0.24.0 with the library family (GC-17, decisions 0222/0245): configurable short-block reporting and geometry-preserving slowdown; profile/post/report APIs extended. Legacy project copies retain Off.

- Add optional host stage timing through ProgressSink and JobContext; disabled by default.
- Version 0.21.0 with the library family (decision 0241): `PostJob` and `ConvertOptions` require `a_range` and work-frame `safe_z`; `Step::Unwind` is replaced by the non-moving `RotaryBoundary`. `Regeneration` keeps `canonical_toolpath`, and `Application::planned_files` takes the regeneration. Hosts connect canonical groups through `openchuck_path::program::connect_group` in file order before posting.

- **Breaking (0.20.0):** `machine::MachineProfile` has two new public fields, `min_spindle_rpm` and `max_spindle_rpm` (`Option<SpindleSpeed>`), the spindle speed range the machine runs at, a limit and never a default; `ProfileField` gains `SpindleRange` (`ProfileField::ALL` has eight entries), and `unconfirmed_fields` lists it only when the profile gives a range. New: `machine::SpindleLimit`, `MachineProfile::spindle_limit` and `MachineProfile::fields` (the fields the profile gives a value for; the CLI counts those). `validate` refuses a value that is not above 0, and a lowest speed not below the highest (decision 0231, OI-754; GC-14, NFR-12). Profile files without them read with no range.
- **Breaking (0.19.0):** `brep::BrepEdge` has a new public field, `curve: Option<EdgeCurve>`, the exact curve under the edge (decision 0227, issue 257; OP-08, OI-229). New: `brep::EdgeCurve` (a line, circle, ellipse or `BSplineCurve`), `brep::BSplineCurve`; `BrepModel::validate` checks the curve. Models written before the field read as `None`.
- Version 0.18.0 with the library family (`PencilFinishing` in `openchuck-path` becomes a struct with a private field, no longer `Copy` or `Eq`, a breaking change; decision 0226); no change to this crate's items.
- Lane FOLLOW1 (OI-841; OP-21): `setup::SetupWarningKind::TabsOverlap`, a tab placed automatically that lies over a tab placed by hand; `workholding::check_tab_zones` reports it.
- **Breaking (0.17.0):** a setup's part offset moves only the part (decision 0201, issue #175; SET-05). `kinematics::RotaryFrame::machine` is removed: every setup's machine frame is `RotaryFrame::of_profile`, with the model origin at the rotary reference point, and the stock, the workholding, the work zero and the toolpaths are fixed in it. `setup::SetupFrame::place_part` and `moves_part`, and `setup::PartExtent::in_setup`, place the part in a setup; `expected_work_offset` no longer adds the part offset; `SetupCheck::part` is the part as the setup places it.
- **Breaking (0.17.0):** `workholding::Tab` has a new public field, `auto: Option<TabEnd>`, a tab placed automatically at the head or the tail of the part (decision 0202, issues #182 and #186; OP-21). New: `TabEnd`, `MIN_TAB_ROOM`, `auto_tab_span`, `Workholding::resolved` and `Workholding::auto_tabs_without_room`, and `setup::SetupWarningKind::AutoTabNoRoom`; `check_tab_zones` places automatic tabs first, and `validate_workholding` does not hold an automatic tab's stored position against the stock.
- Version 0.16.0 with the library family (decision 0204); no change to this crate's items.
- Version 0.15.0 with the library family (decision 0196, issue #249; TL-05). New: `tool::material_key` and `tool::find_cutting_data`, which match a stock material to a tool's cutting data ignoring case and repeated spaces (an exact name wins), and `CuttingData::cutting_feed_at`, the cutting feed at another spindle speed. `tool::validate_entry` now refuses two cutting data entries whose names differ only by case or spacing. `CuttingTable` is no longer matched exactly. Library files that hold both "Oak" and "oak" on one tool are refused with a message naming both; delete one.
- Version 0.14.0 with the library family (`RegionConstraint` in `openchuck-path` gains `boundary_limits` and `watch`, a breaking change; decision 0176).
- Version 0.13.0 with the library family (`StrategyOutput` and `GeneratedPath` in `openchuck-path` gain `warnings`, a breaking change; decision 0175).
- Version 0.12.0 with the library family (`StrategyInput` in `openchuck-path` gains `keep_out`, a breaking change; decision 0161).
- Ready to publish to crates.io (decision 0138): an `include` list (the library sources and the files they read; the tests stay out of the package) and a README that links the repository. No API change.
- Version 0.11.0 with the library family (`PostJob` in `openchuck-post` gains `generator`, a breaking change; decision 0151).
- Version 0.10.0 with the library family (`assemble::smoothed_contacts` in `openchuck-path` takes the rotary mapping, a breaking change; decision 0115).
- **Breaking (0.9.0):** `machine::MaxFeeds` has a new public field, `rotary_in_feed` (`RotaryInFeed`: `Separate`, the default, or `Makera`), which says how the controller counts A in the feed word of a move that also moves X, Y or Z, so path assembly can keep that word within the limit (OP-13; decision 0076). Profile files without it read as `Separate`.
- Version 0.8.0 with the library family (`Pass` in `openchuck-path` gains `rapids`, a breaking change; decision 0051).
- Version 0.7.0 with the library family (`Tool` gains `centre_cutting` and `Pass` gains `stock`, breaking changes; decision 0033).
- **Breaking (0.7.0):** `tool::Tool` has a new public field, `centre_cutting: Option<bool>` (TL-04, OI-117; project schema 8), and `Tool::can_plunge()` (decision 0033).
- Version 0.6.0 with the library family (`PostJob` and `ConvertOptions` in `openchuck-post` gain `operation_names`, a breaking change; decision 0028).
- **Breaking (0.5.0):** the B-rep face record (slice 11a, decisions 0017 and 0027). `brep::BrepFace` gains `body`, `geometry` (a `Surface`: plane, cylinder, cone, sphere, torus with a `Frame`, or a clamped rational `BSplinePatch`), `reversed`, `uv_bounds` and `trims`; `BrepEdge` gains `vertices`; `BrepModel` gains `vertices` and `tessellation` (`TessellationSettings`). New: `VertexId`, `BrepVertex`, `Frame`, `UvPoint`, `TrimLoop`, `BrepModel::validate` and `joined_tessellation`. The family version moves from 0.4.0 to 0.5.0 for it, as the semver check requires (OI-123).

- Slice 7 (decision 0025): the `simulation` module, `SimulationSettings` (default cell 0.1 mm, finest 0.025, coarsest 1.0) with its relative time and memory.
- **Breaking (0.4.0):** `machine::MachineProfile` has a new public field, `max_tool_number` (the highest tool number the controller accepts, 1000 by default, `DEFAULT_MAX_TOOL_NUMBER`; GC-14, decision 0020 item 12). Profile files without it read as 1000.
- **Breaking (0.3.0):** `tool::Tool` replaces `stickout` with `overall_length` and gains `flute_count` and `material` (TL-04); `tool` is now a module directory. Slice 4 (decision 0014): `tool::profile` validates a `ToolProfile` by the monotone rule into a `RevolvedProfile` (lower envelope `height_at`, envelope pieces with a convexity flag, `is_convex`, `point_for_normal`) and gives `arc_centre` for arcs given by radius (decision 0012); `Tool::profile` maps every standard type to the profile and checks its values; `ControllerMapping` (TL-06), `CuttingData` and `CuttingTable` (TL-05), `validate_entry`; `units::SpindleSpeed`.
- **Breaking (0.2.0):** `machine::Clearance` is a struct (safe cylinder radius and safe Z) instead of an enum, `MachineProfile` has a new public field, `provenance`, and `MaxFeeds` gains `z` and `rapid_z`. Slice 3 (decision 0011): `kinematics::RotaryFrame` (machine and work frames of a setup, rotary axis about X or Y as a parameter) with `AsRotaryFrame`, `facing_at` and `model_up`; `machine::Clearance` is now a safe cylinder and a safe Z; `MachineProfile` gains `provenance` (confirmed or unconfirmed per field), `RotaryAxis::Y` (refused by validation until SET-02), and `rotary_origin` is the rotary reference point; new `setup` module (`SetupFrame`, `WorkOffset`, `WorkOffsetRegister`, `PartExtent`, `check_setup`, `validate_setup`, `expected_work_offset`) and `Stock::bounds` and `Stock::radius`.
- `units::LengthUnit` (um, mm, cm, m, in), `model` (`ModelFormat`, `ModelKind`, `ModelGeometry`) and `transform` (`Axis`, `TransformStep`) (slice 2, decision 0010).
- Units, geometry, mesh and B-rep data, stock, tools, machine profile, shared kinematics, neutral toolpath IR, job context and errors (work breakdown slice 0).

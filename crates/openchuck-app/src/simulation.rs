// SPDX-License-Identifier: AGPL-3.0-or-later
//! Material removal simulation in the operation pipeline (work breakdown
//! slice 7; SIM-03, SIM-05, SIM-06, SIM-07; decision record 0025).
//!
//! Each setup's stock is simulated as a dexel stock at the project's cell.
//! Operations after the first in a setup are generated against the stock the
//! ones before them left (SIM-06), so a setup's operations are simulated
//! whenever another follows them, and all of them when a simulation is asked
//! for. The first operation of a setup is generated against the setup's
//! stock definition itself, which is exact.

use std::sync::{Arc, OnceLock};

use openchuck_project::Project;
use openchuck_project::id::{OperationId, SetupId};
use openchuck_sim::{
    Checkpoint, Deviation, DeviationOptions, DexelStock, GroupResult, RapidCut, ReachClass,
    ReachOptions, Simulator, classify_reach, compare_classified, sample_areas,
};
use openchuck_types::geometry::Aabb;
use openchuck_types::ir::ToolpathGroup;
use openchuck_types::job::JobContext;
use openchuck_types::machine::MachineProfile;
pub use openchuck_types::simulation::{
    COARSEST_CELL, DEFAULT_CELL, FINEST_CELL, SimulationSettings,
};
use openchuck_types::stock::Stock;
use openchuck_types::tool::RevolvedProfile;

use crate::AppError;

/// What simulating one operation did.
#[derive(Debug, Clone, PartialEq)]
pub struct OperationSimulation {
    /// The operation's id, so its figures can lead to its moves in playback
    /// (issue #935).
    pub id: OperationId,
    /// The operation's name.
    pub operation: String,
    /// Moves simulated.
    pub moves: usize,
    /// Poses the moves were sampled into.
    pub poses: usize,
    /// Volume removed, in cubic millimetres.
    pub removed_volume: f64,
    /// Rapid moves that removed material (a fault in the toolpath).
    pub rapid_cuts: Vec<RapidCut>,
    /// The load on the tool, measured against the operation's limit
    /// (SIM-16): the heaviest cut, the stretches past the limit and the
    /// removal rate. `None` for an operation with no tool to measure against.
    pub load: Option<openchuck_sim::LoadSummary>,
}

/// A setup's final stock compared with its part (SIM-05): the comparison,
/// shared, and which of its material left no tool can reach.
pub(crate) type Comparison = (Arc<Deviation>, SetupReach);

/// The simulation of one setup's operations, in machining order.
#[derive(Debug, Clone, PartialEq)]
pub struct SetupSimulation {
    /// The setup's ID: names are not unique.
    pub id: SetupId,
    /// The setup's name.
    pub setup: String,
    /// Material volume before the first operation, in cubic millimetres.
    pub initial_volume: f64,
    /// Material volume after the last operation simulated.
    pub final_volume: f64,
    /// Columns along X and Y.
    pub columns: (usize, usize),
    /// Bytes the stock holds now.
    pub memory_bytes: usize,
    /// The operations simulated, in order.
    pub operations: Vec<OperationSimulation>,
    /// The operation each entry of `operations` simulated (issue 1018): what
    /// the run found about the part holds for exactly these.
    pub operation_ids: Vec<OperationId>,
    /// How the setup wrote positions along the rotary axis when the run was
    /// made, from its work zero (decision record 0699): the run's lines keep
    /// this zero, as its warnings do, when **Zero at X** changes afterwards.
    pub work_frame: openchuck_types::position::WorkFrame,
    /// The stock against the setup's part (SIM-05), when a full simulation ran.
    /// Shared, not copied: a run that takes the comparison kept with a cached
    /// stock holds the same one (decision record 0217), so what is worked out
    /// from it, such as the part's deviation colours, can be kept with it
    /// (issue #699).
    pub deviation: Option<Arc<Deviation>>,
    /// Which of the material left no tool can reach (SIM-05; issue 478),
    /// with `deviation`.
    pub reach: Option<SetupReach>,
    /// The stock left, as plain data for the viewport and later queries.
    pub stock: DexelStock,
    /// Playback's checkpoints, kept while simulating when the user asks for
    /// it ("Generate playback information with toolpath generation",
    /// decision record 0333): the stock at the start, inside the operations
    /// and after each one. Empty when none were kept.
    pub checkpoints: Vec<Checkpoint>,
}

/// Which of a setup's material left no tool can reach (SIM-05, as amended
/// on 1 Nov 2026; issue 478).
#[derive(Debug, Clone, PartialEq)]
pub struct SetupReach {
    /// Each sample's class, in the order of the comparison's points.
    pub classes: Vec<ReachClass>,
    /// The grid pitch the classes were found at, millimetres.
    pub pitch: f64,
    /// Whether the classes are the result of the enclosure test (NFR-12):
    /// false when it was skipped and the material left is undecided for
    /// that reason alone ([`openchuck_sim::Reach::classified`]).
    pub classified: bool,
    /// The material left that is enclosed, when any is.
    pub enclosed: Option<EnclosedSummary>,
    /// The closed pockets too small to measure, when there are any (issue
    /// 849).
    pub too_small: Option<TooSmallSummary>,
}

/// The closed pockets thinner than two grid pitches (a hairline slit or fold
/// the model closes), from the samples alone: not measured, so kept out of
/// the results, and always reported (decision 0513 item 3, amended; issue
/// 849).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TooSmallSummary {
    /// How many separate places: samples within a few cells of each other
    /// are one place.
    pub places: usize,
    /// The share of the counted surface left out, 0 to 1.
    pub share: f64,
    /// The surface they stand for, square millimetres.
    pub area: f64,
    /// The lowest and highest X among them, in the setup's frame.
    pub x: (f64, f64),
    /// Where they start and end along the part, as shares of its length from
    /// its start, 0 to 1.
    pub from: f64,
    /// See `from`.
    pub to: f64,
}

/// The share of the counted surface at which what was left out of the
/// results is a warning, not a note (issue 849).
pub const TOO_SMALL_WARNING_SHARE: f64 = 0.01;

impl TooSmallSummary {
    /// The summary of the samples classed too small, `None` when there are
    /// none. `areas` are each sample's share of the surface.
    fn new(
        deviation: &Deviation,
        classes: &[ReachClass],
        areas: &[f64],
        pitch: f64,
    ) -> Option<Self> {
        let counted = || {
            deviation
                .points
                .iter()
                .zip(classes)
                .zip(areas.iter().copied().chain(std::iter::repeat(0.0)))
                .filter(|((p, _), _)| p.counts())
        };
        let total = counted().count();
        let total_area: f64 = counted().map(|(_, a)| a).sum();
        let (x0, x1) = counted()
            .filter(|((p, _), _)| p.on == openchuck_sim::SampleOn::Part)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), ((p, _), _)| {
                (a.min(p.point.x), b.max(p.point.x))
            });
        let length = (x1 - x0).max(f64::MIN_POSITIVE);
        let small: Vec<_> = counted()
            .filter(|((_, c), _)| **c == ReachClass::TooSmall)
            .collect();
        if small.is_empty() || total == 0 {
            return None;
        }
        let area: f64 = small.iter().map(|(_, a)| *a).sum();
        let (lo, hi) = small
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), ((p, _), _)| {
                (a.min(p.point.x), b.max(p.point.x))
            });
        let points: Vec<_> = small.iter().map(|((p, _), _)| p.point).collect();
        Some(Self {
            places: places(&points, 4.0 * pitch),
            // Of the surface, by area: samples are denser where the model's
            // triangles are small.
            share: if total_area > 0.0 {
                (area / total_area).clamp(0.0, 1.0)
            } else {
                small.len() as f64 / total as f64
            },
            area,
            x: (lo, hi),
            from: ((lo - x0) / length).clamp(0.0, 1.0),
            to: ((hi - x0) / length).clamp(0.0, 1.0),
        })
    }

    /// Whether the left-out share is a warning (at least one percent of the
    /// counted surface) rather than a note.
    #[must_use]
    pub fn is_warning(&self) -> bool {
        self.share >= TOO_SMALL_WARNING_SHARE
    }

    /// The message for setup `setup`, whose work zero is at setup X
    /// `work_zero`: how many places, how much surface, where (X from the
    /// work zero and shares of the part's length) and what to do.
    #[must_use]
    pub fn message(&self, setup: &str, work_zero: f64) -> String {
        // From the work zero, written as every position in a message is (decision record 0699):
        // "X 2.010 to 6.010", or "X 2.010" for a gap at one X.
        let at = openchuck_types::position::WorkFrame::new(work_zero).x_span(self.x.0, self.x.1);
        let place = openchuck_path::counted(self.places, "place", "places");
        let left_out = if self.is_warning() {
            "This is a noticeable part of the surface, so check the results with care. "
        } else {
            ""
        };
        let text = format!(
            "{place} too narrow to measure in the part's surface (about {} of it, {}), at {at} \
             ({:.0}% to {:.0}% of the part's length). The simulation cannot tell how much \
             material is left in a closed gap this narrow, so it is not counted in the results \
             and is drawn as not measured. {left_out}A hairline slit or fold in the model is \
             the usual cause: fix it in the model.",
            area_text(self.area),
            share_text(self.share),
            self.from * 100.0,
            self.to * 100.0,
        );
        crate::lead_in::in_form(
            crate::lead_in::topic::MESH_CHECK,
            &crate::lead_in::Context::setup(setup),
            &text,
        )
    }
}

/// An area for a message: "about 0.4 mm²" readings never say "0 mm²".
fn area_text(area: f64) -> String {
    if area < 0.05 {
        "less than 0.1 mm²".to_owned()
    } else if area < 10.0 {
        format!("{area:.1} mm²")
    } else {
        format!("{area:.0} mm²")
    }
}

/// A share for a message: never "0.0%" beside a nonzero count.
fn share_text(share: f64) -> String {
    if share < 0.0005 {
        "less than 0.1% of the surface".to_owned()
    } else {
        format!("{:.1}% of the surface", share * 100.0)
    }
}

/// How many separate places `points` fall in: points within `reach` of each
/// other (in a chain) are one place. Deterministic: the result depends only
/// on the set of points.
fn places(points: &[openchuck_types::geometry::Point3], reach: f64) -> usize {
    use std::collections::BTreeMap;
    if points.is_empty() || !(reach.is_finite() && reach > 0.0) {
        return usize::from(!points.is_empty());
    }
    let key = |p: &openchuck_types::geometry::Point3| {
        (
            (p.x / reach).floor() as i64,
            (p.y / reach).floor() as i64,
            (p.z / reach).floor() as i64,
        )
    };
    // Union-find over the voxels of side `reach` holding a point, joined
    // when neighbours (including diagonally).
    let mut ids: BTreeMap<(i64, i64, i64), usize> = BTreeMap::new();
    for p in points {
        let next = ids.len();
        ids.entry(key(p)).or_insert(next);
    }
    let mut parent: Vec<usize> = (0..ids.len()).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while let Some(&p) = parent.get(i) {
            if p == i {
                break;
            }
            let g = parent.get(p).copied().unwrap_or(p);
            if let Some(slot) = parent.get_mut(i) {
                *slot = g;
            }
            i = g;
        }
        i
    }
    for (&(a, b, c), &i) in &ids {
        for (da, db, dc) in [
            (1, 0, 0),
            (0, 1, 0),
            (0, 0, 1),
            (1, 1, 0),
            (1, -1, 0),
            (1, 0, 1),
            (1, 0, -1),
            (0, 1, 1),
            (0, 1, -1),
            (1, 1, 1),
            (1, 1, -1),
            (1, -1, 1),
            (1, -1, -1),
        ] {
            if let Some(&j) = ids.get(&(a + da, b + db, c + dc)) {
                let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                if ri != rj {
                    let (low, high) = (ri.min(rj), ri.max(rj));
                    if let Some(slot) = parent.get_mut(high) {
                        *slot = low;
                    }
                }
            }
        }
    }
    (0..parent.len())
        .filter(|&i| find(&mut parent, i) == i)
        .count()
}

/// Where and how much of the material left is enclosed, from the samples
/// alone (no geometry), for the warning and the results.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnclosedSummary {
    /// The share of the counted samples that are enclosed, 0 to 1; the
    /// histogram's shares are of the same samples.
    pub share: f64,
    /// The surface they stand for, square millimetres.
    pub area: f64,
    /// Where they start and end along the part, as shares of its length
    /// from its start (its lowest X), 0 to 1.
    pub from: f64,
    /// See `from`.
    pub to: f64,
    /// The share of them on surfaces facing the rotary axis, 0 to 1.
    pub facing_axis: f64,
    /// The least material left among them, millimetres.
    pub least: f64,
    /// The most, millimetres.
    pub most: f64,
    /// Whether the most is only a bound of the search (there may be more).
    pub most_is_bound: bool,
}

impl EnclosedSummary {
    /// The summary of the enclosed samples, `None` when there are none.
    /// `areas` are each sample's share of the surface.
    fn new(deviation: &Deviation, classes: &[ReachClass], areas: &[f64]) -> Option<Self> {
        let counted = || {
            deviation
                .points
                .iter()
                .zip(classes)
                .zip(areas.iter().copied().chain(std::iter::repeat(0.0)))
                .filter(|((p, _), _)| p.counts())
        };
        let total = counted().count();
        let (x0, x1) = counted()
            .filter(|((p, _), _)| p.on == openchuck_sim::SampleOn::Part)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), ((p, _), _)| {
                (a.min(p.point.x), b.max(p.point.x))
            });
        let length = (x1 - x0).max(f64::MIN_POSITIVE);
        let mut out = Self {
            share: 0.0,
            area: 0.0,
            from: f64::INFINITY,
            to: f64::NEG_INFINITY,
            facing_axis: 0.0,
            least: f64::INFINITY,
            most: f64::NEG_INFINITY,
            most_is_bound: false,
        };
        let mut count = 0usize;
        let mut facing = 0usize;
        for ((p, _), area) in counted().filter(|((_, c), _)| **c == ReachClass::Enclosed) {
            count += 1;
            out.area += area;
            let at = (p.point.x - x0) / length;
            out.from = out.from.min(at);
            out.to = out.to.max(at);
            let r = p.point.y.hypot(p.point.z);
            if r > 0.0 && (p.normal.y * p.point.y + p.normal.z * p.point.z) / r < -0.5 {
                facing += 1;
            }
            out.least = out.least.min(p.value);
            if p.value > out.most {
                out.most = p.value;
            }
            out.most_is_bound |= p.at_least;
        }
        if count == 0 || total == 0 {
            return None;
        }
        out.share = count as f64 / total as f64;
        out.facing_axis = facing as f64 / count as f64;
        out.from = out.from.clamp(0.0, 1.0);
        out.to = out.to.clamp(0.0, 1.0);
        Some(out)
    }

    /// The warning the run gives for setup `setup` (SIM-05, NFR-12; issue
    /// 478), in the one form "Enclosed material (setup '<name>'): ...": how much, where (shares of the part's length only), why, and
    /// what to do.
    #[must_use]
    pub fn warning(&self, setup: &str) -> String {
        let facing = if self.facing_axis >= 0.9 {
            ", on surfaces facing the rotary axis"
        } else {
            ""
        };
        let amount = if self.most_is_bound {
            format!("{:.2} mm to {:.1} mm or more", self.least, self.most)
        } else {
            format!("{:.2} mm to {:.2} mm", self.least, self.most)
        };
        let text = format!(
            "{:.1}% of the part's surface (about {:.0} mm²) {ENCLOSED_WORDS}, \
             between {:.0}% and {:.0}% of the part's length from its start{facing}. No tool on \
             this machine can reach it, so {amount} of material is left there (for example in \
             a bore along the rotary axis). Remove it another way, such as by drilling or \
             boring along the rotary axis before or after this job. {}",
            self.share * 100.0,
            self.area,
            self.from * 100.0,
            self.to * 100.0,
            openchuck_types::notice::VERIFY_GCODE_NOTICE,
        );
        // In the one form (decision record 0536 section 3).
        crate::lead_in::in_form(
            crate::lead_in::topic::ENCLOSED_MATERIAL,
            &crate::lead_in::Context::setup(setup),
            &text,
        )
    }
}

/// The words that say material is enclosed, in the warning.
pub const ENCLOSED_WORDS: &str = "is enclosed by the part across the rotary axis";

/// The smallest cutting diameter of `tools`, when every one has a shank no
/// narrower than its cutter (so a plane across X cuts it in one strip; issue
/// 478); `None` otherwise, or for no tools, when nothing is classified.
pub(crate) fn smallest_tool<'a>(
    tools: impl IntoIterator<Item = &'a openchuck_types::tool::Tool>,
) -> Option<f64> {
    let mut smallest: Option<f64> = None;
    for tool in tools {
        if tool.shank_diameter.0 < tool.diameter.0 {
            return None;
        }
        smallest = Some(smallest.map_or(tool.diameter.0, |s| s.min(tool.diameter.0)));
    }
    smallest
}

/// The result of a simulation run (SIM-03, SIM-05, SIM-07).
#[derive(Debug, Clone, PartialEq)]
pub struct SimulationReport {
    /// The settings used.
    pub settings: SimulationSettings,
    /// Each setup that has operations, in the order its first operation runs.
    pub setups: Vec<SetupSimulation>,
}

/// One setup's simulator while the pipeline runs. It keeps no checkpoints
/// unless the user asks for playback's (decision record 0333): the pipeline
/// needs only the stock each operation leaves. A copy of it after an
/// operation is what the pipeline cache keeps as the stock that operation
/// leaves (decision record 0190); the checkpoints are shared, not copied.
#[derive(Clone)]
pub(crate) struct SetupState {
    pub(crate) id: SetupId,
    simulator: Simulator,
    name: String,
    initial_volume: f64,
    operations: Vec<OperationSimulation>,
    /// The operation each entry of `operations` simulated: names are not
    /// cache inputs, so a state taken from the cache is named again from the
    /// project it is reported in.
    operation_ids: Vec<OperationId>,
    /// The setup's work frame as the project has it when the report is made;
    /// not a cache input (Zero at X moves no stored value), so it is set from
    /// the project in [`SetupState::rename`].
    work_frame: openchuck_types::position::WorkFrame,
    /// The stock compared with the setup's part, once a run has compared it.
    /// The cache shares this state under the key of the operation that left
    /// it, and that key fixes the part, its held regions and tabs and the
    /// cell as well as the stock, so a later run that ends the setup on the
    /// same state takes the comparison from here (OI-627). Simulating on
    /// clears it.
    compared: Arc<OnceLock<Comparison>>,
}

impl std::fmt::Debug for SetupState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetupState")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl SetupState {
    /// A simulator for a setup's stock at the project's cell.
    pub(crate) fn new(
        id: SetupId,
        name: &str,
        stock: &Stock,
        part_bounds: Aabb,
        machine: &MachineProfile,
        settings: SimulationSettings,
        checkpoints: bool,
    ) -> Result<Self, AppError> {
        settings.validate()?;
        let stock = DexelStock::from_stock(stock, Some(part_bounds), settings.cell.0)?;
        let initial_volume = stock.volume();
        let simulator = if checkpoints {
            Simulator::new(stock, machine, None)
        } else {
            Simulator::without_checkpoints(stock, machine)
        };
        Ok(Self {
            id,
            initial_volume,
            simulator,
            name: name.to_owned(),
            operations: Vec::new(),
            operation_ids: Vec::new(),
            work_frame: openchuck_types::position::WorkFrame::default(),
            compared: Arc::default(),
        })
    }

    /// The material left so far.
    pub(crate) fn stock(&self) -> &DexelStock {
        self.simulator.stock()
    }

    /// Whether it keeps playback's checkpoints (decision record 0333): a
    /// state made by a run that did not keep them has none to give.
    pub(crate) fn keeps_checkpoints(&self) -> bool {
        !self.simulator.checkpoints().is_empty()
    }

    /// The memory its checkpoints hold.
    pub(crate) fn checkpoint_bytes(&self) -> usize {
        self.simulator.checkpoint_bytes()
    }

    /// The size of one more checkpoint, as near as is known without making
    /// one: the last one kept (the stock packed; it grows a little as it is
    /// cut), or the stock as it is held when none is.
    pub(crate) fn copy_bytes(&self) -> usize {
        self.simulator
            .checkpoints()
            .last()
            .map_or_else(|| self.stock().memory_bytes(), |c| c.stock.memory_bytes())
    }

    /// Spaces the next operation's checkpoints at least `every` moves and
    /// about [`crate::stockplay::CHECKPOINT_REPLAY`] of replay apart (issue
    /// #1183), kept while they hold no more than `budget` bytes in all
    /// (decision record 0333). Nothing for a state that keeps no checkpoints.
    pub(crate) fn space_checkpoints(&mut self, every: Option<usize>, budget: usize) {
        self.simulator.set_checkpoint_every(every);
        self.simulator
            .set_checkpoint_replay(Some(crate::stockplay::CHECKPOINT_REPLAY));
        self.simulator.set_checkpoint_budget(Some(budget));
    }

    /// Simulates an operation's moves.
    pub(crate) fn run(
        &mut self,
        id: OperationId,
        operation: &str,
        group: &ToolpathGroup,
        tool: &RevolvedProfile,
        limit: Option<f64>,
        context: &JobContext<'_>,
    ) -> Result<GroupResult, AppError> {
        // The stock changes, so a comparison of the old one no longer holds;
        // a copy made to simulate on must not share it with the cache either.
        self.compared = Arc::default();
        let before = self.simulator.stock().volume();
        let result = self.simulator.run_group(group, tool, context)?;
        self.operation_ids.push(id);
        self.operations.push(OperationSimulation {
            id,
            operation: operation.to_owned(),
            moves: result.moves,
            poses: result.poses,
            // From the stock, so it is the same however the moves were
            // batched (checkpoints end a batch; decision record 0333).
            removed_volume: before - self.simulator.stock().volume(),
            rapid_cuts: result.rapid_cuts.clone(),
            load: limit.map(|l| result.load.summarise(group, l)),
        });
        Ok(result)
    }

    /// The tool load of the last operation simulated (SIM-16).
    pub(crate) fn last_load(&self) -> Option<&openchuck_sim::LoadSummary> {
        self.operations.last().and_then(|o| o.load.as_ref())
    }

    /// The rapid moves that removed material in the last operation simulated.
    pub(crate) fn last_rapid_cuts(&self) -> &[RapidCut] {
        self.operations
            .last()
            .map_or(&[], |o| o.rapid_cuts.as_slice())
    }

    /// Takes the setup's and its operations' names from `project`, for a
    /// state that came from the cache (names are not cache inputs, issue 209).
    /// A name the project no longer has is left as it was.
    pub(crate) fn rename(&mut self, project: &Project) {
        if let Some(setup) = project.setup(self.id) {
            self.name.clone_from(&setup.name);
            self.work_frame = openchuck_types::position::WorkFrame::of_setup(&setup.frame);
        }
        for (simulated, id) in self.operations.iter_mut().zip(&self.operation_ids) {
            if let Some(operation) = project.operation(*id) {
                simulated.operation.clone_from(&operation.name);
            }
        }
    }

    /// The stock compared with `part` (SIM-05): the comparison this state
    /// holds, or a new one. `part` is called only when the state holds none,
    /// and gives `None` when the setup has no part. The second value is true
    /// when the stock was compared in this call; the pipeline then keeps the
    /// comparison with [`SetupState::keep_comparison`] once the run is known
    /// to have read the part files it was keyed on.
    pub(crate) fn compare(
        &self,
        part: impl FnOnce() -> Result<Option<crate::workholding::DeviationTarget>, AppError>,
        settings: SimulationSettings,
        smallest_tool: Option<f64>,
        context: &JobContext<'_>,
    ) -> Result<(Option<Comparison>, bool), AppError> {
        if let Some(compared) = self.compared.get() {
            return Ok((Some(compared.clone()), false));
        }
        let Some(target) = part()? else {
            return Ok((None, false));
        };
        let options = DeviationOptions::for_cell(settings.cell.0);
        let deviation = compare_classified(
            self.stock(),
            &target.mesh,
            &options,
            &|t, p, n| target.classify(t, p, n),
            context,
        )?;
        // Which of the material left no tool can reach (issue 478). Without
        // a tool to go by, nothing is decided.
        let bodies = target.bodies();
        let bodies: Vec<&openchuck_types::mesh::TriangleMesh> = bodies.iter().collect();
        let reach = classify_reach(
            &bodies,
            &deviation,
            &ReachOptions::for_cell(settings.cell.0, smallest_tool.unwrap_or(0.0)),
            context,
        )?;
        let areas = sample_areas(&deviation, &target.mesh, options.spacing)?;
        let enclosed = EnclosedSummary::new(&deviation, &reach.classes, &areas);
        let too_small = TooSmallSummary::new(&deviation, &reach.classes, &areas, reach.pitch);
        let reach = SetupReach {
            classes: reach.classes,
            pitch: reach.pitch,
            classified: reach.classified,
            enclosed,
            too_small,
        };
        Ok((Some((Arc::new(deviation), reach)), true))
    }

    /// Keeps `deviation` as this stock's comparison with the setup's part,
    /// for the runs that take this state from the cache (OI-627). A state
    /// that already holds one keeps it: both are made from the same inputs
    /// (NFR-06).
    pub(crate) fn keep_comparison(&self, compared: Comparison) {
        let _ = self.compared.set(compared);
    }

    /// The operations simulated on this stock, in order.
    pub(crate) fn operation_ids(&self) -> &[OperationId] {
        &self.operation_ids
    }

    /// Finishes the setup's report with its comparison with the part, from
    /// [`SetupState::compare`]. The stock moves into the report; nothing is
    /// copied.
    pub(crate) fn finish(self, compared: Option<Comparison>) -> SetupSimulation {
        let (deviation, reach) = compared.map_or((None, None), |(d, r)| (Some(d), Some(r)));
        let checkpoints = self.simulator.checkpoints().to_vec();
        let mut stock = self.simulator.into_stock();
        // The report holds the stock; without the slack cutting left, it holds
        // and reports the same memory whether the stock was simulated in this
        // run or copied from the cache (NFR-06; decision record 0190).
        stock.shrink_to_fit();
        SetupSimulation {
            id: self.id,
            setup: self.name,
            initial_volume: self.initial_volume,
            final_volume: stock.volume(),
            columns: stock.columns(),
            memory_bytes: stock.memory_bytes(),
            operations: self.operations,
            operation_ids: self.operation_ids,
            work_frame: self.work_frame,
            deviation,
            reach,
            stock,
            checkpoints,
        }
    }
}

/// The Results line for the most material left of a setup's part (SIM-05):
/// how much, and where, with X from the setup's work zero (decision 0699),
/// as the viewport's readout and the G-code give it.
#[must_use]
pub fn most_left_line(
    point: &openchuck_sim::DeviationPoint,
    frame: openchuck_types::position::WorkFrame,
) -> String {
    format!(
        "  Most material left: {:.3} mm at {}, Y {:.2}, Z {:.2}",
        point.value,
        frame.x(point.point.x),
        point.point.y,
        point.point.z
    )
}

/// The Results line for the deepest overcut of a setup's part and how many
/// samples are beyond the limit (SIM-05), with X from the work zero.
#[must_use]
pub fn overcut_line(
    point: &openchuck_sim::DeviationPoint,
    count: usize,
    limit: f64,
    frame: openchuck_types::position::WorkFrame,
) -> String {
    format!(
        "  Overcut: {:.3} mm deepest, at {}, Y {:.2}, Z {:.2}; {} beyond {:.2} mm",
        -point.value,
        frame.x(point.point.x),
        point.point.y,
        point.point.z,
        openchuck_path::counted(count, "sample", "samples"),
        limit
    )
}

impl SetupSimulation {
    /// The stock left, as a closed mesh for the viewport (SIM-03, SIM-05).
    /// Quads do not share vertices, so the mesh is blocky at the cell size.
    pub fn stock_mesh(&self) -> openchuck_types::mesh::TriangleMesh {
        openchuck_sim::stock_mesh(&self.stock)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deviation_point(x: f64, value: f64) -> openchuck_sim::DeviationPoint {
        openchuck_sim::DeviationPoint {
            point: openchuck_types::geometry::Point3::new(x, 2.0, -3.0),
            normal: openchuck_types::geometry::Vec3::new(0.0, 0.0, 1.0),
            value,
            at_least: false,
            on: openchuck_sim::SampleOn::Part,
        }
    }

    /// Decision 0699, WF-2a: the Results lines of the worst places give X from
    /// the setup's work zero, as the readout and the G-code do; Y and Z are not
    /// along the rotary axis and stay as they are. A work zero of 0 reads as
    /// before, with three decimals.
    #[test]
    fn req_ui_12_the_results_lines_of_the_worst_places_give_x_from_the_work_zero() {
        use openchuck_types::position::WorkFrame;
        let left = most_left_line(&deviation_point(15.0, 1.25), WorkFrame::new(5.0));
        assert_eq!(
            left,
            "  Most material left: 1.250 mm at X 10.000, Y 2.00, Z -3.00"
        );
        let over = overcut_line(&deviation_point(15.0, -0.4), 3, 0.1, WorkFrame::new(5.0));
        assert_eq!(
            over,
            "  Overcut: 0.400 mm deepest, at X 10.000, Y 2.00, Z -3.00; 3 samples beyond 0.10 mm"
        );
        // One sample reads "1 sample".
        assert!(
            overcut_line(&deviation_point(15.0, -0.4), 1, 0.1, WorkFrame::default())
                .contains("at X 15.000,")
                && overcut_line(&deviation_point(15.0, -0.4), 1, 0.1, WorkFrame::default())
                    .contains("1 sample beyond")
        );
        // A work zero that rounds the place to zero is "0.000", never "-0.000".
        assert!(
            most_left_line(&deviation_point(5.0, 1.0), WorkFrame::new(5.0)).contains("at X 0.000,")
        );
    }

    fn summary(facing_axis: f64, most_is_bound: bool) -> EnclosedSummary {
        EnclosedSummary {
            share: 0.287,
            area: 1234.4,
            from: 0.1,
            to: 1.0,
            facing_axis,
            least: 0.12,
            most: if most_is_bound { 3.0 } else { 2.5 },
            most_is_bound,
        }
    }

    #[test]
    fn req_sim_05_req_nfr_12_the_enclosed_warning_states_only_what_was_measured() {
        // Issue 478: "facing the rotary axis" only when nine in ten of the
        // enclosed samples face it; "or more" only when the most is a bound
        // of the search; shares and ranges only, no coordinates; and the
        // G-code is the user's to verify (NFR-12).
        let bore = summary(0.95, true).warning("Setup 1");
        assert!(bore.starts_with(
            "Enclosed material (setup 'Setup 1'): 28.7% of the part's surface (about 1234 mm²) "
        ));
        assert!(bore.contains(ENCLOSED_WORDS));
        assert!(bore.contains("between 10% and 100% of the part's length from its start, on surfaces facing the rotary axis."));
        assert!(bore.contains("so 0.12 mm to 3.0 mm or more of material is left there"));
        assert!(bore.ends_with(openchuck_types::notice::VERIFY_GCODE_NOTICE));
        let pocket = summary(0.5, false).warning("Setup 1");
        assert!(!pocket.contains("facing the rotary axis"), "{pocket}");
        assert!(pocket.contains("from its start. No tool"), "{pocket}");
        assert!(
            pocket.contains("so 0.12 mm to 2.50 mm of material is left there"),
            "{pocket}"
        );
        assert!(!pocket.contains("or more"), "{pocket}");
    }

    #[test]
    fn req_sim_05_req_nfr_12_only_tools_cut_by_a_plane_in_one_strip_allow_a_classification() {
        use openchuck_types::tool::{Tool, ToolShape};
        use openchuck_types::units::Millimetres;
        let tool = |diameter: f64, shank: f64| Tool {
            shape: ToolShape::BallEnd,
            diameter: Millimetres(diameter),
            flute_length: Millimetres(10.0),
            overall_length: Millimetres(40.0),
            shank_diameter: Millimetres(shank),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        };
        assert_eq!(smallest_tool([&tool(6.0, 6.0), &tool(3.0, 4.0)]), Some(3.0));
        // A shank narrower than the cutter, or no tool at all: nothing is
        // decided.
        assert_eq!(smallest_tool([&tool(6.0, 6.0), &tool(4.0, 3.0)]), None);
        assert_eq!(smallest_tool(std::iter::empty()), None);
    }

    fn too_small(share: f64, area: f64, places: usize) -> TooSmallSummary {
        TooSmallSummary {
            places,
            share,
            area,
            x: (20.0, 24.0),
            from: 0.2,
            to: 0.4,
        }
    }

    #[test]
    fn req_sim_05_req_nfr_12_the_too_small_note_gives_its_count_area_and_place_in_plain_words() {
        // Issue 849: the count agrees with its noun, the area is in readable
        // digits, X is from the work zero, and it says what to do.
        let one = too_small(0.004, 0.42, 1).message("Setup 1", 17.99);
        for words in [
            "Mesh check (setup 'Setup 1'): ",
            "1 place too narrow to measure",
            "(about 0.4 mm² of it, 0.4% of the surface)",
            "at X 2.010 to 6.010 (20% to 40% of the part's length)",
            "fix it in the model",
        ] {
            assert!(one.contains(words), "{words:?} not in {one:?}");
        }
        assert!(!one.contains("check the results with care"), "{one}");
        let many = too_small(0.02, 12.0, 3).message("Setup 1", 0.0);
        assert!(many.contains("3 places too narrow to measure"), "{many}");
        assert!(many.contains("12 mm²") && many.contains("2.0% of the surface"));
        assert!(many.contains("check the results with care"), "{many}");
    }

    #[test]
    fn req_sim_05_req_nfr_12_a_tiny_area_never_reads_zero() {
        let text = too_small(0.00001, 0.01, 1).message("Setup 1", 0.0);
        assert!(text.contains("less than 0.1 mm²"), "{text}");
        assert!(text.contains("less than 0.1% of the surface"), "{text}");
        assert!(!text.contains("0.0%") && !text.contains("0 mm²"), "{text}");
        // And a place at one X is one position, not a range.
        let mut at = too_small(0.004, 0.42, 1);
        at.x = (20.0, 20.0004);
        assert!(
            at.message("S", 0.0).contains("at X 20.000 ("),
            "{}",
            at.message("S", 0.0)
        );
    }

    #[test]
    fn req_sim_05_the_warning_threshold_is_one_percent_of_the_surface() {
        assert!(!too_small(0.0099, 1.0, 1).is_warning());
        assert!(too_small(0.01, 1.0, 1).is_warning());
    }

    #[test]
    fn req_sim_05_places_are_clusters_of_samples_and_do_not_depend_on_their_order() {
        use openchuck_types::geometry::Point3;
        let a = [
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(0.1, 0.0, 0.0),
            Point3::new(0.2, 0.1, 0.0),
        ];
        let b = [Point3::new(10.0, 0.0, 0.0), Point3::new(10.1, 0.1, 0.0)];
        let mut all: Vec<Point3> = a.iter().chain(&b).copied().collect();
        assert_eq!(places(&all, 0.4), 2);
        all.reverse();
        assert_eq!(places(&all, 0.4), 2);
        assert_eq!(places(&a, 0.4), 1);
        assert_eq!(places(&[], 0.4), 0);
        assert_eq!(
            places(&a, 0.0),
            1,
            "a bad reach is one place, never a crash"
        );
    }
}

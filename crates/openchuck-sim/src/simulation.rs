// SPDX-License-Identifier: AGPL-3.0-or-later
//! The simulator: runs toolpath groups against a dexel stock in machining
//! order, so each operation cuts the stock the ones before it left (SIM-06),
//! keeps checkpoints to jump to any operation or move, and reports per
//! group. Cancellable, with progress, and deterministic at any thread count
//! (slice 7 item 8; NFR-04, NFR-06).

use std::sync::Arc;
use std::time::{Duration, Instant};

use openchuck_types::geometry::Point3;
use openchuck_types::ir::{PathTags, ToolpathGroup};
use openchuck_types::job::{JobContext, Progress, ProgressSink};
use openchuck_types::kinematics::{AsRotaryFrame, RotaryFrame};
use openchuck_types::tool::RevolvedProfile;
use openchuck_types::{Error, Result};

use crate::dexel::{DexelStock, PackedStock, Pose};
use crate::load::{MoveLoad, ToolLoad};
use crate::sample::{Sampling, must_not_cut, sample_move};
use crate::span::ToolSolid;

/// Poses cut in one batch between progress reports. Fixed, so batching never
/// changes the result (it would not anyway: span endpoints depend only on the
/// pose and the column). The cancel flag is also watched inside the cut
/// ([`DexelStock::cut_cancellable`]), as one batch can take over a second.
pub const BATCH_POSES: usize = 32_768;

/// Removal below this, in cubic millimetres, is rounding, not a cut.
const VOLUME_EPSILON: f64 = 1e-9;

/// A rapid move that removed material. Deeper than one cell of the stock it
/// is a fault in the toolpath; no deeper, it is within what the simulation
/// resolves (decision record 0661, option C).
#[derive(Debug, Clone, PartialEq)]
pub struct RapidCut {
    /// Index of the move in its group.
    pub segment: usize,
    /// Volume removed, in cubic millimetres.
    pub volume: f64,
    /// Where the move ends, in the model frame.
    pub end: Point3,
    /// How deep the move went into the stock: the most material it removed
    /// from any one column, mm.
    pub depth: f64,
    /// The stock's cell, mm (the finer of its two, SIM-07): the depth the
    /// simulation resolves.
    pub cell: f64,
}

impl RapidCut {
    /// Whether the move went deeper into the stock than one cell: a fault to
    /// fail a simulation run on and to acknowledge, not a contact within the
    /// simulation's resolution (decision record 0661).
    #[must_use]
    pub fn deeper_than_cell(&self) -> bool {
        self.depth > self.cell
    }
}

/// What simulating one group did.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupResult {
    /// The group's operation, setup and tool.
    pub tags: PathTags,
    /// Moves simulated.
    pub moves: usize,
    /// Poses the moves were sampled into.
    pub poses: usize,
    /// Volume removed, in cubic millimetres.
    pub removed_volume: f64,
    /// Material volume left afterwards.
    pub volume_after: f64,
    /// Rapid moves that removed material.
    pub rapid_cuts: Vec<RapidCut>,
    /// What each move removed and where along the tool axis, for the
    /// tool-load figures (SIM-16; [`ToolLoad::summarise`]). Empty for a
    /// replay, which only rebuilds the stock.
    pub load: ToolLoad,
}

/// The stock after a number of moves of a group.
#[derive(Debug, Clone, PartialEq)]
pub struct Checkpoint {
    /// The group, counted from the first simulated.
    pub group: usize,
    /// Moves of that group done.
    pub moves: usize,
    /// The stock at that point, packed ([`DexelStock::pack`]); shared, so a
    /// copy of the simulator or of its checkpoints holds the same bytes
    /// (decision record 0333).
    pub stock: Arc<PackedStock>,
}

/// The poses of the first batch of a group whose checkpoints are spaced by
/// replay time: enough to measure how fast its tool cuts, few enough to cut
/// in a small share of the replay time.
const PROBE_POSES: usize = 2_048;

/// The fewest poses whose cut, summed over batches, updates how fast a tool
/// cuts ([`CutRate`]).
const MIN_TIMED_POSES: usize = 256;

/// Moves between two progress reports within a batch of poses.
const PROGRESS_EVERY: usize = 256;

/// Runs toolpath groups against a stock.
#[derive(Debug, Clone)]
pub struct Simulator {
    frame: RotaryFrame,
    stock: DexelStock,
    spacing: f64,
    reach: f64,
    checkpoint_every: Option<usize>,
    /// The replay time a checkpoint inside a group waits for, if any.
    checkpoint_replay: Option<Duration>,
    /// How fast this group's tool cuts, learnt from the batches cut so far:
    /// the cost of the poses sampled but not cut yet when a checkpoint is
    /// due.
    cut_rate: CutRate,
    keep_checkpoints: bool,
    checkpoints: Vec<Checkpoint>,
    /// The most memory the checkpoints may hold, if limited.
    checkpoint_budget: Option<usize>,
    /// The memory the checkpoints hold.
    checkpoint_bytes: usize,
    groups_done: usize,
}

impl Simulator {
    /// A simulator for `stock`, on the machine kinematics of `frame` (the
    /// controller interpolates in machine coordinates). Moves are sampled no
    /// further apart than the stock's cell. A checkpoint is kept at the start,
    /// after each group, and, with `checkpoint_every`, every that many moves
    /// within a group (each holds a copy of the stock).
    pub fn new(
        stock: DexelStock,
        frame: &impl AsRotaryFrame,
        checkpoint_every: Option<usize>,
    ) -> Self {
        let (cx, cy) = stock.cell();
        let reach = stock.reach();
        let checkpoints = vec![Checkpoint {
            group: 0,
            moves: 0,
            stock: Arc::new(stock.pack()),
        }];
        let checkpoint_bytes = checkpoints.iter().map(|c| c.stock.memory_bytes()).sum();
        Self {
            frame: frame.rotary_frame(),
            stock,
            spacing: cx.min(cy),
            reach,
            checkpoint_every: checkpoint_every.filter(|&n| n > 0),
            checkpoint_replay: None,
            cut_rate: CutRate::default(),
            keep_checkpoints: true,
            checkpoints,
            checkpoint_budget: None,
            checkpoint_bytes,
            groups_done: 0,
        }
    }

    /// Limits the memory the checkpoints hold to `bytes`, each copy counted
    /// at its own size (a stock grows as it is cut). A checkpoint that would
    /// pass the limit is not kept; the one at the start always is. Fewer
    /// checkpoints never change a stock, only how far a jump replays.
    #[must_use]
    pub fn with_checkpoint_budget(mut self, bytes: usize) -> Self {
        self.checkpoint_budget = Some(bytes);
        self
    }

    /// As [`Simulator::with_checkpoint_budget`], on a simulator already in
    /// use: a host that shares one budget among several simulators gives
    /// each what the others have left (`None` for no limit).
    pub fn set_checkpoint_budget(&mut self, bytes: Option<usize>) {
        self.checkpoint_budget = bytes;
    }

    /// The memory the checkpoints hold.
    pub fn checkpoint_bytes(&self) -> usize {
        self.checkpoint_bytes
    }

    /// Keeps a checkpoint of the stock now, after `moves` moves of group
    /// `group`, unless it would pass the budget.
    fn keep_checkpoint(&mut self, group: usize, moves: usize) {
        let stock = self.stock.pack();
        let bytes = self.checkpoint_bytes.saturating_add(stock.memory_bytes());
        if self.checkpoint_budget.is_some_and(|budget| bytes > budget) {
            return;
        }
        self.checkpoint_bytes = bytes;
        self.checkpoints.push(Checkpoint {
            group,
            moves,
            stock: Arc::new(stock),
        });
    }

    /// Keeps a checkpoint every `every` moves within the groups run from now
    /// on (`None` for none inside them), as [`Simulator::new`]'s
    /// `checkpoint_every`: a host that learns each group's length only as it
    /// comes spaces each one to its share of the budget (decision record
    /// 0333). Does nothing on a simulator without checkpoints.
    pub fn set_checkpoint_every(&mut self, every: Option<usize>) {
        self.checkpoint_every = every.filter(|&n| n > 0);
    }

    /// Spaces the checkpoints inside a group by replay time as well (issue
    /// #1183): one is kept only once simulating the moves since the last
    /// one has taken about `replay`, measured as the simulation runs, and
    /// no sooner than `checkpoint_every` moves after it. A jump then
    /// replays about `replay` at most where the moves are slow, and cheap
    /// moves do not fill the memory with copies a jump hardly needs. `None`
    /// spaces them by moves alone. Where they fall never changes a stock,
    /// only how far a jump replays: a checkpoint only ends a batch of poses.
    pub fn set_checkpoint_replay(&mut self, replay: Option<Duration>) {
        self.checkpoint_replay = replay;
    }

    /// As [`Simulator::set_checkpoint_replay`], for a new simulator.
    #[must_use]
    pub fn with_checkpoint_replay(mut self, replay: Duration) -> Self {
        self.checkpoint_replay = Some(replay);
        self
    }

    /// Whether a batch of `pending` poses is to be cut now, short of
    /// [`BATCH_POSES`], when checkpoints are spaced by replay time: the
    /// group's first batch is a short one, to learn how fast its tool cuts,
    /// and each batch after it is cut by about an eighth of the replay time,
    /// so that a change in how fast the tool cuts (three times within one
    /// finishing) is learnt before a long batch runs past the time a
    /// checkpoint was due.
    fn batch_full(&self, keep: bool, pending: usize) -> bool {
        let Some(replay) = self.checkpoint_replay.filter(|_| keep) else {
            return false;
        };
        match self.cut_rate.seconds_per_pose() {
            None => pending >= PROBE_POSES,
            #[allow(clippy::cast_precision_loss)]
            Some(rate) => rate * pending as f64 >= replay.as_secs_f64() / 8.0,
        }
    }

    /// Whether a checkpoint is due inside a group, `moves` moves and
    /// `elapsed` after the last one, with `pending` poses sampled and not
    /// cut yet.
    fn checkpoint_due(&self, moves: usize, since: Instant, pending: usize) -> bool {
        let Some(every) = self.checkpoint_every else {
            return false;
        };
        if moves < every {
            return false;
        }
        let Some(replay) = self.checkpoint_replay else {
            return true;
        };
        #[allow(clippy::cast_precision_loss)]
        let ahead = self.cut_rate.seconds_per_pose().unwrap_or(0.0) * pending as f64;
        since.elapsed().as_secs_f64() + ahead >= replay.as_secs_f64()
    }

    /// A simulator that replays from `checkpoints`, kept by another one over
    /// `groups_done` groups on the machine kinematics of `frame` (playback
    /// from the pipeline's own simulation, decision record 0333), so that
    /// [`Simulator::stock_at`] gives the stock at any move of those groups.
    /// `None` unless the first checkpoint is at the start, where every
    /// replay can begin. Its stock is the last checkpoint's; it is meant to
    /// replay, not to run more groups.
    pub fn from_checkpoints(
        frame: &impl AsRotaryFrame,
        checkpoints: Vec<Checkpoint>,
        groups_done: usize,
    ) -> Option<Self> {
        let first = checkpoints.first()?;
        if (first.group, first.moves) != (0, 0) {
            return None;
        }
        let stock = checkpoints.last()?.stock.unpack();
        let (cx, cy) = stock.cell();
        let reach = stock.reach();
        let checkpoint_bytes = checkpoints.iter().map(|c| c.stock.memory_bytes()).sum();
        Some(Self {
            frame: frame.rotary_frame(),
            stock,
            spacing: cx.min(cy),
            reach,
            checkpoint_every: None,
            checkpoint_replay: None,
            cut_rate: CutRate::default(),
            keep_checkpoints: false,
            checkpoints,
            checkpoint_budget: None,
            checkpoint_bytes,
            groups_done,
        })
    }

    /// A simulator that keeps no checkpoints, for a host that only needs the
    /// stock at the end (each checkpoint holds a copy of the stock).
    /// [`Simulator::stock_at`] then fails.
    pub fn without_checkpoints(stock: DexelStock, frame: &impl AsRotaryFrame) -> Self {
        let (cx, cy) = stock.cell();
        let reach = stock.reach();
        Self {
            frame: frame.rotary_frame(),
            stock,
            spacing: cx.min(cy),
            reach,
            checkpoint_every: None,
            checkpoint_replay: None,
            cut_rate: CutRate::default(),
            keep_checkpoints: false,
            checkpoints: Vec::new(),
            checkpoint_budget: None,
            checkpoint_bytes: 0,
            groups_done: 0,
        }
    }

    /// The stock, giving up the simulator.
    pub fn into_stock(self) -> DexelStock {
        self.stock
    }

    /// The stock now.
    pub fn stock(&self) -> &DexelStock {
        &self.stock
    }

    /// The checkpoints kept, in order.
    pub fn checkpoints(&self) -> &[Checkpoint] {
        &self.checkpoints
    }

    /// Groups simulated so far.
    pub fn groups_done(&self) -> usize {
        self.groups_done
    }

    /// Simulates `group`, cut by the tool of `profile`, on the current stock.
    pub fn run_group(
        &mut self,
        group: &ToolpathGroup,
        profile: &RevolvedProfile,
        context: &JobContext<'_>,
    ) -> Result<GroupResult> {
        let index = self.groups_done;
        let keep = self.keep_checkpoints;
        let result =
            self.run_range(group, profile, 0, group.segments.len(), keep, true, context)?;
        self.groups_done += 1;
        if keep {
            self.keep_checkpoint(index + 1, 0);
        }
        Ok(result)
    }

    /// The stock after `moves` moves of group `group` (counted from the first
    /// simulated), replayed from the nearest checkpoint before it. `groups`
    /// are the groups simulated so far, with their tools, in order.
    pub fn stock_at(
        &self,
        group: usize,
        moves: usize,
        groups: &[(&ToolpathGroup, &RevolvedProfile)],
        context: &JobContext<'_>,
    ) -> Result<DexelStock> {
        self.stock_at_from(None, group, moves, groups, context)
    }

    /// As [`Simulator::stock_at`], also replaying from `kept`, a checkpoint
    /// the caller holds (a stock this simulator gave for an earlier point,
    /// such as the last one a playback showed) when it is the nearest one
    /// before the point. Replaying from any checkpoint gives the same stock
    /// as running up to the point. The stock at a checkpoint, or at the end
    /// of a group (the checkpoint after it), is a copy of it.
    pub fn stock_at_from(
        &self,
        kept: Option<&Checkpoint>,
        group: usize,
        moves: usize,
        groups: &[(&ToolpathGroup, &RevolvedProfile)],
        context: &JobContext<'_>,
    ) -> Result<DexelStock> {
        // The end of a group is the start of the next one.
        let ended = groups
            .get(group)
            .is_some_and(|(path, _)| moves >= path.segments.len());
        let target = if ended && self.groups_done > group {
            (group + 1, 0)
        } else {
            (group, moves)
        };
        let cp = self
            .checkpoints
            .iter()
            .rev()
            .find(|c| (c.group, c.moves) <= target)
            .into_iter()
            .chain(kept.filter(|c| (c.group, c.moves) <= target))
            .max_by_key(|c| (c.group, c.moves))
            .ok_or_else(|| {
                Error::invalid("checkpoint", "no checkpoint before the requested move")
            })?;
        if (cp.group, cp.moves) == target {
            return Ok(cp.stock.unpack());
        }
        let mut replay = Self {
            frame: self.frame,
            stock: cp.stock.unpack(),
            spacing: self.spacing,
            reach: self.reach,
            checkpoint_every: None,
            checkpoint_replay: None,
            cut_rate: CutRate::default(),
            keep_checkpoints: false,
            checkpoints: Vec::new(),
            checkpoint_budget: None,
            checkpoint_bytes: 0,
            groups_done: cp.group,
        };
        // The ranges to replay, first to last, so that progress is one total.
        let mut ranges = Vec::new();
        let mut skip = cp.moves;
        for g in cp.group..=group {
            let (path, profile) = groups.get(g).ok_or_else(|| {
                Error::invalid("group", format!("group {g} has not been simulated"))
            })?;
            let end = if g == group {
                moves.min(path.segments.len())
            } else {
                path.segments.len()
            };
            ranges.push((*path, *profile, skip, end));
            skip = 0;
        }
        let total = ranges
            .iter()
            .map(|(_, _, first, end)| end.saturating_sub(*first) as u64)
            .sum();
        let mut before = 0u64;
        for (path, profile, first, end) in ranges {
            let within = Within {
                sink: context.progress,
                before,
                total,
            };
            let part = JobContext::new(context.cancel, &within);
            replay.run_range(path, profile, first, end, false, false, &part)?;
            before += end.saturating_sub(first) as u64;
        }
        Ok(replay.stock)
    }

    /// Simulates moves `first..end` of `group`, starting from the pose
    /// before move `first`; with `measure`, notes what each move removed
    /// (the tool-load measure, SIM-16).
    #[allow(clippy::too_many_arguments)]
    fn run_range(
        &mut self,
        group: &ToolpathGroup,
        profile: &RevolvedProfile,
        first: usize,
        end: usize,
        keep: bool,
        measure: bool,
        context: &JobContext<'_>,
    ) -> Result<GroupResult> {
        group.start.tip.validate("group.start.tip")?;
        if !group.start.a.0.is_finite() {
            return Err(Error::invalid("group.start.a", "A is not a finite number"));
        }
        let tool = ToolSolid::new(profile);
        let sampling = Sampling {
            spacing: self.spacing,
            reach: self.reach,
            tool_extent: tool.radius().hypot(tool.top()),
        };
        let total = end.saturating_sub(first) as u64;
        let mut result = GroupResult {
            tags: group.tags.clone(),
            moves: 0,
            poses: 0,
            removed_volume: 0.0,
            volume_after: 0.0,
            rapid_cuts: Vec::new(),
            load: ToolLoad {
                moves: Vec::new(),
                diameter: 2.0 * tool.radius(),
            },
        };
        let mut tally = measure.then(|| Tally {
            owners: Vec::new(),
            loads: vec![MoveLoad::default(); group.segments.len()],
            carry: None,
        });
        let mut prev = first
            .checked_sub(1)
            .and_then(|i| group.segments.get(i))
            .map_or(group.start, |s| s.end);
        let mut batch: Vec<Pose> = Vec::new();
        // The last checkpoint inside this range: its move and when it was
        // kept (the start of the range at first).
        let (mut last_kept, mut since) = (first, Instant::now());
        self.cut_rate = CutRate::default();
        for (i, segment) in group.segments.iter().enumerate().take(end).skip(first) {
            segment.validate(&format!("segments[{i}]"))?;
            if must_not_cut(segment.kind) {
                self.flush(
                    &tool,
                    &mut batch,
                    &mut result,
                    tally.as_mut(),
                    context,
                    total,
                )?;
                if let Some(t) = tally.as_mut() {
                    t.carry = None;
                }
                sample_move(&self.frame, &prev, &segment.end, &sampling, &mut batch);
                let (removed, depth) = self.stock.cut_deepest(&tool, &batch, context.cancel)?;
                result.poses += batch.len();
                result.removed_volume += removed;
                batch.clear();
                if removed > VOLUME_EPSILON {
                    let (cx, cy) = self.stock.cell();
                    result.rapid_cuts.push(RapidCut {
                        segment: i,
                        volume: removed,
                        end: segment.end.tip,
                        depth,
                        cell: cx.min(cy),
                    });
                }
            } else {
                let from = batch.len();
                if let Some(t) = tally.as_mut()
                    && t.carry.is_none()
                    && batch.is_empty()
                {
                    t.carry = Some(Pose {
                        tip: prev.tip,
                        axis: prev.axis.get(),
                    });
                }
                sample_move(&self.frame, &prev, &segment.end, &sampling, &mut batch);
                if let Some(t) = tally.as_mut() {
                    // The tip's travel through the part, pose to pose, from
                    // where the move starts (SIM-16).
                    let mut last = prev.tip;
                    let mut travel = 0.0;
                    for pose in batch.get(from..).unwrap_or_default() {
                        travel += last.distance(pose.tip);
                        last = pose.tip;
                    }
                    if let Some(load) = t.loads.get_mut(i) {
                        load.travel += travel;
                    }
                    t.owners.resize(batch.len(), i);
                }
            }
            result.moves += 1;
            prev = segment.end;
            // Progress between batches too, for a bar that fills smoothly
            // (decision record 0322); the stock is cut only at a flush.
            if result.moves.is_multiple_of(PROGRESS_EVERY) {
                context.report("simulate", result.moves as u64, Some(total));
            }
            let done = i + 1;
            let at_checkpoint =
                keep && done < end && self.checkpoint_due(done - last_kept, since, batch.len());
            if batch.len() >= BATCH_POSES || at_checkpoint || self.batch_full(keep, batch.len()) {
                self.flush(
                    &tool,
                    &mut batch,
                    &mut result,
                    tally.as_mut(),
                    context,
                    total,
                )?;
            }
            if at_checkpoint {
                self.keep_checkpoint(self.groups_done, done);
                // Counted from here, kept or not (a checkpoint over the
                // budget is not tried again at every move after it).
                last_kept = done;
                since = Instant::now();
            }
        }
        self.flush(
            &tool,
            &mut batch,
            &mut result,
            tally.as_mut(),
            context,
            total,
        )?;
        result.volume_after = self.stock.volume();
        if let Some(t) = tally {
            result.load.moves = t.loads;
        }
        Ok(result)
    }

    fn cut_batch(
        &mut self,
        tool: &ToolSolid,
        batch: &mut Vec<Pose>,
        result: &mut GroupResult,
        tally: Option<&mut Tally>,
        context: &JobContext<'_>,
    ) -> Result<f64> {
        let removed = if let Some(t) = tally {
            let (removed, poses) = self.stock.cut_tallied(tool, batch, context.cancel)?;
            for (k, (pose, owner)) in poses.iter().zip(&t.owners).enumerate() {
                let Some(load) = t.loads.get_mut(*owner) else {
                    continue;
                };
                if pose.removed() {
                    load.add(pose.volume, pose.low, pose.high);
                }
                // The middle of what this pose removed, along the axis, and
                // how far that point of the tool moved from the pose before.
                let mid = if pose.removed() {
                    0.5 * (pose.low + pose.high)
                } else {
                    0.0
                };
                let before = k
                    .checked_sub(1)
                    .and_then(|j| batch.get(j))
                    .copied()
                    .or(t.carry);
                if let (Some(before), Some(now)) = (before, batch.get(k)) {
                    let a = before.tip + before.axis * mid;
                    let b = now.tip + now.axis * mid;
                    load.swept += a.distance(b);
                }
            }
            t.carry = batch.last().copied().or(t.carry);
            t.owners.clear();
            removed
        } else {
            self.stock.cut_cancellable(tool, batch, context.cancel)?
        };
        result.poses += batch.len();
        result.removed_volume += removed;
        batch.clear();
        Ok(removed)
    }

    fn flush(
        &mut self,
        tool: &ToolSolid,
        batch: &mut Vec<Pose>,
        result: &mut GroupResult,
        tally: Option<&mut Tally>,
        context: &JobContext<'_>,
        total: u64,
    ) -> Result<()> {
        context.check_cancelled()?;
        if !batch.is_empty() {
            let (started, poses) = (Instant::now(), batch.len());
            self.cut_batch(tool, batch, result, tally, context)?;
            self.cut_rate.record(started.elapsed().as_secs_f64(), poses);
        }
        context.report("simulate", result.moves as u64, Some(total));
        Ok(())
    }
}

/// How fast a group's tool cuts, in seconds per pose, learnt from the
/// batches cut (issue #1183). The first batch of a group sets it. After
/// that the batches are summed until they hold [`MIN_TIMED_POSES`] poses,
/// and then the sum sets it: a batch of a few poses times too little to go
/// by, and when the tool cuts slowly every batch is short (each is cut by
/// about an eighth of the replay time), so a rate taken only from batches
/// of that size would never change.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct CutRate {
    /// The rate learnt so far; `None` until the group's first batch.
    rate: Option<f64>,
    /// The time and poses of the batches cut since it was last set.
    seconds: f64,
    poses: usize,
    /// How many times the rate has been set, for the tests.
    #[cfg(test)]
    sets: usize,
}

impl CutRate {
    fn seconds_per_pose(&self) -> Option<f64> {
        self.rate
    }

    /// Adds a batch of `poses` poses that took `seconds` to cut.
    fn record(&mut self, seconds: f64, poses: usize) {
        if poses == 0 {
            return;
        }
        self.seconds += seconds;
        self.poses += poses;
        if self.rate.is_none() || self.poses >= MIN_TIMED_POSES {
            #[allow(clippy::cast_precision_loss)]
            let rate = self.seconds / self.poses as f64;
            self.rate = Some(rate);
            self.seconds = 0.0;
            self.poses = 0;
            #[cfg(test)]
            {
                self.sets += 1;
            }
        }
    }
}

/// What the moves of the batch being sampled removed, for the tool-load
/// measure (SIM-16): the move each pose of the batch belongs to, and each
/// move's load so far.
struct Tally {
    owners: Vec<usize>,
    loads: Vec<MoveLoad>,
    /// The pose before the batch's first, for the engaged flute's travel
    /// ([`MoveLoad::swept`]); `None` after a rapid.
    carry: Option<Pose>,
}

/// The progress of one range of a longer replay, reported as a share of the
/// whole: `before` moves were replayed before it, of `total`.
struct Within<'a> {
    sink: &'a dyn ProgressSink,
    before: u64,
    total: u64,
}

impl ProgressSink for Within<'_> {
    fn report(&self, progress: Progress) {
        self.sink.report(Progress {
            stage: progress.stage,
            done: self.before.saturating_add(progress.done).min(self.total),
            total: Some(self.total),
        });
    }

    fn wants_timings(&self) -> bool {
        self.sink.wants_timings()
    }

    fn timing(&self, stage: &str, elapsed: std::time::Duration) {
        self.sink.timing(stage, elapsed);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::cast_precision_loss)]
mod tests {
    use std::time::{Duration, Instant};

    use openchuck_types::geometry::{Point3, UnitVec3};
    use openchuck_types::ir::{MoveKind, PathTags, Segment, ToolPose, ToolpathGroup};
    use openchuck_types::job::{CancelToken, JobContext, NoProgress};
    use openchuck_types::machine::MachineProfile;
    use openchuck_types::stock::Stock;
    use openchuck_types::tool::{Tool, ToolShape};
    use openchuck_types::units::{Degrees, FeedRate, Millimetres, Seconds};

    use super::{CutRate, MIN_TIMED_POSES, PROBE_POSES, Simulator};
    use crate::dexel::DexelStock;

    /// The simulator itself feeds the rate (issue #1183): a real group cut
    /// in short batches leaves a rate that was set from their sums, timed
    /// around the cut. With a replay time of a nanosecond every batch after
    /// the group's first is one move's poses, far fewer than
    /// [`MIN_TIMED_POSES`], so only the sums can set the rate again.
    #[test]
    fn req_sim_04_req_nfr_04_a_group_cut_in_short_batches_sets_the_rate_from_their_sums() {
        let pose = |x: f64| ToolPose {
            tip: Point3::new(x, 0.0, 8.0),
            axis: UnitVec3::Z,
            a: Degrees(0.0),
        };
        // A ball end mill fed back and forth along the top of a bar, 1 mm
        // a move.
        let moves = 1_200;
        let segments: Vec<Segment> = (1..=moves)
            .map(|i| {
                let along = (i % 20) as f64;
                let x = if (i / 20) % 2 == 0 {
                    along
                } else {
                    20.0 - along
                };
                Segment {
                    kind: MoveKind::Cutting,
                    end: pose(x - 10.0),
                    contact_feed: Some(FeedRate(1000.0)),
                    duration: Seconds(0.01),
                    contact_length: Millimetres(0.0),
                }
            })
            .collect();
        let group = ToolpathGroup {
            rotary_reset_after: Vec::new(),
            tags: PathTags {
                operation: "op".to_owned(),
                setup: "setup".to_owned(),
                tool: "tool".to_owned(),
            },
            start: pose(-10.0),
            segments,
        };
        let profile = Tool {
            shape: ToolShape::BallEnd,
            diameter: Millimetres(6.0),
            flute_length: Millimetres(20.0),
            overall_length: Millimetres(50.0),
            shank_diameter: Millimetres(6.0),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap();
        let bar = Stock::Cylinder {
            diameter: Millimetres(20.0),
            length: Millimetres(24.0),
            x_start: Millimetres(-12.0),
        };
        let stock = DexelStock::from_stock(&bar, None, 0.2).unwrap();
        let machine = MachineProfile::example_x_rotary();
        let mut sim =
            Simulator::new(stock, &machine, None).with_checkpoint_replay(Duration::from_nanos(1));
        let cancel = CancelToken::new();
        let context = JobContext::new(&cancel, &NoProgress);
        let started = Instant::now();
        let result = sim.run_group(&group, &profile, &context).unwrap();
        let took = started.elapsed().as_secs_f64();

        // Enough poses for the first batch and several sums after it, in
        // moves much shorter than the floor.
        assert_eq!(result.moves, moves);
        assert!(
            result.poses >= PROBE_POSES + 8 * MIN_TIMED_POSES,
            "{result:?}"
        );
        let longest_move = result.poses.div_ceil(moves) * 4;
        assert!(longest_move < MIN_TIMED_POSES / 2, "{longest_move}");
        // The first batch set the rate, and the short batches after it set
        // it again from their sums: each sum is over as soon as it holds
        // the floor, so it holds less than the floor and a move.
        let after_first = result.poses - PROBE_POSES.max(longest_move);
        let most_sums = after_first / MIN_TIMED_POSES;
        let fewest_sums = after_first / (MIN_TIMED_POSES + longest_move) - 1;
        assert!(sim.cut_rate.sets > 0, "no batch set the rate");
        let sums = sim.cut_rate.sets - 1;
        assert!((fewest_sums..=most_sums).contains(&sums), "{sums} sums");
        assert!(sim.cut_rate.poses < MIN_TIMED_POSES);
        // It is the time of the cut itself: a clock read before the cut, or
        // not around it, would give a rate thousands of times under the
        // run's own time a pose. (The rate can be above that average, since
        // the first, long batch is cheaper a pose.)
        let rate = sim.cut_rate.seconds_per_pose().unwrap();
        let average = took / result.poses as f64;
        assert!(
            rate.is_finite() && rate >= average / 50.0,
            "{rate} {average}"
        );
        assert!(rate * MIN_TIMED_POSES as f64 <= took, "{rate} {took}");
    }

    /// The rate a checkpoint spaced by replay time counts the waiting poses
    /// at (issue #1183) follows a tool that cuts slowly, where every batch
    /// is shorter than [`MIN_TIMED_POSES`]: the batches are summed until
    /// they hold that many poses. Timings are given, not measured, so the
    /// test does not depend on the computer's speed.
    #[test]
    fn req_sim_04_req_nfr_04_the_cut_rate_follows_a_slow_tool_in_short_batches() {
        let mut rate = CutRate::default();
        assert_eq!(rate.seconds_per_pose(), None);
        // The group's first batch sets it, however short.
        rate.record(0.001, 10);
        assert_eq!(rate.seconds_per_pose(), Some(0.0001));
        // The tool slows to 200 µs a pose, cut in batches of 31 ms / 200 µs
        // = 155 poses: each alone is too short, so nothing changes until
        // their sum reaches the floor.
        let batch = 155;
        assert!(batch < MIN_TIMED_POSES);
        rate.record(0.000_2 * batch as f64, batch);
        assert_eq!(rate.seconds_per_pose(), Some(0.0001));
        rate.record(0.000_2 * batch as f64, batch);
        let learnt = rate.seconds_per_pose().unwrap();
        assert!((learnt - 0.000_2).abs() < 1e-12, "{learnt}");
        // The sum starts again after each update: one more short batch at
        // another rate does not move it yet.
        rate.record(0.001 * batch as f64, batch);
        assert_eq!(rate.seconds_per_pose(), Some(learnt));
        // A long batch updates it at once (with the short one before it).
        rate.record(0.001 * 1_000.0, 1_000);
        let mixed = rate.seconds_per_pose().unwrap();
        assert!((mixed - 0.001).abs() < 1e-12, "{mixed}");
        // An empty batch changes nothing; a new group starts unknown.
        rate.record(1.0, 0);
        assert_eq!(rate.seconds_per_pose(), Some(mixed));
        assert_eq!(CutRate::default().seconds_per_pose(), None);
    }

    /// The other way: a group whose first batch is a few poses timed slow
    /// (the cut before a rapid) is not held to that rate. At 200 µs a pose
    /// every batch after it is cut at 155 poses, under [`MIN_TIMED_POSES`],
    /// whatever the tool really costs, so only the sum can correct it.
    #[test]
    fn req_sim_04_req_nfr_04_the_cut_rate_recovers_from_a_slow_first_batch() {
        let mut rate = CutRate::default();
        rate.record(0.002, 10);
        assert_eq!(rate.seconds_per_pose(), Some(0.000_2));
        // The tool really cuts at 10 µs a pose.
        let batch = 155;
        rate.record(0.000_01 * batch as f64, batch);
        assert_eq!(rate.seconds_per_pose(), Some(0.000_2));
        rate.record(0.000_01 * batch as f64, batch);
        let learnt = rate.seconds_per_pose().unwrap();
        assert!((learnt - 0.000_01).abs() < 1e-12, "{learnt}");
    }
}

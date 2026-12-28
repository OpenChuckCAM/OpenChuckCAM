// SPDX-License-Identifier: AGPL-3.0-or-later
//! True simultaneous 4-axis finishing: A varies continuously with X, Y and Z
//! to keep the tool near the surface normal (OP-05, OP-06; work breakdown
//! slice 13; decision record 0036).
//!
//! **Tool-axis policy.** The rotary axis is the model X axis, and a vertical
//! tool can only lie in the plane perpendicular to it at any A (requirements,
//! "Operations"). At a surface point with outward normal `n` the best axis
//! is `n`'s part in that plane, at the polar angle `phi_n` (decision record
//! 0015 item 3). The tool axis is given the polar angle
//! `phi = phi_n + lead * travel`, where `travel` is +1 or -1 by the way the
//! pass moves round the axis, and is then allowed to leave that target by at
//! most `max_tilt` so that A can be smoothed. The part of `n` along X (the
//! X-slope angle) cannot be followed by any A; it is reported in a note, not
//! hidden.
//!
//! **Drive curves.** A pattern gives tracks on the surface in (x, polar
//! angle) coordinates: one helix for `spiral` (the axial advance per turn is
//! the stepover, as for helical finishing), or one line along X per angular
//! station for `axial` (stepover as arc length at the part's largest radius).
//! A drive point is where a ray from outside the part towards the axis first
//! meets the surface, so the same code serves meshes and exact faces through
//! [`SurfaceSource`]. On a mesh the normal is the smoothed normal of
//! [`NORMAL_SPAN`] (OI-67); exact faces give their own.
//!
//! **Smooth A (OP-15).** Along each track the target angles are sampled
//! densely and replaced by the *taut string* through the band
//! `target +/- max_tilt`: the shortest path inside the band, which has the
//! fewest reversals any path in the band can have and is straight wherever
//! the band allows. With `max_tilt` 0 the tool follows the normal exactly
//! (the unconstrained version).
//!
//! **Tool-centre solving.** For a convex profile the tool is placed so that
//! its point with the surface's normal touches the drive point (the
//! normal-offset fast path of decision record 0012 item 4), then dropped
//! along its axis with the generic drop-cutter, which raises it clear of
//! anything else it would cut. A non-convex profile is dropped along the line
//! through the drive point. Either way every point is the drop's answer, so
//! no point gouges the surface.
//!
//! **Gouge protection between points (OP-12).** The machine moves in a
//! straight line in X, Y, Z and A between points. A move is halved until the
//! tool is within [`CHORD_FACTOR`] times the tolerance of the surface at the
//! middle of the move and at the middles of its two halves (the quarter
//! points; decision record 0133, as decision 0115 did for the shared fitter),
//! each measured by dropping the tool along its axis at that machine pose
//! (positive: the move would cut in; negative: it would leave material) and
//! taken along the surface normal. The quarter points of a move are the
//! middles of its halves, so their drops are handed down when the move is
//! split.
//!
//! **Every kept move is proven (OP-12; decision record 0729, Q3).**
//! Before a move is kept, the whole cutting part is tested over the whole
//! move, not only at those poses (a wider shank is tested at those poses
//! only): in the machine's frame the tool only translates
//! while the part turns under it, so each piece of the move sweeps a convex
//! shape whose gap from the surface the source answers proven
//! ([`SurfaceSource::tool_gap`](crate::SurfaceSource::tool_gap)), and the
//! part's turn over the piece moves no point of it further than half the
//! turn times its distance from the rotary axis. A move is kept only when,
//! with that allowance, no piece cuts deeper than the tolerance less the
//! source's stated accuracy. A move that fails is halved; after the last
//! halving and the raised pose it is left out: the pass breaks there and
//! links round, and the place is marked as an area left uncut because
//! following the surface would gouge it ([`UnreachedReason::WouldGouge`]),
//! with a warning. The operation is not refused for it.
//!
//! [`UnreachedReason::WouldGouge`]: crate::assemble::UnreachedReason::WouldGouge

use crate::notice::{Level, Notice, topic};
use openchuck_types::geometry::{Point3, UnitVec3, Vec3};
use openchuck_types::job::{CancelToken, JobContext};
use openchuck_types::tool::profile::RevolvedProfile;
use openchuck_types::units::Degrees;

use crate::adaptive::{self, Counting, Family, Interval, Pose};
use crate::cutter::{self, Contact, ToolLine};
use crate::error::{PathError, Result};
use crate::faces;
use crate::gap::GapQuery;
use crate::parallel;
use crate::params::{ParameterKind, ParameterSchema, ParameterSpec, Parameters, Unit, names};
use crate::region::RegionConstraint;
use crate::rotary::{AxisPosition, TURN};
use crate::section;
use crate::strategy::{CutPoint, Pass, Strategy, StrategyInput, StrategyOutput};

pub use crate::helical::{CHORD_FACTOR, CONSTRAINED_SPACING};

pub(crate) mod hidden;
mod left_over;

/// The registry name of [`SimultaneousFinishing`].
pub const NAME: &str = "simultaneous_finishing";

/// Parameter names specific to simultaneous finishing.
pub mod parameter {
    /// The drive pattern: `spiral` or `axial`.
    pub const PATTERN: &str = "pattern";
    /// Which way A turns as X increases along a spiral.
    pub const ROTATION: &str = "rotation";
    /// A at the start, as for helical finishing.
    pub const START_ANGLE: &str = "start_angle";
    /// The largest step round the axis between seeded points, degrees.
    pub const MAX_ANGLE_STEP: &str = "max_angle_step";
    /// Tilt of the tool axis from the normal towards the direction of
    /// travel round the axis, degrees.
    pub const LEAD_ANGLE: &str = "lead_angle";
    /// The most the tool axis may leave its target to smooth A, degrees.
    pub const MAX_TILT: &str = "max_tilt";
    /// The most the tool axis may lean from the surface normal on surfaces
    /// hidden from the drive (OP-20; decision record 0368), degrees.
    pub const MAX_HIDDEN_LEAN: &str = "max_hidden_lean";
    /// The Allowed excess with adaptive spacing on, mm (decision record
    /// 0239); the axial pattern only.
    pub const SCALLOP: &str = "scallop";
    /// The spiral pattern's passes: a spiral or rings, as helical
    /// finishing's (decision records 0390 and 0497).
    pub const PASS_SHAPE: &str = crate::helical::parameter::PASS_SHAPE;
    /// The Thorough gouge check: whether every move is proven within the
    /// tolerance for the whole cutting part (decision record 0729; the
    /// project owner's answer of 29 Nov 2026). Off by default and for an
    /// operation saved before it (project schema 30).
    pub const THOROUGH_CHECK: &str = "thorough_check";
}

/// How far apart the drive samples are round the axis, in degrees, where
/// the A smoothing reads the normal.
pub const SAMPLE_ANGLE: f64 = 0.5;

/// How far apart the drive samples are along X, in millimetres.
pub const SAMPLE_LENGTH: f64 = 0.1;

/// How far apart the seeded tool positions of an axial pass are, in
/// millimetres along X, before path fitting adds points.
pub const AXIAL_SEED: f64 = 1.0;

/// The half-width, in millimetres on the surface, of the difference stencil
/// that gives the smoothed normal of a mesh (OI-67).
pub const NORMAL_SPAN: f64 = 0.5;

/// The lean of a flat-bottomed tool's axis from the normal, as the sine of
/// the angle (about 5.7 degrees), at and beyond which the tool is seeded
/// with its corner on the drive point on a hidden surface; nearer the
/// normal the seed moves towards the tool's centre in step with the lean
/// (OI-337). The passes the drive's rays reach use the continuous seed,
/// [`rolling_seed`], instead.
const FLAT_BLEND: f64 = 0.1;

/// How many times a move may be halved.
pub const MAX_DEPTH: u32 = 12;

/// Most poses a long move is tested at (decision record 0363 item 2).
const MAX_TEST_POSES: usize = 256;

/// The least share of a cut in along the tool axis that the move test reads
/// as depth (decision record 0363 item 2).
const MIN_ALONG: f64 = 0.5;

/// How many times a move that still cuts in after [`MAX_DEPTH`] halvings
/// may be kept as two moves through the raised tool at its middle.
const RAISES: u32 = 12;

/// The least length of hidden passes not cut again that is worth a note, mm.
const MIN_NOTED_SAVING: f64 = 1.0;

/// How many times the limit of an allowed region is bisected.
const EDGE_STEPS: u32 = 12;

/// The depth below a face down to which the move check counts the tool, as
/// a multiple of the allowance (decision record 0729, Terms:
/// *Layer*). A cut deeper than the layer reads as the layer, so it must be
/// deeper than the allowance for such a cut to fail the check; the margin
/// is well over the query's own accuracy at the smallest tolerance.
const LAYER: f64 = 1.25;

/// Whether a tool on a STEP part rests on the refined tessellation with the
/// Thorough gouge check off too. Off: with the check off, tools are placed as
/// before (decision record 0729, Q-PLACE; the project owner's answer
/// A of 29 Nov 2026, from the whole-job times of both modes).
pub const PLACE_ON_CHECKED_SURFACE_ALWAYS: bool = false;

/// The refinement target of the surface the Thorough gouge check measures for
/// an operation `tolerance`: a quarter of the gap queries' limit, which is
/// [`LAYER`] times the tolerance (OI-2307).
fn placement_target(tolerance: f64) -> f64 {
    0.25 * LAYER * tolerance
}

/// How far above the tip, along the axis, the continuous seed turns the
/// tool: the centre of a round tip (a ball, a tapered ball), or the tip
/// itself (a flat end's or bull nose's bottom centre, a point).
fn pivot_height(profile: &RevolvedProfile) -> f64 {
    match profile.pieces().first() {
        Some(openchuck_types::tool::profile::ProfilePiece::Arc { start, centre, .. })
            if start.radius.0.abs() <= 1e-9 && centre.radius.0.abs() <= 1e-9 =>
        {
            centre.height.0
        }
        _ => 0.0,
    }
}

/// The continuous seed (decision record 0729, Q1 A; OI-337 item 1): the
/// line on which the tool with the planned `axis` is dropped. The tool is
/// first dropped along `ray`, the drive's ray (its axis pointing out of the
/// part), which places its centre ([`pivot_height`] above its tip); it is
/// then turned about that centre to `axis`, and the line through the
/// turned tip along `axis` is returned. The ray's line moves continuously
/// with the track wherever the ray's first surface point jumps, so the
/// seed does not jump with the drive point. At a sharp convex edge the
/// placed tool then rolls round the edge instead of jumping across it: its
/// contact stays on the edge while its lean turns from one face's to the
/// other's. Nothing detects an edge, so a mesh's facet boundaries and an
/// exact part's face boundaries are treated alike. The placed tool is not
/// continuous everywhere: a drop rests on the highest part of the surface
/// under it, which can change in a step as the line moves (beside a
/// shoulder, two tools as close as wanted on the track rest more than
/// 4 mm apart), and the moves between such tools are tested as any other
/// (issue #1223). `first` is that drop along `ray` where it has been made
/// already (`Some(None)` where it found nothing).
/// `None` when the tool on the ray touches nothing.
fn rolling_seed(
    surface: &dyn crate::surface::SurfaceSource,
    profile: &RevolvedProfile,
    ray: &ToolLine,
    first: Option<Option<Contact>>,
    axis: UnitVec3,
) -> Option<ToolLine> {
    let first = match first {
        Some(first) => first?,
        None => surface.drop_tool(profile, ray)?,
    };
    let h = pivot_height(profile);
    let centre = first.tip + ray.axis.get() * h;
    Some(ToolLine {
        origin: centre + (-(axis.get() * h)),
        axis,
    })
}

/// The motion of a move from one fraction of it to another, for the move
/// check: the tool's line at the first and the query for the same motion
/// from there (see [`check_motion`]).
type Stretch<'a> = dyn Fn(f64, f64) -> (ToolLine, GapQuery) + 'a;

/// A move the move check failed: the answer, the grown tool's line there
/// and its profile.
type Failed<'p> = (crate::gap::ToolGap, ToolLine, &'p RevolvedProfile);

/// [`check_motion_until`] with no cancel, for the unit tests.
#[cfg(test)]
fn check_motion<'p>(
    surface: &dyn crate::surface::SurfaceSource,
    checks: &'p [(f64, RevolvedProfile)],
    allowed: f64,
    travel: f64,
    pose: &dyn Fn(f64) -> ToolLine,
    stretch: Option<&Stretch<'_>>,
) -> Option<Failed<'p>> {
    check_motion_until(surface, checks, allowed, travel, pose, stretch, None)
}

/// The move check over a move (decision record 0729, Q3, the method
/// the owner confirmed on 27 Nov 2026): `pose(f)` is the tool's line at the
/// fraction `f` of the move, and no tool point moves more than `travel`
/// over the whole of it. Samples are checked one pose at a time with the
/// tool grown by the furthest a point moves between a sample and the
/// midpoints to its neighbours (`checks`, coarsest first, each with its
/// growth), so every pose between lies inside the grown tool, and the
/// measure reads no shallower for a larger tool: a move whose every sample
/// passes is proven. A sample the grown tool fails is checked again with
/// finer samples and the tool grown less; at the finest a failure is the
/// move's: its answer, the grown tool's line there and its profile. `None`
/// when proven.
///
/// With the move's motion given (`stretch`), a whole stretch of samples is
/// first asked as one query (lane SE-PERF, the owner's method 2 of 27 Nov
/// 2026: a stretch of a move is bounded before it is sampled): the tool
/// grown as its samples' is, over the stretch's own motion, within no
/// pieces. The faces' own bounds, each holding at every pose of the
/// stretch, then prove the grown tool no deeper than `allowed` at every
/// pose, so at each of its samples, or leave the stretch undecided. An
/// undecided stretch is asked once more with the finest level's growth,
/// which proves the tool itself at every pose as that level's samples
/// would; still undecided, it is halved, down to one sample; and what is
/// left is sampled as before.
///
/// The move is taken in order, each failed sample checked finer before
/// the next (NFR-06), so the first place it fails ends the check.
///
/// Once `cancel` is set it asks no further gap (the coordinator's agreement
/// of 29 Nov 2026, item a): what it answers then means nothing, and the
/// caller returns [`PathError::Cancelled`].
fn check_motion_until<'p>(
    surface: &dyn crate::surface::SurfaceSource,
    checks: &'p [(f64, RevolvedProfile)],
    allowed: f64,
    travel: f64,
    pose: &dyn Fn(f64) -> ToolLine,
    stretch: Option<&Stretch<'_>>,
    cancel: Option<&CancelToken>,
) -> Option<Failed<'p>> {
    MoveCheck {
        surface,
        checks,
        allowed,
        travel,
        pose,
        stretch,
        cancel,
    }
    .span(0.0, 1.0, 0, false)
}

/// What [`check_motion`] checks a move with.
struct MoveCheck<'a, 'p> {
    surface: &'a dyn crate::surface::SurfaceSource,
    checks: &'p [(f64, RevolvedProfile)],
    allowed: f64,
    travel: f64,
    pose: &'a dyn Fn(f64) -> ToolLine,
    stretch: Option<&'a Stretch<'a>>,
    /// Once set, no further gap is asked.
    cancel: Option<&'a CancelToken>,
}

impl<'p> MoveCheck<'_, 'p> {
    /// Checks the move from the fraction `f0` to `f1` with the grown tool
    /// of `level`: the first failure at the finest level, or `None` when
    /// it is proven. `asked` says the whole of it was already asked as a
    /// stretch with the finest growth, and left undecided.
    fn span(&self, f0: f64, f1: f64, level: usize, asked: bool) -> Option<Failed<'p>> {
        let (grow, profile) = self.checks.get(level)?;
        let n = ((f1 - f0) * self.travel / (2.0 * grow)).ceil().max(1.0);
        let count = n.min(f64::from(u32::MAX)) as u32;
        let step = (f1 - f0) / f64::from(count);
        let motion = self.stretch.filter(|_| count <= STRETCH_MOST);
        // Runs of samples, the first on top: a run the bounds prove whole
        // needs no sample; one they leave undecided is halved.
        let mut runs = vec![(0_u32, count)];
        while let Some((lo, hi)) = runs.pop() {
            let (a, b) = (f0 + step * f64::from(lo), f0 + step * f64::from(hi));
            if let Some(motion) = motion {
                let whole = (lo, hi) == (0, count);
                // Where the tool cuts deeper than this level's growth
                // leaves room for, no stretch at this level is proven,
                // however short: the run is asked with the finest growth
                // too, which proves the tool itself at every pose of it,
                // as the finest samples would, and is enough whatever the
                // levels between would say. The run is proven when either
                // answer proves it. The finest is asked first, as it
                // proves most of the runs either proves (the review of 29
                // Nov 2026, lane A finding 6; the plan's step 1): the two
                // are pure, so the order changes no answer.
                let finest = self.checks.len() - 1;
                if level < finest && !(asked && whole) && self.bounded(motion, finest, a, b) {
                    continue;
                }
                if hi - lo >= STRETCH_MIN && self.bounded(motion, level, a, b) {
                    continue;
                }
                if hi - lo >= STRETCH_MIN {
                    let mid = lo + (hi - lo) / 2;
                    runs.push((mid, hi));
                    runs.push((lo, mid));
                    continue;
                }
            }
            for k in lo..hi {
                let (s0, s1) = (f0 + step * f64::from(k), f0 + step * f64::from(k + 1));
                // A sample that is checked again finer when it fails is
                // given few pieces: cut short it is unproven, and the finer
                // check settles it. The last check has the search's whole
                // cap.
                let last = level + 1 == self.checks.len();
                let pieces = (!last).then_some(SAMPLE_PIECES);
                let Some((g, line)) = self.sample(level, 0.5 * (s0 + s1), pieces) else {
                    continue;
                };
                if proven(&g, self.allowed) {
                    continue;
                }
                if last {
                    return Some((g, line, profile));
                }
                // With its motion known, the sample's part of the move was
                // asked as a stretch with the finest growth above.
                if let Some(failed) = self.span(s0, s1, level + 1, motion.is_some()) {
                    return Some(failed);
                }
            }
        }
        None
    }

    /// The sample of `level` at the fraction `f` of the move: the answer
    /// for the grown tool there and its line, splitting at most `pieces`
    /// pieces when given; `None` when nothing is within the layer.
    fn sample(
        &self,
        level: usize,
        f: f64,
        pieces: Option<usize>,
    ) -> Option<(crate::gap::ToolGap, ToolLine)> {
        if self.cancelled() {
            return None;
        }
        let (grow, profile) = self.checks.get(level)?;
        let line = grown(&(self.pose)(f), *grow);
        let query = move_query(Vec3::ZERO, self.allowed);
        let query = pieces.map_or(query, |p| query.within_pieces(p));
        self.surface
            .tool_gap(profile, &line, &query)
            .map(|g| (g, line))
    }

    /// Whether the stretch of the move from the fraction `a` to `b` is
    /// proven whole by the faces' own bounds, for the tool grown as
    /// `level`'s samples are: no deeper than allowed at every pose of it.
    fn bounded(&self, motion: &Stretch<'_>, level: usize, a: f64, b: f64) -> bool {
        if self.cancelled() {
            return true;
        }
        let Some((grow, profile)) = self.checks.get(level) else {
            return false;
        };
        let (line, query) = motion(a, b);
        self.surface
            .tool_gap(profile, &grown(&line, *grow), &query.within_pieces(0))
            .is_none_or(|g| proven(&g, self.allowed))
    }

    fn cancelled(&self) -> bool {
        self.cancel.is_some_and(CancelToken::is_cancelled)
    }
}

/// The line of the tool grown by `grow` on `line`: its tip is `grow` below
/// the tool's.
fn grown(line: &ToolLine, grow: f64) -> ToolLine {
    ToolLine {
        origin: line.origin + line.axis.get() * (-grow),
        axis: line.axis,
    }
}

/// The most pieces the search splits for a sample of the move check that
/// is checked again finer when it fails (lane SE-PERF). On the public
/// crankshaft and the lobed reference part no sample that was proven took
/// more than 128, and on the public blisk none more than 1,024; a sample
/// the grown tool leaves exactly at the tolerance (the ball over the edge
/// of the crankshaft's end face) ran to the search's own cap, 17 s each,
/// to the same answer: unproven.
const SAMPLE_PIECES: usize = 4096;

/// The fewest samples a stretch of a move stands for when it is bounded
/// whole in their place ([`check_motion`]).
const STRETCH_MIN: u32 = 2;

/// The most samples of one move whose stretches are bounded whole: a move
/// with more is sampled alone.
const STRETCH_MOST: u32 = 1 << 20;

/// The move check's question for the tool swept along `sweep`: counted to
/// the layer below each face, and answered once the move is proven no
/// deeper than `allowed` (decision record 0729, Q3 and Terms).
fn move_query(sweep: Vec3, allowed: f64) -> GapQuery {
    GapQuery::swept(sweep, LAYER * allowed).accept_above(-allowed)
}

/// How deep inside the part the tool point of `g`'s found value is: the
/// point `g.upper` from the face point `g.at` along the normal of the face
/// it was measured on, which the answer carries (issue #1206: at a mesh's
/// edge the normal `project` gives there is a mean of the faces meeting
/// there, and the point rebuilt along it can be off the tool), measured by
/// its own distance to the nearest surface point, which must face it from
/// outside. `None` when the point is not inside, the answer has no real
/// value, or `surface` does not say (decision record 0729; the project
/// owner's answer of 29 Nov 2026).
fn depth_inside(
    surface: &dyn crate::surface::SurfaceSource,
    g: &crate::gap::ToolGap,
) -> Option<f64> {
    let point = g.at + g.normal?.get() * g.upper;
    let near = surface.project(point)?;
    let off = point - near.point;
    (off.dot(near.normal.get()) < 0.0).then(|| off.length())
}

/// Whether the answer proves the move cuts no deeper than `allowed`.
fn proven(g: &crate::gap::ToolGap, allowed: f64) -> bool {
    g.lower >= -allowed
}

/// The most a tool point may move between a sample of the move check and
/// the midpoints to its neighbours, as a share of the allowance: each sample
/// is checked with the tool grown by that much (decision record
/// 0729, Q3), reading at most that much deeper than the tool. Half
/// the tolerance for the first spacing, the project owner's answer of 27 Nov
/// 2026; a sample that fails is checked again finer ([`CHECK_LEVELS`]).
const CHECK_GROWTH: f64 = 0.5;

/// How many times a sample the grown tool fails is checked again, with
/// finer samples and the tool grown a quarter as much.
const CHECK_LEVELS: usize = 4;

/// How many times one move may be split because its proof failed, over all
/// its halvings: a move that still cannot be proven after that is left out
/// and marked, so a region the check cannot prove costs a bounded number
/// of queries instead of doubling at every level.
const GOUGE_SPLITS: u32 = 32;

/// Most drive samples one run may make (NFR-07).
const MAX_SAMPLES: f64 = 5.0e6;

/// Largest lead and largest tilt, degrees: their sum stays well short of a
/// right angle, so the tool never faces away from the surface.
const MAX_LEAD: f64 = 30.0;
const MAX_TILT: f64 = 30.0;

/// The largest lean from the normal on hidden surfaces, degrees: the tool's
/// side (OP-20; decision record 0368).
const MAX_HIDDEN_LEAN: f64 = 90.0;

/// Simultaneous 4-axis finishing (OP-05, OP-06).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SimultaneousFinishing;

fn degrees_spec(
    name: &str,
    label: &str,
    description: &str,
    min: Option<f64>,
    max: Option<f64>,
    default: f64,
) -> ParameterSpec {
    ParameterSpec {
        name: name.to_owned(),
        label: label.to_owned(),
        description: description.to_owned(),
        kind: ParameterKind::Number {
            unit: Unit::Degrees,
            min,
            min_exclusive: false,
            max,
            default: Some(default),
        },
    }
}

/// `schema` with the Thorough gouge check right after Exact STEP surface
/// contact, its sibling, and the contact's description saying how the two
/// differ (decision record 0729; agreed by the coordinator on 29 Nov
/// 2026): the contact sets where the tool rests, the check how the moves
/// between rests are checked. Last when there is no contact setting.
fn with_thorough_check(mut schema: ParameterSchema) -> ParameterSchema {
    let contact = schema
        .parameters
        .iter()
        .position(|p| p.name == crate::contact::parameter::EXACT_CONTACT);
    if let Some(spec) = contact.and_then(|i| schema.parameters.get_mut(i)) {
        spec.description.push_str(
            " The Thorough gouge check says how the moves between those places are checked.",
        );
    }
    let at = contact.map_or(schema.parameters.len(), |i| i + 1);
    schema.parameters.insert(at, thorough_check_spec());
    schema
}

/// The Thorough gouge check, an Advanced setting. The schema's default is off,
/// so an operation saved without it keeps its program (decision record 0729);
/// a new operation is written with it on (decision record 0752).
fn thorough_check_spec() -> ParameterSpec {
    ParameterSpec {
        name: parameter::THOROUGH_CHECK.to_owned(),
        label: "Thorough gouge check".to_owned(),
        description: "Checks every move against the part along its whole length, for the whole \
                      cutting part; a wider shank is checked at the tested points. It checks \
                      to within the tolerance measured into the part along each face's \
                      normal, and leaves out and lists the places that could not be shown to \
                      stay within it. Beside a sharp edge, the tool can come a little nearer \
                      than the tolerance measured another way. A new operation has it on; an \
                      operation saved before it existed keeps it off, and its program does not \
                      change. Generation takes longer than without the check: on test parts, \
                      1.2 times with a ball end and 1.1 to 1.8 times with a flat end; no \
                      other tool was measured. Exact \
                      STEP surface contact says where the tool rests; this check says how the \
                      moves between rests are checked. With it on, on a STEP part, a tool that \
                      Exact STEP surface contact does not place rests within a third of the \
                      tolerance of the exact faces, on the surface this check measures, unless \
                      the operation has a selection set. Off, \
                      each move is checked at points along it, and nothing between them, so a \
                      sharp tip or edge between those points can be cut into. Either \
                      way, check the toolpath and the simulation before running the program."
            .to_owned(),
        kind: ParameterKind::Flag { default: false },
    }
}

fn choice(name: &str, label: &str, description: &str, options: &[&str]) -> ParameterSpec {
    ParameterSpec {
        name: name.to_owned(),
        label: label.to_owned(),
        description: description.to_owned(),
        kind: ParameterKind::Choice {
            options: options.iter().map(|o| (*o).to_owned()).collect(),
            default: options.first().map(|o| (*o).to_owned()).unwrap_or_default(),
        },
    }
}

impl Strategy for SimultaneousFinishing {
    /// Exact contacts on a STEP part for a ball-end tool, on by default:
    /// measured within the limits of OI-835 (decision 0277).
    fn exact_contact(&self) -> Option<crate::contact::ExactContact> {
        Some(crate::contact::ExactContact::Ball)
    }

    /// With the Thorough gouge check on, the refinement target its tool gap
    /// queries use: a quarter of their limit (OI-2307). A flat end or bull
    /// nose then rests on the surface its moves are checked against
    /// (decision record 0729, Q-O2 and Q-PLACE; the project owner's
    /// answers of 29 Nov 2026). With the check off, only when
    /// [`PLACE_ON_CHECKED_SURFACE_ALWAYS`] is set.
    fn refined_placement(
        &self,
        values: &std::collections::BTreeMap<String, crate::params::ParameterValue>,
    ) -> Option<f64> {
        // The two settings alone, each its stored value or the schema's
        // default: the operation's other values are checked when it is
        // generated.
        use crate::params::{ParameterKind, ParameterValue};
        let schema = self.schema();
        let thorough = match values.get(parameter::THOROUGH_CHECK) {
            Some(ParameterValue::Flag(on)) => *on,
            _ => matches!(
                schema.get(parameter::THOROUGH_CHECK).map(|p| &p.kind),
                Some(ParameterKind::Flag { default: true })
            ),
        };
        if !thorough && !PLACE_ON_CHECKED_SURFACE_ALWAYS {
            return None;
        }
        let tolerance = match values.get(names::TOLERANCE) {
            Some(ParameterValue::Number(v)) => *v,
            #[allow(clippy::cast_precision_loss)]
            Some(ParameterValue::Integer(i)) => *i as f64,
            _ => match schema.get(names::TOLERANCE).map(|p| &p.kind) {
                Some(ParameterKind::Number { default, .. }) => (*default)?,
                _ => return None,
            },
        };
        (tolerance.is_finite() && tolerance > 0.0).then(|| placement_target(tolerance))
    }

    fn name(&self) -> &str {
        NAME
    }

    fn label(&self) -> &str {
        "Simultaneous 4-axis finishing"
    }

    fn description(&self) -> &str {
        "Moves the tool while turning the part to approach the surface from different directions. Use it for curved shapes that need the cutting angle to change along a pass. Four-axis motion cannot follow every surface direction; check the resulting path and simulation."
    }

    fn schema(&self) -> ParameterSchema {
        with_thorough_check(crate::contact::with_switch(
            crate::contact::ExactContact::Ball,
            {
                let mut step = degrees_spec(
                    parameter::MAX_ANGLE_STEP,
                    "Largest angle step",
                    "The most the path turns round the axis between two seeded points; points are \
             added where the surface needs them.",
                    Some(0.0),
                    Some(90.0),
                    5.0,
                );
                if let ParameterKind::Number { min_exclusive, .. } = &mut step.kind {
                    *min_exclusive = true;
                }
                ParameterSchema::with_common(
            vec![
            choice(
                parameter::PATTERN,
                "Pattern",
                "Spiral: one helix round the axis, the stepover apart per turn. Axial: passes \
                 along the axis, the stepover apart at the part's largest radius.",
                &["spiral", "axial"],
            ),
            choice(
                parameter::ROTATION,
                "Rotation",
                "Which way A turns as X increases along a spiral.",
                &["positive", "negative"],
            ),
            degrees_spec(
                parameter::START_ANGLE,
                "Start angle",
                "A at the start of the path, where the tool would face a round part.",
                None,
                None,
                0.0,
            ),
            step,
            degrees_spec(
                parameter::LEAD_ANGLE,
                "Lead angle",
                "Leans the tool from the surface normal towards the way the path travels round \
                 the axis, for example to keep a ball's centre, where it barely cuts, off the \
                 surface. A can only lean the tool round the axis, so this applies to the spiral \
                 pattern; axial passes travel along the axis and need 0. Gouging is still \
                 checked at any lean.",
                Some(-MAX_LEAD),
                Some(MAX_LEAD),
                0.0,
            ),
            degrees_spec(
                parameter::MAX_TILT,
                "Largest tilt",
                "How far the tool may lean away from the normal (plus the lead) so that A turns \
                 smoothly with fewer reversals. 0 follows the normal exactly; a larger value \
                 gives smoother A but cuts with more of the tool's side, which changes the finish \
                 for flat, bull-nose and V tools. The slope along the axis cannot be followed by \
                 any A and is reported separately.",
                Some(0.0),
                Some(MAX_TILT),
                10.0,
            ),
            degrees_spec(
                parameter::MAX_HIDDEN_LEAN,
                "Largest lean on hidden surfaces",
                "Surfaces a straight approach from outside cannot see, such as the walls of a \
                 slot or the side of a part facing another, are finished with passes of their \
                 own. Where the tool is placed to reach such a surface, every \
                 0.2 mm along each pass, it aims at the surface normal plus the lead and leans \
                 from that as little as the part lets it reach, never more than this angle from \
                 the normal itself: 90 lets it cut a wall with its side, 0 keeps it on the normal \
                 there and also holds back the lead. Between those places the tool axis turns \
                 evenly. Anything needing more is left uncut and listed in a warning.",
                Some(0.0),
                Some(MAX_HIDDEN_LEAN),
                90.0,
            ),
            ParameterSpec {
                name: parameter::SCALLOP.to_owned(),
                label: "Allowed excess".to_owned(),
                description: String::new(),
                kind: ParameterKind::Number {
                    unit: Unit::Millimetres,
                    min: Some(0.0),
                    min_exclusive: false,
                    max: None,
                    default: Some(adaptive::DEFAULT_ALLOWED_EXCESS),
                },
            },
            crate::helical::pass_shape_spec(
                "Spiral pattern. Spiral: one continuous spiral that moves along the part as it \
                 turns. Rings: one full turn at a time at a fixed place along the part, with a \
                 short step along the part between turns, A held still while it steps.",
            ),
        ]
        .into_iter()
        .chain(crate::helical::ring_step_specs())
        .chain(adaptive::specs())
        .chain(std::iter::once(crate::order::spec()))
        .chain(std::iter::once(crate::axial::link_height_spec()))
        .chain(crate::load_relief::specs())
        .collect())
            },
        ))
    }

    fn schema_for(
        &self,
        values: &std::collections::BTreeMap<String, crate::params::ParameterValue>,
    ) -> ParameterSchema {
        // Adaptive spacing applies to the axial pattern only, and the
        // height is used only with it on (decision record 0239 item 2).
        let axial = matches!(
            values.get(parameter::PATTERN),
            Some(crate::params::ParameterValue::Text(p)) if p == "axial"
        );
        let mut schema = adaptive::schema_for(self.schema(), values, parameter::SCALLOP);
        if !axial || !adaptive::is_on(values) {
            schema.parameters.retain(|p| p.name != parameter::SCALLOP);
        }
        if !axial {
            schema.parameters.retain(|p| {
                p.name != adaptive::parameter::ADAPTIVE_SPACING
                    && p.name != adaptive::parameter::MIN_SPACING
            });
        } else {
            // Only the spiral pattern cuts a spiral (decision record 0497).
            schema
                .parameters
                .retain(|p| p.name != parameter::PASS_SHAPE);
        }
        crate::load_relief::schema_for(crate::helical::ring_step_schema_for(schema, values), values)
    }

    fn honours_region(&self) -> bool {
        true
    }

    fn passes(
        &self,
        input: &StrategyInput<'_>,
        parameters: &Parameters,
        context: &JobContext<'_>,
    ) -> Result<Vec<Pass>> {
        run(input, None, parameters, context).map(|o| o.passes)
    }

    fn passes_in_region(
        &self,
        input: &StrategyInput<'_>,
        region: &RegionConstraint<'_>,
        parameters: &Parameters,
        context: &JobContext<'_>,
    ) -> Result<Vec<Pass>> {
        run(input, Some(region), parameters, context).map(|o| o.passes)
    }

    fn passes_with_notes(
        &self,
        input: &StrategyInput<'_>,
        region: Option<&RegionConstraint<'_>>,
        parameters: &Parameters,
        context: &JobContext<'_>,
    ) -> Result<StrategyOutput> {
        run(input, region, parameters, context)
    }
}

/// A straight track on the surface in (x, polar angle) coordinates, run
/// from `t = 0` to `t = 1`.
#[derive(Debug, Clone, Copy)]
struct Track {
    x0: f64,
    x1: f64,
    /// Polar angles of the drive point, degrees, from +Y towards +Z.
    th0: f64,
    th1: f64,
    /// Seeded tool positions along the track.
    seeds: usize,
    /// Drive samples for the A smoothing.
    samples: usize,
    /// The zone of [`Plan::zones`] the track lies in, whose centre its drive
    /// rays aim at (OP-26).
    zone: usize,
    /// The contour of [`Plan::contours`] the track follows instead, on a
    /// surface hidden from the drive's rays (OP-20).
    contour: Option<usize>,
}

impl Track {
    fn at(&self, t: f64) -> (f64, f64) {
        (
            self.x0 + (self.x1 - self.x0) * t,
            self.th0 + (self.th1 - self.th0) * t,
        )
    }

    /// +1 or -1 as the track turns round the axis, 0 when it does not.
    fn travel(&self) -> f64 {
        let d = self.th1 - self.th0;
        if d.abs() < 1e-12 { 0.0 } else { d.signum() }
    }
}

/// A drive point: where the tool should touch, and the normal there.
#[derive(Debug, Clone, Copy)]
struct Drive {
    point: Point3,
    normal: UnitVec3,
    /// Polar angle of the normal's part perpendicular to X, degrees.
    phi: f64,
    /// Whether the answer came from an exact face.
    exact: bool,
    /// Whether the ball touches the part at two surfaces (the notch where a
    /// pin meets a face across the axis): which of them is nearest changes
    /// with the least move, so the normal's angle is no guide (issue #1311).
    ambiguous: bool,
    /// The continuous seed's first drop, along the drive's ray, where it
    /// has been made (a round tip): `Some(None)` where it found nothing, so
    /// the seed does not drop on the same line again (OI-2286).
    first: Option<Option<Contact>>,
}

/// The tool axis angle along a track: the taut string through the band, as
/// a piecewise linear function of `t` on each run of samples.
#[derive(Debug, Clone, Default)]
struct AxisPlan {
    /// Runs of `(t, phi)` vertices, in `t` order.
    runs: Vec<Vec<(f64, f64)>>,
}

impl AxisPlan {
    fn phi_at(&self, t: f64) -> Option<f64> {
        for run in &self.runs {
            let (Some(first), Some(last)) = (run.first(), run.last()) else {
                continue;
            };
            if t < first.0 - 1e-12 || t > last.0 + 1e-12 {
                continue;
            }
            let i = run.partition_point(|v| v.0 < t);
            let hi = run.get(i).copied().unwrap_or(*last);
            let lo = i
                .checked_sub(1)
                .and_then(|k| run.get(k))
                .copied()
                .unwrap_or(hi);
            if hi.0 - lo.0 <= f64::MIN_POSITIVE {
                return Some(hi.1);
            }
            let s = (t - lo.0) / (hi.0 - lo.0);
            return Some(lo.1 + s * (hi.1 - lo.1));
        }
        None
    }
}

/// A seeded or added tool position.
#[derive(Debug, Clone, Copy)]
struct Node {
    t: f64,
    a: Degrees,
    /// The drop with the (grown) tool.
    contact: Contact,
    /// The surface normal at the drive point.
    normal: UnitVec3,
    /// The normal's in-plane angle and the tool axis angle, degrees.
    phi_n: f64,
    phi: f64,
    /// Whether the surface slopes so far along the axis that the normal's
    /// angle across it is no guide to the tool's (`steep`); the tilt note
    /// leaves such a pose out, the note on the slope reports it.
    free: bool,
    /// A tool raised at the middle of a straight move (decision record 0363
    /// item 2), whose axis is the move's, not one chosen for a normal.
    raised: bool,
}

struct Plan<'a> {
    input: &'a StrategyInput<'a>,
    region: Option<&'a RegionConstraint<'a>>,
    constrained: bool,
    drop_profile: &'a RevolvedProfile,
    convex: bool,
    /// The tool's cutting radius, mm. A move whose tip travels further over
    /// the part is tested at a pose every quarter of it, so that a thin wall
    /// between the middle and quarter points still meets the tool at one of
    /// them; the first move that jumps further after the last halving goes
    /// through the raised tool (decision record 0363 item 2).
    reach: f64,
    /// Whether the tool has a flat bottom, whose normal is the axis over a
    /// width (a flat end or bull-nose), seeded by [`FLAT_BLEND`] on a hidden
    /// surface.
    flat_bottom: bool,
    leave: f64,
    tolerance: f64,
    chord: f64,
    /// The deepest a kept move may cut into the surface the source answers
    /// on: the tolerance less the source's stated accuracy (decision record
    /// 0729, Q2 and Q3).
    allowed: f64,
    /// Whether the Thorough gouge check is on ([`parameter::THOROUGH_CHECK`]):
    /// every kept move proven within the tolerance for the whole cutting
    /// part.
    /// Off, each move is tested at its middle and quarter points, and along
    /// a long move, as before it (decision record 0729).
    thorough: bool,
    /// The tool grown for the move check's samples, each with how much,
    /// coarsest first ([`CHECK_LEVELS`]); none with the check off.
    checks: &'a [(f64, RevolvedProfile)],
    /// The proof of a move by separation from the part's slabs (decision
    /// record 0752), which settles most moves before the sampled check; none
    /// with the check off.
    proof: Option<&'a crate::move_proof::MoveProof>,
    /// The job's cancel, which the Thorough gouge check looks at before each
    /// gap it asks: one pass can take long with it on.
    cancel: &'a CancelToken,
    /// Radius from which drive rays start.
    outside: f64,
    /// The X zones and the centres their drive rays aim at (OP-26).
    zones: &'a [section::Zone],
    sense: f64,
    /// The tool with its shank where wider than the cutting part, which the
    /// passes on hidden surfaces keep clear of the part (OP-20).
    body: Option<&'a RevolvedProfile>,
    /// The passes along surfaces hidden from the drive (OP-20).
    contours: Vec<hidden::Contour>,
}

/// What a run found worth telling the user.
#[derive(Debug, Clone, Default)]
struct Findings {
    slope: f64,
    slope_at: Option<Point3>,
    tilt: f64,
    /// The most material any kept move leaves beyond the tolerance, mm.
    under: f64,
    mesh: bool,
    /// The largest lean from the normal on a hidden surface, degrees, and
    /// where (OP-20).
    lean: f64,
    lean_at: Option<(f64, f64)>,
    /// Where a pass broke because the shank would meet the part.
    shank_breaks: Vec<Clash>,
    /// Where a move was left out because it would gouge the surface.
    gouges: Vec<Gouge>,
}

/// A place where the pass broke because the shank would meet the part: as
/// it is told, and the surface point the pass was to cut there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Clash {
    at: crate::assemble::ShankBreak,
    point: Point3,
}

/// A move left out because following the surface there would gouge it
/// (decision record 0729, Q4).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Gouge {
    /// The two ends' contact points and the deepest surface point found.
    points: [Point3; 3],
    /// A at the two ends, degrees.
    a: (f64, f64),
    /// About how deep the move would have cut, mm.
    depth: f64,
    /// The tool's diameter, for the area left.
    width: f64,
    /// When the move failed only beside a wall thinner than the layer: the
    /// wall's thickness there and its exact face, if it has one.
    thin: Option<(f64, Option<u32>)>,
    /// Whether a surface point that deep was found (see
    /// [`UnreachedReason::WouldGouge`]).
    found: bool,
    /// Whether the tool was checked as its convex hull.
    hull: bool,
}

/// What the Thorough gouge check found on a move it could not prove: about
/// how deep it cuts, the deepest point found on the part if any, the wall
/// it is beside when that wall is thinner than the layer (its thickness and
/// exact face), and whether a cut that deep was found.
type Proof = (f64, Option<Point3>, Option<(f64, Option<u32>)>, bool);

/// The deepest surface point a failed check found on the part, if it found
/// one: a gap with a real value (a finite upper bound) is at a point of a
/// face; one without may be at the tool's tip, which is not on the part, or
/// at the face point under a value found whose upper bound is unbounded
/// ([`crate::gap::ToolGap::at`] says both), so the infinite upper bound is
/// taken for no witness and the point is not used.
fn surface_witness(g: &crate::gap::ToolGap) -> Option<Point3> {
    g.upper.is_finite().then_some(g.at)
}

/// The points an area left uncut marks: the two ends' contacts and the
/// deepest surface point found, or the first end again when none was found.
fn area_points(a: Point3, b: Point3, deepest: Option<Point3>) -> [Point3; 3] {
    [a, b, deepest.unwrap_or(a)]
}

/// The points a move is refined into, and the most material it leaves.
#[derive(Default)]
struct Refined {
    points: Vec<Option<Node>>,
    under: f64,
    /// Where the pass broke because the shank would meet the part.
    breaks: Vec<Clash>,
    /// Where a move was left out because it would gouge the surface.
    gouges: Vec<Gouge>,
    /// How many more times the move being refined may be split because its
    /// proof failed ([`GOUGE_SPLITS`]).
    gouge_splits: u32,
}

fn run(
    input: &StrategyInput<'_>,
    region: Option<&RegionConstraint<'_>>,
    parameters: &Parameters,
    context: &JobContext<'_>,
) -> Result<StrategyOutput> {
    let stepover = parameters.number(names::STEPOVER)?;
    let tolerance = parameters.number(names::TOLERANCE)?;
    let leave = parameters.number(names::STOCK_TO_LEAVE)?;
    let pattern = parameters.text(parameter::PATTERN)?;
    let rotation = if parameters.text(parameter::ROTATION)? == "negative" {
        -1.0
    } else {
        1.0
    };
    let start = parameters.number(parameter::START_ANGLE)?;
    let mut step = parameters.number(parameter::MAX_ANGLE_STEP)?;
    let lead = parameters.number(parameter::LEAD_ANGLE)?;
    let max_tilt = parameters.number(parameter::MAX_TILT)?;
    let max_lean = parameters.number(parameter::MAX_HIDDEN_LEAN)?;
    let thorough = parameters.flag(parameter::THOROUGH_CHECK)?;
    // Adaptive spacing of the axial pattern (decision record 0239).
    let adaptive = if pattern == "axial" {
        adaptive::Settings::read(parameters, parameter::SCALLOP)?
    } else {
        None
    };

    let bounds = input.surface.bounds();
    let (x0, x1) = outside_held(bounds.min.x, bounds.max.x, input.keep_out);
    let length = x1 - x0;
    if length.is_nan() || length <= 0.0 {
        return Err(PathError::refused(
            crate::topic::SIMULTANEOUS_FINISHING,
            "the part has no length along the rotary axis to finish".to_owned(),
        ));
    }
    let radius = [bounds.min.y, bounds.max.y, bounds.min.z, bounds.max.z]
        .into_iter()
        .fold(0.0_f64, |r, v| r.max(v.abs()));
    if !(radius.is_finite() && radius > 0.0) {
        return Err(PathError::refused(
            crate::topic::SIMULTANEOUS_FINISHING,
            "the part has no extent round the rotary axis to finish".to_owned(),
        ));
    }
    let sense = input.rotary.sense.sign();
    // The polar angle a round part faces at A = start (A = sense (90 - phi)).
    let th_start = 90.0 - sense * start;
    // A region constraint is seen only where the tool is dropped, so with
    // one the seeded points are no further apart than helical finishing's
    // `CONSTRAINED_SPACING` of path (OI-138).
    let constrained = region.is_some_and(|r| !r.is_empty());
    let mut axial_seed = AXIAL_SEED;
    if constrained {
        step = step.min((CONSTRAINED_SPACING / radius).to_degrees());
        axial_seed = axial_seed.min(CONSTRAINED_SPACING);
    }

    // Each face's turn: X, A at its start and the way A turns.
    let mut face_turns: Vec<(f64, f64, f64)> = Vec::new();
    // Whether each face rises with X, to place the face a tool radius from
    // its turn for the note on inside corners (decision record 0410).
    let mut face_up: Vec<bool> = Vec::new();
    let mut held: Vec<f64> = Vec::new();
    // In rings (decision record 0497), each face across the axis is one of
    // the rings: its X and whether it rises with X.
    let rings = pattern != "axial" && crate::helical::in_rings(parameters);
    let mut ring_faces: Vec<(f64, bool)> = Vec::new();
    let tracks: Vec<Track> = match pattern {
        "axial" => {
            if lead != 0.0 {
                return Err(PathError::parameter(
                    parameter::LEAD_ANGLE,
                    "axial passes travel along the rotary axis, where A cannot lean the tool; \
                     set the lead angle to 0 or use the spiral pattern",
                ));
            }
            let stations = (TURN * radius.to_radians() / stepover).ceil().max(1.0);
            if stations * (length / SAMPLE_LENGTH) > MAX_SAMPLES {
                return Err(too_many(
                    stepover,
                    length,
                    stations * length / SAMPLE_LENGTH,
                ));
            }
            let samples = (length / SAMPLE_LENGTH).ceil().max(1.0) as usize;
            let seeds = (length / axial_seed).ceil().max(1.0) as usize;
            (0..stations as usize)
                .map(|k| {
                    let th = th_start - TURN * k as f64 / stations;
                    // With adaptive spacing every pass is fitted forwards
                    // and the order is set once the passes are added.
                    let (a, b) = if k % 2 == 0 || adaptive.is_some() {
                        (x0, x1)
                    } else {
                        (x1, x0)
                    };
                    Track {
                        x0: a,
                        x1: b,
                        th0: th,
                        th1: th,
                        seeds,
                        samples,
                        zone: 0,
                        contour: None,
                    }
                })
                .collect()
        }
        _ => {
            let total = TURN * length / stepover;
            let samples = (total / SAMPLE_ANGLE)
                .max(length / SAMPLE_LENGTH)
                .ceil()
                .max(1.0);
            if samples > MAX_SAMPLES {
                return Err(too_many(stepover, length, samples));
            }
            let seeds = (total / step).ceil().max(1.0) as usize;
            // A turns `rotation` ways as X increases; the drive angle the other
            // way by the sense (A = sense (90 - phi)).
            let spiral = Track {
                x0,
                x1,
                th0: th_start,
                th1: th_start - sense * rotation * total,
                seeds,
                samples: samples as usize,
                zone: 0,
                contour: None,
            };
            // A whole turn at each face across the axis, where the tool's
            // side touches it (decision record 0297), cut after the spiral
            // as its own pass, so the spiral and its smoothed A are as
            // before.
            let grown = cutter::grow_profile(input.tool, leave)?;
            // The faces are searched over the part's whole range, as for the
            // other helix strategies: a face beside a held band is found and
            // noted there, while the tracks stay outside the band (decision
            // record 0363 item 1).
            let found = faces::turns_to_the_ends(
                input,
                &grown,
                (bounds.min.x, bounds.max.x),
                tolerance,
                context,
            )?;
            held = found.held;
            let span = spiral.th1 - spiral.th0;
            if rings {
                // The rings are cut below, in X order with the faces' rings
                // among them, in place of the spiral and its face turns.
                ring_faces = found.turns.iter().map(|t| (t.x, t.up)).collect();
                Vec::new()
            } else {
                face_turns = found
                    .turns
                    .iter()
                    .map(|t| {
                        let th = spiral.th0 + span * (t.x - x0) / length;
                        (t.x, sense * (90.0 - th), rotation)
                    })
                    .collect();
                face_up = found.turns.iter().map(|t| t.up).collect();
                vec![spiral]
            }
        }
    };

    // Where the section does not surround the axis, the drive rays aim at
    // its own centre (OP-26; decision record 0363 item 3). A part whose
    // every section surrounds the axis has one zone and is driven as before.
    let zones = section::zones(input.surface, x0, x1, radius, tolerance);
    let tracks: Vec<Track> = if zones.len() > 1 || zones.iter().any(|z| z.centres.is_some()) {
        tracks.iter().flat_map(|t| split(t, &zones)).collect()
    } else {
        tracks
    };

    let grown = cutter::grow_profile(input.tool, leave)?;
    let body = hidden::body(&grown, input.shank, leave);
    // The move check's grown tools: a tenth of the allowance, then each a
    // quarter of the last (decision record 0729, Q3).
    // A tool whose profile is not convex is checked as its convex hull,
    // which holds it (the project owner's answer of 27 Nov 2026, "Concave
    // Q1 B", relayed): the grown tools are grown from that.
    // Only with the Thorough gouge check on (decision record 0729;
    // the project owner's answer of 29 Nov 2026).
    let checks = if thorough {
        let cover = cutter::convex_cover(&grown).ok_or_else(|| {
            PathError::refused(
                crate::topic::SIMULTANEOUS_FINISHING,
                "the Thorough gouge check cannot check this tool's moves: its profile has no \
                 convex cover to check them with. Turn the check off or choose another tool"
                    .to_owned(),
            )
        })?;
        (0..CHECK_LEVELS)
            .map(|l| {
                let d = CHECK_GROWTH * tolerance / 4_f64.powi(l as i32);
                cutter::grow_profile(&cover, d).map(|p| (d, p))
            })
            .collect::<Result<Vec<_>>>()?
    } else {
        Vec::new()
    };
    // The move proof's slabs, built once from the triangles the gap queries
    // answer on (decision record 0752).
    let proof = if thorough {
        let cover = cutter::convex_cover(&grown).ok_or_else(|| {
            PathError::refused(
                crate::topic::SIMULTANEOUS_FINISHING,
                "the Thorough gouge check cannot check this tool's moves: its profile has no \
                 convex cover to check them with. Turn the check off or choose another tool"
                    .to_owned(),
            )
        })?;
        let layer = LAYER * tolerance;
        // A source with no triangles to give is checked by the sampled
        // check alone.
        input.surface.gap_triangles(layer).map(|triangles| {
            crate::move_proof::MoveProof::new(&triangles, &cover, tolerance, layer)
        })
    } else {
        None
    };
    let mut plan = Plan {
        input,
        region,
        constrained,
        drop_profile: &grown,
        convex: grown.is_convex(),
        reach: input.tool.cutting_radius(),
        // Just off straight down, a round bottom's point is still at the
        // tip, a flat bottom's at its edge.
        flat_bottom: grown
            .point_for_normal(-std::f64::consts::FRAC_PI_2 + 1e-9)
            .is_some_and(|q| q.radius.0 > 1e-6),
        leave,
        tolerance,
        chord: CHORD_FACTOR * tolerance,
        // The gap query takes each triangle's own error against the exact
        // surface off its answer (OI-2307), so the whole tolerance is the
        // check's.
        allowed: tolerance,
        thorough,
        checks: &checks,
        proof: proof.as_ref(),
        cancel: context.cancel,
        outside: radius + 1.0,
        sense,
        zones: &zones,
        body: body.as_ref(),
        contours: Vec::new(),
    };

    let mut findings = Findings::default();
    let mut by_track = Vec::new();
    let count = tracks.len() as u64;
    for (k, track) in tracks.iter().enumerate() {
        context.check_cancelled()?;
        context.report(
            "simultaneous finishing: following the surface",
            k as u64,
            Some(count),
        );
        let axis = plan.axis_plan(track, lead, max_tilt, &mut findings);
        context.check_cancelled()?;
        by_track.push(plan.track_passes(track, &axis, lead, &mut findings, context)?);
    }
    let mut spaced = None;
    let mut passes: Vec<Pass> = match adaptive {
        Some(settings) => {
            let (passes, outcome) = adaptive_passes(
                &plan,
                &tracks,
                by_track,
                (settings, max_tilt, axial_seed, radius),
                &mut findings,
                context,
            )?;
            spaced = Some((settings, outcome));
            passes
        }
        None => by_track.into_iter().flatten().collect(),
    };
    // The faces' turns keep the tool across the rotary axis: the face's
    // normal lies along the axis, which no A can follow, and the tool's side
    // meets the face whatever the tilt would be. In a zone whose section
    // does not surround the axis the turn goes round the section's own
    // centre, as the spiral does there (OP-26), so that the tool's axis
    // stays on the section's normal on its side facing the rotary axis too,
    // where a line through the axis meets it obliquely: a flat end's bottom
    // then lies on the section and its side on the face, into the inside
    // corner between them (decision record 0410, issue #439).
    let mut turned: Vec<f64> = face_turns.iter().map(|t| t.0).collect();
    let mut corners: Vec<f64> = Vec::new();
    // Each turn, and the contours of each hidden area, is a group cut after
    // the drive's passes or beside its region (decision record 0520).
    let mut groups: Vec<Vec<Pass>> = Vec::with_capacity(face_turns.len());
    for (k, turn) in face_turns.into_iter().enumerate() {
        context.check_cancelled()?;
        // With the Thorough gouge check on, a turn round the rotary axis
        // goes the same way, in the zone that holds it, so that its moves
        // are proven as every other move is (the review of 1 Dec 2026,
        // finding M5; the owner's answer Q-FACETURN A). Off, it is helical
        // finishing's turn, as before.
        let in_zone = |z: &crate::section::Zone| turn.0 >= z.x0 && turn.0 <= z.x1;
        let tracked = zones
            .iter()
            .position(|z| z.centres.is_some() && in_zone(z))
            .or_else(|| {
                plan.thorough
                    .then(|| zones.iter().position(in_zone))
                    .flatten()
            });
        if let Some(zone) = tracked {
            let off_axis = zones.get(zone).is_some_and(|z| z.centres.is_some());
            let th0 = 90.0 - sense * turn.1;
            let track = Track {
                x0: turn.0,
                x1: turn.0,
                th0,
                th1: th0 - sense * turn.2 * TURN,
                seeds: (TURN / step).ceil().max(1.0) as usize,
                samples: (TURN / SAMPLE_ANGLE).ceil() as usize,
                zone,
                contour: None,
            };
            let axis = plan.axis_plan(&track, 0.0, max_tilt, &mut findings);
            groups.push(plan.track_passes(&track, &axis, 0.0, &mut findings, context)?);
            if off_axis && !plan.flat_bottom {
                let up = face_up.get(k).copied().unwrap_or(true);
                corners.push(faces::face_of(
                    turn.0,
                    up,
                    grown.cutting_radius(),
                    tolerance,
                ));
            }
            continue;
        }
        let passes = crate::helical::turn_passes(
            input,
            region,
            (&grown, leave, &[]),
            tolerance,
            turn,
            step,
            None,
            context,
        )?;
        // With the check on, a turn in no zone (beyond the target's ends)
        // is still helical finishing's, and each of its moves is proven
        // (the owner's answer Q-1057-F1B B).
        groups.push(if plan.thorough {
            plan.proven_turn(passes, &grown, turn.0, &mut findings.gouges)?
        } else {
            passes
        });
    }
    let mut ring_note = None;
    if rings {
        let cut = ring_passes(
            &plan,
            &RingSettings {
                range: (x0, x1),
                stepover,
                faces: &ring_faces,
                start,
                rotation,
                lead,
                max_tilt,
                step,
                axial_seed,
                leave,
                tolerance,
                blend: crate::helical::ring_blend(parameters)?,
            },
            &mut findings,
            context,
        )?;
        passes.extend(cut.passes);
        corners.extend(cut.corners);
        turned.extend(ring_faces.iter().map(|f| f.0));
        ring_note = Some(Notice::information(cut.note).about(topic::RINGS));
    }
    context.report(
        "simultaneous finishing: following the surface",
        count,
        Some(count),
    );

    // Surfaces the drive's rays do not meet first get passes of their own
    // where the tool reaches them, and the rest are reported (OP-20;
    // decision record 0368). A part with none gets nothing more.
    context.check_cancelled()?;
    // What the main passes left there, measured once something is hidden:
    // much of what no ray meets is finished by the round of the tool on them
    // (issue #1167, decision record 0773).
    let tip_limit = crate::lowest_tip::limit(parameters)?;
    let measured = std::sync::OnceLock::new();
    let left = || {
        measured.get_or_init(|| {
            let main = || passes.iter().chain(groups.iter().flatten());
            let measure = |main: &mut dyn Iterator<Item = &Pass>| {
                left_over::LeftOver::new(
                    input.rotary,
                    input.tool,
                    main,
                    input.surface,
                    (stepover, leave, tolerance),
                )
            };
            match tip_limit {
                // Limit tip depth lifts passes after they are made (OP-30).
                Some(limit) => measure(
                    &mut left_over::not_lifted(&input.rotary, main(), (limit, tolerance)).iter(),
                ),
                None => measure(&mut main()),
            }
        })
    };
    let found = {
        let _timing = context.time_stage("hidden surfaces");
        plan.hidden(
            hidden::Settings {
                stepover,
                lead,
                max_tilt,
                max_lean,
                x0,
                x1,
            },
            &|c, points| left().finished_at((c.x, c.outward()), points),
        )
    };
    plan.contours = found.contours;
    let reach = hidden_reach(&plan);
    let hidden_count = plan.contours.len() as u64;
    let mut hidden_x = (f64::INFINITY, f64::NEG_INFINITY);
    for c in &plan.contours {
        hidden_x = (hidden_x.0.min(c.x), hidden_x.1.max(c.x));
    }
    // Each contour's passes are much work and independent of the others',
    // so each is its own task (lane SE-PERF; as issue #252). What each
    // finds is taken in afterwards in the contours' order, so the result
    // is the one the contours give one after another, whatever the thread
    // count (NFR-06).
    context.report(
        "simultaneous finishing: surfaces hidden from the drive",
        0,
        Some(hidden_count),
    );
    let done = std::sync::atomic::AtomicU64::new(0);
    let indices: Vec<usize> = (0..plan.contours.len()).collect();
    type ContourCut = Result<Option<(Vec<Pass>, Findings)>>;
    let cuts: Vec<ContourCut> = parallel::map_each_in_order(&indices, |&k| {
        context.check_cancelled()?;
        let Some(c) = plan.contours.get(k) else {
            return Ok(None);
        };
        let track = Track {
            x0: c.x,
            x1: c.x,
            th0: 0.0,
            th1: 0.0,
            seeds: (c.length() / hidden::CONTOUR_SEED).ceil().max(1.0) as usize,
            samples: c.samples.len(),
            zone: 0,
            contour: Some(k),
        };
        let axis = contour_axis_plan(c);
        let mut found = Findings::default();
        let cut = plan.track_passes(&track, &axis, 0.0, &mut found, context)?;
        let finished = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        context.report(
            "simultaneous finishing: surfaces hidden from the drive",
            finished,
            Some(hidden_count),
        );
        Ok(Some((cut, found)))
    });
    // Each is cut back to what the passes before it left, and what it found
    // is kept only where they left something: a place they finished is not
    // left uncut, whether or not a pass of its own reaches it.
    let mut cuts = cuts.into_iter().collect::<Result<Vec<_>>>()?;
    let (mut made, mut cut_back, mut ridge) = (0.0, 0.0, 0.0);
    if !cuts.is_empty() {
        let _timing = context.time_stage("left over");
        let left = left();
        ridge = left.ridge;
        let kept: Vec<ContourCut> = parallel::map_each_in_order(&indices, |&k| {
            context.check_cancelled()?;
            let (Some(Some((cut, found))), Some(c)) = (cuts.get(k), plan.contours.get(k)) else {
                return Ok(None);
            };
            let on = (c.x, c.outward());
            let kept: Vec<Pass> = cut.iter().flat_map(|p| left.cut_back(on, p)).collect();
            let found = found.where_left(kept.is_empty() && !cut.is_empty(), |p, q| {
                left.finished_along(on, p, q)
            });
            Ok(Some((kept, found)))
        });
        for (cut, kept) in cuts.iter_mut().zip(kept) {
            if let (Some(cut), Some(kept)) = (cut, kept?) {
                made += cut.0.iter().map(left_over::length).sum::<f64>();
                *cut = kept;
                cut_back += cut.0.iter().map(left_over::length).sum::<f64>();
            }
        }
    }
    let turns = groups.len();
    let mut area = None;
    for (k, cut) in cuts.into_iter().enumerate() {
        let Some((cut, found)) = cut else {
            continue;
        };
        let Some(c) = plan.contours.get(k) else {
            continue;
        };
        findings.merge(&found);
        match groups.last_mut() {
            Some(group) if area == Some(c.area) => group.extend(cut),
            _ => groups.push(cut),
        }
        area = Some(c.area);
    }
    let arranged = crate::order::arrange(
        parameters.text(crate::order::PARAMETER)?,
        passes,
        groups
            .into_iter()
            .enumerate()
            .map(|(k, passes)| crate::order::Group {
                passes,
                // A lead leans the tool towards its travel (OP-20), so a
                // contour that has one keeps its direction.
                either_way: k >= turns && lead == 0.0,
            })
            .collect(),
        (
            crate::order::Rates::of(&input.max_feeds, input.clearance.radius.0),
            parameters.number(names::FEED)?,
        ),
        crate::order::Joining::asked(parameters, input, leave, region.and_then(|r| r.outside))?,
    );
    let passes = arranged.passes;

    let mut notes = Vec::new();
    notes.extend(arranged.notes);
    if let Some(at) = findings.slope_at
        && findings.slope > 0.05
    {
        notes.push(
            Notice::information(format!(
                "the surface slopes along the rotary axis, which A cannot follow: the tool axis \
                 is up to {:.1} degrees from the surface normal for that reason (at {xp1})",
                findings.slope,
                xp1 = crate::words::x(at.x)
            ))
            .about(topic::TOOL_TILT),
        );
    }
    if max_tilt > 0.0 {
        let lead_text = if lead != 0.0 {
            format!(" plus the {lead} degree lead")
        } else {
            String::new()
        };
        notes.push(
            Notice::information(format!(
                "A is smoothed within {max_tilt} degrees of the normal{lead_text}; the largest \
                 tilt used is {:.1} degrees from that",
                findings.tilt
            ))
            .about(topic::TOOL_TILT),
        );
    }
    if findings.mesh {
        notes.push(
            Notice::information(
                "the tolerance is measured against the mesh, not the design surface it came from",
            )
            .about(topic::TESSELLATION),
        );
    }
    let off: Vec<String> = zones
        .iter()
        .filter(|z| z.centres.is_some())
        .map(|z| {
            format!(
                "{xp1} to {xp2}",
                xp1 = crate::words::x(z.x0),
                xp2 = crate::words::n(z.x1)
            )
        })
        .collect();
    if !off.is_empty() {
        notes.push(
            Notice::information(format!(
                "the part's section does not surround the rotary axis at {}, so the path there \
                 goes round the section's own centre: the tool moves across the axis as A \
                 turns, to stay on the surface normal",
                off.join(", ")
            ))
            .about(topic::OFF_AXIS_SECTION),
        );
    }
    notes.extend(ring_note);
    notes.extend(faces::note(&turned));
    let mut hidden_warning = None;
    if findings.lean_at.is_some() && (cut_back > 0.0 || made <= 0.0) {
        let shank = if plan.body.is_some() {
            "the shank, wider than the cutting part, is kept clear of the part, as on every pass"
        } else {
            "the tool above its flutes is taken as no wider than its cutting part"
        };
        // The passes are information, and that the holder is not checked on
        // them is a warning of its own, with nothing to acknowledge (decision
        // 0536 step 2, the owner's answer to question Q-E; path inventory
        // P74).
        notes.push(
            Notice::information(format!(
                "surfaces hidden from the drive (such as the walls of a slot, an undercut, or \
                 sides of the section facing each other) between {xp1} and {xp2} are finished \
                 with passes of their own; {}; {shank}",
                hidden_lean_text(&reach, lead, max_lean, findings.lean),
                xp1 = crate::words::x(hidden_x.0),
                xp2 = crate::words::n(hidden_x.1)
            ))
            .about(topic::HIDDEN_SURFACES),
        );
        hidden_warning = Some(
            Notice::warning(format!(
                "the tool holder is not checked on the passes that finish the surfaces hidden from \
             the drive between {xp1} and {xp2}, where the tool leans up to {:.1} degrees",
                findings.lean,
                xp1 = crate::words::x(hidden_x.0),
                xp2 = crate::words::n(hidden_x.1)
            ))
            .about(topic::TOOL_HOLDER),
        );
    }
    if made - cut_back > MIN_NOTED_SAVING {
        // Said after the passes' own note, or in place of it where the main
        // passes left nothing for them.
        let to = format!("to within {ridge:.3} mm of the stock to leave");
        notes.push(
            Notice::information(if cut_back > 0.0 {
                format!(
                    "the main passes already finish part of the surfaces hidden from the drive, \
                     {to}: {:.0} of the {made:.0} mm of the passes of their own there are not \
                     cut again",
                    made - cut_back
                )
            } else {
                format!(
                    "the main passes already finish the surfaces hidden from the drive between \
                     {xp1} and {xp2}, {to}, so these get no passes of their own",
                    xp1 = crate::words::x(hidden_x.0),
                    xp2 = crate::words::n(hidden_x.1)
                )
            })
            .about(topic::HIDDEN_SURFACES),
        );
    }
    let shank_breaks = places(findings.shank_breaks.iter().map(|b| b.at).collect());
    let gouged = gouge_areas(std::mem::take(&mut findings.gouges), tolerance);
    // With the check on, a part where no move can be proven (a wall thinner
    // than the layer all round) gets no pass at all: the operation is
    // refused with why, not with assembly's bare "no cut" (decision record
    // 0767 item 4).
    if plan.thorough && !gouged.is_empty() && passes.iter().all(|p| p.points.len() < 2) {
        let why = thin_wall_warning(&gouged, tolerance)
            .or_else(|| gouge_warning(&gouged, 2.0 * input.tool.cutting_radius(), max_lean))
            .map(|n| n.text)
            .unwrap_or_default();
        return Err(PathError::refused(
            topic::SIMULTANEOUS_FINISHING,
            format!(
                "the Thorough gouge check could prove no move of simultaneous finishing clear of \
                 the part, so nothing is cut: {why}"
            ),
        ));
    }
    let mut warnings: Vec<Notice> = unreached_warning(
        &found.unreached,
        2.0 * input.tool.cutting_radius(),
        max_lean,
    )
    .into_iter()
    .chain(gouge_warning(
        &gouged,
        2.0 * input.tool.cutting_radius(),
        max_lean,
    ))
    .chain(thin_wall_warning(&gouged, tolerance))
    .chain(shank_warning(&shank_breaks))
    .chain(under_warning(findings.under))
    .chain(faces::held_warning(&held))
    .chain(faces::corner_warning(&corners, input.tool.cutting_radius()))
    .chain(hidden_warning)
    .collect();
    if let Some((settings, outcome)) = &spaced {
        notes.push(outcome.note(settings));
        warnings.extend(outcome.warning(settings, &settings.limits(), parameter::SCALLOP));
    }
    // Every pass may be linked low when asked (decision 0521).
    let mut passes = passes;
    crate::axial::mark_low_links_if_asked(parameters, &mut passes);
    // Limit tool load's layers over the heavy stretches, when on (OP-29):
    // the whole finish is one set of passes, hidden-surface passes
    // included, each relieved along its own tool axis.
    // With the Thorough gouge check on, every kept cutting move is proven
    // clear of the part within the tolerance, the layers' moves included:
    // each is proven by the same check, and one it cannot prove is left
    // out, its layer breaking there (decision record 0755, which replaces
    // the ruling on #1169 that no layers are made with the check on).
    let relief = crate::load_relief::relieve(input, passes, parameters, context)?;
    notes.extend(relief.note);
    warnings.extend(relief.warnings);
    let passes = if plan.thorough {
        let axis = |a: Degrees| input.rotary.tool_axis(a).get();
        // The check measures the grown tool, whose tip lies the stock to
        // leave below the cut point's along the tool's axis.
        let grown_tip = |c: &CutPoint| c.tip + axis(c.a) * (-leave);
        let mut prove = |p: &CutPoint, q: &CutPoint| -> Result<bool> {
            let failed = plan.gouges_between((p.a, grown_tip(p)), (q.a, grown_tip(q)));
            plan.cancel.check()?;
            Ok(failed.is_none())
        };
        let (passes, left_out) = proven_layers(relief.passes, &relief.layered, &mut prove)?;
        warnings.extend(layers_left_out_warning(&left_out));
        passes
    } else {
        // With the check off, each layer move is tested at its ends and its
        // middle, by the surface's gap query at each pose: a move where the
        // part stands over its pass, which raising the tool would cut into,
        // is left out and its layer breaks there (decision record 0767,
        // issue #1173).
        let mut clear = plan.layer_check();
        let (passes, left_out) = proven_layers(relief.passes, &relief.layered, &mut clear)?;
        warnings.extend(layers_under_the_part_warning(&left_out));
        passes
    };
    // After every drop: the placement's refinement is built by then.
    notes.extend(placement_note(input.surface));
    Ok(StrategyOutput {
        passes,
        notices: crate::strategy::notices(warnings, notes),
        unreached: found.unreached.into_iter().chain(gouged).collect(),
        shank_breaks,
    })
}

/// The note for drops placed on a tessellation refined to a target that the
/// refinement stopped short of, at its limits (issue #1204): how close the
/// refined surface came to the part's exact faces. `None` when it met its
/// target or there is none.
fn placement_note(surface: &dyn crate::surface::SurfaceSource) -> Option<Notice> {
    let short = surface.placement_shortfall()?;
    Some(
        Notice::information(format!(
            "the part's faces were refined to within {reached:.4} mm, not the {target:.4} mm \
             asked, before refining reached its limits: in places the tool rests up to \
             {reached:.4} mm from the exact faces, and the gouge check allows for that",
            reached = short.reached,
            target = short.target,
        ))
        .about(topic::TESSELLATION),
    )
}

/// Where a layer move the Thorough gouge check could not prove starts: X,
/// mm, and A, degrees.
type LeftOut = (f64, f64);

/// Limit tool load's layers (`layered` marks them among `passes`), each move
/// of a layer tested by `prove` as the strategy's own moves are: with the
/// Thorough gouge check on, its proof (decision record 0755); off, the drop
/// along the tool's axis (decision record 0767). A move it does not pass is
/// left out, the layer breaking there, so the stock there is cut by the next
/// layer or the pass itself. The layers' pieces come back marked proven,
/// check on or off, so assembly keeps their points as they are: a move
/// merged from several at a wall would be one `prove` did not test. A piece
/// after a break is linked as the strategy links its passes. Also gives
/// where each move left out starts: X and A, degrees.
fn proven_layers(
    passes: Vec<Pass>,
    layered: &[bool],
    prove: &mut dyn FnMut(&CutPoint, &CutPoint) -> Result<bool>,
) -> Result<(Vec<Pass>, Vec<LeftOut>)> {
    let mut out = Vec::with_capacity(passes.len());
    let mut left_out = Vec::new();
    for (k, pass) in passes.into_iter().enumerate() {
        if !layered.get(k).copied().unwrap_or(false) {
            out.push(pass);
            continue;
        }
        let template = Pass {
            points: Vec::new(),
            proven: true,
            ..pass.clone()
        };
        let mut piece: Vec<CutPoint> = Vec::new();
        let mut first = true;
        let finish = |piece: &mut Vec<CutPoint>, first: &mut bool, out: &mut Vec<Pass>| {
            if piece.len() >= 2 {
                let mut p = Pass {
                    points: std::mem::take(piece),
                    ..template.clone()
                };
                if !*first {
                    p.helical_pass_start = false;
                    p.low_link = false;
                }
                *first = false;
                out.push(p);
            } else {
                piece.clear();
            }
        };
        for pair in pass.points.windows(2) {
            let [p, q] = pair else { continue };
            if prove(p, q)? {
                if piece.is_empty() {
                    piece.push(*p);
                }
                piece.push(*q);
            } else {
                left_out.push((p.tip.x, p.a.0));
                finish(&mut piece, &mut first, &mut out);
            }
        }
        finish(&mut piece, &mut first, &mut out);
    }
    Ok((out, left_out))
}

/// The warning for layer moves of Limit tool load the Thorough gouge check
/// could not prove (decision record 0755): how many, and where the first
/// is. `None` when none was left out.
fn layers_left_out_warning(left_out: &[LeftOut]) -> Option<Notice> {
    let (x, a) = *left_out.first()?;
    Some(
        Notice::warning(format!(
            "Limit tool load left out {} of its layers that the Thorough gouge check could not \
             prove clear of the part, the first at {}, A {a:.1}°; the next layer or the pass \
             itself cuts that stock, so the load there may be above the limit",
            crate::counted(left_out.len(), "move", "moves"),
            crate::words::x(x),
        ))
        .about(topic::TOOL_LOAD)
        .with_setting(parameter::THOROUGH_CHECK),
    )
}

/// The warning for layer moves of Limit tool load left out with the
/// Thorough gouge check off because they would cut into the part, where it
/// stands over their pass along the tool's axis (decision record 0767): how many, and where the first is.
/// `None` when none was left out.
fn layers_under_the_part_warning(left_out: &[LeftOut]) -> Option<Notice> {
    let (x, a) = *left_out.first()?;
    Some(
        Notice::warning(format!(
            "Limit tool load left out {} of its layers that would cut into the part, the first \
             at {}, A {a:.1}°: there the part stands over the pass along the tool's axis. The \
             next layer or the pass itself cuts that stock, so the load there may be above the \
             limit",
            crate::counted(left_out.len(), "move", "moves"),
            crate::words::x(x),
        ))
        .about(topic::TOOL_LOAD),
    )
}

/// The warning for moves that leave up to `under` mm of material beyond the
/// tolerance (decision record 0536 step 2: material is left, so it is a
/// warning, pointing at the tolerance). `None` when none is left.
fn under_warning(under: f64) -> Option<Notice> {
    (under > 0.0).then(|| {
        Notice::warning(format!(
            "some moves leave up to {under:.4} mm of material, more than the tolerance, because \
             the surface changes faster than the path can follow"
        ))
        .about(topic::MATERIAL_LEFT)
        .with_setting(names::TOLERANCE)
    })
}

/// The breaks for the shank as places: in X order, one for each run of
/// breaks within [`BREAK_NEAR`] mm of X and as many degrees of A of each
/// other (the halvings round one place find it several times).
fn places(mut breaks: Vec<crate::assemble::ShankBreak>) -> Vec<crate::assemble::ShankBreak> {
    breaks.sort_by(|a, b| {
        a.x.total_cmp(&b.x)
            .then(a.a.rem_euclid(TURN).total_cmp(&b.a.rem_euclid(TURN)))
    });
    let mut out: Vec<crate::assemble::ShankBreak> = Vec::new();
    for b in breaks {
        let close = out
            .iter()
            .rev()
            .take_while(|p| b.x - p.x <= BREAK_NEAR)
            .any(|p| {
                let da = (b.a - p.a).rem_euclid(TURN);
                da.min(TURN - da) <= BREAK_NEAR
            });
        if !close {
            out.push(b);
        }
    }
    out
}

/// How near two breaks for the shank are one place, mm along X and degrees
/// of A.
const BREAK_NEAR: f64 = 1.0;

/// The turn about the rotary axis, seen from the part, that takes the tool
/// from angle `a0` to `a1` with the machine at the fixed position `at`: the
/// axis line from two of its points, and the signed angle that carries the
/// tool's place at `a0` to its place at `a1`. `None` without a turn.
pub(crate) fn axis_turn(
    rotary: &crate::rotary::RotaryMapping,
    a0: Degrees,
    a1: Degrees,
    at: AxisPosition,
) -> Option<crate::gap::Rotation> {
    let turn = (a1.0 - a0.0).to_radians();
    if turn == 0.0 {
        return None;
    }
    let on = |along: f64| {
        rotary.to_model(
            AxisPosition {
                along,
                across: 0.0,
                height: 0.0,
            },
            a0,
        )
    };
    let point = on(0.0);
    let axis = UnitVec3::new(on(1.0) - point).ok()?;
    // The sense of A against the right-handed turn about the axis: the
    // one of the two that carries a machine point's place at `a0` to its
    // place at `a1`. The point is a millimetre off the axis at the move's
    // place along it: the part turns as one, so any point off the axis
    // tells the two apart, and one on it (a tip on the axis) cannot (the
    // review of 1 Dec 2026).
    let beside = AxisPosition {
        along: at.along,
        across: 1.0,
        height: 0.0,
    };
    let (from, to) = (rotary.to_model(beside, a0), rotary.to_model(beside, a1));
    let probe = |angle: f64| {
        let q = from - point;
        let along = axis.get() * q.dot(axis.get());
        let (s, c) = angle.sin_cos();
        (point + along + (q - along) * c + axis.get().cross(q) * s).distance(to)
    };
    let angle = if probe(turn) <= probe(-turn) {
        turn
    } else {
        -turn
    };
    Some(crate::gap::Rotation { point, axis, angle })
}

/// The areas left uncut because following the surface would gouge it
/// (decision record 0729, Q4): the moves left out, joined where
/// their X ranges come within [`BREAK_NEAR`] mm and their A ranges within as
/// many degrees of each other (the halvings round one edge find it several
/// times), largest first. Each move's area is its length times the tool's
/// width; its points are the contacts at its ends and the deepest point
/// found.
fn gouge_areas(mut gouges: Vec<Gouge>, tolerance: f64) -> Vec<crate::assemble::Unreached> {
    use crate::assemble::{MAX_UNREACHED_POINTS, Unreached, UnreachedReason};
    let span = |g: &Gouge| {
        let xs = g.points.map(|p| p.x);
        (
            xs.iter().copied().fold(f64::INFINITY, f64::min),
            xs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        )
    };
    gouges.sort_by(|a, b| {
        span(a)
            .0
            .total_cmp(&span(b).0)
            .then(a.a.0.rem_euclid(TURN).total_cmp(&b.a.0.rem_euclid(TURN)))
    });
    let mut areas: Vec<Unreached> = Vec::new();
    for g in gouges {
        let (x0, x1) = span(&g);
        let (lo, hi) = if g.a.0 <= g.a.1 { g.a } else { (g.a.1, g.a.0) };
        let area = g.points[0].distance(g.points[1]).max(g.width) * g.width;
        let reason = match g.thin {
            Some((thickness, face)) => UnreachedReason::ThinWall {
                thickness,
                layer: LAYER * tolerance,
                face,
            },
            None => UnreachedReason::WouldGouge {
                depth: g.depth,
                tolerance,
                found: g.found,
                hull: g.hull,
            },
        };
        let joined = areas.iter_mut().rev().find(|u| {
            if std::mem::discriminant(&u.reason) != std::mem::discriminant(&reason) {
                return false;
            }
            let close_x = x0 <= u.x.1 + BREAK_NEAR && u.x.0 <= x1 + BREAK_NEAR;
            // A ranges compared a whole number of turns apart.
            let shift = TURN * ((0.5 * (u.a.0 + u.a.1) - 0.5 * (lo + hi)) / TURN).round();
            let close_a = lo + shift <= u.a.1 + BREAK_NEAR && u.a.0 <= hi + shift + BREAK_NEAR;
            close_x && close_a
        });
        match joined {
            Some(u) => {
                let shift = TURN * ((0.5 * (u.a.0 + u.a.1) - 0.5 * (lo + hi)) / TURN).round();
                u.x = (u.x.0.min(x0), u.x.1.max(x1));
                u.a = (u.a.0.min(lo + shift), u.a.1.max(hi + shift));
                u.area += area;
                match (&mut u.reason, reason) {
                    (UnreachedReason::WouldGouge { depth, found, .. }, _) => {
                        *depth = depth.max(g.depth);
                        *found = *found || g.found;
                    }
                    (
                        UnreachedReason::ThinWall {
                            thickness, face, ..
                        },
                        UnreachedReason::ThinWall {
                            thickness: t,
                            face: f,
                            ..
                        },
                    ) if t < *thickness => {
                        // The thinnest place's thickness and its face,
                        // together.
                        *thickness = t;
                        *face = f;
                    }
                    _ => {}
                }
                for p in g.points {
                    if u.points.len() < MAX_UNREACHED_POINTS {
                        u.points.push(p);
                    }
                }
            }
            None => areas.push(Unreached {
                x: (x0, x1),
                a: (lo, hi),
                area,
                reason,
                points: g.points.to_vec(),
            }),
        }
    }
    areas.sort_by(|a, b| b.area.total_cmp(&a.area).then(a.x.0.total_cmp(&b.x.0)));
    areas
}

/// The warning for areas left uncut because following the surface would
/// gouge it (decision record 0729, Q4, with the owner's wording).
fn gouge_warning(
    areas: &[crate::assemble::Unreached],
    diameter: f64,
    max_lean: f64,
) -> Option<Notice> {
    let areas: Vec<_> = areas
        .iter()
        .filter(|u| {
            matches!(
                u.reason,
                crate::assemble::UnreachedReason::WouldGouge { .. }
            )
        })
        .cloned()
        .collect();
    let areas = &areas[..];
    if areas.is_empty() {
        return None;
    }
    let count = crate::words::counted(areas.len(), "area", "areas");
    let flags = |u: &crate::assemble::Unreached| match u.reason {
        crate::assemble::UnreachedReason::WouldGouge { found, hull, .. } => (found, hull),
        _ => (true, false),
    };
    let list = unreached_list(areas, diameter, max_lean);
    // The project owner's wording (27 Nov 2026, relayed): text 1 for a tool
    // checked as its convex hull; else the first sentence says a move could
    // also be left out unproven (Q-D B).
    let text = if areas.iter().any(|u| flags(u).1) {
        format!(
            "simultaneous finishing leaves {count} of the part uncut, because the tool could \
             not be proven to stay within the tolerance there: {list}. This tool's profile is \
             concave, and the check counts the hollow of the profile as solid, so the real tool \
             may clear some of these areas, but that could not be proven; finish them with \
             another strategy or a convex tool, then check them in the simulation before \
             running the program"
        )
    } else {
        let or_not = if areas.iter().all(|u| flags(u).0) {
            ""
        } else {
            ", or could not be shown to stay within it"
        };
        format!(
            "simultaneous finishing leaves {count} of the part uncut, because following \
             the surface there would gouge (overcut) the finished surface by more than the \
             tolerance{or_not}: {list}; finish them with another strategy or a smaller tool, \
             then check them in the simulation before running the program"
        )
    };
    Some(Notice {
        level: Level::Warning,
        topic: Some(topic::UNREACHED_AREAS.to_owned()),
        segment: None,
        text,
        setting: None,
        acknowledgement: None,
    })
}

/// The warning for areas left uncut beside a wall thinner than the move
/// check's layer (decision record 0729, Terms: *Thin wall*, the
/// owner's instruction and the wording confirmed for him).
fn thin_wall_warning(areas: &[crate::assemble::Unreached], tolerance: f64) -> Option<Notice> {
    use crate::assemble::UnreachedReason;
    const LISTED: usize = 5;
    let walls: Vec<_> = areas
        .iter()
        .filter_map(|u| match u.reason {
            UnreachedReason::ThinWall {
                thickness, face, ..
            } => Some((u, thickness, face)),
            _ => None,
        })
        .collect();
    if walls.is_empty() {
        return None;
    }
    let count = crate::words::counted(walls.len(), "area", "areas");
    let mut list: Vec<String> = walls
        .iter()
        .take(LISTED)
        .map(|(u, t, face)| {
            let on = face.map_or(String::new(), |n| format!(" on face {n}"));
            format!(
                "{}{on} ({:.1} mm2), a wall about {t:.3} mm thick",
                crate::words::x_span(u.x.0, u.x.1),
                u.area
            )
        })
        .collect();
    let more = walls.len().saturating_sub(LISTED);
    if more > 0 {
        list.push(format!("and {more} smaller"));
    }
    Some(Notice {
        level: Level::Warning,
        topic: Some(topic::THIN_WALLS.to_owned()),
        segment: None,
        text: format!(
            "simultaneous finishing leaves {count} of the part uncut where a wall is thinner \
             than {} mm (a quarter more than the tolerance of {tolerance} mm): {}. A wall this \
             thin is unlikely to survive milling, and the tool cannot be proven clear of its far \
             side, so those moves are left out: check the model there (it may be a modelling \
             error or a detail too fine to cut), and check these areas in the simulation before \
             running the program",
            LAYER * tolerance,
            list.join("; ")
        ),
        setting: None,
        acknowledgement: None,
    })
}

/// The warning for the places a pass broke because the tool's shank would
/// meet the part (decision record 0368, the owner's answer on OI-1456).
fn shank_warning(breaks: &[crate::assemble::ShankBreak]) -> Option<Notice> {
    const LISTED: usize = 5;
    if breaks.is_empty() {
        return None;
    }
    let listed: Vec<String> = breaks
        .iter()
        .take(LISTED)
        .map(|b| {
            format!(
                "{xp1} near A {:.0}",
                b.a.rem_euclid(TURN),
                xp1 = crate::words::x(b.x)
            )
        })
        .collect();
    let more = breaks.len().saturating_sub(LISTED);
    let more = if more > 0 {
        format!("; and {more} more")
    } else {
        String::new()
    };
    let plural = if breaks.len() == 1 { "" } else { "s" };
    Some(Notice {
        level: Level::Warning,
        topic: Some(topic::SHANK_CLEARANCE.to_owned()),
        segment: None,
        text: format!(
            "simultaneous finishing breaks the path at {} place{plural} and links round them, \
             because the tool's shank is wider than its cutting part and would touch the part \
             there; the surface there is left uncut: {}{more}; check them in the simulation \
             before running the program",
            breaks.len(),
            listed.join("; ")
        ),
        setting: None,
        acknowledgement: None,
    })
}

/// The warning for the areas the tool cannot reach (OP-20; decision record
/// 0368): the largest five, with how many more, each with where it is, how
/// large and why. `None` when there are none.
fn unreached_warning(
    areas: &[crate::assemble::Unreached],
    diameter: f64,
    max_lean: f64,
) -> Option<Notice> {
    use crate::assemble::UnreachedReason;
    if areas.is_empty() {
        return None;
    }
    let plural = if areas.len() == 1 { "" } else { "s" };
    let lean = areas
        .iter()
        .any(|u| matches!(u.reason, UnreachedReason::NeedsLean { .. }));
    Some(Notice {
        level: Level::Warning,
        topic: Some(topic::UNREACHED_AREAS.to_owned()),
        segment: None,
        text: format!(
            "simultaneous finishing cannot reach {} hidden area{plural} of the part, which stay \
             uncut: {}; check them in the simulation before running the program",
            areas.len(),
            unreached_list(areas, diameter, max_lean)
        ),
        setting: lean.then(|| parameter::MAX_HIDDEN_LEAN.to_owned()),
        acknowledgement: None,
    })
}

/// The areas a tool cannot reach, for a warning: the largest five, each
/// with where it is, how large and why, then how many more (OP-20; decision
/// records 0368 and 0505). `max_lean` is named only for an area that needs
/// more lean.
pub(crate) fn unreached_list(
    areas: &[crate::assemble::Unreached],
    diameter: f64,
    max_lean: f64,
) -> String {
    use crate::assemble::UnreachedReason;
    const LISTED: usize = 5;
    let listed: Vec<String> = areas
        .iter()
        .take(LISTED)
        .map(|u| {
            let place = if u.a.1 - u.a.0 >= TURN - 1e-9 {
                "all round".to_owned()
            } else {
                format!("near A {:.0}", (0.5 * (u.a.0 + u.a.1)).rem_euclid(TURN))
            };
            let why = match u.reason {
                UnreachedReason::Blocked => "blocked: the part is in the way of every direction \
                                             the tool can take across the rotary axis, so it \
                                             would have to lean along it"
                    .to_owned(),
                UnreachedReason::TooNarrow => format!(
                    "too narrow for this {diameter:.3} mm tool, or deeper than its flutes or \
                     shank allow"
                ),
                UnreachedReason::NeedsLean { degrees } => format!(
                    "needs a lean of {degrees:.0} degrees from the surface normal, more than the \
                     largest lean on hidden surfaces ({max_lean} degrees)"
                ),
                UnreachedReason::NearHeldRegion => "too near a held region: the tool keeps its \
                                                    radius clear of the gripped length of the \
                                                    stock"
                    .to_owned(),
                // Face flow's only.
                UnreachedReason::TooShort { length } => {
                    format!("a cut of {length:.1} mm, shorter than the Shortest cut")
                }
                UnreachedReason::ThinWall {
                    thickness, layer, ..
                } => format!(
                    "left uncut: the wall here is about {thickness:.3} mm thick, thinner than \
                     {layer} mm, so the tool cannot be proven clear of its far side; a wall this \
                     thin is unlikely to survive milling"
                ),
                UnreachedReason::WouldGouge {
                    depth,
                    tolerance,
                    hull: true,
                    ..
                } => format!(
                    "left uncut: with the hollow of the tool's concave profile counted as \
                     solid, the tool would reach about {depth:.3} mm into the finished surface \
                     here, more than the tolerance of {tolerance} mm; the real tool may clear \
                     it, but this could not be proven"
                ),
                UnreachedReason::WouldGouge {
                    tolerance,
                    found: false,
                    ..
                } => format!(
                    "left uncut: following the surface here could not be shown to stay within \
                     the tolerance of {tolerance} mm of the finished surface; no cut deeper than \
                     that was found, but the check could not rule one out"
                ),
                UnreachedReason::WouldGouge {
                    depth, tolerance, ..
                } => format!(
                    "left uncut: following the surface here would gouge the finished surface, \
                     cutting about {depth:.3} mm into it, more than the tolerance of \
                     {tolerance} mm"
                ),
                // Shared generation's (OP-30), listed in its own warning.
                UnreachedReason::BelowLowestTip { lift } => format!(
                    "left uncut by up to {lift:.3} mm: the tip was held at the Lowest tip Z"
                ),
            };
            format!(
                "{} {place} ({:.1} mm2), {why}",
                crate::words::x_span(u.x.0, u.x.1),
                u.area
            )
        })
        .collect();
    let more = areas.len().saturating_sub(LISTED);
    let more = if more > 0 {
        format!("; and {more} smaller")
    } else {
        String::new()
    };
    format!("{}{more}", listed.join("; "))
}

/// Where the hidden passes place the tool to reach the surface (OP-20;
/// decision record 0660): the largest difference from the angle aimed at
/// (the normal's plus the lead used), and the largest lean from the normal
/// itself, which the largest lean on hidden surfaces caps, with the X of the
/// point that needed it.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct HiddenReach {
    off_aim: f64,
    lean: f64,
    lean_x: Option<f64>,
}

/// The [`HiddenReach`] of the plan's contours, from their reach points:
/// not the probes beyond the runs they cut, nor points the operation's
/// region, boundary or avoid sets keep the tool from, where no pass cuts.
fn hidden_reach(plan: &Plan<'_>) -> HiddenReach {
    let mut out = HiddenReach::default();
    for s in plan.contours.iter().flat_map(|c| &c.samples) {
        if let Some((best, _, _)) = s.gate
            && !s.probe
            && plan.in_scope(s.point)
        {
            out.off_aim = out.off_aim.max((near(best, s.target) - s.target).abs());
            let lean = (near(best, s.phi_n) - s.phi_n).abs();
            if out.lean_x.is_none() || lean > out.lean {
                out.lean = lean;
                out.lean_x = Some(s.point.x);
            }
        }
    }
    out
}

/// How the tool met the hidden surfaces, for their note (decision record
/// 0660): where it is placed to reach them, what it aims at (the normal plus
/// the lead the limit allows) and, where the part does not let it, how far
/// it leans from the normal; along the passes, where the axis turns evenly
/// between those places, the largest angle `along` of the axis from the
/// normal, degrees.
fn hidden_lean_text(reach: &HiddenReach, lead: f64, max_lean: f64, along: f64) -> String {
    let used = lead.abs().min(max_lean);
    let lead_text = if lead == 0.0 {
        String::new()
    } else if used >= lead.abs() {
        format!(" plus the {lead} degree lead")
    } else if used > 0.0 {
        format!(
            " plus {used} degrees of the {lead} degree lead (the largest lean on hidden \
             surfaces is {max_lean} degrees)"
        )
    } else {
        format!(
            " without the {lead} degree lead (the largest lean on hidden surfaces is \
             {max_lean} degrees)"
        )
    };
    let placed = match reach.lean_x {
        Some(x) if reach.off_aim >= 0.05 => format!(
            "it is on the surface normal{lead_text} where the part lets it, and elsewhere leans \
             from the normal as little as the part lets it, up to {:.1} degrees (at {xp1})",
            reach.lean,
            xp1 = crate::words::x(x)
        ),
        _ => format!("it is on the surface normal{lead_text}"),
    };
    format!(
        "where the tool is placed to reach them, every {} mm along each pass, {placed}; between \
         those places the tool axis turns evenly, and along the passes it is up to {along:.1} \
         degrees from the surface normal",
        hidden::REACH_SPACING
    )
}

/// The tool-axis plan along a contour (OP-20): the reachable axis nearest
/// the target at each sample, smoothed inside the band that still reaches,
/// in runs between the samples the tool cannot reach.
fn contour_axis_plan(c: &hidden::Contour) -> AxisPlan {
    let mut plan = AxisPlan::default();
    let mut run: Vec<(f64, f64)> = Vec::new();
    let (mut lo, mut hi): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
    let flush =
        |run: &mut Vec<(f64, f64)>, lo: &mut Vec<f64>, hi: &mut Vec<f64>, plan: &mut AxisPlan| {
            if !run.is_empty() {
                plan.runs.push(smooth_gates(
                    std::mem::take(run),
                    &std::mem::take(lo),
                    &std::mem::take(hi),
                ));
            }
        };
    for s in &c.samples {
        match s.gate {
            Some((best, l, h)) if !s.probe => {
                let shift = match run.last() {
                    Some(&(_, previous)) => near(best, previous) - best,
                    None => 0.0,
                };
                run.push((s.t, best + shift));
                lo.push(l + shift);
                hi.push(h + shift);
            }
            _ => flush(&mut run, &mut lo, &mut hi, &mut plan),
        }
    }
    flush(&mut run, &mut lo, &mut hi, &mut plan);
    plan
}

impl Findings {
    /// Takes in what another run of the plan found.
    /// What a hidden contour found, less the places where the main passes
    /// finished the surface from one point to another (`finished`); with none
    /// of its passes kept (`none_kept`), nothing said of them either.
    fn where_left(&self, none_kept: bool, finished: impl Fn(Point3, Point3) -> bool) -> Self {
        let mut out = if none_kept {
            Self {
                mesh: self.mesh,
                ..Self::default()
            }
        } else {
            Self {
                shank_breaks: Vec::new(),
                gouges: Vec::new(),
                ..self.clone()
            }
        };
        out.shank_breaks = self.shank_breaks.clone();
        out.shank_breaks.retain(|b| !finished(b.point, b.point));
        out.gouges = self.gouges.clone();
        // The third point is where the tool would cut in, not what is left.
        out.gouges.retain(|g| !finished(g.points[0], g.points[1]));
        out
    }

    fn merge(&mut self, other: &Self) {
        if other.slope > self.slope {
            self.slope = other.slope;
            self.slope_at = other.slope_at;
        }
        self.tilt = self.tilt.max(other.tilt);
        self.under = self.under.max(other.under);
        self.mesh |= other.mesh;
        if other.lean_at.is_some() && (self.lean_at.is_none() || other.lean > self.lean) {
            self.lean = other.lean;
            self.lean_at = other.lean_at;
        }
        self.shank_breaks.extend_from_slice(&other.shank_breaks);
        self.gouges.extend_from_slice(&other.gouges);
    }
}

/// The axial pattern's passes as a family for adaptive spacing: across it,
/// the polar angle of the drive point in degrees; along it, model X.
struct Stations<'a> {
    plan: Plan<'a>,
    counters: &'a [Counting<'a>],
    max_tilt: f64,
    seed: f64,
    radius: f64,
    findings: std::sync::Mutex<Findings>,
    pose_step: f64,
    window: f64,
    station: f64,
    margin: f64,
}

impl Stations<'_> {
    /// Whether the part is driven in zones (OP-26).
    fn zoned(&self) -> bool {
        self.plan.zones.len() > 1 || self.plan.zones.iter().any(|z| z.centres.is_some())
    }

    /// The zone that holds `x`, for its drive rays.
    fn zone_of(&self, x: f64) -> usize {
        self.plan
            .zones
            .iter()
            .position(|z| x >= z.x0 && x <= z.x1)
            .unwrap_or(0)
    }
}

impl Family for Stations<'_> {
    fn pose(&self, c: f64, s: f64) -> (f64, Degrees) {
        (s, Degrees(self.plan.sense * (90.0 - c)))
    }

    fn poses(&self, _c: f64, pass: &Pass) -> Vec<Pose> {
        adaptive::machine_poses(&self.plan.input.rotary, pass, self.pose_step, |tip, _| {
            tip.x
        })
    }

    fn probe(&self, x: f64, a: Degrees) -> Option<(Point3, f64)> {
        // The drive point and the tool along its facet's normal, seeded as
        // the pattern seeds it (decision record 0729, Q1 A): one ray and
        // two drops. Where the ray meets nothing, a round tip is dropped
        // along its line as the drive drops it, and can rest on the part
        // beside it (a rim beside a gap narrower than the tool, issue
        // #1221): it is turned with the normal at that contact, towards
        // its centre, and the turned tool dropped again. A flat bottom
        // there has no drive, and the probe finds nothing.
        let th = 90.0 - a.0 / self.plan.sense;
        let zone = self.zone_of(x);
        let ray = self.plan.ray_line(zone, x, th)?;
        let surface = self.plan.input.surface;
        let profile = self.plan.drop_profile;
        let h = pivot_height(profile);
        let (normal, first) = match self.plan.ray(zone, x, th) {
            Some(hit) => (hit.normal, None),
            None if h > 0.0 => {
                let first = surface.drop_tool(profile, &ray)?;
                let centre = first.tip + ray.axis.get() * h;
                (
                    UnitVec3::new(centre - first.contact).ok()?,
                    Some(Some(first)),
                )
            }
            None => return None,
        };
        let phi = polar(normal.get())?;
        let a = Degrees(self.plan.sense * (90.0 - phi));
        let axis = self.plan.input.rotary.tool_axis(a);
        let line = rolling_seed(surface, profile, &ray, first, axis)?;
        let contact = self
            .plan
            .input
            .surface
            .drop_tool(self.plan.drop_profile, &line)?;
        if let Some(region) = self.plan.region
            && !region.allows(contact.contact, contact.tip, self.plan.drop_profile, &line)
        {
            return None;
        }
        Some((contact.contact, self.plan.leave))
    }

    fn probe_cost(&self) -> u64 {
        // One ray and the continuous seed's two drops; where the ray meets
        // nothing, the ray and a round tip's two drops.
        3
    }

    fn fit(&self, c: f64, (from, to): (f64, f64), context: &JobContext<'_>) -> Result<Vec<Pass>> {
        let length = (to - from).abs();
        let whole = Track {
            x0: from,
            x1: to,
            th0: c,
            th1: c,
            seeds: (length / self.seed).ceil().max(1.0) as usize,
            samples: (length / SAMPLE_LENGTH).ceil().max(1.0) as usize,
            zone: 0,
            contour: None,
        };
        // Cut at the zones as the pattern's own tracks are (OP-26).
        let pieces = if self.zoned() {
            split(&whole, self.plan.zones)
        } else {
            vec![whole]
        };
        let mut findings = Findings::default();
        let mut passes = Vec::new();
        for track in &pieces {
            let axis = self
                .plan
                .axis_plan(track, 0.0, self.max_tilt, &mut findings);
            passes.extend(
                self.plan
                    .track_passes(track, &axis, 0.0, &mut findings, context)?,
            );
        }
        if let Ok(mut all) = self.findings.lock() {
            all.merge(&findings);
        }
        Ok(passes)
    }

    fn width(&self, dc: f64) -> f64 {
        self.radius * dc.to_radians().abs()
    }

    fn window(&self) -> f64 {
        self.window
    }

    fn station_step(&self) -> f64 {
        self.station
    }

    fn margin(&self) -> f64 {
        self.margin
    }

    fn queries(&self) -> u64 {
        self.counters.iter().map(Counting::count).sum()
    }
}

/// The axial pattern's passes, `by_track` along `tracks`, with passes added
/// between them where more than the Allowed excess is left (decision record
/// 0239), in order round the axis, every other one backwards. `plan` is the
/// operation's own.
fn adaptive_passes(
    plan: &Plan<'_>,
    tracks: &[Track],
    by_track: Vec<Vec<Pass>>,
    (settings, max_tilt, seed, radius): (adaptive::Settings, f64, f64, f64),
    findings: &mut Findings,
    context: &JobContext<'_>,
) -> Result<(Vec<Pass>, adaptive::Outcome)> {
    let input = plan.input;
    // The measure and the added passes look through a counter, so their
    // geometry queries are limited (decision record 0239 item 8).
    let counters = vec![Counting::new(input.surface)];
    let Some(first) = counters.first() else {
        return Err(PathError::refused(
            crate::topic::SURFACE,
            "no surface to finish".to_owned(),
        ));
    };
    let counted = StrategyInput {
        surface: first,
        ..*input
    };
    let r = input.tool.cutting_radius();
    let reach = plan.drop_profile.cutting_radius();
    let station = AXIAL_SEED.min(0.5 * r).max(1e-3);
    let family = Stations {
        plan: Plan {
            input: &counted,
            region: plan.region,
            constrained: plan.constrained,
            drop_profile: plan.drop_profile,
            convex: plan.convex,
            reach: plan.reach,
            flat_bottom: plan.flat_bottom,
            leave: plan.leave,
            tolerance: plan.tolerance,
            chord: plan.chord,
            allowed: plan.allowed,
            thorough: plan.thorough,
            checks: plan.checks,
            proof: plan.proof,
            cancel: plan.cancel,
            outside: plan.outside,
            zones: plan.zones,
            sense: plan.sense,
            body: plan.body,
            contours: Vec::new(),
        },
        counters: &counters,
        max_tilt,
        seed,
        radius,
        findings: std::sync::Mutex::new(Findings::default()),
        pose_step: adaptive::pose_step(r, settings.height),
        window: 2.0 * reach + station,
        station,
        margin: reach,
    };
    // One track a station: a station's pieces in each zone (OP-26) are
    // one pass of the family.
    let mut stations: Vec<(f64, Vec<Pass>)> = Vec::new();
    for (t, passes) in tracks.iter().zip(by_track) {
        match stations.last_mut() {
            Some((th, all)) if (*th - t.th0).abs() < 1e-12 => all.extend(passes),
            _ => stations.push((t.th0, passes)),
        }
    }
    let n = stations.len();
    let mut own: Vec<adaptive::Track> = stations
        .into_iter()
        .map(|(th, passes)| adaptive::Track::new(&family, th, passes))
        .collect();
    // The last station's neighbour is the first, a turn on (the stations
    // turn the drive angle downwards).
    if let Some(first) = own.first() {
        let (th, passes) = (first.c, first.passes.clone());
        own.push(adaptive::Track::new(&family, th - TURN, passes));
    }
    let points: u64 = own
        .iter()
        .take(n)
        .flat_map(|t| &t.passes)
        .map(|p| p.points.len() as u64 + adaptive::LINK_POINTS)
        .sum();
    let (lo, hi) = tracks
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), t| {
            (lo.min(t.x0).min(t.x1), hi.max(t.x0).max(t.x1))
        });
    let span = if lo <= hi { (lo, hi) } else { (0.0, 0.0) };
    let intervals: Vec<Interval> = (0..n)
        .map(|i| Interval {
            lo: i,
            hi: i + 1,
            spans: vec![span],
            level: 0,
        })
        .collect();
    let outcome = adaptive::refine(
        &family,
        own,
        intervals,
        input.tool,
        &settings,
        &settings.limits(),
        points,
        context,
    )?;
    if let Ok(added) = family.findings.lock() {
        findings.merge(&added);
    }
    // In order of the drive angle, downwards, as the stations are cut.
    let mut order: Vec<&adaptive::Track> = outcome
        .tracks
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != n)
        .map(|(_, t)| t)
        .collect();
    order.sort_by(|p, q| q.c.total_cmp(&p.c));
    let mut out = Vec::new();
    for (i, track) in order.into_iter().enumerate() {
        if i % 2 == 1 {
            out.extend(track.passes.iter().rev().cloned().map(|mut pass| {
                if pass.rapids.is_empty() {
                    pass.points.reverse();
                }
                pass
            }));
        } else {
            out.extend(track.passes.iter().cloned());
        }
    }
    Ok((out, outcome))
}

/// `track` cut at the zones' boundaries, in the track's own order, each
/// piece with its zone and its share of the seeds and samples (OP-26).
/// What the rings of the spiral pattern need (decision record 0497).
struct RingSettings<'f> {
    /// The X range the spiral would cover.
    range: (f64, f64),
    stepover: f64,
    /// Each face across the axis: its turn's X and whether it rises with X.
    faces: &'f [(f64, bool)],
    /// A at the first ring, degrees.
    start: f64,
    /// Which way A turns, +1 or -1.
    rotation: f64,
    lead: f64,
    max_tilt: f64,
    /// The largest A step between seeded points, degrees.
    step: f64,
    /// The seed spacing along X of a step.
    axial_seed: f64,
    leave: f64,
    tolerance: f64,
    /// Blended steps between rings, over this many degrees (decision record
    /// 0545), or `None` for sharp steps.
    blend: Option<f64>,
}

/// The rings' passes, the X of the faces whose inside corners a round end
/// cannot finish (decision record 0410), and the note.
struct RingsCut {
    passes: Vec<Pass>,
    corners: Vec<f64>,
    note: String,
}

/// The spiral pattern in rings (decision records 0390 and 0497): a whole
/// turn at each X of [`crate::helical::ring_places`], driven as the spiral
/// is (the smoothed A within the tilt, the lead, round the section's own
/// centre in a zone that does not surround the axis), each starting at the
/// A the step before it held; then a step along X to the next ring with A
/// held at the angle the ring ended at, split where that would lean the tool
/// more than the lead and the tilt from the normal. A face's ring is its own
/// turn, as with the spiral: round the section's centre in such a zone
/// (decision record 0410), otherwise across the axis. Pieces that meet are
/// one cut; the shared services link the rest (OP-14).
fn ring_passes(
    plan: &Plan<'_>,
    r: &RingSettings<'_>,
    findings: &mut Findings,
    context: &JobContext<'_>,
) -> Result<RingsCut> {
    let face_xs: Vec<f64> = r.faces.iter().map(|f| f.0).collect();
    let (xs, gap) = crate::helical::ring_places(r.range, r.stepover, &face_xs);
    let sense = plan.sense;
    let zone_of = |x: f64| {
        plan.zones
            .iter()
            .position(|z| x >= z.x0 && x <= z.x1)
            .unwrap_or(0)
    };
    // A = sense (90 - phi), so phi = 90 - sense A.
    let phi_of = |a: f64| 90.0 - sense * a;
    let mut passes: Vec<Pass> = Vec::new();
    let mut corners = Vec::new();
    let mut a = r.start;
    let mut held: Option<f64> = None;
    // The drive angle the step before ended at, where the next ring starts,
    // so that the step's last point is the ring's first.
    let mut drive: Option<f64> = None;
    for (k, &x) in xs.iter().enumerate() {
        context.check_cancelled()?;
        context.report(
            "simultaneous finishing: rings",
            k as u64,
            Some(xs.len() as u64),
        );
        let face = r.faces.iter().find(|f| (f.0 - x).abs() < 1e-9);
        let zone = zone_of(x);
        let off_axis = plan.zones.get(zone).is_some_and(|z| z.centres.is_some());
        // Start where the step before held A, or at the start angle.
        let a0 = held.map_or(a, |phi| sense * (90.0 - phi));
        // A face's ring round the rotary axis is helical finishing's turn,
        // except with the Thorough gouge check on, where it is tracked as
        // the other rings are so that its moves are proven (the review of 1
        // Dec 2026, finding M5; the owner's answer Q-FACETURN A).
        let ring_end = if face.is_some() && !off_axis && !plan.thorough {
            crate::helical::join(
                &mut passes,
                crate::helical::turn_passes(
                    plan.input,
                    plan.region,
                    (plan.drop_profile, r.leave, &[]),
                    r.tolerance,
                    (x, a0, r.rotation),
                    r.step,
                    None,
                    context,
                )?,
            );
            let phi = phi_of(a0 + r.rotation * TURN);
            Some((phi, phi))
        } else {
            // A face's ring follows the normal, as the face's turn does;
            // the others take the lead as the spiral does.
            let lead = if face.is_some() { 0.0 } else { r.lead };
            // The drive angle whose target, with the lead the way the ring
            // travels, is the angle held: the step's, or the start angle's.
            let travel = -sense * r.rotation;
            let th0 = match (drive, held) {
                (Some(th), _) => th,
                (None, Some(_)) => phi_of(a0) - lead * travel,
                (None, None) => phi_of(a0),
            };
            let track = Track {
                x0: x,
                x1: x,
                th0,
                th1: th0 - sense * r.rotation * TURN,
                seeds: (TURN / r.step).ceil().max(1.0) as usize,
                samples: (TURN / SAMPLE_ANGLE).ceil() as usize,
                zone,
                contour: None,
            };
            let axis = plan.axis_plan_from(&track, lead, r.max_tilt, held, findings);
            crate::helical::join(
                &mut passes,
                plan.track_passes(&track, &axis, lead, findings, context)?,
            );
            if let Some(&(f, up)) = face
                && !plan.flat_bottom
            {
                corners.push(faces::face_of(
                    f,
                    up,
                    plan.drop_profile.cutting_radius(),
                    r.tolerance,
                ));
            }
            axis.phi_at(1.0).map(|phi| (phi, track.th1))
        };
        a = a0 + r.rotation * TURN;
        held = ring_end.map(|e| e.0);
        drive = ring_end.map(|e| e.1);
        let (Some(&next), Some((phi, th))) = (xs.get(k + 1), ring_end) else {
            continue;
        };
        let length = next - x;
        if let Some(blend) = r.blend {
            // The blend (decision record 0545 item 4): a short spiral-pattern
            // track from the drive angle the ring ended at to `blend`
            // further round, driven as the spiral is, from the A the ring
            // ended at, split where the section changes zone.
            let track = Track {
                x0: x,
                x1: next,
                th0: th,
                th1: th - sense * r.rotation * blend,
                seeds: ((blend / r.step).ceil().max((length / r.axial_seed).ceil())).max(1.0)
                    as usize,
                samples: ((blend / SAMPLE_ANGLE)
                    .ceil()
                    .max((length / SAMPLE_LENGTH).ceil()))
                .max(1.0) as usize,
                zone,
                contour: None,
            };
            let pieces = if plan.zones.len() > 1 || off_axis {
                split(&track, plan.zones)
            } else {
                vec![track]
            };
            let mut pin = Some(phi);
            for piece in &pieces {
                let axis = plan.axis_plan_from(piece, r.lead, r.max_tilt, pin, findings);
                crate::helical::join(
                    &mut passes,
                    plan.track_passes(piece, &axis, r.lead, findings, context)?,
                );
                pin = axis.phi_at(1.0);
                held = pin;
                drive = pin.map(|_| piece.th1);
            }
            continue;
        }
        // The step: A held at the ring's end, driven along X at the angle
        // the ring ended at, split where the section changes zone.
        let step = Track {
            x0: x,
            x1: next,
            th0: th,
            th1: th,
            seeds: (length / r.axial_seed).ceil().max(1.0) as usize,
            samples: (length / SAMPLE_LENGTH).ceil().max(1.0) as usize,
            zone,
            contour: None,
        };
        let pieces = if plan.zones.len() > 1 || off_axis {
            split(&step, plan.zones)
        } else {
            vec![step]
        };
        for piece in &pieces {
            let axis = plan.held_plan(piece, phi, r.lead.abs() + r.max_tilt, findings);
            // A step leans by the lead it holds from its ring, by design; that
            // is not smoothing, so it is kept out of the note on the tilt used.
            let tilt = findings.tilt;
            let cut = plan.track_passes(piece, &axis, 0.0, findings, context);
            findings.tilt = tilt;
            crate::helical::join(&mut passes, cut?);
        }
    }
    let note = match r.blend {
        None => format!(
            "simultaneous finishing cut {}, no more than {gap:.4} mm apart, each a whole \
             turn at one place along the part, joined by steps along it with A held still",
            crate::counted(xs.len(), "ring", "rings")
        ),
        Some(_) => {
            let b = plan.input.surface.bounds();
            let radius = [b.min.y, b.max.y, b.min.z, b.max.z]
                .into_iter()
                .fold(0.0_f64, |m, v| m.max(v.abs()));
            format!(
                "simultaneous finishing cut {}, no more than {gap:.4} mm apart, each a \
                 whole turn at one place along the part{}",
                crate::counted(xs.len(), "ring", "rings"),
                crate::helical::blend_words(r.blend, gap, radius)
            )
        }
    };
    Ok(RingsCut {
        passes,
        corners,
        note,
    })
}

fn split(track: &Track, zones: &[section::Zone]) -> Vec<Track> {
    let dx = track.x1 - track.x0;
    if dx.abs() < 1e-12 {
        return vec![*track];
    }
    let mut pieces: Vec<(f64, f64, usize)> = zones
        .iter()
        .enumerate()
        .filter_map(|(k, z)| {
            let (ta, tb) = ((z.x0 - track.x0) / dx, (z.x1 - track.x0) / dx);
            let (lo, hi) = (ta.min(tb).max(0.0), ta.max(tb).min(1.0));
            (hi > lo).then_some((lo, hi, k))
        })
        .collect();
    pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
    pieces
        .into_iter()
        .map(|(lo, hi, zone)| {
            let ((x0, th0), (x1, th1)) = (track.at(lo), track.at(hi));
            let share = |n: usize| ((n as f64 * (hi - lo)).ceil() as usize).max(1);
            Track {
                x0,
                x1,
                th0,
                th1,
                seeds: share(track.seeds),
                samples: share(track.samples),
                zone,
                contour: None,
            }
        })
        .collect()
}

/// The part's X range `x0` to `x1` less the held keep-out bands that cover
/// its ends (decision record 0363 item 1, OI-1372): the drop surface holds
/// the tabs from the held regions' inner edges, and a track there would ride
/// past the held stock's face, where the tool's tip may not go while it cuts
/// (decision record 0161). The faces' turns skip the bands the same way.
pub(crate) fn outside_held(mut x0: f64, mut x1: f64, keep_out: &[(f64, f64)]) -> (f64, f64) {
    loop {
        let (start, end) = (x0, x1);
        for &(a, b) in keep_out {
            if a <= x0 && x0 < b {
                x0 = b;
            }
            if a < x1 && x1 <= b {
                x1 = a;
            }
        }
        if (x0, x1) == (start, end) {
            return (x0, x1);
        }
    }
}

fn too_many(stepover: f64, length: f64, samples: f64) -> PathError {
    PathError::parameter(
        names::STEPOVER,
        format!(
            "{stepover} mm over {length:.1} mm of part needs {samples:.0} surface samples; \
             increase the stepover"
        ),
    )
}

/// The polar angle of `v`'s part perpendicular to X, degrees.
fn polar(v: Vec3) -> Option<f64> {
    (v.y.abs() > 1e-15 || v.z.abs() > 1e-15).then(|| v.z.atan2(v.y).to_degrees())
}

/// Whether the drive's surface faces so nearly along the rotary axis that the
/// polar angle of its normal across the axis says nothing about where the
/// tool should point: a face across the axis (a web beside a pin) has a
/// normal along X, whose part across the axis is noise and jumps as the ball
/// rolls onto or off the face (issue #1311).
fn faces_along(d: &Drive) -> bool {
    d.ambiguous || steep(d)
}

/// Whether the drive's surface slopes more than 60 degrees along the axis.
fn steep(d: &Drive) -> bool {
    d.normal.get().y.hypot(d.normal.get().z) < FACES_ALONG
}

/// The part of a normal across the rotary axis, below which the surface
/// faces along it (about 10 degrees from the axis).
const FACES_ALONG: f64 = 0.5;

/// How far the drive may turn across a stretch of free samples for them to
/// be left to their neighbours, degrees.
const FREE_SPAN: f64 = 30.0;

/// How far along the part such a stretch may run, mm: on an axial pass the
/// drive angle does not change, so the length is the only measure.
const FREE_LENGTH: f64 = 2.0;

/// How far the angle of the drive must change between two neighbouring
/// samples, beyond twice the largest tilt, to be searched for a jump, degrees.
const JUMP_MARGIN: f64 = 5.0;

/// How far the ball's centre is moved to test whether its contact is
/// ambiguous, mm, and the change of the normal's angle that says it is,
/// degrees.
const AMBIGUITY_STEP: f64 = 0.05;
const AMBIGUITY_ANGLE: f64 = 15.0;

/// Halvings of the interval between two samples when locating a jump.
const JUMP_HALVINGS: usize = 30;

/// The samples of a run with the short stretches `free` marks left to their
/// neighbours. A stretch of free samples that the drive crosses in no more
/// than [`FREE_SPAN`] degrees and [`FREE_LENGTH`] mm (`drive` gives each
/// sample's X and drive angle) is
/// noise or a notch: between two other samples it is left out, so the plan
/// runs straight across it; at an end it takes the angle of the nearest other
/// sample. A longer stretch (a dome's nose, a steep shoulder the drive winds
/// round several times) keeps its own angles, which turn with the drive, and
/// the winding the samples already have; the angles stay continuous where
/// samples were left out.
fn settle_free(samples: Vec<(f64, f64)>, free: &[bool], drive: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let n = samples.len();
    let at = |k: usize| drive.get(k).copied().unwrap_or((0.0, 0.0));
    let is_free = |k: usize| free.get(k) == Some(&true);
    // For each sample: `Some(replacement)` for what a short free stretch
    // becomes (`None` inside means left out), absent for kept samples.
    let mut action: Vec<Option<Option<f64>>> = vec![None; n];
    let mut k = 0;
    while k < n {
        if !is_free(k) {
            k += 1;
            continue;
        }
        let start = k;
        while k < n && is_free(k) {
            k += 1;
        }
        // The free stretch is start..k; its neighbours are start - 1 and k.
        let before = start.checked_sub(1);
        let after = (k < n).then_some(k);
        let (first, last) = match (before, after) {
            (Some(f), Some(t)) => (f, t),
            (None, Some(t)) => (start, t),
            (Some(f), None) => (f, n.saturating_sub(1)),
            (None, None) => continue,
        };
        let ((x0, th0), (x1, th1)) = (at(first), at(last));
        if (th1 - th0).abs() > FREE_SPAN || (x1 - x0).abs() > FREE_LENGTH {
            continue;
        }
        let fill = match (before, after) {
            (Some(b), _) => samples.get(b).map(|s| s.1),
            (None, Some(a)) => samples.get(a).map(|s| s.1),
            (None, None) => None,
        };
        let value = match (before, after) {
            (Some(_), Some(_)) => None,
            _ => fill,
        };
        for slot in action.iter_mut().take(k).skip(start) {
            *slot = Some(value);
        }
    }
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(n);
    for (j, &(t, target)) in samples.iter().enumerate() {
        let target = match action.get(j).copied().flatten() {
            Some(None) => continue,
            Some(Some(fill)) => fill,
            None => target,
        };
        let target = match out.last() {
            Some(&(_, previous)) => near(target, previous),
            None => target,
        };
        out.push((t, target));
    }
    out
}

/// The equivalent of `angle` (degrees) nearest `previous`.
fn near(angle: f64, previous: f64) -> f64 {
    angle + TURN * ((previous - angle) / TURN).round()
}

impl<'a> Plan<'a> {
    /// The drive point at (`x`, polar angle `th`): the first surface point on
    /// the ray from outside the part towards the axis.
    fn drive(&self, track: &Track, x: f64, th: f64) -> Option<Drive> {
        // A round tip (a ball, a tapered ball) touches where the tool the
        // continuous seed drops along this ray's line touches, whatever its
        // lean, so the drive is read there (decision record 0729, as built in
        // SE-3): the axis then follows the normal where the tool cuts
        // (OP-06), that drop is the seed's first, and a line the bare ray
        // slips past (beside a pin, through a gap narrower than the tool's
        // reach) still drives the tool where the tool rests on the part.
        let h = pivot_height(self.drop_profile);
        let mut first = None;
        if h > 0.0
            && let Some(line) = self.ray_line(track.zone, x, th)
        {
            let dropped = self.input.surface.drop_tool(self.drop_profile, &line);
            if let Some(contact) = dropped
                && let Some(drive) = self.drive_of_round_tip(track, th, &line, contact)
            {
                return Some(drive);
            }
            first = Some(dropped);
        }
        // Elsewhere, and where that tool finds nothing to rest on though the
        // ray meets the part (an exact part's drop with no answer between two
        // faces, issue #1009), the ray's own point: the axis plan runs on,
        // and the tool's own drop there decides whether a tool is placed.
        let hit = self.ray(track.zone, x, th)?;
        let exact = hit.position.is_some();
        let normal = if exact {
            hit.normal
        } else {
            self.smoothed_normal(track.zone, x, th, hit.point, hit.normal)
        };
        let phi = polar(normal.get())?;
        Some(Drive {
            point: hit.point,
            normal,
            phi,
            exact,
            ambiguous: false,
            first,
        })
    }

    /// [`Self::drive`] for a tool whose tip is round, from its drop `first`
    /// along the ray's `line`.
    fn drive_of_round_tip(
        &self,
        track: &Track,
        th: f64,
        line: &ToolLine,
        first: Contact,
    ) -> Option<Drive> {
        let centre = first.tip + line.axis.get() * pivot_height(self.drop_profile);
        // On an exact face, the exact surface point nearest the centre:
        // where an exact drop touches, and where a drop on the triangles
        // would touch the exact face.
        if let Some(q) = self.input.surface.project(centre)
            && q.position.is_some()
        {
            // At an edge of the part the face normal there is one of
            // several (or their mean) and jumps with the contact; the
            // direction from the contact to the ball's centre is the normal
            // the ball touches with, and turns continuously as the ball rolls
            // round the edge (issue #1311).
            let normal = match UnitVec3::new(centre - q.point) {
                Ok(to_centre) if to_centre.get().dot(q.normal.get()) > 0.0 => to_centre,
                _ => q.normal,
            };
            let phi = polar(normal.get())?;
            // The same, with the centre moved a little either way across the
            // ray: a different surface nearest says the ball is in a notch.
            let across = Vec3::new(0.0, -line.axis.get().z, line.axis.get().y) * AMBIGUITY_STEP;
            let ambiguous = [across, -across].into_iter().any(|d| {
                self.input
                    .surface
                    .project(centre + d)
                    .and_then(|r| UnitVec3::new(centre + d - r.point).ok())
                    .and_then(|n| polar(n.get()))
                    .is_some_and(|other| (near(other, phi) - phi).abs() > AMBIGUITY_ANGLE)
            });
            return Some(Drive {
                point: q.point,
                normal,
                phi,
                exact: true,
                ambiguous,
                first: Some(Some(first)),
            });
        }
        // On triangles, the smoothed normal, read with the drive's rays
        // about the contact as at a ray's own point: its polar angle is
        // taken about the section's centre at the contact's own X, from
        // which those rays are cast, not at the ray's (issue #1224; the two
        // differ where the centre moves along X, OP-26).
        let to_centre = UnitVec3::new(centre - first.contact).ok()?;
        let (cy, cz) = self
            .zones
            .get(track.zone)
            .map_or((0.0, 0.0), |z| z.centre_at(first.contact.x));
        let at = polar(Vec3::new(0.0, first.contact.y - cy, first.contact.z - cz)).unwrap_or(th);
        let normal =
            self.smoothed_normal(track.zone, first.contact.x, at, first.contact, to_centre);
        let phi = polar(normal.get())?;
        Some(Drive {
            point: first.contact,
            normal,
            phi,
            exact: false,
            ambiguous: false,
            first: Some(Some(first)),
        })
    }

    /// The drive point at `t` on `track`: on its contour where it follows
    /// one (OP-20), else where the drive's ray meets the surface.
    fn drive_at(&self, track: &Track, t: f64) -> Option<Drive> {
        let Some(k) = track.contour else {
            let (x, th) = track.at(t);
            return self.drive(track, x, th);
        };
        let (point, normal, exact) = self.contours.get(k)?.drive(self, t)?;
        Some(Drive {
            point,
            normal,
            phi: polar(normal.get()).unwrap_or(0.0),
            exact,
            ambiguous: false,
            first: None,
        })
    }

    /// The ray of the drive at (`x`, `th`) in `zone`: towards the axis, or
    /// towards the section's own centre where the zone has one (OP-26).
    fn ray(&self, zone: usize, x: f64, th: f64) -> Option<crate::surface::RayHit> {
        if let Some(z) = self.zones.get(zone)
            && z.centres.is_some()
        {
            let centre = z.centre_at(x);
            let outside = self.outside + centre.0.hypot(centre.1);
            return section::hit_towards(self.input.surface, x, centre, th, outside);
        }
        let (s, c) = th.to_radians().sin_cos();
        let origin = Point3::new(x, self.outside * c, self.outside * s);
        let direction = UnitVec3::new(Vec3::new(0.0, -c, -s)).ok()?;
        self.input.surface.cast_ray(origin, direction, self.outside)
    }

    /// The normal of the surface through four neighbouring drive points
    /// [`NORMAL_SPAN`] away, which averages out the facet normals of a mesh
    /// (OI-67). The facet normal where a neighbour is missing.
    fn smoothed_normal(
        &self,
        zone: usize,
        x: f64,
        th: f64,
        p: Point3,
        facet: UnitVec3,
    ) -> UnitVec3 {
        // A neighbour in another zone is on the far side of a face across
        // the axis, and its rays aim at another centre: as missing.
        if self.zones.len() > 1
            && let Some(z) = self.zones.get(zone)
            && (x - NORMAL_SPAN < z.x0 || x + NORMAL_SPAN > z.x1)
        {
            return facet;
        }
        let (cy, cz) = self.zones.get(zone).map_or((0.0, 0.0), |z| z.centre_at(x));
        let r = (p.y - cy).hypot(p.z - cz);
        if r <= NORMAL_SPAN {
            return facet;
        }
        let dth = (NORMAL_SPAN / r).to_degrees();
        let pt = |x: f64, th: f64| self.ray(zone, x, th).map(|h| h.point);
        let (Some(xp), Some(xm), Some(tp), Some(tm)) = (
            pt(x + NORMAL_SPAN, th),
            pt(x - NORMAL_SPAN, th),
            pt(x, th + dth),
            pt(x, th - dth),
        ) else {
            return facet;
        };
        let n = (xp - xm).cross(tp - tm);
        let n = if n.dot(facet.get()) < 0.0 { -n } else { n };
        match UnitVec3::new(n) {
            // A neighbour on another face of an edge: keep the facet normal.
            Ok(u) if u.get().dot(facet.get()) > 0.5 => u,
            _ => facet,
        }
    }

    /// The tool-axis plan for a track: dense drive samples, the target
    /// angles, and the taut string through the tilt band.
    fn axis_plan(
        &self,
        track: &Track,
        lead: f64,
        max_tilt: f64,
        findings: &mut Findings,
    ) -> AxisPlan {
        self.axis_plan_from(track, lead, max_tilt, None, findings)
    }

    /// Where the drive's angle jumps between samples `a` and `b` of `track`
    /// (each a `t` and its drive): the last `t` before the jump and the first
    /// after it, found by halving towards the larger change, with their drives
    /// (issue #1311). `None` where a halving finds no surface or a face along
    /// the axis, whose angle says nothing.
    fn locate_jump(
        &self,
        track: &Track,
        a: (f64, Drive),
        b: (f64, Drive),
    ) -> Option<[(f64, Drive); 2]> {
        let (mut lo, mut hi) = (a, b);
        for _ in 0..JUMP_HALVINGS {
            let t = 0.5 * (lo.0 + hi.0);
            let (x, th) = track.at(t);
            let d = self.drive(track, x, th)?;
            if faces_along(&d) {
                return None;
            }
            let reference = lo.1.phi;
            let (before, after) = (
                (near(d.phi, reference) - reference).abs(),
                (near(hi.1.phi, d.phi) - d.phi).abs(),
            );
            if before >= after {
                hi = (t, d);
            } else {
                lo = (t, d);
            }
        }
        Some([lo, hi])
    }

    /// As [`Self::axis_plan`], with the tool's angle at the start of the
    /// track held at `pin` where that is within `max_tilt` of the target
    /// there: a ring starts with the angle the step before it held, so the
    /// two are one cut (decision record 0497).
    fn axis_plan_from(
        &self,
        track: &Track,
        lead: f64,
        max_tilt: f64,
        pin: Option<f64>,
        findings: &mut Findings,
    ) -> AxisPlan {
        let n = track.samples;
        let ts: Vec<f64> = (0..=n).map(|i| i as f64 / n as f64).collect();
        let drives: Vec<Option<Drive>> = parallel::map_in_order(&ts, |t| {
            let (x, th) = track.at(*t);
            self.drive(track, x, th)
        });
        // Where the target jumps between two samples on an exact part (the
        // ball passing from one face to another), the plan is steep at the jump and level
        // either side, so the tool is on each surface's normal up to it
        // (issue #1311).
        let gaps: Vec<usize> = drives
            .windows(2)
            .enumerate()
            .filter(|(_, pair)| match pair {
                [Some(a), Some(b)] => {
                    a.exact
                        && b.exact
                        && !faces_along(a)
                        && !faces_along(b)
                        && (near(b.phi, a.phi) - a.phi).abs() > 2.0 * max_tilt + JUMP_MARGIN
                }
                _ => false,
            })
            .map(|(k, _)| k)
            .collect();
        let located: Vec<Option<[(f64, Drive); 2]>> = parallel::map_in_order(&gaps, |&k| {
            let (Some((ta, Some(a))), Some((tb, Some(b)))) = (
                ts.get(k).zip(drives.get(k)).map(|(t, d)| (*t, *d)),
                ts.get(k + 1).zip(drives.get(k + 1)).map(|(t, d)| (*t, *d)),
            ) else {
                return None;
            };
            self.locate_jump(track, (ta, a), (tb, b))
        });
        let mut at_gap = gaps.iter().zip(&located).peekable();
        let mut samples: Vec<(f64, Option<Drive>)> = Vec::with_capacity(ts.len() + 2 * gaps.len());
        for (k, (t, d)) in ts.iter().zip(&drives).enumerate() {
            samples.push((*t, *d));
            if let Some((_, Some([lo, hi]))) = at_gap.next_if(|(g, _)| **g == k) {
                samples.push((lo.0, Some(lo.1)));
                samples.push((hi.0, Some(hi.1)));
            }
        }
        let (ts, drives): (Vec<f64>, Vec<Option<Drive>>) = samples.into_iter().unzip();
        let offset = lead * track.travel();
        let mut plan = AxisPlan::default();
        let mut run: Vec<(f64, f64)> = Vec::new();
        // Which samples of `run` rest on a face that faces along the axis
        // (`faces_along`): their angle is no guide to the tool's.
        let mut free: Vec<bool> = Vec::new();
        let mut drive_angles: Vec<(f64, f64)> = Vec::new();
        // Whether the first run starts at `t = 0` held at the pin.
        let mut pinned = false;
        let flush = |run: &mut Vec<(f64, f64)>,
                     free: &mut Vec<bool>,
                     drive_angles: &mut Vec<(f64, f64)>,
                     plan: &mut AxisPlan,
                     pinned: &mut bool| {
            if run.is_empty() {
                return;
            }
            let samples = settle_free(
                std::mem::take(run),
                &std::mem::take(free),
                &std::mem::take(drive_angles),
            );
            if std::mem::take(pinned) {
                let lo: Vec<f64> = samples
                    .iter()
                    .enumerate()
                    .map(|(i, s)| if i == 0 { s.1 } else { s.1 - max_tilt })
                    .collect();
                let hi: Vec<f64> = samples
                    .iter()
                    .enumerate()
                    .map(|(i, s)| if i == 0 { s.1 } else { s.1 + max_tilt })
                    .collect();
                plan.runs.push(smooth_gates(samples, &lo, &hi));
            } else {
                plan.runs.push(smooth_band(samples, max_tilt));
            }
        };
        for (t, d) in ts.iter().zip(&drives) {
            match d {
                Some(d) => {
                    findings.mesh |= !d.exact;
                    let target = d.phi + offset;
                    let target = match (run.last(), pin) {
                        (Some(&(_, previous)), _) => near(target, previous),
                        (None, Some(held)) if *t == 0.0 => {
                            let target = near(target, held);
                            if (held - target).abs() <= max_tilt || faces_along(d) {
                                pinned = true;
                                held
                            } else {
                                target
                            }
                        }
                        (None, _) => target,
                    };
                    free.push(faces_along(d) && !(pinned && run.is_empty()));
                    drive_angles.push(track.at(*t));
                    run.push((*t, target));
                }
                None => flush(
                    &mut run,
                    &mut free,
                    &mut drive_angles,
                    &mut plan,
                    &mut pinned,
                ),
            }
        }
        flush(
            &mut run,
            &mut free,
            &mut drive_angles,
            &mut plan,
            &mut pinned,
        );
        plan
    }

    /// The tool's angle held at `phi` along `track` (a step between rings,
    /// decision record 0497), wherever that leans the tool no more than
    /// `limit` from the surface normal; elsewhere there is no angle, so the
    /// step is split there and the shared services link the pieces (OP-14).
    fn held_plan(&self, track: &Track, phi: f64, limit: f64, findings: &mut Findings) -> AxisPlan {
        let n = track.samples;
        let ts: Vec<f64> = (0..=n).map(|i| i as f64 / n as f64).collect();
        let drives: Vec<Option<Drive>> = parallel::map_in_order(&ts, |t| {
            let (x, th) = track.at(*t);
            self.drive(track, x, th)
        });
        let mut plan = AxisPlan::default();
        let mut run: Vec<(f64, f64)> = Vec::new();
        for (t, d) in ts.iter().zip(&drives) {
            match d {
                Some(d) if (near(d.phi, phi) - phi).abs() <= limit + 1e-9 => {
                    findings.mesh |= !d.exact;
                    run.push((*t, phi));
                }
                _ => {
                    if !run.is_empty() {
                        plan.runs.push(std::mem::take(&mut run));
                    }
                }
            }
        }
        if !run.is_empty() {
            plan.runs.push(run);
        }
        plan
    }

    /// The tool at `t` on `track`, or `None` where there is no surface or
    /// the region forbids a cut.
    fn node(&self, track: &Track, axis: &AxisPlan, t: f64) -> Option<Node> {
        self.node_or_lost(track, axis, t).0
    }

    /// [`Self::node`], and where it is `None`, the place, when the tool
    /// would be lost there because its shank would meet the part. Both
    /// come from the one drop of the cutting part on the seed's line, so
    /// the shank check never drops it on the same line again (OI-2286;
    /// the profile of #1014: every such drop repeated one just made).
    fn node_or_lost(
        &self,
        track: &Track,
        axis: &AxisPlan,
        t: f64,
    ) -> (Option<Node>, Option<Clash>) {
        let Some(drive) = self.drive_at(track, t) else {
            return (None, None);
        };
        // The plan's angle is continuous along the track; keep it so, and
        // take the normal's angle as its equivalent nearest it.
        let Some(phi) = axis.phi_at(t) else {
            return (None, None);
        };
        let a = Degrees(self.sense * (90.0 - phi));
        let axis_dir = self.input.rotary.tool_axis(a);
        // Where the drive's rays reach, the continuous seed: dropped along
        // the ray, turned about its centre to the planned axis (decision
        // record 0729, Q1 A). On a hidden surface the tool is placed touching
        // its drive point, as its reach was found (OP-20).
        let line = match track.contour {
            None => {
                let (x, th) = track.at(t);
                let Some(line) = self.ray_line(track.zone, x, th).and_then(|ray| {
                    rolling_seed(
                        self.input.surface,
                        self.drop_profile,
                        &ray,
                        drive.first,
                        axis_dir,
                    )
                }) else {
                    return (None, None);
                };
                line
            }
            Some(_) => ToolLine {
                origin: self.seed_tip(drive.point, drive.normal, axis_dir),
                axis: axis_dir,
            },
        };
        // On a hidden surface the tool is placed touching its drive point,
        // and rests there or higher (OP-20).
        let floor = track.contour.map(|_| 0.0);
        let contact = match floor {
            Some(floor) => self
                .input
                .surface
                .drop_tool_above(self.drop_profile, &line, floor),
            None => self.input.surface.drop_tool(self.drop_profile, &line),
        };
        let Some(contact) = contact else {
            return (None, None);
        };
        // Whether the shank, where wider than the cutting part, meets the
        // part on this line, asked at most once.
        let clash = std::cell::OnceCell::new();
        let clashes = || {
            *clash.get_or_init(|| {
                self.body.is_some() && self.shank_clashes_over(Some(&contact), &line, floor)
            })
        };
        let lost = || {
            clashes().then_some(Clash {
                at: crate::assemble::ShankBreak {
                    x: drive.point.x,
                    a: a.0,
                },
                point: drive.point,
            })
        };
        if let Some(region) = self.region
            && !region.allows(contact.contact, contact.tip, self.drop_profile, &line)
        {
            return (None, lost());
        }
        // The shank, where wider than the cutting part, must not meet the
        // part: the pass breaks there (decision record 0368, the owner's
        // answer on OI-1456).
        if track.contour.is_none() && clashes() {
            return (None, lost());
        }
        // On a hidden surface the tool must rest on its drive point, not on
        // something in the way between the samples where its axis was
        // found to reach, and the shank, where wider than the cutting part,
        // must not meet the part (OP-20).
        if track.contour.is_some() {
            let d = drive.point - contact.tip;
            let along = d.dot(axis_dir.get());
            let across = (d - axis_dir.get() * along).length();
            if hidden::to_tool(self.drop_profile, across, along) > self.tolerance || clashes() {
                return (None, lost());
            }
        }
        (
            Some(Node {
                t,
                a,
                contact,
                normal: drive.normal,
                phi_n: near(drive.phi, phi),
                phi,
                free: steep(&drive),
                raised: false,
            }),
            None,
        )
    }

    /// The line of the drive's ray at (`x`, `th`) in `zone`, as a tool line:
    /// through the ray's origin outside the part, its axis pointing out of
    /// the part. The line moves continuously with the track, wherever the
    /// ray's first surface point jumps (decision record 0729, Q1 A); a tool
    /// dropped on it can still jump where the part it rests on changes in a
    /// step, as beside a shoulder ([`rolling_seed`], issue #1223).
    fn ray_line(&self, zone: usize, x: f64, th: f64) -> Option<ToolLine> {
        let (s, c) = th.to_radians().sin_cos();
        let centre = match self.zones.get(zone) {
            Some(z) if z.centres.is_some() => z.centre_at(x),
            _ => (0.0, 0.0),
        };
        let outside = self.outside + centre.0.hypot(centre.1);
        Some(ToolLine {
            origin: Point3::new(x, centre.0 + outside * c, centre.1 + outside * s),
            axis: UnitVec3::new(Vec3::new(0.0, c, s)).ok()?,
        })
    }

    /// Where the tip goes for the tool's point with outward normal `-n` to
    /// sit on `p` (convex profiles), or on the axis through `p` otherwise:
    /// the seed on a hidden surface, where the tool is placed touching its
    /// drive point (OP-20).
    fn seed_tip(&self, p: Point3, n: UnitVec3, axis: UnitVec3) -> Point3 {
        if !self.convex {
            return p;
        }
        let t = axis.get();
        let d = -n.get();
        let along = d.dot(t);
        let radial = d - t * along;
        let b = radial.length();
        let angle = along.atan2(b).min(0.0);
        let Some(q) = self.drop_profile.point_for_normal(angle) else {
            return p;
        };
        let e = if b > 1e-12 {
            radial * (1.0 / b)
        } else {
            Vec3::ZERO
        };
        // A flat bottom's contact is not unique near the normal: the corner
        // on the drive point flips sides as the axis crosses the normal, and
        // the planned axis is only within a few 1e-6 rad of it, so neighbouring
        // points jumped by the tool's diameter (decision record 0363 item 2,
        // OI-337). Such a tool's seed moves from its centre to its corner in
        // step with the lean, reaching the corner at `FLAT_BLEND`; the drop
        // then lowers it onto the surface. A round bottom is seeded as before.
        let radius = if self.flat_bottom {
            q.radius.0 * (b / FLAT_BLEND).min(1.0)
        } else {
            q.radius.0
        };
        p + (-(t * q.height.0 + e * radius))
    }

    /// The original tool's tip for a grown-tool drop.
    fn tip(&self, n: &Node) -> Point3 {
        let axis = self.input.rotary.tool_axis(n.a);
        n.contact.tip + axis.get() * self.leave
    }

    fn cut_point(&self, n: &Node) -> CutPoint {
        let tip = self.tip(n);
        let axis = self.input.rotary.tool_axis(n.a);
        let contact = if self.leave > 0.0 {
            cutter::cutter_contact(self.input.tool, tip, axis, n.contact.contact)
        } else {
            n.contact.contact
        };
        CutPoint {
            tip,
            a: n.a,
            contact,
        }
    }

    /// The error of the straight machine move from `a` to `b` at the node
    /// `at` between them: the tool is dropped along its axis at that machine
    /// pose, and the distance it moves is taken along the surface normal.
    /// Positive when the move would cut into the surface, negative when it
    /// would leave material; `None` when there is no surface under it. A is
    /// linear in the track parameter, so the straight move reaches the same
    /// fraction of every axis.
    ///
    /// On a hidden surface (OP-20) a cut in is the depth inside the tool,
    /// at the straight move's pose, of the point the drop came to rest on:
    /// there the axis is far from the normal and changes quickly at an
    /// edge, and the drive normal does not measure it.
    fn deviation(&self, track: &Track, a: &Node, b: &Node, at: &Node) -> Option<f64> {
        let (line, contact) = self.straight_drop(a, b, at);
        self.deviation_of(track, at, &line, contact)
    }

    /// The straight move's line from `a` to `b` at `at`, and the cutting
    /// part's drop on it: [`Self::deviation`] reads the one, and the shank
    /// check of the same pose reuses it rather than dropping the cutting
    /// part on the same line again (OI-2286).
    fn straight_drop(&self, a: &Node, b: &Node, at: &Node) -> (ToolLine, Option<Contact>) {
        let (line, _) = self.straight_pose(a, b, at);
        let contact = self.input.surface.drop_tool(self.drop_profile, &line);
        (line, contact)
    }

    /// Whether the shank, where wider than the cutting part, meets the part
    /// on `line`, where the cutting part's drop is `contact`.
    fn clashes_on(&self, line: &ToolLine, contact: Option<&Contact>) -> bool {
        self.body.is_some() && self.shank_clashes_over(contact, line, None)
    }

    /// The test of a Limit tool load layer's move from `p` to `q` with the
    /// Thorough gouge check off (decision record 0767): the tool is
    /// [clear](Self::layer_pose_clear) at both ends and at the move's middle
    /// on the machine's straight move, as the strategy tests its own moves
    /// at their middles. Each point is asked once where one move ends where
    /// the next starts.
    fn layer_check(&self) -> impl FnMut(&CutPoint, &CutPoint) -> Result<bool> + '_ {
        let mut last: Option<(Point3, bool)> = None;
        move |p: &CutPoint, q: &CutPoint| {
            let clear = |c: &CutPoint| self.layer_pose_clear(c);
            let from = match last {
                Some((tip, was)) if tip == p.tip => was,
                _ => clear(p),
            };
            let to = clear(q);
            last = Some((q.tip, to));
            self.cancel.check()?;
            Ok(from && to && clear(&crate::load_relief::blend(&self.input.rotary, p, q, 0.5)))
        }
    }

    /// Whether the tool at the cut point `p` (a point of a Limit tool load
    /// layer) is proven to cut no deeper into the part than the allowance:
    /// the surface's gap query for the (grown) cutting part at that one pose,
    /// with the shank where it is wider than the cutting part, counted to
    /// the layer below each face, as the Thorough gouge check measures a
    /// sample (decision record 0767). A layer point is its pass's raised
    /// along the tool's axis; where the part stands over the pass (an
    /// overhang), the raised tool can meet it. A pose the query does not
    /// settle within [`SAMPLE_PIECES`] counts as not clear. The shank, where
    /// wider than the cutting part, is asked on its own
    /// ([`hidden::shank_disc`]): a flat cylinder from where it starts up to
    /// the part's far side along the axis, not one cylinder of its radius
    /// down to the tip, which would meet the walls of a groove narrower than
    /// the shank that the cutting part fits in. A shank whose disc cannot
    /// be built (the part reaching further above it than a tool profile may
    /// be long, or a reach that is not a number) counts as not clear.
    fn layer_pose_clear(&self, p: &CutPoint) -> bool {
        let axis = self.input.rotary.tool_axis(p.a);
        let origin = p.tip + axis.get() * (-self.leave);
        let query = GapQuery::pose(LAYER * self.allowed)
            .accept_above(-self.allowed)
            .within_pieces(SAMPLE_PIECES);
        let clear = |profile: &RevolvedProfile, origin: Point3| {
            self.input
                .surface
                .tool_gap(profile, &ToolLine { origin, axis }, &query)
                .is_none_or(|g| proven(&g, self.allowed))
        };
        if !clear(self.drop_profile, origin) {
            return false;
        }
        // The shank as given, not gated by the body: a shank the body drops
        // because its radius or height is not finite reaches
        // `ShankDisc::Invalid` below rather than passing as no shank.
        let shank = self.input.shank;
        let Some(start) =
            shank.map(|s| (s.height + self.leave).max(self.drop_profile.end().height.0))
        else {
            return true;
        };
        let base = origin + axis.get() * start;
        // The part's extent above where the shank starts: its bounds'
        // farthest corner along the axis, with the allowance to spare.
        let b = self.input.surface.bounds();
        let reach = [b.min.x, b.max.x]
            .into_iter()
            .flat_map(|x| [b.min.y, b.max.y].into_iter().map(move |y| (x, y)))
            .flat_map(|(x, y)| {
                [b.min.z, b.max.z]
                    .into_iter()
                    .map(move |z| Point3::new(x, y, z))
            })
            .map(|c| (c - base).dot(axis.get()))
            .fold(f64::NEG_INFINITY, f64::max)
            + self.allowed;
        match hidden::shank_disc(self.drop_profile, shank, self.leave, reach) {
            hidden::ShankDisc::None => true,
            hidden::ShankDisc::Disc(disc, height) => clear(&disc, origin + axis.get() * height),
            // A shank that cannot be measured is not proven clear.
            hidden::ShankDisc::Invalid => false,
        }
    }

    /// [`Self::deviation`] from the straight move's `line` at `at` and the
    /// cutting part's drop `contact` on it.
    fn deviation_of(
        &self,
        track: &Track,
        at: &Node,
        line: &ToolLine,
        contact: Option<Contact>,
    ) -> Option<f64> {
        contact.map(|c| {
            // A cut in is also read at the face the dropped tool rests on:
            // its drop along the axis times the cosine between the axis and
            // that face's normal, on every pass. The readings below are at
            // the drive point, or at the rest point's depth inside the tool,
            // which is nothing at a flat end's rim, so a move that cuts in
            // with the rim passed them (decision record 0729, plan
            // step 2, O3; review finding F2).
            let at_contact = || {
                let cos = self
                    .input
                    .surface
                    .project(c.contact)
                    .map_or(1.0, |sp| line.axis.get().dot(sp.normal.get()).abs());
                c.offset * cos
            };
            if track.contour.is_some() && c.offset > 0.0 {
                let d = c.contact - line.origin;
                let along = d.dot(line.axis.get());
                let across = (d - line.axis.get() * along).length();
                return hidden::to_tool(self.drop_profile, across, along)
                    .min(c.offset)
                    .max(at_contact());
            }
            let along = line.axis.get().dot(at.normal.get()).max(0.0);
            // A cut in is never read at less than half its depth along
            // the axis: on a face steep along X (a blisk's blade) the drive
            // normal is nearly across the tool axis, and a drop of tenths
            // of a millimetre read as thousandths (decision record 0363
            // item 2). A wall the tool only slides on is a wall move.
            if c.offset > 0.0 {
                (c.offset * along.max(MIN_ALONG)).max(at_contact())
            } else {
                c.offset * along
            }
        })
    }

    /// The tool's line and A on the straight machine move from `a` to `b`
    /// at the track parameter of `at`.
    fn straight_pose(&self, a: &Node, b: &Node, at: &Node) -> (ToolLine, Degrees) {
        let rotary = &self.input.rotary;
        let span = b.t - a.t;
        let frac = if span > 0.0 { (at.t - a.t) / span } else { 0.5 };
        let (pa, pb) = (
            rotary.to_axis(a.contact.tip, a.a),
            rotary.to_axis(b.contact.tip, b.a),
        );
        let lin = AxisPosition {
            along: pa.along + frac * (pb.along - pa.along),
            across: pa.across + frac * (pb.across - pa.across),
            height: pa.height + frac * (pb.height - pa.height),
        };
        let a_lin = Degrees(a.a.0 + frac * (crate::rotary::nearest_turn(b.a, a.a).0 - a.a.0));
        let line = ToolLine {
            origin: rotary.to_model(lin, a_lin),
            axis: rotary.tool_axis(a_lin),
        };
        (line, a_lin)
    }

    /// The tool at the middle of the straight move from `a` to `b` (at the
    /// track parameter of `at`), raised along its axis until it touches
    /// (decision record 0363 item 2): where the drive point passes from one
    /// surface to another in a concave corner, the seeded tool lands on one
    /// side or the other however close the two points are, and the straight
    /// move between them would dip into the corner. This pose touches both,
    /// so the move is kept as two moves through it.
    fn raised(&self, a: &Node, b: &Node, at: &Node) -> Option<Node> {
        let (_, contact) = self.straight_drop(a, b, at);
        self.raised_on(a, b, at, contact)
    }

    /// [`Self::raised`] with the drop on the straight move's line at `at`
    /// already made (`contact`), as the move test makes it: the tool is not
    /// dropped on the same line again (OI-2286).
    ///
    /// `None` also where the region forbids cutting with the tool there
    /// (OI-138; issue #1222): the drop on the straight move's line can rest
    /// on another surface than the seeded tools at its ends, across the
    /// region's edge, and a cut point is never made there.
    fn raised_on(&self, a: &Node, b: &Node, at: &Node, contact: Option<Contact>) -> Option<Node> {
        let (line, a_lin) = self.straight_pose(a, b, at);
        let contact = contact?;
        if self.forbids(&line, &contact) {
            return None;
        }
        Some(Node {
            t: at.t,
            a: a_lin,
            contact,
            phi: 90.0 - self.sense * a_lin.0,
            raised: true,
            ..*at
        })
    }

    /// Whether the region forbids cutting with the tool dropped on `line`
    /// resting at `contact` (OI-138).
    fn forbids(&self, line: &ToolLine, contact: &Contact) -> bool {
        self.region
            .is_some_and(|r| !r.allows(contact.contact, contact.tip, self.drop_profile, line))
    }

    /// The tool at the middle of the straight move from `a` to `b`, dropped
    /// along the move's own axis there until it touches, whatever the track
    /// parameters of the two ends (issue #1213), and how far the straight
    /// move cuts into the part there (as [`Self::deviation_of`] reads it).
    /// Where the drive finds no tool at a move's middle, the move has no
    /// middle node to split at; at a sharp convex edge (a blade's tip) its
    /// two ends can rest on the faces either side of the edge, at one track
    /// parameter, and the straight move between them cuts the corner off
    /// the edge. Split there instead, the tool rolls round the edge in
    /// short moves. `None` where the tool dropped there touches nothing, or
    /// where its shank, wider than the cutting part, meets the part; no
    /// tool with how far the move cuts in where the region forbids cutting
    /// with it (issue #1222).
    fn pivot(&self, track: &Track, a: &Node, b: &Node) -> Option<(Option<Node>, f64)> {
        let at = Node {
            t: 0.5 * (a.t + b.t),
            ..*a
        };
        let (line, contact) = self.straight_drop(a, b, &at);
        if contact.is_none() || self.clashes_on(&line, contact.as_ref()) {
            return None;
        }
        let over = self.deviation_of(track, &at, &line, contact)?;
        Some((self.raised_on(a, b, &at, contact), over))
    }

    /// How far the tool's tip travels over the part on the straight move
    /// from `a` to `b`: the larger of the straight distance between its ends
    /// and the arc A turns it through at its distance from the rotary axis.
    fn travel(&self, a: &Node, b: &Node) -> f64 {
        let turn = (crate::rotary::nearest_turn(b.a, a.a).0 - a.a.0)
            .abs()
            .to_radians();
        let (pa, pb) = (a.contact.tip, b.contact.tip);
        let r = pa.y.hypot(pa.z).max(pb.y.hypot(pb.z));
        (pb - pa).length().max(turn * r)
    }

    /// Whether a move whose tip travels further than [`reach`](Plan::reach)
    /// fails the move test at one of the poses a quarter of the reach apart
    /// along it (decision record 0363 item 2). A move that travels no
    /// further is tested at its middle and quarter points alone, as before,
    /// and so is a long move that holds at every pose: it is kept whole.
    fn long_move_cuts(&self, track: &Track, axis: &AxisPlan, a: &Node, b: &Node) -> bool {
        let travel = self.travel(a, b);
        if travel <= self.reach {
            return false;
        }
        let n = ((4.0 * travel / self.reach).ceil() as usize).clamp(4, MAX_TEST_POSES);
        (1..n).any(|k| {
            let t = a.t + (b.t - a.t) * k as f64 / n as f64;
            match self.node(track, axis, t) {
                Some(at) => self
                    .deviation(track, a, b, &at)
                    .is_none_or(|e| e.abs() > self.chord),
                None => self.gappy(track),
            }
        })
    }

    /// Whether the move from `a` to `b` is a wall move (decision record 0050
    /// item 2; decision record 0363 item 2, OI-337): its tip moves across the
    /// tool axis, and A turns the tool's edge, by less than the tolerance, so
    /// the machine moves the tool
    /// along its own axis, which sweeps only the tool's own body above the
    /// lower end and cuts nothing that end does not. A wall across the rotary
    /// axis (a shoulder, a held region's face, a tab meeting the part) makes
    /// the drop height jump there, which no halving removes; the move between
    /// is kept, as path assembly keeps it for the other strategies.
    fn wall_move(&self, a: &Node, b: &Node) -> bool {
        let rotary = &self.input.rotary;
        let mid = Degrees(0.5 * (a.a.0 + crate::rotary::nearest_turn(b.a, a.a).0));
        let axis = rotary.tool_axis(mid).get();
        let d = b.contact.tip - a.contact.tip;
        let turn = (crate::rotary::nearest_turn(b.a, a.a).0 - a.a.0)
            .abs()
            .to_radians();
        let r = a.contact.tip.y.hypot(a.contact.tip.z) + self.reach;
        (d - axis * d.dot(axis)).length() < self.tolerance && turn * r < self.tolerance
    }

    /// The node nearest `bad_t` where the tool may still cut, by bisection
    /// from `from`.
    fn edge(&self, track: &Track, axis: &AxisPlan, from: &Node, bad_t: f64) -> Option<Node> {
        let (mut good, mut bad) = (from.t, bad_t);
        let mut best = None;
        for _ in 0..EDGE_STEPS {
            let mid = 0.5 * (good + bad);
            match self.node(track, axis, mid) {
                Some(n) => {
                    good = mid;
                    best = Some(n);
                }
                None => bad = mid,
            }
        }
        best
    }

    /// Halves the move `a` to `b` until it is within the chord at its
    /// middle and at the middles of its halves; pushes the points after `a`,
    /// ending with `b`. `None` marks a gap where the region forbids cutting.
    fn refine(
        &self,
        track: &Track,
        axis: &AxisPlan,
        a: &Node,
        b: &Node,
        depth: u32,
        out: &mut Refined,
    ) -> Result<()> {
        if depth == 0 {
            out.gouge_splits = GOUGE_SPLITS;
        }
        self.refine_from(track, axis, a, b, depth, None, out)
    }

    /// [`refine`](Self::refine) with the drop at the middle already known
    /// (`Some(middle)`), as it is for each half of a move that was split: the
    /// quarter points of the move are the middles of its halves, so each
    /// drop is made once (decision record 0133). A middle comes as
    /// [`Self::node_or_lost`] gives it: where it is lost, whether the
    /// shank broke it is known from the same drop, and the cutting part is
    /// not dropped on its line again (OI-2286).
    #[allow(clippy::too_many_arguments)]
    fn refine_from(
        &self,
        track: &Track,
        axis: &AxisPlan,
        a: &Node,
        b: &Node,
        depth: u32,
        middle: Option<(Option<Node>, Option<Clash>)>,
        out: &mut Refined,
    ) -> Result<()> {
        let t = 0.5 * (a.t + b.t);
        // On a hidden surface a test pose where the shank meets the part
        // fails too (OP-20).
        // A middle lost because the shank would meet the part breaks the
        // pass, as on a hidden surface (decision record 0368).
        let (middle, shank_mid) = middle.unwrap_or_else(|| self.node_or_lost(track, axis, t));
        // Set where the pass breaks on this move: the move is then a link,
        // not a cut, and the gouge check has nothing to prove on it (the
        // review of 2 Dec 2026, the broken-move finding).
        let mut broken = false;
        match middle {
            Some(mid) => {
                let (mid_line, mid_drop) = self.straight_drop(a, b, &mid);
                let over = self.deviation_of(track, &mid, &mid_line, mid_drop);
                let clash_mid = || self.clashes_on(&mid_line, mid_drop.as_ref());
                let error = over.unwrap_or(0.0);
                let jumps = self.travel(a, b) > self.reach;
                if depth < MAX_DEPTH {
                    // The straight move must hold at the quarter points too.
                    // A quarter with no material under it is no reason to
                    // split, unless a region constraint forbids cutting
                    // there: then the half finds the gap as it would at its
                    // own middle. A test pose of the straight move that meets
                    // no surface while the drive has one there says nothing
                    // about the move: between thin walls (the blades of a
                    // blisk) all three can miss while the tool sweeps through
                    // a wall between them, so the move is split (decision
                    // record 0363 item 2).
                    let quarter = |(n, _): &(Option<Node>, _)| match n {
                        Some(q) => {
                            let (line, drop) = self.straight_drop(a, b, q);
                            self.deviation_of(track, q, &line, drop)
                                .is_none_or(|e| e.abs() > self.chord)
                                || self.clashes_on(&line, drop.as_ref())
                        }
                        None => self.gappy(track),
                    };
                    let first = self.node_or_lost(track, axis, 0.5 * (a.t + mid.t));
                    let second = self.node_or_lost(track, axis, 0.5 * (mid.t + b.t));
                    if over.is_none_or(|e| e.abs() > self.chord)
                        || clash_mid()
                        || self.long_move_cuts(track, axis, a, b)
                        || quarter(&first)
                        || quarter(&second)
                    {
                        self.refine_from(track, axis, a, &mid, depth + 1, Some(first), out)?;
                        return self.refine_from(
                            track,
                            axis,
                            &mid,
                            b,
                            depth + 1,
                            Some(second),
                            out,
                        );
                    }
                } else if clash_mid() {
                    // The shank still meets the part after every halving:
                    // the pass breaks here, and the move is a link.
                    out.breaks.push(Clash {
                        at: crate::assemble::ShankBreak {
                            x: mid.contact.contact.x,
                            a: mid.a.0,
                        },
                        point: mid.contact.contact,
                    });
                    out.points.push(None);
                    broken = true;
                } else if (error.abs() > self.chord || jumps) && !self.wall_move(a, b) {
                    // After every halving the tool still cuts in, or still
                    // jumps further than its radius between two points as
                    // good as equal on the track (where the drive passes
                    // from one surface to another): the move is kept only as
                    // moves through the raised tool at its middle. A cut in
                    // past the chord is raised too, not only one past the
                    // tolerance: after every halving the move is read at its
                    // middle alone (the track's middle can be on another
                    // surface, so there are no quarter points), and the chord
                    // is the margin for what one reading does not see
                    // between its ends (issue #1095: a move 0.86 mm long
                    // along a crank web's edge read 0.0093 mm at its middle
                    // and cut 0.0107 mm).
                    let raise = (error > self.chord || jumps) && depth < MAX_DEPTH + RAISES;
                    if raise && let Some(raised) = self.raised_on(a, b, &mid, mid_drop) {
                        self.refine_from(track, axis, a, &raised, depth + 1, None, out)?;
                        return self.refine_from(track, axis, &raised, b, depth + 1, None, out);
                    }
                    // A raised tool where the region forbids cutting is no
                    // cut point (issue #1222): the move is kept unraised
                    // only where it neither cuts in past the tolerance nor
                    // jumps further than the tool's reach (read at its
                    // middle alone, a move that jumps is not tested away
                    // from it, as a move with no middle is not, issue
                    // #1009), and otherwise the pass breaks there, as at the
                    // region's edge.
                    let forbidden = raise && mid_drop.is_some_and(|c| self.forbids(&mid_line, &c));
                    if forbidden && (error > self.tolerance || jumps) {
                        out.points.push(None);
                        broken = true;
                    } else if error > self.tolerance && !self.thorough {
                        // Without the Thorough gouge check, as before it: a
                        // pass on a hidden surface breaks where it cannot be
                        // kept within the tolerance (OP-20), and any other is
                        // refused.
                        if track.contour.is_none() {
                            return Err(PathError::refused(
                                crate::topic::SIMULTANEOUS_FINISHING,
                                format!(
                                    "simultaneous finishing cannot keep the move to {xp1}, A \
                                     {:.3} within the tolerance: it would cut {error:.4} mm into \
                                     the surface; the tool jumps between two surfaces there (a \
                                     sharp edge, or a wall the drive meets), so a smaller largest \
                                     tilt or angle step does not help: limit the operation to a \
                                     region away from it, or finish that part with helical \
                                     finishing",
                                    b.a.0,
                                    xp1 = crate::words::x(b.contact.tip.x)
                                ),
                            ));
                        }
                        out.points.push(None);
                        broken = true;
                    } else if error > self.tolerance {
                        // The pass breaks where it cannot be kept within the
                        // tolerance, on every pass (OP-20; decision record
                        // 0729, Q4): the move is left out and the
                        // place marked, never refused.
                        out.gouges.push(self.gouge(
                            a,
                            b,
                            error,
                            Some(mid.contact.contact),
                            None,
                            true,
                        ));
                        out.points.push(None);
                        out.points.push(Some(*b));
                        return Ok(());
                    }
                    if -error > self.tolerance {
                        out.under = out.under.max(-error);
                    }
                }
            }
            None if (self.gappy(track) || shank_mid.is_some()) && depth < MAX_DEPTH => {
                out.breaks.extend(shank_mid);
                if let Some(left) = self.edge(track, axis, a, t) {
                    self.refine(track, axis, a, &left, depth + 1, out)?;
                }
                out.points.push(None);
                match self.edge(track, axis, b, t) {
                    Some(right) => {
                        out.points.push(Some(right));
                        self.refine(track, axis, &right, b, depth + 1, out)?;
                    }
                    None => out.points.push(Some(*b)),
                }
                return Ok(());
            }
            // A contour's tool that cannot reach its drive point at the
            // middle after every halving: the pass breaks there (OP-20).
            None if track.contour.is_some() || shank_mid.is_some() => {
                out.breaks.extend(shank_mid);
                out.points.push(None);
                broken = true;
            }
            // No tool at the middle of a move that travels further than the
            // tool reaches: nothing tests the straight move, and its two
            // ends can be on different surfaces (a jump of the drive that
            // its seeds straddle), so it is not fed. The pass breaks there
            // and the two ends are linked (OP-12; issue #1009). On the STEP
            // blisk such moves, up to 31 mm long with A turning up to 90
            // degrees, cut up to 0.9 mm into the part.
            None if self.travel(a, b) > self.reach => {
                out.points.push(None);
                broken = true;
            }
            // A shorter one is kept: a middle with nothing under it (a hole
            // or a seam narrower than the tool) is no reason to break. But
            // where the straight move would cut in at its middle by more
            // than the chord (its ends either side of a sharp convex edge,
            // where the drive found nothing between them), it is kept as
            // two moves through the tool dropped at its middle, as often as
            // a raised move is (issue #1213). Over a hole or a seam the tool
            // there rests on its rims, no higher than the move, and nothing
            // changes.
            //
            // Where the region forbids cutting with the tool there (issue
            // #1222), the move is kept whole only within the tolerance, and
            // otherwise the pass breaks there.
            None => {
                if depth < MAX_DEPTH + RAISES
                    && self.travel(a, b) > self.chord
                    && let Some((pivot, over)) = self.pivot(track, a, b)
                    && over > self.chord
                {
                    match pivot {
                        Some(pivot) => {
                            self.refine_from(track, axis, a, &pivot, depth + 1, None, out)?;
                            return self.refine_from(track, axis, &pivot, b, depth + 1, None, out);
                        }
                        None if over > self.tolerance => {
                            out.points.push(None);
                            broken = true;
                        }
                        None => {}
                    }
                }
            }
        }
        // The proof (decision record 0729, Q3), with the Thorough
        // gouge check on: the move is kept only when the whole cutting part over the
        // whole move cuts no deeper than allowed. One that fails is halved,
        // then raised at its middle; after that it is left out and the place
        // marked.
        let proof = (self.thorough && !broken)
            .then(|| self.gouges(a, b))
            .flatten();
        self.cancel.check()?;
        if let Some((cut, deepest, thin, found)) = proof {
            // A thin wall stays thin however the move is split.
            if thin.is_none() && depth < MAX_DEPTH + RAISES && out.gouge_splits > 0 {
                out.gouge_splits -= 1;
                // With no tool at the middle, the move is split at the tool
                // dropped at the middle of the straight move (issue #1213),
                // whose track parameter is the two ends' middle even where
                // the two are equal.
                let split = match middle {
                    Some(m) if depth < MAX_DEPTH => Some(m).filter(|m| m.t > a.t && m.t < b.t),
                    Some(m) => self.raised(a, b, &m).filter(|m| m.t > a.t && m.t < b.t),
                    None => self.pivot(track, a, b).and_then(|(p, _)| p),
                };
                if let Some(m) = split {
                    self.refine_from(track, axis, a, &m, depth + 1, None, out)?;
                    return self.refine_from(track, axis, &m, b, depth + 1, None, out);
                }
            }
            out.gouges.push(self.gouge(a, b, cut, deepest, thin, found));
            out.points.push(None);
        }
        out.points.push(Some(*b));
        Ok(())
    }

    /// A face's turn that helical finishing fitted at `x` (`passes`), with
    /// each of its moves proven as every other move is: one the check
    /// cannot prove within the tolerance is halved at the turn's own point
    /// in the middle, up to [`MAX_DEPTH`] times and [`GOUGE_SPLITS`] times a
    /// pass, as the drive's moves are (not beside a thin wall, which stays
    /// thin however a move is split), and otherwise left out,
    /// the pass breaking there, and its place marked in `gouges`. For a
    /// turn beyond the target's ends, where the drive finds no surface (the
    /// part's end face beside a tab shorter than the tool's radius, issue
    /// 404; the review of 2 Dec 2026 on `c7fa6a09`, the owner's answer
    /// Q-1057-F1B B). The passes come back marked proven.
    fn proven_turn(
        &self,
        passes: Vec<Pass>,
        grown: &RevolvedProfile,
        x: f64,
        gouges: &mut Vec<Gouge>,
    ) -> Result<Vec<Pass>> {
        let mut out = Vec::new();
        for pass in passes {
            let mut points: Vec<CutPoint> = Vec::new();
            let mut iter = pass.points.iter().copied();
            let Some(first) = iter.next() else {
                continue;
            };
            points.push(first);
            let mut from = first;
            let mut splits = GOUGE_SPLITS;
            for to in iter {
                self.turn_move(
                    from,
                    to,
                    (0, &mut splits),
                    (grown, x),
                    &pass,
                    &mut points,
                    &mut out,
                    gouges,
                )?;
                from = to;
            }
            if points.len() > 1 {
                out.push(Pass {
                    points,
                    proven: true,
                    ..pass.clone()
                });
            }
        }
        Ok(out)
    }

    /// One move of a face's turn, from `p` to `q`, proven or halved or left
    /// out (see [`proven_turn`](Self::proven_turn)): the points kept go on
    /// `points`, and a pass broken by a move left out goes on `out`.
    #[allow(clippy::too_many_arguments)]
    fn turn_move(
        &self,
        p: CutPoint,
        q: CutPoint,
        (depth, splits): (u32, &mut u32),
        (grown, x): (&RevolvedProfile, f64),
        template: &Pass,
        points: &mut Vec<CutPoint>,
        out: &mut Vec<Pass>,
        gouges: &mut Vec<Gouge>,
    ) -> Result<()> {
        // The check measures the grown tool, whose tip lies the stock to
        // leave below the cut point's along the tool's axis.
        let grown_tip =
            |c: &CutPoint| c.tip + self.input.rotary.tool_axis(c.a).get() * (-self.leave);
        let proof = self.gouges_between((p.a, grown_tip(&p)), (q.a, grown_tip(&q)));
        self.cancel.check()?;
        let Some((cut, deepest, thin, found)) = proof else {
            points.push(q);
            return Ok(());
        };
        if thin.is_none() && depth < MAX_DEPTH && *splits > 0 {
            *splits -= 1;
            let middle = p.a.0 + 0.5 * (crate::rotary::nearest_turn(q.a, p.a).0 - p.a.0);
            if let Some(m) = crate::helical::turn_point(
                self.input,
                self.region,
                (grown, self.leave),
                self.tolerance,
                x,
                middle,
            ) {
                self.turn_move(
                    p,
                    m,
                    (depth + 1, &mut *splits),
                    (grown, x),
                    template,
                    points,
                    out,
                    gouges,
                )?;
                return self.turn_move(
                    m,
                    q,
                    (depth + 1, &mut *splits),
                    (grown, x),
                    template,
                    points,
                    out,
                    gouges,
                );
            }
        }
        gouges.push(self.gouge_between(
            (p.a, p.contact),
            (q.a, q.contact),
            (cut, deepest, thin, found),
        ));
        if points.len() > 1 {
            out.push(Pass {
                points: std::mem::take(points),
                proven: true,
                ..template.clone()
            });
        } else {
            points.clear();
        }
        points.push(q);
        Ok(())
    }

    /// Where the move from `a` to `b` cuts deeper into the surface than
    /// allowed, at any pose of the whole tool along it: about how deep, and
    /// the deepest surface point found, if the check found one on the part.
    /// `None` when proven within it (decision record 0729, Q3).
    ///
    /// The machine moves X, Y, Z and A together in straight proportion, so
    /// seen from the part the tool shifts straight in the machine's frame
    /// while that frame turns about the rotary axis by the change in A.
    /// That is the motion the query bounds ([`GapQuery::rotating`]), with
    /// the shift as it is seen at the first pose, so the proof is for the
    /// move itself and the whole allowance is the check's.
    fn gouges(&self, a: &Node, b: &Node) -> Option<Proof> {
        self.gouges_between((a.a, a.contact.tip), (b.a, b.contact.tip))
    }

    /// [`gouges`](Self::gouges) for the move from the (grown) tool's tip
    /// `t0` at A `a` to its tip `t1` at A `b`, wherever the two came from.
    fn gouges_between(
        &self,
        (a, t0): (Degrees, Point3),
        (b, t1): (Degrees, Point3),
    ) -> Option<Proof> {
        let rotary = &self.input.rotary;
        let (a0, a1) = (a, Degrees(crate::rotary::nearest_turn(b, a).0));
        let pb = rotary.to_axis(t1, b);
        let sweep = rotary.to_model(pb, a0) - t0;
        let axis = rotary.tool_axis(a0);
        let rotation = axis_turn(rotary, a0, a1, pb);
        let angle = rotation.map_or(0.0, |r| r.angle);
        // The part of the move from `f0` to `f1`: its first pose and the
        // same motion from there (turns about one line commute).
        let part = |f0: f64, f1: f64| {
            let turn = |v: Vec3, by: f64| {
                rotation.map_or(v, |r| {
                    let n = r.axis.get();
                    let along = n * v.dot(n);
                    let (s, c) = by.sin_cos();
                    along + (v - along) * c + n.cross(v) * s
                })
            };
            let start = t0 + sweep * f0;
            let origin = rotation.map_or(start, |r| r.point + turn(start - r.point, f0 * angle));
            let line = ToolLine {
                origin,
                axis: UnitVec3::new(turn(axis.get(), f0 * angle)).unwrap_or(axis),
            };
            let mut query = move_query(turn(sweep * (f1 - f0), f0 * angle), self.allowed);
            if let Some(r) = rotation {
                query = query.rotating(crate::gap::Rotation {
                    angle: (f1 - f0) * angle,
                    ..r
                });
            }
            (line, query)
        };
        // How far any tool point moves over the whole move, at most: the
        // shift, and the turn of the point furthest from the line turned
        // about (the tool reaches no further than its top and radius from
        // the tip).
        let tool_reach = self.drop_profile.top() + self.drop_profile.cutting_radius();
        let mut reach = 0.0_f64;
        let furthest = rotation.map_or(0.0, |r| {
            let n = r.axis.get();
            let off = |p: Point3| {
                let d = p - r.point;
                (d - n * d.dot(n)).length()
            };
            // A turn keeps each point's distance from the line, and only
            // points within the part's own reach of it, plus the layer, the
            // largest growth and the shift, can come near a face: the turn
            // of points further out does not matter.
            let b = self.input.surface.bounds();
            let mut part = 0.0_f64;
            for x in [b.min.x, b.max.x] {
                for y in [b.min.y, b.max.y] {
                    for z in [b.min.z, b.max.z] {
                        part = part.max(off(Point3::new(x, y, z)));
                    }
                }
            }
            let near = part
                + LAYER * self.allowed
                + self.checks.first().map_or(0.0, |c| c.0)
                + self
                    .proof
                    .map_or(0.0, crate::move_proof::MoveProof::largest_error)
                + sweep.length();
            reach = near;
            (off(t0).max(off(t0 + sweep)) + tool_reach).min(near)
        });
        let travel = sweep.length() + angle.abs() * furthest;
        // The proof by separation first (decision record 0752): a move it
        // proves is within the allowance at every pose. For one it does not,
        // the pose where it first fails is asked at the finest growth of the
        // sampled check, which gives the place and depth of a failure there;
        // a move that pose does not fail goes to the sampled check whole,
        // which may still prove it.
        let pose = |f: f64| part(f, f).0;
        let mut failed = None;
        if let Some(proof) = self.proof {
            let motion = crate::move_proof::Motion {
                t0,
                sweep,
                axis: axis.get(),
                turn: rotation.map(|r| crate::move_proof::Turn {
                    point: r.point,
                    axis: r.axis.get(),
                    angle,
                }),
                reach: rotation.map_or(0.0, |_| reach),
                travel,
            };
            match proof.settle(&motion, &|| self.cancel.is_cancelled()) {
                crate::move_proof::Settled::Yes | crate::move_proof::Settled::Cancelled => {
                    return None;
                }
                crate::move_proof::Settled::No(at) => {
                    failed = self.failing_pose(&pose(at));
                }
            }
        }
        let found = failed.or_else(|| {
            check_motion_until(
                self.input.surface,
                self.checks,
                self.allowed,
                travel,
                &pose,
                Some(&part),
                Some(self.cancel),
            )
        });
        let (g, grown, profile) = found?;
        let query = move_query(Vec3::ZERO, self.allowed);
        let thin = self.thin_wall(&grown, &query, &g, profile);
        // A cut is called found only when a real tool point is confirmed
        // inside the part, deeper than allowed, by its own distance to the
        // surface: the measure's depth below one face is not that distance
        // at a part's edge (lane SE-PERF's replay of the 363 reports, 28
        // Nov 2026), so a measured point alone is a move not proven, not a
        // gouge (the project owner's answer of 29 Nov 2026). The real tool
        // is the checked one less its growth.
        let growth = self
            .checks
            .iter()
            .find(|(_, p)| std::ptr::eq(p, profile))
            .map_or(0.0, |c| c.0);
        let confirmed = (g.upper < -self.allowed)
            .then(|| depth_inside(self.input.surface, &g))
            .flatten()
            .map(|d| d - growth)
            .filter(|d| *d > self.allowed);
        Some((
            confirmed.unwrap_or(self.allowed),
            surface_witness(&g),
            thin,
            confirmed.is_some(),
        ))
    }

    /// The sampled check's finest answer at the tool's pose `line`: the
    /// answer, the grown tool's line and its profile when the tool grown by
    /// the finest growth cuts deeper than allowed there, `None` when it does
    /// not (decision record 0752). Where the finest sample fails, so does
    /// the sampled check of the move, at that pose or before.
    fn failing_pose(&self, line: &ToolLine) -> Option<Failed<'a>> {
        if self.cancel.is_cancelled() {
            return None;
        }
        let (grow, profile) = self.checks.last()?;
        let line = grown(line, *grow);
        let g =
            self.input
                .surface
                .tool_gap(profile, &line, &move_query(Vec3::ZERO, self.allowed))?;
        (!proven(&g, self.allowed)).then_some((g, line, profile))
    }

    /// Whether a move part the check failed (`g`, from `query` on `line`)
    /// failed only beside a wall thinner than the layer (decision record
    /// 0729, Terms: *Thin wall*): the deepest point found is on a
    /// face whose material, measured into it along its normal, is thinner
    /// than the depth read, so the tool is past the wall's far side; and
    /// asked again with the faces of such walls left out, the part cuts
    /// nothing deeper than allowed (a real gouge wins). The wall's
    /// thickness and its exact face; `None` for a gouge. It decides only
    /// what the move is called: either way the move is left out.
    fn thin_wall(
        &self,
        line: &ToolLine,
        query: &GapQuery,
        g: &crate::gap::ToolGap,
        profile: &RevolvedProfile,
    ) -> Option<(f64, Option<u32>)> {
        let surface = self.input.surface;
        let layer = LAYER * self.allowed;
        let at = surface.project(g.at)?;
        let inward = UnitVec3::new(-at.normal.get()).ok()?;
        // Started a hair inside, so the ray does not meet the face it
        // starts on.
        const START: f64 = 1e-6;
        let wall = START
            + surface
                .cast_ray(g.at + inward.get() * START, inward, layer)?
                .distance;
        if !(wall < -g.upper && wall < layer) || self.cancel.is_cancelled() {
            return None;
        }
        let rest = surface.tool_gap(profile, line, &query.skip_walls_thinner_than(layer));
        rest.is_none_or(|r| proven(&r, self.allowed))
            .then(|| (wall, at.position.map(|p| p.face)))
    }

    /// The place of a move left out because it would gouge the surface.
    fn gouge(
        &self,
        a: &Node,
        b: &Node,
        depth: f64,
        deepest: Option<Point3>,
        thin: Option<(f64, Option<u32>)>,
        found: bool,
    ) -> Gouge {
        self.gouge_between(
            (a.a, a.contact.contact),
            (b.a, b.contact.contact),
            (depth, deepest, thin, found),
        )
    }

    /// [`gouge`](Self::gouge) for the move from the contact `ca` at A `a` to
    /// the contact `cb` at A `b`.
    fn gouge_between(
        &self,
        (a, ca): (Degrees, Point3),
        (b, cb): (Degrees, Point3),
        (depth, deepest, thin, found): Proof,
    ) -> Gouge {
        Gouge {
            points: area_points(ca, cb, deepest),
            a: (a.0, crate::rotary::nearest_turn(b, a).0),
            depth,
            width: 2.0 * self.input.tool.cutting_radius(),
            thin,
            found,
            hull: !self.convex,
        }
    }

    /// Whether a node where the tool may not cut breaks the pass, rather
    /// than meaning there is no surface under it: with a region constraint
    /// (OI-138), and on a hidden surface, where it is a point the tool does
    /// not reach (OP-20).
    fn gappy(&self, track: &Track) -> bool {
        self.constrained || track.contour.is_some()
    }

    fn track_passes(
        &self,
        track: &Track,
        axis: &AxisPlan,
        lead: f64,
        findings: &mut Findings,
        context: &JobContext<'_>,
    ) -> Result<Vec<Pass>> {
        let n = track.seeds;
        let ts: Vec<f64> = (0..=n).map(|i| i as f64 / n as f64).collect();
        // Where a seed is lost because the shank would meet the part, the
        // pass breaks there and the break is said (decision record 0368).
        let (nodes, lost): (Vec<Option<Node>>, Vec<Option<Clash>>) =
            parallel::map_in_order(&ts, |t| self.node_or_lost(track, axis, *t))
                .into_iter()
                .unzip();
        context.check_cancelled()?;
        let breaks = |i: usize| self.gappy(track) || lost.get(i).is_some_and(Option::is_some);

        let mut pieces: Vec<Vec<Node>> = Vec::new();
        let mut current: Vec<Node> = Vec::new();
        for (i, node) in nodes.iter().enumerate() {
            match node {
                Some(n) => {
                    if current.is_empty()
                        && i.checked_sub(1).is_some_and(breaks)
                        && let Some(previous) = i.checked_sub(1).and_then(|p| ts.get(p))
                        && let Some(edge) = self.edge(track, axis, n, *previous)
                    {
                        current.push(edge);
                    }
                    current.push(*n);
                }
                None => {
                    findings.shank_breaks.extend(lost.get(i).copied().flatten());
                    if let Some(last) = current.last().copied() {
                        if breaks(i)
                            && let Some(next) = ts.get(i)
                            && let Some(edge) = self.edge(track, axis, &last, *next)
                        {
                            current.push(edge);
                        }
                        pieces.push(std::mem::take(&mut current));
                    }
                }
            }
        }
        if !current.is_empty() {
            pieces.push(current);
        }

        let _timing = context.time_stage("fitting");
        let mut passes = Vec::new();
        for piece in &pieces {
            context.check_cancelled()?;
            let intervals: Vec<(&Node, &Node)> = piece.iter().zip(piece.iter().skip(1)).collect();
            // Each interval is much work (its moves are checked, split and
            // checked again), and a pass between two blades has few of
            // them: in chunks they would all stay on one thread (lane
            // SE-PERF; as issue #252 for the passes of axial finishing).
            let refined: Vec<Result<Refined>> =
                parallel::map_each_in_order(&intervals, |(a, b)| {
                    let mut out = Refined::default();
                    self.refine(track, axis, a, b, 0, &mut out).map(|()| out)
                });
            let mut points = Vec::new();
            let mut breaks = Vec::new();
            let offset = lead * track.travel();
            let mut under = 0.0_f64;
            let mut gouges = Vec::new();
            let mut push = |n: &Node, points: &mut Vec<CutPoint>| {
                if track.contour.is_some() {
                    self.note_hidden(n, findings);
                } else {
                    self.note(n, offset, findings);
                }
                points.push(self.cut_point(n));
            };
            if let Some(first) = piece.first() {
                push(first, &mut points);
            }
            for steps in refined {
                let steps = steps?;
                under = under.max(steps.under);
                breaks.extend(steps.breaks);
                gouges.extend(steps.gouges);
                for step in steps.points {
                    match step {
                        Some(n) => push(&n, &mut points),
                        None => {
                            if self.keeps(&points) {
                                passes.push(Pass {
                                    turn_above: None,
                                    proven: self.thorough,
                                    helical_pass_start: false,
                                    low_link: false,
                                    points: std::mem::take(&mut points),
                                    stock: None,
                                    rapids: Vec::new(),
                                    plunge_fed: Vec::new(),
                                });
                            }
                            points.clear();
                        }
                    }
                }
            }
            findings.under = findings.under.max(under);
            findings.shank_breaks.extend(breaks);
            findings.gouges.extend(gouges);
            if self.keeps(&points) {
                passes.push(Pass {
                    turn_above: None,
                    proven: self.thorough,
                    helical_pass_start: false,
                    low_link: false,
                    points,
                    stock: None,
                    rapids: Vec::new(),
                    plunge_fed: Vec::new(),
                });
            }
        }
        Ok(passes)
    }

    /// Whether the points of a piece of a track make a pass. With the
    /// Thorough gouge check on, a pass needs a move the check has proven,
    /// so two points: a lone point between two moves left out was proven by
    /// none, and kept it would be entered and left with nothing cut, the
    /// tool resting there unchecked (issue #1193; decision record 0767).
    /// Off, any point is kept, as before.
    fn keeps(&self, points: &[CutPoint]) -> bool {
        points.len() >= if self.thorough { 2 } else { 1 }
    }

    /// The lean from the normal of a tool on a hidden surface (OP-20).
    fn note_hidden(&self, n: &Node, findings: &mut Findings) {
        if n.raised {
            return;
        }
        let lean = (n.phi - n.phi_n).abs();
        if findings.lean_at.is_none() || lean > findings.lean {
            findings.lean = lean;
            findings.lean_at = Some((n.contact.contact.x, n.a.0));
        }
    }

    fn note(&self, n: &Node, offset: f64, findings: &mut Findings) {
        let slope = n.normal.get().x.abs().clamp(0.0, 1.0).asin().to_degrees();
        if slope > findings.slope {
            findings.slope = slope;
            findings.slope_at = Some(n.contact.contact);
        }
        // On a face that faces along the axis the normal's angle across it
        // is no target (issue #1311); the slope above reports it.
        if !n.raised && !n.free {
            findings.tilt = findings.tilt.max((n.phi - n.phi_n - offset).abs());
        }
    }
}

/// The tool-axis angles for the samples `(t, target)` inside the band
/// `target +/- width` (decision record 0036 item 5), with the fewest
/// reversals any path in the band can have and, within that, as close to
/// the targets as possible. Exact targets for a band of width 0.
///
/// The taut string through the band, with free ends, fixes where the angle
/// must turn back: it has the fewest changes of direction of any path in
/// the band. Between those turns the angle is the monotone function nearest
/// the targets in the largest deviation (the mean of the running maximum
/// from one side and the running minimum from the other), which equals the
/// target wherever the target is already monotone. At a turn the taut
/// string lies on the band's edge, so the target there is the extreme of
/// the targets on both sides and the two fits meet on it.
fn smooth_band(samples: Vec<(f64, f64)>, width: f64) -> Vec<(f64, f64)> {
    if width <= 0.0 || samples.len() < 3 {
        return samples;
    }
    let lo: Vec<f64> = samples.iter().map(|s| s.1 - width).collect();
    let hi: Vec<f64> = samples.iter().map(|s| s.1 + width).collect();
    smooth_gates(samples, &lo, &hi)
}

/// [`smooth_band`] with a band of its own at each sample, `lo` to `hi`,
/// holding its target: the angles that reach a hidden surface (OP-20).
fn smooth_gates(samples: Vec<(f64, f64)>, lo: &[f64], hi: &[f64]) -> Vec<(f64, f64)> {
    if samples.len() < 3 || lo.iter().zip(hi).all(|(l, h)| h - l <= 0.0) {
        return samples;
    }
    let xs: Vec<f64> = samples.iter().map(|s| s.0).collect();
    let ys: Vec<f64> = samples.iter().map(|s| s.1).collect();
    let start = free_level(lo.iter().zip(hi), ys.first().copied().unwrap_or(0.0));
    let end = free_level(lo.iter().zip(hi).rev(), ys.last().copied().unwrap_or(0.0));
    let vertices = taut_vertices(&xs, lo, hi, start, end);

    // Direction of each piece of the string; a flat piece keeps the one
    // before it (or after it, at the start).
    let mut dirs: Vec<i8> = vertices
        .windows(2)
        .map(|w| match w {
            [(_, a), (_, b)] if b - a > 1e-12 => 1,
            [(_, a), (_, b)] if a - b > 1e-12 => -1,
            _ => 0,
        })
        .collect();
    let mut last = dirs.iter().copied().find(|d| *d != 0).unwrap_or(1);
    for d in &mut dirs {
        if *d == 0 {
            *d = last;
        }
        last = *d;
    }
    // Runs between the turns, as sample index ranges with their direction.
    let mut runs: Vec<(usize, usize, i8)> = Vec::new();
    let mut run_start = 0usize;
    for (k, d) in dirs.iter().enumerate() {
        let next = dirs.get(k + 1).copied();
        if next.is_none_or(|n| n != *d) {
            let at = vertices.get(k + 1).map_or(ys.len() - 1, |v| v.0);
            runs.push((run_start, at, *d));
            run_start = at;
        }
    }

    let mut out = samples;
    for (a, b, dir) in runs {
        let dir = f64::from(dir);
        let (Some(run), Some(lo_run), Some(hi_run)) = (ys.get(a..=b), lo.get(a..=b), hi.get(a..=b))
        else {
            continue;
        };
        // For a falling run, fit the negated targets as a rising one.
        let y: Vec<f64> = run.iter().map(|v| v * dir).collect();
        let mut from_start = Vec::with_capacity(y.len());
        let mut m = f64::NEG_INFINITY;
        for v in &y {
            m = m.max(*v);
            from_start.push(m);
        }
        let mut to_end = vec![0.0; y.len()];
        let mut m = f64::INFINITY;
        for (slot, v) in to_end.iter_mut().zip(&y).rev() {
            m = m.min(*v);
            *slot = m;
        }
        for (i, ((up, down), (l, h))) in from_start
            .iter()
            .zip(&to_end)
            .zip(lo_run.iter().zip(hi_run))
            .enumerate()
        {
            if let Some(slot) = out.get_mut(a + i) {
                slot.1 = (dir * 0.5 * (up + down)).clamp(*l, *h);
            }
        }
    }
    out
}

/// The level at which a taut string with a free end leaves that end: flat
/// across the gates from the end until they no longer overlap, then turning
/// on the limit that stops it. `fallback` (clamped) when every gate overlaps.
fn free_level<'a>(gates: impl Iterator<Item = (&'a f64, &'a f64)>, fallback: f64) -> f64 {
    let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
    for (l, h) in gates {
        if *l > high {
            // The band rises away: the string turns up under the upper limit.
            return high;
        }
        if *h < low {
            // The band falls away: the string turns down over the lower limit.
            return low;
        }
        low = low.max(*l);
        high = high.min(*h);
    }
    fallback.clamp(low.min(high), high.max(low))
}

/// The shortest path from `(x[0], start)` to `(x[n-1], end)` that passes
/// every gate `x[i]` between `lo[i]` and `hi[i]`, as its bend vertices with
/// its ends. `x` increases strictly. The string is straight wherever the
/// gates allow and bends only on a gate's limit: it has the fewest changes
/// of direction any path through the gates can have.
pub fn taut_string(x: &[f64], lo: &[f64], hi: &[f64], start: f64, end: f64) -> Vec<(f64, f64)> {
    taut_vertices(x, lo, hi, start, end)
        .into_iter()
        .filter_map(|(i, y)| x.get(i).map(|xi| (*xi, y)))
        .collect()
}

/// [`taut_string`] with each vertex given by its gate's index.
fn taut_vertices(x: &[f64], lo: &[f64], hi: &[f64], start: f64, end: f64) -> Vec<(usize, f64)> {
    let n = x.len().min(lo.len()).min(hi.len());
    let (Some(&x_last), true) = (n.checked_sub(1).and_then(|k| x.get(k)), n > 0) else {
        return Vec::new();
    };
    let mut out = vec![(0usize, start)];
    if n == 1 {
        return out;
    }
    let gate = |j: usize| -> (f64, f64, f64) {
        let xj = x.get(j).copied().unwrap_or(x_last);
        if j + 1 >= n {
            (xj, end, end)
        } else {
            (
                xj,
                lo.get(j).copied().unwrap_or(end),
                hi.get(j).copied().unwrap_or(end),
            )
        }
    };
    let (mut apex, mut ya) = (0usize, start);
    loop {
        let xa = x.get(apex).copied().unwrap_or(x_last);
        let (mut smax, mut kmax) = (f64::INFINITY, apex);
        let (mut smin, mut kmin) = (f64::NEG_INFINITY, apex);
        let mut bend: Option<(usize, f64)> = None;
        for j in apex + 1..n {
            let (xj, l, h) = gate(j);
            let dx = xj - xa;
            if dx <= 0.0 {
                continue;
            }
            let (sl, su) = ((l - ya) / dx, (h - ya) / dx);
            if sl > smax {
                // The string must climb more steeply than the upper limit at
                // `kmax` allows from here: it bends up under that limit.
                bend = Some((kmax, gate(kmax).2));
                break;
            }
            if su < smin {
                // It must fall more steeply: it bends down over the lower limit.
                bend = Some((kmin, gate(kmin).1));
                break;
            }
            if su < smax {
                smax = su;
                kmax = j;
            }
            if sl > smin {
                smin = sl;
                kmin = j;
            }
        }
        match bend {
            Some((k, y)) if k > apex => {
                out.push((k, y));
                apex = k;
                ya = y;
                if k + 1 >= n {
                    return out;
                }
            }
            _ => {
                out.push((n - 1, end));
                return out;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    /// A layer move the Thorough gouge check cannot prove is left out, its
    /// layer breaking there into pieces marked proven, the piece after the
    /// break linked as the strategy links its passes; the strategy's own
    /// passes are not proven again (decision record 0755).
    #[test]
    fn req_op_29_req_op_26_a_layer_move_the_check_cannot_prove_is_left_out() {
        let at = |x: f64| CutPoint {
            tip: Point3::new(x, 0.0, 11.0),
            a: Degrees(5.0),
            contact: Point3::new(x, 0.0, 11.0),
        };
        let layer = Pass {
            points: (0..6).map(|k| at(f64::from(k))).collect(),
            low_link: true,
            helical_pass_start: true,
            ..Pass::default()
        };
        let own = Pass {
            points: vec![at(2.0), at(3.0)],
            proven: true,
            ..Pass::default()
        };
        // The move from X 2 to X 3 fails, in the layer and in the pass alike.
        let mut prove =
            |p: &CutPoint, _: &CutPoint| -> Result<bool> { Ok((p.tip.x - 2.0).abs() > 1e-9) };
        let (out, left_out) =
            proven_layers(vec![layer, own.clone()], &[true, false], &mut prove).unwrap();
        assert_eq!(left_out, vec![(2.0, 5.0)]);
        assert_eq!(out.len(), 3);
        let xs = |p: &Pass| p.points.iter().map(|c| c.tip.x).collect::<Vec<_>>();
        assert_eq!(xs(&out[0]), vec![0.0, 1.0, 2.0]);
        assert!(out[0].proven && out[0].low_link && out[0].helical_pass_start);
        assert_eq!(xs(&out[1]), vec![3.0, 4.0, 5.0]);
        assert!(out[1].proven && !out[1].low_link && !out[1].helical_pass_start);
        assert_eq!(out[2], own);
        let warning = layers_left_out_warning(&left_out).unwrap();
        assert!(warning.text.contains("1 move"), "{}", warning.text);
        assert!(warning.text.contains("A 5.0°"), "{}", warning.text);
        assert!(layers_left_out_warning(&[]).is_none());
    }

    /// Issue #1173, decision record 0767: with the Thorough gouge check
    /// off, a Limit tool load layer's move is tested by the surface's gap
    /// query at its ends and middle. A layer at 5 mm from the
    /// rotary axis, from X 0 to X 10, runs under a block of the part that
    /// stands 8 to 10 mm out over X 4 to 6: raised from a pass there, the
    /// tool (a 1.5 mm ball) would cut into the block. The moves whose tool
    /// reaches under it (its tip within the ball's radius of X 4 to 6) are
    /// left out, the layer breaking there and its pieces marked proven, so
    /// assembly merges none of their moves; those
    /// in the open are kept, and the warning names the moves and where the
    /// first is.
    #[test]
    fn req_op_29_req_op_12_with_the_check_off_a_layer_move_under_the_part_is_left_out() {
        let fixture = Fixture::new(12.0, -1.0, 11.0);
        let rotary = crate::rotary::RotaryMapping::of_profile(&fixture.machine);
        let up = rotary.tool_axis(Degrees(0.0)).get();
        let across = Vec3::new(0.0, -up.z, up.y);
        let corner = |s: f64, t: f64| {
            let p = up * s + across * t;
            (p.y, p.z)
        };
        let block = openchuck_testkit::parts::prism(
            &[
                corner(8.0, -3.0),
                corner(10.0, -3.0),
                corner(10.0, 3.0),
                corner(8.0, 3.0),
            ],
            4.0,
            6.0,
            2,
        );
        let surface = crate::MeshSurface::new(&block).unwrap();
        let ball = ball_of(1.5);
        let input = fixture.input(&surface, &ball);
        let zones = crate::section::zones(&surface, -1.0, 11.0, 12.0, 0.01);
        let cancel = CancelToken::new();
        let plan = plan_of(&input, &zones, None, &cancel, 20.0);
        let at = |x: f64| {
            let tip = Point3::new(x, 0.0, 0.0) + up * 5.0;
            CutPoint {
                tip,
                a: Degrees(0.0),
                contact: tip,
            }
        };
        // Under the block, and in the open beside it.
        assert!(!plan.layer_pose_clear(&at(5.0)));
        assert!(!plan.layer_pose_clear(&at(3.0)));
        assert!(plan.layer_pose_clear(&at(2.0)));
        assert!(plan.layer_pose_clear(&at(8.0)));
        let layer = Pass {
            points: (0..=10).map(|k| at(f64::from(k))).collect(),
            low_link: true,
            helical_pass_start: true,
            ..Pass::default()
        };
        let own = Pass {
            points: vec![at(0.0), at(10.0)],
            ..Pass::default()
        };
        let mut check = plan.layer_check();
        let (out, left_out) =
            proven_layers(vec![layer, own.clone()], &[true, false], &mut check).unwrap();
        let starts: Vec<f64> = left_out.iter().map(|&(x, _)| x).collect();
        assert_eq!(starts, vec![2.0, 3.0, 4.0, 5.0, 6.0, 7.0]);
        let xs = |p: &Pass| p.points.iter().map(|c| c.tip.x).collect::<Vec<_>>();
        assert_eq!(out.len(), 3);
        assert_eq!(xs(&out[0]), vec![0.0, 1.0, 2.0]);
        // Marked proven: assembly keeps the tested moves, merging none at a
        // wall into a move the check did not test.
        assert!(out[0].proven && out[0].low_link && out[0].helical_pass_start);
        assert_eq!(xs(&out[1]), vec![8.0, 9.0, 10.0]);
        assert!(out[1].proven && !out[1].low_link && !out[1].helical_pass_start);
        // The strategy's own pass is not the layers' to test.
        assert_eq!(out[2], own);
        let warning = layers_under_the_part_warning(&left_out).unwrap();
        assert!(warning.is_warning());
        assert!(warning.text.contains("6 moves"), "{}", warning.text);
        assert!(
            warning.text.contains("stands over the pass"),
            "{}",
            warning.text
        );
        assert!(warning.text.contains("A 0.0°"), "{}", warning.text);
        assert!(layers_under_the_part_warning(&[]).is_none());
    }

    /// The review of PR #1290 on `576dbc3`: the shank, where wider than the
    /// cutting part, is measured up to the part's far side, not only one
    /// shank radius above where it starts (the gap query measures nothing
    /// above its profile's top). A 1.5 mm ball on a 5 mm shank that starts
    /// 3 mm above the tip, its tip 5 mm out from the rotary axis at X 5,
    /// under a block that stands 14 to 16 mm out over X 4 to 6: the ball is
    /// far below the block and the shank's first 2.5 mm (to 10.5 mm out)
    /// are clear of it, but the shank above them runs into it.
    #[test]
    fn req_op_29_req_op_12_with_the_check_off_the_shank_is_measured_to_the_part_s_far_side() {
        let fixture = Fixture::new(20.0, -1.0, 11.0);
        let rotary = crate::rotary::RotaryMapping::of_profile(&fixture.machine);
        let up = rotary.tool_axis(Degrees(0.0)).get();
        let across = Vec3::new(0.0, -up.z, up.y);
        let corner = |s: f64, t: f64| {
            let p = up * s + across * t;
            (p.y, p.z)
        };
        let block = openchuck_testkit::parts::prism(
            &[
                corner(14.0, -3.0),
                corner(16.0, -3.0),
                corner(16.0, 3.0),
                corner(14.0, 3.0),
            ],
            4.0,
            6.0,
            2,
        );
        let surface = crate::MeshSurface::new(&block).unwrap();
        // The cutting part ends where the shank starts, 3 mm up.
        let ball = {
            use openchuck_types::tool::{ProfilePoint, ProfileSegment, ToolProfile};
            ToolProfile {
                segments: vec![
                    ProfileSegment::Arc {
                        to: ProfilePoint::new(1.5, 1.5),
                        centre: ProfilePoint::new(0.0, 1.5),
                    },
                    ProfileSegment::Line {
                        to: ProfilePoint::new(1.5, 3.0),
                    },
                ],
            }
            .validate()
            .unwrap()
        };
        let shank = crate::Shank {
            radius: 2.5,
            height: 3.0,
        };
        let input = StrategyInput {
            shank: Some(shank),
            ..fixture.input(&surface, &ball)
        };
        let zones = crate::section::zones(&surface, -1.0, 11.0, 20.0, 0.01);
        let cancel = CancelToken::new();
        let body = hidden::body(input.tool, input.shank, 0.0).unwrap();
        let mut plan = plan_of(&input, &zones, None, &cancel, 20.0);
        let at = |x: f64, out: f64| {
            let tip = Point3::new(x, 0.0, 0.0) + up * out;
            CutPoint {
                tip,
                a: Degrees(0.0),
                contact: tip,
            }
        };
        // Without the shank the ball is clear under the block.
        let bare = StrategyInput {
            shank: None,
            ..fixture.input(&surface, &ball)
        };
        assert!(plan_of(&bare, &zones, None, &cancel, 20.0).layer_pose_clear(&at(5.0, 5.0)));
        plan.body = Some(&body);
        // The shank's first radius (5 + 3 + 2.5 = 10.5 mm out) is clear of
        // the block, so a disc that stopped there would pass this pose.
        let hidden::ShankDisc::Disc(short, start) =
            hidden::shank_disc(input.tool, input.shank, 0.0, 2.5)
        else {
            panic!("a shank wider than the ball has a disc");
        };
        let line = ToolLine {
            origin: at(5.0, 5.0).tip + up * start,
            axis: rotary.tool_axis(Degrees(0.0)),
        };
        let query = GapQuery::pose(LAYER * plan.allowed).accept_above(-plan.allowed);
        assert!(
            surface
                .tool_gap(&short, &line, &query)
                .is_none_or(|g| proven(&g, plan.allowed))
        );
        // Measured to the part's far side, it meets the block.
        assert!(!plan.layer_pose_clear(&at(5.0, 5.0)));
        // Beside the block, more than the shank's radius from it, it is
        // clear.
        assert!(plan.layer_pose_clear(&at(9.0, 5.0)));
        // A disc with nothing to reach is none.
        assert!(matches!(
            hidden::shank_disc(input.tool, input.shank, 0.0, 0.0),
            hidden::ShankDisc::None
        ));
    }

    /// Whether the pose 5 mm out at X 9 is clear for a 1.5 mm ball with
    /// `shank`, beside a block 14 to 16 mm out over X 4 to 6 (more than a
    /// 2.5 mm shank's radius from it: clear with a valid shank).
    fn beside_the_block_clear(shank: crate::Shank) -> bool {
        let fixture = Fixture::new(20.0, -1.0, 11.0);
        let rotary = crate::rotary::RotaryMapping::of_profile(&fixture.machine);
        let up = rotary.tool_axis(Degrees(0.0)).get();
        let across = Vec3::new(0.0, -up.z, up.y);
        let corner = |s: f64, t: f64| {
            let p = up * s + across * t;
            (p.y, p.z)
        };
        let block = openchuck_testkit::parts::prism(
            &[
                corner(14.0, -3.0),
                corner(16.0, -3.0),
                corner(16.0, 3.0),
                corner(14.0, 3.0),
            ],
            4.0,
            6.0,
            2,
        );
        let surface = crate::MeshSurface::new(&block).unwrap();
        let ball = {
            use openchuck_types::tool::{ProfilePoint, ProfileSegment, ToolProfile};
            ToolProfile {
                segments: vec![
                    ProfileSegment::Arc {
                        to: ProfilePoint::new(1.5, 1.5),
                        centre: ProfilePoint::new(0.0, 1.5),
                    },
                    ProfileSegment::Line {
                        to: ProfilePoint::new(1.5, 3.0),
                    },
                ],
            }
            .validate()
            .unwrap()
        };
        let input = StrategyInput {
            shank: Some(shank),
            ..fixture.input(&surface, &ball)
        };
        let zones = crate::section::zones(&surface, -1.0, 11.0, 20.0, 0.01);
        let cancel = CancelToken::new();
        let body = hidden::body(input.tool, input.shank, 0.0);
        let mut plan = plan_of(&input, &zones, None, &cancel, 20.0);
        plan.body = body.as_ref();
        let tip = Point3::new(9.0, 0.0, 0.0) + up * 5.0;
        plan.layer_pose_clear(&CutPoint {
            tip,
            a: Degrees(0.0),
            contact: tip,
        })
    }

    /// The review of PR #1290 on `d96bc84`: a shank whose radius is not a
    /// number has no body (`hidden::body` drops it), but the layer check
    /// does not read that as "no shank": the pose is not proven clear
    /// (NFR-07, no silent pass). A valid shank there is clear.
    #[test]
    fn req_op_29_req_op_12_nfr_07_with_the_check_off_a_shank_radius_not_a_number_is_not_clear() {
        assert!(beside_the_block_clear(crate::Shank {
            radius: 2.5,
            height: 3.0,
        }));
        assert!(!beside_the_block_clear(crate::Shank {
            radius: f64::NAN,
            height: 3.0,
        }));
        assert!(!beside_the_block_clear(crate::Shank {
            radius: f64::INFINITY,
            height: 3.0,
        }));
    }

    /// As above, for a shank height that is not a number or not finite:
    /// the start, base and reach of the shank's disc stay well defined (no
    /// panic) and the pose is not proven clear.
    #[test]
    fn req_op_29_req_op_12_nfr_07_with_the_check_off_a_shank_height_not_finite_is_not_clear() {
        assert!(!beside_the_block_clear(crate::Shank {
            radius: 2.5,
            height: f64::NAN,
        }));
        assert!(!beside_the_block_clear(crate::Shank {
            radius: 2.5,
            height: f64::INFINITY,
        }));
    }

    /// The review of PR #1290 on `80c5ca5`: a shank disc that cannot be
    /// built is not read as "no shank". The part reaches more than
    /// [`MAX_PROFILE_SIZE`](openchuck_types::tool::MAX_PROFILE_SIZE) above
    /// where the shank starts, so the disc of that length is not a valid
    /// tool profile; the layer move is rejected rather than passed with the
    /// shank unchecked. The same 1.5 mm ball on a 5 mm shank, its tip 5 mm
    /// out at X 5, under a block that stands from 14 mm out to 1100 mm out
    /// over X 4 to 6: the shank meets it.
    #[test]
    fn req_op_29_req_op_12_with_the_check_off_a_shank_that_cannot_be_measured_rejects_the_move() {
        let fixture = Fixture::new(20.0, -1.0, 11.0);
        let rotary = crate::rotary::RotaryMapping::of_profile(&fixture.machine);
        let up = rotary.tool_axis(Degrees(0.0)).get();
        let across = Vec3::new(0.0, -up.z, up.y);
        let corner = |s: f64, t: f64| {
            let p = up * s + across * t;
            (p.y, p.z)
        };
        let block = openchuck_testkit::parts::prism(
            &[
                corner(14.0, -3.0),
                corner(1100.0, -3.0),
                corner(1100.0, 3.0),
                corner(14.0, 3.0),
            ],
            4.0,
            6.0,
            2,
        );
        let surface = crate::MeshSurface::new(&block).unwrap();
        let ball = {
            use openchuck_types::tool::{ProfilePoint, ProfileSegment, ToolProfile};
            ToolProfile {
                segments: vec![
                    ProfileSegment::Arc {
                        to: ProfilePoint::new(1.5, 1.5),
                        centre: ProfilePoint::new(0.0, 1.5),
                    },
                    ProfileSegment::Line {
                        to: ProfilePoint::new(1.5, 3.0),
                    },
                ],
            }
            .validate()
            .unwrap()
        };
        let input = StrategyInput {
            shank: Some(crate::Shank {
                radius: 2.5,
                height: 3.0,
            }),
            ..fixture.input(&surface, &ball)
        };
        let zones = crate::section::zones(&surface, -1.0, 11.0, 20.0, 0.01);
        let cancel = CancelToken::new();
        let body = hidden::body(input.tool, input.shank, 0.0).unwrap();
        let mut plan = plan_of(&input, &zones, None, &cancel, 20.0);
        plan.body = Some(&body);
        let at = |x: f64| {
            let tip = Point3::new(x, 0.0, 0.0) + up * 5.0;
            CutPoint {
                tip,
                a: Degrees(0.0),
                contact: tip,
            }
        };
        // The disc the part's reach asks for is longer than a tool can be.
        assert!(matches!(
            hidden::shank_disc(input.tool, input.shank, 0.0, 1100.0),
            hidden::ShankDisc::Invalid
        ));
        // A reach that is not a number, with a shank, cannot be measured.
        assert!(matches!(
            hidden::shank_disc(input.tool, input.shank, 0.0, f64::NAN),
            hidden::ShankDisc::Invalid
        ));
        // Without a shank there is nothing to measure: clear.
        assert!(matches!(
            hidden::shank_disc(input.tool, None, 0.0, f64::NAN),
            hidden::ShankDisc::None
        ));
        // The pose under the block, and the layer move through it, are
        // rejected.
        assert!(!plan.layer_pose_clear(&at(5.0)));
        let mut check = plan.layer_check();
        assert!(!check(&at(4.8), &at(5.2)).unwrap());
    }

    /// An area left uncut marks points on the part: its ends' contacts and
    /// the deepest surface point the check found. A search that found none
    /// (no real value, its upper bound infinite) answers at the tool's own
    /// tip, which is not on the part, so the area marks its ends only (the
    /// review of 2 Dec 2026 on `c7fa6a09`, the witness-point finding).
    #[test]
    fn req_op_12_an_area_left_uncut_marks_only_points_on_the_part() {
        let (a, b) = (Point3::new(1.0, 0.0, 5.0), Point3::new(2.0, 0.0, 5.0));
        let tip = Point3::new(1.5, 0.0, 6.0);
        let none = crate::gap::ToolGap {
            lower: -0.02,
            upper: f64::INFINITY,
            at: tip,
            normal: None,
        };
        assert_eq!(surface_witness(&none), None);
        assert!(!area_points(a, b, surface_witness(&none)).contains(&tip));
        let on = Point3::new(1.5, 0.0, 5.0);
        let found = crate::gap::ToolGap {
            lower: -0.02,
            upper: -0.015,
            at: on,
            normal: UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).ok(),
        };
        assert_eq!(surface_witness(&found), Some(on));
        assert_eq!(area_points(a, b, surface_witness(&found)), [a, b, on]);
    }

    /// The turn a move's gap query sweeps the tool through is the machine's,
    /// under either sense of A, even with the tip on the rotary axis, where
    /// the tip alone cannot tell the two directions apart (the review of 1
    /// Dec 2026).
    #[test]
    fn req_op_12_a_move_s_turn_follows_the_sense_of_a_with_its_tip_on_the_axis() {
        use crate::rotary::{AxisPosition, RotaryMapping};
        use openchuck_types::machine::{ASense, MachineProfile};
        for sense in [ASense::Positive, ASense::Negative] {
            let mut rotary = RotaryMapping::of_profile(&MachineProfile::example_x_rotary());
            rotary.sense = sense;
            let (a0, a1) = (Degrees(0.0), Degrees(30.0));
            for tip in [
                AxisPosition {
                    along: 5.0,
                    across: 0.0,
                    height: 0.0,
                },
                AxisPosition {
                    along: 5.0,
                    across: 2.0,
                    height: 3.0,
                },
            ] {
                let turn = axis_turn(&rotary, a0, a1, tip).unwrap();
                let off = AxisPosition {
                    along: 5.0,
                    across: 4.0,
                    height: 1.0,
                };
                let (from, to) = (rotary.to_model(off, a0), rotary.to_model(off, a1));
                let q = from - turn.point;
                let axis = turn.axis.get();
                let along = axis * q.dot(axis);
                let (s, c) = turn.angle.sin_cos();
                let turned = turn.point + along + (q - along) * c + axis.cross(q) * s;
                assert!(
                    turned.distance(to) < 1e-9,
                    "{sense:?}, tip {tip:?}: turned to {turned:?}, the machine puts it at {to:?}"
                );
            }
        }
    }

    /// Two thin-wall areas joined keep the thinner one's thickness and the
    /// face it was measured on together (the review of 1 Dec 2026).
    #[test]
    fn req_op_12_a_joined_thin_wall_names_the_face_of_its_thinnest_place() {
        let thin = |thickness: f64, face: Option<u32>| Gouge {
            points: [Point3::new(1.0, 0.0, 5.0); 3],
            a: (0.0, 2.0),
            depth: 0.0,
            width: 3.0,
            thin: Some((thickness, face)),
            found: false,
            hull: false,
        };
        for (first, second, expected) in [
            (thin(0.008, Some(7)), thin(0.004, Some(9)), (0.004, Some(9))),
            (thin(0.004, Some(9)), thin(0.008, Some(7)), (0.004, Some(9))),
            (thin(0.008, Some(7)), thin(0.004, None), (0.004, None)),
        ] {
            let areas = gouge_areas(vec![first, second], 0.01);
            assert_eq!(areas.len(), 1, "{areas:?}");
            match areas[0].reason {
                crate::assemble::UnreachedReason::ThinWall {
                    thickness, face, ..
                } => assert_eq!((thickness, face), expected),
                ref other => panic!("{other:?}"),
            }
        }
    }

    /// Adaptive spacing gathers what its added tracks found with
    /// `Findings::merge`, so a move one of them left out for a gouge must
    /// reach the warning and the unreached areas (decision record 0729, Q4).
    #[test]
    fn req_op_12_merged_findings_keep_the_gouges() {
        let gouge = Gouge {
            points: [Point3::new(1.0, 0.0, 5.0); 3],
            a: (0.0, 2.0),
            depth: 0.05,
            width: 3.0,
            thin: None,
            found: true,
            hull: false,
        };
        let added = Findings {
            gouges: vec![gouge],
            ..Findings::default()
        };
        let mut all = Findings::default();
        all.merge(&added);
        assert_eq!(all.gouges, vec![gouge]);
    }

    /// An area left out for a gouge, at X 1 to 2 all round.
    fn gouged_area(depth: f64, found: bool, hull: bool) -> crate::assemble::Unreached {
        crate::assemble::Unreached {
            x: (1.0, 2.0),
            a: (0.0, 360.0),
            area: 3.0,
            reason: crate::assemble::UnreachedReason::WouldGouge {
                depth,
                tolerance: 0.01,
                found,
                hull,
            },
            points: Vec::new(),
        }
    }

    #[test]
    fn req_op_12_req_nfr_12_a_cut_not_ruled_out_is_said_so_not_called_a_gouge() {
        // The project owner's wording of 27 Nov 2026 (Q-D B, relayed): where
        // no deeper point was found, the area says the check could not rule
        // a cut out, not that the tool would cut; the warning's first
        // sentence says either.
        let areas = [gouged_area(0.01, false, false)];
        let text = gouge_warning(&areas, 6.0, 30.0).unwrap().text;
        assert!(
            text.contains(
                "would gouge (overcut) the finished surface by more than the tolerance, or \
                 could not be shown to stay within it:"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "left uncut: following the surface here could not be shown to stay within \
                 the tolerance of 0.01 mm of the finished surface; no cut deeper than that was \
                 found, but the check could not rule one out"
            ),
            "{text}"
        );
        assert!(!text.contains("cutting about"), "{text}");
        // A cut found deeper keeps the wording the owner gave first.
        let found = [gouged_area(0.03, true, false)];
        let text = gouge_warning(&found, 6.0, 30.0).unwrap().text;
        assert!(
            text.contains(
                "would gouge (overcut) the finished surface by more than the tolerance: "
            ),
            "{text}"
        );
        assert!(text.contains("cutting about 0.030 mm into it"), "{text}");
    }

    /// A box 10 mm a side, from the origin, wound outwards.
    fn cube() -> TriangleMesh {
        let v = |x: f64, y: f64, z: f64| Point3::new(10.0 * x, 10.0 * y, 10.0 * z);
        TriangleMesh {
            vertices: vec![
                v(0.0, 0.0, 0.0),
                v(1.0, 0.0, 0.0),
                v(1.0, 1.0, 0.0),
                v(0.0, 1.0, 0.0),
                v(0.0, 0.0, 1.0),
                v(1.0, 0.0, 1.0),
                v(1.0, 1.0, 1.0),
                v(0.0, 1.0, 1.0),
            ],
            triangles: vec![
                [0, 2, 1],
                [0, 3, 2],
                [4, 5, 6],
                [4, 6, 7],
                [0, 1, 5],
                [0, 5, 4],
                [1, 2, 6],
                [1, 6, 5],
                [2, 3, 7],
                [2, 7, 6],
                [3, 0, 4],
                [3, 4, 7],
            ],
        }
    }

    #[test]
    fn req_op_12_req_nfr_12_a_cut_is_found_only_where_the_tool_point_is_that_deep_inside() {
        // The project owner's answer of 29 Nov 2026: a move is called a
        // gouge only for a real tool point confirmed deeper than allowed, by
        // its own distance to the surface. 0.02 mm below the middle of the
        // top it is 0.02 mm inside; 0.02 mm below the top 0.005 mm from its
        // edge it is only 0.005 mm inside, the side being nearer (the
        // measure's depth below one face is not the depth at a part's
        // edge); above the top it is not inside at all.
        let surface = crate::surface::MeshSurface::new(&cube()).unwrap();
        let gap = |at: Point3, upper: f64| crate::gap::ToolGap {
            lower: upper,
            upper,
            at,
            normal: UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).ok(),
        };
        let middle = depth_inside(&surface, &gap(Point3::new(5.0, 5.0, 10.0), -0.02)).unwrap();
        assert!((middle - 0.02).abs() < 1e-9, "{middle}");
        let edge = depth_inside(&surface, &gap(Point3::new(9.995, 5.0, 10.0), -0.02)).unwrap();
        assert!((edge - 0.005).abs() < 1e-9, "{edge}");
        assert_eq!(
            depth_inside(&surface, &gap(Point3::new(5.0, 5.0, 10.0), 0.02)),
            None
        );
    }

    /// The samples of a run that rest on a face along the axis take no part
    /// in the plan (issue #1311, OP-06): leading and trailing ones take the
    /// angle of the nearest other sample, ones between are left out, the
    /// angles stay continuous, and a run of nothing else keeps its own.
    #[test]
    fn req_op_06_samples_on_a_face_along_the_axis_are_left_to_their_neighbours() {
        let run = vec![
            (0.0, 50.0),
            (0.1, 10.0),
            (0.2, 11.0),
            (0.3, 80.0),
            (0.4, 12.0),
            (0.5, 90.0),
        ];
        // Each sample a degree of drive angle on: every stretch is short.
        let drive: Vec<(f64, f64)> = (0..6).map(|k| (0.0, f64::from(k))).collect();
        let free = [true, false, false, true, false, true];
        let settled = settle_free(run.clone(), &free, &drive);
        let angles: Vec<f64> = settled.iter().map(|s| s.1).collect();
        assert_eq!(angles, vec![10.0, 10.0, 11.0, 12.0, 12.0]);
        let ts: Vec<f64> = settled.iter().map(|s| s.0).collect();
        assert_eq!(ts, vec![0.0, 0.1, 0.2, 0.4, 0.5]);
        // Angles stay continuous across a turn.
        let wrapped = settle_free(
            vec![(0.0, 350.0), (0.1, 99.0), (0.2, 370.0)],
            &[false, true, false],
            &[(0.0, 0.0), (0.0, 1.0), (0.0, 2.0)],
        );
        assert_eq!(wrapped, vec![(0.0, 350.0), (0.2, 370.0)]);
        // Nothing but such samples: their own angles.
        assert_eq!(settle_free(run.clone(), &[true; 6], &drive), run);
    }

    /// A steep stretch the drive winds round (a dome's nose, a shoulder over
    /// several turns) keeps its own angles and their winding, at the end of
    /// a run, in its middle, and after a pinned first sample alone (issue
    /// #1311, review; OP-06).
    #[test]
    fn req_op_06_a_steep_stretch_the_drive_winds_round_keeps_its_angles() {
        // Four samples a turn: 0, 90, 180, 270 degrees of drive angle on.
        let drive: Vec<(f64, f64)> = (0..16).map(|k| (0.0, 90.0 * f64::from(k))).collect();
        let turning: Vec<(f64, f64)> = (0..16)
            .map(|k| (f64::from(k), 90.0 * f64::from(k)))
            .collect();
        // The last twelve are free: a nose.
        let mut free = vec![false; 4];
        free.extend([true; 12]);
        assert_eq!(settle_free(turning.clone(), &free, &drive), turning);
        // The first twelve: the start of a track.
        let mut free = vec![true; 12];
        free.extend([false; 4]);
        assert_eq!(settle_free(turning.clone(), &free, &drive), turning);
        // Eight in the middle (two turns): the winding survives.
        let mut free = vec![false; 4];
        free.extend([true; 8]);
        free.extend([false; 4]);
        assert_eq!(settle_free(turning.clone(), &free, &drive), turning);
        // A ring pinned at its first sample, the rest steep.
        let mut free = vec![false];
        free.extend([true; 15]);
        assert_eq!(settle_free(turning.clone(), &free, &drive), turning);
    }

    /// On an axial pass the drive angle is constant, so a steep stretch is
    /// short only if it is short along the part (issue #1311, review).
    #[test]
    fn req_op_06_a_long_steep_stretch_of_an_axial_pass_keeps_its_angles() {
        let samples: Vec<(f64, f64)> = (0..10)
            .map(|k| (f64::from(k), if k < 3 { 30.0 } else { 90.0 }))
            .collect();
        // One sample a millimetre: the last seven are steep, 6 mm long.
        let drive: Vec<(f64, f64)> = (0..10).map(|k| (f64::from(k), 0.0)).collect();
        let mut free = vec![false; 3];
        free.extend([true; 7]);
        assert_eq!(settle_free(samples.clone(), &free, &drive), samples);
        // A stretch of one millimetre is still left to its neighbours.
        let free = [
            false, false, false, true, false, false, false, false, false, false,
        ];
        assert_eq!(settle_free(samples, &free, &drive).len(), 9);
    }

    /// Issue #1206. A cut found over the top face of the cube at its edge
    /// with the side (X 10) is measured along the top face's normal, so its
    /// tool point, 0.02 mm under the edge, lies on the side face: it is not
    /// inside the part, and no cut is confirmed there. The normal `project`
    /// gives on the edge is the mean of the two faces', and the point
    /// rebuilt along it was 0.014 mm inside, a depth confirmed wrongly. At
    /// the middle of the face the two normals agree, as before.
    #[test]
    fn req_op_12_req_nfr_12_a_cut_found_at_a_mesh_edge_is_measured_along_its_face_s_normal() {
        let surface = crate::surface::MeshSurface::new(&cube()).unwrap();
        let top = UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap();
        let gap = |at: Point3| crate::gap::ToolGap {
            lower: -0.02,
            upper: -0.02,
            at,
            normal: Some(top),
        };
        let edge = Point3::new(10.0, 5.0, 10.0);
        let mean = surface.project(edge).unwrap().normal;
        assert!(mean.get().dot(top.get()) < 0.8, "{mean:?}");
        assert_eq!(depth_inside(&surface, &gap(edge)), None);
        let middle = depth_inside(&surface, &gap(Point3::new(5.0, 5.0, 10.0))).unwrap();
        assert!((middle - 0.02).abs() < 1e-9, "{middle}");
        // An answer with no real value has no tool point to confirm.
        let none = crate::gap::ToolGap {
            upper: f64::INFINITY,
            normal: None,
            ..gap(Point3::new(5.0, 5.0, 10.0))
        };
        assert_eq!(depth_inside(&surface, &none), None);
    }

    /// Issue #1206. The tool gap carries the normal of the face it measured
    /// its found value along, so the tool point it found is rebuilt on the
    /// tool: a ball's tip 0.011 mm into the cube's top, and one 0.011 mm
    /// into its side with the tool along X (past the allowance, so the
    /// query looks for a real value).
    #[test]
    fn req_op_12_the_tool_gap_carries_the_normal_its_value_was_measured_along() {
        let surface = crate::surface::MeshSurface::new(&cube()).unwrap();
        let ball = ball_of(1.5);
        for (tip, face) in [
            (Point3::new(8.0, 5.0, 9.989), Vec3::new(0.0, 0.0, 1.0)),
            (Point3::new(9.989, 5.0, 6.0), Vec3::new(1.0, 0.0, 0.0)),
        ] {
            let line = ToolLine {
                origin: tip,
                axis: UnitVec3::new(face).unwrap(),
            };
            let g = surface
                .tool_gap(&ball, &line, &move_query(Vec3::ZERO, 0.01))
                .unwrap();
            assert!((g.upper + 0.011).abs() < 1e-9, "{g:?}");
            assert_eq!(g.normal.map(UnitVec3::get), Some(face), "{g:?}");
            let point = g.at + face * g.upper;
            assert!(point.distance(tip) < 1e-9, "{g:?}: {point:?}");
        }
    }

    #[test]
    fn req_op_12_req_nfr_12_a_concave_tool_s_areas_say_its_hollow_was_counted_as_solid() {
        // The project owner's texts 1 and 2 of 27 Nov 2026 (relayed), for a
        // tool checked as its convex hull; kept for both cases (Q-D B).
        for found in [true, false] {
            let areas = [gouged_area(0.02, found, true)];
            let text = gouge_warning(&areas, 6.0, 30.0).unwrap().text;
            assert!(
                text.starts_with(
                    "simultaneous finishing leaves 1 area of the part uncut, because the tool \
                     could not be proven to stay within the tolerance there: "
                ),
                "{text}"
            );
            assert!(
                text.ends_with(
                    ". This tool's profile is concave, and the check counts the hollow of the \
                     profile as solid, so the real tool may clear some of these areas, but that \
                     could not be proven; finish them with another strategy or a convex tool, \
                     then check them in the simulation before running the program"
                ),
                "{text}"
            );
            assert!(
                text.contains(
                    "left uncut: with the hollow of the tool's concave profile counted as \
                     solid, the tool would reach about 0.020 mm into the finished surface here, \
                     more than the tolerance of 0.01 mm; the real tool may clear it, but this \
                     could not be proven"
                ),
                "{text}"
            );
        }
    }
    use crate::surface::SurfaceSource;
    use openchuck_types::mesh::TriangleMesh;

    fn eval(v: &[(f64, f64)], x: f64) -> f64 {
        let i = v.partition_point(|p| p.0 < x).clamp(1, v.len() - 1);
        let (a, b) = (v[i - 1], v[i]);
        a.1 + (x - a.0) / (b.0 - a.0) * (b.1 - a.1)
    }

    /// A ball of radius 1 on the tool line at `tip`, along +Z.
    fn ball_at(tip: Point3) -> (RevolvedProfile, ToolLine) {
        use openchuck_types::tool::{ProfilePoint, ProfileSegment, ToolProfile};
        let profile = ToolProfile {
            segments: vec![
                ProfileSegment::Arc {
                    to: ProfilePoint::new(1.0, 1.0),
                    centre: ProfilePoint::new(0.0, 1.0),
                },
                ProfileSegment::Line {
                    to: ProfilePoint::new(1.0, 8.0),
                },
            ],
        }
        .validate()
        .unwrap();
        let line = ToolLine {
            origin: tip,
            axis: UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap(),
        };
        (profile, line)
    }

    /// A ball end of radius `r` with flutes to 22 mm.
    fn ball_of(r: f64) -> RevolvedProfile {
        use openchuck_types::tool::{ProfilePoint, ProfileSegment, ToolProfile};
        ToolProfile {
            segments: vec![
                ProfileSegment::Arc {
                    to: ProfilePoint::new(r, r),
                    centre: ProfilePoint::new(0.0, r),
                },
                ProfileSegment::Line {
                    to: ProfilePoint::new(r, 22.0),
                },
            ],
        }
        .validate()
        .unwrap()
    }

    /// The move check's grown tools for `tolerance`, as the plan makes them.
    fn checks_for(profile: &RevolvedProfile, tolerance: f64) -> Vec<(f64, RevolvedProfile)> {
        (0..CHECK_LEVELS)
            .map(|l| {
                let d = CHECK_GROWTH * tolerance / 4_f64.powi(l as i32);
                (d, cutter::grow_profile(profile, d).unwrap())
            })
            .collect()
    }

    /// The line at fraction `f` of a move from `line`: shifted by `f` times
    /// `sweep`, then turned by `f` times `angle` about the X axis through
    /// `centre` (the rotary axis), and the most any point of a tool `reach`
    /// long moves over the move.
    fn moving(
        line: ToolLine,
        sweep: Vec3,
        centre: Point3,
        angle: f64,
        reach: f64,
    ) -> (impl Fn(f64) -> ToolLine, f64) {
        let turn = move |v: Vec3, a: f64| {
            let (s, c) = a.sin_cos();
            Vec3::new(v.x, v.y * c - v.z * s, v.y * s + v.z * c)
        };
        let off = |p: Point3| (p.y - centre.y).hypot(p.z - centre.z);
        let travel =
            sweep.length() + angle.abs() * (off(line.origin).max(off(line.origin + sweep)) + reach);
        (
            move |f: f64| ToolLine {
                origin: centre + turn(line.origin + sweep * f - centre, f * angle),
                axis: UnitVec3::new(turn(line.axis.get(), f * angle)).unwrap(),
            },
            travel,
        )
    }

    /// The same move as [`moving`] as the move check's stretches: the line
    /// at the fraction `f0` and the query for the motion from there to `f1`.
    fn stretches(
        line: ToolLine,
        sweep: Vec3,
        centre: Point3,
        angle: f64,
        allowed: f64,
    ) -> impl Fn(f64, f64) -> (ToolLine, GapQuery) {
        let turn = move |v: Vec3, a: f64| {
            let (s, c) = a.sin_cos();
            Vec3::new(v.x, v.y * c - v.z * s, v.y * s + v.z * c)
        };
        move |f0: f64, f1: f64| {
            let at = ToolLine {
                origin: centre + turn(line.origin + sweep * f0 - centre, f0 * angle),
                axis: UnitVec3::new(turn(line.axis.get(), f0 * angle)).unwrap(),
            };
            let query = move_query(turn(sweep * (f1 - f0), f0 * angle), allowed).rotating(
                crate::gap::Rotation {
                    point: centre,
                    axis: UnitVec3::new(Vec3::new(1.0, 0.0, 0.0)).unwrap(),
                    angle: (f1 - f0) * angle,
                },
            );
            (at, query)
        }
    }

    /// A mesh surface that counts the tool gap queries asked of it.
    #[derive(Debug)]
    struct Asked {
        inner: crate::MeshSurface,
        gaps: std::sync::atomic::AtomicU64,
    }

    impl Asked {
        fn new(mesh: &TriangleMesh) -> Self {
            Self {
                inner: crate::MeshSurface::new(mesh).unwrap(),
                gaps: std::sync::atomic::AtomicU64::new(0),
            }
        }

        fn gaps(&self) -> u64 {
            self.gaps.load(std::sync::atomic::Ordering::Relaxed)
        }
    }

    impl SurfaceSource for Asked {
        fn bounds(&self) -> openchuck_types::geometry::Aabb {
            self.inner.bounds()
        }

        fn project(&self, point: Point3) -> Option<crate::surface::SurfacePoint> {
            self.inner.project(point)
        }

        fn cast_ray(
            &self,
            origin: Point3,
            direction: UnitVec3,
            max_distance: f64,
        ) -> Option<crate::surface::RayHit> {
            self.inner.cast_ray(origin, direction, max_distance)
        }

        fn tessellation(&self) -> &TriangleMesh {
            self.inner.tessellation()
        }

        fn drop_tool(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<cutter::Contact> {
            self.inner.drop_tool(profile, line)
        }

        fn tool_gap(
            &self,
            profile: &RevolvedProfile,
            line: &ToolLine,
            query: &GapQuery,
        ) -> Option<crate::gap::ToolGap> {
            self.gaps.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.inner.tool_gap(profile, line, query)
        }
    }

    /// A plate, the plane z = 0, 5 mm either side of the origin.
    fn plate() -> TriangleMesh {
        TriangleMesh {
            vertices: vec![
                Point3::new(-5.0, -5.0, 0.0),
                Point3::new(5.0, -5.0, 0.0),
                Point3::new(5.0, 5.0, 0.0),
                Point3::new(-5.0, 5.0, 0.0),
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
        }
    }

    #[test]
    fn req_op_12_a_move_along_a_face_is_proven_by_stretches_with_few_queries() {
        // A 2 mm ball 0.002 mm above a plate, moving 2 mm along it while it
        // turns a hundredth of a radian about a rotary axis 10 mm below
        // (lane SE-PERF, method 2 of the owner's list of 27 Nov 2026: a
        // whole stretch of a move is bounded before it is sampled). Sampled
        // alone the move takes a grown-tool query every 0.01 mm of travel,
        // over 200 of them; with its stretches bounded first it is proven
        // with a small share of that, and the same move 0.02 mm into the
        // plate is still found.
        let profile = ball_of(1.0);
        let checks = checks_for(&profile, 0.01);
        let centre = Point3::new(0.0, 0.0, -10.0);
        let (sweep, angle) = (Vec3::new(2.0, 0.0, 0.0), 0.01);
        let at = |z: f64| ToolLine {
            origin: Point3::new(-1.0, -0.05, z),
            axis: UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap(),
        };
        let (pose, travel) = moving(at(0.002), sweep, centre, angle, profile.top() + 1.0);
        let stretch = stretches(at(0.002), sweep, centre, angle, 0.01);
        let sampled = Asked::new(&plate());
        assert!(check_motion(&sampled, &checks, 0.01, travel, &pose, None).is_none());
        assert!(sampled.gaps() > 200, "{}", sampled.gaps());
        let bounded = Asked::new(&plate());
        assert!(check_motion(&bounded, &checks, 0.01, travel, &pose, Some(&stretch)).is_none());
        assert!(
            bounded.gaps() * 10 <= sampled.gaps(),
            "{} against {}",
            bounded.gaps(),
            sampled.gaps()
        );
        let (pose, travel) = moving(at(-0.02), sweep, centre, angle, profile.top() + 1.0);
        let stretch = stretches(at(-0.02), sweep, centre, angle, 0.01);
        let cut = Asked::new(&plate());
        let found = check_motion(&cut, &checks, 0.01, travel, &pose, Some(&stretch));
        assert!(
            found.is_some_and(|(g, ..)| g.upper < -0.01),
            "{:?}",
            found.map(|f| f.0)
        );
    }

    #[test]
    fn req_op_12_a_move_cutting_past_half_the_tolerance_is_proven_by_finer_stretches() {
        // A 2 mm ball 0.007 mm into a plate, within the tolerance of 0.01
        // but deeper than the first growth (half the tolerance) leaves room
        // for, moving 2 mm along it: every first sample fails and is
        // checked again finer, about a thousand queries. With its
        // stretches bounded (lane SE-PERF), a stretch whose middle pose
        // fails at the first growth is asked with the finer growths, and
        // the move is proven with a small share of the queries; 0.0105 mm
        // into the plate it is still found.
        let profile = ball_of(1.0);
        let checks = checks_for(&profile, 0.01);
        let centre = Point3::new(0.0, 0.0, -10.0);
        let (sweep, angle) = (Vec3::new(2.0, 0.0, 0.0), 0.0);
        let at = |z: f64| ToolLine {
            origin: Point3::new(-1.0, -0.05, z),
            axis: UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap(),
        };
        let (pose, travel) = moving(at(-0.007), sweep, centre, angle, profile.top() + 1.0);
        let stretch = stretches(at(-0.007), sweep, centre, angle, 0.01);
        let sampled = Asked::new(&plate());
        assert!(check_motion(&sampled, &checks, 0.01, travel, &pose, None).is_none());
        assert!(sampled.gaps() >= 1000, "{}", sampled.gaps());
        let bounded = Asked::new(&plate());
        assert!(check_motion(&bounded, &checks, 0.01, travel, &pose, Some(&stretch)).is_none());
        assert!(bounded.gaps() <= 20, "{}", bounded.gaps());
        let (pose, travel) = moving(at(-0.0105), sweep, centre, angle, profile.top() + 1.0);
        let stretch = stretches(at(-0.0105), sweep, centre, angle, 0.01);
        let cut = Asked::new(&plate());
        let found = check_motion(&cut, &checks, 0.01, travel, &pose, Some(&stretch));
        assert!(
            found.is_some_and(|(g, ..)| g.upper < -0.01),
            "{:?}",
            found.map(|f| f.0)
        );
    }

    #[test]
    fn req_op_12_a_stretch_within_no_pieces_is_answered_at_once() {
        // The move that stalled the exact motion bound on the public
        // crankshaft (see the pin root test below): asked as a stretch
        // within no pieces, the query answers from each face's bounds alone,
        // at once, whether or not they prove it; and an answer cut short is
        // never read as clear when the tool is in the part.
        let surface = crate::MeshSurface::new(&crankshaft()).unwrap();
        let profile = ball_of(1.5875);
        let line = ToolLine {
            origin: Point3::new(30.12811112067591, 4.371648036338245, 1.5876255946573061),
            axis: UnitVec3::new(Vec3::new(0.0, 0.4476688135066719, -0.8941994371579131)).unwrap(),
        };
        let sweep = Vec3::new(
            1.2299508757251942e-5,
            -0.00016018000323825277,
            -0.0022255155355228595,
        );
        let stretch = stretches(line, sweep, Point3::ORIGIN, -0.0009743024932623805, 0.01);
        let (at, query) = stretch(0.0, 1.0);
        let started = std::time::Instant::now();
        for _ in 0..20 {
            let _ = surface.tool_gap(&profile, &at, &query.within_pieces(0));
        }
        assert!(
            started.elapsed().as_secs_f64() < 0.5,
            "{:?}",
            started.elapsed()
        );
        // Pushed half a millimetre into the pin, no bound can prove it.
        let deep = ToolLine {
            origin: at.origin + at.axis.get() * (-0.5),
            ..at
        };
        let g = surface
            .tool_gap(&profile, &deep, &query.within_pieces(0))
            .unwrap();
        assert!(!proven(&g, 0.01), "{g:?}");
    }

    #[test]
    fn req_op_12_a_moving_tool_grazing_a_face_is_proven_clear_at_once() {
        // A 3.175 mm ball lying on its side along a face's edge, 0.128 mm
        // above its plane, the face beginning where the tool's side is
        // upright (a ball's flutes running beside a crank web), turning
        // about a rotary axis 9.6 mm away by a thousandth of a radian: its
        // points move about 0.009 mm, nearly the tolerance. Checked one
        // grown pose at a time (decision record 0729, Q3, as
        // confirmed on 27 Nov 2026) it is proven at once.
        let r = 1.5875;
        let strip = TriangleMesh {
            vertices: vec![
                Point3::new(r, -6.0, 0.0),
                Point3::new(6.0, -6.0, 0.0),
                Point3::new(6.0, 6.0, 0.0),
                Point3::new(r, 6.0, 0.0),
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
        };
        let surface = crate::MeshSurface::new(&strip).unwrap();
        let profile = ball_of(r);
        let line = ToolLine {
            origin: Point3::new(0.0, -5.0 - r, 0.128),
            axis: UnitVec3::new(Vec3::new(0.0, 1.0, 0.0)).unwrap(),
        };
        let (pose, travel) = moving(
            line,
            Vec3::new(0.0, 0.0002, 0.0),
            Point3::new(0.0, 0.0, -9.6),
            -0.00097,
            profile.top() + r,
        );
        assert!(travel > 0.009);
        let checks = checks_for(&profile, 0.01);
        let started = std::time::Instant::now();
        assert!(check_motion(&surface, &checks, 0.01, travel, &pose, None).is_none());
        assert!(
            started.elapsed().as_secs_f64() < 1.0,
            "{:?}",
            started.elapsed()
        );
    }

    /// The public crankshaft, `testdata/stl/crankshaft.stl`.
    fn crankshaft() -> TriangleMesh {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/stl/crankshaft.stl"
        ))
        .unwrap();
        let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
        let mut mesh = TriangleMesh::default();
        for t in 0..count {
            let base = 84 + 50 * t + 12;
            let mut ids = [0_u32; 3];
            for (k, id) in ids.iter_mut().enumerate() {
                let at = |o: usize| {
                    let i = base + 12 * k + o;
                    f64::from(f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()))
                };
                mesh.vertices.push(Point3::new(at(0), at(4), at(8)));
                *id = u32::try_from(mesh.vertices.len() - 1).unwrap();
            }
            mesh.triangles.push(ids);
        }
        mesh
    }

    #[test]
    fn req_op_12_the_crankshaft_pin_root_move_is_proven_clear() {
        // The move that stalled the exact motion bound on the public
        // crankshaft (27 Nov 2026): the 3.175 mm ball at the pin's root
        // against the web at X 30, touching the web's edge (the independent
        // checker reads its gap 0 there), turning 0.00097 rad about X.
        let surface = crate::MeshSurface::new(&crankshaft()).unwrap();
        let profile = ball_of(1.5875);
        let line = ToolLine {
            origin: Point3::new(30.12811112067591, 4.371648036338245, 1.5876255946573061),
            axis: UnitVec3::new(Vec3::new(0.0, 0.4476688135066719, -0.8941994371579131)).unwrap(),
        };
        let (pose, travel) = moving(
            line,
            Vec3::new(
                1.2299508757251942e-5,
                -0.00016018000323825277,
                -0.0022255155355228595,
            ),
            Point3::ORIGIN,
            -0.0009743024932623805,
            profile.top() + profile.cutting_radius(),
        );
        let checks = checks_for(&profile, 0.01);
        let started = std::time::Instant::now();
        let answer = check_motion(&surface, &checks, 0.01, travel, &pose, None);
        assert!(answer.is_none(), "{:?}", answer.map(|a| a.0));
        assert!(
            started.elapsed().as_secs_f64() < 2.0,
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn req_op_12_a_sample_the_search_cannot_settle_is_rechecked_finer_at_once() {
        // A sample of the move check on the public crankshaft (lane
        // SE-PERF, 27 Nov 2026): the 3.175 mm ball over the edge of the end
        // face at X 0, where the tool grown by half the tolerance reads the
        // tolerance itself and the search can neither prove nor refute it
        // (it ran to its cap of pieces, 17 s, nine times in the job). A
        // sample that is rechecked finer when it fails is given a small
        // share of the cap: cut short it is unproven, never a pass, and the
        // finer check proves it.
        let surface = crate::MeshSurface::new(&crankshaft()).unwrap();
        let profile = ball_of(1.5875);
        let axis = UnitVec3::new(Vec3::new(0.0, 0.9503546964546309, 0.31116868564594746)).unwrap();
        // The logged line is the grown tool's, half the tolerance below.
        let line = ToolLine {
            origin: Point3::new(0.09178979675036959, 7.16095577162037, 12.196193925905073)
                + axis.get() * 0.005,
            axis,
        };
        let checks = checks_for(&profile, 0.01);
        let started = std::time::Instant::now();
        let answer = check_motion(&surface, &checks, 0.01, 0.0, &|_| line, None);
        assert!(answer.is_none(), "{:?}", answer.map(|a| a.0));
        assert!(
            started.elapsed().as_secs_f64() < 3.0,
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn req_op_12_a_grown_tool_grazing_the_crankshaft_web_is_settled_at_once() {
        // One sample of the move check on the public crankshaft (27 Nov
        // 2026): the 3.175 mm ball grown by a tenth of the tolerance at the
        // pin's root, its flutes running along the edge of a web face at
        // X 30. A single pose (no motion in the query): the bound from the
        // tool's lower surface along the face's normal settles it, where the
        // dual's multipliers alone ran out of pieces; the independent checker
        // finds no cut deeper than the tolerance there either.
        use openchuck_testkit::contact::{ConvexTool, Geometry, Settings};
        let mesh = crankshaft();
        let surface = crate::MeshSurface::new(&mesh).unwrap();
        let profile = cutter::grow_profile(&ball_of(1.5875), 0.001).unwrap();
        let line = ToolLine {
            origin: Point3::new(30.1281298926032, 5.027586765226726, 0.26685493010008204),
            axis: UnitVec3::new(Vec3::new(0.0, 0.4463386324178039, -0.8948641378507715)).unwrap(),
        };
        let started = std::time::Instant::now();
        let g = surface
            .tool_gap(&profile, &line, &move_query(Vec3::ZERO, 0.01))
            .unwrap();
        let took = started.elapsed().as_secs_f64();
        assert!(proven(&g, 0.01), "{g:?}");
        assert!(took < 0.5, "{took} s");
        let geometry = Geometry::of_mesh(&mesh).unwrap();
        let settings = Settings {
            margin: 5.0,
            tolerance: 1e-4,
            budget: 200_000,
        };
        let theirs = geometry
            .face_gap(
                &ConvexTool::new(&profile).unwrap(),
                line.origin,
                line.axis.get(),
                LAYER * 0.01,
                0.01,
                &settings,
            )
            .unwrap();
        assert!(theirs.upper >= -0.01, "{theirs:?}");
    }

    /// The public blisk, `testdata/stl/blisk.stl`.
    fn blisk() -> TriangleMesh {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/stl/blisk.stl"
        ))
        .unwrap();
        let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
        let mut mesh = TriangleMesh::default();
        for t in 0..count {
            let base = 84 + 50 * t + 12;
            let mut ids = [0_u32; 3];
            for (k, id) in ids.iter_mut().enumerate() {
                let at = |o: usize| {
                    let i = base + 12 * k + o;
                    f64::from(f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()))
                };
                mesh.vertices.push(Point3::new(at(0), at(4), at(8)));
                *id = u32::try_from(mesh.vertices.len() - 1).unwrap();
            }
            mesh.triangles.push(ids);
        }
        mesh
    }

    /// A 3 mm flat end with flutes to 16 mm.
    fn flat_3mm() -> RevolvedProfile {
        use openchuck_types::tool::{ProfilePoint, ProfileSegment, ToolProfile};
        ToolProfile {
            segments: vec![
                ProfileSegment::Line {
                    to: ProfilePoint::new(1.5, 0.0),
                },
                ProfileSegment::Line {
                    to: ProfilePoint::new(1.5, 16.0),
                },
            ],
        }
        .validate()
        .unwrap()
    }

    /// One grown sample of the move check at `line` on `mesh`: proven when
    /// the independent checker finds no cut deeper than the tolerance
    /// there, within half a second, and the two overlap.
    fn sample_agrees(mesh: &TriangleMesh, profile: &RevolvedProfile, line: ToolLine) {
        use openchuck_testkit::contact::{ConvexTool, Geometry, Settings};
        let surface = crate::MeshSurface::new(mesh).unwrap();
        let started = std::time::Instant::now();
        let g = surface
            .tool_gap(profile, &line, &move_query(Vec3::ZERO, 0.01))
            .unwrap();
        let took = started.elapsed().as_secs_f64();
        let geometry = Geometry::of_mesh(mesh).unwrap();
        let settings = Settings {
            margin: 5.0,
            tolerance: 1e-4,
            budget: 400_000,
        };
        let theirs = geometry
            .face_gap(
                &ConvexTool::new(profile).unwrap(),
                line.origin,
                line.axis.get(),
                LAYER * 0.01,
                0.01,
                &settings,
            )
            .unwrap();
        assert!(took < 0.5, "{took} s: {g:?}");
        if theirs.lower >= -0.01 {
            assert!(proven(&g, 0.01), "{g:?} against {theirs:?}");
        }
        assert!(
            theirs.lower <= g.upper + 1e-6 && g.lower <= theirs.upper + 1e-6,
            "{g:?} against {theirs:?}"
        );
    }

    #[test]
    fn req_op_12_a_flat_end_along_a_blisk_blade_is_settled_at_once() {
        // One sample of the move check on the public blisk (27 Nov 2026): a
        // 3 mm flat end grown by a tenth of the tolerance along a blade at
        // X 26, where the dual ran out of pieces after a minute.
        sample_agrees(
            &blisk(),
            &cutter::grow_profile(&flat_3mm(), 0.001).unwrap(),
            ToolLine {
                origin: Point3::new(25.863143502192667, -12.852973502343001, 15.352902130085894),
                axis: UnitVec3::new(Vec3::new(0.0, -0.6787119585156624, 0.7344045733571066))
                    .unwrap(),
            },
        );
    }

    #[test]
    fn req_op_12_a_ball_passing_under_a_face_below_its_layer_is_settled_at_once() {
        // Three samples of the move check on the public blisk (lane
        // SE-PERF, 27 Nov 2026): a 3 mm ball grown by half the tolerance,
        // beside a blade. Under one small place of a face the ball passes
        // below the layer and is clear of the face's prism above the
        // layer's floor by a few micrometres: nothing counts there, but
        // only a plane leaning as the ball's own surface does parts them,
        // and without it the place was halved until the pieces ran out
        // (about 1,400 samples in the first 7 minutes of the job, 0.7 to
        // 1.1 s each at 4,096 pieces; 17 s each at the search's own cap).
        let ball = cutter::grow_profile(&ball_of(1.5), 0.005).unwrap();
        let mesh = blisk();
        for (tip, axis) in [
            (
                Point3::new(26.21162319325053, 9.882742617251452, 17.365848196177094),
                Vec3::new(0.0, 0.5211065836573098, 0.8534916100753465),
            ),
            (
                Point3::new(23.469310553204792, 19.959728585920725, -0.8824015753254995),
                Vec3::new(0.0, 0.9993647806823853, -0.03563755226791186),
            ),
            (
                Point3::new(14.017279142984387, 16.793136086576144, 10.969426535797933),
                Vec3::new(0.0, 0.6104692070959622, 0.7920399909017392),
            ),
        ] {
            sample_agrees(
                &mesh,
                &ball,
                ToolLine {
                    origin: tip,
                    axis: UnitVec3::new(axis).unwrap(),
                },
            );
        }
    }

    #[test]
    fn req_op_12_a_flat_end_whose_corner_passes_a_face_below_its_layer_is_settled_at_once() {
        // A sample of the move check on the public blisk at the finest
        // growth (lane SE-PERF, 27 Nov 2026): the corner of a 3 mm flat end
        // passes a small place of a face a few micrometres clear, at the
        // depth of the layer's floor, its side beside the place above and
        // its bottom over it below. Nothing counts there (the independent
        // checker reads 0.0082 mm, within the tolerance), but the plane
        // that parts them is the one along the tool's side, found from a
        // point of the place above the floor; without it the search ran to
        // its cap of pieces, 17 to 30 s, and the move was left out.
        sample_agrees(
            &blisk(),
            &cutter::grow_profile(&flat_3mm(), 0.005 / 64.0).unwrap(),
            ToolLine {
                origin: Point3::new(32.135088242599764, 13.028077435040666, 14.808769655743358),
                axis: UnitVec3::new(Vec3::new(0.0, 0.43921578773187847, 0.8983815958750856))
                    .unwrap(),
            },
        );
    }

    #[test]
    fn req_op_12_a_flat_end_whose_corner_grazes_a_piece_is_settled_at_once() {
        // Four more samples of the move check on the public blisk at the
        // finest growth (lane SE-PERF, 27 Nov 2026), each of which ran to
        // the search's cap of pieces: the corner of the 3 mm flat end a
        // fraction of a micrometre clear of a small place of a face, in two
        // of them inside the thin region a nearly level neighbour leaves a
        // face to count. Each must be settled at once, and where it is
        // proven the independent checker must not read deeper than the
        // tolerance.
        use openchuck_testkit::contact::{ConvexTool, Geometry, Settings};
        let mesh = blisk();
        let surface = crate::MeshSurface::new(&mesh).unwrap();
        let geometry = Geometry::of_mesh(&mesh).unwrap();
        let profile = cutter::grow_profile(&flat_3mm(), 0.005 / 64.0).unwrap();
        let tool = ConvexTool::new(&profile).unwrap();
        for (tip, axis) in [
            (
                Point3::new(39.74304147790153, -19.688781456717635, 2.66530518881695),
                Vec3::new(0.0, -0.9988906834292923, 0.047089304073871886),
            ),
            (
                Point3::new(38.634574865149006, -19.612141004217953, 4.933094161277826),
                Vec3::new(0.0, -0.998736097204247, 0.05026139812250504),
            ),
            (
                Point3::new(29.60809652062892, -5.990183095756758, -18.94396242886031),
                Vec3::new(0.0, -0.4665616263280874, -0.8844886934484185),
            ),
            (
                Point3::new(41.463678983598314, 11.487210660686216, -17.41229587436939),
                Vec3::new(0.0, -0.06844945768971303, -0.9976545853861367),
            ),
        ] {
            let line = ToolLine {
                origin: tip,
                axis: UnitVec3::new(axis).unwrap(),
            };
            let started = std::time::Instant::now();
            let g = surface.tool_gap(&profile, &line, &move_query(Vec3::ZERO, 0.01));
            let took = started.elapsed().as_secs_f64();
            assert!(took < 1.0, "{took} s: {g:?}");
            if g.is_none_or(|g| proven(&g, 0.01)) {
                let settings = Settings {
                    margin: 5.0,
                    tolerance: 1e-4,
                    budget: 20_000,
                };
                let upper = match geometry.face_gap(
                    &tool,
                    line.origin,
                    line.axis.get(),
                    LAYER * 0.01,
                    0.01,
                    &settings,
                ) {
                    Ok(b) => b.upper,
                    Err(openchuck_testkit::contact::ContactError::Budget { upper, .. }) => upper,
                    Err(e) => panic!("{e}"),
                };
                assert!(upper >= -0.01 - 1e-6, "{g:?} against {upper}");
            }
        }
    }

    #[test]
    fn req_op_12_a_flat_end_overhanging_the_blisk_rim_is_settled_at_once() {
        // One sample of the move check on the public blisk (27 Nov 2026): a
        // 3 mm flat end grown by a tenth of the tolerance, its bottom resting
        // on the rim at the end face X 0 and overhanging it. The end face's
        // pieces under the rim lie wholly below the tool, parted from it by
        // a plane across the face towards the tool's nearest point; the
        // independent checker reads the gap -0.001 there (the growth).
        use openchuck_testkit::contact::{ConvexTool, Geometry, Settings};
        let mesh = blisk();
        let profile = cutter::grow_profile(&flat_3mm(), 0.001).unwrap();
        let line = ToolLine {
            origin: Point3::new(0.006857042969743199, 0.8612806537201169, 19.97784899716719),
            axis: UnitVec3::new(Vec3::new(0.0, 0.0245498683554625, 0.9996986065628628)).unwrap(),
        };
        let surface = crate::MeshSurface::new(&mesh).unwrap();
        let started = std::time::Instant::now();
        let g = surface
            .tool_gap(&profile, &line, &move_query(Vec3::ZERO, 0.01))
            .unwrap();
        let took = started.elapsed().as_secs_f64();
        assert!(proven(&g, 0.01), "{g:?}");
        assert!(took < 0.5, "{took} s");
        let geometry = Geometry::of_mesh(&mesh).unwrap();
        let settings = Settings {
            margin: 5.0,
            tolerance: 1e-4,
            budget: 400_000,
        };
        let theirs = geometry
            .face_gap(
                &ConvexTool::new(&profile).unwrap(),
                line.origin,
                line.axis.get(),
                LAYER * 0.01,
                0.01,
                &settings,
            )
            .unwrap();
        assert!(
            theirs.lower <= g.upper + 1e-6 && g.lower <= theirs.upper + 1e-6,
            "{g:?} against {theirs:?}"
        );
    }

    #[test]
    fn req_op_12_a_sample_the_coarse_growth_fails_is_proven_finer() {
        // A ball resting 0.0095 mm into a plate, within the tolerance of
        // 0.01: grown by a tenth of the tolerance it reads 0.0105, so the
        // sample is checked again with the tool grown a quarter as much, and
        // proven. 0.0105 mm into the plate it fails at every growth.
        let plate = TriangleMesh {
            vertices: vec![
                Point3::new(-5.0, -5.0, 0.0),
                Point3::new(5.0, -5.0, 0.0),
                Point3::new(5.0, 5.0, 0.0),
                Point3::new(-5.0, 5.0, 0.0),
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
        };
        let surface = crate::MeshSurface::new(&plate).unwrap();
        let profile = ball_of(1.0);
        let checks = checks_for(&profile, 0.01);
        let at = |depth: f64| {
            move |_: f64| ToolLine {
                origin: Point3::new(0.2, 0.1, -depth),
                axis: UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap(),
            }
        };
        assert!(check_motion(&surface, &checks, 0.01, 0.0, &at(0.0095), None).is_none());
        assert!(check_motion(&surface, &checks, 0.01, 0.0, &at(0.0105), None).is_some());
    }

    #[test]
    fn req_op_12_a_move_that_dips_between_its_ends_is_found() {
        // A move clear of a plate at both ends that dips 0.05 mm into it at
        // its middle: the samples between find the cut.
        let plate = TriangleMesh {
            vertices: vec![
                Point3::new(-5.0, -5.0, 0.0),
                Point3::new(5.0, -5.0, 0.0),
                Point3::new(5.0, 5.0, 0.0),
                Point3::new(-5.0, 5.0, 0.0),
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
        };
        let surface = crate::MeshSurface::new(&plate).unwrap();
        let profile = ball_of(1.0);
        let checks = checks_for(&profile, 0.01);
        let pose = |f: f64| ToolLine {
            origin: Point3::new(
                -1.0 + 2.0 * f,
                0.0,
                0.02 - 0.07 * (std::f64::consts::PI * f).sin(),
            ),
            axis: UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap(),
        };
        // No point moves more than the path's length, about 2.01 mm.
        let found = check_motion(&surface, &checks, 0.01, 2.1, &pose, None);
        assert!(
            found.is_some_and(|(g, ..)| g.upper < -0.01),
            "{:?}",
            found.map(|f| f.0)
        );
        assert!(
            check_motion(
                &surface,
                &checks,
                0.01,
                2.1,
                &|f| pose(if f < 0.5 { 0.0 } else { 1.0 }),
                None
            )
            .is_none()
        );
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(48))]

        /// A move proven by the check cuts no deeper than the allowance at
        /// any pose along it, as the independent checker measures each pose
        /// (decision record 0729, Q3, the method confirmed on 27 Nov
        /// 2026), over an uneven part with convex and concave edges.
        #[test]
        fn req_op_12_a_move_the_check_proves_cuts_no_deeper_at_any_pose(
            seed in proptest::array::uniform4(0.0_f64..1.0),
            tip in (-2.0_f64..2.0, -2.0_f64..2.0, -0.3_f64..1.0),
            lean in (-0.6_f64..0.6, -0.6_f64..0.6),
            sweep in (-1.0_f64..1.0, -1.0_f64..1.0, -0.2_f64..0.2),
            angle in -0.02_f64..0.02,
            r in 0.5_f64..2.0,
        ) {
            use openchuck_testkit::contact::{ConvexTool, Geometry, Settings};
            let [a, b, c, d] = seed;
            let v = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
            let part = TriangleMesh {
                vertices: vec![
                    v(-4.0, -4.0, -2.0 + a),
                    v(0.3 * b, -4.0, 0.0),
                    v(4.0, -4.0, -1.0 + c),
                    v(-4.0, 4.0, -2.0 + d),
                    v(-0.3 * b, 4.0, 0.2 * a),
                    v(4.0, 4.0, -1.5 + 0.5 * c),
                ],
                triangles: vec![[0, 1, 4], [0, 4, 3], [1, 2, 5], [1, 5, 4]],
            };
            let surface = crate::MeshSurface::new(&part).unwrap();
            let geometry = Geometry::of_mesh(&part).unwrap();
            let profile = ball_of(r);
            let tool = ConvexTool::new(&profile).unwrap();
            let line = ToolLine {
                origin: Point3::new(tip.0, tip.1, tip.2),
                axis: UnitVec3::new(Vec3::new(lean.0, lean.1, 1.0)).unwrap(),
            };
            let (pose, travel) = moving(
                line,
                Vec3::new(sweep.0, sweep.1, sweep.2),
                Point3::new(0.0, 0.0, -6.0),
                angle,
                profile.top() + r,
            );
            let allowed = 0.01;
            let checks = checks_for(&profile, allowed);
            // With the stretches bounded first (lane SE-PERF) a move the
            // samples alone prove is still proven, and whatever is proven
            // either way holds at every pose.
            let stretch = stretches(line, Vec3::new(sweep.0, sweep.1, sweep.2), Point3::new(0.0, 0.0, -6.0), angle, allowed);
            let sampled = check_motion(&surface, &checks, allowed, travel, &pose, None).is_none();
            let bounded = check_motion(&surface, &checks, allowed, travel, &pose, Some(&stretch)).is_none();
            proptest::prop_assert!(bounded || !sampled, "the samples prove it and the stretches do not");
            if bounded {
                let settings = Settings { margin: 5.0, tolerance: 1e-4, budget: 20_000 };
                for k in 0..=32 {
                    let at = pose(f64::from(k) / 32.0);
                    if let Ok(b) = geometry.face_gap(&tool, at.origin, at.axis.get(), LAYER * allowed, allowed, &settings) {
                        proptest::prop_assert!(b.upper >= -allowed - 1e-6, "{b:?} at {k}");
                    }
                }
            }
        }
    }

    #[test]
    fn req_op_12_the_move_check_finds_a_cut_deeper_than_its_layer() {
        // A ball plunged 1 mm into the top of a plate, far deeper than the
        // tolerance and the layer: the check must not prove it (decision
        // record 0729, Q3). A face reads a cut deeper than its layer
        // as the layer, so the layer must lie deeper than the allowance.
        let tolerance = 0.01;
        let plate = TriangleMesh {
            vertices: vec![
                Point3::new(-5.0, -5.0, 0.0),
                Point3::new(5.0, -5.0, 0.0),
                Point3::new(5.0, 5.0, 0.0),
                Point3::new(-5.0, 5.0, 0.0),
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
        };
        let mesh = crate::MeshSurface::new(&plate).unwrap();
        let (profile, line) = ball_at(Point3::new(0.3, 0.2, -1.0));
        for sweep in [Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)] {
            let g = mesh
                .tool_gap(&profile, &line, &move_query(sweep, tolerance))
                .unwrap();
            assert!(!proven(&g, tolerance), "mesh, sweep {sweep:?}: {g:?}");
        }
        // On an exact face: the top of a cylinder of radius 10, plunged 1 mm.
        let model = openchuck_testkit::brep::banded_cylinder(10.0, 20.0, &[]);
        let exact = crate::BrepSurface::new(&model).unwrap();
        let (profile, line) = ball_at(Point3::new(10.0, 0.0, 9.0));
        let g = exact
            .tool_gap(&profile, &line, &move_query(Vec3::ZERO, tolerance))
            .unwrap();
        assert!(!proven(&g, tolerance), "exact face: {g:?}");
        // A ball resting on the plate is proven.
        let (profile, line) = ball_at(Point3::new(0.3, 0.2, 0.0));
        let g = mesh
            .tool_gap(&profile, &line, &move_query(Vec3::ZERO, tolerance))
            .unwrap();
        assert!(proven(&g, tolerance), "resting: {g:?}");
    }

    #[test]
    fn req_op_20_req_ui_12_an_area_at_one_x_is_listed_at_that_x() {
        use crate::assemble::{Unreached, UnreachedReason};
        let area = |lo: f64, hi: f64| Unreached {
            x: (lo, hi),
            a: (0.0, 360.0),
            area: 40.1,
            reason: UnreachedReason::NearHeldRegion,
            points: Vec::new(),
        };
        let text = crate::words::plain(&unreached_list(
            &[area(10.0, 10.0), area(12.0, 14.5)],
            2.0,
            0.0,
        ));
        assert!(text.contains("X 10.000 all round (40.1 mm2)"), "{text}");
        assert!(!text.contains("10.000 to 10.000"), "{text}");
        assert!(text.contains("X 12.000 to 14.500 all round"), "{text}");
    }

    #[test]
    fn req_op_05_req_ui_12_material_left_beyond_the_tolerance_is_a_warning() {
        // Decision record 0536 step 2: material left beyond the tolerance is
        // a warning, pointing at the tolerance; none is said when nothing is
        // left beyond it.
        assert_eq!(under_warning(0.0), None);
        assert_eq!(
            under_warning(0.012_34),
            Some(
                Notice::warning(
                    "some moves leave up to 0.0123 mm of material, more than the tolerance, \
                     because the surface changes faster than the path can follow"
                )
                .about(topic::MATERIAL_LEFT)
                .with_setting(names::TOLERANCE)
            )
        );
    }

    #[test]
    fn req_set_09_the_tracks_start_and_end_outside_the_held_bands() {
        // A band over each end: the range starts and ends at the bands' inner
        // edges; a band inside the range or beyond it changes nothing.
        assert_eq!(
            outside_held(-8.0, 42.0, &[(-20.0, -5.0), (38.0, 50.0)]),
            (-5.0, 38.0)
        );
        assert_eq!(outside_held(0.0, 30.0, &[]), (0.0, 30.0));
        assert_eq!(
            outside_held(0.0, 30.0, &[(10.0, 12.0), (40.0, 50.0)]),
            (0.0, 30.0)
        );
        // Overlapping bands at one end are both passed.
        assert_eq!(
            outside_held(0.0, 30.0, &[(2.0, 4.0), (-1.0, 3.0)]),
            (4.0, 30.0)
        );
    }

    #[test]
    fn req_op_15_the_taut_string_is_straight_where_the_band_allows() {
        let x: Vec<f64> = (0..=10).map(f64::from).collect();
        let lo = vec![-1.0; 11];
        let hi = vec![1.0; 11];
        let s = taut_string(&x, &lo, &hi, 0.5, -0.5);
        assert_eq!(s, vec![(0.0, 0.5), (10.0, -0.5)]);
    }

    #[test]
    fn req_op_15_the_taut_string_stays_in_the_band_and_removes_jitter() {
        // A ramp with jitter of +/- 0.3 inside a band of +/- 0.5: the string
        // has no reversals and stays inside every gate.
        let x: Vec<f64> = (0..=200).map(|i| f64::from(i) * 0.1).collect();
        let target: Vec<f64> = x
            .iter()
            .enumerate()
            .map(|(i, x)| 2.0 * x + if i % 2 == 0 { 0.3 } else { -0.3 })
            .collect();
        let lo: Vec<f64> = target.iter().map(|t| t - 0.5).collect();
        let hi: Vec<f64> = target.iter().map(|t| t + 0.5).collect();
        let s = taut_string(&x, &lo, &hi, target[0], target[200]);
        for (i, xi) in x.iter().enumerate() {
            let y = eval(&s, *xi);
            assert!(y >= lo[i] - 1e-9 && y <= hi[i] + 1e-9, "{i}: {y}");
        }
        let ys: Vec<Degrees> = x.iter().map(|xi| Degrees(eval(&s, *xi))).collect();
        assert_eq!(crate::rotary::reversals(&ys, 0.0), 0);
        let raw: Vec<Degrees> = target.iter().map(|t| Degrees(*t)).collect();
        assert!(crate::rotary::reversals(&raw, 0.0) > 100);
    }

    #[test]
    fn req_op_06_smoothing_keeps_a_monotone_target_exactly() {
        // A straight ramp needs no turn: the angles are the targets, not the
        // shortest path across the band.
        let samples: Vec<(f64, f64)> = (0..=100)
            .map(|i| (f64::from(i) * 0.01, 3.0 * f64::from(i)))
            .collect();
        assert_eq!(smooth_band(samples.clone(), 10.0), samples);
    }

    #[test]
    fn req_op_06_req_op_15_smoothing_removes_small_reversals_with_least_deviation() {
        // A rising target with a dip of 4 inside a band of 3: no reversal is
        // left, every angle stays in the band, and away from the dip the
        // angles are the targets.
        let samples: Vec<(f64, f64)> = (0..=200)
            .map(|i| {
                let x = f64::from(i);
                let dip = if (90..110).contains(&i) { -4.0 } else { 0.0 };
                (x, 0.5 * x + dip)
            })
            .collect();
        let out = smooth_band(samples.clone(), 3.0);
        let ys: Vec<Degrees> = out.iter().map(|p| Degrees(p.1)).collect();
        assert_eq!(crate::rotary::reversals(&ys, 0.0), 0);
        let mut worst = 0.0_f64;
        for (o, s) in out.iter().zip(&samples) {
            worst = worst.max((o.1 - s.1).abs());
            assert!((o.1 - s.1).abs() <= 3.0 + 1e-9);
        }
        assert!(worst > 1.0 && worst <= 2.0 + 1e-9, "{worst}");
        assert_eq!(out[10], samples[10]);
        assert_eq!(out[190], samples[190]);
        // A real reversal (a hump of 20 against a band of 3) stays, turning
        // on the hump's own top.
        let hump: Vec<(f64, f64)> = (0..=200)
            .map(|i| {
                let x = f64::from(i);
                (x, 20.0 - (x - 100.0).abs() * 0.2)
            })
            .collect();
        let out = smooth_band(hump.clone(), 3.0);
        let ys: Vec<Degrees> = out.iter().map(|p| Degrees(p.1)).collect();
        assert_eq!(crate::rotary::reversals(&ys, 0.0), 1);
        assert!((out[100].1 - 20.0).abs() < 1e-9);
    }

    #[test]
    fn req_op_15_the_taut_string_bends_round_a_sine() {
        let x: Vec<f64> = (0..=400).map(|i| f64::from(i) * 0.05).collect();
        let target: Vec<f64> = x.iter().map(|x| 3.0 * x.sin()).collect();
        let lo: Vec<f64> = target.iter().map(|t| t - 0.4).collect();
        let hi: Vec<f64> = target.iter().map(|t| t + 0.4).collect();
        let s = taut_string(&x, &lo, &hi, target[0], target[400]);
        for (i, xi) in x.iter().enumerate() {
            let y = eval(&s, *xi);
            assert!(y >= lo[i] - 1e-9 && y <= hi[i] + 1e-9, "{i}: {y}");
        }
        let ys: Vec<Degrees> = x.iter().map(|xi| Degrees(eval(&s, *xi))).collect();
        // Over 0 to 20 the sine turns six times (at pi/2, 3 pi/2, ... 11 pi/2);
        // the band is too narrow to skip any, and the string adds none.
        assert_eq!(crate::rotary::reversals(&ys, 0.0), 6);
    }

    /// The continuous seed's walk along a track of rays at `xs` and `ths`
    /// (degrees), each tool on the planned axis `tilt` degrees across the
    /// ray: the placed tools, dropped on the seed's lines.
    fn seed_walk(
        surface: &dyn crate::surface::SurfaceSource,
        profile: &RevolvedProfile,
        track: &[(f64, f64)],
        tilt: f64,
    ) -> Vec<Contact> {
        track
            .iter()
            .map(|&(x, th)| {
                let (s, c) = th.to_radians().sin_cos();
                let ray = ToolLine {
                    origin: Point3::new(x, 40.0 * c, 40.0 * s),
                    axis: UnitVec3::new(Vec3::new(0.0, c, s)).unwrap(),
                };
                let (s, c) = (th + tilt).to_radians().sin_cos();
                let axis = UnitVec3::new(Vec3::new(0.0, c, s)).unwrap();
                let line = rolling_seed(surface, profile, &ray, None, axis).unwrap();
                surface.drop_tool(profile, &line).unwrap()
            })
            .collect()
    }

    /// The largest distance the tip moves between neighbouring tools.
    fn largest_step(tools: &[Contact]) -> f64 {
        tools
            .windows(2)
            .map(|w| w[0].tip.distance(w[1].tip))
            .fold(0.0, f64::max)
    }

    /// Decision record 0729, Q1 A (OI-337 item 1): along a track over a
    /// sharp convex edge of a mesh (a square bar's corner, where the drive
    /// normal turns 90 degrees), the continuous seed moves the tool's tip
    /// no further than a bound proportional to the track's step, for a ball
    /// and a flat end, at tilt 0 and 10 degrees; at tilt 0 the tool's
    /// contact stays on the edge while its lean turns from one face's to the
    /// other's. The seed from the drive normal, which the rays' passes used
    /// before, jumps across the edge by more than the ball's radius.
    #[test]
    fn req_op_05_seed_is_continuous_over_a_sharp_edge_of_a_mesh() {
        let square = [(-5.0, -5.0), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)];
        let mesh = openchuck_testkit::parts::prism(&square, 0.0, 20.0, 4);
        let surface = crate::MeshSurface::new(&mesh).unwrap();
        // 0.01 degree steps from one face, over the corner at 45 degrees, to
        // the other: about 0.0017 mm of track at the corner.
        let track: Vec<(f64, f64)> = (0..=3000)
            .map(|i| (10.0, 30.0 + 0.01 * f64::from(i)))
            .collect();
        for (name, profile) in [("ball", ball_of(1.5)), ("flat end", flat_3mm())] {
            for tilt in [0.0, 10.0] {
                let tools = seed_walk(&surface, &profile, &track, tilt);
                let step = largest_step(&tools);
                assert!(
                    step < 0.02,
                    "{name} at tilt {tilt}: the tip moved {step:.4} mm in one step"
                );
                // The tool rolls round the edge: every tool rests on a face
                // of the bar, none inside it or off it.
                for t in &tools {
                    let off = t.contact.y.abs().max(t.contact.z.abs()) - 5.0;
                    assert!(
                        off.abs() < 1e-9,
                        "{name} at tilt {tilt}: contact {:?} is {off:.3e} mm off the bar",
                        t.contact
                    );
                }
                if tilt == 0.0 {
                    for (t, (_, th)) in tools.iter().zip(&track) {
                        if (40.0..=50.0).contains(th) {
                            assert!(
                                (t.contact.y - 5.0).abs() < 1e-6
                                    && (t.contact.z - 5.0).abs() < 1e-6,
                                "{name} at {th}: contact {:?} is off the edge",
                                t.contact
                            );
                        }
                    }
                }
            }
        }
        // The seed it replaces: the ball's point with the drive normal on
        // the drive point. Across the corner the normal turns 90 degrees in
        // one step, and the ball with it.
        let r = 1.5;
        let profile = ball_of(r);
        let old: Vec<Contact> = track
            .iter()
            .map(|&(x, th)| {
                let (s, c) = th.to_radians().sin_cos();
                let outward = Vec3::new(0.0, c, s);
                let hit = surface
                    .cast_ray(
                        Point3::new(x, 40.0 * c, 40.0 * s),
                        UnitVec3::new(-outward).unwrap(),
                        40.0,
                    )
                    .unwrap();
                let axis = UnitVec3::new(outward).unwrap();
                let line = ToolLine {
                    origin: hit.point + (hit.normal.get() * r - outward * r),
                    axis,
                };
                surface.drop_tool(&profile, &line).unwrap()
            })
            .collect();
        assert!(largest_step(&old) > r, "{}", largest_step(&old));
    }

    /// As [`req_op_05_seed_is_continuous_over_a_sharp_edge_of_a_mesh`], on an
    /// exact part with its exact drops on: an axial track over a shoulder's
    /// sharp outside edge (radius 12 at X 24), where the drive's ray drops
    /// from the large cylinder to the fillet below it. The ball rolls over
    /// the edge, its contact on it, instead of jumping down. As it rolls off
    /// the edge's side its centre falls as the square root of the track's
    /// step (a ball over a corner), so no bound proportional to the step
    /// holds there; continuity is shown instead by refining: the largest
    /// step of the tip shrinks with the track's step, as a jump would not.
    #[test]
    fn req_op_05_seed_is_continuous_over_a_sharp_edge_of_an_exact_part() {
        let model = openchuck_testkit::brep::shouldered_shaft(4);
        let surface = crate::BrepSurface::new(&model)
            .unwrap()
            .with_exact_drops(true);
        let axial = |x0: f64, dx: f64, n: u32| -> Vec<(f64, f64)> {
            (0..=n).map(|i| (x0 + dx * f64::from(i), 30.0)).collect()
        };
        for (name, profile) in [("ball", ball_of(1.5)), ("flat end", flat_3mm())] {
            for tilt in [0.0, 10.0] {
                let track = axial(22.5, 0.001, 3000);
                let tools = seed_walk(&surface, &profile, &track, tilt);
                let (worst, step) = tools
                    .windows(2)
                    .enumerate()
                    .map(|(i, w)| (i, w[0].tip.distance(w[1].tip)))
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap();
                assert!(
                    step < 0.1,
                    "{name} at tilt {tilt}: the tip moved {step:.4} mm in one step"
                );
                // The worst step, walked a hundred times finer.
                let fine = seed_walk(
                    &surface,
                    &profile,
                    &axial(track[worst].0, 0.00001, 100),
                    tilt,
                );
                let finer = largest_step(&fine);
                assert!(
                    finer <= 0.5 * step,
                    "{name} at tilt {tilt}: at X {:.4} the tip moved {step:.5} mm in a step of \
                     0.001 mm and {finer:.5} mm in a step a hundred times finer",
                    track[worst].0
                );
            }
        }
        let track = axial(22.5, 0.001, 3000);
        let tools = seed_walk(&surface, &ball_of(1.5), &track, 0.0);
        for (t, (x, _)) in tools.iter().zip(&track) {
            if (24.1..=25.4).contains(x) {
                let radius = t.contact.y.hypot(t.contact.z);
                assert!(
                    (t.contact.x - 24.0).abs() < 1e-3 && (radius - 12.0).abs() < 1e-3,
                    "at X {x}: contact {:?} is off the edge",
                    t.contact
                );
            }
        }
    }

    /// The continuous seed turns a round tip about its centre and a flat
    /// bottom about its tip.
    #[test]
    fn req_op_05_the_seed_turns_a_ball_about_its_centre_and_a_flat_end_about_its_tip() {
        assert!((pivot_height(&ball_of(1.5)) - 1.5).abs() < 1e-12);
        assert!(pivot_height(&flat_3mm()).abs() < 1e-12);
    }

    /// How far a ball of radius `r` at the straight move from `a` to `b`
    /// reaches into the square bar 10 mm across along X, sampled every
    /// hundredth of the move: the machine's linear axes and A each moved in
    /// proportion, as the controller moves them.
    fn deepest_into_square(plan: &Plan<'_>, a: &Node, b: &Node, r: f64) -> f64 {
        let rotary = &plan.input.rotary;
        let (pa, pb) = (
            rotary.to_axis(a.contact.tip, a.a),
            rotary.to_axis(b.contact.tip, b.a),
        );
        let turn = crate::rotary::nearest_turn(b.a, a.a).0 - a.a.0;
        (0..=100)
            .map(|k| {
                let f = f64::from(k) / 100.0;
                let at = crate::rotary::AxisPosition {
                    along: pa.along + f * (pb.along - pa.along),
                    across: pa.across + f * (pb.across - pa.across),
                    height: pa.height + f * (pb.height - pa.height),
                };
                let angle = Degrees(a.a.0 + f * turn);
                let c = rotary.to_model(at, angle) + rotary.tool_axis(angle).get() * r;
                let (dy, dz) = (c.y.abs() - 5.0, c.z.abs() - 5.0);
                let outside = if dy > 0.0 && dz > 0.0 {
                    dy.hypot(dz)
                } else {
                    dy.max(dz)
                };
                r - outside
            })
            .fold(f64::NEG_INFINITY, f64::max)
    }

    /// Issue #1213. A move whose middle has no tool, its two ends resting
    /// either side of a sharp convex edge (as on the blade tips of the STEP
    /// blisk, after every halving and raise), cuts the corner off the edge
    /// when kept as one straight move. It is split at the tool dropped at
    /// the middle of the straight move, until each move holds, with the
    /// Thorough gouge check off (where it was kept untested) and on (where
    /// it was left out and listed).
    #[test]
    fn req_op_12_a_move_with_no_tool_at_its_middle_is_split_round_a_sharp_edge() {
        use crate::{AcceptAll, AnalyticStock};
        use openchuck_types::ir::PathTags;
        use openchuck_types::machine::MachineProfile;
        let square = [(-5.0, -5.0), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)];
        let mesh = openchuck_testkit::parts::prism(&square, 0.0, 12.0, 24);
        let surface = crate::MeshSurface::new(&mesh).unwrap();
        let stock = AnalyticStock::Box(openchuck_types::geometry::Aabb {
            min: Point3::new(-1.0, -9.0, -9.0),
            max: Point3::new(13.0, 9.0, 9.0),
        });
        let machine = MachineProfile::example_x_rotary();
        let ball = ball_of(1.5);
        let tags = PathTags {
            operation: "op".into(),
            setup: "setup".into(),
            tool: "tool".into(),
        };
        let input = StrategyInput {
            surface: &surface,
            stock: &stock,
            collision: &AcceptAll,
            tool: &ball,
            rotary: crate::rotary::RotaryMapping::of_profile(&machine),
            clearance: machine.clearance,
            max_feeds: machine.max_feeds,
            tags: &tags,
            facing: None,
            keep_out: &[],
            shank: None,
        };
        let tolerance = 0.01;
        let zones = crate::section::zones(&surface, 0.0, 12.0, 8.0, tolerance);
        let checks = checks_for(&ball, tolerance);
        let cancel = CancelToken::new();
        // Round the edge at Y 5, Z 5, at X 6, from 41 to 49 degrees: the
        // tool rests on the edge at both ends, and its tip travels 1.2 mm,
        // less than the tool's radius, so the move is not broken.
        let track = Track {
            x0: 6.0,
            x1: 6.0,
            th0: 41.0,
            th1: 49.0,
            seeds: 2,
            samples: 48,
            zone: 0,
            contour: None,
        };
        for thorough in [false, true] {
            let plan = Plan {
                input: &input,
                region: None,
                constrained: false,
                drop_profile: &ball,
                convex: true,
                reach: 1.5,
                flat_bottom: false,
                leave: 0.0,
                tolerance,
                chord: CHORD_FACTOR * tolerance,
                allowed: tolerance,
                thorough,
                checks: if thorough { &checks } else { &[] },
                proof: None,
                cancel: &cancel,
                outside: 9.0,
                zones: &zones,
                sense: input.rotary.sense.sign(),
                body: None,
                contours: Vec::new(),
            };
            let axis = plan.axis_plan(&track, 0.0, 10.0, &mut Findings::default());
            let a = plan.node(&track, &axis, 0.0).unwrap();
            let b = plan.node(&track, &axis, 1.0).unwrap();
            // Kept whole, the straight move cuts into the edge.
            let whole = deepest_into_square(&plan, &a, &b, 1.5);
            assert!(whole > 0.05, "{whole}");
            let mut out = Refined {
                gouge_splits: GOUGE_SPLITS,
                ..Refined::default()
            };
            plan.refine_from(
                &track,
                &axis,
                &a,
                &b,
                MAX_DEPTH,
                Some((None, None)),
                &mut out,
            )
            .unwrap();
            assert!(out.gouges.is_empty(), "check {thorough}: left out");
            let points: Vec<Node> = out.points.iter().map(|p| p.unwrap()).collect();
            assert!(points.len() > 1, "check {thorough}: kept whole");
            let mut from = a;
            for to in points {
                let deepest = deepest_into_square(&plan, &from, &to, 1.5);
                assert!(
                    deepest <= tolerance,
                    "check {thorough}: a move reaches {deepest:.4} mm into the edge"
                );
                from = to;
            }
            // The last move ends at `b` itself.
            assert_eq!(from.t.to_bits(), b.t.to_bits());
        }
    }

    /// What a plan's input borrows besides its surface and tool: a box of
    /// stock round the part, the example machine and the path's tags.
    pub(super) struct Fixture {
        stock: crate::AnalyticStock,
        machine: openchuck_types::machine::MachineProfile,
        tags: openchuck_types::ir::PathTags,
    }

    impl Fixture {
        pub(super) fn new(half: f64, x0: f64, x1: f64) -> Self {
            Self {
                stock: crate::AnalyticStock::Box(openchuck_types::geometry::Aabb {
                    min: Point3::new(x0, -half, -half),
                    max: Point3::new(x1, half, half),
                }),
                machine: openchuck_types::machine::MachineProfile::example_x_rotary(),
                tags: openchuck_types::ir::PathTags {
                    operation: "op".into(),
                    setup: "setup".into(),
                    tool: "tool".into(),
                },
            }
        }

        pub(super) fn input<'a>(
            &'a self,
            surface: &'a dyn crate::surface::SurfaceSource,
            tool: &'a RevolvedProfile,
        ) -> StrategyInput<'a> {
            StrategyInput {
                surface,
                stock: &self.stock,
                collision: &crate::AcceptAll,
                tool,
                rotary: crate::rotary::RotaryMapping::of_profile(&self.machine),
                clearance: self.machine.clearance,
                max_feeds: self.machine.max_feeds,
                tags: &self.tags,
                facing: None,
                keep_out: &[],
                shank: None,
            }
        }
    }

    /// A plan for a ball of radius `reach` with the Thorough gouge check off
    /// and a tolerance of 0.01 mm, its drive rays starting `outside` from
    /// the centres of `zones`, limited by `region` where given.
    pub(super) fn plan_of<'a>(
        input: &'a StrategyInput<'a>,
        zones: &'a [section::Zone],
        region: Option<&'a RegionConstraint<'a>>,
        cancel: &'a CancelToken,
        outside: f64,
    ) -> Plan<'a> {
        let tolerance = 0.01;
        Plan {
            input,
            region,
            constrained: region.is_some(),
            drop_profile: input.tool,
            convex: true,
            reach: input.tool.cutting_radius(),
            flat_bottom: false,
            leave: 0.0,
            tolerance,
            chord: CHORD_FACTOR * tolerance,
            allowed: tolerance,
            thorough: false,
            checks: &[],
            proof: None,
            cancel,
            outside,
            zones,
            sense: input.rotary.sense.sign(),
            body: None,
            contours: Vec::new(),
        }
    }

    /// The walls of a slot narrower than the tool are an area it cannot
    /// reach; the points of them the main passes finished all the same are
    /// not reported as left uncut (decision record 0773).
    #[test]
    fn req_op_20_req_op_12_an_unreached_place_the_main_passes_finished_is_not_reported() {
        // A bar 20 mm square with a slot 2 mm wide and 4 mm deep in its top.
        let section = [
            (-10.0, -10.0),
            (10.0, -10.0),
            (10.0, 10.0),
            (1.0, 10.0),
            (1.0, 6.0),
            (-1.0, 6.0),
            (-1.0, 10.0),
            (-10.0, 10.0),
        ];
        let mesh = openchuck_testkit::parts::prism(&section, 0.0, 20.0, 10);
        let surface = crate::MeshSurface::new(&mesh).unwrap();
        let ball = ball_of(1.5);
        let fixture = Fixture::new(12.0, 0.0, 20.0);
        let input = fixture.input(&surface, &ball);
        let cancel = CancelToken::new();
        let zones = [section::Zone {
            x0: 0.0,
            x1: 20.0,
            centres: None,
        }];
        let plan = plan_of(&input, &zones, None, &cancel, 30.0);
        let settings = hidden::Settings {
            stepover: 1.0,
            lead: 0.0,
            max_tilt: 0.0,
            max_lean: 90.0,
            x0: 0.0,
            x1: 20.0,
        };
        let areas = |finished: fn(Point3) -> bool| {
            plan.hidden(settings, &|_, points| {
                points.iter().map(|p| finished(*p)).collect()
            })
            .unreached
        };
        let all = areas(|_| false);
        assert!(all.iter().any(|u| u.x.1 > 19.0), "{all:?}");
        assert_eq!(areas(|_| true), Vec::new());
        // Finished past X 10: the areas end there.
        let half = areas(|p| p.x > 10.0);
        assert!(!half.is_empty());
        assert!(half.iter().all(|u| u.x.1 <= 10.5), "{half:?}");
    }

    /// A ball (an analytic sphere's mesh) of radius 8 about X 10, as fine
    /// as the drive's smoothing needs.
    fn sphere() -> TriangleMesh {
        let profile: Vec<(f64, f64)> = (0..=160)
            .map(|i| {
                let a = std::f64::consts::PI * f64::from(i) / 160.0;
                (10.0 - 8.0 * a.cos(), (8.0 * a.sin()).max(0.05))
            })
            .collect();
        openchuck_testkit::parts::revolve(&profile, 360)
    }

    /// Issue #1224. Where a zone's section centre moves along X (OP-26) and
    /// a round tip's contact is at another X than its drive ray (on the
    /// slope of a sphere), the contact's polar angle is taken about the
    /// centre at the contact's own X, the centre the smoothed normal's rays
    /// are cast from there, so the normal is read at the contact: within
    /// half a degree of the sphere's own. Taken about the centre at the
    /// ray's X, it was read beside the contact, up to 3.8 degrees off.
    #[test]
    fn req_op_06_req_op_26_a_round_tip_s_drive_normal_is_read_at_its_contact() {
        let surface = crate::MeshSurface::new(&sphere()).unwrap();
        let ball = ball_of(1.5);
        let fixture = Fixture::new(12.0, 0.0, 20.0);
        let input = fixture.input(&surface, &ball);
        let cancel = CancelToken::new();
        // The centre moves 0.5 mm in Y for each mm along X.
        let moving = [section::Zone {
            x0: 0.0,
            x1: 20.0,
            centres: Some(vec![(0.0, -5.0, 0.0), (20.0, 5.0, 0.0)]),
        }];
        let on_axis = [section::Zone {
            x0: 0.0,
            x1: 20.0,
            centres: None,
        }];
        for zones in [&moving, &on_axis] {
            let plan = plan_of(&input, zones, None, &cancel, 30.0);
            for x in [11.0, 12.0, 13.0, 14.0, 15.0, 16.0] {
                let track = Track {
                    x0: x,
                    x1: x,
                    th0: 90.0,
                    th1: 90.0,
                    seeds: 1,
                    samples: 1,
                    zone: 0,
                    contour: None,
                };
                let drive = plan.drive(&track, x, 90.0).unwrap();
                assert!(
                    (drive.point.x - x).abs() > 0.1,
                    "at X {x} the contact is at the ray's X"
                );
                let sphere = UnitVec3::new(drive.point - Point3::new(10.0, 0.0, 0.0)).unwrap();
                let off = drive.normal.get().dot(sphere.get()).clamp(-1.0, 1.0).acos();
                assert!(
                    off.to_degrees() < 0.5,
                    "at X {x}, contact {:?}: the normal is {:.3} degrees off",
                    drive.point,
                    off.to_degrees()
                );
            }
        }
    }

    /// Issue #1221. A ball on a drive ray that slips through a gap narrower
    /// than the ball, between two discs with no core, meets nothing; the
    /// drive drops the ball along the ray's line and it rests on a rim, and
    /// the probe that adaptive spacing measures the excess with places it
    /// there too, rather than finding nothing. It makes no more geometry
    /// queries than its stated most, on a miss and on a hit.
    #[test]
    fn req_op_05_adaptive_spacing_measures_a_round_tip_where_its_ray_misses() {
        let left = openchuck_testkit::parts::revolve(&[(0.0, 8.0), (5.0, 8.0)], 180);
        let right = openchuck_testkit::parts::revolve(&[(5.6, 8.0), (10.0, 8.0)], 180);
        let mesh = openchuck_testkit::parts::join(&[left, right]);
        let surface = crate::MeshSurface::new(&mesh).unwrap();
        let ball = ball_of(1.5);
        let fixture = Fixture::new(12.0, 0.0, 10.0);
        // The plan looks through a counter, as adaptive spacing's does.
        let counter = Counting::new(&surface);
        let input = StrategyInput {
            surface: &counter,
            ..fixture.input(&surface, &ball)
        };
        let zones = [section::Zone {
            x0: 0.0,
            x1: 10.0,
            centres: None,
        }];
        let cancel = CancelToken::new();
        let plan = plan_of(&input, &zones, None, &cancel, 20.0);
        let track = Track {
            x0: 5.3,
            x1: 5.3,
            th0: 90.0,
            th1: 90.0,
            seeds: 1,
            samples: 1,
            zone: 0,
            contour: None,
        };
        assert!(plan.ray(0, 5.3, 90.0).is_none(), "the ray meets the part");
        let drive = plan.drive(&track, 5.3, 90.0).unwrap();
        let family = Stations {
            plan,
            counters: std::slice::from_ref(&counter),
            max_tilt: 10.0,
            seed: 1.0,
            radius: 8.0,
            findings: std::sync::Mutex::new(Findings::default()),
            pose_step: 1.0,
            window: 3.0,
            station: 0.5,
            margin: 1.5,
        };
        // At A 0 the drive's polar angle is 90 degrees, its ray down Z.
        let before = family.queries();
        let (contact, leave) = family.probe(5.3, Degrees(0.0)).unwrap();
        assert!(leave.abs() < 1e-12, "{leave}");
        let on_rim = (contact.x - 5.0).abs() < 1e-6 || (contact.x - 5.6).abs() < 1e-6;
        assert!(
            on_rim && (contact.y.hypot(contact.z) - 8.0).abs() < 1e-6,
            "{contact:?}"
        );
        assert!(
            contact.distance(drive.point) < 1e-6,
            "{contact:?} {drive:?}"
        );
        assert_eq!(family.queries() - before, family.probe_cost());
        // Where the ray meets the part, as before: on the disc under it.
        let before = family.queries();
        let (contact, _) = family.probe(2.0, Degrees(0.0)).unwrap();
        assert!((contact.z - 8.0).abs() < 1e-6, "{contact:?}");
        assert!(family.queries() - before <= family.probe_cost());
        // A flat end has no drive where the ray misses, and no probe.
        let flat = flat_3mm();
        let input = StrategyInput {
            tool: &flat,
            ..input
        };
        let family = Stations {
            plan: plan_of(&input, &zones, None, &cancel, 20.0),
            ..family
        };
        assert_eq!(family.probe(5.3, Degrees(0.0)), None);
    }

    /// The square bar of issue #1213 as the selected region, less a strip
    /// across its edge at Y 5, Z 5 from X 5.9 to 6.1.
    fn bar_less_a_strip() -> TriangleMesh {
        let square = [(-5.0, -5.0), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)];
        openchuck_testkit::parts::join(&[
            openchuck_testkit::parts::prism(&square, 0.0, 5.9, 12),
            openchuck_testkit::parts::prism(&square, 6.1, 12.0, 12),
        ])
    }

    /// Issue #1222. Round the edge of the square bar, from X 5.8 at 41
    /// degrees to X 6.2 at 49 (the tip travels less than the tool's
    /// radius, so the move is not broken for its length), the straight
    /// move cuts into the edge, and
    /// after the last halving the move goes through the tool raised at its
    /// middle, or dropped there where its middle has no tool (issue #1213).
    /// That tool rests on the edge at X 6, where the region is not
    /// selected: it is not made a cut point. The move cuts in past the
    /// tolerance, so it is not kept unraised either: the pass breaks
    /// there, with the Thorough gouge check off (where such a move was
    /// refused) and on.
    #[test]
    fn req_op_12_a_raised_tool_where_the_region_is_not_selected_is_not_a_cut_point() {
        let square = [(-5.0, -5.0), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)];
        let surface =
            crate::MeshSurface::new(&openchuck_testkit::parts::prism(&square, 0.0, 12.0, 24))
                .unwrap();
        let selected = crate::MeshSurface::new(&bar_less_a_strip()).unwrap();
        let region = RegionConstraint {
            region: Some(&selected),
            ..RegionConstraint::default()
        };
        let ball = ball_of(1.5);
        let fixture = Fixture::new(9.0, -1.0, 13.0);
        let input = fixture.input(&surface, &ball);
        let tolerance = 0.01;
        let zones = crate::section::zones(&surface, 0.0, 12.0, 8.0, tolerance);
        let checks = checks_for(&ball, tolerance);
        let cancel = CancelToken::new();
        let track = Track {
            x0: 5.8,
            x1: 6.2,
            th0: 41.0,
            th1: 49.0,
            seeds: 2,
            samples: 48,
            zone: 0,
            contour: None,
        };
        let whole = plan_of(&input, &zones, None, &cancel, 9.0);
        let axis = whole.axis_plan(&track, 0.0, 10.0, &mut Findings::default());
        let mid = whole.node(&track, &axis, 0.5).unwrap();
        for thorough in [false, true] {
            let plan = Plan {
                thorough,
                checks: if thorough { &checks } else { &[] },
                ..plan_of(&input, &zones, Some(&region), &cancel, 9.0)
            };
            let a = plan.node(&track, &axis, 0.0).unwrap();
            let b = plan.node(&track, &axis, 1.0).unwrap();
            assert!(deepest_into_square(&plan, &a, &b, 1.5) > 0.05);
            // Its middle as the last halving gives it, or none (issue #1213).
            for middle in [Some((Some(mid), None)), Some((None, None))] {
                let mut out = Refined {
                    gouge_splits: GOUGE_SPLITS,
                    ..Refined::default()
                };
                plan.refine_from(&track, &axis, &a, &b, MAX_DEPTH, middle, &mut out)
                    .unwrap();
                let mut from = Some(a);
                for to in &out.points {
                    if let Some(to) = to {
                        let line = ToolLine {
                            origin: to.contact.tip,
                            axis: input.rotary.tool_axis(to.a),
                        };
                        assert!(
                            region.allows(to.contact.contact, to.contact.tip, &ball, &line),
                            "check {thorough}: a cut point rests at {:?}",
                            to.contact.contact
                        );
                        if let Some(from) = from {
                            let deepest = deepest_into_square(&plan, &from, to, 1.5);
                            assert!(
                                deepest <= tolerance,
                                "check {thorough}: a move reaches {deepest:.4} mm into the edge"
                            );
                        }
                    }
                    from = *to;
                }
                assert_eq!(from.map(|n| n.t.to_bits()), Some(b.t.to_bits()));
            }
        }
    }

    /// Issue #1222, a move that jumps. Along the face Y 5 of the square
    /// bar, from X 4 to X 8 at 30 degrees, the tip travels 4 mm, further
    /// than the tool's reach, and the straight move's middle rests on the
    /// face within the tolerance, at X 6, where the region is not selected.
    /// After the last halving such a move is kept only through the raised
    /// tool; the region forbids it, and a move that jumps is read at its
    /// middle alone, so it is not fed across: the pass breaks there, with
    /// the Thorough gouge check off. Before, it was kept as one cut.
    #[test]
    fn req_op_12_a_move_that_jumps_past_a_forbidden_raise_breaks_the_pass() {
        let square = [(-5.0, -5.0), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)];
        let surface =
            crate::MeshSurface::new(&openchuck_testkit::parts::prism(&square, 0.0, 12.0, 24))
                .unwrap();
        let selected = crate::MeshSurface::new(&bar_less_a_strip()).unwrap();
        let region = RegionConstraint {
            region: Some(&selected),
            ..RegionConstraint::default()
        };
        let ball = ball_of(1.5);
        let fixture = Fixture::new(9.0, -1.0, 13.0);
        let input = fixture.input(&surface, &ball);
        let zones = crate::section::zones(&surface, 0.0, 12.0, 8.0, 0.01);
        let cancel = CancelToken::new();
        let track = Track {
            x0: 4.0,
            x1: 8.0,
            th0: 30.0,
            th1: 30.0,
            seeds: 2,
            samples: 48,
            zone: 0,
            contour: None,
        };
        let whole = plan_of(&input, &zones, None, &cancel, 9.0);
        let axis = whole.axis_plan(&track, 0.0, 10.0, &mut Findings::default());
        let mid = whole.node(&track, &axis, 0.5).unwrap();
        let plan = plan_of(&input, &zones, Some(&region), &cancel, 9.0);
        let a = plan.node(&track, &axis, 0.0).unwrap();
        let b = plan.node(&track, &axis, 1.0).unwrap();
        assert!(plan.travel(&a, &b) > plan.reach);
        assert!(!plan.wall_move(&a, &b));
        let mut out = Refined {
            gouge_splits: GOUGE_SPLITS,
            ..Refined::default()
        };
        plan.refine_from(
            &track,
            &axis,
            &a,
            &b,
            MAX_DEPTH,
            Some((Some(mid), None)),
            &mut out,
        )
        .unwrap();
        assert!(
            out.points.first().is_some_and(Option::is_none),
            "the move was kept: {:?}",
            out.points
                .iter()
                .map(|p| p.map(|n| n.contact.contact))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            out.points.last().copied().flatten().map(|n| n.t.to_bits()),
            Some(b.t.to_bits())
        );
    }
}

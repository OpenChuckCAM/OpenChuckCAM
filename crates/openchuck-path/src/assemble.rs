// SPDX-License-Identifier: AGPL-3.0-or-later
//! The shared services that turn a strategy's passes into IR (architecture
//! section 5.2; decision record 0018 items 4, 5, 8 and 9).
//!
//! 1. **A-axis management (OP-15).** Within a pass A is made continuous: each
//!    angle is the equivalent nearest the one before, so no step turns more
//!    than half a turn. Each pass is then moved by whole turns so that it
//!    starts as near the end of the previous pass as the machine's A range
//!    allows; a pass that spans more than the range is refused, naming it,
//!    since the axis cannot unwind in the middle of a cut. Passes start at
//!    the nearest equivalent, so links take the shorter way round. At the
//!    end of the group A retains its accumulated position after safe retract.
//!    [`crate::program`] connects operations without a canonical return
//!    (decision 0241); controller counter resets are not physical moves.
//! 2. **Linking (OP-14).** In coordinates fixed to the machine with the
//!    rotary axis through the origin, every link moves in the plane at the
//!    retract height above the axis: the safe cylinder's radius, or the safe
//!    Z (SET-06). Every point of that plane is at least that far from the
//!    axis, so a link at any A and any position across the axis stays
//!    outside the safe cylinder, and so outside stock the cylinder encloses;
//!    the group is refused when the stock reaches beyond the retract height.
//!    Retracts and descents run along the tool axis. A retract first leaves
//!    the cut at the plunge feed until the tip is the approach distance above
//!    the stock on its line, then rapids. A descent is a rapid
//!    that stops the approach distance above where the stock begins on its
//!    line (or above the first cut point, whichever is higher), then the
//!    pass's entry: a plunge at the plunge feed, or a lead arc, ramp or
//!    helix (the `entry` module; decision record 0026). Every move is put to
//!    the [`CollisionOracle`].
//! 3. **Feed and duration (OP-13).** For a cutting move the contact feed `f`
//!    (mm/min) applies to the cutter contact point, which moves from `c0` to
//!    `c1`, so the move takes `t = 60 |c1 - c0| / f` seconds and its contact
//!    length is `|c1 - c0|`. The post derives the machine feed from the move
//!    and `t` (a compensated feed per minute, or inverse time). No move may be
//!    shorter than the slowest axis allows at the machine's feed limits; where
//!    that lengthens a cutting move, the contact feed there is lower than
//!    programmed and an information [`Notice`] says so. Moves without a contact
//!    (rapids, plunges, retracts) use the tool tip for the length.

mod beside;
mod cut_so_far;
pub(crate) use beside::Allowance;
mod entry;
pub(crate) use entry::InTheCut;
mod pass_shape;
mod path_ramp;
mod ring_ramp;
mod walls;

use openchuck_types::geometry::Point3;
use openchuck_types::ir::{MoveKind, Segment, ToolPose, ToolpathGroup};
use openchuck_types::job::JobContext;
use openchuck_types::units::{Degrees, FeedRate, Millimetres, Seconds};

use crate::error::{PathError, Result};
use crate::notice::{Notice, topic};
use crate::params::{CommonParameters, EntryParameters, Retract};
use crate::rotary::{AxisPosition, RotaryMapping, fit_range, unwrap_continuous};
use crate::stock::{CollisionOracle, StockModel};
use crate::strategy::{CutPoint, Pass, PassStock, StrategyInput};
use crate::surface::SurfaceSource;
use openchuck_types::machine::{MaxFeeds, RotaryInFeed};

/// An area of the part a strategy leaves uncut (OP-20; decision record
/// 0368): one it could not reach with the tool, or, for
/// [`UnreachedReason::TooShort`], one it could reach but leaves out on
/// purpose (decision 0686). A warning says so.
#[derive(Debug, Clone, PartialEq)]
pub struct Unreached {
    /// The X range it spans, `(low, high)`, in millimetres.
    pub x: (f64, f64),
    /// The A range at which its surface faces the tool, `(low, high)`, in
    /// degrees; a range of 360 or more goes all round.
    pub a: (f64, f64),
    /// Its area, in square millimetres.
    pub area: f64,
    /// Why it is left uncut.
    pub reason: UnreachedReason,
    /// The points of the part's surface in it that are left uncut (for
    /// [`UnreachedReason::TooShort`], the contacts of the cut left out),
    /// as the strategy sampled them, in its order: so a viewer marks those
    /// surfaces and not the reached ones in the same X and A range (issue
    /// #416, decision record 0515). At most [`MAX_UNREACHED_POINTS`], taken
    /// evenly through the area's samples when it has more.
    pub points: Vec<Point3>,
}

/// The most surface points an [`Unreached`] area carries (decision record
/// 0515): enough to find every triangle of the area on a fine mesh, few
/// enough that a large area costs little memory.
pub const MAX_UNREACHED_POINTS: usize = 4096;

/// Why a tool cannot reach an area of the part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnreachedReason {
    /// The part is in the way in every direction the tool's axis can take
    /// across the rotary axis: the tool would have to lean along it.
    Blocked,
    /// A direction is clear, but the tool is too wide for the gap, or its
    /// flutes too short or its shank too wide for the depth.
    TooNarrow,
    /// The tool reaches it only leaning further from the surface normal
    /// than the operation allows.
    NeedsLean {
        /// The least lean that reaches it, in degrees.
        degrees: f64,
    },
    /// The tool could reach it only by coming over the gripped length of
    /// the stock, which every tool keeps clear of by its radius (SET-09;
    /// decision records 0161 and 0505).
    NearHeldRegion,
    /// The tool reaches it, but only in a cut (from one lift to the next)
    /// shorter than the operation's Shortest cut, so that cut is left out
    /// (face-flow finishing; issue #854).
    TooShort {
        /// The length of the cut left out, in millimetres.
        length: f64,
    },
    /// The tool reaches it, but following the surface there would gouge
    /// (overcut) the finished surface by more than the tolerance, so the
    /// pass breaks round it and it is left uncut (simultaneous finishing;
    /// decision record 0729, Q4).
    WouldGouge {
        /// About how far the move left out would have cut into the
        /// finished surface, in millimetres.
        depth: f64,
        /// The operation's tolerance, in millimetres.
        tolerance: f64,
        /// Whether a point of the surface was found that deep. When not,
        /// the check could not show the move stays within the tolerance,
        /// but found no cut deeper than it either, and `depth` is the
        /// tolerance (the project owner's wording of 27 Nov 2026).
        found: bool,
        /// Whether the tool's profile is not convex and was checked as its
        /// convex hull, its hollow counted as solid (the project owner's
        /// answer of 27 Nov 2026, "Concave Q1 B"): the real tool may clear
        /// the area.
        hull: bool,
    },
    /// The tool reaches it, but the part there is a wall thinner than the
    /// move check's layer: the tool beside it lies within the layer of its
    /// far side, so no move there can be proven not to cut it, and the
    /// moves are left out (simultaneous finishing; decision record
    /// 0729, Terms: *Thin wall*, the owner's instruction). A wall
    /// this thin is unlikely to survive milling.
    ThinWall {
        /// About how thick the wall is, in millimetres: the thinnest found.
        thickness: f64,
        /// The move check's layer, in millimetres: 1.25 times the
        /// operation's tolerance.
        layer: f64,
        /// The exact face the wall's far side is on, by its number, on a
        /// part with exact faces; `None` on a mesh.
        face: Option<u32>,
    },
    /// The tool reaches it only with its tip below the operation's Lowest
    /// tip Z, so it was lifted to that height and the material is left
    /// (any strategy; OP-30, decision record 0772).
    BelowLowestTip {
        /// The largest lift in the area, in millimetres: no more material
        /// than this is left along the tool axis.
        lift: f64,
    },
}

/// A place where a strategy broke a pass because the tool's shank, wider
/// than its cutting part, would meet the part there (OP-12, OP-20; decision
/// record 0368): the pass is linked round it, and a warning says so.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShankBreak {
    /// Its X, in millimetres.
    pub x: f64,
    /// A there, in degrees.
    pub a: f64,
}

/// A toolpath group with notes about it.
#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedPath {
    /// The moves.
    pub group: ToolpathGroup,
    /// What the user should know about the path: its warnings first, then
    /// its information, each with its own level (decision record 0536 item
    /// 6.1). A warning is said once; a host that shows every notice shows
    /// it among them.
    pub notices: Vec<Notice>,
    /// The areas the strategy could not reach, as it gave them (OP-20;
    /// decision record 0368).
    pub unreached: Vec<Unreached>,
    /// The places the strategy broke a pass for the tool's shank, as it gave
    /// them (decision record 0368).
    pub shank_breaks: Vec<ShankBreak>,
    /// The passes, in order and each once, that a Ramp or Lead entry enters
    /// by a straight plunge where the tool may cut on its way down: a pass
    /// of a single point, a ring with its tip on the rotary axis, a face nub
    /// (decision 0543 D7 and section 4, points 2 and 3; decision 0544 item
    /// 7), a back-and-forth ramp over a stretch shorter than the tool
    /// radius, where the tool's centre may go down into stock its edge has
    /// not cut (decision 0543 D3 as amended for issue #687, accepted), and a
    /// lead whose descent to its arc's start goes down through stock
    /// standing above it (decision 0544, 9 Nov 2026). A host that
    /// knows the tool cannot cut straight down refuses such a path. The
    /// descent through air at the approach distance that every entry makes,
    /// and a ramp's descent where there is nothing to descend into, are not
    /// listed; nor is Plunge entry, which the host checks on the entry
    /// itself.
    pub straight_plunges: Vec<usize>,
}

const EPS: f64 = 1e-9;

impl GeneratedPath {
    /// Its warnings, in order: the notices a host lists in Messages
    /// (decision record 0536 section 5).
    pub fn warnings(&self) -> Vec<&Notice> {
        self.notices.iter().filter(|n| n.is_warning()).collect()
    }
}

/// How much longer, in millimetres, positions written to three decimals can
/// make a move: half a unit in each of two end points on three axes.
const WRITTEN_ALLOWANCE: f64 = 0.002;

/// The last written decimal of a position, in millimetres: two positions
/// closer than this may be written the same.
const WRITTEN_UNIT: f64 = 0.001;

struct Builder<'a> {
    rotary: RotaryMapping,
    /// The tool's cutting radius, for probing under a link.
    tool_radius: f64,
    /// The tool's profile, for the cutter-surface check of a finishing pass.
    profile: &'a openchuck_types::tool::profile::RevolvedProfile,
    max_feeds: MaxFeeds,
    collision: &'a dyn CollisionOracle,
    pose: ToolPose,
    contact: Point3,
    segments: Vec<Segment>,
    notes: Vec<Notice>,
    /// Entries that rose above the link's end before moving to their start
    /// (issue #642; decision 0544 item 6).
    raised_entries: usize,
    /// Passes whose ramp followed a drop of the pass steeper than the ramp
    /// angle just before its first point (decision 0543 D4).
    steep_ramps: Vec<usize>,
    /// Passes plunged under a ramp where no ramp fits, with why and the
    /// depth of the plunge (decision 0543 D7; decision
    /// 0695, Q4).
    fallback_plunges: Vec<(usize, PlungeReason, f64)>,
    /// The load figures of each ramp (decision 0695, Q3
    /// point 4).
    ramp_loads: Vec<RampLoad>,
    /// Ring and spiral ramps made steeper near the axis, with the angle
    /// used (decision 0543 section 4, point 3).
    steepened_ramps: Vec<(usize, f64)>,
    /// Face nubs plunged: the stretch along X and the plunges (decision
    /// 0543 section 4, point 3).
    nubs: Vec<(f64, f64, usize)>,
    /// Ramps that went back and forth over a short stretch, reversing A,
    /// with the reversals (decision 0543 D3).
    reversed_ramps: Vec<(usize, usize)>,
    /// Passes on the rotary axis descended while A turns, with the turns
    /// (decision 0543 section 4, point 2).
    on_axis_ramps: Vec<(usize, f64)>,
    /// Passes entered by a straight plunge into the stock (see
    /// [`GeneratedPath::straight_plunges`]).
    straight_plunges: Vec<usize>,
}

impl<'a> Builder<'a> {
    /// A path with no moves yet, the tool at `start`.
    fn new(input: &StrategyInput<'a>, start: ToolPose) -> Self {
        Self {
            rotary: input.rotary,
            tool_radius: input.tool.cutting_radius(),
            profile: input.tool,
            max_feeds: input.max_feeds,
            collision: input.collision,
            pose: start,
            contact: start.tip,
            segments: Vec::new(),
            notes: Vec::new(),
            raised_entries: 0,
            steep_ramps: Vec::new(),
            fallback_plunges: Vec::new(),
            ramp_loads: Vec::new(),
            steepened_ramps: Vec::new(),
            nubs: Vec::new(),
            reversed_ramps: Vec::new(),
            on_axis_ramps: Vec::new(),
            straight_plunges: Vec::new(),
        }
    }
}

impl Builder<'_> {
    fn pose(&self, tip: Point3, a: Degrees) -> ToolPose {
        ToolPose {
            tip,
            axis: self.rotary.tool_axis(a),
            a,
        }
    }

    fn at(&self) -> AxisPosition {
        self.rotary.to_axis(self.pose.tip, self.pose.a)
    }

    /// Adds a move to `end`. `contact` is the cutter contact at the end of a
    /// cutting move; other moves measure the tip.
    fn push(
        &mut self,
        kind: MoveKind,
        end: ToolPose,
        contact: Option<Point3>,
        feed: Option<FeedRate>,
    ) -> Result<()> {
        let from = self.at();
        let to = self.rotary.to_axis(end.tip, end.a);
        let da = (end.a.0 - self.pose.a.0).abs();
        let moves = (to.along - from.along).abs() > EPS
            || (to.across - from.across).abs() > EPS
            || (to.height - from.height).abs() > EPS
            || da > EPS;
        if !moves {
            if let Some(c) = contact {
                self.contact = c;
            }
            return Ok(());
        }
        if !self.collision.allows(&self.pose, &end, kind) {
            return Err(PathError::refused(
                crate::topic::LINKS,
                format!(
                    "move {} ({kind:?}) collides, and no way round it is known",
                    self.segments.len()
                ),
            ));
        }
        let limits = &self.max_feeds;
        let (linear, z, rotary) = if kind.is_fed() {
            (limits.linear.0, limits.z.0, limits.rotary.0)
        } else {
            (
                limits.rapid_linear.0,
                limits.rapid_z.0,
                limits.rapid_rotary.0,
            )
        };
        // The F word is the speed along the straight line of the linear axes, so
        // that line, not just each axis, must stay within the limit the
        // checker applies: the linear limit if X or Y moves, otherwise Z's. The
        // post works the feed out from positions rounded to the written
        // decimals, which can lengthen a short move by a few thousandths of a
        // millimetre, so fed moves are timed for that much more (decision
        // record 0034, as built).
        let (dx, dy, dz) = (
            (to.along - from.along).abs(),
            (to.across - from.across).abs(),
            (to.height - from.height).abs(),
        );
        // The post writes A to three decimals and works XYZ out at that A,
        // which can move each end point by up to its distance from the
        // rotary axis times half a unit of A (issue #929; decision record
        // 0692). Fed moves are timed for that too.
        let a_shift = if kind.is_fed() {
            written_a_shift(from.across.hypot(from.height), to.across.hypot(to.height))
        } else {
            0.0
        };
        let allowance = if kind.is_fed() {
            WRITTEN_ALLOWANCE + a_shift
        } else {
            0.0
        };
        let line = (dx * dx + dy * dy + dz * dz).sqrt();
        // A controller that counts A's travel round the part in the feed word
        // holds that length, not just the line, to the line's limit (decision
        // record 0076).
        // A fed turn of A with the tip fixed is written with a change of X, Y
        // or Z only where writing A moves an end, that is where an end's A is
        // not on a written unit; a controller that counts A then counts its
        // travel with that change, so such a turn is timed for it too
        // (decision record 0692, amendment 2). A turn between angles on a
        // written unit is written with no change of XYZ and keeps A's own
        // limit (decision record 0076 item 2).
        let counted = if kind.is_fed()
            && (line > EPS || (da > EPS && a_off_written_unit(self.pose.a.0, end.a.0)))
        {
            (line + allowance).max(rotary_in_feed(
                limits.rotary_in_feed,
                da,
                to.across.hypot(to.height),
            ))
        } else {
            line + allowance
        };
        // A move that changes X or Y by less than a written unit, widened by
        // the shift from writing A, may be written with or without that
        // change, so it is checked against either limit: it is timed for
        // the lower (decision records 0050 and 0692). A fed move may be
        // written with a change of X or Y even where it has none: when A is
        // written its two ends are turned by different amounts, or by the
        // same angle about different points (decision record 0692,
        // amendment 1).
        let written_band = WRITTEN_UNIT + a_shift;
        let line_limit = if dx >= written_band || dy >= written_band {
            linear
        } else if dx > EPS || dy > EPS || kind.is_fed() {
            linear.min(z)
        } else {
            z
        };
        // A fed turn of A is timed for A as written, as the line is: the
        // post works the F word out from A to three decimals, which can turn
        // 0.001 degree further (decision records 0076 and 0647).
        let written_da = if kind.is_fed() && da > EPS {
            da + WRITTEN_A_ALLOWANCE
        } else {
            da
        };
        // Each axis's own change is timed as written, as the line is: both
        // ends written to three decimals, and moved by the shift from writing
        // A, can lengthen it by up to a written unit and that shift (issue
        // #940; decision record 0692, amendment 3).
        let written_axis = |d: f64| {
            if kind.is_fed() && d > EPS {
                d + WRITTEN_UNIT + a_shift
            } else {
                d
            }
        };
        let axis_time = 60.0
            * [
                written_axis(dx) / linear,
                written_axis(dy) / linear,
                written_axis(dz) / z,
                written_da / rotary,
                // A fed turn of A with the tip fixed may still be written
                // with a change of X or Y, its ends turned by different
                // amounts when A is written: the written line is timed too.
                if line > EPS || (kind.is_fed() && da > EPS) {
                    counted / line_limit
                } else {
                    0.0
                },
            ]
            .into_iter()
            .fold(0.0, f64::max);
        let (length, end_reference) = match contact {
            Some(c) => (c.distance(self.contact), c),
            None => (end.tip.distance(self.pose.tip), end.tip),
        };
        let duration = match feed {
            Some(f) => {
                let at_feed = 60.0 * length / f.0;
                if kind == MoveKind::Cutting && axis_time > at_feed * (1.0 + 1e-6) {
                    let contact_feed = 60.0 * length / axis_time;
                    // A turn of A with the contact point at the rotary axis
                    // barely moves it: the feed there rounds to zero and says
                    // nothing, so the note says what the move is (issue
                    // #600). It is not a feed-limit note to summarise.
                    let (topic, text) = if contact_feed < 0.05 {
                        (
                            topic::ROTARY_AXIS,
                            format!(
                                "A turns with the contact point at the rotary axis during this \
                             move, so the contact point barely moves and the rotary axis's speed \
                             limit sets the time taken ({axis_time:.3} s); the feed set is \
                             {:.1} mm/min",
                                f.0
                            ),
                        )
                    } else {
                        (
                            topic::FEED_LIMIT,
                            format!(
                                "the machine's feed limits slow this move: the contact feed is \
                             {contact_feed:.1} mm/min, not {:.1}",
                                f.0
                            ),
                        )
                    };
                    self.notes.push(
                        Notice::information(text)
                            .about(topic)
                            .at_segment(self.segments.len()),
                    );
                }
                at_feed.max(axis_time)
            }
            None => axis_time,
        };
        let segment = Segment {
            kind,
            end,
            contact_feed: feed,
            duration: Seconds(duration),
            contact_length: Millimetres(length),
        };
        segment.validate(&format!("segments[{}]", self.segments.len()))?;
        self.segments.push(segment);
        self.pose = end;
        self.contact = end_reference;
        Ok(())
    }

    /// Moves along the tool axis to `height` above the rotary axis, if below it.
    fn retract(&mut self, height: f64) -> Result<()> {
        let at = self.at();
        if at.height >= height - EPS {
            return Ok(());
        }
        let tip = self
            .rotary
            .to_model(AxisPosition { height, ..at }, self.pose.a);
        let end = self.pose(tip, self.pose.a);
        self.push(MoveKind::Rapid, end, None, None)
    }
}

/// How much a change of A can grow when written to three decimals: half a
/// unit at each end.
const WRITTEN_A_ALLOWANCE: f64 = 0.001;

/// How much the end point's distance from the rotary axis can grow when its
/// two coordinates across the axis are written to three decimals.
const WRITTEN_RADIUS_ALLOWANCE: f64 = 0.001;

/// Whether writing A to three decimals moves either end of a turn: an A
/// already on a written unit is written as it is, so the post works XYZ out
/// at the exact angle and a fixed tip stays written where it is.
fn a_off_written_unit(a0: f64, a1: f64) -> bool {
    let off = |a: f64| ((a * 1000.0).round() / 1000.0 - a).abs() > 1e-9;
    off(a0) || off(a1)
}

/// Half a written unit of A (0.0005 degree), in radians.
const WRITTEN_A_HALF_UNIT_RADIANS: f64 = 0.0005 * std::f64::consts::PI / 180.0;

/// How far, in millimetres, the post's rounding of A can move the two ends
/// of a move between them: the post writes A to three decimals and works XYZ
/// out at that A (issue #780), which moves each end point by up to its
/// distance from the rotary axis times half a unit of A (issue #929;
/// decision record 0692). `from_radius` and `to_radius` are the ends'
/// distances from the rotary axis.
fn written_a_shift(from_radius: f64, to_radius: f64) -> f64 {
    (from_radius + to_radius + 2.0 * WRITTEN_RADIUS_ALLOWANCE) * WRITTEN_A_HALF_UNIT_RADIANS
}

/// The length, in millimetres, that a controller counts for a change of A of
/// `da` degrees ending `radius` from the rotary axis, with the written
/// rounding allowed for; 0 where A is not counted with the line (decision
/// record 0076). The Makera Z1 counts `da * (2 pi r + 30) / 360`, with `r` at
/// least 1 mm (decision record 0007).
fn rotary_in_feed(rule: RotaryInFeed, da: f64, radius: f64) -> f64 {
    match rule {
        RotaryInFeed::Makera if da > EPS => {
            let r = (radius + WRITTEN_RADIUS_ALLOWANCE).max(1.0);
            (da + WRITTEN_A_ALLOWANCE) * (std::f64::consts::TAU * r + 30.0) / 360.0
        }
        _ => 0.0,
    }
}

fn check_point(p: &CutPoint, pass: usize, point: usize) -> Result<()> {
    let ok = p.tip.is_finite() && p.contact.is_finite() && p.a.0.is_finite();
    if ok {
        Ok(())
    } else {
        Err(PathError::refused(
            crate::topic::TOOLPATH,
            format!(
                "pass {} point {} is not a finite position",
                pass + 1,
                point + 1
            ),
        ))
    }
}

/// The points of `pass`, placed as `points`, that assembly keeps. The
/// micro-moves path fitting leaves at a wall become one move (decision
/// record 0050). A pass with rapid points (a drilled hole) is left as it
/// is: its rapids index its points, and its pecks run along the tool axis on
/// purpose. A pass with plunge-fed points (an End facing side entry,
/// decision record 0547) is left as it is too: those indices name its
/// points. So is a pass the Thorough gouge check proved move by move, or a
/// Limit tool load layer tested move by move with it off: a merged move
/// would be one it did not test (decision records 0729 and 0767, the
/// review of 2 Dec 2026 on `c7fa6a09`).
fn points_kept(
    rotary: &RotaryMapping,
    pass: &Pass,
    points: Vec<CutPoint>,
    tolerance: f64,
    chord: f64,
) -> Vec<CutPoint> {
    if pass.rapids.is_empty() && pass.plunge_fed.is_empty() && !pass.proven {
        walls::merge_at_walls(rotary, &points, tolerance, chord)
    } else {
        points
    }
}

/// Places A, links the passes and times every move (see the module
/// documentation).
pub fn assemble(
    passes: &[Pass],
    input: &StrategyInput<'_>,
    common: &CommonParameters,
    context: &JobContext<'_>,
) -> Result<GeneratedPath> {
    assemble_with_entry(passes, input, common, &EntryParameters::PLUNGE, context)
}

/// [`assemble`] with the entry and exit moves of `entry` (decision record
/// 0026) in place of a plain plunge.
pub fn assemble_with_entry(
    passes: &[Pass],
    input: &StrategyInput<'_>,
    common: &CommonParameters,
    entry: &EntryParameters,
    context: &JobContext<'_>,
) -> Result<GeneratedPath> {
    assemble_limited(passes, input, common, entry, None, None, context)
}

/// [`assemble_with_entry`], with every cutting move inside a pass that goes
/// down along the tool axis slowed, where needed, so its tip goes down no
/// faster than `descent_limit` (the plunge feed; decision record 0548).
/// `beside` is the faces a lead or helix is checked against as well as the
/// finished surface, with their allowance: swarf's faces next to the face set
/// ([`RegionConstraint::neighbours`](crate::RegionConstraint::neighbours),
/// decision record 0682), or every other strategy's faces outside the
/// selection ([`RegionConstraint::outside`](crate::RegionConstraint::outside),
/// decision record 0701).
#[allow(clippy::too_many_arguments)]
pub(crate) fn assemble_limited(
    passes: &[Pass],
    input: &StrategyInput<'_>,
    common: &CommonParameters,
    entry: &EntryParameters,
    descent_limit: Option<FeedRate>,
    beside: Option<(&dyn SurfaceSource, beside::Allowance)>,
    context: &JobContext<'_>,
) -> Result<GeneratedPath> {
    let rotary = input.rotary;
    let link_height = match common.retract {
        Retract::Clearance => input.clearance.radius.0,
        Retract::SafeZ => input.clearance.safe_z.0,
    };
    let safe_height = input.clearance.safe_z.0.max(link_height);
    if let Some(r) = input.stock.max_radius()
        && r > link_height + EPS
    {
        return Err(PathError::refused(
            crate::topic::LINKS,
            format!(
                "the stock reaches {r:.3} mm from the rotary axis, beyond the retract height of \
             {link_height:.3} mm, so links could cross it. Enlarge the setup's clearance"
            ),
        ));
    }

    let tolerance = common.tolerance.get().0;
    let chord = crate::wrap_fit::CHORD_FACTOR * tolerance;

    // A-axis management: continuous within a pass, fitted by whole turns.
    let mut placed: Vec<Vec<CutPoint>> = Vec::new();
    let mut stocks: Vec<Option<PassStock>> = Vec::new();
    let mut rapids: Vec<Vec<usize>> = Vec::new();
    let mut plunge_fed: Vec<Vec<usize>> = Vec::new();
    let mut helical_starts = Vec::new();
    let mut low_links = Vec::new();
    let mut turns_above = Vec::new();
    let mut previous = Degrees(0.0);
    for (i, pass) in passes.iter().enumerate() {
        if pass.points.is_empty() {
            continue;
        }
        for (j, p) in pass.points.iter().enumerate() {
            check_point(p, i, j)?;
        }
        let angles: Vec<Degrees> = pass.points.iter().map(|p| p.a).collect();
        let unwrapped = unwrap_continuous(&angles, previous);
        let shift = fit_range(
            &unwrapped,
            rotary.range,
            previous,
            &format!("pass {}", i + 1),
        )?;
        let points: Vec<CutPoint> = pass
            .points
            .iter()
            .zip(&unwrapped)
            .map(|(p, a)| CutPoint {
                a: Degrees(a.0 + shift),
                ..*p
            })
            .collect();
        let points = points_kept(&rotary, pass, points, tolerance, chord);
        if let Some(last) = points.last() {
            previous = last.a;
        }
        placed.push(points);
        stocks.push(pass.stock.clone());
        rapids.push(pass.rapids.clone());
        plunge_fed.push(pass.plunge_fed.clone());
        helical_starts.push(pass.helical_pass_start);
        low_links.push(pass.low_link);
        turns_above.push(pass.turn_above);
    }
    let Some(first) = placed.first().and_then(|p| p.first()).copied() else {
        return Err(PathError::refused(
            crate::topic::TOOLPATH,
            "the strategy produced no cut for this selection".to_owned(),
        ));
    };

    let start_at = rotary.to_axis(first.tip, first.a);
    let start_tip = rotary.to_model(
        AxisPosition {
            height: safe_height,
            ..start_at
        },
        first.a,
    );
    let start = ToolPose {
        tip: start_tip,
        axis: rotary.tool_axis(first.a),
        a: first.a,
    };
    let mut b = Builder::new(input, start);

    // A ramp starts above what this operation's earlier passes have left,
    // not above the stock it was given (issue #1035 B, decision 0750).
    let mut cut = (entry.style == crate::params::EntryStyle::Ramp)
        .then(|| cut_so_far::CutSoFar::new(input.tool))
        .flatten();
    let entry = entry::Entry::new(input, common, entry, beside)?;
    let entry_nub_radius = entry.nub_radius();
    if entry_nub_radius > 0.0 {
        split_nubs(
            &b,
            input,
            &entry,
            &mut placed,
            &mut stocks,
            &mut rapids,
            &mut plunge_fed,
            &mut helical_starts,
            &mut low_links,
            &mut turns_above,
        );
    }
    let total = placed.len() as u64;
    let mut cleared: Vec<(f64, f64)> = Vec::new();
    let (mut asked_low, mut kept_high) = (0_usize, 0_usize);
    let mut stayed_down = 0_usize;
    let mut unproven = 0_usize;
    // The pass cut last, where the tool went along it.
    let mut before: Option<usize> = None;
    let mut rotary_reset_after = Vec::new();
    // A helical pass lifts first where the controller's A counter is reset at
    // the lift (decision 0241); an axis with limits has no reset.
    let resets_a = rotary.range == openchuck_types::machine::ARange::Continuous;
    for (i, points) in placed.iter().enumerate() {
        context.check_cancelled()?;
        context.report("assemble passes", i as u64, Some(total));
        let Some(head) = points.first() else {
            continue;
        };
        let stock = view(&stocks, i, input);
        // A roughing pass that only rings a nub round the axis is replaced by
        // a plunge there (decision 0543 section 4, point 3).
        let carries = stocks.get(i).is_some_and(Option::is_some);
        if let Some(stretch) = entry.nub(&b, input, carries, points) {
            if i > 0 {
                leave(&mut b, view(&stocks, i - 1, input), common, link_height)?;
            }
            let made = entry.plunge_nub(&mut b, input, stock, common, stretch, &mut cleared)?;
            if made > 0 {
                b.nubs.push((stretch.0, stretch.1, made));
                b.straight_plunges.push(i);
            }
            before = None;
            continue;
        }
        let pass_rapids = rapids.get(i).map_or(&[][..], Vec::as_slice);
        let less = cut
            .as_ref()
            .filter(|c| !c.is_empty())
            .map(|c| cut_so_far::LessCut::new(stock.stock, c));
        let entry_stock = less.as_ref().map_or(stock, |l| View {
            stock: l,
            wide: stock.wide,
            less: Some(l),
        });
        // Where the next pass starts a short way on, a link that stays down
        // replaces the lift, the drop and the entry, whatever the entry
        // (OP-11, OP-14, issues #1171, #1160 and #1035).
        let eligible = low_links.get(i).copied().unwrap_or(false)
            || stocks.get(i).is_some_and(Option::is_some);
        let seg_before = b.segments.len();
        let stay = i > 0
            && eligible
            && !(resets_a && helical_starts.get(i).copied().unwrap_or(false))
            && turns_above.get(i).copied().flatten().is_none()
            && !crosses_keep_out(input.keep_out, &b, head)
            && entry.may_stay_down(
                (b.at(), b.pose.a),
                (rotary.to_axis(head.tip, head.a), head.a),
            )
            && unproven <= stayed_down + STAY_DOWN_PATIENCE
            && {
                let against = match stocks.get(i).and_then(Option::as_ref) {
                    Some(_) => stock.stock,
                    None => input.stock,
                };
                let link = StayDownLink {
                    head,
                    before: before.and_then(|k| placed.get(k)).map(Vec::as_slice),
                    after: points,
                    link_height,
                };
                let made = stay_down_link(&mut b, input, against, common, &link);
                unproven += usize::from(made == StayDown::Unproven);
                made == StayDown::Made
            };
        before = Some(i);
        stayed_down += usize::from(stay && b.segments.len() > seg_before);
        // Where the entry starts, when it is not over the first cut point
        // (a ramp round a ring, decision 0543): the link goes there.
        let entry_start = if stay {
            None
        } else {
            entry.start(&b, input, entry_stock, common, i, points, pass_rapids)?
        };
        let head = entry_start.as_ref().unwrap_or(head);
        if i > 0 && !stay {
            // A pass that tracks its stock may be linked at a height just
            // above that stock, where the whole link is clear of it, instead
            // of at the clearance cylinder (OP-14, decision record 0033).
            let local = match stocks.get(i).and_then(Option::as_ref) {
                Some(_) => local_link_height(&b, stock.stock, common, head, link_height),
                // A pass without its own stock that asks for low links is
                // linked against the setup's stock, and only where no held
                // region lies in the way (decision 0496).
                None if low_links.get(i).copied().unwrap_or(false) => {
                    asked_low += 1;
                    let low = local_link_height(&b, input.stock, common, head, link_height)
                        .filter(|_| !crosses_keep_out(input.keep_out, &b, head));
                    if low.is_none() {
                        kept_high += 1;
                    }
                    low
                }
                _ => None,
            };
            let height = local.unwrap_or(link_height);
            // A link that turns A into a pass that says how far from the
            // axis to turn rises there first (issue #880).
            let turn_above = turns_above
                .get(i)
                .copied()
                .flatten()
                .filter(|_| head.a != b.pose.a);
            let above = |height: f64| turn_above.map_or(height, |r| height.max(r));
            let height = above(height);
            let link = |b: &mut Builder<'_>, resets: &mut Vec<usize>, height: f64| -> Result<()> {
                leave(b, view(&stocks, i - 1, input), common, height)?;
                b.retract(height)?;
                if helical_starts.get(i).copied().unwrap_or(false)
                    && rotary.range == openchuck_types::machine::ARange::Continuous
                    && let Some((index, segment)) = b.segments.iter().enumerate().next_back()
                {
                    let before = index
                        .checked_sub(1)
                        .and_then(|s| b.segments.get(s))
                        .map_or(start, |s| s.end);
                    // A pass already at clearance may need no retract. Preserve
                    // its valid motion without inventing a reset boundary. A
                    // pass that adds no motion leaves the same segment last, so
                    // it is recorded once and the list stays strictly increasing.
                    if matches!(segment.kind, MoveKind::Rapid | MoveKind::Linking)
                        && segment.end.a == before.a
                        && resets.last() != Some(&index)
                    {
                        resets.push(index);
                    }
                }
                let target = rotary.to_axis(head.tip, head.a);
                let at = b.at().height.max(height);
                let tip = rotary.to_model(
                    AxisPosition {
                        height: at,
                        ..target
                    },
                    head.a,
                );
                let end = b.pose(tip, head.a);
                b.push(MoveKind::Rapid, end, None, None)
            };
            // A low link the collision oracle refuses goes up to the retract
            // height instead, and is counted with those that could not be
            // lowered (COL-08, NFR-12; CodeRabbit on #459).
            let lowered_here = local.is_some() && stocks.get(i).and_then(Option::as_ref).is_none();
            let mark = (
                b.segments.len(),
                b.notes.len(),
                b.pose,
                b.contact,
                rotary_reset_after.len(),
            );
            let mut linked = link(&mut b, &mut rotary_reset_after, height);
            if linked.is_err() && lowered_here {
                b.segments.truncate(mark.0);
                b.notes.truncate(mark.1);
                b.pose = mark.2;
                b.contact = mark.3;
                rotary_reset_after.truncate(mark.4);
                kept_high += 1;
                linked = link(&mut b, &mut rotary_reset_after, above(link_height));
            }
            linked?;
        }
        if !stay {
            entry.enter(&mut b, input, entry_stock, common, i, points, pass_rapids)?;
        }
        let doubling = rapids.get(i).filter(|r| !r.is_empty());
        let contacts = match doubling {
            Some(_) => points.iter().map(|p| p.contact).collect(),
            None => {
                let breaks = walls::wall_breaks(&rotary, points, tolerance);
                smoothed_contacts_between(&rotary, points, &breaks)
            }
        };
        b.contact = contacts.first().copied().unwrap_or(head.contact);
        for (k, (p, c)) in points.iter().zip(&contacts).enumerate().skip(1) {
            let end = b.pose(p.tip, p.a);
            if doubling.is_some_and(|r| r.contains(&k)) {
                b.push(MoveKind::Rapid, end, None, None)?;
            } else if plunge_fed.get(i).is_some_and(|f| f.contains(&k)) {
                // An entry along the pass at the plunge feed (decision record
                // 0547 item 1), timed by its contact like the cut around it.
                b.push(MoveKind::LeadIn, end, Some(*c), Some(common.plunge_feed))?;
            } else {
                let from = b.at().height;
                let before = b.segments.len();
                b.push(MoveKind::Cutting, end, Some(*c), Some(common.feed))?;
                if let Some(limit) = descent_limit
                    && b.segments.len() > before
                {
                    let down = from - rotary.to_axis(p.tip, p.a).height;
                    limit_descent(&mut b, before, down, limit);
                }
            }
        }
        entry.exit(&mut b, common, input, stock, i, points, pass_rapids)?;
        // Only a later pass reads the record, so the last is not added.
        if let Some(cut) = cut.as_mut()
            && i + 1 < placed.len()
        {
            cut.add_pass(&rotary, points, pass_rapids);
        }
    }

    leave(
        &mut b,
        view(&stocks, stocks.len().saturating_sub(1), input),
        common,
        safe_height,
    )?;
    b.retract(safe_height)?;
    let list = |passes: &[usize]| passes_named(passes);
    for note in fallback_notes(&b.fallback_plunges).into_iter().rev() {
        b.notes
            .insert(0, Notice::information(note).about(topic::RAMP_ENTRY));
    }
    if let Some(note) = ramp_load_note(&b.ramp_loads) {
        b.notes
            .insert(0, Notice::information(note).about(topic::RAMP_ENTRY));
    }
    if !b.nubs.is_empty() {
        let width = 2.0 * entry_nub_radius;
        let made: usize = b.nubs.iter().map(|n| n.2).sum();
        let low = b.nubs.iter().map(|n| n.0).fold(f64::INFINITY, f64::min);
        let high = b.nubs.iter().map(|n| n.1).fold(f64::NEG_INFINITY, f64::max);
        let text = format!(
            "the nub no wider than {width:.3} mm round the rotary axis at {xp1} to \
             {xp2} mm is removed by {made} {} instead of ring layers",
            if made == 1 { "plunge" } else { "plunges" },
            xp1 = crate::words::x(low),
            xp2 = crate::words::n(high)
        );
        b.notes
            .insert(0, Notice::information(text).about(topic::FACE_NUBS));
    }
    if !b.reversed_ramps.is_empty() {
        let passes: Vec<usize> = b.reversed_ramps.iter().map(|r| r.0).collect();
        let reversals: usize = b.reversed_ramps.iter().map(|r| r.1).sum();
        let one = passes.len() == 1;
        // The reason is not said: a partial ring reverses because its
        // stretch is short (decision 0543 D3), a swarf pass because its ramp
        // must not turn round the part (decision 0645; #781 review).
        let text = format!(
            "{} back and forth over {} own path, reversing A {} in all during the {}",
            if one {
                format!("{}: its ramp goes", list(&passes))
            } else {
                format!("{}: their ramps go", list(&passes))
            },
            if one { "the pass's" } else { "each pass's" },
            if reversals == 1 {
                "once".to_owned()
            } else {
                format!("{reversals} times")
            },
            if one { "entry" } else { "entries" }
        );
        b.notes
            .insert(0, Notice::information(text).about(topic::RAMP_ENTRY));
    }
    if !b.on_axis_ramps.is_empty() {
        let passes: Vec<usize> = b.on_axis_ramps.iter().map(|r| r.0).collect();
        let most = b.on_axis_ramps.iter().map(|r| r.1).fold(0.0, f64::max);
        let one = passes.len() == 1;
        let text = format!(
            "{} on the rotary axis, where a ramp has no path to follow, so the tool descends \
             there while the part turns {}{most:.2} turns",
            if one {
                format!("{} starts", list(&passes))
            } else {
                format!("{} start", list(&passes))
            },
            if one { "" } else { "up to " }
        );
        b.notes
            .insert(0, Notice::information(text).about(topic::RAMP_ENTRY));
    }
    if !b.steepened_ramps.is_empty() {
        let passes: Vec<usize> = b.steepened_ramps.iter().map(|(p, _)| *p).collect();
        let steepest = b
            .steepened_ramps
            .iter()
            .map(|(_, a)| *a)
            .fold(0.0, f64::max);
        let text = format!(
            "{} round the part near the rotary axis, where a ramp at the Ramp angle would take \
             more than 10 turns, so {} steeper, up to {steepest:.2} degrees, as Steeper ramp near \
             the axis asks",
            if passes.len() == 1 {
                format!("{} turns", list(&passes))
            } else {
                format!("{} turn", list(&passes))
            },
            if passes.len() == 1 {
                "its ramp is"
            } else {
                "their ramps are"
            }
        );
        b.notes
            .insert(0, Notice::information(text).about(topic::RAMP_ENTRY));
    }
    if !b.steep_ramps.is_empty() {
        let text = format!(
            "{} more steeply than the ramp angle just before {} first point, so {} that \
             drop there, as {} {}",
            if b.steep_ramps.len() == 1 {
                format!("{} drops", list(&b.steep_ramps))
            } else {
                format!("{} drop", list(&b.steep_ramps))
            },
            if b.steep_ramps.len() == 1 {
                "its"
            } else {
                "their"
            },
            if b.steep_ramps.len() == 1 {
                "its ramp follows"
            } else {
                "their ramps follow"
            },
            if b.steep_ramps.len() == 1 {
                "the pass itself"
            } else {
                "the passes themselves"
            },
            if b.steep_ramps.len() == 1 {
                "does"
            } else {
                "do"
            }
        );
        b.notes
            .insert(0, Notice::information(text).about(topic::RAMP_ENTRY));
    }
    if b.raised_entries > 0 {
        b.notes.insert(
            0,
            Notice::information(raised_entries_note(b.raised_entries)).about(topic::ENTRY),
        );
    }
    if stayed_down > 0 {
        b.notes.insert(
            0,
            Notice::information(format!(
                "{} between adjacent passes stayed down: one move at the cutting feed, \
                 checked against the part and the stock, with no lift",
                crate::counted(stayed_down, "link", "links")
            ))
            .about(topic::LINKS),
        );
    }
    if kept_high > 0 {
        // Said against the first segment, as a strategy's notes are
        // (NFR-07).
        b.notes.insert(
            0,
            Notice::information(format!(
                "{kept_high} of {} between passes could not be lowered \
                 (stock, a held region or the retract height leaves no room) and retract \
                 as usual",
                crate::counted(asked_low, "link", "links")
            ))
            .about(topic::LINKS),
        );
    }
    context.report("assemble passes", total, Some(total));
    Ok(GeneratedPath {
        group: ToolpathGroup {
            rotary_reset_after,
            tags: input.tags.clone(),
            start,
            segments: b.segments,
        },
        notices: b.notes,
        unreached: Vec::new(),
        shank_breaks: Vec::new(),
        straight_plunges: {
            let mut passes = b.straight_plunges;
            passes.sort_unstable();
            passes.dedup();
            passes
        },
    })
}

/// Why a pass under a ramp entry is plunged instead (decision 0543 D7;
/// decision 0695, Q4, the owner's answer: only where no
/// ramp fits, and each said with its reason).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum PlungeReason {
    /// The pass is a single point: no path to follow.
    SinglePoint,
    /// It starts with a stretch shorter than the shortest ramp (ten path
    /// tolerances, never above the tool radius; 0543 amendment 4).
    ShortStretch,
    /// A ramp round it, or over it, would take more than 10 turns even at
    /// the Maximum ramp angle.
    TooManyTurns,
    /// It starts on the rotary axis, and the tool descending there while the
    /// part turns would cut the finished surface, as a part whose section
    /// does not surround the axis does (issue #1306).
    CutsPart,
}

/// What one ramp asks of the tool (decision 0695, Q3 point
/// 4): the Ramp angle used along the tip's path, degrees; its legs back and
/// forth or its turns round a ring; and its deepest depth per traverse, mm.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RampLoad {
    pass: usize,
    angle: f64,
    legs: Option<usize>,
    turns: Option<f64>,
    depth: f64,
    /// For a back-and-forth ramp, what holds its depth per traverse and
    /// that bound, mm; `None` for a ramp round a ring or on the axis.
    bound: Option<(entry::DepthBound, f64)>,
}

/// The notes naming the passes plunged where no ramp fits, one per reason,
/// each with the depth of the plunge: a plunge takes the whole descent in
/// one move, so that is its depth per traverse.
fn fallback_notes(plunged: &[(usize, PlungeReason, f64)]) -> Vec<String> {
    let mut out = Vec::new();
    for reason in [
        PlungeReason::SinglePoint,
        PlungeReason::ShortStretch,
        PlungeReason::TooManyTurns,
        PlungeReason::CutsPart,
    ] {
        let passes: Vec<usize> = plunged
            .iter()
            .filter(|p| p.1 == reason)
            .map(|p| p.0)
            .collect();
        if passes.is_empty() {
            continue;
        }
        let one = passes.len() == 1;
        let deepest = plunged
            .iter()
            .filter(|p| p.1 == reason)
            .map(|p| p.2)
            .fold(0.0, f64::max);
        let what = match (reason, one) {
            (PlungeReason::SinglePoint, true) => "is a single point with no path for a ramp to \
                follow"
                .to_owned(),
            (PlungeReason::SinglePoint, false) => "are single points with no path for a ramp to \
                follow"
                .to_owned(),
            (PlungeReason::ShortStretch, _) => format!(
                "{} with a stretch shorter than the shortest ramp (ten path tolerances, never \
                 more than the tool radius)",
                if one { "starts" } else { "start" }
            ),
            (PlungeReason::CutsPart, _) => format!(
                "{} on the rotary axis, where the tool descending while the part turns would cut \
                 the finished surface",
                if one { "starts" } else { "start" }
            ),
            (PlungeReason::TooManyTurns, _) => format!(
                "{} round the part so near the rotary axis that a ramp would take more than 10 \
                 turns even at the Maximum ramp angle",
                if one { "turns" } else { "turn" }
            ),
        };
        out.push(format!(
            "{} {what}, so {} entered by a straight plunge, as Plunge where no ramp fits asks; a \
             plunge takes the whole descent in one move, a depth per traverse of {}{deepest:.3} mm",
            passes_named(&passes),
            if one { "it is" } else { "they are" },
            if one { "" } else { "up to " }
        ));
    }
    out
}

/// The note giving what the ramps ask of the tool, per operation (decision
/// 0695, Q3 point 4): the Ramp angle used along the tip's
/// path, the legs back and forth and the turns round a ring, and the
/// deepest depth per traverse with its pass. Information only: it does not
/// say the load suits the tool (NFR-12).
fn ramp_load_note(loads: &[RampLoad]) -> Option<String> {
    let deepest = loads
        .iter()
        .copied()
        .reduce(|a, b| if b.depth > a.depth { b } else { a })?;
    let low = loads.iter().map(|l| l.angle).fold(f64::INFINITY, f64::min);
    let high = loads.iter().map(|l| l.angle).fold(0.0, f64::max);
    let angle = if high - low < 0.005 {
        format!("{high:.2} degrees")
    } else {
        format!("{low:.2} to {high:.2} degrees")
    };
    let legs = loads.iter().filter_map(|l| l.legs).max();
    let turns = loads
        .iter()
        .filter_map(|l| l.turns)
        .fold(None, |m: Option<f64>, t| Some(m.map_or(t, |m| m.max(t))));
    let mut how = Vec::new();
    if let Some(legs) = legs {
        how.push(format!(
            "back and forth in up to {}",
            crate::counted(legs, "leg", "legs")
        ));
    }
    if let Some(turns) = turns {
        how.push(format!(
            "turning up to {turns:.1} times round a ring or on the axis"
        ));
    }
    // What held the deepest back-and-forth ramp (decision
    // 0695, Q9): its depth and the bound, after the deepest of
    // all when that is a ramp round a ring.
    let back = loads
        .iter()
        .filter_map(|l| l.bound.map(|b| (l, b)))
        .reduce(|a, b| if b.0.depth > a.0.depth { b } else { a });
    let held = match back {
        Some((l, (bound, limit))) => {
            // A ramp that follows its pass's own steep drop (decision 0543
            // D4) can go down more than its bound there, where no shorter
            // leg keeps it within (CodeRabbit on #930): said so, not
            // "within".
            let within = if l.depth > limit + 5e-4 {
                format!(
                    "more than {} ({limit:.3} mm), as it follows its pass's own steep drop",
                    bound.words()
                )
            } else {
                format!("within {} ({limit:.3} mm)", bound.words())
            };
            if l.pass == deepest.pass && deepest.bound.is_some() {
                format!(", {within}")
            } else {
                format!(
                    ", and back and forth {:.3} mm, at {}, {within}",
                    l.depth,
                    passes_named(&[l.pass])
                )
            }
        }
        None => String::new(),
    };
    let one = loads.len() == 1;
    Some(format!(
        "{} {} ramped at {angle} along the tip's path, {}; the deepest depth per traverse is \
         {:.3} mm, at {}{held}",
        crate::counted(loads.len(), "pass", "passes"),
        if one { "is" } else { "are" },
        how.join(", and "),
        deepest.depth,
        passes_named(&[deepest.pass])
    ))
}

/// Slows the cutting move `index` of `b`, which takes the tip `down` along
/// the tool axis, so it goes down no faster than `limit` (decision record
/// 0548): its time becomes at least the descent at that feed, and its
/// contact feed is lowered to match. The descent is taken a written unit
/// longer, the most rounding both ends' heights to the written decimals can
/// add to it, so the program as written goes down no faster either
/// (decision record 0034's allowance, for the tool axis). A move already that slow, or not going
/// down, is left as it is. A note that the machine's limits set the move's
/// time no longer holds once this sets it, so it is dropped.
fn limit_descent(b: &mut Builder<'_>, index: usize, down: f64, limit: FeedRate) {
    if down <= EPS || limit.0.is_nan() || limit.0 <= 0.0 {
        return;
    }
    let least = 60.0 * (down + WRITTEN_UNIT) / limit.0;
    let Some(segment) = b.segments.get_mut(index) else {
        return;
    };
    if segment.duration.0 >= least {
        return;
    }
    let length = segment.contact_length.0;
    if length > EPS {
        segment.contact_feed = Some(FeedRate(60.0 * length / least));
    }
    segment.duration = Seconds(least);
    b.notes.retain(|n| n.segment != Some(index));
}

/// Points either side of a contact averaged with it to measure the contact
/// path (see [`smoothed_contacts`]).
pub const CONTACT_SMOOTHING: usize = 2;

/// The contact points of a pass for measuring its contact path: each the
/// point's own tip plus the mean, over itself and up to
/// [`CONTACT_SMOOTHING`] neighbours either side (fewer at the ends, keeping
/// the window centred), of the contact's offset from the tip, taken in the
/// machine's fixed frame of `rotary`, where the tool stands still and the
/// part turns, so the offset says where on the tool the contact sits. On a
/// mesh the contact jumps from facet to facet by about the tool radius times
/// the facet angle (decision record 0015); averaging the offset removes that
/// jitter from the contact length while a smooth path is left unchanged.
/// The position follows the point's own tip, not the mean of the window's
/// positions, so points spaced unevenly (one that path fitting adds between
/// two seeds) do not shift their neighbours' contacts along the path, which
/// made the short moves beside such a point a third slower than programmed
/// (decision record 0115 item 5; OP-13).
pub fn smoothed_contacts(rotary: &RotaryMapping, points: &[CutPoint]) -> Vec<Point3> {
    smoothed_contacts_between(rotary, points, &[])
}

/// [`smoothed_contacts`] with the window stopped at each index of `breaks`
/// (in increasing order): the points before a break and those from it on are
/// smoothed separately, so a wall step's contact jump is not shared with the
/// moves beside it (decision record 0050).
fn smoothed_contacts_between(
    rotary: &RotaryMapping,
    points: &[CutPoint],
    breaks: &[usize],
) -> Vec<Point3> {
    let mut out = Vec::with_capacity(points.len());
    let mut start = 0;
    for &end in breaks.iter().chain(std::iter::once(&points.len())) {
        if let Some(piece) = points.get(start..end) {
            out.extend(smoothed_piece(rotary, piece));
        }
        start = end;
    }
    out
}

fn smoothed_piece(rotary: &RotaryMapping, points: &[CutPoint]) -> Vec<Point3> {
    let n = points.len();
    let fixed = |p: &CutPoint| {
        let tip = rotary.to_axis(p.tip, p.a);
        let contact = rotary.to_axis(p.contact, p.a);
        (
            tip,
            [
                contact.along - tip.along,
                contact.across - tip.across,
                contact.height - tip.height,
            ],
        )
    };
    (0..n)
        .map(|i| {
            let half = CONTACT_SMOOTHING.min(i).min(n - 1 - i);
            let window = points.get(i - half..=i + half).unwrap_or_default();
            let count = window.len().max(1) as f64;
            let offset = window.iter().fold([0.0; 3], |acc, p| {
                let (_, o) = fixed(p);
                [acc[0] + o[0], acc[1] + o[1], acc[2] + o[2]]
            });
            let Some(own) = points.get(i) else {
                return Point3::ORIGIN;
            };
            let (tip, _) = fixed(own);
            rotary.to_model(
                AxisPosition {
                    along: tip.along + offset[0] / count,
                    across: tip.across + offset[1] / count,
                    height: tip.height + offset[2] / count,
                },
                own.a,
            )
        })
        .collect()
}

/// How many parallel lines [`swept_entry`] casts round the cutter at each of
/// [`SWEPT_RINGS`] radii.
const SWEPT_RAYS: u32 = 32;

/// How many radii out to the cutting radius [`swept_entry`] samples.
const SWEPT_RINGS: u32 = 4;

/// The distance the tool tip, at `tip`, can move along `direction` (the way
/// the tool moves, a unit vector along its axis) before the cutter first meets
/// material, no further than `max_distance`; `None` when it stays clear.
///
/// A line through the tool tip alone can miss stock that the body of the
/// cutter would hit, such as a stock end beside a lead arc outside the part.
/// So lines are cast from the cutter's own surface: at each of
/// [`SWEPT_RINGS`] radii out to the cutting radius, [`SWEPT_RAYS`] parallel
/// lines start at the point of the profile at that radius (its height above
/// the tip) and the least entry counts. A flat tool's profile is flat, so it
/// behaves as a cylinder; a ball is narrow near its tip. The cutter may reach
/// material by at most `radius * (1 - cos(pi / SWEPT_RAYS))` between two
/// lines, 0.007 mm for a 1.5 mm radius.
///
/// **Resolution.** Lines alone find material only where one of them meets
/// it, so a stock whose overlap with the cutter's footprint is thinner than the
/// spacing of the lines (about 0.2 times the cutting radius, 0.3 mm for a 1.5
/// mm radius) can be missed. The setup's own stock is a convex solid that
/// contains the part (a cylinder, or the part's bounding box), so there such a
/// sliver is only the rim of the footprint, where the miss is the 0.007 mm
/// above. The stock earlier operations left (SIM-06) is not convex: roughing
/// can leave a column of one cell standing anywhere under the cutter (issue
/// #801), and nor is the stock less what this operation's earlier passes cut
/// (decision record 0750), where a stripe between two cuts can stand under the
/// cutter. On those stocks, where the model gives
/// [`StockModel::top_over_disc`], the entry is also bounded from the highest
/// material over discs of the cutter ([`banded_entry`]), which cannot miss
/// material between lines. `None` means no line met material and no disc
/// holds any within reach, and the caller then descends to the approach
/// distance above the goal; it is not a measured clearance.
pub(crate) fn swept_entry(
    stock: &dyn crate::stock::StockModel,
    profile: &openchuck_types::tool::profile::RevolvedProfile,
    tip: Point3,
    direction: openchuck_types::geometry::UnitVec3,
    max_distance: f64,
) -> Option<f64> {
    let mut best = swept_lines(stock, profile, tip, direction, max_distance);
    if stock.left_by_earlier_operations() {
        // The lines give an entry the cutter reaches no later than; the
        // discs one it reaches no earlier than. The earlier counts.
        let up = -direction.get();
        if let Some(e) = banded_entry(stock, profile, tip, up, max_distance, best) {
            best = Some(best.map_or(e, |b| b.min(e)));
        }
    }
    best
}

/// The entry [`swept_entry`] finds along its lines alone, before any bound
/// from the tops over discs.
fn swept_lines(
    stock: &dyn crate::stock::StockModel,
    profile: &openchuck_types::tool::profile::RevolvedProfile,
    tip: Point3,
    direction: openchuck_types::geometry::UnitVec3,
    max_distance: f64,
) -> Option<f64> {
    swept_lines_within(
        stock,
        profile,
        tip,
        direction,
        max_distance,
        &Lines {
            radius: profile.cutting_radius(),
            rings: SWEPT_RINGS,
            rays: SWEPT_RAYS,
            enough: f64::NEG_INFINITY,
        },
    )
}

/// How [`swept_lines_within`] casts its lines.
struct Lines {
    /// The outer ring's distance from the tool's axis, no further than the
    /// cutting radius.
    radius: f64,
    /// How many rings, and how many lines round each.
    rings: u32,
    rays: u32,
    /// An entry this near or nearer ends the search: the caller does not
    /// tell nearer ones apart.
    enough: f64,
}

/// [`swept_lines`] along the lines `how` asks for.
fn swept_lines_within(
    stock: &dyn crate::stock::StockModel,
    profile: &openchuck_types::tool::profile::RevolvedProfile,
    tip: Point3,
    direction: openchuck_types::geometry::UnitVec3,
    max_distance: f64,
    how: &Lines,
) -> Option<f64> {
    let radius = how.radius;
    let mut best = stock.ray_entry(tip, direction, max_distance);
    if !(radius.is_finite() && radius > 0.0) {
        return best;
    }
    // Up the tool axis is against the way it moves.
    let up = -direction.get();
    // Two directions across the tool axis: along the rotary axis (model X)
    // and the one perpendicular to both.
    let along = openchuck_types::geometry::Vec3::new(1.0, 0.0, 0.0);
    let across = up.cross(along);
    let len = across.length();
    if len < 1e-9 {
        return best;
    }
    let across = across * (1.0 / len);
    for ring in 1..=how.rings {
        let d = radius * f64::from(ring) / f64::from(how.rings);
        let rise = profile.height_at(d).unwrap_or(0.0);
        for k in 0..how.rays {
            if best.is_some_and(|b| b <= how.enough) {
                return best;
            }
            let angle = std::f64::consts::TAU * f64::from(k) / f64::from(how.rays);
            let origin = tip + up * rise + along * (d * angle.cos()) + across * (d * angle.sin());
            if let Some(e) = stock.ray_entry(origin, direction, max_distance) {
                best = Some(best.map_or(e, |b| b.min(e)));
            }
        }
    }
    best
}

/// The most the profile's height may rise across one band of
/// [`banded_entry`], mm: the simulation's default cell (SIM-07), so the bound
/// is at most about a cell early.
const BAND_RISE: f64 = 0.1;

/// The most bands [`banded_entry`] reads; a profile that rises more (a long
/// taper) is read in bands that each rise more than [`BAND_RISE`], earlier
/// still, never later.
const MAX_BANDS: usize = 128;

/// How many points of the profile [`banded_entry`] reads to place its bands.
const BAND_SAMPLES: usize = 1024;

/// True when `stock` gives a top over the whole disc of the cutter at `tip`
/// up `up`, which [`banded_entry`] bounds the material between lines from.
fn gives_top(
    stock: &dyn crate::stock::StockModel,
    profile: &openchuck_types::tool::profile::RevolvedProfile,
    tip: Point3,
    up: openchuck_types::geometry::Vec3,
) -> bool {
    let Ok(axis) = openchuck_types::geometry::UnitVec3::new(up) else {
        return false;
    };
    let margin = stock.top_over_disc_margin().max(0.0);
    let radius = (profile.cutting_radius() - margin).max(0.0);
    stock
        .top_over_disc(tip, axis, radius)
        .is_some_and(f64::is_finite)
}

/// An entry, no further than `max_distance`, that the cutter at `tip`
/// moving against `up` cannot reach material before, from the highest
/// material over discs about its axis ([`StockModel::top_over_disc`]): the
/// cutter is split into bands out from its axis, and the material over the
/// disc out to a band's outer radius is taken to meet the lowest point of
/// the profile in that band. Each piece of material lies over the disc of
/// its own band, so none is missed, whatever its shape; the bound is at
/// most a band's rise (about [`BAND_RISE`]) and a model's cell early.
/// `None` when the model gives no tops or no disc holds material within
/// reach, or nothing found here comes before `known`, an entry already
/// found.
fn banded_entry(
    stock: &dyn crate::stock::StockModel,
    profile: &openchuck_types::tool::profile::RevolvedProfile,
    tip: Point3,
    up: openchuck_types::geometry::Vec3,
    max_distance: f64,
    known: Option<f64>,
) -> Option<f64> {
    banded_entry_in(
        stock,
        profile,
        tip,
        up,
        max_distance,
        known,
        Bands {
            rise: BAND_RISE,
            most: MAX_BANDS,
            spread: 0.0,
            within: f64::INFINITY,
        },
    )
}

/// How [`banded_entry_in`] reads the stock: bands that each rise at most
/// `rise` (at most `most` of them, then more than `rise` each), the bound
/// being early by at most a band's rise, so finer bands read it closer; and
/// each disc `spread` wider, so the answer holds for the cutter anywhere
/// within `spread` of `tip`, such as between two samples of a move. Only
/// the material `within` that distance of the tool's axis is read.
#[derive(Clone, Copy)]
struct Bands {
    rise: f64,
    most: usize,
    spread: f64,
    within: f64,
}

fn banded_entry_in(
    stock: &dyn crate::stock::StockModel,
    profile: &openchuck_types::tool::profile::RevolvedProfile,
    tip: Point3,
    up: openchuck_types::geometry::Vec3,
    max_distance: f64,
    known: Option<f64>,
    reading: Bands,
) -> Option<f64> {
    let axis = openchuck_types::geometry::UnitVec3::new(up).ok()?;
    let radius = profile.cutting_radius();
    // The tool's lowest point anywhere is the start of its profile.
    let lowest = profile.height_at(0.0)?;
    // A model read in cells counts cells beside the disc; the simulation
    // cuts a column only where the cutter meets its centre line, so the
    // discs are read that much narrower (issue #801).
    let margin = stock.top_over_disc_margin().max(0.0);
    let disc = |r: f64| {
        let r = r.min(reading.within);
        stock.top_over_disc(tip, axis, (r - margin + reading.spread).max(0.0))
    };
    let whole = disc(radius)?;
    if !whole.is_finite() {
        return None;
    }
    let limit = known.unwrap_or(max_distance).min(max_distance);
    if lowest - whole > limit {
        return None;
    }
    // Bands out from the axis, each holding the lowest height in it.
    let mut bands: Vec<(f64, f64)> = Vec::new();
    let mut start = lowest;
    let mut low = lowest;
    let step =
        (profile.height_at(radius).unwrap_or(lowest) - lowest).max(0.0) / reading.most as f64;
    let rise = reading.rise.max(step);
    for k in 1..=BAND_SAMPLES {
        let r = radius * k as f64 / BAND_SAMPLES as f64;
        let h = profile.height_at(r).unwrap_or(low);
        if h - start > rise {
            bands.push((r, low));
            start = h;
            low = h;
        } else {
            low = low.min(h);
        }
    }
    bands.push((radius, low));
    let mut best: Option<f64> = None;
    for (outer, low) in bands {
        let bound = best.unwrap_or(limit);
        // The lowest the band reaches, against the highest material over the
        // whole cutter: no material in it can be met earlier than this.
        if low - whole > bound {
            break;
        }
        let Some(top) = disc(outer) else {
            continue;
        };
        if !top.is_finite() {
            continue;
        }
        let e = (low - top).max(0.0);
        if e <= bound {
            best = Some(e);
        }
    }
    best
}

/// Leaves the cut along the tool axis at the plunge feed until the tool tip
/// is the approach distance above the stock on that line (the stock model
/// may not know what this operation has cut), so the rapid retract that
/// follows starts in the clear.
fn leave(
    b: &mut Builder<'_>,
    stock: View<'_>,
    common: &CommonParameters,
    height: f64,
) -> Result<()> {
    let here = b.at();
    if here.height >= height - EPS {
        return Ok(());
    }
    let Some(d) = footprint_entry(b, stock, here, b.pose.a, height, height - here.height) else {
        return Ok(());
    };
    let clear = (height - d + common.approach_distance.0).min(height);
    if clear <= here.height + EPS {
        return Ok(());
    }
    let tip = b.rotary.to_model(
        AxisPosition {
            height: clear,
            ..here
        },
        b.pose.a,
    );
    let end = b.pose(tip, b.pose.a);
    b.push(MoveKind::Linking, end, None, Some(common.plunge_feed))
}

/// True when the straight link from where the tool is to `head` lies over
/// any of the intervals `keep_out` (SET-09), the held regions widened by
/// the tool's radius, so it is not kept low there.
fn crosses_keep_out(keep_out: &[(f64, f64)], b: &Builder<'_>, head: &CutPoint) -> bool {
    let to = b.rotary.to_axis(head.tip, head.a).along;
    crosses(keep_out, b.at().along, to)
}

/// Whether a move along the rotary axis between two places meets one of
/// `keep_out`.
fn crosses(keep_out: &[(f64, f64)], from: f64, to: f64) -> bool {
    let (lo, hi) = (from.min(to), from.max(to));
    keep_out.iter().any(|&(a, c)| lo < c && hi > a)
}

/// The longest, in tool radii, that the move between the end of one pass and
/// the start of the next may be for the link to stay down (OP-14).
pub(crate) const STAY_DOWN_REACH: f64 = 4.0;

/// The most pieces the gouge proof of one part of a link may split before
/// the part is taken as not proven, and the link lifted (decision record
/// 0773): it bounds the time a link that cannot be proven costs. A count, so
/// the output is the same on every run (GC-07, NFR-06).
const STAY_DOWN_PIECES: usize = 2_000;

/// How far the gouge check of a link looks past the stock to leave, in
/// tolerances (decision record 0773).
const STAY_DOWN_LAYER: f64 = 4.0;

/// How far the gouge check of a link looks from the part: a layer past the
/// stock to leave, `leave`. An exact part's tessellation is refined to a
/// quarter of what a gap query looks at ([`crate::SurfaceSource::tool_gap`]),
/// which on a large part takes far longer than the operation; so the check
/// looks no less far than needs none, as far as a tool diameter. Looking
/// farther never lets a gouge through; it can decline a link beside a wall
/// thinner than that (decision record 0773).
fn stay_down_limit(leave: f64, tolerance: f64, radius: f64, accuracy: f64) -> f64 {
    let layer = leave + STAY_DOWN_LAYER * tolerance;
    layer.max((4.0 * accuracy).min(2.0 * radius + tolerance))
}

/// The length, in tool radii, up to which a link that stays down is taken to
/// meet only the stock its two passes meet: how far beside its line the
/// stock is probed (decision record 0775).
const SHORT_LINK: f64 = 0.25;

/// A link that may stay down.
struct StayDownLink<'a> {
    /// Where the next pass starts.
    head: &'a CutPoint,
    /// The pass cut last, where the tool went along it.
    before: Option<&'a [CutPoint]>,
    /// The next pass.
    after: &'a [CutPoint],
    link_height: f64,
}

impl StayDownLink<'_> {
    /// Places of the tool along the end of the pass before and the start of
    /// the next, as far along each as a link may reach.
    fn beside(&self, rotary: &RotaryMapping, radius: f64) -> Vec<(Point3, Degrees)> {
        let mut out = Vec::new();
        if let Some(before) = self.before {
            places_along(rotary, radius, before.iter().rev(), &mut out);
        }
        places_along(rotary, radius, self.after.iter(), &mut out);
        out
    }
}

/// Places of the tool along `points`, half a tool radius apart or closer, up
/// to [`STAY_DOWN_REACH`] tool radii from the first.
fn places_along<'a>(
    rotary: &RotaryMapping,
    radius: f64,
    points: impl Iterator<Item = &'a CutPoint>,
    out: &mut Vec<(Point3, Degrees)>,
) {
    let mut left = STAY_DOWN_REACH * radius;
    let mut last: Option<&CutPoint> = None;
    for q in points {
        if let Some(p) = last {
            let length = p.tip.distance(q.tip);
            let parts = ((length / (0.5 * radius)).ceil() as usize).clamp(1, MAX_LINK_SAMPLES);
            for k in 1..=parts {
                let t = k as f64 / parts as f64;
                if t * length > left {
                    return;
                }
                let c = crate::load_relief::blend(rotary, p, q, t);
                out.push((c.tip, c.a));
            }
            left -= length;
        }
        last = Some(q);
    }
}

/// How many more links than have stayed down may fail the gouge proof before
/// the rest of the assembly stops trying (decision record 0773). Only a
/// failed proof counts: it costs a gap query for each part of the link, and
/// beside a steep wall that turns with A the bound can stay too loose to
/// prove a link that is clear. The count is in pass order, so the output is
/// the same on every run (GC-07, NFR-06).
const STAY_DOWN_PATIENCE: usize = 16;

/// What [`stay_down_link`] came to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StayDown {
    /// Ruled out before the gouge proof, so linked as before.
    Declined,
    /// Not proven clear of the part, so linked as before.
    Unproven,
    /// Written as one move.
    Made,
}

/// How many parts of a link's proof are tried at once. A fixed number, so
/// the work done is the same on every machine; the answer never depends on it.
const STAY_DOWN_BATCH: usize = 8;

/// Whether a move leaves `leave` of stock round the part's sharp edges too
/// (OP-11, decision record 0773). The gap query measures each face along its
/// own normal, over the face, so it proves that the tool does not enter the
/// part, and not how near it passes outside an edge. The tool grown by
/// `leave` in every direction must therefore stand clear of the part, as it
/// does along the passes. `at` gives the tool's line at a fraction of the
/// move; `travel` and `turn` are the farthest any point near the tool moves
/// against it, and that point's distance from the rotary axis, mm.
///
/// Between two samples `d` apart a point of the part comes nearer the tool
/// than at them by at most `d² / 8` of the curvature of the grown tool's
/// rounding, `1 / leave`, and of the point's own turn, `1 / turn`; the
/// samples are close enough for that to be half the tolerance.
fn leaves_at_edges(
    input: &StrategyInput<'_>,
    profile: &openchuck_types::tool::profile::RevolvedProfile,
    leave: f64,
    tolerance: f64,
    (travel, turn): (f64, f64),
    at: impl Fn(f64) -> crate::cutter::ToolLine + Sync,
) -> bool {
    let Ok(grown) = crate::cutter::grow_profile(profile, leave) else {
        return false;
    };
    let apart = (4.0 * tolerance / (1.0 / leave + 1.0 / turn)).sqrt();
    let samples = (travel / apart).ceil().max(1.0);
    if samples > MAX_LINK_SAMPLES as f64 {
        return false;
    }
    let samples = samples as usize;
    !crate::parallel::any_in_batches(samples + 1, STAY_DOWN_BATCH, |k| {
        let line = at(k as f64 / samples as f64);
        let up = line.axis.get();
        input
            .surface
            .drop_tool(&grown, &line)
            .is_some_and(|rest| (line.origin + up * (-leave) - rest.tip).dot(up) < 0.0)
    })
}

/// The gap between the part and `tool` standing at `line`, where a link that
/// stays down starts or ends, mm; `limit` where nothing is nearer.
fn end_gap(
    input: &StrategyInput<'_>,
    tool: &openchuck_types::tool::RevolvedProfile,
    limit: f64,
    line: &crate::cutter::ToolLine,
) -> f64 {
    input
        .surface
        .tool_gap(tool, line, &crate::gap::GapQuery::pose(limit))
        .map_or(limit, |g| g.lower.min(limit))
}

/// How near the part a link that stays down may come between ends with the
/// gaps `ends` ([`end_gap`]): what the gap query must read all along it, and
/// what a dropped tool, which has no error of the triangles, must. A link
/// that keeps either of the two, where there are two, is as good as the
/// passes it joins; none are given where the ends rule the link out.
fn link_limits(
    input: &StrategyInput<'_>,
    leave: f64,
    tolerance: f64,
    ends: (f64, f64),
) -> [Option<(f64, f64)>; 2] {
    let nearer = ends.0.min(ends.1);
    // Each end must be proven clear of every face it stands over; a wall
    // thinner than the layer still reads as material an end stands in.
    if nearer < -tolerance {
        return [None, None];
    }
    // The query takes the triangles' own error off what it reads, more on
    // one side of the tool than on another, so a tool that leaves the
    // operation's stock can read that much less (decision record 0775). It
    // is allowed for up to the layer, and a move is never let into the part
    // by more than the tolerance.
    let error = input
        .surface
        .tool_gap_accuracy()
        .min(STAY_DOWN_LAYER * tolerance);
    let reads = (leave - tolerance - error).max(-tolerance);
    // Both ends leave the operation's stock: the move leaves it too.
    let whole = (nearer >= reads).then_some((reads, leave - tolerance));
    // Or both leave the same, less than it: the move leaves that. Ends that
    // read a little less may do so by the query's error or because a
    // selection leaves less than the operation, so both are tried. Ends that
    // leave different stock, as at the join of two regions, are neither: the
    // nearer would be left short of the farther's allowance.
    let alike = (nearer < leave - tolerance && (ends.0 - ends.1).abs() <= tolerance)
        .then_some((nearer - tolerance, nearer - tolerance));
    [whole, alike]
}

/// Where a link that stays down is worth asking for (decision record 0775):
/// the tests of [`stay_down_link`] that cost little. That function proves
/// the whole move, and lifts where it cannot.
pub(crate) struct LinkTest<'a> {
    input: &'a StrategyInput<'a>,
    /// The tool grown by the stock to leave.
    grown: openchuck_types::tool::RevolvedProfile,
    leave: f64,
    tolerance: f64,
    limit: f64,
    in_the_cut: InTheCut,
    /// The operation's entry, tried at the start of a pass.
    entry: entry::Entry<'a>,
    common: CommonParameters,
}

impl<'a> LinkTest<'a> {
    /// The test for `input` and the operation's parameters, with the part's
    /// faces `outside` its selection, if it has one; `None` where the tool
    /// cannot be grown by the stock to leave.
    pub(crate) fn new(
        input: &'a StrategyInput<'a>,
        common: CommonParameters,
        entry: &EntryParameters,
        outside: Option<&'a dyn SurfaceSource>,
    ) -> Option<Self> {
        let leave = common.stock_to_leave.0.max(0.0);
        let tolerance = common.tolerance.get().0;
        // As the assembly is given them (decision record 0701).
        let beside = outside.map(|faces| (faces, Allowance::Tolerance));
        let accuracy = input.surface.tool_gap_accuracy();
        Some(Self {
            input,
            grown: crate::cutter::grow_profile(input.tool, leave).ok()?,
            leave,
            tolerance,
            limit: stay_down_limit(leave, tolerance, input.tool.cutting_radius(), accuracy),
            in_the_cut: InTheCut::new(entry, tolerance),
            entry: entry::Entry::new(input, &common, entry, beside).ok()?,
            common,
        })
    }

    /// Whether the operation's entry has room at the start of `points`, a
    /// piece of a main pass, should the tool have to lift to it.
    pub(crate) fn has_room(&self, points: &[CutPoint]) -> bool {
        let radius = self.input.tool.cutting_radius();
        self.in_the_cut.has_room(&self.input.rotary, points, radius)
    }

    /// Whether the operation's own entry can be made into a pass with
    /// `points` and `rapids`, should the tool have to lift to it: the entry
    /// itself is made, with its settings and every check of its own, and
    /// thrown away (OP-11, NFR-07). An entry that comes to a straight plunge
    /// into the stock is none: a tool that cannot cut straight down is
    /// refused for it (TL-04). The stock is what the operation was
    /// given, which is no less than what the passes before leave.
    pub(crate) fn may_enter(&self, points: &[CutPoint], rapids: &[usize]) -> bool {
        if self.in_the_cut.plunges() {
            return true;
        }
        let rotary = &self.input.rotary;
        let angles: Vec<Degrees> = points.iter().map(|p| p.a).collect();
        let near = Degrees(0.0);
        let unwrapped = unwrap_continuous(&angles, near);
        let Ok(shift) = fit_range(&unwrapped, rotary.range, near, "pass") else {
            return false;
        };
        let points: Vec<CutPoint> = points
            .iter()
            .zip(&unwrapped)
            .map(|(p, a)| CutPoint {
                a: Degrees(a.0 + shift),
                ..*p
            })
            .collect();
        let Some(head) = points.first() else {
            return true;
        };
        let at = rotary.to_axis(head.tip, head.a);
        let height = self.entry.probe_height().max(at.height);
        let start = ToolPose {
            tip: rotary.to_model(AxisPosition { height, ..at }, head.a),
            axis: rotary.tool_axis(head.a),
            a: head.a,
        };
        let stock = View {
            stock: self.input.stock,
            wide: false,
            less: None,
        };
        let mut b = Builder::new(self.input, start);
        self.entry
            .enter(&mut b, self.input, stock, &self.common, 0, &points, rapids)
            .is_ok()
            && b.straight_plunges.is_empty()
    }

    /// Whether the operation's entry lets the tool go from `p` to `q` in the
    /// cut, A the short way round. The other way may differ: a ramp angle
    /// holds only the way down.
    pub(crate) fn entry_allows(&self, p: &CutPoint, q: &CutPoint) -> bool {
        let at = |c: &CutPoint, a| (self.input.rotary.to_axis(c.tip, a), a);
        self.in_the_cut
            .allows(at(p, p.a), at(q, crate::rotary::nearest_turn(q.a, p.a)))
    }

    fn line(&self, at: &CutPoint) -> crate::cutter::ToolLine {
        crate::cutter::ToolLine {
            origin: at.tip,
            axis: self.input.rotary.tool_axis(at.a),
        }
    }

    /// The gap at an end of a link, for [`Self::clear`].
    pub(crate) fn end(&self, at: &CutPoint) -> f64 {
        end_gap(self.input, self.input.tool, self.limit, &self.line(at))
    }

    /// Whether an end with this gap rules out every link to it.
    pub(crate) fn rules_out(&self, end: f64) -> bool {
        end < -self.tolerance
    }

    /// Whether the tool may go from `p` to `q`, whose gaps are `ends`,
    /// without lifting: the ends allow it, and at every quarter of the
    /// tool's radius on the straight move of the machine, A the short way
    /// round, the tool stays the stock to leave, less the tolerance, off the
    /// part.
    pub(crate) fn clear(&self, p: &CutPoint, q: &CutPoint, ends: (f64, f64)) -> bool {
        let along = |c: &CutPoint| self.input.rotary.to_axis(c.tip, c.a).along;
        if link_limits(self.input, self.leave, self.tolerance, ends) == [None, None]
            || crosses(self.input.keep_out, along(p), along(q))
        {
            return false;
        }
        let turn = (crate::rotary::nearest_turn(q.a, p.a).0 - p.a.0)
            .abs()
            .to_radians()
            * p.tip.y.hypot(p.tip.z).max(q.tip.y.hypot(q.tip.z));
        let apart = 0.25 * self.input.tool.cutting_radius();
        let samples = ((p.tip.distance(q.tip) + turn) / apart).ceil();
        if samples.is_nan() || samples > MAX_LINK_SAMPLES as f64 {
            return false;
        }
        let samples = samples.max(1.0) as usize;
        (0..=samples).all(|k| {
            let at = crate::load_relief::blend(&self.input.rotary, p, q, k as f64 / samples as f64);
            let line = self.line(&at);
            let up = line.axis.get();
            self.input
                .surface
                .drop_tool(&self.grown, &line)
                .is_none_or(|rest| {
                    (line.origin + up * (-self.leave) - rest.tip).dot(up) >= -self.tolerance
                })
        })
    }
}

/// Links the tool from where it is to the start of the next pass in one
/// straight move at the cutting feed with no lift, when that is safe (OP-14,
/// OP-12, NFR-12; issues #1171 and #1160; decision records 0749 and 0773).
///
/// It is safe when all of these hold, and otherwise nothing is written and
/// the link is made as before:
/// - the two ends are no more than [`STAY_DOWN_REACH`] tool radii apart;
/// - both ends are proven clear of the part, to within the tolerance;
/// - the tool is no nearer the part anywhere on the move than the stock to
///   leave where both ends are that far from it, and else than the nearer
///   end, where the two ends are alike; less the tolerance either way and
///   what the gap query's own error may take off ([`link_limits`]), proven over the whole move by the gap query ([`crate::gap`]), the A
///   turn included, and round sharp edges by the grown tool
///   ([`leaves_at_edges`]);
/// - the stock under the tool's footprint at every sample of the move
///   (half a tool radius apart, A included) stands no higher than the two
///   passes themselves meet within [`STAY_DOWN_REACH`] tool radii of the
///   link, plus the tolerance, so the move cuts no deeper than they do, or
///   the move is shorter than [`SHORT_LINK`]; and
/// - the collision oracle allows the move.
fn stay_down_link(
    b: &mut Builder<'_>,
    input: &StrategyInput<'_>,
    stock: &dyn StockModel,
    common: &CommonParameters,
    link: &StayDownLink<'_>,
) -> StayDown {
    let (head, link_height) = (link.head, link.link_height);
    let tolerance = common.tolerance.get().0;
    let rotary = b.rotary;
    let (t0, a0) = (b.pose.tip, b.pose.a);
    let (a1, t1) = (head.a, head.tip);
    let from = b.at();
    let to = rotary.to_axis(t1, a1);
    let radius = b.tool_radius;
    if radius <= 0.0 || t0.distance(t1) > STAY_DOWN_REACH * radius {
        return StayDown::Declined;
    }
    // The part. The query looks no farther than a layer past the stock to
    // leave, either way: a tool that enters the part passes through the
    // layer below its surface and reads it, while a wall thinner than the
    // tool beside it (a blade) does not read as material the tool stands in
    // from the wall's far face (issue #1235, decision record 0773).
    let leave = common.stock_to_leave.0.max(0.0);
    let limit = stay_down_limit(leave, tolerance, radius, input.surface.tool_gap_accuracy());
    let sample = |f: f64| AxisPosition {
        along: from.along + f * (to.along - from.along),
        across: from.across + f * (to.across - from.across),
        height: from.height + f * (to.height - from.height),
    };
    let line = |tip: Point3, a: Degrees| crate::cutter::ToolLine {
        origin: tip,
        axis: rotary.tool_axis(a),
    };
    let turn = (a1.0 - a0.0).abs().to_radians()
        * from
            .across
            .hypot(from.height)
            .max(to.across.hypot(to.height));
    let reach = (to.along - from.along)
        .hypot(to.across - from.across)
        .hypot(to.height - from.height);
    let steps = (((reach + turn) / (0.5 * radius)).ceil() as usize).max(1);
    if steps > MAX_LINK_SAMPLES {
        // Too long to sample finely enough: linked as before.
        return StayDown::Declined;
    }
    // How far the tool stands over where it would rest on the part, along
    // its axis, at the lowest sample of the move. It is never less than the
    // gap there, so a move with too little of it is not proven, and one drop
    // costs far less than a gap query.
    let standing = (0..=steps)
        .filter_map(|k| {
            let at = sample(k as f64 / steps as f64);
            let a = Degrees(a0.0 + (k as f64 / steps as f64) * (a1.0 - a0.0));
            let tip = rotary.to_model(at, a);
            let rest = input.surface.drop_tool(b.profile, &line(tip, a))?;
            Some((tip - rest.tip).dot(rotary.tool_axis(a).get()))
        })
        .fold(f64::INFINITY, f64::min);
    if standing < -STAY_DOWN_LAYER * tolerance {
        return StayDown::Declined;
    }
    let at_end = |tip: Point3, a: Degrees| end_gap(input, b.profile, limit, &line(tip, a));
    let ends = (at_end(t0, a0), at_end(t1, a1));
    let mut limits: Vec<(f64, f64)> = link_limits(input, leave, tolerance, ends)
        .into_iter()
        .flatten()
        .filter(|&(_, dropped)| dropped <= 0.0 || standing >= dropped)
        .collect();
    if limits.is_empty() {
        return StayDown::Declined;
    }
    let sweep = rotary.to_model(to, a0) - t0;
    let rotation = if a1 == a0 {
        None
    } else {
        let Some(turn) = crate::simultaneous::axis_turn(&rotary, a0, a1, to) else {
            return StayDown::Declined;
        };
        Some(turn)
    };
    let angle = rotation.map_or(0.0, |r| r.angle);
    // The move is proven in short parts, each by the gap query over its own
    // straight move and turn: the whole move at once is too loose a bound to
    // prove. A turn about the rotary axis commutes with the move's own
    // shift, so a part starts where the turn so far carries the tool.
    let turn_by = |v: openchuck_types::geometry::Vec3, by: f64| {
        rotation.map_or(v, |r| {
            let n = r.axis.get();
            let along = n * v.dot(n);
            let (s, c) = by.sin_cos();
            along + (v - along) * c + n.cross(v) * s
        })
    };
    let furthest = b
        .rotary
        .to_axis(t0, a0)
        .across
        .hypot(b.at().height)
        .max(to.across.hypot(to.height));
    let travel = sweep.length() + angle.abs() * (furthest + 2.0 * radius);
    let parts = ((travel / (0.25 * radius)).ceil() as usize).clamp(1, MAX_LINK_SAMPLES);
    // The stock: nothing under the footprint stands higher than where the two
    // passes cut near the link. It is asked first: it costs less than the
    // proof against the part.
    // The probes start at the retract height, above all the stock (the
    // assembly refuses stock beyond it), never inside it.
    let probe = link_height.max(from.height).max(to.height) + 2.0 * radius;
    // Stock that earlier operations left is not convex: a column of one cell
    // can stand anywhere under the cutter, between any rays. It is bounded
    // from the model's tops over discs of the cutter, with the cutter's own
    // profile ([`swept_entry`], as a rapid is), and a model that gives none
    // leaves the link as it was. The setup's own stock and a pass's own stock
    // are convex or tracked cell by cell, and are probed by rays across the
    // footprint, and also beside the line of the move, a quarter of the radius
    // either side; a column thinner than the rays and that spacing can still
    // be missed there (decision 0749, Verification).
    let earlier = stock.left_by_earlier_operations();
    if earlier
        && stock
            .top_over_disc(t0, rotary.tool_axis(a0), radius)
            .is_none()
    {
        return StayDown::Declined;
    }
    let wide = View {
        stock,
        wide: !earlier,
        less: None,
    };
    let (dx, dy) = (to.along - from.along, to.across - from.across);
    let len = dx.hypot(dy);
    let (nx, ny) = if len > EPS {
        (-dy / len, dx / len)
    } else {
        (0.0, 1.0)
    };
    // The cutter at a sample stands for every position within half the
    // spacing of it along the move (a turn of A included).
    let between = 0.5 * (reach + turn) / steps as f64;
    let rays_at = |at: AxisPosition, a: Degrees| {
        let above = AxisPosition {
            height: probe,
            ..at
        };
        let travel = probe.abs() + 2.0 * radius + 1.0;
        let entry = if earlier {
            openchuck_types::geometry::UnitVec3::new(-rotary.tool_axis(a).get())
                .ok()
                .and_then(|d| swept_lines(stock, b.profile, rotary.to_model(above, a), d, travel))
        } else {
            footprint_entry(b, wide, above, a, probe, travel)
        };
        entry.map_or(f64::NEG_INFINITY, |d| probe - d) - at.height
    };
    let top_at = |k: f64, side: f64, fine: Option<(bool, f64)>| {
        let f = k / steps as f64;
        let a = Degrees(a0.0 + f * (a1.0 - a0.0));
        let height = from.height + f * (to.height - from.height);
        let at = AxisPosition {
            along: from.along + f * (to.along - from.along) + side * 0.25 * radius * nx,
            across: from.across + f * (to.across - from.across) + side * 0.25 * radius * ny,
            height: probe,
        };
        let travel = probe.abs() + 2.0 * radius + 1.0;
        let entry = if let (true, Some((fine, spread))) = (earlier, fine) {
            // Stock earlier operations left is read from above in bands of
            // the profile's rise, which can stand a band too high. Where the
            // ends and a doubtful sample are compared, the bands are fine: a
            // fraction of the tolerance, not 0.1 mm (issue #1215).
            let (tip, down) = (
                rotary.to_model(at, a),
                openchuck_types::geometry::UnitVec3::new(-rotary.tool_axis(a).get()).ok(),
            );
            down.and_then(|d| {
                let lines = swept_lines(stock, b.profile, tip, d, travel);
                let fine = banded_entry_in(
                    stock,
                    b.profile,
                    tip,
                    -d.get(),
                    travel,
                    lines,
                    Bands {
                        rise: if fine { 0.25 * tolerance } else { BAND_RISE },
                        most: if fine { BAND_SAMPLES } else { MAX_BANDS },
                        spread,
                        within: f64::INFINITY,
                    },
                );
                match (lines, fine) {
                    (Some(l), Some(e)) => Some(l.min(e)),
                    (l, e) => l.or(e),
                }
            })
        } else {
            footprint_entry(b, wide, at, a, probe, travel)
        };
        entry.map_or(f64::NEG_INFINITY, |d| probe - d) - height
    };
    let tops: Vec<f64> = (0..=steps)
        .map(|k| top_at(k as f64, 0.0, Some((false, between))))
        .collect();
    // Where the stock is not convex the ends are read with fine bands, so
    // an end is not read a band too high and an interior that cuts more
    // than it let through; an interior sample the coarse read finds higher
    // is read again with fine bands before the link is declined.
    let ends = if earlier {
        top_at(0.0, 0.0, Some((true, 0.0))).max(top_at(steps as f64, 0.0, Some((true, 0.0))))
    } else {
        tops.first()
            .copied()
            .unwrap_or(f64::NEG_INFINITY)
            .max(tops.last().copied().unwrap_or(f64::NEG_INFINITY))
    };
    // A doubtful sample, one the coarse read puts above the ends, is read
    // again at closer positions along the move: the interval it stands for
    // (half the spacing either side) in `SUB` parts, each read in fine bands
    // with a disc wider only by half of its own length, so stock beside the
    // path that the cutter never reaches is not taken for stock it reaches
    // (issue #1215).
    const SUB: usize = 4;
    // Where A turns, stock far from the rotary axis moves farther than the
    // tip does, so the part a recheck stands for is widened by the turn of
    // the stock's largest radius, not only of the tip's (review of #1215).
    let stock_radius = stock.max_radius().filter(|r| r.is_finite());
    let turned = (a1.0 - a0.0).abs().to_radians();
    let fine_spread = {
        let turn_of_stock = turned * stock_radius.unwrap_or(0.0);
        (0.5 * (reach + turn.max(turn_of_stock)) / (steps * SUB) as f64).max(between / SUB as f64)
    };
    let cleared = |k: usize, bound: f64| {
        (0..SUB).all(|j| {
            let at = (k as f64 + (j as f64 + 0.5) / SUB as f64 - 0.5).clamp(0.0, steps as f64);
            top_at(at, 0.0, Some((true, fine_spread))) <= bound
        })
    };
    let most = if earlier {
        tops.iter().copied().fold(f64::NEG_INFINITY, f64::max)
    } else {
        (0..=steps)
            .flat_map(|k| [-1.0, 1.0].map(|s| top_at(k as f64, s, None)))
            .chain(tops.iter().copied())
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let mut met = ends;
    // A move shorter than the probes beside it are apart cuts only within
    // half of that of where one of the passes cuts, as deep as they do
    // (decision record 0775). So must the stock farthest from the rotary
    // axis move, not only the tip.
    let turn_of_any = if turned > 0.0 {
        turn.max(stock_radius.map_or(f64::INFINITY, |r| turned * r))
    } else {
        0.0
    };
    let short = reach + turn_of_any <= SHORT_LINK * radius;
    if !short && most > met + tolerance {
        // What the passes meet is read by rays alone, which find only
        // material that is there: never a cell or a band too high.
        for (tip, a) in link.beside(&rotary, radius) {
            let at = rotary.to_axis(tip, a);
            met = met.max(rays_at(at, a));
            if most <= met + tolerance {
                break;
            }
        }
        if most > met + tolerance
            && (!earlier
                || tops
                    .iter()
                    .enumerate()
                    .any(|(k, &t)| t > met + tolerance && !cleared(k, met + tolerance)))
        {
            return StayDown::Declined;
        }
    }
    limits.retain(|&(_, dropped)| {
        dropped <= 0.0
            || leaves_at_edges(
                input,
                b.profile,
                dropped,
                tolerance,
                (travel, furthest + 2.0 * radius),
                |f| {
                    let a = Degrees(a0.0 + f * (a1.0 - a0.0));
                    line(rotary.to_model(sample(f), a), a)
                },
            )
    });
    if limits.is_empty() {
        return StayDown::Declined;
    }
    // Each part is proven alone, so whether any fails does not depend on the
    // order they are tried in: they are tried a few at a time, in parallel
    // (issue #1161: the proof was most of an operation's time on a part with
    // many exact faces), and no batch is begun after one that failed.
    let fails = |allowed: f64| {
        crate::parallel::any_in_batches(parts, STAY_DOWN_BATCH, |k| {
            let (f0, f1) = (k as f64 / parts as f64, (k + 1) as f64 / parts as f64);
            let start = t0 + sweep * f0;
            let origin = rotation.map_or(start, |r| r.point + turn_by(start - r.point, f0 * angle));
            let axis = openchuck_types::geometry::UnitVec3::new(turn_by(
                rotary.tool_axis(a0).get(),
                f0 * angle,
            ))
            .unwrap_or(rotary.tool_axis(a0));
            let mut query =
                crate::gap::GapQuery::swept(turn_by(sweep * (f1 - f0), f0 * angle), limit)
                    .accept_above(allowed)
                    .within_pieces(STAY_DOWN_PIECES);
            if let Some(r) = rotation {
                query = query.rotating(crate::gap::Rotation {
                    angle: (f1 - f0) * angle,
                    ..r
                });
            }
            input
                .surface
                .tool_gap(b.profile, &crate::cutter::ToolLine { origin, axis }, &query)
                .is_some_and(|g| g.lower < allowed)
        })
    };
    if limits.iter().all(|&(allowed, _)| fails(allowed)) {
        return StayDown::Unproven;
    }
    // One move at the cutting feed; the oracle may refuse it.
    let mark = (b.segments.len(), b.notes.len(), b.pose, b.contact);
    let end = b.pose(t1, a1);
    let before = b.segments.len();
    if b.push(MoveKind::Linking, end, None, Some(common.feed))
        .is_err()
    {
        b.segments.truncate(mark.0);
        b.notes.truncate(mark.1);
        b.pose = mark.2;
        b.contact = mark.3;
        return StayDown::Declined;
    }
    // It takes the place of a plunge, so it goes down no faster than one.
    if b.segments.len() > before {
        limit_descent(b, before, from.height - to.height, common.plunge_feed);
    }
    StayDown::Made
}

/// The stock a pass sees: the setup's stock, probed along the tool axis only
/// (as finishing always has), or the pass's own stock, probed across the
/// tool's whole width (decision record 0033 item 6).
#[derive(Clone, Copy)]
pub(crate) struct View<'a> {
    stock: &'a dyn StockModel,
    wide: bool,
    /// Where `stock` is the stock less what this operation's earlier passes
    /// cut (decision record 0750), that stock. What is left is not convex,
    /// so where the record lowers what the probe's lines find, the entry is
    /// also bounded from its tops over discs.
    less: Option<&'a cut_so_far::LessCut<'a>>,
}

/// The distance down from `from_height` at which the tool, held at `at` with
/// its axis at angle `a`, first meets `stock` anywhere under its footprint,
/// no further than `travel`: the tool's whole width is probed, not only its
/// axis, so a rapid never clips stock beside the line it comes down on.
fn footprint_entry(
    b: &Builder<'_>,
    stock: View<'_>,
    at: AxisPosition,
    a: Degrees,
    from_height: f64,
    travel: f64,
) -> Option<f64> {
    let down = openchuck_types::geometry::UnitVec3::new(-b.rotary.tool_axis(a).get()).ok()?;
    if !stock.wide {
        // A finishing pass against the setup's stock: the cutter's own
        // surface is probed, not the tool axis alone, so a rapid beside the
        // stock (a lead arc outside the part, next to the stock end) never
        // puts the cutter into it (decision record 0034, as built).
        let tip = b.rotary.to_model(
            AxisPosition {
                height: from_height,
                ..at
            },
            a,
        );
        let Some(less) = stock.less else {
            return swept_entry(stock.stock, b.profile, tip, down, travel);
        };
        // Where the record lowers nothing the lines find, the probe is the
        // stock's own, as before the record (decision record 0750).
        let (lines, own) = less.probe(|| swept_lines(stock.stock, b.profile, tip, down, travel));
        if lines == own && !less.under().left_by_earlier_operations() {
            return lines;
        }
        // Lines bound nothing between them: where the record lowered what
        // they find but gives no top over the cutter to bound the rest, the
        // stock's own probe stands.
        if lines != own && !gives_top(stock.stock, b.profile, tip, -down.get()) {
            return own;
        }
        // The lines finding the same does not show that the tallest stock
        // between them is still there: the tops over discs are read with
        // what the record holds taken away, and the stock's own where that
        // gives none.
        let banded =
            banded_entry(stock.stock, b.profile, tip, -down.get(), travel, lines).or_else(|| {
                (lines == own)
                    .then(|| banded_entry(less.under(), b.profile, tip, -down.get(), travel, lines))
                    .flatten()
            });
        return match (lines, banded) {
            (Some(l), Some(e)) => Some(l.min(e)),
            (l, e) => l.or(e),
        };
    }
    let rays = |model: &dyn StockModel| {
        let mut nearest: Option<f64> = None;
        for &(u, v) in &FOOTPRINT {
            let origin = b.rotary.to_model(
                AxisPosition {
                    along: at.along + u * b.tool_radius,
                    across: at.across + v * b.tool_radius,
                    height: from_height,
                },
                a,
            );
            if let Some(d) = model.ray_entry(origin, down, travel) {
                nearest = Some(nearest.map_or(d, |n| n.min(d)));
            }
        }
        nearest
    };
    let Some(less) = stock.less else {
        return rays(stock.stock);
    };
    let (mut nearest, whole) = less.probe(|| rays(stock.stock));
    if nearest != whole {
        let tip = b.rotary.to_model(
            AxisPosition {
                height: from_height,
                ..at
            },
            a,
        );
        // The rays alone bound nothing between them (decision record 0750).
        if !gives_top(stock.stock, b.profile, tip, -down.get()) {
            return whole;
        }
        // A stripe the earlier passes left between two cuts can be thinner
        // than the rays are apart: where the record lowers what they find,
        // the tops over discs of the cutter bound it, as [`swept_entry`]
        // does.
        if let Some(e) = banded_entry(stock.stock, b.profile, tip, -down.get(), travel, nearest) {
            nearest = Some(nearest.map_or(e, |n| n.min(e)));
        }
        // The record only lowers: never higher than the stock's own rays
        // found, as before it (decision 0033 item 6). A loose top over a
        // disc may otherwise stand above them.
        if let (Some(n), Some(w)) = (nearest, whole) {
            nearest = Some(n.max(w));
        }
    }
    nearest
}

/// How much of the cutting radius counts as under the tool where a ramp
/// starts ([`under_tool_entry`]): the ramp starts above the stock within it,
/// and what only the outer quarter meets, as the skin roughing leaves on a
/// wall the pass runs beside, is fed past.
const UNDER_TOOL: f64 = 0.75;

/// [`footprint_entry`] for where a ramp starts: the distance down at which
/// the tool meets material under it, past stock that only its edge passes
/// through or beside (decision record 0770, amending 0543 and 0750; issue
/// #786).
///
/// Stock beside the pass, as the wall of a slot an earlier pass cut or the
/// skin an earlier operation left on a shoulder, can stand far above what
/// the tool's end is to cut. It counts here only where it comes within
/// [`UNDER_TOOL`] of the cutting radius: read along lines, and over discs
/// where the stock gives a top over them, as far out as the record can show
/// a slot of the tool's own width to be cut
/// ([`cut_so_far::LessCut::under_reach`]). What only the tool's edge meets
/// is fed into, not passed at the rapid, which stays above
/// [`footprint_entry`]'s answer.
///
/// Never nearer than that answer in a finishing pass's stock, where it is
/// bounded from the discs as well. In the pass's own stock it comes from a
/// few lines, which a stripe left between two cuts can stand between, so
/// there the lines and discs read here decide, nearer or not.
fn under_tool_entry(
    b: &Builder<'_>,
    stock: View<'_>,
    at: AxisPosition,
    a: Degrees,
    from_height: f64,
    travel: f64,
) -> Option<f64> {
    let whole = footprint_entry(b, stock, at, a, from_height, travel);
    if whole.is_none() && !stock.wide {
        return None;
    }
    // The nearest an answer may be.
    let nearest = whole.filter(|_| !stock.wide).unwrap_or(f64::NEG_INFINITY);
    let up = b.rotary.tool_axis(a).get();
    let Ok(down) = openchuck_types::geometry::UnitVec3::new(-up) else {
        return whole;
    };
    let tip = b.rotary.to_model(
        AxisPosition {
            height: from_height,
            ..at
        },
        a,
    );
    let model: &dyn StockModel = match stock.less {
        Some(less) => less,
        None => stock.stock,
    };
    let within = UNDER_TOOL * b.profile.cutting_radius();
    // The pass's own stock is probed along fewer lines, as its footprint is:
    // what stands between them is bounded from the discs.
    let (rings, rays) = if stock.wide {
        (1, 8)
    } else {
        (SWEPT_RINGS, SWEPT_RAYS)
    };
    let how = Lines {
        radius: within,
        rings,
        rays,
        enough: nearest,
    };
    let cast = || swept_lines_within(model, b.profile, tip, down, travel, &how);
    let (lines, own) = match stock.less {
        Some(less) => less.probe(cast),
        None => (cast(), None),
    };
    // Never nearer than the whole width's answer: nothing more to find.
    if lines.is_some_and(|l| l <= nearest) {
        return whole;
    }
    let bounded = gives_top(model, b.profile, tip, up);
    // Lines bound nothing between them: a record with no top over the cutter
    // to bound the rest does not lower a ramp's start. Where it lowers
    // nothing the lines find in the pass's own stock, that stock's lines
    // stand, as they do before the operation has cut anything.
    if stock.less.is_some() && !bounded && !(stock.wide && lines == own) {
        return whole;
    }
    let discs = bounded
        .then(|| {
            let reach = stock.less.map_or(within, |l| l.under_reach(b.profile));
            banded_entry_in(
                model,
                b.profile,
                tip,
                up,
                travel,
                lines,
                Bands {
                    rise: BAND_RISE,
                    most: MAX_BANDS,
                    spread: 0.0,
                    within: within.min(reach),
                },
            )
        })
        .flatten();
    let under = match (lines, discs) {
        (Some(l), Some(d)) => Some(l.min(d)),
        (l, d) => l.or(d),
    };
    under.map(|d| d.max(nearest))
}

/// Rises first, when needed, so that a move at the tool's height from where
/// it is to above `to` (at angle `a`) clears `stock` along its whole line
/// under the tool's footprint, by the approach distance, as a link does
/// (OP-14; issue #642, decision 0544 item 6). `ceiling` is the retract
/// height, which is above all the stock; the tool never rises above it.
fn clear_traverse(
    b: &mut Builder<'_>,
    stock: View<'_>,
    to: AxisPosition,
    a: Degrees,
    approach: f64,
    ceiling: f64,
) -> Result<()> {
    let from = b.at();
    let reach = (to.along - from.along).hypot(to.across - from.across);
    let step = 0.5 * b.tool_radius;
    if reach <= EPS || step <= 0.0 {
        return Ok(());
    }
    let probe = ceiling.max(from.height);
    let steps = ((reach / step).ceil() as usize).clamp(1, MAX_LINK_SAMPLES);
    let mut top = f64::NEG_INFINITY;
    for k in 0..=steps {
        let f = k as f64 / steps as f64;
        let at = AxisPosition {
            along: from.along + f * (to.along - from.along),
            across: from.across + f * (to.across - from.across),
            height: probe,
        };
        if let Some(d) = footprint_entry(b, stock, at, a, probe, 2.0 * probe.abs() + 1.0) {
            top = top.max(probe - d);
        }
    }
    let needed = top + approach;
    if needed <= from.height + EPS {
        return Ok(());
    }
    if top >= probe - EPS {
        return Err(PathError::refused(
            crate::topic::ENTRY,
            format!(
                "the move to an entry's start would pass through stock that reaches \
             {top:.3} mm from the rotary axis, at or above the retract height of {probe:.3} mm. \
             Raise the setup's clearance, or set Entry to Plunge."
            ),
        )
        .with_setting(crate::params::names::ENTRY));
    }
    b.retract(needed.min(probe))?;
    b.raised_entries += 1;
    Ok(())
}

/// The note on the `count` entries a lead raised before moving across to its
/// start, so that the move clears the stock beside the first cut point
/// (issue #642, decision 0544 item 6).
fn raised_entries_note(count: usize) -> String {
    if count == 1 {
        "1 entry starts higher than the link before it ends, so the move to the entry's start \
         stays clear of the stock beside the first cut point"
            .to_owned()
    } else {
        format!(
            "{count} entries start higher than the links before them end, so the move to each \
             entry's start stays clear of the stock beside the first cut point"
        )
    }
}

/// The most samples one local link is checked at.
const MAX_LINK_SAMPLES: usize = 2_000;

/// Offsets across the tool's footprint, as fractions of its radius, at which
/// the stock is probed under each sample of a link.
const FOOTPRINT: [(f64, f64); 9] = [
    (0.0, 0.0),
    (1.0, 0.0),
    (-1.0, 0.0),
    (0.0, 1.0),
    (0.0, -1.0),
    (0.7, 0.7),
    (0.7, -0.7),
    (-0.7, 0.7),
    (-0.7, -0.7),
];

/// The height for a link from where the tool is to the start of the next
/// pass that is clear of `stock` along the whole straight move, when that is
/// lower than the retract height (OP-14). The tool's tip is held the
/// approach distance above the highest stock under its footprint anywhere
/// on the move: found by lines cast under the footprint at samples half a
/// tool radius apart, and, where the stock gives tops over discs, by reads
/// that cover the whole swept footprint ([`tops_along_link`]), which start
/// from what the lines found. `None` when the link needs the retract height
/// anyway.
fn local_link_height(
    b: &Builder<'_>,
    stock: &dyn StockModel,
    common: &CommonParameters,
    head: &CutPoint,
    link_height: f64,
) -> Option<f64> {
    let from = b.at();
    let to = b.rotary.to_axis(head.tip, head.a);
    let radius = 0.5 * b.tool_radius;
    if radius <= 0.0 {
        return None;
    }
    let reach = (to.along - from.along).hypot(to.across - from.across);
    let turn = (head.a.0 - b.pose.a.0).abs().to_radians() * link_height;
    let steps = (((reach + turn) / radius).ceil() as usize).clamp(1, MAX_LINK_SAMPLES);
    // The lines under the footprint at each sample: stock the tool meets,
    // so a bound below them is no bound, and the reads below start there.
    let mut top = f64::NEG_INFINITY;
    for k in 0..=steps {
        let f = k as f64 / steps as f64;
        let a = Degrees(b.pose.a.0 + f * (head.a.0 - b.pose.a.0));
        let at = AxisPosition {
            along: from.along + f * (to.along - from.along),
            across: from.across + f * (to.across - from.across),
            height: link_height,
        };
        let wide = View {
            stock,
            wide: true,
            less: None,
        };
        if let Some(d) = footprint_entry(b, wide, at, a, link_height, 2.0 * link_height.abs() + 1.0)
        {
            top = top.max(link_height - d);
        }
    }
    let found = top.max(from.height).max(to.height);
    // Where the stock gives tops over discs, the stock between the lines
    // and between the samples too (issue #1236).
    let enough = link_height - common.approach_distance.0 - EPS;
    let tolerance = common.tolerance.get().0;
    let top = tops_along_link(b, stock, head, link_height, steps, found, enough, tolerance)
        .unwrap_or(found);
    let height = top + common.approach_distance.0;
    (height < link_height - EPS).then_some(height)
}

/// How many of the link's parts (half a tool radius each) the first reads of
/// [`tops_along_link`] cover.
const LINK_TOPS_CHUNK: usize = 8;

/// The most reads of the stock [`tops_along_link`] makes for one link; past
/// it, the link is held at the highest read left, which is never lower than
/// the stock (NFR-07: a bounded cost on any input). The highest part is
/// always read further first, so the reads left are about equally fine.
const MAX_LINK_READS: usize = 4_096;

/// The least slack [`tops_along_link`] refines a part to, mm, whatever the
/// tolerance.
const MIN_LINK_SLACK: f64 = 1e-3;

/// The straight link from where the tool is to the start of the next pass,
/// at the link's height: the linear axes and A each move in proportion, as
/// the machine moves them (OP-14).
struct Sweep {
    from: AxisPosition,
    to: AxisPosition,
    /// A at the start and at the end, degrees.
    a: (f64, f64),
    height: f64,
    /// The tool's cutting radius.
    radius: f64,
    /// How far the tool's axis moves along and across the rotary axis.
    shift: f64,
    /// How far A turns, radians; zero over a stock the same at every angle
    /// of A ([`StockModel::turns_unchanged`]), where the turn changes nothing
    /// under the tool.
    turn: f64,
    /// The furthest any stock stands from the rotary axis.
    reach: f64,
    /// How much wider than asked the stock reads its discs.
    margin: f64,
}

impl Sweep {
    fn new(b: &Builder<'_>, stock: &dyn StockModel, head: &CutPoint, height: f64) -> Self {
        let from = b.at();
        let to = b.rotary.to_axis(head.tip, head.a);
        let turn = if stock.turns_unchanged() {
            0.0
        } else {
            (head.a.0 - b.pose.a.0).abs().to_radians()
        };
        Self {
            from,
            to,
            a: (b.pose.a.0, head.a.0),
            height,
            radius: b.tool_radius,
            shift: (to.along - from.along).hypot(to.across - from.across),
            turn,
            // The assembly refuses a stock that reaches the link's height.
            reach: stock.max_radius().map_or(height, |r| r.min(height)),
            margin: stock.top_over_disc_margin().max(0.0),
        }
    }

    /// The highest any stock stands, along the tool's axis from the rotary
    /// axis, that the tool meets anywhere on the link between fractions `f0`
    /// and `f1` of it, taking the tool as flat at its tip within its radius:
    /// never lower than the stock it bounds. Also how much the bound may
    /// exceed that stock. `None` where the stock gives no tops.
    ///
    /// The read is the disc about the tool's axis at the middle of the part,
    /// at the middle of the part's turn. Every other position of the part
    /// is that one shifted by at most half the part's shift and turned about
    /// the rotary axis by at most half its turn, `phi`; a turn carries a
    /// point no further from the rotary axis than `reach` by at most
    /// `reach * phi`. So a point within the tool's radius at any position of
    /// the part lies within the radius widened by `widen` at the middle. A
    /// turn by `psi` is about the rotary axis, so it takes a point at height
    /// `h` and `w` across the rotary axis, in the middle position's frame, to
    /// a height of `h cos psi + w sin psi` in the turned position, which is
    /// at most `h + |w| phi` where `h` is not negative. A point within the
    /// widened radius of the middle position's axis, which is `at.across`
    /// across the rotary axis, has `|w|` no more than `|at.across|` and the
    /// widened radius: that, times `phi`, is the lift added.
    fn part_top(
        &self,
        rotary: &RotaryMapping,
        stock: &dyn StockModel,
        f0: f64,
        f1: f64,
    ) -> Option<(f64, f64)> {
        let f = 0.5 * (f0 + f1);
        let half = 0.5 * (f1 - f0);
        let phi = half * self.turn;
        let widen = half * self.shift + self.reach * phi;
        let a = Degrees(self.a.0 + f * (self.a.1 - self.a.0));
        let at = AxisPosition {
            along: self.from.along + f * (self.to.along - self.from.along),
            across: self.from.across + f * (self.to.across - self.from.across),
            height: self.height,
        };
        let lift = (self.radius + widen + at.across.abs()) * phi;
        let centre = rotary.to_model(at, a);
        let radius = (self.radius + widen - self.margin).max(0.0);
        let top = stock.top_over_disc(centre, rotary.tool_axis(a), radius)?;
        if top.is_nan() {
            return None;
        }
        // The bound on a turned point's height holds where it is not
        // negative; nothing stands lower than the rotary axis to matter.
        // No stock stands further from the rotary axis than `reach`, so none
        // stands higher along any axis through it, however A turns.
        let top = if top == f64::NEG_INFINITY {
            top
        } else {
            ((self.height + top).max(0.0) + lift).min(self.reach)
        };
        Some((top, widen + lift))
    }
}

/// The highest stock under the tool's footprint anywhere on the straight
/// link from where the tool is to `head` at `link_height`, as a height from
/// the rotary axis along the tool's axis, from the tops over discs of the
/// stock ([`StockModel::top_over_disc`]); no lower than `ends`, stock
/// already found under the tool or the ends of the link, which no part read
/// at or below it can raise. `None` when the stock gives no tops.
///
/// Stock that earlier operations left is not convex: between the blades of
/// a blisk, roughing and swarf leave stock of an irregular shape, and a
/// column of it can stand between lines cast under the footprint, or
/// between two samples, where the rapid would cut it (issue #1236). Each
/// read here bounds a part of the move outright ([`Sweep::part_top`]). Like
/// the lines, a read takes the footprint as flat at the tip, so it never
/// finds the stock lower than the tool meets it. The disc is read narrower
/// by the stock's margin ([`StockModel::top_over_disc_margin`]): the
/// simulation cuts a column only where the cutter meets its centre line
/// (issue #801).
///
/// The link is read in parts of `LINK_TOPS_CHUNK` of its `steps` first, and
/// the part that reads highest is halved and its halves read, until that
/// part is within the tolerance: its read is no more than the tolerance
/// above stock known to be there (`ends`), or wider and higher than the
/// stock it bounds by no more than the tolerance. Every part left reads no
/// higher, so its read is the answer. So a wall the tool passes beside does
/// not raise the link, and a turn over stock that the turn leaves the same
/// does not either (beyond the tolerance). Once the highest part within
/// the tolerance reaches `enough`, the link goes to the retract height
/// anyway. Past [`MAX_LINK_READS`] the highest read left is the answer,
/// above the stock by at most that part's widening and lift. The parts are
/// taken highest first, the earlier along the link of two that read the
/// same, on one thread, so the answer is the same on every run (GC-07,
/// NFR-06).
#[allow(clippy::too_many_arguments)]
fn tops_along_link(
    b: &Builder<'_>,
    stock: &dyn StockModel,
    head: &CutPoint,
    link_height: f64,
    steps: usize,
    ends: f64,
    enough: f64,
    tolerance: f64,
) -> Option<f64> {
    if ends >= enough {
        return Some(ends);
    }
    let sweep = Sweep::new(b, stock, head, link_height);
    let slack = tolerance.max(MIN_LINK_SLACK);
    let steps = steps.max(1);
    let mut reads = 0_usize;
    let mut parts = std::collections::BinaryHeap::new();
    let mut read = |f0: f64, f1: f64, parts: &mut std::collections::BinaryHeap<LinkPart>| {
        let (top, over) = sweep.part_top(&b.rotary, stock, f0, f1)?;
        reads += 1;
        parts.push(LinkPart { top, over, f0, f1 });
        Some(reads)
    };
    for k in (0..steps).step_by(LINK_TOPS_CHUNK) {
        let end = (k + LINK_TOPS_CHUNK).min(steps);
        read(
            k as f64 / steps as f64,
            end as f64 / steps as f64,
            &mut parts,
        )?;
    }
    let mut done = 0;
    while let Some(part) = parts.pop() {
        if part.top <= ends + slack || part.over <= slack || done >= MAX_LINK_READS {
            return Some(part.top.max(ends));
        }
        let mid = 0.5 * (part.f0 + part.f1);
        read(part.f0, mid, &mut parts)?;
        done = read(mid, part.f1, &mut parts)?;
    }
    Some(ends)
}

/// A part of a link read by [`tops_along_link`], from fraction `f0` to `f1`
/// of it: its read and how much the read may exceed the stock. Ordered by
/// its read, then the earlier part first.
struct LinkPart {
    top: f64,
    over: f64,
    f0: f64,
    f1: f64,
}

impl PartialEq for LinkPart {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for LinkPart {}

impl PartialOrd for LinkPart {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for LinkPart {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.top
            .total_cmp(&other.top)
            .then_with(|| other.f0.total_cmp(&self.f0))
    }
}

/// The stock pass `i` sees.
fn view<'a>(stocks: &'a [Option<PassStock>], i: usize, input: &'a StrategyInput<'a>) -> View<'a> {
    match stocks.get(i).and_then(Option::as_ref) {
        Some(s) => View {
            stock: s.0.as_ref(),
            wide: true,
            less: None,
        },
        None => View {
            stock: input.stock,
            wide: false,
            less: None,
        },
    }
}

/// Splits each roughing pass (one that carries its stock and has no
/// rapids) round every stretch of it that turns at least a whole turn within
/// the nub's radius of the rotary axis where the part leaves nothing round
/// the axis (decision 0543 section 4, point 3), so that stretch becomes a
/// pass of its own, which the assembly plunges as a nub. Roughing in Rings
/// joins a whole layer into one pass, so a nub past the part's end is a
/// stretch of a pass, not a pass.
#[allow(clippy::too_many_arguments)]
fn split_nubs(
    b: &Builder<'_>,
    input: &StrategyInput<'_>,
    entry: &entry::Entry<'_>,
    placed: &mut Vec<Vec<CutPoint>>,
    stocks: &mut Vec<Option<PassStock>>,
    rapids: &mut Vec<Vec<usize>>,
    plunge_fed: &mut Vec<Vec<usize>>,
    helical_starts: &mut Vec<bool>,
    low_links: &mut Vec<bool>,
    turns_above: &mut Vec<Option<f64>>,
) {
    let radius = entry.nub_radius();
    let mut out = (
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let passes = std::mem::take(placed);
    for (i, points) in passes.into_iter().enumerate() {
        let stock = stocks.get(i).cloned().flatten();
        let pass_rapids = rapids.get(i).cloned().unwrap_or_default();
        let fed = plunge_fed.get(i).cloned().unwrap_or_default();
        let helical = helical_starts.get(i).copied().unwrap_or(false);
        let low = low_links.get(i).copied().unwrap_or(false);
        let turn_above = turns_above.get(i).copied().flatten();
        let mut pieces: Vec<Vec<CutPoint>> = Vec::new();
        // A pass with rapids or plunge-fed points (decision 0547) keeps its
        // indices as they are: it is not split.
        if stock.is_some() && pass_rapids.is_empty() && fed.is_empty() {
            let inside: Vec<bool> = points
                .iter()
                .map(|p| {
                    let q = b.rotary.to_axis(p.tip, p.a);
                    q.across.hypot(q.height) <= radius + EPS
                })
                .collect();
            let mut start = 0;
            let mut k = 0;
            while k < points.len() {
                if !inside.get(k).copied().unwrap_or(false) {
                    k += 1;
                    continue;
                }
                let mut end = k;
                while inside.get(end + 1).copied().unwrap_or(false) {
                    end += 1;
                }
                let run = points.get(k..=end).unwrap_or_default();
                let turned = run
                    .windows(2)
                    .map(|w| match w {
                        [p, q] => (q.a.0 - p.a.0).abs(),
                        _ => 0.0,
                    })
                    .sum::<f64>();
                if turned >= 360.0 - 1e-6 && entry.nub(b, input, true, run).is_some() {
                    if k > start {
                        pieces.push(points.get(start..k).unwrap_or_default().to_vec());
                    }
                    pieces.push(run.to_vec());
                    start = end + 1;
                }
                k = end + 1;
            }
            if start > 0 && start < points.len() {
                pieces.push(points.get(start..).unwrap_or_default().to_vec());
            }
        }
        if pieces.is_empty() {
            out.0.push(points);
            out.1.push(stock);
            out.2.push(pass_rapids);
            out.3.push(helical);
            out.4.push(low);
            out.5.push(fed);
            out.6.push(turn_above);
        } else {
            for (n, piece) in pieces.into_iter().enumerate() {
                out.0.push(piece);
                out.1.push(stock.clone());
                out.2.push(Vec::new());
                out.3.push(helical && n == 0);
                out.4.push(low);
                out.5.push(Vec::new());
                out.6.push(turn_above);
            }
        }
    }
    (
        *placed,
        *stocks,
        *rapids,
        *helical_starts,
        *low_links,
        *plunge_fed,
        *turns_above,
    ) = out;
}

/// Passes named for a note (decision 0536; the grouping of #600): "pass 3",
/// "passes 3, 5 and 7", or for many "52 passes, from pass 3 to pass 98 (3,
/// 5, 7 ... 94, 96, 98)", so one note per operation stays short. `passes`
/// are indices from 0; the names count from 1. Every message that lists
/// passes names them so, in the pathing library and the application alike
/// (decision record 0644).
pub fn passes_named(passes: &[usize]) -> String {
    let names: Vec<String> = passes.iter().map(|p| (p + 1).to_string()).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => format!("pass {one}"),
        [rest @ .., last] if names.len() <= 6 => {
            format!("passes {} and {last}", rest.join(", "))
        }
        _ => {
            let head = names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            let tail = names
                .iter()
                .skip(names.len() - 3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "{} passes, from pass {} to pass {} ({head} ... {tail})",
                names.len(),
                names.first().cloned().unwrap_or_default(),
                names.last().cloned().unwrap_or_default()
            )
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::stock::AcceptAll;
    use openchuck_types::machine::MachineProfile;
    use openchuck_types::tool::{Tool, ToolShape};
    use openchuck_types::units::{FeedRate, RotaryFeedRate};

    fn point(x: f64, height: f64, a: f64, contact: Point3) -> CutPoint {
        let rotary = RotaryMapping::of_profile(&MachineProfile::example_x_rotary());
        CutPoint {
            tip: rotary.to_model(
                AxisPosition {
                    along: x,
                    across: 0.0,
                    height,
                },
                Degrees(a),
            ),
            a: Degrees(a),
            contact,
        }
    }

    /// A pass the Thorough gouge check proved move by move keeps every
    /// point at a wall: merging the micro-moves there into one move would
    /// emit a move the check did not prove. Another pass's are merged, as
    /// before (decision record 0050; decision record 0729, the review of 2
    /// Dec 2026 on `c7fa6a09`, the wall-thinning finding).
    #[test]
    fn req_op_12_a_proven_pass_keeps_its_moves_at_a_wall() {
        let rotary = RotaryMapping::of_profile(&MachineProfile::example_x_rotary());
        // The bisection cascade into a climb, as path fitting leaves it:
        // steps halving towards A 10, then the climb from 5 to 8.5 mm.
        let on = |height: f64, a: f64| {
            let tip = rotary.to_model(
                AxisPosition {
                    along: 0.0,
                    across: 0.0,
                    height,
                },
                Degrees(a),
            );
            CutPoint {
                tip,
                a: Degrees(a),
                contact: tip,
            }
        };
        let mut points = vec![on(5.0, 0.0), on(5.0, 5.0)];
        let (mut a, mut step) = (5.0, 2.5);
        while step > 0.004 {
            a += step;
            points.push(on(5.0, a));
            step /= 2.0;
        }
        points.push(on(8.5, 10.0));
        points.push(on(8.5, 15.0));
        let pass = |proven: bool| Pass {
            points: points.clone(),
            proven,
            ..Pass::default()
        };
        let merged = points_kept(&rotary, &pass(false), points.clone(), 0.01, 0.004);
        assert!(merged.len() < points.len(), "{}", merged.len());
        assert_eq!(
            points_kept(&rotary, &pass(true), points.clone(), 0.01, 0.004),
            points
        );
    }

    #[test]
    fn req_op_11_the_ramp_note_names_the_bound_of_the_deepest_back_and_forth_ramp() {
        // Decision 0695, Q9: the note names what held the
        // deepest back-and-forth ramp; a ramp round a whole ring has no
        // such bound and is named only by its depth.
        use entry::DepthBound;
        let back = |pass, depth, bound, limit| RampLoad {
            pass,
            angle: 3.0,
            legs: Some(10),
            turns: None,
            depth,
            bound: Some((bound, limit)),
        };
        let ring = |pass, depth| RampLoad {
            pass,
            angle: 3.0,
            legs: None,
            turns: Some(2.0),
            depth,
            bound: None,
        };
        let note = ramp_load_note(&[back(0, 0.4, DepthBound::Setting, 0.4)]).unwrap();
        assert_eq!(
            note,
            "1 pass is ramped at 3.00 degrees along the tip's path, back and forth in up to 10 \
             legs; the deepest depth per traverse is 0.400 mm, at pass 1, within the Largest \
             depth per traverse setting (0.400 mm)"
        );
        let note = ramp_load_note(&[
            back(0, 0.9, DepthBound::ToolRadius, 1.5),
            back(1, 1.2, DepthBound::OneTurn, 1.2),
            ring(2, 4.7),
        ])
        .unwrap();
        assert!(
            note.ends_with(
                "the deepest depth per traverse is 4.700 mm, at pass 3, and back and forth \
                 1.200 mm, at pass 2, within one turn round the part (1.200 mm)"
            ),
            "{note}"
        );
        let note = ramp_load_note(&[back(0, 0.2, DepthBound::ToolLoadLimit, 0.2)]).unwrap();
        assert!(
            note.ends_with("within the tool-load limit (0.200 mm)"),
            "{note}"
        );
        // CodeRabbit on #930: a ramp that follows its pass's own steep drop
        // deeper than its bound is not said to be within it.
        let note = ramp_load_note(&[back(0, 8.017, DepthBound::ToolRadius, 1.5)]).unwrap();
        assert!(
            note.ends_with(
                "the deepest depth per traverse is 8.017 mm, at pass 1, more than the tool \
                 radius (1.500 mm), as it follows its pass's own steep drop"
            ),
            "{note}"
        );
        let note = ramp_load_note(&[ring(0, 1.976)]).unwrap();
        assert!(
            note.ends_with("the deepest depth per traverse is 1.976 mm, at pass 1"),
            "{note}"
        );
    }

    #[test]
    fn req_op_11_req_nfr_07_one_note_names_many_passes_shortly() {
        // One note per operation, as the feed-limit summary of #600: a few
        // passes by name, many as a count with the first and last.
        assert_eq!(passes_named(&[2]), "pass 3");
        assert_eq!(passes_named(&[2, 4, 6]), "passes 3, 5 and 7");
        let many: Vec<usize> = (0..50).map(|k| 2 * k + 2).collect();
        assert_eq!(
            passes_named(&many),
            "50 passes, from pass 3 to pass 101 (3, 5, 7 ... 97, 99, 101)"
        );
    }
    #[test]
    fn req_op_13_contact_smoothing_stops_at_a_wall_step() {
        // Three points at the foot of a wall, three on top, the contact
        // jumping 5 mm between them.
        let low = Point3::new(0.0, 0.0, 5.0);
        let high = Point3::new(1.5, 0.0, 10.0);
        let points: Vec<CutPoint> = (0..6)
            .map(|i| {
                let up = i >= 3;
                let c = if up { high } else { low };
                point(f64::from(i) * 0.1, if up { 8.5 } else { 5.0 }, 0.0, c)
            })
            .collect();
        let rotary = RotaryMapping::of_profile(&MachineProfile::example_x_rotary());
        let across = smoothed_contacts(&rotary, &points);
        let stopped = smoothed_contacts_between(&rotary, &points, &[3]);
        // Smoothed across the wall, the moves beside it share its jump;
        // stopped at it, they keep their own contact and the wall step has
        // the whole jump.
        assert!(across[2].distance(across[1]) > 0.5);
        for (c, expected) in stopped.iter().zip([low, low, low, high, high, high]) {
            assert!(c.distance(expected) < 1e-9, "{c:?} against {expected:?}");
        }
    }

    #[test]
    fn req_op_13_contact_smoothing_follows_each_tip_whatever_the_spacing() {
        // Points round the axis 5 degrees apart with one more at 12.5
        // degrees, as path fitting adds one between two seeds (decision
        // record 0115), each touching the surface 0.3 mm below its tip.
        // Averaging the contact positions would pull the points either side
        // of the odd one 1.5 degrees towards it, and the short moves beside
        // it would carry a contact path 60 % longer than the tip's (OI-331:
        // a third slower than programmed on the groove reference job).
        let rotary = RotaryMapping::of_profile(&MachineProfile::example_x_rotary());
        let points: Vec<CutPoint> = [0.0, 5.0, 10.0, 12.5, 15.0, 20.0, 25.0]
            .into_iter()
            .map(|a| {
                let p = point(0.0, 10.0, a, Point3::ORIGIN);
                let contact = p.tip + rotary.tool_axis(Degrees(a)).get() * -0.3;
                CutPoint { contact, ..p }
            })
            .collect();
        let smoothed = smoothed_contacts(&rotary, &points);
        for (p, c) in points.iter().zip(&smoothed) {
            assert!(
                c.distance(p.contact) < 1e-9,
                "A {}: smoothed contact {c:?} against {:?}",
                p.a.0,
                p.contact
            );
        }
    }

    #[test]
    fn req_op_13_a_controller_that_counts_a_in_the_feed_word_keeps_it_within_the_limit() {
        // The ball rolls round a corner 18 mm from the axis: A turns 10
        // degrees at its limit while X moves 0.01 mm. The Makera Z1 counts
        // 10 * (2 pi 18 + 30) / 360 = 3.97 mm for that A, so at A's limit
        // (1/6 s) its F word would be 1430 against 1200 (decision record
        // 0076; lane Z found F1426 on the corpus box, OI-236).
        let machine = MachineProfile::example_x_rotary();
        let rotary = RotaryMapping::of_profile(&machine);
        let profile = Tool {
            shape: ToolShape::BallEnd,
            diameter: openchuck_types::units::Millimetres(3.0),
            flute_length: openchuck_types::units::Millimetres(8.0),
            overall_length: openchuck_types::units::Millimetres(40.0),
            shank_diameter: openchuck_types::units::Millimetres(3.0),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap();
        let from = point(5.0, 18.0, 0.0, Point3::ORIGIN);
        let to = point(5.01, 18.0, 10.0, Point3::ORIGIN);
        let mut feeds = machine.max_feeds;
        (feeds.linear, feeds.z, feeds.rotary) =
            (FeedRate(1200.0), FeedRate(600.0), RotaryFeedRate(3600.0));
        let time = |rule: RotaryInFeed, from: &CutPoint, to: &CutPoint| {
            let mut b = Builder {
                rotary,
                tool_radius: 1.5,
                profile: &profile,
                max_feeds: MaxFeeds {
                    rotary_in_feed: rule,
                    ..feeds
                },
                collision: &AcceptAll,
                pose: ToolPose {
                    tip: from.tip,
                    axis: rotary.tool_axis(from.a),
                    a: from.a,
                },
                contact: from.tip,
                segments: Vec::new(),
                notes: Vec::new(),
                raised_entries: 0,
                steep_ramps: Vec::new(),
                fallback_plunges: Vec::new(),
                ramp_loads: Vec::new(),
                steepened_ramps: Vec::new(),
                nubs: Vec::new(),
                reversed_ramps: Vec::new(),
                on_axis_ramps: Vec::new(),
                straight_plunges: Vec::new(),
            };
            let end = b.pose(to.tip, to.a);
            // A contact feed far above the limits, so the axes set the time.
            b.push(MoveKind::Cutting, end, Some(to.tip), Some(FeedRate(1.0e6)))
                .unwrap();
            b.segments[0].duration.0
        };
        let makera_f = |seconds: f64| {
            let p = std::f64::consts::TAU * 18.0 + 30.0;
            60.0 * (10.0 * p / 360.0) / seconds
        };
        // Counted separately, A's limit sets the time and the Z1's F is over.
        // The turn is timed as written, up to 0.001 degree further (decision
        // record 0647).
        let separate = time(RotaryInFeed::Separate, &from, &to);
        assert!(
            (separate - 60.0 * (10.0 + WRITTEN_A_ALLOWANCE) / 3600.0).abs() < 1e-12,
            "{separate}"
        );
        assert!(makera_f(separate) > 1400.0, "F{:.1}", makera_f(separate));
        // Counted as the Z1 does, the move is slowed until it is within.
        let makera = time(RotaryInFeed::Makera, &from, &to);
        let f = makera_f(makera);
        assert!(f <= 1200.0 && f > 1199.0, "F{f:.3}");
        // An A-only move is held to A's own limit, as before: the Z1 counts
        // at most a full degree's millimetre for it.
        let a_only = point(5.0, 18.0, 10.0, Point3::ORIGIN);
        let seconds = time(RotaryInFeed::Makera, &from, &a_only);
        assert!((seconds - separate).abs() < 1e-12, "{seconds}");
    }

    /// A fed turn of A held to A's own limit is timed for A written to three
    /// decimals: each end may round half a unit up, so the written turn can
    /// be 0.001 degree longer than the exact one. Timed for the exact turn,
    /// the F word the post works out from the written A went over the limit:
    /// on the Z1's 1800 deg/min, an edge-following engraving wrote `F1802.2`
    /// on LinuxCNC, a gate 1 failure (GC-09, OP-13; decision records 0076
    /// and 0647).
    #[test]
    fn req_gc_09_req_op_13_a_turn_at_a_s_limit_stays_within_it_as_written() {
        let machine = MachineProfile::example_x_rotary();
        let rotary = RotaryMapping::of_profile(&machine);
        let profile = Tool {
            shape: ToolShape::BallEnd,
            diameter: openchuck_types::units::Millimetres(3.0),
            flute_length: openchuck_types::units::Millimetres(8.0),
            overall_length: openchuck_types::units::Millimetres(40.0),
            shank_diameter: openchuck_types::units::Millimetres(3.0),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap();
        let limit = 1800.0;
        let mut feeds = machine.max_feeds;
        feeds.rotary = RotaryFeedRate(limit);
        // Written to three decimals, A goes from 0.000 to 0.401: 0.401
        // degree written for 0.4002 turned.
        let (a0, a1) = (0.0004, 0.4006);
        let written = 0.401;
        for rule in [RotaryInFeed::Separate, RotaryInFeed::Makera] {
            let from = point(5.0, 12.0, a0, Point3::ORIGIN);
            let to = point(5.0, 12.0, a1, Point3::ORIGIN);
            let mut b = Builder {
                rotary,
                tool_radius: 1.5,
                profile: &profile,
                max_feeds: MaxFeeds {
                    rotary_in_feed: rule,
                    ..feeds
                },
                collision: &AcceptAll,
                pose: ToolPose {
                    tip: from.tip,
                    axis: rotary.tool_axis(from.a),
                    a: from.a,
                },
                contact: from.tip,
                segments: Vec::new(),
                notes: Vec::new(),
                raised_entries: 0,
                steep_ramps: Vec::new(),
                fallback_plunges: Vec::new(),
                ramp_loads: Vec::new(),
                steepened_ramps: Vec::new(),
                nubs: Vec::new(),
                reversed_ramps: Vec::new(),
                on_axis_ramps: Vec::new(),
                straight_plunges: Vec::new(),
            };
            let end = b.pose(to.tip, to.a);
            // A contact feed far above the limits, so A's limit sets the time.
            b.push(MoveKind::Cutting, end, Some(to.tip), Some(FeedRate(1.0e6)))
                .unwrap();
            let seconds = b.segments[0].duration.0;
            // The written turn over the move's time is A's rate as written.
            let rate = 60.0 * written / seconds;
            assert!(rate <= limit, "{rule:?}: A at {rate:.2} deg/min");
            // And the allowance is no more than the rounding.
            assert!(rate > limit * 0.999, "{rule:?}: A at {rate:.2} deg/min");
        }
    }

    /// Issue #600: a turn of A with the contact point at the rotary axis
    /// barely moves the contact point, so the feed there is about zero. The
    /// note says it is such a turn and that the rotary axis's limit sets its
    /// time, never "the contact feed is 0.0 mm/min", and it is not a
    /// feed-limit note a host would summarise as one.
    #[test]
    fn req_op_13_req_ui_12_a_turn_at_the_rotary_axis_never_reads_as_a_feed_of_zero() {
        let machine = MachineProfile::example_x_rotary();
        let rotary = RotaryMapping::of_profile(&machine);
        let profile = Tool {
            shape: ToolShape::BallEnd,
            diameter: openchuck_types::units::Millimetres(3.0),
            flute_length: openchuck_types::units::Millimetres(8.0),
            overall_length: openchuck_types::units::Millimetres(40.0),
            shank_diameter: openchuck_types::units::Millimetres(3.0),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap();
        // The tip on the rotary axis, turning A by 30 degrees.
        let from = point(4.0, 0.0, 0.0, Point3::ORIGIN);
        let to = point(4.0, 0.0, 30.0, Point3::ORIGIN);
        let mut b = Builder {
            rotary,
            tool_radius: 1.5,
            profile: &profile,
            max_feeds: machine.max_feeds,
            collision: &AcceptAll,
            pose: ToolPose {
                tip: from.tip,
                axis: rotary.tool_axis(from.a),
                a: from.a,
            },
            contact: Point3::ORIGIN,
            segments: Vec::new(),
            notes: Vec::new(),
            raised_entries: 0,
            steep_ramps: Vec::new(),
            fallback_plunges: Vec::new(),
            ramp_loads: Vec::new(),
            steepened_ramps: Vec::new(),
            nubs: Vec::new(),
            reversed_ramps: Vec::new(),
            on_axis_ramps: Vec::new(),
            straight_plunges: Vec::new(),
        };
        let end = b.pose(to.tip, to.a);
        b.push(
            MoveKind::Cutting,
            end,
            Some(Point3::ORIGIN),
            Some(FeedRate(500.0)),
        )
        .unwrap();
        assert_eq!(b.notes.len(), 1, "{:?}", b.notes);
        let text = &b.notes[0].text;
        assert!(!text.contains(" 0.0 mm/min"), "{text}");
        assert!(
            !text.starts_with("the machine's feed limits slow"),
            "{text}"
        );
        assert!(
            text.contains("A turns with the contact point at the rotary axis during this move"),
            "{text}"
        );
        assert!(text.contains("500.0 mm/min"), "{text}");
        assert!(!b.notes[0].is_warning());
    }

    /// Issue #929: on the Makera Z1 a simultaneous finishing move climbs
    /// 0.042 mm in Z while A turns 0.005 degree, 21.8 mm from the axis, and Y
    /// changes by 0.0011 mm. The post writes A to three decimals and works
    /// XYZ out at that A, which moves the point by up to `r` times half a
    /// unit of A at each end: here both ends' Y are written `-4.871`, so the
    /// block changes only Z and A, and gate 1 holds its F word to Z's limit.
    /// Timed for the linear limit because Y changed by more than a written
    /// unit, the move's Z term had no written allowance and the F word came
    /// out 0.14 % over Z's limit (`F650.9` against 650 on the reporter's
    /// machine). Written as the post writes it, the F word stays within the
    /// limit the checker applies (OP-13, GC-04, GC-08, GC-09, GC-10).
    /// Issue #940 (OI-2216): a fed move whose time Z's limit sets, written
    /// to three decimals, can have a longer Z change than its exact one, so
    /// Z went over its limit as written (up to 1.24 % in the reference jobs).
    /// Each axis's own term is timed for the change as written, as the line
    /// is: here the exact change is 0.07002 mm, written 0.071 mm.
    #[test]
    fn req_op_13_req_gc_08_a_z_limited_move_stays_within_z_s_limit_as_written() {
        let machine = MachineProfile::example_x_rotary();
        let rotary = RotaryMapping::of_profile(&machine);
        let profile = Tool {
            shape: ToolShape::BallEnd,
            diameter: openchuck_types::units::Millimetres(3.0),
            flute_length: openchuck_types::units::Millimetres(8.0),
            overall_length: openchuck_types::units::Millimetres(40.0),
            shank_diameter: openchuck_types::units::Millimetres(3.0),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap();
        let (linear, z) = (1200.0, 600.0);
        let mut feeds = machine.max_feeds;
        (feeds.linear, feeds.z) = (FeedRate(linear), FeedRate(z));
        for counting in [RotaryInFeed::Separate, RotaryInFeed::Makera] {
            feeds.rotary_in_feed = counting;
            // A at a written value, so writing A moves no end.
            let a = 30.0;
            let start = AxisPosition {
                along: 10.0,
                across: 0.0,
                height: 9.671_49,
            };
            let end = AxisPosition {
                along: 10.05,
                across: 0.0,
                height: 9.741_51,
            };
            let (from, to) = (
                rotary.to_model(start, Degrees(a)),
                rotary.to_model(end, Degrees(a)),
            );
            let mut b = Builder {
                rotary,
                tool_radius: 1.5,
                profile: &profile,
                max_feeds: feeds,
                collision: &AcceptAll,
                pose: ToolPose {
                    tip: from,
                    axis: rotary.tool_axis(Degrees(a)),
                    a: Degrees(a),
                },
                contact: from,
                segments: Vec::new(),
                notes: Vec::new(),
                raised_entries: 0,
                steep_ramps: Vec::new(),
                fallback_plunges: Vec::new(),
                ramp_loads: Vec::new(),
                steepened_ramps: Vec::new(),
                nubs: Vec::new(),
                reversed_ramps: Vec::new(),
                on_axis_ramps: Vec::new(),
                straight_plunges: Vec::new(),
            };
            let pose = b.pose(to, Degrees(a));
            // A contact feed far above the limits, so the axes set the time.
            b.push(MoveKind::Cutting, pose, Some(to), Some(FeedRate(1.0e6)))
                .unwrap();
            let seconds = b.segments[0].duration.0;
            let round = |v: f64| (v * 1000.0).round() / 1000.0;
            let (q0, q1) = (
                rotary.to_axis(from, Degrees(a)),
                rotary.to_axis(to, Degrees(a)),
            );
            let written = |q: AxisPosition| [round(q.along), round(q.across), round(q.height)];
            let (w0, w1) = (written(q0), written(q1));
            let dz = (w1[2] - w0[2]).abs();
            assert!((dz - 0.071).abs() < 1e-9, "{w0:?} to {w1:?}");
            // Each axis's own rate, as written, over the move's time.
            for (i, limit) in [(0, linear), (1, linear), (2, z)] {
                let rate = 60.0 * (w1[i] - w0[i]).abs() / seconds;
                assert!(
                    rate <= limit * (1.0 + 1e-9),
                    "{counting:?}: axis {i} written at {rate:.3} mm/min against {limit} ({seconds} s)"
                );
            }
        }
    }

    #[test]
    fn req_op_13_req_gc_08_a_move_whose_y_change_rounds_away_with_a_stays_within_z_s_limit() {
        let machine = MachineProfile::example_x_rotary();
        let rotary = RotaryMapping::of_profile(&machine);
        let profile = Tool {
            shape: ToolShape::BallEnd,
            diameter: openchuck_types::units::Millimetres(3.0),
            flute_length: openchuck_types::units::Millimetres(8.0),
            overall_length: openchuck_types::units::Millimetres(40.0),
            shank_diameter: openchuck_types::units::Millimetres(3.0),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap();
        let (linear, z, a_limit) = (1200.0, 600.0, 1800.0);
        let mut feeds = machine.max_feeds;
        (feeds.linear, feeds.z, feeds.rotary) =
            (FeedRate(linear), FeedRate(z), RotaryFeedRate(a_limit));
        feeds.rotary_in_feed = RotaryInFeed::Makera;
        // The reporter's move, in the axis frame (the instrumented values).
        let end = AxisPosition {
            along: 63.1017,
            across: -4.8705,
            height: 21.2989,
        };
        let start = AxisPosition {
            along: end.along - 0.000018,
            across: end.across - 0.001096,
            height: end.height - 0.041942,
        };
        let (a0, a1) = (32_328.342_4, 32_328.342_4 + 0.005_372);
        let at = |p: AxisPosition, a: f64| CutPoint {
            tip: rotary.to_model(p, Degrees(a)),
            a: Degrees(a),
            contact: rotary.to_model(p, Degrees(a)),
        };
        let (from, to) = (at(start, a0), at(end, a1));
        let mut b = Builder {
            rotary,
            tool_radius: 1.5,
            profile: &profile,
            max_feeds: feeds,
            collision: &AcceptAll,
            pose: ToolPose {
                tip: from.tip,
                axis: rotary.tool_axis(from.a),
                a: from.a,
            },
            contact: from.tip,
            segments: Vec::new(),
            notes: Vec::new(),
            raised_entries: 0,
            steep_ramps: Vec::new(),
            fallback_plunges: Vec::new(),
            ramp_loads: Vec::new(),
            steepened_ramps: Vec::new(),
            nubs: Vec::new(),
            reversed_ramps: Vec::new(),
            on_axis_ramps: Vec::new(),
            straight_plunges: Vec::new(),
        };
        let pose = b.pose(to.tip, to.a);
        // A contact feed far above the limits, so the axes set the time.
        b.push(MoveKind::Cutting, pose, Some(to.tip), Some(FeedRate(1.0e6)))
            .unwrap();
        let seconds = b.segments[0].duration.0;
        // Written as the post writes it: A to three decimals, then XYZ at
        // that A, to three decimals.
        let round = |v: f64| (v * 1000.0).round() / 1000.0;
        let written = |p: &CutPoint| {
            let a = round(p.a.0);
            let q = rotary.to_axis(p.tip, Degrees(a));
            ([round(q.along), round(q.across), round(q.height)], a)
        };
        let ((w0, wa0), (w1, wa1)) = (written(&from), written(&to));
        // The reporter's blocks: `Y-4.871 Z21.257 A32328.342` then
        // `Z21.299 A32328.348`.
        assert_eq!((w0, wa0), ([63.102, -4.871, 21.257], 32_328.342));
        assert_eq!((w1, wa1), ([63.102, -4.871, 21.299], 32_328.348));
        // Gate 1's limit for the block: linear if X or Y is written to
        // change, else Z's (openchuck-gcode `FeedLimits::for_move`).
        let moved = |i: usize| (w1[i] - w0[i]).abs() > 1e-9;
        assert!(!moved(0) && !moved(1) && moved(2), "{w0:?} to {w1:?}");
        let limit = z;
        // The Z1's F word: the longer of the line and A's travel round the
        // part over the move's time (decision record 0007).
        let line =
            ((w1[0] - w0[0]).powi(2) + (w1[1] - w0[1]).powi(2) + (w1[2] - w0[2]).powi(2)).sqrt();
        let radius = w1[1].hypot(w1[2]).max(1.0);
        let counted = (wa1 - wa0).abs() * (std::f64::consts::TAU * radius + 30.0) / 360.0;
        let f = 60.0 * line.max(counted) / seconds;
        assert!(f <= limit, "F{f:.3} against {limit}");
    }

    /// A fed move with no exact change of X or Y can still be written with
    /// one when A turns: the post works XYZ out at A written to three
    /// decimals, and the two ends are turned by different amounts (CodeRabbit
    /// on pull request #939; decision record 0692 item 2: a change of X or
    /// Y below `0.001 + s`, none included, may be written either way). On a
    /// machine whose Z is faster than its linear axes, such a move timed for
    /// Z alone wrote a block that changes Y, which gate 1 holds to the
    /// linear limit, with an F word over it.
    #[test]
    fn req_op_13_req_gc_08_a_turning_move_with_no_y_change_stays_within_the_limit_as_written() {
        let machine = MachineProfile::example_x_rotary();
        let rotary = RotaryMapping::of_profile(&machine);
        let profile = Tool {
            shape: ToolShape::BallEnd,
            diameter: openchuck_types::units::Millimetres(3.0),
            flute_length: openchuck_types::units::Millimetres(8.0),
            overall_length: openchuck_types::units::Millimetres(40.0),
            shank_diameter: openchuck_types::units::Millimetres(3.0),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap();
        let (linear, z) = (1000.0, 2000.0);
        let mut feeds = machine.max_feeds;
        (feeds.linear, feeds.z) = (FeedRate(linear), FeedRate(z));
        let round = |v: f64| (v * 1000.0).round() / 1000.0;
        let mut checked = 0;
        // Both senses of the shift: one of them writes a change of Y.
        for across in [0.000_355, -0.000_355] {
            let start = AxisPosition {
                along: 5.0,
                across,
                height: 20.0,
            };
            let end = AxisPosition {
                height: 21.0,
                ..start
            };
            let (a0, a1) = (0.000_4, 0.005_4);
            let at = |p: AxisPosition, a: f64| CutPoint {
                tip: rotary.to_model(p, Degrees(a)),
                a: Degrees(a),
                contact: rotary.to_model(p, Degrees(a)),
            };
            let (from, to) = (at(start, a0), at(end, a1));
            let mut b = Builder {
                rotary,
                tool_radius: 1.5,
                profile: &profile,
                max_feeds: feeds,
                collision: &AcceptAll,
                pose: ToolPose {
                    tip: from.tip,
                    axis: rotary.tool_axis(from.a),
                    a: from.a,
                },
                contact: from.tip,
                segments: Vec::new(),
                notes: Vec::new(),
                raised_entries: 0,
                steep_ramps: Vec::new(),
                fallback_plunges: Vec::new(),
                ramp_loads: Vec::new(),
                steepened_ramps: Vec::new(),
                nubs: Vec::new(),
                reversed_ramps: Vec::new(),
                on_axis_ramps: Vec::new(),
                straight_plunges: Vec::new(),
            };
            let pose = b.pose(to.tip, to.a);
            // A contact feed far above the limits, so the axes set the time.
            b.push(MoveKind::Cutting, pose, Some(to.tip), Some(FeedRate(1.0e6)))
                .unwrap();
            let seconds = b.segments[0].duration.0;
            let written = |p: &CutPoint| {
                let q = rotary.to_axis(p.tip, Degrees(round(p.a.0)));
                [round(q.along), round(q.across), round(q.height)]
            };
            let (w0, w1) = (written(&from), written(&to));
            let moved = |i: usize| (w1[i] - w0[i]).abs() > 1e-9;
            if !(moved(0) || moved(1)) {
                continue;
            }
            checked += 1;
            // Written with a change of Y, so gate 1 holds the line to the
            // linear limit (`FeedLimits::for_move`).
            let line =
                ((w1[0] - w0[0]).powi(2) + (w1[1] - w0[1]).powi(2) + (w1[2] - w0[2]).powi(2))
                    .sqrt();
            let f = 60.0 * line / seconds;
            assert!(f <= linear, "across {across}: F{f:.3} against {linear}");
        }
        assert_eq!(checked, 1, "one sense writes a change of Y");
    }

    /// A fed turn of A with the tip fixed (no exact change of X, Y or Z)
    /// can be written with a change of Y: the post works XYZ out at A
    /// written to three decimals, and the two ends are turned by different
    /// amounts (CodeRabbit's second review of pull request #939). Held to A's
    /// own limit alone, its F word on LinuxCNC was the written line's speed,
    /// about 6000 against a linear limit of 1000.
    #[test]
    fn req_op_13_req_gc_08_a_turn_with_the_tip_fixed_stays_within_the_limit_as_written() {
        let machine = MachineProfile::example_x_rotary();
        let rotary = RotaryMapping::of_profile(&machine);
        let profile = Tool {
            shape: ToolShape::BallEnd,
            diameter: openchuck_types::units::Millimetres(3.0),
            flute_length: openchuck_types::units::Millimetres(8.0),
            overall_length: openchuck_types::units::Millimetres(40.0),
            shank_diameter: openchuck_types::units::Millimetres(3.0),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap();
        let (linear, z, a_limit) = (1000.0, 600.0, 3600.0);
        let mut feeds = machine.max_feeds;
        (feeds.linear, feeds.z, feeds.rotary) =
            (FeedRate(linear), FeedRate(z), RotaryFeedRate(a_limit));
        let round = |v: f64| (v * 1000.0).round() / 1000.0;
        let at_axis = AxisPosition {
            along: 5.0,
            across: 0.0,
            height: 100.0,
        };
        let (a0, a1) = (0.000_4, 0.000_6);
        let at = |a: f64| CutPoint {
            tip: rotary.to_model(at_axis, Degrees(a)),
            a: Degrees(a),
            contact: rotary.to_model(at_axis, Degrees(a)),
        };
        let (from, to) = (at(a0), at(a1));
        let mut b = Builder {
            rotary,
            tool_radius: 1.5,
            profile: &profile,
            max_feeds: feeds,
            collision: &AcceptAll,
            pose: ToolPose {
                tip: from.tip,
                axis: rotary.tool_axis(from.a),
                a: from.a,
            },
            contact: from.tip,
            segments: Vec::new(),
            notes: Vec::new(),
            raised_entries: 0,
            steep_ramps: Vec::new(),
            fallback_plunges: Vec::new(),
            ramp_loads: Vec::new(),
            steepened_ramps: Vec::new(),
            nubs: Vec::new(),
            reversed_ramps: Vec::new(),
            on_axis_ramps: Vec::new(),
            straight_plunges: Vec::new(),
        };
        let pose = b.pose(to.tip, to.a);
        b.push(MoveKind::Cutting, pose, Some(to.tip), Some(FeedRate(1.0e6)))
            .unwrap();
        let seconds = b.segments[0].duration.0;
        let written = |p: &CutPoint| {
            let q = rotary.to_axis(p.tip, Degrees(round(p.a.0)));
            [round(q.along), round(q.across), round(q.height)]
        };
        let (w0, w1) = (written(&from), written(&to));
        // Written with a change of Y of 0.002 mm, so gate 1 holds the
        // line's speed (the F word on LinuxCNC) to the linear limit.
        assert!((w1[1] - w0[1]).abs() > 1e-9, "{w0:?} to {w1:?}");
        let line =
            ((w1[0] - w0[0]).powi(2) + (w1[1] - w0[1]).powi(2) + (w1[2] - w0[2]).powi(2)).sqrt();
        let f = 60.0 * line / seconds;
        assert!(f <= linear.min(z), "F{f:.3} against {linear}");
    }

    /// A fed move with no exact change of X or Y that does not turn A can
    /// still be written with one: at an A not on three decimals, both ends
    /// are turned by the same angle when A is written, but ends at different
    /// heights move by slightly different amounts (CodeRabbit's third
    /// comment on pull request #939; issue #943).
    #[test]
    fn req_op_13_req_gc_08_a_move_at_one_a_with_no_y_change_stays_within_the_limit_as_written() {
        let machine = MachineProfile::example_x_rotary();
        let rotary = RotaryMapping::of_profile(&machine);
        let profile = Tool {
            shape: ToolShape::BallEnd,
            diameter: openchuck_types::units::Millimetres(3.0),
            flute_length: openchuck_types::units::Millimetres(8.0),
            overall_length: openchuck_types::units::Millimetres(40.0),
            shank_diameter: openchuck_types::units::Millimetres(3.0),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap();
        let (linear, z) = (1000.0, 2000.0);
        let mut feeds = machine.max_feeds;
        (feeds.linear, feeds.z) = (FeedRate(linear), FeedRate(z));
        let round = |v: f64| (v * 1000.0).round() / 1000.0;
        let mut checked = 0;
        // Both senses of the shift: one of them writes a change of Y.
        for across in [0.000_358, -0.000_358] {
            let start = AxisPosition {
                along: 5.0,
                across,
                height: 20.0,
            };
            let end = AxisPosition {
                height: 21.0,
                ..start
            };
            let (a0, a1) = (0.000_4, 0.000_4);
            let at = |p: AxisPosition, a: f64| CutPoint {
                tip: rotary.to_model(p, Degrees(a)),
                a: Degrees(a),
                contact: rotary.to_model(p, Degrees(a)),
            };
            let (from, to) = (at(start, a0), at(end, a1));
            let mut b = Builder {
                rotary,
                tool_radius: 1.5,
                profile: &profile,
                max_feeds: feeds,
                collision: &AcceptAll,
                pose: ToolPose {
                    tip: from.tip,
                    axis: rotary.tool_axis(from.a),
                    a: from.a,
                },
                contact: from.tip,
                segments: Vec::new(),
                notes: Vec::new(),
                raised_entries: 0,
                steep_ramps: Vec::new(),
                fallback_plunges: Vec::new(),
                ramp_loads: Vec::new(),
                steepened_ramps: Vec::new(),
                nubs: Vec::new(),
                reversed_ramps: Vec::new(),
                on_axis_ramps: Vec::new(),
                straight_plunges: Vec::new(),
            };
            let pose = b.pose(to.tip, to.a);
            // A contact feed far above the limits, so the axes set the time.
            b.push(MoveKind::Cutting, pose, Some(to.tip), Some(FeedRate(1.0e6)))
                .unwrap();
            let seconds = b.segments[0].duration.0;
            let written = |p: &CutPoint| {
                let q = rotary.to_axis(p.tip, Degrees(round(p.a.0)));
                [round(q.along), round(q.across), round(q.height)]
            };
            let (w0, w1) = (written(&from), written(&to));
            let moved = |i: usize| (w1[i] - w0[i]).abs() > 1e-9;
            if !(moved(0) || moved(1)) {
                continue;
            }
            checked += 1;
            // Written with a change of Y, so gate 1 holds the line to the
            // linear limit (`FeedLimits::for_move`).
            let line =
                ((w1[0] - w0[0]).powi(2) + (w1[1] - w0[1]).powi(2) + (w1[2] - w0[2]).powi(2))
                    .sqrt();
            let f = 60.0 * line / seconds;
            assert!(f <= linear, "across {across}: F{f:.3} against {linear}");
        }
        assert_eq!(checked, 1, "one sense writes a change of Y");
    }

    /// A fed turn of A with the tip fixed, on a controller that counts A in
    /// its F word (the Makera Z1): written with a change of Y, the block's F
    /// word is the larger of the line and A's counted travel round the part
    /// over its time, and gate 1 holds it to the linear limit. Timed for the
    /// written line alone, it was about F3200 against 1000 (CodeRabbit's
    /// review of pull request #945; issue #948; decision record 0692, amendment 2).
    #[test]
    fn req_op_13_req_gc_08_a_turn_with_the_tip_fixed_counts_a_as_the_z1_does() {
        let machine = MachineProfile::example_x_rotary();
        let rotary = RotaryMapping::of_profile(&machine);
        let profile = Tool {
            shape: ToolShape::BallEnd,
            diameter: openchuck_types::units::Millimetres(3.0),
            flute_length: openchuck_types::units::Millimetres(8.0),
            overall_length: openchuck_types::units::Millimetres(40.0),
            shank_diameter: openchuck_types::units::Millimetres(3.0),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap();
        let (linear, z, a_limit) = (1000.0, 600.0, 3600.0);
        let mut feeds = machine.max_feeds;
        (feeds.linear, feeds.z, feeds.rotary) =
            (FeedRate(linear), FeedRate(z), RotaryFeedRate(a_limit));
        feeds.rotary_in_feed = RotaryInFeed::Makera;
        let round = |v: f64| (v * 1000.0).round() / 1000.0;
        let at_axis = AxisPosition {
            along: 5.0,
            across: 0.0,
            height: 100.0,
        };
        let (a0, a1) = (0.000_4, 0.010_6);
        let at = |a: f64| CutPoint {
            tip: rotary.to_model(at_axis, Degrees(a)),
            a: Degrees(a),
            contact: rotary.to_model(at_axis, Degrees(a)),
        };
        let (from, to) = (at(a0), at(a1));
        let mut b = Builder {
            rotary,
            tool_radius: 1.5,
            profile: &profile,
            max_feeds: feeds,
            collision: &AcceptAll,
            pose: ToolPose {
                tip: from.tip,
                axis: rotary.tool_axis(from.a),
                a: from.a,
            },
            contact: from.tip,
            segments: Vec::new(),
            notes: Vec::new(),
            raised_entries: 0,
            steep_ramps: Vec::new(),
            fallback_plunges: Vec::new(),
            ramp_loads: Vec::new(),
            steepened_ramps: Vec::new(),
            nubs: Vec::new(),
            reversed_ramps: Vec::new(),
            on_axis_ramps: Vec::new(),
            straight_plunges: Vec::new(),
        };
        let pose = b.pose(to.tip, to.a);
        b.push(MoveKind::Cutting, pose, Some(to.tip), Some(FeedRate(1.0e6)))
            .unwrap();
        let seconds = b.segments[0].duration.0;
        let written = |p: &CutPoint| {
            let a = round(p.a.0);
            let q = rotary.to_axis(p.tip, Degrees(a));
            ([round(q.along), round(q.across), round(q.height)], a)
        };
        let ((w0, wa0), (w1, wa1)) = (written(&from), written(&to));
        // Written with a change of Y, so gate 1 holds the F word to the
        // linear limit.
        assert!((w1[1] - w0[1]).abs() > 1e-9, "{w0:?} to {w1:?}");
        let line =
            ((w1[0] - w0[0]).powi(2) + (w1[1] - w0[1]).powi(2) + (w1[2] - w0[2]).powi(2)).sqrt();
        // The Z1's F word (decision record 0007): the longer of the line and
        // A's counted travel, at the written end's distance from the axis.
        let radius = w1[1].hypot(w1[2]).max(1.0);
        let counted = (wa1 - wa0).abs() * (std::f64::consts::TAU * radius + 30.0) / 360.0;
        let f = 60.0 * line.max(counted) / seconds;
        assert!(f <= linear.min(z), "F{f:.3} against {linear}");
    }

    #[test]
    fn req_op_13_a_move_that_hardly_moves_x_is_timed_against_z() {
        // A climb of 2.2935 mm with X changing by a thousandth of a micron:
        // written to three decimals, X does not change and Z changes by
        // 2.294 mm, which the checker holds to Z's limit.
        let machine = MachineProfile::example_x_rotary();
        let rotary = RotaryMapping::of_profile(&machine);
        let profile = Tool {
            shape: ToolShape::BallEnd,
            diameter: openchuck_types::units::Millimetres(3.0),
            flute_length: openchuck_types::units::Millimetres(8.0),
            overall_length: openchuck_types::units::Millimetres(40.0),
            shank_diameter: openchuck_types::units::Millimetres(3.0),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap();
        let from = point(-1.5, 5.0, 0.0, Point3::ORIGIN);
        let to = point(-1.5 + 1e-6, 7.2935, 0.0, Point3::ORIGIN);
        let mut b = Builder {
            rotary,
            tool_radius: 1.5,
            profile: &profile,
            max_feeds: machine.max_feeds,
            collision: &AcceptAll,
            pose: ToolPose {
                tip: from.tip,
                axis: rotary.tool_axis(from.a),
                a: from.a,
            },
            contact: from.tip,
            segments: Vec::new(),
            notes: Vec::new(),
            raised_entries: 0,
            steep_ramps: Vec::new(),
            fallback_plunges: Vec::new(),
            ramp_loads: Vec::new(),
            steepened_ramps: Vec::new(),
            nubs: Vec::new(),
            reversed_ramps: Vec::new(),
            on_axis_ramps: Vec::new(),
            straight_plunges: Vec::new(),
        };
        let end = b.pose(to.tip, to.a);
        // A contact feed far above the limits, so the axes set the time.
        b.push(MoveKind::Cutting, end, Some(to.tip), Some(FeedRate(1.0e6)))
            .unwrap();
        let seconds = b.segments[0].duration.0;
        let written_z = 2.294;
        let f = 60.0 * written_z / seconds;
        assert!(f <= machine.max_feeds.z.0, "F{f:.3}");
        // On a machine whose Z is faster than its linear axes, X may be
        // written as changing by a unit, and the linear limit then applies.
        let mut fast_z = machine.max_feeds;
        fast_z.z = FeedRate(2.0 * fast_z.linear.0);
        b.max_feeds = fast_z;
        b.segments.clear();
        b.pose = ToolPose {
            tip: from.tip,
            axis: rotary.tool_axis(from.a),
            a: from.a,
        };
        b.push(MoveKind::Cutting, end, Some(to.tip), Some(FeedRate(1.0e6)))
            .unwrap();
        let f = 60.0 * (written_z.hypot(0.001)) / b.segments[0].duration.0;
        assert!(f <= fast_z.linear.0, "F{f:.3}");
    }

    /// Issue #642, decision 0544 item 6: the note counts the raised entries,
    /// singular for one.
    #[test]
    fn req_op_14_req_op_11_the_raised_entries_note_counts_them() {
        assert_eq!(
            raised_entries_note(1),
            "1 entry starts higher than the link before it ends, so the move to the entry's \
             start stays clear of the stock beside the first cut point"
        );
        assert_eq!(
            raised_entries_note(3),
            "3 entries start higher than the links before them end, so the move to each \
             entry's start stays clear of the stock beside the first cut point"
        );
    }

    /// Stock an earlier operation left, as the simulation carries it: a
    /// floor at Z 0 and one column of a single 0.1 mm cell standing to
    /// `top`, its centre at (`x`, `y`). Not convex, like what roughing leaves
    /// on a thin feature (issue #801).
    #[derive(Debug)]
    struct Spike {
        x: f64,
        y: f64,
        top: f64,
        left: bool,
    }

    impl Spike {
        const HALF: f64 = 0.05;

        fn in_column(&self, x: f64, y: f64) -> bool {
            (x - self.x).abs() <= Self::HALF && (y - self.y).abs() <= Self::HALF
        }

        /// The distance from (`x`, `y`) to the column's centre line.
        fn off(&self, x: f64, y: f64) -> f64 {
            (x - self.x).hypot(y - self.y)
        }

        /// Half the cell's diagonal, as the simulation's stock reads.
        fn margin() -> f64 {
            Self::HALF * std::f64::consts::SQRT_2
        }
    }

    impl StockModel for Spike {
        fn contains(&self, p: Point3) -> bool {
            p.z <= 0.0 || (self.in_column(p.x, p.y) && p.z <= self.top)
        }

        /// Straight down only, which is all a descent at A 0 casts.
        fn ray_entry(
            &self,
            origin: Point3,
            direction: openchuck_types::geometry::UnitVec3,
            max_distance: f64,
        ) -> Option<f64> {
            assert!(direction.get().z < -0.999_999);
            let top = if self.in_column(origin.x, origin.y) {
                self.top
            } else {
                0.0
            };
            let d = (origin.z - top).max(0.0);
            (d <= max_distance).then_some(d)
        }

        fn max_radius(&self) -> Option<f64> {
            Some(self.top + 1.0)
        }

        fn left_by_earlier_operations(&self) -> bool {
            self.left
        }

        /// As the simulation's stock reads it, about a vertical axis: a
        /// column counts when its centre is within the radius and the
        /// margin.
        fn top_over_disc_margin(&self) -> f64 {
            Self::margin()
        }

        fn top_over_disc(
            &self,
            centre: Point3,
            axis: openchuck_types::geometry::UnitVec3,
            radius: f64,
        ) -> Option<f64> {
            assert!(axis.get().z > 0.999_999);
            let top = if self.off(centre.x, centre.y) <= radius + Self::margin() {
                self.top
            } else {
                0.0
            };
            Some(top - centre.z)
        }
    }

    /// Issue #801: a rapid approach stops the approach distance above the
    /// stock under the whole cutter. Stock that earlier operations left is
    /// not convex, so a sliver of it can stand between the lines cast from
    /// the cutter; the descent must still find it. Here a tapered ball (r0.5,
    /// 5 degrees, the Periscope's tool) comes down at A 0 with a one-cell
    /// column 0.6 mm from its axis, between the first and second rings of
    /// lines and between two of their angles. The simulation cuts a column
    /// where the cutter meets its centre line, so the flank first cuts it
    /// when the tip is h(0.6) below its top: the entry is at most
    /// 20 - (10 - h(0.6)) mm down, and within 0.15 mm of it (a band's rise).
    /// The disc is read no wider than the cutter, so a column whose centre
    /// stands just beside the cutter is not taken for one under it.
    #[test]
    fn req_op_11_req_op_14_req_sim_06_a_descent_finds_a_sliver_between_the_lines() {
        let profile = Tool {
            shape: ToolShape::TaperedBall {
                tip_radius: Millimetres(0.5),
                taper_half_angle: Degrees(5.0),
            },
            diameter: Millimetres(3.175),
            flute_length: Millimetres(20.0),
            overall_length: Millimetres(50.0),
            shank_diameter: Millimetres(3.175),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap();
        // Between the rays at 0 and 11.25 degrees round the axis.
        let angle = 5.625_f64.to_radians();
        let spike = |left| Spike {
            x: 0.6 * angle.cos(),
            y: 0.6 * angle.sin(),
            top: 10.0,
            left,
        };
        let tip = Point3::new(0.0, 0.0, 20.0);
        let down = openchuck_types::geometry::UnitVec3::new(openchuck_types::geometry::Vec3::new(
            0.0, 0.0, -1.0,
        ))
        .unwrap();
        let reach = profile.height_at(0.6).unwrap();
        let exact = 20.0 - (10.0 - reach);
        let found = swept_entry(&spike(true), &profile, tip, down, 30.0).unwrap();
        assert!(
            found <= exact + 1e-9 && found >= exact - 0.15,
            "entry {found:.4}, the flank meets the column at {exact:.4}"
        );
        // The setup's own stock is convex and answered by the lines alone,
        // as before.
        let own = swept_entry(&spike(false), &profile, tip, down, 30.0).unwrap();
        assert!((own - 20.0).abs() < 1e-9, "entry {own:.4}");
        // A column whose centre is 0.03 mm beyond the cutter's radius, its
        // cell overlapping the cutter, is beside it: the descent goes on to
        // the floor (the lines miss it too).
        let beside = Spike {
            x: profile.cutting_radius() + 0.03,
            y: 0.0,
            top: 10.0,
            left: true,
        };
        let floor = swept_entry(&beside, &profile, tip, down, 30.0).unwrap();
        assert!((floor - 20.0).abs() < 1e-9, "entry {floor:.4}");
        // No further than the travel asked: 5 mm down meets nothing.
        assert_eq!(swept_entry(&spike(true), &profile, tip, down, 5.0), None);
    }

    /// A 2 mm ball (the issue's tool) at the end of a pass at (0, 0, 1),
    /// A 0, and the builder for it, run with the start of the next pass at
    /// (8, 0, 1), A 0: the link between them runs along X over a floor at
    /// Z 0.
    fn link_along_x<R>(run: impl FnOnce(&mut Builder<'_>, &CutPoint, &CommonParameters) -> R) -> R {
        link_between(2.0, (0.0, 1.0, 0.0), (8.0, 1.0, 0.0), run)
    }

    /// A ball of `diameter` at the end of a pass at `from` (X along the
    /// rotary axis, height from it on the tool's axis, A in degrees), and
    /// the builder for it, run with the start of the next pass at `to`.
    fn link_between<R>(
        diameter: f64,
        from: (f64, f64, f64),
        to: (f64, f64, f64),
        run: impl FnOnce(&mut Builder<'_>, &CutPoint, &CommonParameters) -> R,
    ) -> R {
        link_between_across(diameter, 0.0, from, to, run)
    }

    /// As [`link_between`], with the tool's axis `across` the rotary axis at
    /// both ends of the link.
    pub(super) fn link_between_across<R>(
        diameter: f64,
        across: f64,
        from: (f64, f64, f64),
        to: (f64, f64, f64),
        run: impl FnOnce(&mut Builder<'_>, &CutPoint, &CommonParameters) -> R,
    ) -> R {
        let machine = MachineProfile::example_x_rotary();
        let rotary = RotaryMapping::of_profile(&machine);
        let profile = Tool {
            shape: ToolShape::BallEnd,
            diameter: Millimetres(diameter),
            flute_length: Millimetres(6.0),
            overall_length: Millimetres(50.0),
            shank_diameter: Millimetres(diameter),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap();
        let at = |(x, h, a): (f64, f64, f64)| {
            rotary.to_model(
                AxisPosition {
                    along: x,
                    across,
                    height: h,
                },
                Degrees(a),
            )
        };
        let mut b = Builder {
            rotary,
            tool_radius: 0.5 * diameter,
            profile: &profile,
            max_feeds: machine.max_feeds,
            collision: &AcceptAll,
            pose: ToolPose {
                tip: at(from),
                axis: rotary.tool_axis(Degrees(from.2)),
                a: Degrees(from.2),
            },
            contact: at(from),
            segments: Vec::new(),
            notes: Vec::new(),
            raised_entries: 0,
            steep_ramps: Vec::new(),
            fallback_plunges: Vec::new(),
            ramp_loads: Vec::new(),
            steepened_ramps: Vec::new(),
            nubs: Vec::new(),
            reversed_ramps: Vec::new(),
            on_axis_ramps: Vec::new(),
            straight_plunges: Vec::new(),
        };
        let head = CutPoint {
            tip: at(to),
            a: Degrees(to.2),
            contact: at(to),
        };
        let common = CommonParameters {
            tolerance: openchuck_types::units::Tolerance::new(Millimetres(0.01)).unwrap(),
            stepover: Millimetres(0.5),
            stock_to_leave: Millimetres(0.0),
            feed: FeedRate(1000.0),
            plunge_feed: FeedRate(300.0),
            retract: Retract::Clearance,
            approach_distance: Millimetres(1.0),
        };
        run(&mut b, &head, &common)
    }

    /// Issue #1236: a low link must clear the stock that earlier operations
    /// left, which is not convex (between the blades of a blisk, roughing
    /// and swarf leave stock of an irregular shape). The link was held
    /// clear of the stock found by nine lines under the tool at samples
    /// half a tool radius apart, so a one-cell column standing between
    /// those lines, or between two samples, was not seen and the rapid cut
    /// it. Here such a column (a 0.1 mm cell, as the simulation keeps it)
    /// stands to Z 5 under the link's line at three places: between the
    /// lines of one sample, between two samples near the tool's edge, and
    /// beside the link where the tool does not reach it. The 2 mm ball
    /// swept along the link at the height found must not reach the column
    /// where it passes over it (the simulation's test for a rapid cut), and
    /// a column the tool does not pass over keeps the link low.
    #[test]
    fn req_op_14_req_sim_06_req_nfr_12_a_low_link_clears_stock_between_its_probes() {
        link_along_x(|b, head, common| {
            let link_height = 20.0;
            let top = 5.0;
            // The lowest point of the 2 mm ball `off` from its axis, above
            // its tip.
            let rise = |off: f64| 1.0 - (1.0 - off * off).max(0.0).sqrt();
            // Between the lines at one sample (0.35 mm across, between the
            // samples at X 4 and 4.5), and between two samples 0.98 mm
            // across, where no sample's disc reaches it.
            for (x, y) in [(4.25, 0.35), (4.25, -0.98)] {
                let column = Spike {
                    x,
                    y,
                    top,
                    left: true,
                };
                let height =
                    local_link_height(b, &column, common, head, link_height).unwrap_or(link_height);
                assert!(
                    height + rise(y.abs()) >= top - 1e-9,
                    "the link at {height:.3} cuts the column at ({x}, {y}) standing to {top}"
                );
            }
            // A column 1.5 mm across the link is beyond the tool: the link
            // stays the approach distance over the pass ends.
            let beside = Spike {
                x: 4.25,
                y: 1.5,
                top,
                left: true,
            };
            let height = local_link_height(b, &beside, common, head, link_height).unwrap();
            assert!((height - 2.0).abs() < 1e-9, "{height}");
        });
    }

    /// Stock left by earlier operations, as the simulation keeps it, read
    /// about a vertical axis only: a floor at Z 0 and a wall standing to
    /// `top` where Y is at least `y`.
    #[derive(Debug)]
    struct Wall {
        y: f64,
        top: f64,
    }

    impl StockModel for Wall {
        fn contains(&self, p: Point3) -> bool {
            p.z <= 0.0 || (p.y >= self.y && p.z <= self.top)
        }

        fn ray_entry(
            &self,
            origin: Point3,
            direction: openchuck_types::geometry::UnitVec3,
            max_distance: f64,
        ) -> Option<f64> {
            assert!(direction.get().z < -0.999_999);
            let top = if origin.y >= self.y { self.top } else { 0.0 };
            let d = (origin.z - top).max(0.0);
            (d <= max_distance).then_some(d)
        }

        fn max_radius(&self) -> Option<f64> {
            Some(self.top + 1.0)
        }

        fn left_by_earlier_operations(&self) -> bool {
            true
        }

        fn top_over_disc_margin(&self) -> f64 {
            Spike::margin()
        }

        /// A cell counts when its centre is within the radius and the
        /// margin, as the simulation's stock reads it.
        fn top_over_disc(
            &self,
            centre: Point3,
            axis: openchuck_types::geometry::UnitVec3,
            radius: f64,
        ) -> Option<f64> {
            assert!(axis.get().z > 0.999_999);
            let top = if self.y - centre.y <= radius + Spike::margin() {
                self.top
            } else {
                0.0
            };
            Some(top - centre.z)
        }
    }

    /// Review of #1236: a part of the link is read over a disc wider than
    /// the tool, as flat, so a wall the tool passes beside must not raise
    /// the link. A 2 mm ball links 8 mm along a wall 1.2 mm from its axis
    /// that stands 4 mm over the pass ends: the tool never comes within
    /// 0.2 mm of it, so the link stays the approach distance over the ends,
    /// as with the lines. A wall 0.9 mm from the axis is under the tool and
    /// keeps the link over it, or sends it to the retract height.
    #[test]
    fn req_op_14_req_nfr_12_a_wall_beside_a_low_link_does_not_raise_it() {
        link_along_x(|b, head, common| {
            let beside = Wall { y: 1.2, top: 5.0 };
            let height = local_link_height(b, &beside, common, head, 20.0).unwrap();
            assert!((height - 2.0).abs() < 1e-9, "{height}");
            let under = Wall { y: 0.9, top: 5.0 };
            let height = local_link_height(b, &under, common, head, 20.0).unwrap();
            assert!(height >= 5.0 + 1.0 - 1e-9, "{height}");
            // A wall under the tool within the approach distance of the
            // link's height leaves no room below it: the link retracts.
            let tall = Wall { y: 0.9, top: 19.5 };
            assert_eq!(local_link_height(b, &tall, common, head, 20.0), None);
        });
    }

    /// Round stock along X from 0 to 40 that does not say it is the same at
    /// every angle of A, as the simulation's stock does not.
    #[derive(Debug)]
    struct UnsaidRound(crate::stock::AnalyticStock);

    /// Round stock as [`UnsaidRound`], whose furthest stock from the rotary
    /// axis is `reach` (a blade elsewhere, as on a blisk), counting its
    /// reads over discs.
    #[derive(Debug)]
    struct CountedRound {
        round: crate::stock::AnalyticStock,
        reach: f64,
        reads: std::sync::atomic::AtomicUsize,
    }

    impl StockModel for CountedRound {
        fn contains(&self, p: Point3) -> bool {
            self.round.contains(p)
        }

        fn ray_entry(
            &self,
            origin: Point3,
            direction: openchuck_types::geometry::UnitVec3,
            max_distance: f64,
        ) -> Option<f64> {
            self.round.ray_entry(origin, direction, max_distance)
        }

        fn max_radius(&self) -> Option<f64> {
            Some(self.reach)
        }

        fn left_by_earlier_operations(&self) -> bool {
            true
        }

        fn top_over_disc(
            &self,
            centre: Point3,
            axis: openchuck_types::geometry::UnitVec3,
            radius: f64,
        ) -> Option<f64> {
            self.reads
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.round.top_over_disc(centre, axis, radius)
        }
    }

    /// Review of #1236: a long turn of A over stock that does not say it is
    /// round must not run out of reads with coarse parts left that raise
    /// the link. A 6 mm ball links half a turn at a tolerance of 0.005 mm
    /// and a link height of 35 mm, over round stock of 30 mm (the furthest
    /// stock from the axis) and of 25 mm with stock elsewhere reaching
    /// 30 mm. The link stays the approach distance over the round stock,
    /// to the tolerance, within a few thousand reads.
    #[test]
    fn req_op_14_req_nfr_07_a_long_turn_over_round_stock_stays_low_in_bounded_reads() {
        for (r, at_reach) in [(30.0, true), (25.0, false), (12.0, false)] {
            let reach = 30.0;
            let round = crate::stock::AnalyticStock::Cylinder {
                radius: r,
                x_start: 0.0,
                x_end: 40.0,
            };
            let stock = CountedRound {
                round,
                reach,
                reads: std::sync::atomic::AtomicUsize::new(0),
            };
            link_between(
                6.0,
                (20.0, r - 0.5, 0.0),
                (20.0, r - 0.5, 180.0),
                |b, head, common| {
                    let common = CommonParameters {
                        tolerance: openchuck_types::units::Tolerance::new(Millimetres(0.005))
                            .unwrap(),
                        ..*common
                    };
                    let height = local_link_height(b, &stock, &common, head, 35.0);
                    let reads = stock.reads.load(std::sync::atomic::Ordering::Relaxed);
                    let height =
                        height.unwrap_or_else(|| panic!("retracts at {r} ({reads} reads)"));
                    assert!(
                        height >= r + 1.0 - 1e-9 && height <= r + 1.0 + 0.005 + 1e-9,
                        "{height} over round stock of {r} ({reads} reads)"
                    );
                    assert!(reads <= 4_096, "{reads} reads at {r}");
                    // Stock at the furthest any stands from the axis is as
                    // high as any can turn to: nothing to read further.
                    if at_reach {
                        assert!(reads <= 64, "{reads} reads at the reach");
                    }
                    // At the least tolerance the reads run out first: the
                    // parts left are about equally fine, so the link is
                    // still within a few hundredths of the stock.
                    let fine = CommonParameters {
                        tolerance: openchuck_types::units::Tolerance::new(Millimetres(0.000_1))
                            .unwrap(),
                        ..common
                    };
                    stock.reads.store(0, std::sync::atomic::Ordering::Relaxed);
                    let height = local_link_height(b, &stock, &fine, head, 35.0).unwrap();
                    let reads = stock.reads.load(std::sync::atomic::Ordering::Relaxed);
                    assert!(
                        height >= r + 1.0 - 1e-9 && height <= r + 1.0 + 0.01,
                        "{height} over round stock of {r} ({reads} reads)"
                    );
                    assert!(reads <= MAX_LINK_READS + 2, "{reads} reads at {r}");
                },
            );
        }
    }

    impl StockModel for UnsaidRound {
        fn contains(&self, p: Point3) -> bool {
            self.0.contains(p)
        }

        fn ray_entry(
            &self,
            origin: Point3,
            direction: openchuck_types::geometry::UnitVec3,
            max_distance: f64,
        ) -> Option<f64> {
            self.0.ray_entry(origin, direction, max_distance)
        }

        fn max_radius(&self) -> Option<f64> {
            self.0.max_radius()
        }

        fn top_over_disc(
            &self,
            centre: Point3,
            axis: openchuck_types::geometry::UnitVec3,
            radius: f64,
        ) -> Option<f64> {
            self.0.top_over_disc(centre, axis, radius)
        }
    }

    /// Review of #1236: a link that turns A over round stock stays where the
    /// lines held it. A 6 mm ball links half a turn round a round stock of
    /// radius 20 mm, from a pass end at 19.5 mm, below a link height of
    /// 25 mm: the stock under it is 20 mm high all the way, so the link is
    /// at 21 mm (the approach distance over it). The setup's round stock
    /// says it is the same at every angle, and the turn adds nothing; stock
    /// that does not say so is refined until the turn adds no more than the
    /// tolerance.
    #[test]
    fn req_op_14_req_gc_07_a_link_turning_over_round_stock_stays_low() {
        let round = crate::stock::AnalyticStock::Cylinder {
            radius: 20.0,
            x_start: 0.0,
            x_end: 40.0,
        };
        link_between(
            6.0,
            (20.0, 19.5, 0.0),
            (20.0, 19.5, 180.0),
            |b, head, common| {
                let height = local_link_height(b, &round, common, head, 25.0).unwrap();
                assert!((height - 21.0).abs() < 1e-9, "{height}");
                let unsaid = UnsaidRound(round);
                let height = local_link_height(b, &unsaid, common, head, 25.0).unwrap();
                let tolerance = common.tolerance.get().0;
                assert!(
                    height >= 21.0 - 1e-9 && height <= 21.0 + tolerance + 1e-9,
                    "{height}"
                );
            },
        );
    }

    /// Stock left by earlier operations with nothing but thin pins standing
    /// out from the rotary axis: each a straight line at X `.0` and A `.1`
    /// degrees from `.2` to `.3` mm out, as one column of the simulation's
    /// cells stands. Read about any axis.
    #[derive(Debug)]
    struct Pins(Vec<(f64, f64, f64, f64)>);

    impl Pins {
        /// The points of every pin, 0.01 mm apart.
        fn points(&self) -> Vec<Point3> {
            let rotary = RotaryMapping::of_profile(&MachineProfile::example_x_rotary());
            let mut out = Vec::new();
            for &(x, a, r0, r1) in &self.0 {
                let n = ((r1 - r0) / 0.01).ceil() as usize;
                for k in 0..=n {
                    let height = r0 + (r1 - r0) * k as f64 / n as f64;
                    let at = AxisPosition {
                        along: x,
                        across: 0.0,
                        height,
                    };
                    out.push(rotary.to_model(at, Degrees(a)));
                }
            }
            out
        }
    }

    impl StockModel for Pins {
        fn contains(&self, _p: Point3) -> bool {
            false
        }

        fn ray_entry(
            &self,
            _origin: Point3,
            _direction: openchuck_types::geometry::UnitVec3,
            _max_distance: f64,
        ) -> Option<f64> {
            None
        }

        fn max_radius(&self) -> Option<f64> {
            self.0.iter().map(|p| p.3).reduce(f64::max)
        }

        fn left_by_earlier_operations(&self) -> bool {
            true
        }

        fn top_over_disc(
            &self,
            centre: Point3,
            axis: openchuck_types::geometry::UnitVec3,
            radius: f64,
        ) -> Option<f64> {
            let a = axis.get();
            Some(
                self.points()
                    .into_iter()
                    .filter_map(|q| {
                        let v = q - centre;
                        let h = v.dot(a);
                        ((v - a * h).length() <= radius).then_some(h)
                    })
                    .fold(f64::NEG_INFINITY, f64::max),
            )
        }
    }

    /// Review of #1236: a link that turns A must clear a pin that only the
    /// turned footprint reaches. A 2 mm ball links a quarter turn at X 0,
    /// from pass ends 10 mm out, below a link height of 20 mm. A pin stands
    /// to 12 mm at X 0.4, which no line under the tool ever meets (they lie
    /// 0, 0.7 and 1 mm along X from its axis), at A 11.43 degrees: midway
    /// between the middles of the link's first two parts, where it is
    /// 1.19 mm across the axis at either, beyond the tool, so only the turn
    /// carries it under the tool. The ball must pass over it where its axis
    /// is in line with the pin, 0.4 mm from it, and the link is still low.
    #[test]
    fn req_op_14_req_sim_06_req_nfr_12_a_turning_low_link_clears_a_pin_its_turn_reaches() {
        link_between(
            2.0,
            (0.0, 10.0, 0.0),
            (0.0, 10.0, 90.0),
            |b, head, common| {
                let pin = Pins(vec![(0.4, 8.0 / 63.0 * 90.0, 5.0, 12.0)]);
                let height = local_link_height(b, &pin, common, head, 20.0).unwrap_or(20.0);
                let rise = 1.0 - (1.0_f64 - 0.4 * 0.4).sqrt();
                assert!(
                    height + rise >= 12.0,
                    "the link at {height:.3} cuts the pin"
                );
                assert!(height < 20.0 - 1e-6, "{height}");
            },
        );
    }

    /// Review of #1215: a stay-down link that turns A is not cleared by the
    /// fine rechecks. They spread by the tip's radius alone, which does not
    /// follow stock far from the rotary axis, so a thin pin at radius 30 that
    /// the coarse read finds over the middle of the turn could be missed by
    /// every recheck and the link made through it. A 2 mm ball, 1 mm across
    /// the rotary axis, turns A from 0 to 90 degrees with X and the height
    /// unchanged, over earlier-operation stock that is a pin at X 0.13,
    /// 45 degrees round, 29.9 to 30 mm out; neither end is over it. The link
    /// is declined.
    #[test]
    fn req_op_14_req_sim_06_a_turning_stay_down_link_is_not_cleared_by_the_fine_rechecks() {
        let block = openchuck_testkit::parts::prism(
            &[
                Point3::new(100.0, 0.0, 0.0),
                Point3::new(101.0, 0.0, 0.0),
                Point3::new(101.0, 1.0, 0.0),
                Point3::new(100.0, 1.0, 0.0),
            ]
            .map(|p| (p.y, p.z)),
            4.0,
            6.0,
            2,
        );
        let surface = crate::MeshSurface::new(&block).unwrap();
        let tags = openchuck_types::ir::PathTags {
            operation: "op".into(),
            setup: "setup".into(),
            tool: "tool".into(),
        };
        let machine = MachineProfile::example_x_rotary();
        link_between_across(
            2.0,
            0.0,
            (0.0, 1.0, 0.0),
            (0.0, 1.0, 90.0),
            |b, head, common| {
                let pin = Pins(vec![(0.13, 45.0, 29.9, 30.0)]);
                let input = StrategyInput {
                    surface: &surface,
                    stock: &pin,
                    collision: &AcceptAll,
                    tool: b.profile,
                    rotary: b.rotary,
                    clearance: machine.clearance,
                    max_feeds: machine.max_feeds,
                    tags: &tags,
                    facing: None,
                    keep_out: &[],
                    shank: None,
                };
                let link = link_to(head, 40.0);
                assert!(
                    stay_down_link(b, &input, &pin, common, &link) != StayDown::Made,
                    "the link was made through the pin"
                );
            },
        );
    }

    #[test]
    fn req_nfr_04_req_op_12_the_gouge_check_of_a_link_asks_for_no_finer_tessellation() {
        // A mesh is its own surface: a layer of four tolerances.
        assert!((stay_down_limit(0.0, 0.01, 1.5, 0.0) - 0.04).abs() < 1e-12);
        assert!((stay_down_limit(0.3, 0.01, 1.5, 0.0) - 0.34).abs() < 1e-12);
        // An exact part whose triangles are up to 0.05 mm off: a quarter of
        // the limit is no finer than they are, so nothing is refined.
        let limit = stay_down_limit(0.0, 0.01, 1.5, 0.05);
        assert!(0.25 * limit >= 0.05, "{limit}");
        // Never farther than a tool diameter and the tolerance.
        assert!(stay_down_limit(0.0, 0.01, 1.5, 9.0) <= 3.01 + 1e-12);
    }

    /// A link to `head` between two passes of one point each.
    fn link_to(head: &CutPoint, link_height: f64) -> StayDownLink<'_> {
        StayDownLink {
            head,
            before: None,
            after: std::slice::from_ref(head),
            link_height,
        }
    }

    /// Whether a 2 mm ball stays down from `from` to `to` (X, height; A 0)
    /// over the part `block`, with `leave` to leave, nothing in the way but
    /// the part.
    fn stays_down_over(
        block: &openchuck_types::mesh::TriangleMesh,
        leave: f64,
        from: (f64, f64),
        to: (f64, f64),
    ) -> bool {
        stays_down_beside(block, 0.0, leave, from, to)
    }

    /// As [`stays_down_over`], with the tool's axis `across` the rotary axis.
    fn stays_down_beside(
        block: &openchuck_types::mesh::TriangleMesh,
        across: f64,
        leave: f64,
        from: (f64, f64),
        to: (f64, f64),
    ) -> bool {
        link_seconds(block, across, leave, from, to).is_some()
    }

    /// As [`stays_down_beside`]: how long the link takes, where it stays down.
    fn link_seconds(
        block: &openchuck_types::mesh::TriangleMesh,
        across: f64,
        leave: f64,
        from: (f64, f64),
        to: (f64, f64),
    ) -> Option<f64> {
        let (made, seconds) = link_over(block, across, leave, from, to);
        (made == StayDown::Made).then_some(seconds)
    }

    /// As [`stays_down_beside`]: what came of the link, and the time of what
    /// it wrote.
    fn link_over(
        block: &openchuck_types::mesh::TriangleMesh,
        across: f64,
        leave: f64,
        from: (f64, f64),
        to: (f64, f64),
    ) -> (StayDown, f64) {
        let surface = crate::MeshSurface::new(block).unwrap();
        link_on(&surface, &Pins(Vec::new()), across, leave, from, to)
    }

    /// As [`link_over`], on `surface` with `stock` left.
    fn link_on(
        surface: &dyn crate::surface::SurfaceSource,
        stock: &Pins,
        across: f64,
        leave: f64,
        from: (f64, f64),
        to: (f64, f64),
    ) -> (StayDown, f64) {
        let level = |at: (f64, f64)| (at.0, at.1, 0.0);
        link_turning(surface, stock, across, leave, level(from), level(to))
    }

    /// [`link_on`] between two ends (X, height, A).
    fn link_turning(
        surface: &dyn crate::surface::SurfaceSource,
        stock: &Pins,
        across: f64,
        leave: f64,
        from: (f64, f64, f64),
        to: (f64, f64, f64),
    ) -> (StayDown, f64) {
        let tags = openchuck_types::ir::PathTags {
            operation: "op".into(),
            setup: "setup".into(),
            tool: "tool".into(),
        };
        let machine = MachineProfile::example_x_rotary();
        link_between_across(2.0, across, from, to, |b, head, common| {
            let input = StrategyInput {
                surface,
                stock,
                collision: &AcceptAll,
                tool: b.profile,
                rotary: b.rotary,
                clearance: machine.clearance,
                max_feeds: machine.max_feeds,
                tags: &tags,
                facing: None,
                keep_out: &[],
                shank: None,
            };
            let common = CommonParameters {
                stock_to_leave: Millimetres(leave),
                ..*common
            };
            let made = stay_down_link(b, &input, stock, &common, &link_to(head, 40.0));
            (made, b.segments.iter().map(|s| s.duration.0).sum())
        })
    }

    /// A block from X `x0` to `x1`, 10 mm across, from height `low` to
    /// `high` at A 0.
    fn slab(x: (f64, f64), low: f64, high: f64) -> openchuck_types::mesh::TriangleMesh {
        let rotary = RotaryMapping::of_profile(&MachineProfile::example_x_rotary());
        let corner = |across: f64, height: f64| {
            let p = rotary.to_model(
                AxisPosition {
                    along: 0.0,
                    across,
                    height,
                },
                Degrees(0.0),
            );
            (p.y, p.z)
        };
        let mut ring =
            [(-5.0, low), (5.0, low), (5.0, high), (-5.0, high)].map(|(a, h)| corner(a, h));
        let area: f64 = (0..4)
            .map(|i| {
                let (p, q) = (ring[i], ring[(i + 1) % 4]);
                p.0 * q.1 - q.0 * p.1
            })
            .sum();
        if area < 0.0 {
            ring.reverse();
        }
        openchuck_testkit::parts::prism(&ring, x.0, x.1, 2)
    }

    /// A slab's meshes as one.
    fn both(
        a: openchuck_types::mesh::TriangleMesh,
        b: &openchuck_types::mesh::TriangleMesh,
    ) -> openchuck_types::mesh::TriangleMesh {
        let mut a = a;
        let n = a.vertices.len() as u32;
        a.vertices.extend_from_slice(&b.vertices);
        a.triangles
            .extend(b.triangles.iter().map(|t| t.map(|i| i + n)));
        a
    }

    /// Issues #1235 and #1167, decision record 0773: a wall thinner than the
    /// tool. A 2 mm ball rests on a plate 0.5 mm thick; looking a tool's
    /// diameter past the surface, the gouge check took the tool for standing
    /// in the material above the plate's far face, and no link over a thin
    /// bough or blade stayed down. It looks no farther than the stock to
    /// leave and a layer, so the link along the plate stays down.
    #[test]
    fn req_op_14_req_op_12_a_link_along_a_wall_thinner_than_the_tool_stays_down() {
        let plate = slab((-10.0, 10.0), 9.5, 10.0);
        assert!(stays_down_over(&plate, 0.0, (0.0, 10.0), (2.0, 10.0)));
        assert!(stays_down_over(&plate, 0.2, (0.0, 10.2), (2.0, 10.2)));
    }

    /// The other half of it: a thin wall across the link's way, 0.3 mm thick
    /// and 0.5 mm over the ends, is never gone through, though the tool at
    /// both ends is clear of it; nor is one that stands only 0.05 mm over
    /// them (the tolerance is 0.01 mm).
    #[test]
    fn req_op_12_req_nfr_12_a_link_through_a_thin_wall_is_not_kept_down() {
        let floor = || slab((-10.0, 10.0), 5.0, 10.0);
        assert!(stays_down_over(&floor(), 0.0, (0.0, 10.0), (3.5, 10.0)));
        for over in [0.5, 0.05] {
            let part = both(floor(), &slab((1.6, 1.9), 10.0, 10.0 + over));
            assert!(
                !stays_down_over(&part, 0.0, (0.0, 10.0), (3.5, 10.0)),
                "a wall {over} mm over the ends was cut"
            );
        }
    }

    /// Decision record 0773: where the ends leave less than the stock to
    /// leave, both must leave the same, and the link comes no nearer the part
    /// than they do. With 0.4 mm to leave and both ends 0.2 mm off, a link
    /// over a flat stays down; one over a bump 0.1 mm high does not, nor does
    /// one between ends that leave 0.2 mm and 0.3 mm.
    #[test]
    fn req_op_12_req_op_11_ends_that_leave_less_must_agree_and_the_link_leaves_no_less() {
        let flat = || slab((-10.0, 10.0), 5.0, 10.0);
        let link = |part: &_, end: f64| stays_down_over(part, 0.4, (0.0, 10.2), (3.5, end));
        assert!(link(&flat(), 10.2));
        assert!(!link(&flat(), 10.3));
        let bump = both(flat(), &slab((1.6, 1.9), 10.0, 10.1));
        assert!(!link(&bump, 10.2));
    }

    /// A floor whose gap query takes the triangles' error off what it reads
    /// past X 1, as on a STEP part, where it takes more off on one side of
    /// the tool than on the other.
    #[derive(Debug)]
    struct ReadsLow {
        part: crate::MeshSurface,
        less: f64,
        accuracy: f64,
    }

    impl crate::surface::SurfaceSource for ReadsLow {
        fn bounds(&self) -> openchuck_types::geometry::Aabb {
            self.part.bounds()
        }

        fn project(&self, point: Point3) -> Option<crate::surface::SurfacePoint> {
            self.part.project(point)
        }

        fn cast_ray(
            &self,
            origin: Point3,
            direction: openchuck_types::geometry::UnitVec3,
            max_distance: f64,
        ) -> Option<crate::surface::RayHit> {
            self.part.cast_ray(origin, direction, max_distance)
        }

        fn tessellation(&self) -> &openchuck_types::mesh::TriangleMesh {
            self.part.tessellation()
        }

        fn drop_tool(
            &self,
            profile: &openchuck_types::tool::RevolvedProfile,
            line: &crate::cutter::ToolLine,
        ) -> Option<crate::cutter::Contact> {
            self.part.drop_tool(profile, line)
        }

        fn tool_gap(
            &self,
            profile: &openchuck_types::tool::RevolvedProfile,
            line: &crate::cutter::ToolLine,
            query: &crate::gap::GapQuery,
        ) -> Option<crate::gap::ToolGap> {
            self.part.tool_gap(profile, line, query).map(|mut g| {
                if line.origin.x > 1.0 {
                    g.lower -= self.less;
                }
                g
            })
        }

        fn tool_gap_accuracy(&self) -> f64 {
            self.accuracy
        }
    }

    /// Decision record 0775: ends that both leave the stock to leave are
    /// alike though the gap query reads one of them less by its own error.
    /// It is allowed for no more than four tolerances (0.04 mm here), and
    /// not where a dropped tool shows that less than the stock to leave,
    /// less the tolerance, would be left on the way.
    #[test]
    fn req_op_14_req_op_12_the_gap_query_s_own_error_does_not_lift_a_link() {
        let floor = || slab((-10.0, 10.0), 5.0, 10.0);
        let link = |part: &_, less: f64, accuracy: f64| {
            let surface = ReadsLow {
                part: crate::MeshSurface::new(part).unwrap(),
                less,
                accuracy,
            };
            let none = Pins(Vec::new());
            link_on(&surface, &none, 0.0, 0.2, (0.0, 10.2), (2.0, 10.2)).0 == StayDown::Made
        };
        assert!(link(&floor(), 0.03, 0.03));
        // The same reading from a query without such an error is a real
        // difference between the ends.
        assert!(!link(&floor(), 0.03, 0.0));
        assert!(!link(&floor(), 0.09, 0.09));
        let bump = both(floor(), &slab((0.4, 0.7), 10.0, 10.03));
        assert!(!link(&bump, 0.03, 0.03));
    }

    /// Decision record 0775: a link no longer than a quarter of the tool's
    /// radius is not held to the stock its passes meet. A pin stands midway,
    /// 0.998 mm across from a tool of radius 1 mm, so the tool brushes it
    /// there and at neither end. The short link stays down; one 1 mm long
    /// does not.
    #[test]
    fn req_op_14_req_op_29_a_very_short_link_is_not_held_to_the_stock_beside_it() {
        let surface = crate::MeshSurface::new(&slab((-10.0, 10.0), 5.0, 10.0)).unwrap();
        let link = |long: f64| {
            let round = (0.998_f64 / 12.0).asin().to_degrees();
            let pin = Pins(vec![(0.5 * long, round, 11.99, 12.0)]);
            link_on(&surface, &pin, 0.0, 0.0, (0.0, 10.0), (long, 10.0)).0 == StayDown::Made
        };
        assert!(link(0.2));
        assert!(!link(1.0));
    }

    /// Decision record 0775: near the rotary axis the tip hardly moves while
    /// A turns, but the tool above it swings through the stock, so such a
    /// link is not a short one. A pin stands 3 mm out, just past the side of
    /// the tool of radius 1 mm at one end of a turn of 90 degrees.
    #[test]
    fn req_op_14_req_op_29_a_turn_near_the_axis_is_held_to_the_stock() {
        let surface = crate::MeshSurface::new(&slab((50.0, 60.0), 5.0, 10.0)).unwrap();
        let link = |pins: Vec<_>, turn: f64| {
            let (from, to) = ((0.0, 0.1, 0.0), (0.0, 0.1, turn));
            link_turning(&surface, &Pins(pins), 0.0, 0.0, from, to).0 == StayDown::Made
        };
        let beside = (1.04_f64 / 3.0).asin().to_degrees();
        for turn in [90.0, -90.0] {
            assert!(link(Vec::new(), turn));
            assert!(!link(vec![(0.0, beside.copysign(turn), 2.99, 3.0)], turn));
        }
    }

    /// Decision record 0775: two ends that leave the same, a little less
    /// than the operation's stock, as in a selection with less of its own,
    /// are held to what they leave, whatever the gap query's error.
    #[test]
    fn req_op_14_req_op_12_ends_that_leave_a_little_less_alike_stay_down() {
        let link = |part: &_, accuracy: f64| {
            let surface = ReadsLow {
                part: crate::MeshSurface::new(part).unwrap(),
                less: 0.0,
                accuracy,
            };
            let none = Pins(Vec::new());
            link_on(&surface, &none, 0.0, 0.2, (0.0, 10.17), (2.0, 10.17)).0 == StayDown::Made
        };
        let floor = || slab((-10.0, 10.0), 5.0, 10.0);
        for accuracy in [0.0, 0.03] {
            assert!(link(&floor(), accuracy), "{accuracy}");
            // Less than the ends leave is still not let through.
            let bump = both(floor(), &slab((0.4, 0.7), 10.0, 10.03));
            assert!(!link(&bump, accuracy), "{accuracy}");
        }
    }

    /// A rib 0.06 mm thick across the way, standing 0.06 mm over the floor
    /// at height 10.
    fn rib(x: f64) -> openchuck_types::mesh::TriangleMesh {
        slab((x - 0.03, x + 0.03), 10.0, 10.06)
    }

    /// A part met only between the samples of a link: a 2 mm ball on a 3.5 mm
    /// link is sampled each 0.5 mm, and the rib stands midway between two.
    /// The round of the ball is 0.02 mm up over the rib at either, so each
    /// sample stands within the layer the cheap check allows, and only the
    /// gap proof over the whole move sees the 0.06 mm cut.
    #[test]
    fn req_op_12_req_nfr_12_a_link_that_cuts_only_between_its_samples_is_not_proven() {
        let floor = || slab((-10.0, 10.0), 5.0, 10.0);
        let link = |part: &_| link_over(part, 0.0, 0.0, (0.0, 10.0), (3.5, 10.0)).0;
        assert!(link(&floor()) == StayDown::Made);
        assert!(link(&both(floor(), &rib(1.75))) == StayDown::Unproven);
    }

    /// Of passes across a floor 1.5 mm apart, how many of the links between
    /// them lift, with a rib between the first `ribs` pairs.
    fn links_that_lift(passes: usize, ribs: usize) -> Vec<bool> {
        let apart = 1.5;
        let floor = slab((-5.0, apart * passes as f64 + 5.0), 5.0, 10.0);
        let part = (0..ribs).fold(floor, |part, k| both(part, &rib(apart * (k as f64 + 0.5))));
        let surface = crate::MeshSurface::new(&part).unwrap();
        let tags = openchuck_types::ir::PathTags {
            operation: "op".into(),
            setup: "setup".into(),
            tool: "tool".into(),
        };
        let machine = MachineProfile::example_x_rotary();
        let token = openchuck_types::job::CancelToken::new();
        let context = JobContext::new(&token, &openchuck_types::job::NoProgress);
        link_between_across(
            2.0,
            0.0,
            (0.0, 10.0, 0.0),
            (0.0, 10.0, 0.0),
            |b, _, common| {
                let stock = Pins(Vec::new());
                let input = StrategyInput {
                    surface: &surface,
                    stock: &stock,
                    collision: &AcceptAll,
                    tool: b.profile,
                    rotary: b.rotary,
                    clearance: machine.clearance,
                    max_feeds: machine.max_feeds,
                    tags: &tags,
                    facing: None,
                    keep_out: &[],
                    shank: None,
                };
                let rows: Vec<Pass> = (0..passes)
                    .map(|k| {
                        let side = if k % 2 == 0 { 2.0 } else { -2.0 };
                        let point = |across: f64| {
                            let at = AxisPosition {
                                along: apart * k as f64,
                                across,
                                height: 10.0,
                            };
                            let tip = b.rotary.to_model(at, Degrees(0.0));
                            CutPoint {
                                tip,
                                a: Degrees(0.0),
                                contact: tip,
                            }
                        };
                        Pass {
                            low_link: true,
                            points: vec![point(-side), point(side)],
                            ..Pass::default()
                        }
                    })
                    .collect();
                let path = assemble(&rows, &input, common, &context).unwrap();
                let mut lifted = Vec::new();
                let mut up = None;
                for s in &path.group.segments {
                    if s.kind == MoveKind::Cutting {
                        lifted.extend(up.take());
                        up = Some(false);
                    } else if let Some(up) = &mut up {
                        *up |= b.rotary.to_axis(s.end.tip, s.end.a).height > 10.1;
                    }
                }
                lifted
            },
        )
    }

    /// Decision record 0773: links that fail the gouge proof cost the most,
    /// so an assembly tries on while no more than [`STAY_DOWN_PATIENCE`]
    /// more have failed than stayed down, and then stops. With 16 failed the
    /// clear links after them still stay down; with one more none does.
    #[test]
    fn req_op_14_req_nfr_04_an_assembly_stops_trying_links_after_sixteen_more_failed_proofs() {
        assert_eq!(STAY_DOWN_PATIENCE, 16);
        for (ribs, tried_on) in [(3, true), (16, true), (17, false)] {
            let lifted = links_that_lift(22, ribs);
            let expected: Vec<bool> = (0..21).map(|k| k < ribs || !tried_on).collect();
            assert_eq!(lifted, expected, "{ribs} ribs");
        }
    }

    /// Decision record 0773: a move need only leave the operation's stock.
    /// Both ends stand 0.6 mm off the part and the middle 0.35 mm: with
    /// 0.3 mm to leave the link stays down, and with 0.4 mm it does not.
    #[test]
    fn req_op_12_req_op_14_a_link_leaves_the_stock_to_leave_all_along() {
        let part = both(slab((-10.0, 10.0), 5.0, 9.4), &slab((1.0, 2.0), 9.4, 9.65));
        assert!(stays_down_over(&part, 0.3, (-0.5, 10.0), (3.4, 10.0)));
        assert!(!stays_down_over(&part, 0.4, (-0.5, 10.0), (3.4, 10.0)));
    }

    /// The stock to leave holds round a sharp edge too (OP-11). A 2 mm ball
    /// passes a ridge 0.2 mm wide, its axis 0.8 mm outside the ridge's side:
    /// 0.30 mm over the ridge's top as each face measures it, and 0.20 mm
    /// from the edge itself. With 0.28 mm to leave the link is not kept down;
    /// with 0.19 mm it is.
    #[test]
    fn req_op_11_req_op_12_a_link_leaves_the_stock_to_leave_at_a_sharp_edge() {
        let ridge = slab((0.9, 1.1), 5.0, 10.0);
        let link = |leave| stays_down_beside(&ridge, 5.8, leave, (-1.0, 9.9), (3.0, 9.9));
        assert!(link(0.19));
        assert!(!link(0.28), "the stock at the edge was cut thinner");
    }

    /// A link that goes down takes the place of a plunge, so it goes down no
    /// faster than the plunge feed (OP-14, decision record 0773): 2 mm at 300
    /// mm/min is 0.4 s, whether straight down or on a slope, though the
    /// cutting feed is 1,000 mm/min. Going up is not held to it.
    #[test]
    fn req_op_14_a_link_goes_down_no_faster_than_the_plunge_feed() {
        let floor = slab((-10.0, 10.0), 5.0, 10.0);
        let link = |to| link_seconds(&floor, 0.0, 0.0, (0.0, 12.0), to).unwrap();
        assert!(link((0.0, 10.0)) >= 0.4);
        assert!(link((1.0, 10.0)) >= 0.4);
        let up = link_seconds(&floor, 0.0, 0.0, (0.0, 10.0), (0.0, 12.0)).unwrap();
        assert!(up < 0.2, "{up}");
    }

    /// Review of #1236: one part's read bounds every position of the tool in
    /// the part. A 2 mm ball turns 40 degrees at X 0 and moves 3 mm along X
    /// at a link height of 20 mm, over pins at X 0.4 and 1.5, standing to
    /// 12 mm at angles across the part. The tool is placed at 401 positions
    /// along each part; every pin point within its radius, at its height
    /// along the tool's axis there, must be no higher than the part's
    /// read. A pin out of line with the part's middle is highest in the
    /// position in line with it, which only the lift reaches.
    #[test]
    fn req_op_14_req_nfr_12_a_part_of_a_link_bounds_every_position_in_it() {
        link_between(2.0, (0.0, 10.0, 0.0), (3.0, 10.0, 40.0), |b, head, _| {
            let pins = Pins(
                [3.0, 9.0, 17.0, 26.0, 31.0, 38.0]
                    .iter()
                    .flat_map(|&a| [(0.4, a, 5.0, 12.0), (1.5, a, 5.0, 12.0)])
                    .collect(),
            );
            let points = pins.points();
            let sweep = Sweep::new(b, &pins, head, 20.0);
            let rotary = b.rotary;
            for (f0, f1) in [(0.0, 0.5), (0.5, 1.0), (0.0, 1.0), (0.1, 0.35)] {
                let (top, _) = sweep.part_top(&rotary, &pins, f0, f1).unwrap();
                for k in 0..=400 {
                    let f = f0 + (f1 - f0) * f64::from(k) / 400.0;
                    let a = Degrees(40.0 * f);
                    for q in &points {
                        let p = rotary.to_axis(*q, a);
                        let off = (p.along - 3.0 * f).hypot(p.across);
                        assert!(
                            off > 1.0 || p.height <= top + 1e-9,
                            "part {f0}..{f1}: a pin point at {p:?} stands over the read {top}"
                        );
                    }
                }
            }
        });
    }

    /// Review of #1236: a part's read bounds every position of a tool whose
    /// axis is off the rotary axis. The turn is about the rotary axis, so a
    /// point under the tool `across` it is lifted by up to that distance and
    /// the tool's radius, times the turn. A 2 mm ball 8 mm across the rotary
    /// axis turns 40 degrees and moves 3 mm along X at a link height of
    /// 20 mm, over a pin at X 0.4 from 8.5 to 9.5 mm out, placed in turn
    /// every 3 degrees from -90 to 90, with stock elsewhere reaching 19 mm.
    /// The tool is placed at 201 positions along each part; every pin point
    /// within its radius, at its height along the tool's axis there, must be
    /// no higher than the part's read.
    #[test]
    fn req_op_14_req_sim_06_req_nfr_12_an_off_axis_turning_link_bounds_every_position() {
        let across = 8.0;
        link_between_across(
            2.0,
            across,
            (0.0, 10.0, 0.0),
            (3.0, 10.0, 40.0),
            |b, head, _| {
                let rotary = b.rotary;
                for k in 0..=60 {
                    let a = f64::from(k) * 3.0 - 90.0;
                    let pins = Pins(vec![(0.4, a, 8.5, 9.5), (30.0, 0.0, 18.0, 19.0)]);
                    let points = pins.points();
                    let sweep = Sweep::new(b, &pins, head, 20.0);
                    for (f0, f1) in [(0.0, 0.5), (0.5, 1.0), (0.0, 1.0), (0.1, 0.35)] {
                        let (top, _) = sweep.part_top(&rotary, &pins, f0, f1).unwrap();
                        for k in 0..=200 {
                            let f = f0 + (f1 - f0) * f64::from(k) / 200.0;
                            let turn = Degrees(40.0 * f);
                            for q in &points {
                                let p = rotary.to_axis(*q, turn);
                                let off = (p.along - 3.0 * f).hypot(p.across - across);
                                assert!(
                                    off > 1.0 || p.height <= top + 1e-9,
                                    "part {f0}..{f1}, pin at A {a}: a point at {p:?} \
                                     stands over the read {top}"
                                );
                            }
                        }
                    }
                }
            },
        );
    }

    /// A 6 mm ball with 10 mm flutes, a builder for it, and a record of
    /// nine positions 2 mm apart about the origin with their tips at Z 1:
    /// the cutting part reaches Z 11 (decision record 0750).
    fn cut_round_the_origin<R>(run: impl FnOnce(&Builder<'_>, &cut_so_far::CutSoFar) -> R) -> R {
        let machine = MachineProfile::example_x_rotary();
        let rotary = RotaryMapping::of_profile(&machine);
        let profile = Tool {
            shape: ToolShape::BallEnd,
            diameter: Millimetres(6.0),
            flute_length: Millimetres(10.0),
            overall_length: Millimetres(50.0),
            shank_diameter: Millimetres(6.0),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap();
        let mut cut = cut_so_far::CutSoFar::new(&profile).unwrap();
        for x in [-2.0, 0.0, 2.0] {
            for y in [-2.0, 0.0, 2.0] {
                let tip = rotary.to_model(
                    AxisPosition {
                        along: x,
                        across: y,
                        height: 1.0,
                    },
                    Degrees(0.0),
                );
                // At A 0 the model frame is the axes' own, the tool up Z.
                assert_eq!((tip.x, tip.y, tip.z), (x, y, 1.0));
                let p = CutPoint {
                    tip,
                    a: Degrees(0.0),
                    contact: tip,
                };
                cut.add_pass(&rotary, &[p], &[]);
            }
        }
        let b = Builder {
            rotary,
            tool_radius: 3.0,
            profile: &profile,
            max_feeds: machine.max_feeds,
            collision: &AcceptAll,
            pose: ToolPose {
                tip: Point3::ORIGIN,
                axis: rotary.tool_axis(Degrees(0.0)),
                a: Degrees(0.0),
            },
            contact: Point3::ORIGIN,
            segments: Vec::new(),
            notes: Vec::new(),
            raised_entries: 0,
            steep_ramps: Vec::new(),
            fallback_plunges: Vec::new(),
            ramp_loads: Vec::new(),
            steepened_ramps: Vec::new(),
            nubs: Vec::new(),
            reversed_ramps: Vec::new(),
            on_axis_ramps: Vec::new(),
            straight_plunges: Vec::new(),
        };
        run(&b, &cut)
    }

    const OVER_THE_ORIGIN: AxisPosition = AxisPosition {
        along: 0.0,
        across: 0.0,
        height: 0.0,
    };

    #[test]
    fn req_op_11_req_op_12_a_ramp_reads_the_tops_left_where_its_lines_find_the_same() {
        // A floor at Z 0 and a 0.1 mm column to Z 10 between the lines the
        // probe casts (its first ring is 0.75 mm out), which the earlier
        // passes cut: the lines find the floor with or without the record,
        // but the tops over discs with the record taken away show the
        // column gone, so the entry starts low, never below the floor.
        cut_round_the_origin(|b, cut| {
            let stock = cut_so_far::Pillar {
                slab: 0.0,
                column: (0.375, 0.0, 10.0),
                outer: Some(40.0),
                discs: true,
            };
            let less = cut_so_far::LessCut::new(&stock, cut);
            let view = View {
                stock: &less,
                wide: false,
                less: Some(&less),
            };
            let d = footprint_entry(b, view, OVER_THE_ORIGIN, Degrees(0.0), 20.0, 30.0).unwrap();
            assert!(d > 16.0, "the cut column still bounds the entry: {d}");
            assert!(d <= 20.0 + 1e-9, "{d}");
            // Without the record the column bounds it.
            let whole = View {
                stock: &stock,
                wide: false,
                less: None,
            };
            let d = footprint_entry(b, whole, OVER_THE_ORIGIN, Degrees(0.0), 20.0, 30.0).unwrap();
            assert!(d < 10.0 + 1e-9, "{d}");
        });
    }

    #[test]
    fn req_op_12_a_wide_probe_lowered_by_its_rays_alone_is_not_trusted() {
        // A slab to Z 10 that the earlier passes cut down to Z 1 about the
        // origin, in a stock that gives no tops over discs and no reach from
        // the rotary axis: the footprint's rays find it lower, but nothing
        // bounds the stock between them, so the stock's own probe stands.
        cut_round_the_origin(|b, cut| {
            let stock = cut_so_far::Pillar {
                slab: 10.0,
                column: (0.375, 0.0, 10.0),
                outer: None,
                discs: false,
            };
            let less = cut_so_far::LessCut::new(&stock, cut);
            let view = View {
                stock: &less,
                wide: true,
                less: Some(&less),
            };
            let d = footprint_entry(b, view, OVER_THE_ORIGIN, Degrees(0.0), 20.0, 30.0).unwrap();
            assert!((d - 10.0).abs() < 1e-9, "{d}");
        });
    }
}

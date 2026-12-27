// SPDX-License-Identifier: AGPL-3.0-or-later
//! The `Strategy` interface and registry (OP-16; architecture section 5.2;
//! decision record 0018 item 6).
//!
//! A strategy turns its inputs into **passes**: ordered cut points, each a
//! tool tip, an A angle and the cutter contact point. Everything a pass needs
//! after that is a shared service every strategy gets the same way
//! ([`crate::assemble`]): A-axis management (OP-15), linking and retracts
//! through the clearance geometry (OP-14), and the contact feed and segment
//! durations written into the IR (OP-13). A new strategy implements
//! [`Strategy`] and is added to a [`Registry`]; nothing else changes.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use openchuck_types::geometry::Point3;
use openchuck_types::ir::PathTags;
use openchuck_types::job::JobContext;
use openchuck_types::machine::{Clearance, MaxFeeds};
use openchuck_types::tool::profile::RevolvedProfile;
use openchuck_types::units::Degrees;

use crate::assemble::{GeneratedPath, ShankBreak, Unreached, assemble_limited};
use crate::error::{PathError, Result};
use crate::notice::{Notice, topic};
use crate::params::{
    CommonParameters, EntryParameters, EntryStyle, Joins, ParameterSchema, ParameterValue,
    Parameters,
};
use crate::region::{BoundaryLimits, RegionConstraint};
use crate::rotary::RotaryMapping;
use crate::stock::{CollisionOracle, StockModel};
use crate::surface::SurfaceSource;

/// One point of a pass, in the model frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutPoint {
    /// The tool tip.
    pub tip: Point3,
    /// The rotary angle. Any equivalent by whole turns will do: the assembly
    /// makes A continuous and fits it to the machine's range (OP-15).
    pub a: Degrees,
    /// The cutter contact point, where the feed applies (OP-13).
    pub contact: Point3,
}

/// The material as it is when a pass starts, for a strategy that removes
/// material in stages (rotary roughing, decision record 0033). The shared
/// services use it for the pass's entry, its leave and the link from the
/// pass before it (OP-14), in place of the setup's stock, which does not
/// know what the operation itself has already cut.
#[derive(Clone)]
pub struct PassStock(pub Arc<dyn StockModel>);

impl std::fmt::Debug for PassStock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl PartialEq for PassStock {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// A run of cut points cut without lifting the tool.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pass {
    /// Starts a complete helical traversal (e.g. a new roughing layer), not a
    /// fragment separated by a gap. Shared assembly may mark the existing
    /// clear transition for a nonmoving controller reset (decision 0247).
    pub helical_pass_start: bool,
    /// The link from the pass before this one may stay low: the approach
    /// distance above the highest stock under the tool along the whole
    /// link, where that is below the retract height, instead of going up to
    /// it (OP-14; axial and indexed finishing with `link_height` set to
    /// `low`; decision 0496). A pass that carries its own `stock` is linked
    /// that way already. False links at the retract height.
    pub low_link: bool,
    /// The points, in cutting order.
    pub points: Vec<CutPoint>,
    /// The material when this pass starts, if the strategy tracks it. Passes
    /// that have it are linked without a retract to the clearance cylinder
    /// where the link is clear of it (decision record 0033 item 6).
    pub stock: Option<PassStock>,
    /// Indices into `points` of the points reached by a rapid move instead of
    /// at the cutting feed: the retract and the return of a peck in a
    /// drilled hole (OP-10; decision record 0051 item 6). Point 0 is where
    /// the entry ends, so an index of 0 has no move. A pass with rapid points
    /// keeps its contact points as given instead of smoothing them (the path
    /// doubles back on itself).
    pub rapids: Vec<usize>,
    /// Indices into `points` of the points reached at the plunge feed, as an
    /// entry move (`LeadIn`), instead of at the cutting feed: an End facing
    /// band's move along X into the face where there is no air beside it
    /// (decision record 0547 item 1). An index of 0 has no move. Path
    /// fitting's merge at walls leaves a pass with such points as it is, so
    /// the indices keep their points.
    pub plunge_fed: Vec<usize>,
    /// How far from the rotary axis a link into this pass must be before it
    /// turns A, if anywhere: it rises there first, turns A, and comes down.
    /// Round facing gives the whole setup's reach plus the approach
    /// distance, above which Facing's rapid check proves a turning rapid
    /// clear (issue #880). `None` turns A where the link is.
    pub turn_above: Option<f64>,
    /// Whether every move between the pass's points was proven by the
    /// Thorough gouge check (decision record 0729), or, for Limit tool
    /// load's layers with the check off, tested at its ends and middle
    /// (decision record 0767): assembly then keeps its points as they are,
    /// as merging a wall's micro-moves would emit moves the check did not
    /// test (the review of 2 Dec 2026 on `c7fa6a09`).
    pub proven: bool,
}

/// A strategy's passes with what it found worth telling the user, as
/// notices (decision record 0036 item 9; decision record 0536 item 6.1). The
/// notices are added to the generated path's, warnings first.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StrategyOutput {
    /// The passes, as [`Strategy::passes`] gives them.
    pub passes: Vec<Pass>,
    /// What the user should know about the whole toolpath, each with its
    /// level: a warning when the path is made but the user must see it
    /// before using it (decision record 0175), information otherwise.
    pub notices: Vec<Notice>,
    /// Surfaces the strategy found it could not reach with the tool, for a
    /// host to show (OP-20; decision record 0368). Each is also said in a
    /// warning.
    pub unreached: Vec<Unreached>,
    /// Places where the strategy broke a pass because the tool's shank would
    /// meet the part (decision record 0368). Each is also said in a warning.
    pub shank_breaks: Vec<ShankBreak>,
}

impl StrategyOutput {
    /// Its warnings, in order.
    pub fn warnings(&self) -> Vec<&Notice> {
        self.notices.iter().filter(|n| n.is_warning()).collect()
    }

    /// The text of each of its notices that is information, in order.
    pub fn notes(&self) -> Vec<&str> {
        self.notices
            .iter()
            .filter(|n| !n.is_warning())
            .map(|n| n.text.as_str())
            .collect()
    }
}

/// Everything a strategy is given, as plain data and ports (INT-02).
#[derive(Clone, Copy)]
pub struct StrategyInput<'a> {
    /// The surfaces to machine.
    pub surface: &'a dyn SurfaceSource,
    /// The material still to be cut.
    pub stock: &'a dyn StockModel,
    /// Collision queries for links.
    pub collision: &'a dyn CollisionOracle,
    /// The tool's profile (decision record 0012).
    pub tool: &'a RevolvedProfile,
    /// The rotary axis.
    pub rotary: RotaryMapping,
    /// The setup's clearance geometry (SET-06).
    pub clearance: Clearance,
    /// The machine's feed limits.
    pub max_feeds: MaxFeeds,
    /// Tags for the toolpath group.
    pub tags: &'a PathTags,
    /// Whole placed setup for Facing's model-derived targets and extents.
    /// This is separate from selected/composite surfaces and entry clearance;
    /// it is not a complete-tool safety certificate. None preserves legacy
    /// whole-stock Facing and all other strategies (decision0252).
    pub facing: Option<&'a crate::facing::plan::FacingSetup<'a>>,
    /// Model X intervals, as (low, high), that the tool's tip never enters
    /// while it cuts: each held region of the setup widened on both sides by
    /// the tool's largest radius and [`HELD_CLEARANCE`], so no part of the
    /// tool comes within that distance of the gripped length (SET-09;
    /// decision record 0161). The held-region note this crate gives names
    /// [`HELD_CLEARANCE`], so a caller widens by it as well (issue #774). The tool is always
    /// across the rotary axis, so its body spans its tip's X plus and minus
    /// that radius. Passes are cut short where they would enter one, and a
    /// path whose entry, exit or link at feed still would is refused. Empty
    /// for a setup with no held region.
    pub keep_out: &'a [(f64, f64)],
    /// The tool's shank where it is wider than the cutting part, for the
    /// strategies that keep it clear of the part (simultaneous finishing of
    /// hidden surfaces, OP-20; decision record 0368). `None` when the shank
    /// is no wider than the cutting part, or the host does not give it: the
    /// tool above its cutting part is then taken as a cylinder of its
    /// cutting radius, as every drop takes it.
    pub shank: Option<Shank>,
}

/// A tool's shank wider than its cutting part: a cylinder of `radius` from
/// `height` above the tip upwards (the flute length), in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shank {
    /// The shank's radius.
    pub radius: f64,
    /// Where the shank starts, above the tool's tip.
    pub height: f64,
}

impl std::fmt::Debug for StrategyInput<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StrategyInput")
            .field("surface", &self.surface)
            .field("stock", &self.stock)
            .field("rotary", &self.rotary)
            .field("clearance", &self.clearance)
            .field("tags", self.tags)
            .field("keep_out", &self.keep_out)
            .finish_non_exhaustive()
    }
}

/// A part of the surface that is left its own stock to leave in place of the
/// operation's (OP-11 per selection; decision record 0034 item 4). The
/// zones given to a strategy partition the part: where they overlap the
/// largest amount applies, so the host assigns each triangle to one.
#[derive(Clone, Copy)]
pub struct LeaveZone<'a> {
    /// The part of the surface.
    pub surface: &'a dyn SurfaceSource,
    /// The stock to leave on it, in millimetres.
    pub leave: f64,
}

impl std::fmt::Debug for LeaveZone<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LeaveZone")
            .field("leave", &self.leave)
            .finish_non_exhaustive()
    }
}

/// A machining strategy (OP-16).
pub trait Strategy: Send + Sync + std::fmt::Debug {
    /// The registry name an operation stores (`helical_finishing`). Stable:
    /// renaming it breaks saved projects.
    fn name(&self) -> &str;

    /// The name shown to the user.
    fn label(&self) -> &str;

    /// What the strategy does, when to use it and its important limits, in
    /// plain language a reader who is not a machinist can follow. Explain
    /// unavoidable terms; never imply safe output (NFR-12). The host shows
    /// this text during creation and in the inspector's read-only Strategy
    /// block (OP-16; accepted decision 0237).
    fn description(&self) -> &str;

    /// Where the strategy sits in the list a host offers: roughing first,
    /// finishing next, specialist strategies last. Finishing, the default,
    /// covers the strategies that cut the surface of the part.
    fn group(&self) -> StrategyGroup {
        StrategyGroup::Finishing
    }

    /// Which tools a host may drop onto a STEP part's exact faces for this
    /// strategy when the operation's Exact STEP surface contact
    /// ([`contact::parameter::EXACT_CONTACT`](crate::contact::parameter::EXACT_CONTACT))
    /// is on: the surface then answers with
    /// [`BrepSurface::with_exact_drops`](crate::BrepSurface::with_exact_drops)
    /// for a tool the kind supports, and the region, avoid, check and
    /// stock-to-leave sets are exact faces too (decisions 0277 and 0526).
    /// `None`, the default, keeps every drop on the import's tessellation and
    /// the strategy has no such setting. A strategy that returns a kind adds
    /// the setting to its schema with
    /// [`contact::with_switch`](crate::contact::with_switch).
    fn exact_contact(&self) -> Option<crate::contact::ExactContact> {
        None
    }

    /// The target error of the refined tessellation a host places this
    /// operation's drops on, for an operation with `values`: a STEP part's
    /// surface is then made with
    /// [`BrepSurface::with_refined_placement`](crate::BrepSurface::with_refined_placement).
    /// `None`, the default, keeps the drops on the import's tessellation (or
    /// the exact faces, as [`Self::exact_contact`] says).
    fn refined_placement(&self, values: &BTreeMap<String, ParameterValue>) -> Option<f64> {
        let _ = values;
        None
    }

    /// The parameters, including the common ones
    /// ([`ParameterSchema::with_common`]).
    fn schema(&self) -> ParameterSchema;

    /// Active fields for these stored values. A strategy with mode-specific
    /// controls overrides this; the default preserves its existing full schema.
    /// Inactive stored edits are retained by the host, not supplied to passes.
    fn schema_for(&self, _values: &BTreeMap<String, ParameterValue>) -> ParameterSchema {
        self.schema()
    }

    /// Resolve active fields while rejecting genuinely unknown parameter names.
    /// Known inactive fields may remain stored when the user changes mode.
    fn resolve_parameters(&self, values: &BTreeMap<String, ParameterValue>) -> Result<Parameters> {
        let all = self.schema();
        if let Some(name) = values.keys().find(|name| all.get(name).is_none()) {
            return Err(PathError::parameter(
                name,
                "this strategy has no parameter of that name",
            ));
        }
        let active = self.schema_for(values);
        let values = values
            .iter()
            .filter(|(name, _)| active.get(name).is_some())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        active.resolve(&values)
    }

    /// Things to tell the user about `parameters` for `tool` that do not stop
    /// the operation: a setting the strategy cannot use with this tool and
    /// ignores, for example. The host shows them with the operation's notes.
    fn parameter_warnings(&self, _tool: &RevolvedProfile, _parameters: &Parameters) -> Vec<String> {
        Vec::new()
    }

    /// Why the strategy needs a B-rep (STEP) part, when it does: it reads
    /// what only exact faces have (rulings, round holes), so a mesh part
    /// gives it nothing to cut. `None`, the default, for a strategy that
    /// works on a mesh. A host disables the strategy for a mesh part with
    /// this reason before an operation is added (decision record 0174); the
    /// strategy still refuses a mesh itself.
    fn needs_brep_part(&self) -> Option<&str> {
        None
    }

    /// Whether these settings cut the stock in layers no deeper than a
    /// Stepdown the strategy itself holds to the tool's flutes (roughing,
    /// Facing, finishing with Finishing layers on). False, the default: each
    /// pass cuts all the stock above it at once, so the generation warns of a
    /// path whose deepest cut, read along the tool axis from the stock, is
    /// past the tool's flutes ([`crate::flutes::check`]; decision records
    /// 0509 and 0522). A strategy that returns true makes its own flute
    /// check.
    fn cuts_in_layers(&self, _parameters: &Parameters) -> bool {
        false
    }

    /// Whether a cutting move inside a pass that goes down along the tool
    /// axis is slowed, as much as needed and no more, so that the tip goes
    /// down no faster than the plunge feed (OP-11; decision record 0548).
    /// Roughing turns it on: a drop to the layer goes into stock the layer
    /// has not cut. Off by default; finishing keeps its feeds (OI-2134).
    fn limits_descent_feed(&self, _parameters: &Parameters) -> bool {
        false
    }

    /// Whether the strategy works on the material earlier operations left
    /// (rest machining, pencil clean-up; OP-09). The host says so in the
    /// operation's notes when no earlier operation of the setup has made the
    /// stock it is given, because the strategy then sees the setup's own stock.
    fn needs_earlier_operations(&self) -> bool {
        false
    }

    /// Whether the strategy limits its cuts to a region
    /// ([`passes_in_region`](Self::passes_in_region), OP-02). A strategy that
    /// does not is refused for an operation with selections, rather than
    /// cutting outside them.
    fn honours_region(&self) -> bool {
        false
    }

    /// Whether the strategy takes a region's restriction options
    /// ([`RegionConstraint::boundary_limits`] and
    /// [`RegionConstraint::watch`]; decision record 0176). A region that
    /// sets a boundary limit is refused for a strategy that does not, rather
    /// than ignored. Swarf does. For a strategy that does not but honours a
    /// region, the shared services measure the watched surfaces after its
    /// passes are made and warn for each one the tool breaks (decision
    /// record 0229).
    fn honours_restriction_options(&self) -> bool {
        false
    }

    /// As [`passes`](Self::passes), cutting only where `region` allows
    /// (OP-02). The default refuses, so a strategy that has not been written
    /// for regions never cuts outside one.
    fn passes_in_region(
        &self,
        _input: &StrategyInput<'_>,
        _region: &RegionConstraint<'_>,
        _parameters: &Parameters,
        _context: &JobContext<'_>,
    ) -> Result<Vec<Pass>> {
        Err(PathError::refused(
            crate::topic::REGION,
            format!(
                "the strategy '{}' cannot be limited to a region",
                self.name()
            ),
        ))
    }

    /// The passes, limited to `region` when given, with notes for the user.
    /// The default runs [`passes`](Self::passes) or
    /// [`passes_in_region`](Self::passes_in_region) and has no notes.
    fn passes_with_notes(
        &self,
        input: &StrategyInput<'_>,
        region: Option<&RegionConstraint<'_>>,
        parameters: &Parameters,
        context: &JobContext<'_>,
    ) -> Result<StrategyOutput> {
        let passes = match region {
            Some(region) => self.passes_in_region(input, region, parameters, context)?,
            None => self.passes(input, parameters, context)?,
        };
        Ok(StrategyOutput {
            passes,
            notices: Vec::new(),
            unreached: Vec::new(),
            shank_breaks: Vec::new(),
        })
    }

    /// Whether the strategy leaves each zone its own stock to leave
    /// ([`passes_in_zones`](Self::passes_in_zones)). A strategy that does not
    /// is refused for zones, rather than leaving the wrong amount.
    fn honours_leave_zones(&self) -> bool {
        false
    }

    /// As [`passes_with_notes`](Self::passes_with_notes), leaving each of
    /// `zones` its own stock to leave, with the notes and warnings the
    /// strategy gives, so a warning that must be acknowledged reaches the
    /// host on this route too (decision record 0239). The default refuses.
    fn passes_in_zones(
        &self,
        _input: &StrategyInput<'_>,
        _region: Option<&RegionConstraint<'_>>,
        _zones: &[LeaveZone<'_>],
        _parameters: &Parameters,
        _context: &JobContext<'_>,
    ) -> Result<StrategyOutput> {
        Err(PathError::refused(
            crate::topic::SELECTION_SET,
            format!(
                "the strategy '{}' cannot leave different stock on different selections",
                self.name()
            ),
        ))
    }

    /// The passes for `input` and the resolved `parameters`. Long work
    /// checks `context` for cancellation and reports progress through it.
    fn passes(
        &self,
        input: &StrategyInput<'_>,
        parameters: &Parameters,
        context: &JobContext<'_>,
    ) -> Result<Vec<Pass>>;

    /// Validate the final canonical operation path before it is returned.
    /// All generation entry points call this once after keep-out processing,
    /// entry/link/retract assembly, shared checks and diagnostic attachment.
    /// Returning an error refuses the operation without a usable partial path.
    /// The default leaves existing strategies and their diagnostics unchanged.
    /// Long validation honours cancellation through `context`.
    ///
    /// This hook cannot mutate the path. Connection between operations and
    /// posting happen later and require any applicable separate validation.
    /// Owner-approved FACING interface under decision0252 (OP-24/OP-12).
    fn validate_path(
        &self,
        _input: &StrategyInput<'_>,
        _parameters: &Parameters,
        _path: &GeneratedPath,
        _context: &JobContext<'_>,
    ) -> Result<()> {
        Ok(())
    }
}

/// Runs `strategy` and assembles its passes into a toolpath group: checks
/// the parameter values against its schema, makes the passes, then applies
/// the shared services (A-axis management, linking, timing).
pub fn generate(
    strategy: &dyn Strategy,
    input: &StrategyInput<'_>,
    values: &BTreeMap<String, ParameterValue>,
    context: &JobContext<'_>,
) -> Result<GeneratedPath> {
    generate_with(strategy, input, None, &[], values, context)
}

/// As [`generate`], cutting only where `region` allows (OP-02). Fails for a
/// strategy that does not honour regions.
pub fn generate_in_region(
    strategy: &dyn Strategy,
    input: &StrategyInput<'_>,
    region: &RegionConstraint<'_>,
    values: &BTreeMap<String, ParameterValue>,
    context: &JobContext<'_>,
) -> Result<GeneratedPath> {
    generate_with(strategy, input, Some(region), &[], values, context)
}

/// As [`generate`] or [`generate_in_region`], leaving each of `zones` its own
/// stock to leave (OP-11 per selection; decision record 0034 item 4). The
/// zones cover the part; the operation's own value is only the default for a
/// host that gives none. The entry checks use the largest amount, so an entry
/// never comes closer to any part than its stock to leave. Fails for a
/// strategy that does not honour zones, or for a negative or non-finite
/// amount.
pub fn generate_in_zones(
    strategy: &dyn Strategy,
    input: &StrategyInput<'_>,
    region: Option<&RegionConstraint<'_>>,
    zones: &[LeaveZone<'_>],
    values: &BTreeMap<String, ParameterValue>,
    context: &JobContext<'_>,
) -> Result<GeneratedPath> {
    generate_with(strategy, input, region, zones, values, context)
}

/// Runs the strategy and writes every position in what it tells the user in
/// the work frame of the context (decision record 0699): the strategies and
/// the shared services work in the setup frame, and a message writes a
/// position with [`crate::words`], which this settles once, so no message
/// has to know the setup's work zero.
fn generate_with(
    strategy: &dyn Strategy,
    input: &StrategyInput<'_>,
    region: Option<&RegionConstraint<'_>>,
    zones: &[LeaveZone<'_>],
    values: &BTreeMap<String, ParameterValue>,
    context: &JobContext<'_>,
) -> Result<GeneratedPath> {
    let frame = context.work_frame();
    generate_unsettled(strategy, input, region, zones, values, context)
        .map(|mut path| {
            for notice in &mut path.notices {
                notice.text = crate::words::settle(&notice.text, frame);
            }
            path
        })
        .map_err(|error| error.settled(frame))
}

fn generate_unsettled(
    strategy: &dyn Strategy,
    input: &StrategyInput<'_>,
    region: Option<&RegionConstraint<'_>>,
    zones: &[LeaveZone<'_>],
    values: &BTreeMap<String, ParameterValue>,
    context: &JobContext<'_>,
) -> Result<GeneratedPath> {
    // The strategy drops its tool on the input's surface and, with leave
    // zones, on each zone's own, so the region allows for those surfaces'
    // contact accuracy as well as each set's (issue #1255).
    let dropped_on: Vec<&dyn SurfaceSource> = std::iter::once(input.surface)
        .chain(zones.iter().map(|z| z.surface))
        .collect();
    let region = region.map(|r| r.for_contacts_on(&dropped_on));
    let region = region.as_ref();
    let parameters = strategy.resolve_parameters(values)?;
    if let Some(bad) = zones.iter().find(|z| !z.leave.is_finite() || z.leave < 0.0) {
        return Err(PathError::refused(
            crate::topic::SELECTION_SET,
            format!("a stock to leave of {} mm is not zero or more", bad.leave),
        ));
    }
    // A strategy that does not take restriction options still takes watched
    // surfaces if it honours a region: the shared services measure them
    // (decision record 0229 item 1). A boundary limit turned off has a
    // meaning for swarf only (item 2).
    if !strategy.honours_restriction_options()
        && region.is_some_and(|r| r.boundary_limits != BoundaryLimits::default())
    {
        return Err(PathError::refused(
            crate::topic::REGION,
            format!(
                "{} takes no options on its boundary set: a boundary limit turned off is built for \
             swarf only",
                strategy.label()
            ),
        ));
    }
    make_whole_if_need_be(strategy, input, region, zones, &parameters, context)
}

/// Runs `strategy`, and again where interrupting its main passes did harm.
///
/// Interrupting a main pass can ask for entries and points an uninterrupted
/// one does not need. An entry that does not fit, or too many points, refuses
/// the operation, and a ramp with too little room is a straight plunge, for
/// which the host refuses a tool that cannot cut straight down. No operation
/// is refused for the order of its passes: it is made again, interrupting a
/// main pass only where the entries fit, and then not at all. Where every
/// path has straight plunges, the one with the fewest is kept (decision record
/// 0775; NFR-07).
fn make_whole_if_need_be(
    strategy: &dyn Strategy,
    input: &StrategyInput<'_>,
    region: Option<&RegionConstraint<'_>>,
    zones: &[LeaveZone<'_>],
    parameters: &Parameters,
    context: &JobContext<'_>,
) -> Result<GeneratedPath> {
    let style = EntryParameters::read(parameters)?.style;
    // What came of the first run with main passes interrupted, in words, and
    // of the paths with straight plunges in them the one with the fewest, the
    // first of those with as many: it has the most passes joined.
    let mut why: Option<String> = None;
    let mut fewest: Option<GeneratedPath> = None;
    let mut joins = Joins::Anywhere;
    loop {
        let asked = parameters.with_joins(joins);
        let made = generate_once(strategy, input, region, zones, &asked, context);
        let interrupted = joins != Joins::Nowhere && asked.interrupted().is_marked();
        match made {
            Err(stop @ PathError::Cancelled) => return Err(stop),
            Err(refusal) if interrupted && !matches!(refusal, PathError::OutOfMemory { .. }) => {
                why.get_or_insert_with(|| {
                    let text = match refusal {
                        PathError::Refused { text, .. } => text,
                        other => other.to_string(),
                    };
                    format!("the operation could not be made ({text})")
                });
            }
            // A path with plunges is better than none.
            Err(refusal) => return fewest.ok_or(refusal),
            Ok(path) if style == EntryStyle::Ramp && !path.straight_plunges.is_empty() => {
                let count = path.straight_plunges.len();
                let best = match fewest.take() {
                    Some(best) if best.straight_plunges.len() <= count => best,
                    _ if interrupted => path,
                    _ => said_whole(path, why.as_deref()),
                };
                if !interrupted {
                    return Ok(best);
                }
                fewest = Some(best);
                // Whole main passes may have some as well, but fewer.
                why.get_or_insert_with(|| {
                    "a ramp would have too little room in more places, and the tool would go \
                     straight down into the stock there"
                        .to_owned()
                });
            }
            Ok(path) if interrupted => return Ok(path),
            Ok(path) => return Ok(said_whole(path, why.as_deref())),
        }
        joins = match joins {
            // A plunge needs no room, so there is nothing to try.
            Joins::Anywhere if style != EntryStyle::Plunge => Joins::WhereEntered,
            _ => Joins::Nowhere,
        };
    }
}

/// `path` with a note that no main pass is interrupted, `why` saying what
/// came of it where some were; as it is where none was.
fn said_whole(mut path: GeneratedPath, why: Option<&str>) -> GeneratedPath {
    path.notices.extend(why.map(crate::order::kept_whole_note));
    path
}

/// One run of `strategy` with `parameters`, assembled and checked.
fn generate_once(
    strategy: &dyn Strategy,
    input: &StrategyInput<'_>,
    region: Option<&RegionConstraint<'_>>,
    zones: &[LeaveZone<'_>],
    parameters: &Parameters,
    context: &JobContext<'_>,
) -> Result<GeneratedPath> {
    let mut common = CommonParameters::read(parameters)?;
    let entry = EntryParameters::read(parameters)?;
    let watched = region
        .filter(|_| !strategy.honours_restriction_options())
        .map_or(&[][..], |r| r.watch);
    let operation_leave = common.stock_to_leave.0;
    context.check_cancelled()?;
    let output = if zones.is_empty() {
        strategy.passes_with_notes(input, region, parameters, context)?
    } else {
        let most = zones
            .iter()
            .fold(common.stock_to_leave.0, |m, z| m.max(z.leave));
        common.stock_to_leave = openchuck_types::units::Millimetres(most);
        strategy.passes_in_zones(input, region, zones, parameters, context)?
    };
    let StrategyOutput {
        passes,
        notices,
        unreached,
        shank_breaks,
    } = output;
    // Warnings first, then information, each in the order given, as the
    // host has always read them (decision record 0175).
    let (mut warnings, notes): (Vec<Notice>, Vec<Notice>) =
        notices.into_iter().partition(Notice::is_warning);
    context.check_cancelled()?;
    warnings.extend(crate::region::watched_warnings(
        &passes,
        input,
        watched,
        operation_leave,
        common.tolerance.get().0,
        context,
    )?);
    context.check_cancelled()?;
    let mid = part_middle(input);
    let (passes, notes) = keep_clear(passes, notes, input.keep_out, mid)?;
    // The operation's Lowest tip Z, for every strategy (OP-30; decision
    // record 0772): each tip below it is lifted to it along the tool axis
    // before the passes are assembled, so the entries, links and feeds are
    // made from the lifted points. Off, the passes are unchanged.
    let tip_limit = crate::lowest_tip::limit(parameters)?;
    let (passes, unreached) = match tip_limit {
        Some(limit) => {
            let applied = crate::lowest_tip::apply(
                passes,
                input,
                limit,
                common.tolerance.get().0,
                common.stepover.0,
                crate::lowest_tip::Extras {
                    guards: guard_surfaces(region),
                    leave: operation_leave,
                    zones,
                    ..Default::default()
                },
            );
            warnings.extend(applied.warning);
            let mut unreached = unreached;
            unreached.extend(applied.unreached);
            (applied.passes, unreached)
        }
        None => (passes, unreached),
    };
    let mut path = {
        let _timing = context.time_stage("assembly");
        // A roughing drop goes down no faster than the plunge feed
        // (decision record 0548).
        let descent = strategy
            .limits_descent_feed(parameters)
            .then_some(common.plunge_feed);
        assemble_limited(
            &passes,
            input,
            &common,
            &entry,
            descent,
            // The faces a lead or helix is checked against as well: the
            // faces next to the face set, which swarf alone is given
            // (decision record 0682; issue #572), with the pass's own cut
            // allowed; for every other strategy limited to a selection, the
            // part's faces outside it, with the tolerance only (decision
            // record 0701; issue #957).
            region.and_then(|r| match r.neighbours {
                Some(faces) => Some((faces, crate::assemble::Allowance::PassCut)),
                None if strategy.name() == crate::swarf::NAME => None,
                None => r
                    .outside
                    .map(|faces| (faces, crate::assemble::Allowance::Tolerance)),
            }),
            context,
        )?
    };
    // The flutes against the deepest cut (TL-04, NFR-07; decision records
    // 0509 and 0522), on the path as assembly wrote it: its angles are the
    // ones the tool turns through.
    if !strategy.cuts_in_layers(parameters) {
        let _timing = context.time_stage("flute check");
        // Finishing layers is offered only where the operation shows it:
        // Limit tool load hides it (OP-29; the owner's answer A to decision
        // record 0698, Q4; CodeRabbit on #1136).
        let limited = parameters
            .flag(crate::load_relief::parameter::LIMIT_TOOL_LOAD)
            .unwrap_or(false);
        let layers = (strategy
            .schema()
            .get(crate::finishing::parameter::FINISHING_LAYERS)
            .is_some()
            && !limited)
            .then_some(crate::finishing::parameter::FINISHING_LAYERS);
        // A warning, not a refusal (decision record 0522): the path is
        // kept and the user decides (NFR-12).
        if let Some(warning) =
            crate::flutes::check_path_offering(input, &path, layers, tip_limit.is_none(), context)?
        {
            warnings.push(warning);
        }
    }
    check_clear(&path, input.keep_out, mid)?;
    // The warnings, then the strategy's information, then what assembly
    // said, each said once (decision record 0536 item 6.1).
    let mut notices = warnings;
    notices.extend(notes);
    notices.append(&mut path.notices);
    path.notices = notices;
    path.unreached = unreached;
    path.shank_breaks = shank_breaks;
    context.check_cancelled()?;
    strategy.validate_path(input, parameters, &path, context)?;
    context.check_cancelled()?;
    Ok(path)
}

/// How far a position may lie inside a keep-out interval and still count as
/// clear: rounding in the strategies' positions, far below the written
/// resolution (millimetres).
pub(crate) const KEEP_OUT_SLACK: f64 = 1e-6;

/// How far, beyond its largest radius, the tool keeps from a held region
/// along the axis, in millimetres (decision record 0161): the jaw face is
/// not a surface to cut against, and the simulation's cells would read a
/// tool flush with it as touching the held stock. A host widens each held
/// region into [`StrategyInput::keep_out`] by the tool's largest radius and
/// this; rest machining shrinks an interval back by both to tell the part
/// under the grip from the part beside it (decision record 0505).
pub const HELD_CLEARANCE: f64 = 0.5;

/// The middle of the part along X, which tells the held region at the start
/// of the stock from the one at the end; NaN when the part has no extent.
pub(crate) fn part_middle(input: &StrategyInput<'_>) -> f64 {
    let b = input.surface.bounds();
    0.5 * (b.min.x + b.max.x)
}

/// Where a held region is, in plain words for a message (decision record
/// 0114): "at the start" or "at the end" of the stock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum HeldEnd {
    Start,
    End,
    /// The part's middle is not known, so neither end can be named.
    Unknown,
}

/// The held region whose keep-out interval a move whose tip spans `lo..=hi`
/// along X reaches into, by the end of the stock it is at (below the part's
/// middle `mid`, the start); `None` when the move stays clear.
pub(crate) fn held_end(keep_out: &[(f64, f64)], mid: f64, lo: f64, hi: f64) -> Option<HeldEnd> {
    let &(a, b) = keep_out
        .iter()
        .find(|&&(a, b)| hi > a + KEEP_OUT_SLACK && lo < b - KEEP_OUT_SLACK)?;
    Some(if !mid.is_finite() {
        HeldEnd::Unknown
    } else if 0.5 * (a + b) < mid {
        HeldEnd::Start
    } else {
        HeldEnd::End
    })
}

/// The held regions at `ends`, named for a message: "the held region at the
/// start of the stock", "the held regions at both ends of the stock".
pub(crate) fn held_names(ends: &BTreeSet<HeldEnd>) -> &'static str {
    let start = ends.contains(&HeldEnd::Start);
    let end = ends.contains(&HeldEnd::End);
    match (start, end, ends.contains(&HeldEnd::Unknown)) {
        (true, true, _) => "the held regions at both ends of the stock",
        (true, false, false) => "the held region at the start of the stock",
        (false, true, false) => "the held region at the end of the stock",
        _ => "a held region of the stock",
    }
}

/// True when a move whose tip spans `lo..=hi` along X reaches into one of
/// `keep_out`.
pub(crate) fn reaches_in(keep_out: &[(f64, f64)], lo: f64, hi: f64) -> bool {
    keep_out
        .iter()
        .any(|&(a, b)| hi > a + KEEP_OUT_SLACK && lo < b - KEEP_OUT_SLACK)
}

/// A strategy's notices from its warnings and its notes: the warnings first,
/// then the notes, each information with its topic, in their order
/// (decision record 0536 item 6.1 and section 3).
pub(crate) fn notices(
    warnings: Vec<Notice>,
    notes: impl IntoIterator<Item = Notice>,
) -> Vec<Notice> {
    warnings.into_iter().chain(notes).collect()
}

/// The passes with every stretch that reaches into `keep_out` left out
/// (SET-09; decision record 0161): a pass is cut into the runs of points
/// that, with the moves between them, stay clear, and a run of one point
/// from a longer pass is dropped. A pass with rapid points (a drilled hole)
/// is kept whole or dropped whole. A warning says what was left out; if nothing
/// is left of passes that cut, the operation is refused.
fn keep_clear(
    passes: Vec<Pass>,
    mut notes: Vec<Notice>,
    keep_out: &[(f64, f64)],
    mid: f64,
) -> Result<(Vec<Pass>, Vec<Notice>)> {
    if keep_out.is_empty() || passes.is_empty() {
        return Ok((passes, notes));
    }
    // Which held regions the left-out cuts reached, to name them.
    let mut reached = BTreeSet::new();
    let mut note_reach = |points: &[CutPoint]| {
        for w in points.windows(2) {
            if let [a, b] = w
                && let Some(end) =
                    held_end(keep_out, mid, a.tip.x.min(b.tip.x), a.tip.x.max(b.tip.x))
            {
                reached.insert(end);
            }
        }
        for p in points {
            if let Some(end) = held_end(keep_out, mid, p.tip.x, p.tip.x) {
                reached.insert(end);
            }
        }
    };
    let clear = |p: &CutPoint| !reaches_in(keep_out, p.tip.x, p.tip.x);
    let move_clear = |a: &CutPoint, b: &CutPoint| {
        !reaches_in(keep_out, a.tip.x.min(b.tip.x), a.tip.x.max(b.tip.x))
    };
    let (mut kept, mut cut_short, mut holes) = (Vec::new(), false, 0usize);
    let mut helical_start_pending = false;
    for pass in passes {
        helical_start_pending |= pass.helical_pass_start;
        if !pass.rapids.is_empty() {
            let whole = pass.points.iter().all(clear)
                && pass.points.windows(2).all(|w| match w {
                    [a, b] => move_clear(a, b),
                    _ => true,
                });
            if whole {
                let mut pass = pass;
                pass.helical_pass_start = helical_start_pending;
                helical_start_pending = false;
                kept.push(pass);
            } else {
                note_reach(&pass.points);
                holes += 1;
            }
            continue;
        }
        note_reach(&pass.points);
        let single = pass.points.len() == 1;
        // Each kept point with its index in the pass, so the plunge-fed
        // points keep their meaning in the pieces (decision record 0547).
        let mut run: Vec<(usize, CutPoint)> = Vec::new();
        let mut runs: Vec<Vec<(usize, CutPoint)>> = Vec::new();
        for (index, point) in pass.points.iter().enumerate() {
            let joins = run.last().is_some_and(|(_, last)| move_clear(last, point));
            if !joins && !run.is_empty() {
                runs.push(std::mem::take(&mut run));
            }
            if clear(point) {
                run.push((index, *point));
            }
        }
        runs.push(run);
        let pieces: Vec<Vec<(usize, CutPoint)>> = runs
            .into_iter()
            .filter(|r| r.len() >= 2 || (single && r.len() == 1))
            .collect();
        let left: usize = pieces.iter().map(Vec::len).sum();
        if left < pass.points.len() || pieces.len() > 1 {
            cut_short = true;
        }
        for piece in pieces {
            // A point reached at the plunge feed stays so, unless it is now
            // where its piece starts (an index of 0 has no move).
            let plunge_fed = piece
                .iter()
                .enumerate()
                .skip(1)
                .filter(|(_, (original, _))| pass.plunge_fed.contains(original))
                .map(|(at, _)| at)
                .collect();
            kept.push(Pass {
                turn_above: pass.turn_above,
                proven: pass.proven,
                helical_pass_start: helical_start_pending,
                low_link: pass.low_link,
                points: piece.into_iter().map(|(_, point)| point).collect(),
                stock: pass.stock.clone(),
                rapids: Vec::new(),
                plunge_fed,
            });
            helical_start_pending = false;
        }
    }
    let names = held_names(&reached);
    if kept.is_empty() {
        return Err(PathError::refused(
            crate::topic::HELD_REGION,
            format!(
                "every cut of this operation would reach over {names}, where the workholding grips \
             the stock, so nothing is left to cut; make the held region shorter or choose a \
             selection away from it"
            ),
        ));
    }
    if cut_short {
        // What is left uncut beside the grip is information: the tool keeps
        // HELD_CLEARANCE from the grip by design (the owner's answer to
        // #774, amending decision record 0536 step 2's row P65). A hole not
        // drilled stays a warning.
        notes.push(
            Notice::information(format!(
                "No part of the tool comes within {HELD_CLEARANCE:.3} mm of {names}, so the \
                 surface beside it is not cut there, and corners beside it may keep more. The \
                 setup's Workholding section shows where the tools keep clear."
            ))
            .about(topic::HELD_REGION),
        );
    }
    if holes > 0 {
        notes.push(
            Notice::warning(format!(
                "{holes} {} not drilled: the tool would reach over {names}.",
                if holes == 1 { "hole is" } else { "holes are" }
            ))
            .about(topic::HELD_REGION),
        );
    }
    Ok((kept, notes))
}

/// The surfaces besides the part that a tool slid by Limit tip depth must
/// stay clear of: the region's avoid, check and watched sets, the faces
/// outside the selection and the faces next to it.
pub(crate) fn guard_surfaces<'a>(
    region: Option<&RegionConstraint<'a>>,
) -> Vec<&'a dyn SurfaceSource> {
    let Some(r) = region else {
        return Vec::new();
    };
    [r.avoid, r.check, r.outside, r.neighbours]
        .into_iter()
        .flatten()
        .chain(r.watch.iter().map(|w| w.surface))
        .collect()
}

/// Refuses an assembled path with a move at feed that reaches into
/// `keep_out` (an entry, an exit or a link the passes alone did not show),
/// so such a path is never written (SET-09, NFR-12; decision record 0161).
fn check_clear(path: &GeneratedPath, keep_out: &[(f64, f64)], mid: f64) -> Result<()> {
    if keep_out.is_empty() {
        return Ok(());
    }
    let mut from = path.group.start.tip;
    for segment in &path.group.segments {
        let to = segment.end.tip;
        if segment.kind.is_fed()
            && let Some(end) = held_end(keep_out, mid, from.x.min(to.x), from.x.max(to.x))
        {
            let names = held_names(&BTreeSet::from([end]));
            return Err(PathError::refused(
                crate::topic::HELD_REGION,
                format!(
                    "a move at {xp1} mm would reach over {names}, where the workholding grips the \
                 stock; change the entry or the link settings",
                    xp1 = crate::words::x(to.x)
                ),
            ));
        }
        from = to;
    }
    Ok(())
}

/// Where a strategy sits in the list a host offers (decision record 0204).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StrategyGroup {
    /// Removes bulk material and leaves a layer for finishing.
    Roughing,
    /// Cuts the surface of the part to its final shape, including the
    /// clean-up of what an earlier finish left.
    Finishing,
    /// Does one particular job: swarf, drilling, edge following.
    Specialist,
}

/// The strategies a host offers, by name.
#[derive(Debug, Clone, Default)]
pub struct Registry {
    strategies: BTreeMap<String, Arc<dyn Strategy>>,
    /// The names in the order they were registered, which is the order within
    /// a [`StrategyGroup`] in [`in_menu_order`](Self::in_menu_order).
    order: Vec<String>,
}

impl Registry {
    /// An empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// The strategies this library provides: helical, axial and indexed
    /// finishing (OP-04), rotary roughing (OP-03) and simultaneous 4-axis
    /// finishing (OP-05, OP-06), and rest machining and pencil clean-up
    /// (OP-09), radial drilling (OP-10), edge and curve following (OP-08)
    /// and swarf (OP-07).
    pub fn builtin() -> Self {
        let mut registry = Self::new();
        // The names are fixed and distinct, so these cannot fail.
        let _ = registry.register(Arc::new(crate::roughing::RotaryRoughing));
        let _ = registry.register(Arc::new(crate::facing::Facing));
        let _ = registry.register(Arc::new(crate::helical::HelicalFinishing));
        let _ = registry.register(Arc::new(crate::axial::AxialFinishing));
        let _ = registry.register(Arc::new(crate::indexed::IndexedFinishing));
        let _ = registry.register(Arc::new(crate::simultaneous::SimultaneousFinishing));
        let _ = registry.register(Arc::new(crate::rest::RestMachining));
        let _ = registry.register(Arc::new(crate::pencil::PencilFinishing::default()));
        let _ = registry.register(Arc::new(crate::edge_following::EdgeFollowing::default()));
        let _ = registry.register(Arc::new(crate::swarf::Swarf));
        let _ = registry.register(Arc::new(crate::drill::RadialDrilling));
        let _ = registry.register(Arc::new(crate::face_flow::FaceFlow::default()));
        registry
    }

    /// Adds `strategy`. Fails if a strategy of the same name is registered.
    pub fn register(&mut self, strategy: Arc<dyn Strategy>) -> Result<()> {
        let name = strategy.name().to_owned();
        if name.trim().is_empty() {
            return Err(PathError::Strategy("a strategy needs a name".to_owned()));
        }
        if self.strategies.contains_key(&name) {
            return Err(PathError::Strategy(format!(
                "a strategy named \"{name}\" is already registered"
            )));
        }
        self.order.push(name.clone());
        self.strategies.insert(name, strategy);
        Ok(())
    }

    /// The strategy called `name`.
    pub fn get(&self, name: &str) -> Result<&dyn Strategy> {
        self.strategies
            .get(name)
            .map(|s| s.as_ref())
            .ok_or_else(|| PathError::UnknownStrategy(name.to_owned()))
    }

    /// Every registered strategy, in name order.
    pub fn iter(&self) -> impl Iterator<Item = &dyn Strategy> {
        self.strategies.values().map(|s| s.as_ref())
    }

    /// Every registered strategy in the order a host lists them: roughing,
    /// then finishing, then the specialist strategies, each group in
    /// registration order.
    pub fn in_menu_order(&self) -> impl Iterator<Item = &dyn Strategy> {
        let mut all: Vec<&dyn Strategy> = self
            .order
            .iter()
            .filter_map(|n| self.strategies.get(n).map(|s| s.as_ref()))
            .collect();
        all.sort_by_key(|s| s.group());
        all.into_iter()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use super::*;

    /// A strategy that joins extra passes wherever it may, and says so. Each
    /// order it is asked for is kept. Those in `refused` have a pass of one
    /// point in the stock, which no ramp can be made into, only a plunge: as
    /// many as the times the order is listed.
    #[derive(Debug, Default)]
    struct Joining {
        refused: Vec<Joins>,
        /// Those it refuses itself, once it has joined.
        refuses: Vec<Joins>,
        /// Those it finds something to join in.
        joined: Vec<Joins>,
        asked: std::sync::Mutex<Vec<Joins>>,
    }

    impl Strategy for Joining {
        fn name(&self) -> &str {
            "joining"
        }
        fn label(&self) -> &str {
            "Joining"
        }
        fn description(&self) -> &str {
            "Passes for a test."
        }
        fn schema(&self) -> ParameterSchema {
            ParameterSchema::with_common(vec![])
        }
        fn passes(
            &self,
            _: &StrategyInput<'_>,
            p: &Parameters,
            _: &JobContext<'_>,
        ) -> Result<Vec<Pass>> {
            let pass = |xs: &[f64], z: f64| Pass {
                points: xs
                    .iter()
                    .map(|&x| {
                        let tip = Point3::new(x, 0.0, z);
                        CutPoint {
                            tip,
                            a: Degrees(0.0),
                            contact: tip,
                        }
                    })
                    .collect(),
                ..Pass::default()
            };
            self.asked.lock().unwrap().push(p.joins());
            let bad = self.refused.iter().filter(|j| **j == p.joins());
            Ok(std::iter::once(pass(&[5.0, 35.0], 10.0))
                .chain(
                    (0_u8..)
                        .zip(bad)
                        .map(|(i, _)| pass(&[20.0 - 5.0 * f64::from(i)], 8.0)),
                )
                .collect())
        }
        fn passes_with_notes(
            &self,
            input: &StrategyInput<'_>,
            _: Option<&RegionConstraint<'_>>,
            p: &Parameters,
            context: &JobContext<'_>,
        ) -> Result<StrategyOutput> {
            let passes = self.passes(input, p, context)?;
            if self.joined.contains(&p.joins()) {
                p.interrupted().mark();
            }
            if self.refuses.contains(&p.joins()) {
                return Err(PathError::Strategy("too many points".to_owned()));
            }
            Ok(StrategyOutput {
                passes,
                ..StrategyOutput::default()
            })
        }
    }

    /// The orders `strategy` is asked for with entry `style`, and the path.
    /// With `plunge`, one is made where no ramp fits.
    fn orders(strategy: Joining, style: &str, plunge: bool) -> (Vec<Joins>, Result<GeneratedPath>) {
        let part = openchuck_testkit::parts::prism(
            &[(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)],
            0.0,
            40.0,
            2,
        );
        let surface = crate::MeshSurface::new(&part).unwrap();
        let values = [
            ("stepover", ParameterValue::Number(1.0)),
            ("feed", ParameterValue::Number(600.0)),
            ("plunge_feed", ParameterValue::Number(100.0)),
            ("stock_to_leave", ParameterValue::Number(0.0)),
            ("allow_single_point_plunge", ParameterValue::Flag(plunge)),
            ("entry", ParameterValue::Text(style.to_owned())),
        ]
        .map(|(k, v)| (k.to_owned(), v))
        .into();
        let path = crate::order::on_a_bar(&surface, |input| {
            let cancel = openchuck_types::job::CancelToken::new();
            let context = JobContext::new(&cancel, &openchuck_types::job::NoProgress);
            generate(&strategy, input, &values, &context)
        });
        (strategy.asked.into_inner().unwrap(), path)
    }

    /// The reason a path gives for no main pass being interrupted.
    fn whole(path: &Result<GeneratedPath>) -> Option<&str> {
        let says = "no main pass is interrupted";
        let mut notices = path.as_ref().unwrap().notices.iter();
        notices.find_map(|n| n.text.starts_with(says).then_some(n.text.as_str()))
    }

    use Joins::{Anywhere, Nowhere, WhereEntered};
    const ALL: [Joins; 3] = [Anywhere, WhereEntered, Nowhere];

    #[test]
    fn req_nfr_07_req_op_11_req_sim_08_joining_passes_never_refuses_an_operation() {
        let made = |refused: &[Joins], joined: &[Joins]| {
            let strategy = Joining {
                refused: refused.to_vec(),
                joined: joined.to_vec(),
                ..Joining::default()
            };
            orders(strategy, "ramp", false)
        };
        // As it is first made, where nothing is refused.
        let (asked, path) = made(&[], &ALL);
        assert_eq!((&asked[..], whole(&path)), (&ALL[..1], None));
        // Then only where the entries fit, and then not at all.
        let (asked, path) = made(&ALL[..1], &ALL);
        assert_eq!((&asked[..], whole(&path)), (&ALL[..2], None));
        let (asked, path) = made(&ALL[..2], &ALL);
        assert_eq!(asked, ALL);
        assert!(whole(&path).unwrap().contains("could not be made ("));
        // Where the entries leave nothing to join, that is the last order.
        let (asked, path) = made(&ALL[..1], &ALL[..1]);
        assert_eq!(asked, ALL[..2]);
        assert!(whole(&path).is_some());
        // A refusal that is not of the order stands, and is not sought twice
        // where nothing was joined.
        let (asked, path) = made(&ALL, &ALL);
        assert!(asked == ALL && path.is_err());
        let (asked, path) = made(&ALL, &[]);
        assert!(asked == ALL[..1] && path.is_err());
    }

    #[test]
    fn req_nfr_07_joining_passes_never_makes_a_strategy_refuse_the_operation() {
        // Such as too many points for the layers of Limit tool load: the
        // strategy gives no notices then, only the refusal.
        let made = |style: &str, refuses: &[Joins], joined: &[Joins]| {
            let strategy = Joining {
                refuses: refuses.to_vec(),
                joined: joined.to_vec(),
                ..Joining::default()
            };
            orders(strategy, style, false)
        };
        let (asked, path) = made("ramp", &ALL[..2], &ALL);
        assert_eq!(asked, ALL);
        let why = whole(&path).unwrap();
        assert!(why.contains("too many points"), "{why}");
        // Which entries fit does not matter to a plunge.
        let (asked, path) = made("plunge", &ALL[..2], &ALL);
        assert_eq!(asked, [Anywhere, Nowhere]);
        assert!(whole(&path).is_some());
        // Not where nothing was joined.
        let (asked, path) = made("ramp", &ALL, &[]);
        assert!(asked == ALL[..1] && path.is_err());
    }

    #[test]
    fn req_nfr_07_req_tl_04_joining_passes_adds_no_straight_plunge() {
        // A host refuses a path with one for a tool that cannot cut straight
        // down, so the path is made again as if it had been refused here.
        let made = |refused: &[Joins], refuses: &[Joins]| {
            let strategy = Joining {
                refused: refused.to_vec(),
                refuses: refuses.to_vec(),
                joined: ALL.to_vec(),
                ..Joining::default()
            };
            let (asked, path) = orders(strategy, "ramp", true);
            let plunges = path.as_ref().unwrap().straight_plunges.len();
            (asked, plunges, whole(&path).map(str::to_owned))
        };
        assert_eq!(made(&[], &[]), (vec![Anywhere], 0, None));
        assert_eq!(made(&ALL[..1], &[]), (ALL[..2].to_vec(), 0, None));
        let (asked, plunges, why) = made(&ALL[..2], &[]);
        assert_eq!((asked, plunges), (ALL.to_vec(), 0));
        assert!(why.unwrap().contains("straight down"));
        // Whole main passes have as many, or cannot be made: the plunges are
        // not for the order, and the first path stands.
        assert_eq!(made(&ALL, &[]), (ALL.to_vec(), 1, None));
        assert_eq!(made(&ALL[..2], &ALL[2..]), (ALL.to_vec(), 1, None));
    }

    #[test]
    fn req_nfr_07_req_tl_04_the_path_with_the_fewest_straight_plunges_is_kept() {
        // The orders with a plunge, listed once for each, those refused, and
        // whether the path kept is the one with whole main passes.
        let kept = |plunges: &[Joins], refuses: &[Joins]| {
            let strategy = Joining {
                refused: plunges.to_vec(),
                refuses: refuses.to_vec(),
                joined: ALL.to_vec(),
                ..Joining::default()
            };
            let (asked, path) = orders(strategy, "ramp", true);
            assert_eq!(asked, ALL);
            let count = path.as_ref().unwrap().straight_plunges.len();
            (count, whole(&path).is_some())
        };
        let (a, e, n) = (Anywhere, WhereEntered, Nowhere);
        // Trying the entries leaves fewer, and whole main passes no fewer
        // than that: the joined path stands.
        assert_eq!(kept(&[a, a, a, e, n], &[]), (1, false));
        assert_eq!(kept(&[a, a, a, e], &[n]), (1, false));
        // Whole main passes have the fewest, and the user is told.
        assert_eq!(kept(&[a, a, a, e, e, n], &[]), (1, true));
        assert_eq!(kept(&[a, a, e, e, n], &[]), (1, true));
        assert_eq!(kept(&[e, e, n], &[a]), (1, true));
        // A later path with more is not taken.
        assert_eq!(kept(&[a, e, e, e, n, n], &[]), (1, false));
    }

    /// The internal references a user-facing text may not hold: a decision
    /// record, an open item or a requirement number (interface
    /// specification section 15; issue #634).
    fn internal_references(text: &str) -> Vec<String> {
        let words: Vec<&str> = text
            .split(|c: char| !(c.is_alphanumeric() || c == '-'))
            .filter(|w| !w.is_empty())
            .collect();
        let mut found = Vec::new();
        for (i, word) in words.iter().enumerate() {
            let next_is_number = words
                .get(i + 1)
                .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()));
            let lower = word.to_lowercase();
            if (lower == "decision" || lower == "decisions") && next_is_number {
                found.push(format!("{word} {}", words[i + 1]));
            }
            // "OI-2097", "OP-05", "NFR-12", "GC-07": capitals, a hyphen,
            // digits.
            if let Some((head, tail)) = word.split_once('-')
                && (2..=4).contains(&head.len())
                && head.chars().all(|c| c.is_ascii_uppercase())
                && !tail.is_empty()
                && tail.chars().all(|c| c.is_ascii_digit())
            {
                found.push((*word).to_owned());
            }
        }
        found
    }

    #[test]
    fn req_ui_12_internal_references_are_found() {
        assert_eq!(
            internal_references("Measured (decision 0338): slower. See OI-2097 and OP-05."),
            vec!["decision 0338", "OI-2097", "OP-05"]
        );
        assert!(internal_references("A 3-axis tool, 0.5 mm, T-slot, G-code").is_empty());
    }

    /// The Exact STEP surface contact tooltip says what the setting does,
    /// what it costs, with the measured examples, and that a mesh part is
    /// not affected (issue #634; the owner's answer of 23 Nov 2026 asked for
    /// the cost to be stated, decision record 0684 item 4).
    #[test]
    fn req_ui_12_the_exact_contact_tooltip_states_the_trade_off() {
        let registry = Registry::builtin();
        let tooltip = |strategy: &str| {
            registry
                .get(strategy)
                .unwrap()
                .schema()
                .parameters
                .into_iter()
                .find(|p| p.name == crate::contact::parameter::EXACT_CONTACT)
                .unwrap()
                .description
        };
        assert_eq!(
            tooltip("helical_finishing"),
            "On a STEP part, drop a ball-end tool on the part's exact surfaces instead of the \
             triangles made from them. The tool then sits closer to the true surface: on a test \
             part, the deepest cut into it fell from about 0.04 to under 0.005 mm. Generation can \
             be slower: up to about 1.8 times on the parts measured, and about 3 times for \
             simultaneous finishing on a part with many curved faces. No effect on a mesh part."
        );
        assert_eq!(tooltip("pencil_finishing"), tooltip("axial_finishing"));
        assert_eq!(
            tooltip("axial_finishing"),
            "On a STEP part, drop the tool (a ball, tapered ball or flat end) on the part's exact \
             surfaces instead of the triangles made from them. The tool then sits closer to the \
             true surface: on a test part, the deepest cut into it fell from about 0.03 to under \
             0.01 mm. Generation is much slower: on the parts measured, about 7 times for axial \
             finishing and 16 to 31 times for pencil clean-up. It does not change which corners \
             or areas are cut. No effect on a mesh part."
        );
    }

    /// No strategy's description, nor any setting's label, tooltip or
    /// choice, names a decision record, an open item or a requirement
    /// (interface specification section 15: no internal language; issue
    /// #634, the Exact STEP surface contact tooltip).
    #[test]
    fn req_ui_12_no_setting_text_names_a_decision_or_a_requirement() {
        let registry = Registry::builtin();
        let mut found = Vec::new();
        for strategy in registry.iter() {
            let mut texts = vec![
                strategy.label().to_owned(),
                strategy.description().to_owned(),
            ];
            for spec in strategy.schema().parameters {
                texts.push(spec.label.clone());
                texts.push(spec.description.clone());
                if let crate::params::ParameterKind::Choice { options, .. } = &spec.kind {
                    texts.extend(options.iter().cloned());
                }
            }
            for text in texts {
                for reference in internal_references(&text) {
                    found.push(format!("{}: {reference}", strategy.name()));
                }
            }
        }
        assert!(found.is_empty(), "{found:#?}");
    }
    use openchuck_types::geometry::UnitVec3;
    use openchuck_types::ir::{MoveKind, PathTags, Segment, ToolPose, ToolpathGroup};
    use openchuck_types::units::Seconds;

    fn point(x: f64) -> CutPoint {
        CutPoint {
            tip: Point3::new(x, 0.0, 12.0),
            a: Degrees(0.0),
            contact: Point3::new(x, 0.0, 10.0),
        }
    }

    fn pass(xs: &[f64]) -> Pass {
        Pass {
            turn_above: None,
            proven: false,
            helical_pass_start: false,
            low_link: false,
            points: xs.iter().map(|&x| point(x)).collect(),
            stock: None,
            rapids: Vec::new(),
            plunge_fed: Vec::new(),
        }
    }

    fn xs(p: &Pass) -> Vec<f64> {
        p.points.iter().map(|c| c.tip.x).collect()
    }

    /// A held region at X -12 to -8 seen by a tool of radius 1.5.
    const KEEP_OUT: [(f64, f64); 1] = [(-13.5, -6.5)];

    /// The middle of a part from X 0 to 30, so that held region is the
    /// start's.
    const MID: f64 = 15.0;

    #[test]
    fn req_set_09_a_pass_is_cut_short_where_it_would_reach_over_a_held_region() {
        // Into the keep-out and out again: two runs, the point inside and
        // the one-point run beside it dropped.
        let (passes, notes) = keep_clear(
            vec![
                pass(&[-20.0, -16.0, -14.0, -10.0, -6.5, -4.0, 0.0]),
                pass(&[0.0, 10.0]),
                pass(&[-11.0, -7.0, -2.0]),
            ],
            vec![Notice::information("first")],
            &KEEP_OUT,
            MID,
        )
        .unwrap();
        let runs: Vec<Vec<f64>> = passes.iter().map(xs).collect();
        assert_eq!(
            runs,
            vec![
                vec![-20.0, -16.0, -14.0],
                vec![-6.5, -4.0, 0.0],
                vec![0.0, 10.0]
            ]
        );
        // What is left uncut beside the grip is information: the tool keeps
        // its 0.5 mm from the grip by design (the owner's answer to #774,
        // amending decision record 0536 step 2's row P65).
        assert_eq!(
            notes,
            vec![
                Notice::information("first"),
                Notice::information(
                    "No part of the tool comes within 0.500 mm of the held region at the start \
                     of the stock, so the surface beside it is not cut there, and corners beside \
                     it may keep more. The setup's Workholding section shows where the tools \
                     keep clear."
                )
                .about(topic::HELD_REGION)
            ]
        );
        // A move that jumps over the whole keep-out is not kept either.
        let (passes, _) = keep_clear(
            vec![pass(&[-20.0, -16.0, 0.0, 4.0])],
            Vec::new(),
            &KEEP_OUT,
            MID,
        )
        .unwrap();
        assert_eq!(
            passes.iter().map(xs).collect::<Vec<_>>(),
            vec![vec![-20.0, -16.0], vec![0.0, 4.0]]
        );
    }

    #[test]
    fn req_set_09_nothing_changes_without_a_held_region_or_when_clear() {
        let given = vec![pass(&[-20.0, -16.0]), pass(&[0.0, 10.0])];
        let (same, notes) = keep_clear(given.clone(), Vec::new(), &[], MID).unwrap();
        assert_eq!(same, given);
        assert!(notes.is_empty());
        let (same, notes) =
            keep_clear(vec![pass(&[0.0, 10.0])], Vec::new(), &KEEP_OUT, MID).unwrap();
        assert_eq!(same, vec![pass(&[0.0, 10.0])]);
        assert!(notes.is_empty());
        // A pass of one point that is clear stays.
        let (same, _) = keep_clear(vec![pass(&[2.0])], Vec::new(), &KEEP_OUT, MID).unwrap();
        assert_eq!(same, vec![pass(&[2.0])]);
    }

    /// A pass's plunge-fed points (decision record 0547 item 1) keep their
    /// meaning when a held region is in the setup: a clear pass keeps them,
    /// and a pass cut short keeps those still in it, at their new indices.
    #[test]
    fn req_set_09_req_op_24_plunge_fed_points_survive_the_held_region_check() {
        let mut clear = pass(&[0.0, 2.0, 4.0, 6.0]);
        clear.plunge_fed = vec![1, 3];
        let (kept, _) = keep_clear(vec![clear.clone()], Vec::new(), &KEEP_OUT, MID).unwrap();
        assert_eq!(kept, vec![clear]);
        // Cut short where it reaches over the held region: the points from
        // X -6 on are kept, the second of them plunge-fed as before.
        let mut short = pass(&[-10.0, -6.0, -2.0, 2.0]);
        short.plunge_fed = vec![2];
        let (kept, _) = keep_clear(vec![short], Vec::new(), &KEEP_OUT, MID).unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(xs(&kept[0]), vec![-6.0, -2.0, 2.0]);
        assert_eq!(kept[0].plunge_fed, vec![1]);
    }

    #[test]
    fn req_set_09_req_op_10_a_drilled_hole_over_a_held_region_is_dropped_whole() {
        let mut hole = pass(&[-10.0, -10.0, -10.0]);
        hole.rapids = vec![2];
        let mut clear = pass(&[5.0, 5.0, 5.0]);
        clear.rapids = vec![2];
        let (passes, notes) =
            keep_clear(vec![hole, clear.clone()], Vec::new(), &KEEP_OUT, MID).unwrap();
        assert_eq!(passes, vec![clear]);
        // A hole not drilled is a warning (decision record 0536 step 2;
        // UI-12).
        assert_eq!(
            notes,
            vec![
                Notice::warning(
                    "1 hole is not drilled: the tool would reach over the held region at the start \
                 of the stock."
                )
                .about(topic::HELD_REGION)
            ]
        );
    }

    #[test]
    fn req_set_09_req_nfr_07_an_operation_wholly_over_a_held_region_is_refused() {
        let error = keep_clear(vec![pass(&[-12.0, -9.0])], Vec::new(), &KEEP_OUT, MID).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Held region: every cut of this operation would reach over the held region at the \
             start of the stock, where the workholding grips the stock, so nothing is left to cut; make the \
             held region shorter or choose a selection away from it"
        );
    }

    #[test]
    fn req_set_09_messages_name_the_held_region_by_its_end_of_the_stock() {
        // Held at both ends of a part from X 0 to 30: each is named by the
        // end it is at, and both together.
        let both = [(-13.5, -6.5), (36.5, 43.5)];
        assert_eq!(held_end(&both, MID, -10.0, -10.0), Some(HeldEnd::Start));
        assert_eq!(held_end(&both, MID, 30.0, 40.0), Some(HeldEnd::End));
        assert_eq!(held_end(&both, MID, 0.0, 30.0), None);
        assert_eq!(
            held_end(&both, f64::NAN, 40.0, 40.0),
            Some(HeldEnd::Unknown)
        );
        let (_, notes) = keep_clear(
            vec![
                pass(&[-20.0, -16.0, -10.0, 0.0, 4.0]),
                pass(&[25.0, 30.0, 40.0]),
            ],
            Vec::new(),
            &both,
            MID,
        )
        .unwrap();
        assert!(
            !notes[0].is_warning()
                && notes[0].text.starts_with(
                    "No part of the tool comes within 0.500 mm of the held regions at both ends \
                     of the stock"
                ),
            "{:?}",
            notes[0]
        );
        let error = check_clear(&path(&[(MoveKind::LeadIn, 38.0)]), &both, MID).unwrap_err();
        assert_eq!(
            error.settled(Default::default()).to_string(),
            "Held region: a move at X 38.000 mm would reach over the held region at the end of \
             the stock, where the workholding grips the stock; change the entry or the link settings"
        );
        assert_eq!(
            held_names(&BTreeSet::from([HeldEnd::Unknown])),
            "a held region of the stock"
        );
    }

    fn pose(x: f64) -> ToolPose {
        ToolPose {
            tip: Point3::new(x, 0.0, 12.0),
            axis: UnitVec3::Z,
            a: Degrees(0.0),
        }
    }

    fn path(moves: &[(MoveKind, f64)]) -> GeneratedPath {
        GeneratedPath {
            group: ToolpathGroup {
                rotary_reset_after: Vec::new(),
                tags: PathTags {
                    operation: "op".into(),
                    setup: "setup".into(),
                    tool: "tool".into(),
                },
                start: pose(0.0),
                segments: moves
                    .iter()
                    .map(|&(kind, x)| Segment {
                        kind,
                        end: pose(x),
                        contact_feed: None,
                        duration: Seconds(0.0),
                        contact_length: openchuck_types::units::Millimetres(0.0),
                    })
                    .collect(),
            },
            notices: Vec::new(),
            unreached: Vec::new(),
            shank_breaks: Vec::new(),
            straight_plunges: Vec::new(),
        }
    }

    #[test]
    fn req_set_09_req_nfr_12_an_assembled_move_at_feed_that_reaches_in_refuses_the_path() {
        // A rapid over the held region (at the clearance height) is allowed.
        let fine = path(&[
            (MoveKind::Cutting, -2.0),
            (MoveKind::Rapid, -20.0),
            (MoveKind::Cutting, -16.0),
        ]);
        check_clear(&fine, &KEEP_OUT, MID).unwrap();
        // An entry that runs into it is not.
        let entry = path(&[(MoveKind::LeadIn, -7.0), (MoveKind::Cutting, -2.0)]);
        let error = check_clear(&entry, &KEEP_OUT, MID).unwrap_err();
        assert!(
            error
                .clone()
                .settled(Default::default())
                .to_string()
                .contains("X -7.000"),
            "{error}"
        );
        // A link at feed that crosses it is not either.
        let link = path(&[(MoveKind::Linking, -20.0)]);
        assert!(check_clear(&link, &KEEP_OUT, MID).is_err());
        check_clear(&link, &[], MID).unwrap();
    }
}

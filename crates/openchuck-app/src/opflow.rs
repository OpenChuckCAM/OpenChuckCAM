// SPDX-License-Identifier: AGPL-3.0-or-later
//! Adding and deleting operations, and the list of strategies to choose from
//! (UI-06; work breakdown slice 9 item 7, the operation add, edit, generate
//! and regenerate flow; decision record 0040 item 7).
//!
//! Editing is [`Application::set_parameter`](crate::Application::set_parameter)
//! and the selection roles; generating is
//! [`start_regenerate`](crate::Application::start_regenerate) and
//! [`start_simulate`](crate::Application::start_simulate). What the front end
//! still needs is a way to make an operation and to remove one, each as one
//! undoable step, and to know which strategies it may offer.

use std::collections::BTreeMap;

use openchuck_project::id::{OperationId, SetupId, ToolId};
use openchuck_project::{Item, ItemId, Operation, OrderKey, Placement, RestrictionOptions};

use openchuck_path::StrategyGroup;

use crate::{AppError, Application, Command};

/// Which options of its boundary, avoid and check sets a strategy takes
/// (decision records 0176 item 3 and 0229).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SetOptionsShown {
    /// The boundary set's two limits, Limits the pass and Limits the tip:
    /// swarf's only (decision record 0229 item 2).
    pub boundary: bool,
    /// Each avoid and check set's choice, Cut short, Warn only or Ignore:
    /// every strategy that takes a region (decision record 0229 item 1).
    pub avoid_and_check: bool,
    /// Cut short keeps the tool above a check set, by the stock to leave,
    /// rather than stopping the pass: rotary roughing (decision record 0043
    /// item 3).
    pub check_lifts_tool: bool,
    /// Cut short first lifts the tool's tip up the face it cuts, clear of
    /// an avoid or check set, and stops the pass only where no lift clears
    /// it: swarf (decision record 0491 item 1).
    pub cut_short_lifts_tip: bool,
}

/// A strategy a user can choose for an operation (OP-16).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrategyChoice {
    /// The registry name, which the operation stores.
    pub name: String,
    /// The name shown to the user.
    pub label: String,
    /// What the strategy does, in plain words (OP-16; decision record 0204).
    /// The same text is shown in the list and in the operation's panel.
    pub description: String,
    /// Where it sits in the list: roughing, finishing or specialist.
    pub group: StrategyGroup,
    /// Whether the strategy can cut in a selection (decision record 0032
    /// item 6); one that cannot is listed with "ignores selections" and takes
    /// none (interface specification 11.4).
    pub takes_selections: bool,
    /// Why the strategy cannot be used in the setup the list was made for,
    /// in plain words: it needs a STEP part and the setup's part is a mesh
    /// (decision record 0174). The list shows it disabled with this reason,
    /// not hidden. `None` when it can be used.
    pub unavailable: Option<String>,
}

impl Application {
    /// The strategies in the registry, in the order the "add operation" list
    /// shows them (roughing, then finishing, then the specialist strategies;
    /// decision record 0204), with none marked unavailable.
    pub fn strategy_choices(&self) -> Vec<StrategyChoice> {
        self.strategy_choices_for(None)
    }

    /// As [`strategy_choices`](Self::strategy_choices), for an operation in
    /// `setup`: a strategy that needs a STEP part, by its registration, is
    /// marked unavailable with the reason when the setup's part is a mesh
    /// (decision record 0174).
    pub fn strategy_choices_for(&self, setup: Option<SetupId>) -> Vec<StrategyChoice> {
        let project = &self.document.project;
        self.strategies
            .in_menu_order()
            .map(|s| StrategyChoice {
                name: s.name().to_owned(),
                label: s.label().to_owned(),
                description: s.description().to_owned(),
                group: s.group(),
                takes_selections: s.honours_region(),
                unavailable: setup
                    .and_then(|id| crate::operation::unavailable_on_setup(project, s, id)),
            })
            .collect()
    }

    /// The name the user reads for the strategy `name` (specification section
    /// 15): its label, or `name` itself when no such strategy is registered.
    pub fn strategy_label(&self, name: &str) -> String {
        self.strategies
            .iter()
            .find(|s| s.name() == name)
            .map_or_else(|| name.to_owned(), |s| s.label().to_owned())
    }

    /// The plain-language description of strategy `name` (the one-line text
    /// under its name in the New operation list and in the operation's panel;
    /// issues 195 and 242), or an empty string when no such strategy is
    /// registered.
    pub fn strategy_description(&self, name: &str) -> String {
        self.strategies
            .iter()
            .find(|s| s.name() == name)
            .map_or_else(String::new, |s| s.description().to_owned())
    }

    /// Which options of its boundary, avoid and check sets strategy `name`
    /// takes, so the Geometry section shows them (decision records 0176
    /// item 3 and 0229). None for a strategy that is not registered.
    pub fn strategy_set_options(&self, name: &str) -> SetOptionsShown {
        self.strategies
            .iter()
            .find(|s| s.name() == name)
            .map_or_else(SetOptionsShown::default, |s| SetOptionsShown {
                boundary: s.honours_restriction_options(),
                avoid_and_check: s.honours_region(),
                check_lifts_tool: name == openchuck_path::roughing::NAME,
                cut_short_lifts_tip: name == openchuck_path::swarf::NAME,
            })
    }

    /// Adds an operation at the end of the list, using `strategy` in `setup`,
    /// with `tool` if given and the strategy's own defaults for everything
    /// else (UI-06, UI-07). One undoable step. Fails, saying why, for an
    /// empty name, a strategy that is not registered, or a setup or tool the
    /// project does not have.
    pub fn add_operation(
        &mut self,
        name: &str,
        strategy: &str,
        setup: SetupId,
        tool: Option<ToolId>,
    ) -> Result<OperationId, AppError> {
        self.add_operation_on(name, strategy, setup, tool, None, None)
    }

    /// [`Application::add_operation`] with the selection set `cut_on` in its
    /// Cut on role: the new operation takes the selection (interface
    /// specification 11.4; decision record 0114 C16), and with the material
    /// preset of `material` (`None` for the setup's stock material; issue
    /// 197, decision record 0230). One undoable step. Fails, saying why, for
    /// a set the project does not have, a strategy that cannot cut in a
    /// selection, or a material the tool has no cutting data for.
    pub fn add_operation_on(
        &mut self,
        name: &str,
        strategy: &str,
        setup: SetupId,
        tool: Option<ToolId>,
        cut_on: Option<openchuck_project::id::SelectionSetId>,
        material: Option<&str>,
    ) -> Result<OperationId, AppError> {
        self.add_operation_placed(
            name,
            strategy,
            setup,
            tool,
            cut_on,
            material,
            Placement::End,
            BTreeMap::new(),
        )
    }

    /// A rotary roughing operation added just before `operation`, in the same
    /// setup, with the tool [`crate::tool_load::roughing_tool`] chooses and
    /// the operation's material: the "Add roughing before this operation"
    /// link of its tool-load warning (SIM-16; decision record 0698, TL-3).
    /// Its stock to leave is the default of decision record 0205, and never
    /// less than the operation itself leaves, so it does not cut below the
    /// operation's own target. One undoable step.
    ///
    /// # Errors
    ///
    /// Refused, saying why, for an operation that is not the first to cut
    /// in its setup, whose strategy is not warned, or with no flat end that
    /// has cutting data for its material.
    pub fn add_roughing_before(&mut self, operation: OperationId) -> Result<OperationId, AppError> {
        let project = &self.document.project;
        let (index, op) = project
            .operations()
            .iter()
            .enumerate()
            .find(|(_, o)| o.id == operation)
            .ok_or_else(|| AppError::UnknownOperation(operation.to_string()))?;
        let tool = crate::tool_load::roughing_tool(project, op).map_err(|reason| {
            AppError::refused(
                crate::lead_in::topic::TOOL_LOAD,
                &op.name,
                format!("no roughing can be added before it: {reason}"),
            )
        })?;
        let name = format!("Roughing for {}", op.name);
        let setup = op.setup;
        let material = op.material.clone();
        let own_leave = match op
            .parameters
            .get(openchuck_path::params::names::STOCK_TO_LEAVE)
        {
            Some(openchuck_project::ParameterValue::Number(v)) if v.is_finite() => *v,
            // A whole number of millimetres is the same allowance, as the
            // path reads it.
            #[allow(clippy::cast_precision_loss)]
            Some(openchuck_project::ParameterValue::Integer(v)) => *v as f64,
            _ => 0.0,
        };
        let diameter = project
            .tools()
            .iter()
            .find(|t| t.id == tool)
            .map_or(0.0, |t| t.tool.diameter.0);
        let mut extra = BTreeMap::new();
        if own_leave > default_roughing_stock_to_leave(diameter) {
            extra.insert(
                openchuck_path::params::names::STOCK_TO_LEAVE.to_owned(),
                openchuck_project::ParameterValue::Number(own_leave),
            );
        }
        self.add_operation_placed(
            &name,
            openchuck_path::roughing::NAME,
            setup,
            Some(tool),
            None,
            material.as_deref(),
            Placement::Index(index),
            extra,
        )
    }

    /// [`Application::add_operation_on`] at `placement`, with `extra`
    /// parameters written over the defaults.
    #[allow(clippy::too_many_arguments)]
    fn add_operation_placed(
        &mut self,
        name: &str,
        strategy: &str,
        setup: SetupId,
        tool: Option<ToolId>,
        cut_on: Option<openchuck_project::id::SelectionSetId>,
        material: Option<&str>,
        placement: Placement,
        extra: BTreeMap<String, openchuck_project::ParameterValue>,
    ) -> Result<OperationId, AppError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::refused(
                crate::lead_in::topic::OPERATION,
                "",
                "an operation needs a name",
            ));
        }
        let fail = |topic: &str, reason: String| AppError::refused(topic, name, reason);
        if self.strategies.get(strategy).is_err() {
            let known: Vec<String> = self
                .strategy_choices()
                .into_iter()
                .map(|c| c.name)
                .collect();
            return Err(fail(
                crate::lead_in::topic::OPERATION,
                format!(
                    "there is no strategy '{strategy}' (available: {})",
                    known.join(", ")
                ),
            ));
        }
        if self.document.project.setup(setup).is_none() {
            return Err(fail(
                crate::lead_in::topic::SETUP,
                "its setup is not in the project".to_owned(),
            ));
        }
        // A strategy that needs a STEP part is not added to a setup whose
        // part is a mesh (decision record 0174), so no generation is wasted.
        if let Some(why) =
            self.strategies.get(strategy).ok().and_then(|s| {
                crate::operation::unavailable_on_setup(&self.document.project, s, setup)
            })
        {
            return Err(fail(
                crate::lead_in::topic::STEP_PART,
                why.replacen("Needs", "it needs", 1),
            ));
        }
        if let Some(tool) = tool
            && !self.document.project.tools().iter().any(|t| t.id == tool)
        {
            return Err(fail(
                crate::lead_in::topic::TOOL,
                "its tool is not in the project".to_owned(),
            ));
        }
        if let Some(set) = cut_on {
            let Some(found) = self
                .document
                .project
                .selection_sets()
                .iter()
                .find(|s| s.id == set)
            else {
                return Err(fail(
                    openchuck_path::topic::SELECTION_SET,
                    "its selection set is not in the project".to_owned(),
                ));
            };
            // A set made on another model can never be resolved against the
            // setup's part (as `set_operation_selection` refuses it).
            if let Some(part) = self.document.project.setup(setup).and_then(|s| s.part)
                && found.model != part
            {
                return Err(fail(
                    openchuck_path::topic::SELECTION_SET,
                    format!(
                        "its selection set '{}' was made on a different model from the setup's part",
                        found.name
                    ),
                ));
            }
            if !self
                .strategies
                .get(strategy)
                .is_ok_and(|s| s.honours_region())
            {
                return Err(fail(
                    openchuck_path::topic::SELECTION_SET,
                    format!("the strategy '{strategy}' ignores selections, so it cannot take one"),
                ));
            }
        }
        let material =
            crate::preset::chosen_material(&self.document.project, setup, tool, material)
                .map_err(|reason| fail(crate::lead_in::topic::MATERIAL, reason))?;
        // Rotary roughing starts with a stock to leave for the finishing that
        // follows, a tenth of the tool's diameter, written into the operation
        // so the inspector shows it as set (decision record 0205).
        let mut parameters = BTreeMap::new();
        if strategy == openchuck_path::roughing::NAME
            && let Some(snapshot) =
                tool.and_then(|id| self.document.project.tools().iter().find(|t| t.id == id))
        {
            parameters.insert(
                openchuck_path::params::names::STOCK_TO_LEAVE.to_owned(),
                openchuck_project::ParameterValue::Number(default_roughing_stock_to_leave(
                    snapshot.tool.diameter.0,
                )),
            );
        }
        // A strategy that can cut its extra passes beside their region
        // starts with that order, written into the operation; one saved
        // without it keeps the order it had (decision record 0520).
        if self
            .strategies
            .get(strategy)
            .is_ok_and(|s| s.schema().get(openchuck_path::order::PARAMETER).is_some())
        {
            parameters.insert(
                openchuck_path::order::PARAMETER.to_owned(),
                openchuck_project::ParameterValue::Text(
                    openchuck_path::order::BY_REGION.to_owned(),
                ),
            );
        }
        // A strategy that can keep its links between passes low starts with
        // them low, written into the operation; one saved without it keeps
        // retracting (the owner's choice, decision record 0521, which
        // amends 0496 for new operations).
        if self.strategies.get(strategy).is_ok_and(|s| {
            s.schema()
                .get(openchuck_path::axial::parameter::LINK_HEIGHT)
                .is_some()
        }) {
            parameters.insert(
                openchuck_path::axial::parameter::LINK_HEIGHT.to_owned(),
                openchuck_project::ParameterValue::Text(
                    openchuck_path::axial::parameter::LOW.to_owned(),
                ),
            );
        }
        // A strategy that offers rings starts with blended steps between
        // them, written into the operation; one saved without it keeps sharp
        // steps (the owner's choice D3, decision record 0545 item 1).
        if self.strategies.get(strategy).is_ok_and(|s| {
            s.schema()
                .get(openchuck_path::helical::parameter::RING_STEP)
                .is_some()
        }) {
            parameters.insert(
                openchuck_path::helical::parameter::RING_STEP.to_owned(),
                openchuck_project::ParameterValue::Text(
                    openchuck_path::helical::parameter::BLENDED.to_owned(),
                ),
            );
        }
        // A strategy that can stay down between its passes starts with it
        // on, written into the operation; one saved without it keeps
        // lifting between passes (issue #854, the owner's answer of 23 Nov
        // 2026 to Q2, in decision 0545 D3's pattern).
        if self.strategies.get(strategy).is_ok_and(|s| {
            s.schema()
                .get(openchuck_path::face_flow::parameter::STAY_DOWN)
                .is_some()
        }) {
            parameters.insert(
                openchuck_path::face_flow::parameter::STAY_DOWN.to_owned(),
                openchuck_project::ParameterValue::Flag(true),
            );
        }
        // A finishing strategy that offers Finish to a point starts with it
        // on, written into the operation, so a part that ends in a point is
        // cut to the point; one saved without it keeps its program (decision
        // 0695, Q2 (a) A, the owner's answer, in decision 0545 D3's pattern).
        if self.strategies.get(strategy).is_ok_and(|s| {
            s.schema()
                .get(openchuck_path::finishing::parameter::FINISH_TO_A_POINT)
                .is_some()
        }) {
            parameters.insert(
                openchuck_path::finishing::parameter::FINISH_TO_A_POINT.to_owned(),
                openchuck_project::ParameterValue::Flag(true),
            );
        }
        // A strategy that offers the Thorough gouge check starts with it on,
        // written into the operation, so every move of a new operation is
        // proven within the tolerance for the whole cutting part; one saved
        // without it keeps its program, and the schema's default stays off
        // (decision 0752, the owner's approval of 5 Dec 2026, in decision
        // 0545 D3's pattern).
        if self.strategies.get(strategy).is_ok_and(|s| {
            s.schema()
                .get(openchuck_path::simultaneous::parameter::THOROUGH_CHECK)
                .is_some()
        }) {
            parameters.insert(
                openchuck_path::simultaneous::parameter::THOROUGH_CHECK.to_owned(),
                openchuck_project::ParameterValue::Flag(true),
            );
        }
        // A strategy that offers Limit tool load starts with it on, written
        // into the operation, so a new operation cuts deep stock in layers
        // within the tool's largest cut section; one saved without it keeps
        // it off and keeps its program, and the schema's default stays off
        // (decision record 0698, Q7 A, the owner's answer of 25 Nov 2026, in
        // decision 0545 D3's pattern).
        if self.strategies.get(strategy).is_ok_and(|s| {
            s.schema()
                .get(openchuck_path::load_relief::parameter::LIMIT_TOOL_LOAD)
                .is_some()
        }) {
            parameters.insert(
                openchuck_path::load_relief::parameter::LIMIT_TOOL_LOAD.to_owned(),
                openchuck_project::ParameterValue::Flag(true),
            );
        }
        // Face flow starts with Pattern Automatic; one saved without it
        // keeps its passes along the guide (the owner's decision of 23 Nov
        // 2026, decision 0545 D3's pattern).
        if strategy == openchuck_path::face_flow::NAME {
            parameters.insert(
                openchuck_path::face_flow::parameter::PATTERN.to_owned(),
                openchuck_project::ParameterValue::Text(
                    openchuck_path::face_flow::parameter::AUTOMATIC.to_owned(),
                ),
            );
        }
        // Face flow starts with a Shortest cut of Tool diameter, which follows
        // the operation's tool; one saved without it keeps every cut (issue
        // #854, the owner's decisions of 23 Nov 2026, decision 0545 D3's
        // pattern).
        if strategy == openchuck_path::face_flow::NAME {
            parameters.insert(
                openchuck_path::face_flow::parameter::SHORTEST_CUT.to_owned(),
                openchuck_project::ParameterValue::Text(
                    openchuck_path::params::TOOL_DIAMETER.to_owned(),
                ),
            );
        }
        // A strategy that offers Plunge where no ramp fits and Steeper ramp
        // near the axis starts with both on, written into the operation, so a
        // Ramp entry plunges only the passes with no room to ramp, each said
        // in a note, instead of refusing them; one saved without them keeps
        // them off and keeps its program (decision 0695,
        // Q4 (iii), the owner's answer, in decision 0545 D3's pattern).
        // Only where Entry offers Ramp (not drilling).
        let offers_ramp = |schema: &openchuck_path::ParameterSchema| {
            schema
                .get(openchuck_path::params::names::ENTRY)
                .is_some_and(|spec| match &spec.kind {
                    openchuck_path::ParameterKind::Choice { options, .. } => options
                        .iter()
                        .any(|o| o == openchuck_path::params::EntryStyle::Ramp.name()),
                    _ => false,
                })
        };
        if let Ok(s) = self.strategies.get(strategy)
            && offers_ramp(&s.schema())
        {
            let schema = s.schema();
            for name in [
                openchuck_path::params::names::ALLOW_SINGLE_POINT_PLUNGE,
                openchuck_path::params::names::RAMP_STEEPER_NEAR_AXIS,
            ] {
                if schema.get(name).is_some() {
                    parameters.insert(
                        name.to_owned(),
                        openchuck_project::ParameterValue::Flag(true),
                    );
                }
            }
        }
        // Rotary roughing and Facing, which remove material in layers, start
        // with a Ramp entry, so each entry's load is spread along the pass;
        // every other strategy keeps the schema's Plunge, and an operation
        // saved without Entry reads it and keeps its program (issue #1035,
        // the owner's answer D).
        if (strategy == openchuck_path::roughing::NAME || strategy == openchuck_path::facing::NAME)
            && let Ok(s) = self.strategies.get(strategy)
            && offers_ramp(&s.schema())
        {
            parameters.insert(
                openchuck_path::params::names::ENTRY.to_owned(),
                openchuck_project::ParameterValue::Text(
                    openchuck_path::params::EntryStyle::Ramp.name().to_owned(),
                ),
            );
        }
        // Pencil clean-up starts with a Shortest cut of Tool diameter, which
        // follows the operation's tool, as face flow's does (issue #892, the
        // owner's answer A). One saved without it still takes the tool's
        // diameter when the path is made (decision 0684 item 3).
        if strategy == openchuck_path::pencil::NAME {
            parameters.insert(
                openchuck_path::pencil::pencil_parameter::MIN_LENGTH.to_owned(),
                openchuck_project::ParameterValue::Text(
                    openchuck_path::params::TOOL_DIAMETER.to_owned(),
                ),
            );
        }
        parameters.extend(extra);
        let id = OperationId::new();
        self.execute(Command::Add {
            item: Item::Operation(Operation {
                id,
                order: OrderKey::default(),
                name: name.to_owned(),
                setup,
                strategy: strategy.to_owned(),
                tool,
                selections: cut_on.into_iter().collect(),
                boundary: None,
                avoid: Vec::new(),
                check: Vec::new(),
                restriction_options: RestrictionOptions::default(),
                spindle_speed: None,
                material,
                parameters,
                enabled: true,
            }),
            placement,
        })?;
        Ok(id)
    }

    /// Removes operation `id` (UI-06). One undoable step.
    pub fn delete_operation(&mut self, id: OperationId) -> Result<(), AppError> {
        if self.document.project.operation(id).is_none() {
            return Err(AppError::UnknownOperation(id.to_string()));
        }
        self.execute(Command::Remove(ItemId::Operation(id)))
    }
}

/// The stock to leave a new rotary roughing operation starts with: 10 percent
/// of the tool's diameter, rounded to 0.05 mm, at least 0.1 mm and at most
/// 1 mm (decision record 0205, option B; issue 223; OP-11).
pub(crate) fn default_roughing_stock_to_leave(diameter: f64) -> f64 {
    let twentieths = (diameter * 0.1 / 0.05).round();
    (twentieths / 20.0).clamp(0.1, 1.0)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]

    use super::default_roughing_stock_to_leave as leave;

    /// OP-11, decision 0205: a tenth of the diameter on a 0.05 mm step, kept
    /// between 0.1 and 1 mm.
    #[test]
    fn req_op_11_the_default_roughing_stock_to_leave_follows_the_tool_diameter() {
        assert_eq!(leave(3.175), 0.3);
        assert_eq!(leave(4.0), 0.4);
        assert_eq!(leave(6.0), 0.6);
        assert_eq!(leave(0.5), 0.1);
        assert_eq!(leave(25.0), 1.0);
    }
}

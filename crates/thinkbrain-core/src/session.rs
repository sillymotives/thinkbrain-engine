//! Deterministic, transactional session execution (`step`) and pure observation (`observe`).

use crate::eval::{EvalError, WorldView, eval_pred, render_template, render_text_spec};
use crate::model::{
    ActionDef, BoundPolicy, CompiledWorld, Effect, PropType, Value, ViewSectionDef,
};
use crate::rng::{self, DecimalU64};
use crate::state::{
    DebugInspection, Event, Observation, ObserveBudget, ObserveError, ObservedAffordance,
    ObservedEntityItem, ObservedPropertyEntry, ObservedSection, ObservedView, Refusal, RelStore,
    StepBudget, StepOutcome, WorldState,
};
use std::collections::BTreeMap;

/// Active deterministic play session bound to an opaque `CompiledWorld`.
#[derive(Debug, Clone)]
pub struct Session {
    pub(crate) world: CompiledWorld,
    pub(crate) immutable_rels: RelStore,
    pub(crate) state: WorldState,
}

enum TxAbort {
    Refused(Refusal),
    BudgetExceeded(String),
}

impl From<EvalError> for TxAbort {
    fn from(err: EvalError) -> Self {
        match err {
            EvalError::BudgetExceeded(reason) => Self::BudgetExceeded(reason),
            EvalError::AbsentRelationTarget { .. } => Self::Refused(Refusal {
                code: "absent_relation_target".to_owned(),
                message: "Action refused: required target relationship is absent.".to_owned(),
            }),
            EvalError::IncompatiblePropertyReference { .. } => Self::Refused(Refusal {
                code: "incompatible_property_reference".to_owned(),
                message: "Action refused: target entity lacks required property.".to_owned(),
            }),
        }
    }
}

impl Session {
    /// Start a fresh deterministic session from a validated `CompiledWorld` and `seed`.
    pub fn new(world: CompiledWorld, seed: u64) -> Self {
        let mut immutable_rels = RelStore::default();
        for rel in world.data.relations.values() {
            if !rel.mutable {
                immutable_rels.edges.entry(rel.name.clone()).or_default();
            }
        }
        for edge in &world.data.immutable_edges {
            if let Some(def) = world.data.relations.get(&edge.rel) {
                let _ = immutable_rels.insert_strict_initial(def, &edge.from, &edge.to);
            }
        }
        let state = WorldState::from_compiled(&world, seed);
        Self {
            world,
            immutable_rels,
            state,
        }
    }

    pub fn world(&self) -> &CompiledWorld {
        &self.world
    }

    pub fn step_count(&self) -> u64 {
        self.state.step
    }

    pub fn ended(&self) -> Option<&str> {
        self.state.ended.as_deref()
    }

    /// Execute one typed event inside a single atomic transaction.
    pub fn step(&mut self, event: Event) -> StepOutcome {
        if self.state.ended.is_some() {
            return StepOutcome::Refused(Refusal {
                code: "already_ended".to_owned(),
                message: "The world has already ended.".to_owned(),
            });
        }

        let Event::PlayerAction {
            action_id,
            bindings,
        } = event;

        let Some(action) = self.world.action(&action_id).cloned() else {
            return StepOutcome::InvalidEvent {
                message: format!("unknown action_id {action_id:?}"),
            };
        };

        if let Err(msg) = self.validate_bindings(&action, &bindings) {
            return StepOutcome::InvalidEvent { message: msg };
        }

        let mut budget = StepBudget::from_world(&self.world);

        // Step 3: Evaluate attempt eligibility against committed state at step T.
        let committed_view = WorldView {
            world: &self.world,
            state: &self.state,
            immutable_rels: &self.immutable_rels,
        };
        match eval_pred(&committed_view, &action.allow_when, &bindings, &mut budget) {
            Ok(true) => {}
            Ok(false) => {
                return StepOutcome::Refused(Refusal {
                    code: "not_eligible".to_owned(),
                    message: "That action is not currently eligible.".to_owned(),
                });
            }
            Err(EvalError::BudgetExceeded(reason)) => {
                return StepOutcome::BudgetExceeded { reason };
            }
            Err(err) => {
                return match TxAbort::from(err) {
                    TxAbort::Refused(r) => StepOutcome::Refused(r),
                    TxAbort::BudgetExceeded(reason) => StepOutcome::BudgetExceeded { reason },
                };
            }
        }

        // Step 4: Fork provisional state.
        let mut provisional = self.state.clone();
        let mut narrative: Vec<String> = Vec::new();

        // Step 5: Execute first matching action rule.
        let tx_res = self.run_transaction(
            &action,
            &bindings,
            &mut provisional,
            &mut narrative,
            &mut budget,
        );

        match tx_res {
            Ok(()) => {
                provisional.step = self.state.step.saturating_add(1);
                let step = DecimalU64(provisional.step);
                let ended = provisional.ended.clone();
                self.state = provisional;
                StepOutcome::Committed {
                    step,
                    ended,
                    narrative,
                }
            }
            Err(TxAbort::Refused(refusal)) => StepOutcome::Refused(refusal),
            Err(TxAbort::BudgetExceeded(reason)) => StepOutcome::BudgetExceeded { reason },
        }
    }

    fn validate_bindings(
        &self,
        action: &ActionDef,
        bindings: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        if bindings.len() != action.params.len() {
            return Err(format!(
                "action {:?} expects {} binding(s), got {}",
                action.id,
                action.params.len(),
                bindings.len()
            ));
        }
        for (pname, expected_kind) in &action.params {
            let Some(eid) = bindings.get(pname) else {
                return Err(format!("missing binding for parameter {pname:?}"));
            };
            let Some(edef) = self.world.data.entities.get(eid) else {
                return Err(format!("unknown entity {eid:?} for parameter {pname:?}"));
            };
            if &edef.kind != expected_kind {
                return Err(format!(
                    "entity {eid:?} has kind {:?}, expected {expected_kind:?} for parameter {pname:?}",
                    edef.kind
                ));
            }
        }
        Ok(())
    }

    fn run_transaction(
        &self,
        action: &ActionDef,
        bindings: &BTreeMap<String, String>,
        provisional: &mut WorldState,
        narrative: &mut Vec<String>,
        budget: &mut StepBudget,
    ) -> Result<(), TxAbort> {
        let mut matched_rule = None;
        for rule in &action.rules {
            let matches = match &rule.when {
                Some(pred) => {
                    let pview = WorldView {
                        world: &self.world,
                        state: provisional,
                        immutable_rels: &self.immutable_rels,
                    };
                    eval_pred(&pview, pred, bindings, budget)?
                }
                None => true,
            };
            if matches {
                matched_rule = Some(rule);
                break;
            }
        }

        let Some(rule) = matched_rule else {
            return Err(TxAbort::Refused(Refusal {
                code: "no_matching_rule".to_owned(),
                message: "No rule matched this action.".to_owned(),
            }));
        };

        self.apply_effects(&rule.effects, bindings, provisional, narrative, budget)?;

        // Step 6: Evaluate becomes_true triggers in declared order, at most once each.
        let empty_bindings = BTreeMap::new();
        for trigger in &self.world.data.triggers {
            let cview = WorldView {
                world: &self.world,
                state: &self.state,
                immutable_rels: &self.immutable_rels,
            };
            let was_true = eval_pred(&cview, &trigger.when, &empty_bindings, budget)?;
            if !was_true {
                let pview = WorldView {
                    world: &self.world,
                    state: provisional,
                    immutable_rels: &self.immutable_rels,
                };
                let now_true = eval_pred(&pview, &trigger.when, &empty_bindings, budget)?;
                if now_true {
                    self.apply_effects(
                        &trigger.effects,
                        &empty_bindings,
                        provisional,
                        narrative,
                        budget,
                    )?;
                }
            }
        }

        // Step 7: Evaluate prioritized endings after triggers settle.
        for ending in &self.world.data.endings {
            let pview = WorldView {
                world: &self.world,
                state: provisional,
                immutable_rels: &self.immutable_rels,
            };
            if eval_pred(&pview, &ending.when, &empty_bindings, budget)? {
                let line = render_text_spec(&pview, &ending.text, &empty_bindings, budget)?;
                narrative.push(line);
                provisional.ended = Some(ending.id.clone());
                break;
            }
        }

        Ok(())
    }

    fn apply_effects(
        &self,
        effects: &[Effect],
        bindings: &BTreeMap<String, String>,
        provisional: &mut WorldState,
        narrative: &mut Vec<String>,
        budget: &mut StepBudget,
    ) -> Result<(), TxAbort> {
        for effect in effects {
            budget.tick_effect().map_err(TxAbort::BudgetExceeded)?;
            match effect {
                Effect::SetProp {
                    entity,
                    prop,
                    value,
                } => {
                    let eid = {
                        let pview = WorldView {
                            world: &self.world,
                            state: provisional,
                            immutable_rels: &self.immutable_rels,
                        };
                        pview.resolve_entity_required(entity, bindings)?
                    };
                    let Some(pt) = self.world.prop_def(&eid, prop) else {
                        return Err(TxAbort::from(EvalError::IncompatiblePropertyReference {
                            entity: eid.clone(),
                            kind: self.world.data.entities[&eid].kind.clone(),
                            prop: prop.clone(),
                        }));
                    };
                    if pt.validate_value(value).is_err() {
                        return Err(TxAbort::Refused(Refusal {
                            code: "property_bound_violation".to_owned(),
                            message: "Action refused: property value violates bounds.".to_owned(),
                        }));
                    }
                    if let Some(m) = provisional.props.get_mut(&eid) {
                        m.insert(prop.clone(), value.clone());
                    }
                }
                Effect::CopyProp {
                    from_entity,
                    from_prop,
                    to_entity,
                    to_prop,
                } => {
                    let (src_val, dst_id) = {
                        let pview = WorldView {
                            world: &self.world,
                            state: provisional,
                            immutable_rels: &self.immutable_rels,
                        };
                        let sid = pview.resolve_entity_required(from_entity, bindings)?;
                        let did = pview.resolve_entity_required(to_entity, bindings)?;
                        let v = pview.read_prop(&sid, from_prop)?.clone();
                        (v, did)
                    };
                    let Some(pt) = self.world.prop_def(&dst_id, to_prop) else {
                        return Err(TxAbort::from(EvalError::IncompatiblePropertyReference {
                            entity: dst_id.clone(),
                            kind: self.world.data.entities[&dst_id].kind.clone(),
                            prop: to_prop.clone(),
                        }));
                    };
                    let final_val = match (pt, &src_val) {
                        (
                            PropType::Int {
                                min,
                                max,
                                overflow_policy,
                                underflow_policy,
                                ..
                            },
                            Value::Int(i),
                        ) => Value::Int(apply_int_bounds(
                            i128::from(*i),
                            *min,
                            *max,
                            *overflow_policy,
                            *underflow_policy,
                        )?),
                        _ => {
                            if pt.validate_value(&src_val).is_err() {
                                return Err(TxAbort::Refused(Refusal {
                                    code: "property_bound_violation".to_owned(),
                                    message:
                                        "Action refused: copied value violates destination bounds."
                                            .to_owned(),
                                }));
                            }
                            src_val
                        }
                    };
                    if let Some(m) = provisional.props.get_mut(&dst_id) {
                        m.insert(to_prop.clone(), final_val);
                    }
                }
                Effect::AdjustInt {
                    entity,
                    prop,
                    delta,
                } => {
                    let (eid, cur) = {
                        let pview = WorldView {
                            world: &self.world,
                            state: provisional,
                            immutable_rels: &self.immutable_rels,
                        };
                        let id = pview.resolve_entity_required(entity, bindings)?;
                        let v = pview.read_prop(&id, prop)?;
                        let Some(i) = v.as_i64() else {
                            return Err(TxAbort::from(EvalError::IncompatiblePropertyReference {
                                entity: id.clone(),
                                kind: self.world.data.entities[&id].kind.clone(),
                                prop: prop.clone(),
                            }));
                        };
                        (id, i)
                    };
                    let Some(PropType::Int {
                        min,
                        max,
                        overflow_policy,
                        underflow_policy,
                        ..
                    }) = self.world.prop_def(&eid, prop)
                    else {
                        return Err(TxAbort::from(EvalError::IncompatiblePropertyReference {
                            entity: eid.clone(),
                            kind: self.world.data.entities[&eid].kind.clone(),
                            prop: prop.clone(),
                        }));
                    };
                    let next = apply_int_bounds(
                        i128::from(cur) + i128::from(*delta),
                        *min,
                        *max,
                        *overflow_policy,
                        *underflow_policy,
                    )?;
                    if let Some(m) = provisional.props.get_mut(&eid) {
                        m.insert(prop.clone(), Value::Int(next));
                    }
                }
                Effect::SetRel { rel, from, to } => {
                    let (fid, tid) = {
                        let pview = WorldView {
                            world: &self.world,
                            state: provisional,
                            immutable_rels: &self.immutable_rels,
                        };
                        (
                            pview.resolve_entity_required(from, bindings)?,
                            pview.resolve_entity_required(to, bindings)?,
                        )
                    };
                    let rdef = &self.world.data.relations[rel];
                    let fkind = &self.world.data.entities[&fid].kind;
                    let tkind = &self.world.data.entities[&tid].kind;
                    if !rdef.from_kinds.contains(fkind) || !rdef.to_kinds.contains(tkind) {
                        return Err(TxAbort::Refused(Refusal {
                            code: "relation_kind_mismatch".to_owned(),
                            message: "Action refused: relation endpoint kind mismatch.".to_owned(),
                        }));
                    }
                    if provisional.mutable_rels.set_edge(rdef, &fid, &tid).is_err() {
                        return Err(TxAbort::Refused(Refusal {
                            code: "cardinality_violation".to_owned(),
                            message: "Action refused: relation cardinality constraint violated."
                                .to_owned(),
                        }));
                    }
                }
                Effect::ClearRel { rel, from, to } => {
                    let (fid, tid) = {
                        let pview = WorldView {
                            world: &self.world,
                            state: provisional,
                            immutable_rels: &self.immutable_rels,
                        };
                        let f = pview.resolve_entity_required(from, bindings)?;
                        let t = match to {
                            Some(expr) => Some(pview.resolve_entity_required(expr, bindings)?),
                            None => None,
                        };
                        (f, t)
                    };
                    let rdef = &self.world.data.relations[rel];
                    provisional
                        .mutable_rels
                        .clear_edge(rdef, &fid, tid.as_deref());
                }
                Effect::RollInt {
                    entity,
                    prop,
                    min,
                    max,
                } => {
                    budget.tick_rng().map_err(TxAbort::BudgetExceeded)?;
                    let eid = {
                        let pview = WorldView {
                            world: &self.world,
                            state: provisional,
                            immutable_rels: &self.immutable_rels,
                        };
                        pview.resolve_entity_required(entity, bindings)?
                    };
                    let Some(PropType::Int {
                        min: pmin,
                        max: pmax,
                        overflow_policy,
                        underflow_policy,
                        ..
                    }) = self.world.prop_def(&eid, prop)
                    else {
                        return Err(TxAbort::from(EvalError::IncompatiblePropertyReference {
                            entity: eid.clone(),
                            kind: self.world.data.entities[&eid].kind.clone(),
                            prop: prop.clone(),
                        }));
                    };
                    let span = (i128::from(*max) - i128::from(*min) + 1) as u128;
                    let (next_rng, offset) = rng::randbelow(provisional.rng_state, span)
                        .map_err(|_| TxAbort::BudgetExceeded("invalid RNG span".to_owned()))?;
                    provisional.rng_state = next_rng;
                    let raw_val = i128::from(*min) + i128::from(offset);
                    let bounded = apply_int_bounds(
                        raw_val,
                        *pmin,
                        *pmax,
                        *overflow_policy,
                        *underflow_policy,
                    )?;
                    if let Some(m) = provisional.props.get_mut(&eid) {
                        m.insert(prop.clone(), Value::Int(bounded));
                    }
                }
                Effect::ChooseWeighted { options } => {
                    budget.tick_rng().map_err(TxAbort::BudgetExceeded)?;
                    let total: u128 = options.iter().map(|o| u128::from(o.weight)).sum();
                    let (next_rng, mut pick) = rng::randbelow(provisional.rng_state, total)
                        .map_err(|_| {
                            TxAbort::BudgetExceeded("invalid RNG weight sum".to_owned())
                        })?;
                    provisional.rng_state = next_rng;
                    for opt in options {
                        let w = u64::from(opt.weight);
                        if pick < w {
                            self.apply_effects(
                                &opt.effects,
                                bindings,
                                provisional,
                                narrative,
                                budget,
                            )?;
                            break;
                        }
                        pick -= w;
                    }
                }
                Effect::Emit { text } => {
                    let pview = WorldView {
                        world: &self.world,
                        state: provisional,
                        immutable_rels: &self.immutable_rels,
                    };
                    let line = render_text_spec(&pview, text, bindings, budget)?;
                    narrative.push(line);
                }
                Effect::Reject { code, text } => {
                    // Render refusal strictly against COMMITTED state so rolled-back provisional
                    // mutations can never be disclosed in refusal output.
                    let cview = WorldView {
                        world: &self.world,
                        state: &self.state,
                        immutable_rels: &self.immutable_rels,
                    };
                    let message = render_text_spec(&cview, text, bindings, budget)?;
                    return Err(TxAbort::Refused(Refusal {
                        code: code.clone(),
                        message,
                    }));
                }
            }
        }
        Ok(())
    }
}

fn apply_int_bounds(
    candidate: i128,
    min: Option<i64>,
    max: Option<i64>,
    overflow_policy: BoundPolicy,
    underflow_policy: BoundPolicy,
) -> Result<i64, TxAbort> {
    let lo = i128::from(min.unwrap_or(i64::MIN));
    let hi = i128::from(max.unwrap_or(i64::MAX));
    if candidate > hi {
        return match overflow_policy {
            BoundPolicy::Clamp => Ok(hi as i64),
            BoundPolicy::Reject => Err(TxAbort::Refused(Refusal {
                code: "int_overflow".to_owned(),
                message: "Action refused: integer upper bound exceeded.".to_owned(),
            })),
        };
    }
    if candidate < lo {
        return match underflow_policy {
            BoundPolicy::Clamp => Ok(lo as i64),
            BoundPolicy::Reject => Err(TxAbort::Refused(Refusal {
                code: "int_underflow".to_owned(),
                message: "Action refused: integer lower bound exceeded.".to_owned(),
            })),
        };
    }
    Ok(candidate as i64)
}

impl Session {
    /// Pure, read-only, discovery-filtered player observation at committed step T.
    pub fn observe(&self) -> Result<Observation, ObserveError> {
        let mut budget = ObserveBudget::from_world(&self.world);
        let view = WorldView {
            world: &self.world,
            state: &self.state,
            immutable_rels: &self.immutable_rels,
        };
        let empty = BTreeMap::new();

        let mut views = Vec::with_capacity(self.world.data.views.len());
        for vdef in &self.world.data.views {
            let mut sections = Vec::with_capacity(vdef.sections.len());
            for sec in &vdef.sections {
                match sec {
                    ViewSectionDef::Text { title, text } => {
                        let rendered = render_text_spec(&view, text, &empty, &mut budget)?;
                        sections.push(ObservedSection::Text {
                            title: title.clone(),
                            text: rendered,
                        });
                    }
                    ViewSectionDef::EntityList {
                        title,
                        entity_kind,
                        filter,
                        label,
                    } => {
                        let mut items = Vec::new();
                        for (eid, edef) in &self.world.data.entities {
                            if &edef.kind != entity_kind {
                                continue;
                            }
                            let mut b = BTreeMap::new();
                            b.insert("self".to_owned(), eid.clone());
                            if eval_pred(&view, filter, &b, &mut budget)? {
                                let lbl = render_template(&view, label, &b, &mut budget)?;
                                items.push(ObservedEntityItem {
                                    entity_id: eid.clone(),
                                    label: lbl,
                                });
                            }
                        }
                        sections.push(ObservedSection::EntityList {
                            title: title.clone(),
                            items,
                        });
                    }
                    ViewSectionDef::PropertyList { title, entries } => {
                        let mut out_entries = Vec::new();
                        for entry in entries {
                            if let Some(vis) = &entry.visible_when
                                && !eval_pred(&view, vis, &empty, &mut budget)?
                            {
                                continue;
                            }
                            let eid = view.resolve_entity_required(&entry.entity, &empty)?;
                            let val = view.read_prop(&eid, &entry.prop)?.display_text();
                            budget.charge_bytes(entry.label.len() + val.len())?;
                            out_entries.push(ObservedPropertyEntry {
                                label: entry.label.clone(),
                                value: val,
                            });
                        }
                        sections.push(ObservedSection::PropertyList {
                            title: title.clone(),
                            entries: out_entries,
                        });
                    }
                }
            }
            views.push(ObservedView {
                id: vdef.id.clone(),
                title: vdef.title.clone(),
                sections,
            });
        }

        let mut affordances = Vec::new();
        if self.state.ended.is_none() {
            for action in &self.world.data.actions {
                self.enumerate_affordances(&view, action, &mut budget, &mut affordances)?;
            }
        }

        Ok(Observation {
            world_id: self.world.data.world_id.clone(),
            step: DecimalU64(self.state.step),
            ended: self.state.ended.clone(),
            views,
            affordances,
        })
    }

    fn enumerate_affordances(
        &self,
        view: &WorldView<'_>,
        action: &ActionDef,
        budget: &mut ObserveBudget,
        out: &mut Vec<ObservedAffordance>,
    ) -> Result<(), ObserveError> {
        let param_list: Vec<(&String, Vec<&String>)> = action
            .params
            .iter()
            .map(|(pname, kind)| {
                let ids: Vec<&String> = self
                    .world
                    .data
                    .entities
                    .iter()
                    .filter(|(_, e)| &e.kind == kind)
                    .map(|(id, _)| id)
                    .collect();
                (pname, ids)
            })
            .collect();

        let mut current = BTreeMap::new();
        let mut tested: usize = 0;
        self.enumerate_rec(
            view,
            action,
            &param_list,
            0,
            &mut current,
            &mut tested,
            budget,
            out,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn enumerate_rec(
        &self,
        view: &WorldView<'_>,
        action: &ActionDef,
        params: &[(&String, Vec<&String>)],
        idx: usize,
        current: &mut BTreeMap<String, String>,
        tested: &mut usize,
        budget: &mut ObserveBudget,
        out: &mut Vec<ObservedAffordance>,
    ) -> Result<(), ObserveError> {
        if idx == params.len() {
            *tested += 1;
            if *tested > budget.max_candidates_per_action {
                return Err(ObserveError::BudgetExceeded(format!(
                    "candidate enumeration budget ({}) exceeded for action {:?}",
                    budget.max_candidates_per_action, action.id
                )));
            }
            if eval_pred(view, &action.allow_when, current, budget)?
                && eval_pred(view, &action.discover_when, current, budget)?
            {
                if out.len() >= budget.max_affordances_total {
                    return Err(ObserveError::BudgetExceeded(format!(
                        "total affordance budget ({}) exceeded",
                        budget.max_affordances_total
                    )));
                }
                let label = render_template(view, &action.label, current, budget)?;
                out.push(ObservedAffordance {
                    action_id: action.id.clone(),
                    bindings: current.clone(),
                    category: action.category.clone(),
                    label,
                });
            }
            return Ok(());
        }

        let (pname, candidates) = &params[idx];
        for eid in candidates {
            current.insert((*pname).clone(), (*eid).clone());
            self.enumerate_rec(view, action, params, idx + 1, current, tested, budget, out)?;
        }
        current.remove(*pname);
        Ok(())
    }

    /// Separate author/debug inspection API (explicitly distinct from `observe()`).
    pub fn inspect_debug(&self) -> DebugInspection {
        DebugInspection {
            world_id: self.world.data.world_id.clone(),
            world_digest: self.world.digest.clone(),
            step: DecimalU64(self.state.step),
            rng_seed: DecimalU64(self.state.rng_seed),
            rng_state: DecimalU64(self.state.rng_state),
            ended: self.state.ended.clone(),
            props: self.state.props.clone(),
            mutable_rels: self.state.mutable_rels.export_sorted(),
            immutable_rels: self.immutable_rels.export_sorted(),
        }
    }
}

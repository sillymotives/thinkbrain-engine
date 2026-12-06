//! Deterministic, transactional session execution (`step` / `step_with_diagnostics`)
//! and pure, fully bounded observation (`observe`).

use crate::eval::{
    EvalError, WorldView, eval_param_scope, eval_pred, render_template, render_text_spec,
};
use crate::index::{ObserveIndex, entity_filter_shape};
use crate::model::{
    ActionDef, ArithMode, BoundPolicy, CompiledWorld, Effect, Expr, MAX_CUE_ALT_TEXT_BYTES,
    PredExpr, PropType, Value, ViewSectionDef,
};
use crate::rng::{self, DecimalU64, MeteredRngError};
use crate::state::{
    DebugInspection, Event, MediaCue, Observation, ObserveBudget, ObserveError, ObservedAffordance,
    ObservedEntityItem, ObservedPropertyEntry, ObservedSection, ObservedView, Refusal, RelStore,
    StepBudget, StepDiagnostic, StepOutcome, StepReport, Tx, WorldState,
};
use std::collections::BTreeMap;

/// Active deterministic play session bound to an opaque `CompiledWorld`.
#[derive(Debug, Clone)]
pub struct Session {
    pub(crate) world: CompiledWorld,
    pub(crate) immutable_rels: RelStore,
    pub(crate) state: WorldState,
    pub(crate) index: ObserveIndex,
}

/// One neighbour met while walking an index range.
enum Cand<'s> {
    /// A candidate of the requested kind and its rank in that kind's id list.
    Hit(&'s String, usize),
    /// A neighbour of a different kind: not a candidate, but inspected.
    Miss,
}

struct Indexed<'s> {
    total: usize,
    survivors: Box<dyn Iterator<Item = Cand<'s>> + 's>,
}

enum TxAbort {
    AuthoredRefusal {
        code: String,
        message: String,
        tainted: bool,
    },
    EngineRefusal {
        debug_code: String,
        debug_detail: String,
    },
    BudgetExceeded(String),
}

/// Release-build write-set guard failure (never a `debug_assert!`): an atomic engine refusal.
fn write_set_refusal(detail: String) -> TxAbort {
    TxAbort::EngineRefusal {
        debug_code: "immutable_property_write".to_owned(),
        debug_detail: detail,
    }
}

impl From<EvalError> for TxAbort {
    fn from(err: EvalError) -> Self {
        match err {
            EvalError::BudgetExceeded(reason) => Self::BudgetExceeded(reason),
            EvalError::AbsentRelationTarget { rel, entity } => Self::EngineRefusal {
                debug_code: "absent_relation_target".to_owned(),
                debug_detail: format!("absent relation target for {rel:?} from {entity:?}"),
            },
            EvalError::IncompatiblePropertyReference { entity, kind, prop } => {
                Self::EngineRefusal {
                    debug_code: "incompatible_property_reference".to_owned(),
                    debug_detail: format!(
                        "entity {entity:?} of kind {kind:?} lacks property {prop:?}"
                    ),
                }
            }
        }
    }
}

fn unavailable_player_refusal() -> Refusal {
    Refusal {
        code: "action_unavailable".to_owned(),
        message: "That action cannot be performed.".to_owned(),
    }
}

fn scrubbed_player_refusal() -> Refusal {
    Refusal {
        code: "action_refused".to_owned(),
        message: "That action could not be completed.".to_owned(),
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
        let mut targets = crate::state::StrictTargets::default();
        for edge in &world.data.immutable_edges {
            if let Some(def) = world.data.relations.get(&edge.rel) {
                let _ =
                    immutable_rels.insert_strict_initial(def, &edge.from, &edge.to, &mut targets);
            }
        }
        let state = WorldState::from_compiled(&world, seed);
        let index = ObserveIndex::build(&world, &immutable_rels);
        Self {
            world,
            immutable_rels,
            state,
            index,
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

    /// Execute one typed event inside a single atomic transaction, returning only the
    /// player-safe outcome (no internal IDs, kind mismatches, or rolled-back branch disclosures).
    pub fn step(&mut self, event: Event) -> StepOutcome {
        self.step_with_diagnostics(event).outcome
    }

    /// Execute one typed event and return both the player-safe `StepOutcome` and a separate
    /// author/debug `StepDiagnostic` for creator tooling and tests.
    pub fn step_with_diagnostics(&mut self, event: Event) -> StepReport {
        if self.state.ended.is_some() {
            return StepReport {
                outcome: StepOutcome::Refused(Refusal {
                    code: "already_ended".to_owned(),
                    message: "The world has already ended.".to_owned(),
                }),
                diagnostic: Some(StepDiagnostic {
                    code: "already_ended".to_owned(),
                    detail: "session has already reached an ending".to_owned(),
                }),
            };
        }

        let Event::PlayerAction {
            action_id,
            bindings,
        } = event;

        let Some(action) = self.world.action(&action_id) else {
            return StepReport {
                outcome: StepOutcome::Refused(unavailable_player_refusal()),
                diagnostic: Some(StepDiagnostic {
                    code: "unknown_action".to_owned(),
                    detail: format!("unknown action_id {action_id:?}"),
                }),
            };
        };

        if let Err(detail) = self.validate_bindings(action, &bindings) {
            return StepReport {
                outcome: StepOutcome::Refused(unavailable_player_refusal()),
                diagnostic: Some(StepDiagnostic {
                    code: "invalid_bindings".to_owned(),
                    detail,
                }),
            };
        }

        let mut budget = StepBudget::from_world(&self.world);

        // Evaluate attempt eligibility against committed state at step T.
        let committed_view = WorldView {
            world: &self.world,
            state: &self.state,
            tx: None,
            immutable_rels: &self.immutable_rels,
        };
        match eval_pred(&committed_view, &action.allow_when, &bindings, &mut budget) {
            Ok(true) => {}
            Ok(false) => {
                return StepReport {
                    outcome: StepOutcome::Refused(unavailable_player_refusal()),
                    diagnostic: Some(StepDiagnostic {
                        code: "not_eligible".to_owned(),
                        detail: format!(
                            "action {:?} failed allow_when at step {}",
                            action.id, self.state.step
                        ),
                    }),
                };
            }
            Err(EvalError::BudgetExceeded(reason)) => {
                return StepReport {
                    outcome: StepOutcome::BudgetExceeded {
                        message: "That action exceeded execution limits.".to_owned(),
                    },
                    diagnostic: Some(StepDiagnostic {
                        code: "budget_exceeded".to_owned(),
                        detail: reason,
                    }),
                };
            }
            Err(err) => {
                let TxAbort::EngineRefusal {
                    debug_code,
                    debug_detail,
                } = TxAbort::from(err)
                else {
                    unreachable!("non-budget EvalError maps to EngineRefusal");
                };
                return StepReport {
                    outcome: StepOutcome::Refused(scrubbed_player_refusal()),
                    diagnostic: Some(StepDiagnostic {
                        code: debug_code,
                        detail: debug_detail,
                    }),
                };
            }
        }

        // Checked step increment before committing (fail closed at u64::MAX).
        let Some(next_step) = self.state.step.checked_add(1) else {
            return StepReport {
                outcome: StepOutcome::Refused(scrubbed_player_refusal()),
                diagnostic: Some(StepDiagnostic {
                    code: "step_counter_overflow".to_owned(),
                    detail: "committed step counter reached u64::MAX and cannot advance".to_owned(),
                }),
            };
        };

        #[cfg(feature = "athenaeum-instrument")]
        let t_clone = std::time::Instant::now();
        let mut provisional = Tx::new(&self.state);
        #[cfg(feature = "athenaeum-instrument")]
        instrument::add(&instrument::CLONE_NS, t_clone.elapsed());
        let mut narrative: Vec<String> = Vec::new();
        let mut media_cues: Vec<MediaCue> = Vec::new();
        let mut tainted = false;

        let tx_res = self.run_transaction(
            action,
            &bindings,
            &mut provisional,
            &mut narrative,
            &mut media_cues,
            &mut budget,
            &mut tainted,
        );

        match tx_res {
            Ok(()) => {
                provisional.step = next_step;
                let step = DecimalU64(provisional.step);
                let ended = provisional.ended.clone();
                #[cfg(feature = "athenaeum-instrument")]
                let t_drop = std::time::Instant::now();
                self.state.commit(&self.world, provisional);
                #[cfg(feature = "athenaeum-instrument")]
                instrument::add(&instrument::DROP_NS, t_drop.elapsed());
                StepReport {
                    outcome: StepOutcome::Committed {
                        step,
                        ended,
                        narrative,
                        media_cues,
                    },
                    diagnostic: None,
                }
            }
            Err(TxAbort::AuthoredRefusal {
                code,
                message,
                tainted: was_tainted,
            }) => {
                if was_tainted {
                    // Scrub player-facing refusal when provisional state or RNG was touched
                    // so rolled-back branches cannot disclose provisional/RNG outcomes.
                    StepReport {
                        outcome: StepOutcome::Refused(scrubbed_player_refusal()),
                        diagnostic: Some(StepDiagnostic {
                            code,
                            detail: format!(
                                "refusal scrubbed after provisional/RNG mutation: {message}"
                            ),
                        }),
                    }
                } else {
                    StepReport {
                        outcome: StepOutcome::Refused(Refusal {
                            code: code.clone(),
                            message: message.clone(),
                        }),
                        diagnostic: Some(StepDiagnostic {
                            code,
                            detail: message,
                        }),
                    }
                }
            }
            Err(TxAbort::EngineRefusal {
                debug_code,
                debug_detail,
            }) => StepReport {
                outcome: StepOutcome::Refused(scrubbed_player_refusal()),
                diagnostic: Some(StepDiagnostic {
                    code: debug_code,
                    detail: debug_detail,
                }),
            },
            Err(TxAbort::BudgetExceeded(reason)) => StepReport {
                outcome: StepOutcome::BudgetExceeded {
                    message: "That action exceeded execution limits.".to_owned(),
                },
                diagnostic: Some(StepDiagnostic {
                    code: "budget_exceeded".to_owned(),
                    detail: reason,
                }),
            },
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
}

impl Session {
    #[allow(clippy::too_many_arguments)]
    fn run_transaction(
        &self,
        action: &ActionDef,
        bindings: &BTreeMap<String, String>,
        provisional: &mut Tx,
        narrative: &mut Vec<String>,
        media_cues: &mut Vec<MediaCue>,
        budget: &mut StepBudget,
        tainted: &mut bool,
    ) -> Result<(), TxAbort> {
        let mut matched_rule = None;
        for rule in &action.rules {
            let matches = match &rule.when {
                Some(pred) => {
                    let pview = WorldView {
                        world: &self.world,
                        state: &self.state,
                        tx: Some(&*provisional),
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
            return Err(TxAbort::EngineRefusal {
                debug_code: "no_matching_rule".to_owned(),
                debug_detail: format!("no rule matched action {:?}", action.id),
            });
        };

        self.apply_effects(
            &rule.effects,
            bindings,
            provisional,
            narrative,
            media_cues,
            budget,
            tainted,
        )?;

        // Evaluate becomes_true triggers in declared order, at most once each.
        let empty_bindings = BTreeMap::new();
        for trigger in &self.world.data.triggers {
            let cview = WorldView {
                world: &self.world,
                state: &self.state,
                tx: None,
                immutable_rels: &self.immutable_rels,
            };
            let was_true = eval_pred(&cview, &trigger.when, &empty_bindings, budget)?;
            if !was_true {
                let pview = WorldView {
                    world: &self.world,
                    state: &self.state,
                    tx: Some(&*provisional),
                    immutable_rels: &self.immutable_rels,
                };
                let now_true = eval_pred(&pview, &trigger.when, &empty_bindings, budget)?;
                if now_true {
                    self.apply_effects(
                        &trigger.effects,
                        &empty_bindings,
                        provisional,
                        narrative,
                        media_cues,
                        budget,
                        tainted,
                    )?;
                }
            }
        }

        // Evaluate prioritized endings after triggers settle.
        for ending in &self.world.data.endings {
            let pview = WorldView {
                world: &self.world,
                state: &self.state,
                tx: Some(&*provisional),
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

    #[allow(clippy::too_many_arguments)]
    fn apply_effects(
        &self,
        effects: &[Effect],
        root_bindings: &BTreeMap<String, String>,
        provisional: &mut Tx,
        narrative: &mut Vec<String>,
        media_cues: &mut Vec<MediaCue>,
        budget: &mut StepBudget,
        tainted: &mut bool,
    ) -> Result<(), TxAbort> {
        // Iterative executor (exp-1): effect containers (`call`, `first_match`, `choose_weighted`)
        // are frames on an explicit heap stack, so native stack use is independent of nesting.
        // Frames inherit their parent's lexical scope except `call`, which owns a fresh one.
        struct Frame<'e> {
            effects: &'e [Effect],
            idx: usize,
            scope: Option<usize>,
            owns_scope: bool,
        }
        let max_depth = self.world.limits.max_effect_depth;
        let mut scopes: Vec<BTreeMap<String, String>> = Vec::new();
        let mut stack: Vec<Frame<'_>> = vec![Frame {
            effects,
            idx: 0,
            scope: None,
            owns_scope: false,
        }];
        while let Some(top) = stack.last_mut() {
            if top.idx >= top.effects.len() {
                if top.owns_scope {
                    scopes.pop();
                }
                stack.pop();
                continue;
            }
            let effect: &Effect = &top.effects[top.idx];
            top.idx += 1;
            let cur_scope = top.scope;
            let bindings: &BTreeMap<String, String> = match cur_scope {
                None => root_bindings,
                Some(i) => &scopes[i],
            };
            budget.tick_effect().map_err(TxAbort::BudgetExceeded)?;
            match effect {
                Effect::Call { block, args } => {
                    let Some(bdef) = self.world.data.blocks.get(block) else {
                        return Err(TxAbort::EngineRefusal {
                            debug_code: "unknown_block".to_owned(),
                            debug_detail: format!("unknown block {block:?}"),
                        });
                    };
                    let mut new_scope = BTreeMap::new();
                    {
                        let pview = WorldView {
                            world: &self.world,
                            state: &self.state,
                            tx: Some(&*provisional),
                            immutable_rels: &self.immutable_rels,
                        };
                        // Sorted by parameter name; each argument is charged before it is resolved.
                        for (pname, aexpr) in args {
                            budget.tick_pred().map_err(TxAbort::BudgetExceeded)?;
                            let eid = pview.resolve_entity_required(aexpr, bindings)?;
                            let want = bdef.params.get(pname).map(String::as_str);
                            let have = self.world.data.entities.get(&eid).map(|e| e.kind.as_str());
                            if want.is_none() || want != have {
                                return Err(TxAbort::EngineRefusal {
                                    debug_code: "call_arg_kind_mismatch".to_owned(),
                                    debug_detail: format!(
                                        "block {block:?} argument {pname:?}: expected kind {want:?}, entity {eid:?} has {have:?}"
                                    ),
                                });
                            }
                            new_scope.insert(pname.clone(), eid);
                        }
                    }
                    if max_depth.is_some_and(|m| stack.len() > m) {
                        return Err(TxAbort::BudgetExceeded(format!(
                            "effect nesting depth budget ({max_depth:?}) exceeded"
                        )));
                    }
                    scopes.push(new_scope);
                    stack.push(Frame {
                        effects: &bdef.effects,
                        idx: 0,
                        scope: Some(scopes.len() - 1),
                        owns_scope: true,
                    });
                }
                Effect::FirstMatch { arms, otherwise } => {
                    let mut chosen: Option<&[Effect]> = None;
                    {
                        let pview = WorldView {
                            world: &self.world,
                            state: &self.state,
                            tx: Some(&*provisional),
                            immutable_rels: &self.immutable_rels,
                        };
                        for arm in arms {
                            if eval_pred(&pview, &arm.when, bindings, budget)? {
                                chosen = Some(&arm.effects);
                                break;
                            }
                        }
                    }
                    let chosen = chosen.or(if otherwise.is_empty() {
                        None
                    } else {
                        Some(otherwise.as_slice())
                    });
                    if let Some(effs) = chosen {
                        if max_depth.is_some_and(|m| stack.len() > m) {
                            return Err(TxAbort::BudgetExceeded(format!(
                                "effect nesting depth budget ({max_depth:?}) exceeded"
                            )));
                        }
                        stack.push(Frame {
                            effects: effs,
                            idx: 0,
                            scope: cur_scope,
                            owns_scope: false,
                        });
                    }
                }
                Effect::EmitSelect { index, texts } => {
                    budget.tick_pred().map_err(TxAbort::BudgetExceeded)?;
                    let pview = WorldView {
                        world: &self.world,
                        state: &self.state,
                        tx: Some(&*provisional),
                        immutable_rels: &self.immutable_rels,
                    };
                    let n = eval_expr(&pview, index, bindings, budget, 1)?;
                    let tpl = usize::try_from(n).ok().and_then(|i| texts.get(i));
                    let Some(tpl) = tpl else {
                        return Err(TxAbort::EngineRefusal {
                            debug_code: "select_index_out_of_range".to_owned(),
                            debug_detail: format!("select index {n} outside 0..{}", texts.len()),
                        });
                    };
                    let line = render_template(&pview, tpl, bindings, budget)?;
                    narrative.push(line);
                }
                Effect::SetProp {
                    entity,
                    prop,
                    value,
                } => {
                    let eid = {
                        let pview = WorldView {
                            world: &self.world,
                            state: &self.state,
                            tx: Some(&*provisional),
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
                    if let Err(reason) = pt.validate_value(value) {
                        return Err(TxAbort::EngineRefusal {
                            debug_code: "property_bound_violation".to_owned(),
                            debug_detail: format!("{eid}.{prop}: {reason}"),
                        });
                    }
                    *tainted = true;
                    provisional
                        .write_prop(&self.world, &eid, prop, value.clone())
                        .map_err(write_set_refusal)?;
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
                            state: &self.state,
                            tx: Some(&*provisional),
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
                                overflow_text,
                                underflow_text,
                                ..
                            },
                            Value::Int(i),
                        ) => Value::Int(apply_int_bounds(
                            i128::from(*i),
                            *min,
                            *max,
                            *overflow_policy,
                            *underflow_policy,
                            overflow_text.as_deref(),
                            underflow_text.as_deref(),
                            *tainted,
                            budget,
                        )?),
                        _ => {
                            if let Err(reason) = pt.validate_value(&src_val) {
                                return Err(TxAbort::EngineRefusal {
                                    debug_code: "property_bound_violation".to_owned(),
                                    debug_detail: format!("copy to {dst_id}.{to_prop}: {reason}"),
                                });
                            }
                            src_val
                        }
                    };
                    *tainted = true;
                    provisional
                        .write_prop(&self.world, &dst_id, to_prop, final_val)
                        .map_err(write_set_refusal)?;
                }
                Effect::AdjustInt {
                    entity,
                    prop,
                    delta,
                } => {
                    let (eid, cur) = {
                        let pview = WorldView {
                            world: &self.world,
                            state: &self.state,
                            tx: Some(&*provisional),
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
                        overflow_text,
                        underflow_text,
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
                        overflow_text.as_deref(),
                        underflow_text.as_deref(),
                        *tainted,
                        budget,
                    )?;
                    *tainted = true;
                    provisional
                        .write_prop(&self.world, &eid, prop, Value::Int(next))
                        .map_err(write_set_refusal)?;
                }
                Effect::AdjustIntByProp {
                    entity,
                    prop,
                    mode,
                    by_entity,
                    by_prop,
                } => {
                    let (eid, cur, rhs) = {
                        let pview = WorldView {
                            world: &self.world,
                            state: &self.state,
                            tx: Some(&*provisional),
                            immutable_rels: &self.immutable_rels,
                        };
                        let id = pview.resolve_entity_required(entity, bindings)?;
                        let v_cur = pview.read_prop(&id, prop)?;
                        let Some(i_cur) = v_cur.as_i64() else {
                            return Err(TxAbort::from(EvalError::IncompatiblePropertyReference {
                                entity: id.clone(),
                                kind: self.world.data.entities[&id].kind.clone(),
                                prop: prop.clone(),
                            }));
                        };
                        let bid = pview.resolve_entity_required(by_entity, bindings)?;
                        let v_rhs = pview.read_prop(&bid, by_prop)?;
                        let Some(i_rhs) = v_rhs.as_i64() else {
                            return Err(TxAbort::from(EvalError::IncompatiblePropertyReference {
                                entity: bid.clone(),
                                kind: self.world.data.entities[&bid].kind.clone(),
                                prop: by_prop.clone(),
                            }));
                        };
                        (id, i_cur, i_rhs)
                    };
                    let Some(PropType::Int {
                        min,
                        max,
                        overflow_policy,
                        underflow_policy,
                        overflow_text,
                        underflow_text,
                        ..
                    }) = self.world.prop_def(&eid, prop)
                    else {
                        return Err(TxAbort::from(EvalError::IncompatiblePropertyReference {
                            entity: eid.clone(),
                            kind: self.world.data.entities[&eid].kind.clone(),
                            prop: prop.clone(),
                        }));
                    };
                    let candidate = match mode {
                        ArithMode::Add => i128::from(cur) + i128::from(rhs),
                        ArithMode::Sub => i128::from(cur) - i128::from(rhs),
                    };
                    let next = apply_int_bounds(
                        candidate,
                        *min,
                        *max,
                        *overflow_policy,
                        *underflow_policy,
                        overflow_text.as_deref(),
                        underflow_text.as_deref(),
                        *tainted,
                        budget,
                    )?;
                    *tainted = true;
                    provisional
                        .write_prop(&self.world, &eid, prop, Value::Int(next))
                        .map_err(write_set_refusal)?;
                }
                Effect::SetRel { rel, from, to } => {
                    let (fid, tid) = {
                        let pview = WorldView {
                            world: &self.world,
                            state: &self.state,
                            tx: Some(&*provisional),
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
                        return Err(TxAbort::EngineRefusal {
                            debug_code: "relation_kind_mismatch".to_owned(),
                            debug_detail: format!(
                                "relation {rel:?} rejects ({fid}:{fkind}, {tid}:{tkind})"
                            ),
                        });
                    }
                    if let Err(msg) =
                        provisional.set_edge(&self.state.mutable_rels, rdef, &fid, &tid)
                    {
                        return Err(TxAbort::EngineRefusal {
                            debug_code: "cardinality_violation".to_owned(),
                            debug_detail: msg,
                        });
                    }
                    if provisional.total_edges(&self.state.mutable_rels)
                        > self.world.limits.max_mutable_edges
                    {
                        return Err(TxAbort::EngineRefusal {
                            debug_code: "mutable_edge_limit".to_owned(),
                            debug_detail: format!(
                                "mutable relation edges exceed max_mutable_edges ({})",
                                self.world.limits.max_mutable_edges
                            ),
                        });
                    }
                    *tainted = true;
                }
                Effect::ClearRel { rel, from, to } => {
                    let (fid, tid) = {
                        let pview = WorldView {
                            world: &self.world,
                            state: &self.state,
                            tx: Some(&*provisional),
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
                    let fkind = &self.world.data.entities[&fid].kind;
                    let tkind = tid.as_ref().map(|id| &self.world.data.entities[id].kind);
                    if !rdef.from_kinds.contains(fkind)
                        || tkind.is_some_and(|kind| !rdef.to_kinds.contains(kind))
                    {
                        let detail = match (tid.as_deref(), tkind) {
                            (Some(tid), Some(tkind)) => {
                                format!("relation {rel:?} rejects ({fid}:{fkind}, {tid}:{tkind})")
                            }
                            _ => format!("relation {rel:?} rejects from ({fid}:{fkind})"),
                        };
                        return Err(TxAbort::EngineRefusal {
                            debug_code: "relation_kind_mismatch".to_owned(),
                            debug_detail: detail,
                        });
                    }
                    provisional.clear_edge(&self.state.mutable_rels, rdef, &fid, tid.as_deref());
                    *tainted = true;
                }
                Effect::RollInt {
                    entity,
                    prop,
                    min,
                    max,
                } => {
                    let eid = {
                        let pview = WorldView {
                            world: &self.world,
                            state: &self.state,
                            tx: Some(&*provisional),
                            immutable_rels: &self.immutable_rels,
                        };
                        pview.resolve_entity_required(entity, bindings)?
                    };
                    let Some(PropType::Int {
                        min: pmin,
                        max: pmax,
                        overflow_policy,
                        underflow_policy,
                        overflow_text,
                        underflow_text,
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
                    let (next_rng, offset) =
                        match rng::randbelow_metered(provisional.rng_state, span, &mut || {
                            budget.tick_rng_sample()
                        }) {
                            Ok(pair) => pair,
                            Err(MeteredRngError::Budget(reason)) => {
                                return Err(TxAbort::BudgetExceeded(reason));
                            }
                            Err(MeteredRngError::Rng(e)) => {
                                return Err(TxAbort::EngineRefusal {
                                    debug_code: "invalid_rng_span".to_owned(),
                                    debug_detail: e.to_string(),
                                });
                            }
                        };
                    *tainted = true;
                    provisional.rng_state = next_rng;
                    let raw_val = i128::from(*min) + i128::from(offset);
                    let bounded = apply_int_bounds(
                        raw_val,
                        *pmin,
                        *pmax,
                        *overflow_policy,
                        *underflow_policy,
                        overflow_text.as_deref(),
                        underflow_text.as_deref(),
                        *tainted,
                        budget,
                    )?;
                    provisional
                        .write_prop(&self.world, &eid, prop, Value::Int(bounded))
                        .map_err(write_set_refusal)?;
                }
                Effect::ChooseWeighted { options } => {
                    let total: u128 = options.iter().map(|o| u128::from(o.weight)).sum();
                    let (next_rng, mut pick) =
                        match rng::randbelow_metered(provisional.rng_state, total, &mut || {
                            budget.tick_rng_sample()
                        }) {
                            Ok(pair) => pair,
                            Err(MeteredRngError::Budget(reason)) => {
                                return Err(TxAbort::BudgetExceeded(reason));
                            }
                            Err(MeteredRngError::Rng(e)) => {
                                return Err(TxAbort::EngineRefusal {
                                    debug_code: "invalid_rng_weights".to_owned(),
                                    debug_detail: e.to_string(),
                                });
                            }
                        };
                    *tainted = true;
                    provisional.rng_state = next_rng;
                    for opt in options {
                        let w = u64::from(opt.weight);
                        if pick < w {
                            if max_depth.is_some_and(|m| stack.len() > m) {
                                return Err(TxAbort::BudgetExceeded(format!(
                                    "effect nesting depth budget ({max_depth:?}) exceeded"
                                )));
                            }
                            stack.push(Frame {
                                effects: &opt.effects,
                                idx: 0,
                                scope: cur_scope,
                                owns_scope: false,
                            });
                            break;
                        }
                        pick -= w;
                    }
                }
                Effect::Emit { text } => {
                    let pview = WorldView {
                        world: &self.world,
                        state: &self.state,
                        tx: Some(&*provisional),
                        immutable_rels: &self.immutable_rels,
                    };
                    let line = render_text_spec(&pview, text, bindings, budget)?;
                    narrative.push(line);
                }
                Effect::EmitCue {
                    asset_id,
                    channel,
                    alt_text,
                } => {
                    budget.tick_media_cue().map_err(TxAbort::BudgetExceeded)?;
                    budget
                        .charge_bytes(asset_id.len() + channel.as_str().len())
                        .map_err(TxAbort::BudgetExceeded)?;
                    let pview = WorldView {
                        world: &self.world,
                        state: &self.state,
                        tx: Some(&*provisional),
                        immutable_rels: &self.immutable_rels,
                    };
                    let rendered = render_template(&pview, alt_text, bindings, budget)?;
                    if rendered.len() > MAX_CUE_ALT_TEXT_BYTES {
                        return Err(TxAbort::BudgetExceeded(format!(
                            "media cue alt_text byte limit ({MAX_CUE_ALT_TEXT_BYTES}) exceeded"
                        )));
                    }
                    if rendered.trim().is_empty() || rendered.bytes().any(|b| b < 0x20 || b == 0x7f)
                    {
                        return Err(TxAbort::EngineRefusal {
                            debug_code: "invalid_media_cue_alt_text".to_owned(),
                            debug_detail: format!(
                                "media cue {asset_id:?} rendered blank or control-character alt_text"
                            ),
                        });
                    }
                    let order = narrative.len() + media_cues.len();
                    media_cues.push(MediaCue {
                        order,
                        asset_id: asset_id.clone(),
                        channel: *channel,
                        alt_text: rendered,
                    });
                }
                Effect::Reject { code, text } => {
                    // Render refusal strictly against COMMITTED state so rolled-back provisional
                    // mutations can never be disclosed in refusal output.
                    let cview = WorldView {
                        world: &self.world,
                        state: &self.state,
                        tx: None,
                        immutable_rels: &self.immutable_rels,
                    };
                    let message = render_text_spec(&cview, text, bindings, budget)?;
                    return Err(TxAbort::AuthoredRefusal {
                        code: code.clone(),
                        message,
                        tainted: *tainted,
                    });
                }
            }
        }
        Ok(())
    }

    /// Pure, read-only, discovery-filtered player observation at committed step T.
    pub fn observe(&self) -> Result<Observation, ObserveError> {
        let mut budget = ObserveBudget::from_world(&self.world);
        budget.charge_bytes(self.world.data.world_id.len())?;
        if let Some(ref e) = self.state.ended {
            budget.charge_bytes(e.len())?;
        }
        let view = WorldView {
            world: &self.world,
            state: &self.state,
            tx: None,
            immutable_rels: &self.immutable_rels,
        };
        let empty = BTreeMap::new();

        let mut views = Vec::with_capacity(self.world.data.views.len());
        for vdef in &self.world.data.views {
            budget.charge_bytes(vdef.id.len() + vdef.title.len())?;
            let mut sections = Vec::with_capacity(vdef.sections.len());
            for sec in &vdef.sections {
                match sec {
                    ViewSectionDef::Text { title, text } => {
                        if let Some(t) = title {
                            budget.charge_bytes(t.len())?;
                        }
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
                        budget.charge_bytes(title.len())?;
                        let mut items = Vec::new();
                        let indexed =
                            entity_filter_shape(filter).and_then(|(rel, anchor, from)| {
                                self.indexed_candidates(
                                    &view,
                                    rel,
                                    anchor,
                                    from,
                                    entity_kind,
                                    &empty,
                                    &budget,
                                )
                            });
                        if let Some(ix) = indexed {
                            // Same candidates, same order, same charges as the scan below: each
                            // skipped candidate costs one predicate evaluation, charged in place.
                            self.charge_probe(&mut budget)?;
                            let mut next = 0usize;
                            for cand in ix.survivors {
                                let Cand::Hit(eid, rank) = cand else {
                                    self.charge_neighbour(&mut budget)?;
                                    continue;
                                };
                                self.charge_skipped(&mut budget, rank - next)?;
                                budget.tick_pred_n(1)?;
                                next = rank + 1;
                                let mut b = BTreeMap::new();
                                b.insert("self".to_owned(), eid.clone());
                                budget.charge_bytes(eid.len())?;
                                let lbl = render_template(&view, label, &b, &mut budget)?;
                                items.push(ObservedEntityItem {
                                    entity_id: eid.clone(),
                                    label: lbl,
                                });
                            }
                            self.charge_skipped(&mut budget, ix.total - next)?;
                        } else {
                            for (eid, edef) in &self.world.data.entities {
                                if &edef.kind != entity_kind {
                                    continue;
                                }
                                let mut b = BTreeMap::new();
                                b.insert("self".to_owned(), eid.clone());
                                if eval_pred(&view, filter, &b, &mut budget)? {
                                    budget.charge_bytes(eid.len())?;
                                    let lbl = render_template(&view, label, &b, &mut budget)?;
                                    items.push(ObservedEntityItem {
                                        entity_id: eid.clone(),
                                        label: lbl,
                                    });
                                }
                            }
                        }
                        sections.push(ObservedSection::EntityList {
                            title: title.clone(),
                            items,
                        });
                    }
                    ViewSectionDef::PropertyList { title, entries } => {
                        budget.charge_bytes(title.len())?;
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
        // Actions explicitly declaring `discover_when: false` can never advertise any
        // affordance; bypass candidate enumeration entirely while leaving explicit
        // experimentation via `Session::step()` unaffected.
        if matches!(action.discover_when, PredExpr::False) {
            return Ok(());
        }

        let no_ids: &[String] = &[];
        let param_list: Vec<(&String, &[String])> = action
            .param_eval_order
            .iter()
            .filter_map(|pname| {
                let kind = action.params.get(pname)?;
                let ids = self.index.kind_ids.get(kind).map_or(no_ids, Vec::as_slice);
                Some((pname, ids))
            })
            .collect();

        // Short-circuit immediately if any parameter kind has zero entities in the world.
        if param_list.iter().any(|(_, ids)| ids.is_empty()) {
            return Ok(());
        }

        let mut current = BTreeMap::new();
        let mut steps: usize = 0;
        self.enumerate_rec(
            view,
            action,
            &param_list,
            0,
            &mut current,
            &mut steps,
            budget,
            out,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn enumerate_rec(
        &self,
        view: &WorldView<'_>,
        action: &ActionDef,
        params: &[(&String, &[String])],
        idx: usize,
        current: &mut BTreeMap<String, String>,
        steps: &mut usize,
        budget: &mut ObserveBudget,
        out: &mut Vec<ObservedAffordance>,
    ) -> Result<(), ObserveError> {
        // Charge every recursion node (both intermediate branching and leaf tuples).
        *steps += 1;
        if *steps > budget.max_candidates_per_action {
            return Err(ObserveError::BudgetExceeded(format!(
                "candidate enumeration budget ({}) exceeded for action {:?}",
                budget.max_candidates_per_action, action.id
            )));
        }

        if idx == params.len() {
            if eval_pred(view, &action.allow_when, current, budget)?
                && eval_pred(view, &action.discover_when, current, budget)?
            {
                if out.len() >= budget.max_affordances_total {
                    return Err(ObserveError::BudgetExceeded(format!(
                        "total affordance budget ({}) exceeded",
                        budget.max_affordances_total
                    )));
                }
                let binding_bytes: usize = current.iter().map(|(k, v)| k.len() + v.len()).sum();
                budget.charge_bytes(action.id.len() + action.category.len() + binding_bytes)?;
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
        let scope = action.param_scopes.get(*pname);
        // Index-backed path for a single immutable-relation scope. Equivalent to the scan below.
        if let Some(sc) = scope {
            let (rel, anchor, cand_is_from) = match sc {
                crate::model::ParamScope::RelTo { rel, target } => (Some(rel), Some(target), true),
                crate::model::ParamScope::RelFrom { rel, source } => {
                    (Some(rel), Some(source), false)
                }
                _ => (None, None, false),
            };
            if let (Some(rel), Some(anchor), Some(kind)) = (rel, anchor, action.params.get(*pname))
                && let Some(ix) =
                    self.indexed_candidates(view, rel, anchor, cand_is_from, kind, current, budget)
            {
                self.charge_probe(budget)?;
                let mut next = 0usize;
                for cand in ix.survivors {
                    let Cand::Hit(eid, rank) = cand else {
                        self.charge_neighbour(budget)?;
                        continue;
                    };
                    self.charge_skipped(budget, rank - next)?;
                    budget.tick_pred_n(1)?;
                    next = rank + 1;
                    current.insert((*pname).clone(), eid.clone());
                    self.enumerate_rec(view, action, params, idx + 1, current, steps, budget, out)?;
                }
                self.charge_skipped(budget, ix.total - next)?;
                current.remove(*pname);
                return Ok(());
            }
        }
        for eid in candidates.iter() {
            if let Some(sc) = scope
                && !eval_param_scope(view, sc, eid, current, budget)?
            {
                continue;
            }
            current.insert((*pname).clone(), (*eid).clone());
            self.enumerate_rec(view, action, params, idx + 1, current, steps, budget, out)?;
        }
        current.remove(*pname);
        Ok(())
    }

    /// Candidates of `kind` related to `anchor` through an immutable relation, found through the
    /// index. `None` means "use the scan" (mutable or unindexed relation, depth limit below 1, or
    /// no entities of that kind). Survivors are ascending by id with their rank in the kind list.
    #[allow(clippy::too_many_arguments)]
    fn indexed_candidates<'s>(
        &'s self,
        view: &WorldView<'_>,
        rel: &str,
        anchor: &crate::model::EntityRefExpr,
        candidate_is_from: bool,
        kind: &str,
        bindings: &BTreeMap<String, String>,
        budget: &ObserveBudget,
    ) -> Option<Indexed<'s>> {
        if budget.max_predicate_depth < 1 {
            return None;
        }
        let rdef = self.world.data.relations.get(rel)?;
        if rdef.mutable {
            return None;
        }
        let ids = self.index.kind_ids.get(kind)?;
        let Some(anchor_id) = view.resolve_entity_opt(anchor, bindings) else {
            // Unresolvable anchor: every candidate evaluates to false (one tick each).
            return Some(Indexed {
                total: ids.len(),
                survivors: Box::new(std::iter::empty()),
            });
        };
        // A hub whose degree exceeds the number of candidates is never cheaper to walk than the
        // scan, and the default mode bills the scan's cost: the surplus neighbours of other kinds
        // would be unmetered work. Probe at most |kind| + 1 neighbours (bounded by the scan size)
        // and use the scan when the hub is larger. Hits are unique, so degree <= |kind| bounds the
        // walk by the work the scan is already billed for.
        let bound = ids.len();
        let degree_ok = self
            .index
            .neighbours(&self.immutable_rels, rdef, &anchor_id, candidate_is_from)?
            .take(bound.saturating_add(1))
            .count()
            <= bound;
        if !degree_ok {
            return None;
        }
        let nb =
            self.index
                .neighbours(&self.immutable_rels, rdef, &anchor_id, candidate_is_from)?;
        let survivors = nb.map(move |n| match ids.binary_search(n) {
            Ok(i) => Cand::Hit(&ids[i], i),
            Err(_) => Cand::Miss,
        });
        Some(Indexed {
            total: ids.len(),
            survivors: Box::new(survivors),
        })
    }

    /// Default: the budget is charged exactly as the scan would charge it. In the experimental
    /// work-based mode skipped candidates are free and the index probe costs one evaluation.
    fn charge_skipped(&self, budget: &mut ObserveBudget, n: usize) -> Result<(), ObserveError> {
        if self.index.work_based_charge {
            Ok(())
        } else {
            budget.tick_pred_n(n)
        }
    }

    /// Work-based mode only: a neighbour that is not a candidate (a miss) costs one evaluation so a
    /// hub with many neighbours of another kind is not free. A hit is billed once, by the
    /// evaluation tick it already pays. The default mode charges the scan's cost.
    fn charge_neighbour(&self, budget: &mut ObserveBudget) -> Result<(), ObserveError> {
        if self.index.work_based_charge {
            budget.tick_pred_n(1)
        } else {
            Ok(())
        }
    }

    fn charge_probe(&self, budget: &mut ObserveBudget) -> Result<(), ObserveError> {
        if self.index.work_based_charge {
            budget.tick_pred_n(1)
        } else {
            Ok(())
        }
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
            props: self.state.effective_props(&self.world),
            mutable_rels: self.state.mutable_rels.export_sorted(),
            immutable_rels: self.immutable_rels.export_sorted(),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_int_bounds(
    candidate: i128,
    min: Option<i64>,
    max: Option<i64>,
    overflow_policy: BoundPolicy,
    underflow_policy: BoundPolicy,
    overflow_text: Option<&str>,
    underflow_text: Option<&str>,
    tainted: bool,
    budget: &mut StepBudget,
) -> Result<i64, TxAbort> {
    let lo = i128::from(min.unwrap_or(i64::MIN));
    let hi = i128::from(max.unwrap_or(i64::MAX));
    if candidate > hi {
        return match overflow_policy {
            BoundPolicy::Clamp => Ok(hi as i64),
            BoundPolicy::Reject => match (tainted, overflow_text) {
                (false, Some(msg)) => {
                    budget
                        .charge_bytes(msg.len())
                        .map_err(TxAbort::BudgetExceeded)?;
                    Err(TxAbort::AuthoredRefusal {
                        code: "int_overflow".to_owned(),
                        message: msg.to_owned(),
                        tainted: false,
                    })
                }
                _ => Err(TxAbort::EngineRefusal {
                    debug_code: "int_overflow".to_owned(),
                    debug_detail: format!("candidate {candidate} exceeds upper bound {hi}"),
                }),
            },
        };
    }
    if candidate < lo {
        return match underflow_policy {
            BoundPolicy::Clamp => Ok(lo as i64),
            BoundPolicy::Reject => match (tainted, underflow_text) {
                (false, Some(msg)) => {
                    budget
                        .charge_bytes(msg.len())
                        .map_err(TxAbort::BudgetExceeded)?;
                    Err(TxAbort::AuthoredRefusal {
                        code: "int_underflow".to_owned(),
                        message: msg.to_owned(),
                        tainted: false,
                    })
                }
                _ => Err(TxAbort::EngineRefusal {
                    debug_code: "int_underflow".to_owned(),
                    debug_detail: format!("candidate {candidate} below lower bound {lo}"),
                }),
            },
        };
    }
    Ok(candidate as i64)
}

/// Experiment-only counters (feature `athenaeum-instrument`).
#[cfg(feature = "athenaeum-instrument")]
pub mod instrument {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    pub static CLONE_NS: AtomicU64 = AtomicU64::new(0);
    pub static DROP_NS: AtomicU64 = AtomicU64::new(0);
    pub fn add(c: &AtomicU64, d: std::time::Duration) {
        c.fetch_add(d.as_nanos() as u64, Relaxed);
    }
    /// Returns and resets `(clone_ns, drop_old_state_ns)`.
    pub fn take() -> (u64, u64) {
        (CLONE_NS.swap(0, Relaxed), DROP_NS.swap(0, Relaxed))
    }
}

/// Bounded integer expression evaluator (exp-1). Depth is checked then one predicate evaluation
/// is charged per node, left to right. Arithmetic is checked `i64`; nothing is narrowed.
fn eval_expr(
    view: &WorldView<'_>,
    expr: &Expr,
    bindings: &BTreeMap<String, String>,
    budget: &mut StepBudget,
    depth: usize,
) -> Result<i64, TxAbort> {
    if depth > budget.max_predicate_depth {
        return Err(TxAbort::BudgetExceeded(format!(
            "expression depth budget ({}) exceeded",
            budget.max_predicate_depth
        )));
    }
    budget.tick_pred().map_err(TxAbort::BudgetExceeded)?;
    match expr {
        Expr::Int(n) => Ok(*n),
        Expr::Prop { entity, prop } => {
            let eid = view.resolve_entity_required(entity, bindings)?;
            match view.read_prop(&eid, prop)? {
                Value::Int(n) => Ok(*n),
                _ => Err(TxAbort::EngineRefusal {
                    debug_code: "expr_type_mismatch".to_owned(),
                    debug_detail: format!("property {prop:?} of {eid:?} is not an int"),
                }),
            }
        }
        Expr::Sub(a, b) => {
            let x = eval_expr(view, a, bindings, budget, depth + 1)?;
            let y = eval_expr(view, b, bindings, budget, depth + 1)?;
            x.checked_sub(y).ok_or_else(|| TxAbort::EngineRefusal {
                debug_code: "expr_overflow".to_owned(),
                debug_detail: format!("{x} - {y} overflows i64"),
            })
        }
        Expr::Rem(a, b) => {
            let x = eval_expr(view, a, bindings, budget, depth + 1)?;
            let y = eval_expr(view, b, bindings, budget, depth + 1)?;
            if y <= 0 {
                return Err(TxAbort::EngineRefusal {
                    debug_code: "expr_rem_divisor".to_owned(),
                    debug_detail: format!("rem divisor {y} must be positive"),
                });
            }
            x.checked_rem_euclid(y)
                .ok_or_else(|| TxAbort::EngineRefusal {
                    debug_code: "expr_overflow".to_owned(),
                    debug_detail: format!("{x} rem {y} overflows i64"),
                })
        }
    }
}

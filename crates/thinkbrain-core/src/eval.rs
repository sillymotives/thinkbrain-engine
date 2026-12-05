//! Shared pure predicate evaluator, 1-hop relation resolver, and bounded plain-text renderer.

use crate::model::{
    CmpOp, CompiledWorld, DirectEntityRef, EntityRefExpr, ParamScope, PredExpr, RelDef,
    RelOccupancyAnchor, Template, TemplatePart, TextSpec, Value,
};
use crate::state::{ObserveBudget, ObserveError, RelStore, StepBudget, Tx, WorldState};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EvalError {
    BudgetExceeded(String),
    AbsentRelationTarget {
        rel: String,
        entity: String,
    },
    IncompatiblePropertyReference {
        entity: String,
        kind: String,
        prop: String,
    },
}

impl From<EvalError> for ObserveError {
    fn from(err: EvalError) -> Self {
        match err {
            EvalError::BudgetExceeded(m) => Self::BudgetExceeded(m),
            EvalError::AbsentRelationTarget { rel, entity } => {
                Self::AbsentRelationTarget { rel, entity }
            }
            EvalError::IncompatiblePropertyReference { entity, kind, prop } => {
                Self::IncompatiblePropertyReference { entity, kind, prop }
            }
        }
    }
}

pub(crate) trait EvalBudget {
    fn tick_pred(&mut self) -> Result<(), EvalError>;
    fn max_pred_depth(&self) -> usize;
    fn charge_bytes(&mut self, bytes: usize) -> Result<(), EvalError>;
}

impl EvalBudget for StepBudget {
    fn tick_pred(&mut self) -> Result<(), EvalError> {
        StepBudget::tick_pred(self).map_err(EvalError::BudgetExceeded)
    }

    fn max_pred_depth(&self) -> usize {
        self.max_predicate_depth
    }

    fn charge_bytes(&mut self, bytes: usize) -> Result<(), EvalError> {
        StepBudget::charge_bytes(self, bytes).map_err(EvalError::BudgetExceeded)
    }
}

impl EvalBudget for ObserveBudget {
    fn tick_pred(&mut self) -> Result<(), EvalError> {
        ObserveBudget::tick_pred(self).map_err(|e| match e {
            ObserveError::BudgetExceeded(m) => EvalError::BudgetExceeded(m),
            _ => EvalError::BudgetExceeded("observation budget exceeded".to_owned()),
        })
    }

    fn max_pred_depth(&self) -> usize {
        self.max_predicate_depth
    }

    fn charge_bytes(&mut self, bytes: usize) -> Result<(), EvalError> {
        ObserveBudget::charge_bytes(self, bytes).map_err(|e| match e {
            ObserveError::BudgetExceeded(m) => EvalError::BudgetExceeded(m),
            _ => EvalError::BudgetExceeded("observation byte budget exceeded".to_owned()),
        })
    }
}

pub(crate) struct WorldView<'a> {
    pub(crate) world: &'a CompiledWorld,
    pub(crate) state: &'a WorldState,
    /// Present while evaluating against provisional (in-transaction) state.
    pub(crate) tx: Option<&'a Tx>,
    pub(crate) immutable_rels: &'a RelStore,
}

impl<'a> WorldView<'a> {
    /// Mutable-relation store to read for `def`: the transaction's copy if it touched it.
    fn mutable_store(&self, def: &RelDef) -> &RelStore {
        match self.tx {
            Some(tx) if tx.rels.edges.contains_key(&def.name) => &tx.rels,
            _ => &self.state.mutable_rels,
        }
    }

    pub(crate) fn rel_has(&self, def: &RelDef, from: &str, to: &str) -> bool {
        if def.mutable {
            self.mutable_store(def).has(def, from, to)
        } else {
            self.immutable_rels.has(def, from, to)
        }
    }

    pub(crate) fn rel_has_any_from(&self, def: &RelDef, from: &str) -> bool {
        if def.mutable {
            self.mutable_store(def).has_any_from(def, from)
        } else {
            self.immutable_rels.has_any_from(def, from)
        }
    }

    pub(crate) fn rel_has_any_to(&self, def: &RelDef, to: &str) -> bool {
        if def.mutable {
            self.mutable_store(def).has_any_to(def, to)
        } else {
            self.immutable_rels.has_any_to(def, to)
        }
    }

    pub(crate) fn rel_single_target(&self, def: &RelDef, from: &str) -> Option<&str> {
        if def.mutable {
            self.mutable_store(def).single_target(def, from)
        } else {
            self.immutable_rels.single_target(def, from)
        }
    }

    /// Resolve a depth-0 or 1-hop entity reference.
    /// Returns `Ok(None)` if a 1-hop `rel_target` has no outgoing edge in current state.
    pub(crate) fn resolve_entity_opt(
        &self,
        expr: &EntityRefExpr,
        bindings: &BTreeMap<String, String>,
    ) -> Option<String> {
        match expr {
            EntityRefExpr::Literal(id) => Some(id.clone()),
            EntityRefExpr::Param(p) => bindings.get(p).cloned(),
            EntityRefExpr::RelTarget { rel, of } => {
                let base = match of.as_ref() {
                    DirectEntityRef::Literal(id) => id.as_str(),
                    DirectEntityRef::Param(p) => bindings.get(p)?.as_str(),
                };
                let rdef = self.world.data.relations.get(rel)?;
                self.rel_single_target(rdef, base).map(str::to_owned)
            }
        }
    }

    /// Resolve an entity reference strictly, failing closed with `AbsentRelationTarget` if absent.
    pub(crate) fn resolve_entity_required(
        &self,
        expr: &EntityRefExpr,
        bindings: &BTreeMap<String, String>,
    ) -> Result<String, EvalError> {
        match expr {
            EntityRefExpr::Literal(id) => Ok(id.clone()),
            EntityRefExpr::Param(p) => {
                bindings
                    .get(p)
                    .cloned()
                    .ok_or_else(|| EvalError::AbsentRelationTarget {
                        rel: "<param>".to_owned(),
                        entity: p.clone(),
                    })
            }
            EntityRefExpr::RelTarget { rel, of } => {
                let base = match of.as_ref() {
                    DirectEntityRef::Literal(id) => id.clone(),
                    DirectEntityRef::Param(p) => {
                        bindings.get(p).cloned().unwrap_or_else(|| format!("${p}"))
                    }
                };
                let Some(rdef) = self.world.data.relations.get(rel) else {
                    return Err(EvalError::AbsentRelationTarget {
                        rel: rel.clone(),
                        entity: base,
                    });
                };
                self.rel_single_target(rdef, &base)
                    .map(str::to_owned)
                    .ok_or_else(|| EvalError::AbsentRelationTarget {
                        rel: rel.clone(),
                        entity: base,
                    })
            }
        }
    }

    /// Read a property strictly; fails closed if resolved entity's actual kind lacks `prop`.
    pub(crate) fn read_prop<'b>(
        &'b self,
        entity_id: &str,
        prop: &str,
    ) -> Result<&'b Value, EvalError> {
        let kind = self
            .world
            .data
            .entities
            .get(entity_id)
            .map(|e| e.kind.as_str())
            .unwrap_or("<unknown>");
        self.tx
            .and_then(|tx| tx.props.get(entity_id).and_then(|m| m.get(prop)))
            .or_else(|| self.state.prop(self.world, entity_id, prop))
            .ok_or_else(|| EvalError::IncompatiblePropertyReference {
                entity: entity_id.to_owned(),
                kind: kind.to_owned(),
                prop: prop.to_owned(),
            })
    }
}

/// Evaluate a pure predicate expression under a shared evaluation and depth budget.
pub(crate) fn eval_pred(
    view: &WorldView<'_>,
    pred: &PredExpr,
    bindings: &BTreeMap<String, String>,
    budget: &mut dyn EvalBudget,
) -> Result<bool, EvalError> {
    eval_pred_depth(view, pred, bindings, budget, 1)
}

fn eval_pred_depth(
    view: &WorldView<'_>,
    pred: &PredExpr,
    bindings: &BTreeMap<String, String>,
    budget: &mut dyn EvalBudget,
    depth: usize,
) -> Result<bool, EvalError> {
    if depth > budget.max_pred_depth() {
        return Err(EvalError::BudgetExceeded(format!(
            "predicate evaluation depth ({}) exceeded",
            budget.max_pred_depth()
        )));
    }
    budget.tick_pred()?;
    match pred {
        PredExpr::True => Ok(true),
        PredExpr::False => Ok(false),
        PredExpr::And(items) => {
            for item in items {
                if !eval_pred_depth(view, item, bindings, budget, depth + 1)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        PredExpr::Or(items) => {
            for item in items {
                if eval_pred_depth(view, item, bindings, budget, depth + 1)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        PredExpr::Not(inner) => Ok(!eval_pred_depth(view, inner, bindings, budget, depth + 1)?),
        PredExpr::EntityNeq { a, b } => {
            let (Some(ea), Some(eb)) = (
                view.resolve_entity_opt(a, bindings),
                view.resolve_entity_opt(b, bindings),
            ) else {
                return Ok(false);
            };
            Ok(ea != eb)
        }
        PredExpr::EntityLt { a, b } => {
            let (Some(ea), Some(eb)) = (
                view.resolve_entity_opt(a, bindings),
                view.resolve_entity_opt(b, bindings),
            ) else {
                return Ok(false);
            };
            Ok(ea < eb)
        }
        PredExpr::PropEq {
            entity,
            prop,
            value,
        } => {
            let Some(eid) = view.resolve_entity_opt(entity, bindings) else {
                return Ok(false);
            };
            let actual = view.read_prop(&eid, prop)?;
            Ok(actual == value)
        }
        PredExpr::PropCmp {
            entity,
            prop,
            op,
            value,
        } => {
            let Some(eid) = view.resolve_entity_opt(entity, bindings) else {
                return Ok(false);
            };
            let actual = view.read_prop(&eid, prop)?;
            let Some(i) = actual.as_i64() else {
                let kind = view.world.data.entities[&eid].kind.clone();
                return Err(EvalError::IncompatiblePropertyReference {
                    entity: eid,
                    kind,
                    prop: prop.clone(),
                });
            };
            Ok(match op {
                CmpOp::Lt => i < *value,
                CmpOp::Lte => i <= *value,
                CmpOp::Gt => i > *value,
                CmpOp::Gte => i >= *value,
            })
        }
        PredExpr::PropEqProp {
            a_entity,
            a_prop,
            b_entity,
            b_prop,
        } => {
            let (Some(ea), Some(eb)) = (
                view.resolve_entity_opt(a_entity, bindings),
                view.resolve_entity_opt(b_entity, bindings),
            ) else {
                return Ok(false);
            };
            let va = view.read_prop(&ea, a_prop)?;
            let vb = view.read_prop(&eb, b_prop)?;
            Ok(va == vb)
        }
        PredExpr::PropCmpProp {
            a_entity,
            a_prop,
            op,
            b_entity,
            b_prop,
        } => {
            let (Some(ea), Some(eb)) = (
                view.resolve_entity_opt(a_entity, bindings),
                view.resolve_entity_opt(b_entity, bindings),
            ) else {
                return Ok(false);
            };
            let va = view.read_prop(&ea, a_prop)?;
            let Some(ia) = va.as_i64() else {
                let kind = view.world.data.entities[&ea].kind.clone();
                return Err(EvalError::IncompatiblePropertyReference {
                    entity: ea,
                    kind,
                    prop: a_prop.clone(),
                });
            };
            let vb = view.read_prop(&eb, b_prop)?;
            let Some(ib) = vb.as_i64() else {
                let kind = view.world.data.entities[&eb].kind.clone();
                return Err(EvalError::IncompatiblePropertyReference {
                    entity: eb,
                    kind,
                    prop: b_prop.clone(),
                });
            };
            Ok(match op {
                CmpOp::Lt => ia < ib,
                CmpOp::Lte => ia <= ib,
                CmpOp::Gt => ia > ib,
                CmpOp::Gte => ia >= ib,
            })
        }
        PredExpr::RelHas { rel, from, to } => {
            let (Some(ef), Some(et)) = (
                view.resolve_entity_opt(from, bindings),
                view.resolve_entity_opt(to, bindings),
            ) else {
                return Ok(false);
            };
            let Some(rdef) = view.world.data.relations.get(rel) else {
                return Ok(false);
            };
            Ok(view.rel_has(rdef, &ef, &et))
        }
        PredExpr::RelHasAny { rel, anchor } => {
            let Some(rdef) = view.world.data.relations.get(rel) else {
                return Ok(false);
            };
            match anchor {
                RelOccupancyAnchor::From(expr) => {
                    let Some(ef) = view.resolve_entity_opt(expr, bindings) else {
                        return Ok(false);
                    };
                    Ok(view.rel_has_any_from(rdef, &ef))
                }
                RelOccupancyAnchor::To(expr) => {
                    let Some(et) = view.resolve_entity_opt(expr, bindings) else {
                        return Ok(false);
                    };
                    Ok(view.rel_has_any_to(rdef, &et))
                }
            }
        }
        PredExpr::SameRelTarget { rel_a, a, rel_b, b } => {
            let (Some(ea), Some(eb)) = (
                view.resolve_entity_opt(a, bindings),
                view.resolve_entity_opt(b, bindings),
            ) else {
                return Ok(false);
            };
            let (Some(ra), Some(rb)) = (
                view.world.data.relations.get(rel_a),
                view.world.data.relations.get(rel_b),
            ) else {
                return Ok(false);
            };
            let (Some(ta), Some(tb)) = (
                view.rel_single_target(ra, &ea),
                view.rel_single_target(rb, &eb),
            ) else {
                return Ok(false);
            };
            Ok(ta == tb)
        }
        PredExpr::CallPred { name, args } => {
            let Some(def) = view.world.data.predicates.get(name) else {
                return Ok(false);
            };
            let mut callee_bindings = BTreeMap::new();
            for (k, expr) in args {
                let Some(eid) = view.resolve_entity_opt(expr, bindings) else {
                    return Ok(false);
                };
                // Enforce runtime kind check when `expr` is a multi-kind 1-hop rel_target
                if let Some(expected_kind) = def.params.get(k)
                    && view
                        .world
                        .data
                        .entities
                        .get(&eid)
                        .is_none_or(|e| &e.kind != expected_kind)
                {
                    return Ok(false);
                }
                callee_bindings.insert(k.clone(), eid);
            }
            eval_pred_depth(view, &def.expr, &callee_bindings, budget, depth + 1)
        }
    }
}

/// Evaluate a declarative parameter candidate scope for `candidate_id` under `budget`.
///
/// Used exclusively during `Session::observe()` candidate enumeration; never restricts
/// `Session::step()` eligibility so unadvertised experimentation remains intact.
pub(crate) fn eval_param_scope(
    view: &WorldView<'_>,
    scope: &ParamScope,
    candidate_id: &str,
    bindings: &BTreeMap<String, String>,
    budget: &mut dyn EvalBudget,
) -> Result<bool, EvalError> {
    eval_param_scope_depth(view, scope, candidate_id, bindings, budget, 1)
}

fn eval_param_scope_depth(
    view: &WorldView<'_>,
    scope: &ParamScope,
    candidate_id: &str,
    bindings: &BTreeMap<String, String>,
    budget: &mut dyn EvalBudget,
    depth: usize,
) -> Result<bool, EvalError> {
    if depth > budget.max_pred_depth() {
        return Err(EvalError::BudgetExceeded(format!(
            "parameter scope evaluation depth ({}) exceeded",
            budget.max_pred_depth()
        )));
    }
    budget.tick_pred()?;
    match scope {
        ParamScope::RelTo { rel, target } => {
            let Some(et) = view.resolve_entity_opt(target, bindings) else {
                return Ok(false);
            };
            let Some(rdef) = view.world.data.relations.get(rel) else {
                return Ok(false);
            };
            Ok(view.rel_has(rdef, candidate_id, &et))
        }
        ParamScope::RelFrom { rel, source } => {
            let Some(es) = view.resolve_entity_opt(source, bindings) else {
                return Ok(false);
            };
            let Some(rdef) = view.world.data.relations.get(rel) else {
                return Ok(false);
            };
            Ok(view.rel_has(rdef, &es, candidate_id))
        }
        ParamScope::PropEq { prop, value } => {
            let actual = view.read_prop(candidate_id, prop)?;
            Ok(actual == value)
        }
        ParamScope::And(items) => {
            for item in items {
                if !eval_param_scope_depth(view, item, candidate_id, bindings, budget, depth + 1)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
    }
}

/// Render a compiled plain-text template against `view`, strictly charging bytes to `budget`.
pub(crate) fn render_template(
    view: &WorldView<'_>,
    template: &Template,
    bindings: &BTreeMap<String, String>,
    budget: &mut dyn EvalBudget,
) -> Result<String, EvalError> {
    let mut out = String::new();
    for part in &template.parts {
        match part {
            TemplatePart::Literal(s) => {
                budget.charge_bytes(s.len())?;
                out.push_str(s);
            }
            TemplatePart::Slot { entity, prop } => {
                let eid = view.resolve_entity_required(entity, bindings)?;
                let val = view.read_prop(&eid, prop)?;
                let rendered = val.display_text();
                budget.charge_bytes(rendered.len())?;
                out.push_str(&rendered);
            }
        }
    }
    Ok(out)
}

/// Render conditional text variants + fallback using the shared pure predicate evaluator.
pub(crate) fn render_text_spec(
    view: &WorldView<'_>,
    spec: &TextSpec,
    bindings: &BTreeMap<String, String>,
    budget: &mut dyn EvalBudget,
) -> Result<String, EvalError> {
    for variant in &spec.variants {
        if eval_pred(view, &variant.when, bindings, budget)? {
            return render_template(view, &variant.template, bindings, budget);
        }
    }
    render_template(view, &spec.fallback, bindings, budget)
}

//! Expression, predicate, template, and effect parsing + static type checking.

use crate::compiler::is_lower_ident;
use crate::json_strict::JsonVal;
use crate::model::{
    ArithMode, CmpOp, CompileDiagnostic, DiagnosticCode, DirectEntityRef, Effect, EntityDef,
    EntityRefExpr, Expr, FirstMatchArm, KindDef, MAX_CUE_ALT_TEXT_BYTES, MediaChannel, ParamScope,
    PredExpr, PropType, RelDef, RelOccupancyAnchor, Template, TemplatePart, TextSpec, TextVariant,
    Value, WeightedOption,
};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) struct CompileCtx<'a> {
    pub(crate) kinds: &'a BTreeMap<String, KindDef>,
    pub(crate) relations: &'a BTreeMap<String, RelDef>,
    pub(crate) entities: &'a BTreeMap<String, EntityDef>,
    pub(crate) pred_sigs: &'a BTreeMap<String, BTreeMap<String, String>>,
    /// exp-1: signatures of named effect blocks (empty for exp-0 worlds).
    pub(crate) block_sigs: &'a BTreeMap<String, BTreeMap<String, String>>,
    /// True when compiling a `thinkbrain-core-exp-1` world (enables `call`, `first_match`, `select`).
    pub(crate) exp1: bool,
    /// Nesting bound for integer expressions (the profile's `max_predicate_depth`).
    pub(crate) max_expr_depth: usize,
    pub(crate) diagnostics: Vec<CompileDiagnostic>,
}

impl<'a> CompileCtx<'a> {
    pub(crate) fn err(
        &mut self,
        code: DiagnosticCode,
        path: impl Into<String>,
        msg: impl Into<String>,
    ) {
        self.diagnostics.push(CompileDiagnostic {
            code,
            path: path.into(),
            message: msg.into(),
        });
    }

    pub(crate) fn check_allowed_keys(
        &mut self,
        obj: &BTreeMap<String, JsonVal>,
        allowed: &[&str],
        path: &str,
    ) -> bool {
        let mut ok = true;
        for key in obj.keys() {
            if !allowed.contains(&key.as_str()) {
                self.err(
                    DiagnosticCode::InvalidSchema,
                    format!("{path}.{key}"),
                    format!("unknown key {key:?}"),
                );
                ok = false;
            }
        }
        ok
    }

    pub(crate) fn req_field<'b>(
        &mut self,
        obj: &'b BTreeMap<String, JsonVal>,
        key: &str,
        path: &str,
    ) -> Option<&'b JsonVal> {
        match obj.get(key) {
            Some(v) => Some(v),
            None => {
                self.err(
                    DiagnosticCode::InvalidSchema,
                    format!("{path}.{key}"),
                    format!("missing required key {key:?}"),
                );
                None
            }
        }
    }

    /// Possible entity kinds an `EntityRefExpr` may resolve to at runtime.
    pub(crate) fn possible_kinds(
        &self,
        expr: &EntityRefExpr,
        params: &BTreeMap<String, String>,
    ) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        match expr {
            EntityRefExpr::Literal(id) => {
                if let Some(e) = self.entities.get(id) {
                    out.insert(e.kind.clone());
                }
            }
            EntityRefExpr::Param(p) => {
                if let Some(k) = params.get(p) {
                    out.insert(k.clone());
                }
            }
            EntityRefExpr::RelTarget { rel, .. } => {
                if let Some(r) = self.relations.get(rel) {
                    for k in &r.to_kinds {
                        out.insert(k.clone());
                    }
                }
            }
        }
        out
    }

    /// Validate that `prop` exists with consistent type on `expr`.
    pub(crate) fn check_prop_ref(
        &mut self,
        expr: &EntityRefExpr,
        prop: &str,
        params: &BTreeMap<String, String>,
        path: &str,
    ) -> Option<PropType> {
        let kinds = self.possible_kinds(expr, params);
        if kinds.is_empty() {
            return None;
        }
        let mut found: Option<PropType> = None;
        let is_exact = !matches!(expr, EntityRefExpr::RelTarget { .. });
        for kname in &kinds {
            let Some(kdef) = self.kinds.get(kname) else {
                continue;
            };
            match kdef.properties.get(prop) {
                Some(pt) => {
                    if let Some(prev) = found.as_mut() {
                        if !prev.compatible_for_copy(pt) {
                            self.err(
                                DiagnosticCode::TypeMismatch,
                                path,
                                format!(
                                    "property {prop:?} has conflicting types across possible target kinds"
                                ),
                            );
                            return None;
                        }
                        prev.narrow_bounds(pt);
                    } else {
                        found = Some(pt.clone());
                    }
                }
                None if is_exact => {
                    self.err(
                        DiagnosticCode::UnknownReference,
                        path,
                        format!("kind {kname:?} has no property {prop:?}"),
                    );
                    return None;
                }
                None => {}
            }
        }
        if found.is_none() {
            self.err(
                DiagnosticCode::UnknownReference,
                path,
                format!("none of possible target kinds {kinds:?} declare property {prop:?}"),
            );
        }
        found
    }

    pub(crate) fn parse_direct_ref_str(
        &mut self,
        raw: &str,
        params: &BTreeMap<String, String>,
        path: &str,
    ) -> Option<DirectEntityRef> {
        if let Some(pname) = raw.strip_prefix('$') {
            if params.contains_key(pname) {
                Some(DirectEntityRef::Param(pname.to_owned()))
            } else {
                self.err(
                    DiagnosticCode::UnknownReference,
                    path,
                    format!("unknown parameter {raw:?}"),
                );
                None
            }
        } else if self.entities.contains_key(raw) {
            Some(DirectEntityRef::Literal(raw.to_owned()))
        } else {
            self.err(
                DiagnosticCode::UnknownReference,
                path,
                format!("unknown entity {raw:?}"),
            );
            None
        }
    }

    pub(crate) fn parse_entity_ref(
        &mut self,
        val: &JsonVal,
        params: &BTreeMap<String, String>,
        path: &str,
    ) -> Option<EntityRefExpr> {
        if let Some(s) = val.as_str() {
            let d = self.parse_direct_ref_str(s, params, path)?;
            return Some(match d {
                DirectEntityRef::Literal(id) => EntityRefExpr::Literal(id),
                DirectEntityRef::Param(p) => EntityRefExpr::Param(p),
            });
        }
        let Some(obj) = val.as_obj() else {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "entity reference must be an entity/param string or 1-hop rel_target object",
            );
            return None;
        };
        for k in obj.keys() {
            if k != "rel_target" && k != "of" {
                self.err(
                    DiagnosticCode::InvalidSchema,
                    path,
                    format!("unknown key {k:?} in rel_target object"),
                );
                return None;
            }
        }
        let Some(rel_name) = obj.get("rel_target").and_then(JsonVal::as_str) else {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "rel_target must be a relation name string",
            );
            return None;
        };
        let Some(of_str) = obj.get("of").and_then(JsonVal::as_str) else {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "rel_target.of must be a direct entity or $param string (multi-hop chaining is forbidden)",
            );
            return None;
        };
        self.validate_rel_target(rel_name, of_str, params, path)
    }

    pub(crate) fn validate_rel_target(
        &mut self,
        rel_name: &str,
        of_str: &str,
        params: &BTreeMap<String, String>,
        path: &str,
    ) -> Option<EntityRefExpr> {
        let Some(rdef) = self.relations.get(rel_name) else {
            self.err(
                DiagnosticCode::UnknownReference,
                path,
                format!("unknown relation {rel_name:?} in rel_target"),
            );
            return None;
        };
        if !matches!(
            rdef.cardinality,
            crate::model::Cardinality::OneToOne | crate::model::Cardinality::ManyToOne
        ) {
            self.err(
                DiagnosticCode::TypeMismatch,
                path,
                format!("rel_target requires one_to_one or many_to_one relation, got {rel_name:?}"),
            );
            return None;
        }
        let direct = self.parse_direct_ref_str(of_str, params, path)?;
        let of_kind = match &direct {
            DirectEntityRef::Literal(id) => self.entities[id].kind.as_str(),
            DirectEntityRef::Param(p) => params[p].as_str(),
        };
        if !rdef.from_kinds.contains(of_kind) {
            self.err(
                DiagnosticCode::TypeMismatch,
                path,
                format!(
                    "entity {of_str:?} of kind {of_kind:?} is not in from_kinds of relation {rel_name:?}"
                ),
            );
            return None;
        }
        Some(EntityRefExpr::RelTarget {
            rel: rel_name.to_owned(),
            of: Box::new(direct),
        })
    }

    pub(crate) fn parse_value_for_prop(
        &mut self,
        raw: &JsonVal,
        pt: &PropType,
        path: &str,
    ) -> Option<Value> {
        let val = match (pt, raw) {
            (PropType::Bool { .. }, JsonVal::Bool(b)) => Value::Bool(*b),
            (PropType::Int { .. }, _) if raw.as_author_i64().is_some() => {
                Value::Int(raw.as_author_i64()?)
            }
            (PropType::Enum { .. } | PropType::Text { .. }, JsonVal::Str(s)) => {
                Value::Text(s.clone())
            }
            _ => {
                self.err(
                    DiagnosticCode::TypeMismatch,
                    path,
                    format!(
                        "value does not match expected property type {}",
                        pt.type_tag()
                    ),
                );
                return None;
            }
        };
        if let Err(msg) = pt.validate_value(&val) {
            self.err(DiagnosticCode::OutOfBounds, path, msg);
            return None;
        }
        Some(val)
    }

    pub(crate) fn parse_pred(
        &mut self,
        raw: &JsonVal,
        params: &BTreeMap<String, String>,
        path: &str,
        called_preds: &mut BTreeSet<String>,
    ) -> Option<PredExpr> {
        let Some(obj) = raw.as_obj() else {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "predicate must be an object",
            );
            return None;
        };
        let Some(op) = obj.get("op").and_then(JsonVal::as_str) else {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "predicate requires string 'op'",
            );
            return None;
        };
        match op {
            "true" => {
                if !self.check_allowed_keys(obj, &["op"], path) {
                    return None;
                }
                Some(PredExpr::True)
            }
            "false" => {
                if !self.check_allowed_keys(obj, &["op"], path) {
                    return None;
                }
                Some(PredExpr::False)
            }
            "and" | "or" => {
                if !self.check_allowed_keys(obj, &["op", "items"], path) {
                    return None;
                }
                let Some(arr) = obj.get("items").and_then(JsonVal::as_arr) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        format!("{op} requires array 'items'"),
                    );
                    return None;
                };
                if arr.is_empty() {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        format!("{op}.items cannot be empty"),
                    );
                    return None;
                }
                let mut items = Vec::with_capacity(arr.len());
                for (i, item) in arr.iter().enumerate() {
                    let sub =
                        self.parse_pred(item, params, &format!("{path}.items[{i}]"), called_preds)?;
                    items.push(sub);
                }
                Some(if op == "and" {
                    PredExpr::And(items)
                } else {
                    PredExpr::Or(items)
                })
            }
            "not" => {
                if !self.check_allowed_keys(obj, &["op", "item"], path) {
                    return None;
                }
                let Some(inner) = obj.get("item") else {
                    self.err(DiagnosticCode::InvalidSchema, path, "not requires 'item'");
                    return None;
                };
                let sub = self.parse_pred(inner, params, &format!("{path}.item"), called_preds)?;
                Some(PredExpr::Not(Box::new(sub)))
            }
            "entity_neq" | "entity_lt" => {
                if !self.check_allowed_keys(obj, &["op", "a", "b"], path) {
                    return None;
                }
                let raw_a = self.req_field(obj, "a", path)?;
                let raw_b = self.req_field(obj, "b", path)?;
                let a = self.parse_entity_ref(raw_a, params, &format!("{path}.a"))?;
                let b = self.parse_entity_ref(raw_b, params, &format!("{path}.b"))?;
                Some(if op == "entity_neq" {
                    PredExpr::EntityNeq { a, b }
                } else {
                    PredExpr::EntityLt { a, b }
                })
            }
            "prop_eq" => {
                if !self.check_allowed_keys(obj, &["op", "entity", "prop", "value"], path) {
                    return None;
                }
                let raw_e = self.req_field(obj, "entity", path)?;
                let entity = self.parse_entity_ref(raw_e, params, &format!("{path}.entity"))?;
                let Some(prop) = obj.get("prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "prop_eq requires string 'prop'",
                    );
                    return None;
                };
                let pt = self.check_prop_ref(&entity, prop, params, path)?;
                let Some(raw_v) = obj.get("value") else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "prop_eq requires 'value'",
                    );
                    return None;
                };
                let value = self.parse_value_for_prop(raw_v, &pt, &format!("{path}.value"))?;
                Some(PredExpr::PropEq {
                    entity,
                    prop: prop.to_owned(),
                    value,
                })
            }
            "prop_cmp" => {
                if !self.check_allowed_keys(obj, &["op", "entity", "prop", "cmp", "value"], path) {
                    return None;
                }
                let raw_e = self.req_field(obj, "entity", path)?;
                let entity = self.parse_entity_ref(raw_e, params, &format!("{path}.entity"))?;
                let Some(prop) = obj.get("prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "prop_cmp requires string 'prop'",
                    );
                    return None;
                };
                let pt = self.check_prop_ref(&entity, prop, params, path)?;
                if !matches!(pt, PropType::Int { .. }) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        path,
                        format!("prop_cmp requires int property, got {}", pt.type_tag()),
                    );
                    return None;
                }
                let cmp = match obj.get("cmp").and_then(JsonVal::as_str) {
                    Some("lt") => CmpOp::Lt,
                    Some("lte") => CmpOp::Lte,
                    Some("gt") => CmpOp::Gt,
                    Some("gte") => CmpOp::Gte,
                    _ => {
                        self.err(
                            DiagnosticCode::InvalidSchema,
                            path,
                            "prop_cmp.cmp must be one of lt, lte, gt, gte",
                        );
                        return None;
                    }
                };
                let Some(value) = obj.get("value").and_then(JsonVal::as_author_i64) else {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        path,
                        "prop_cmp.value must be strict int or canonical DecimalI64 string",
                    );
                    return None;
                };
                Some(PredExpr::PropCmp {
                    entity,
                    prop: prop.to_owned(),
                    op: cmp,
                    value,
                })
            }
            "prop_eq_prop" => {
                if !self.check_allowed_keys(
                    obj,
                    &["op", "a_entity", "a_prop", "b_entity", "b_prop"],
                    path,
                ) {
                    return None;
                }
                let raw_ae = self.req_field(obj, "a_entity", path)?;
                let a_entity =
                    self.parse_entity_ref(raw_ae, params, &format!("{path}.a_entity"))?;
                let Some(a_prop) = obj.get("a_prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "prop_eq_prop requires string 'a_prop'",
                    );
                    return None;
                };
                let raw_be = self.req_field(obj, "b_entity", path)?;
                let b_entity =
                    self.parse_entity_ref(raw_be, params, &format!("{path}.b_entity"))?;
                let Some(b_prop) = obj.get("b_prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "prop_eq_prop requires string 'b_prop'",
                    );
                    return None;
                };
                let pt_a =
                    self.check_prop_ref(&a_entity, a_prop, params, &format!("{path}.a_prop"))?;
                let pt_b =
                    self.check_prop_ref(&b_entity, b_prop, params, &format!("{path}.b_prop"))?;
                if !pt_a.compatible_for_copy(&pt_b) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        path,
                        format!(
                            "prop_eq_prop cannot compare incompatible types {} and {}",
                            pt_a.type_tag(),
                            pt_b.type_tag()
                        ),
                    );
                    return None;
                }
                Some(PredExpr::PropEqProp {
                    a_entity,
                    a_prop: a_prop.to_owned(),
                    b_entity,
                    b_prop: b_prop.to_owned(),
                })
            }
            "prop_cmp_prop" => {
                if !self.check_allowed_keys(
                    obj,
                    &["op", "a_entity", "a_prop", "cmp", "b_entity", "b_prop"],
                    path,
                ) {
                    return None;
                }
                let raw_ae = self.req_field(obj, "a_entity", path)?;
                let a_entity =
                    self.parse_entity_ref(raw_ae, params, &format!("{path}.a_entity"))?;
                let Some(a_prop) = obj.get("a_prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "prop_cmp_prop requires string 'a_prop'",
                    );
                    return None;
                };
                let raw_be = self.req_field(obj, "b_entity", path)?;
                let b_entity =
                    self.parse_entity_ref(raw_be, params, &format!("{path}.b_entity"))?;
                let Some(b_prop) = obj.get("b_prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "prop_cmp_prop requires string 'b_prop'",
                    );
                    return None;
                };
                let cmp = match obj.get("cmp").and_then(JsonVal::as_str) {
                    Some("lt") => CmpOp::Lt,
                    Some("lte") => CmpOp::Lte,
                    Some("gt") => CmpOp::Gt,
                    Some("gte") => CmpOp::Gte,
                    _ => {
                        self.err(
                            DiagnosticCode::InvalidSchema,
                            path,
                            "prop_cmp_prop.cmp must be one of lt, lte, gt, gte",
                        );
                        return None;
                    }
                };
                let pt_a =
                    self.check_prop_ref(&a_entity, a_prop, params, &format!("{path}.a_prop"))?;
                let pt_b =
                    self.check_prop_ref(&b_entity, b_prop, params, &format!("{path}.b_prop"))?;
                if !matches!(pt_a, PropType::Int { .. }) || !matches!(pt_b, PropType::Int { .. }) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        path,
                        format!(
                            "prop_cmp_prop requires int properties, got {} and {}",
                            pt_a.type_tag(),
                            pt_b.type_tag()
                        ),
                    );
                    return None;
                }
                Some(PredExpr::PropCmpProp {
                    a_entity,
                    a_prop: a_prop.to_owned(),
                    op: cmp,
                    b_entity,
                    b_prop: b_prop.to_owned(),
                })
            }
            "rel_has" => {
                if !self.check_allowed_keys(obj, &["op", "rel", "from", "to"], path) {
                    return None;
                }
                let Some(rel) = obj.get("rel").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "rel_has requires string 'rel'",
                    );
                    return None;
                };
                let Some(rdef) = self.relations.get(rel) else {
                    self.err(
                        DiagnosticCode::UnknownReference,
                        path,
                        format!("unknown relation {rel:?}"),
                    );
                    return None;
                };
                let raw_f = self.req_field(obj, "from", path)?;
                let raw_t = self.req_field(obj, "to", path)?;
                let from = self.parse_entity_ref(raw_f, params, &format!("{path}.from"))?;
                let to = self.parse_entity_ref(raw_t, params, &format!("{path}.to"))?;
                let fk = self.possible_kinds(&from, params);
                let tk = self.possible_kinds(&to, params);
                if fk.is_disjoint(&rdef.from_kinds) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        format!("{path}.from"),
                        format!("from kinds {fk:?} incompatible with relation {rel:?}"),
                    );
                    return None;
                }
                if tk.is_disjoint(&rdef.to_kinds) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        format!("{path}.to"),
                        format!("to kinds {tk:?} incompatible with relation {rel:?}"),
                    );
                    return None;
                }
                Some(PredExpr::RelHas {
                    rel: rel.to_owned(),
                    from,
                    to,
                })
            }
            "rel_has_any" => {
                if !self.check_allowed_keys(obj, &["op", "rel", "from", "to"], path) {
                    return None;
                }
                let Some(rel) = obj.get("rel").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "rel_has_any requires string 'rel'",
                    );
                    return None;
                };
                let Some(rdef) = self.relations.get(rel) else {
                    self.err(
                        DiagnosticCode::UnknownReference,
                        path,
                        format!("unknown relation {rel:?}"),
                    );
                    return None;
                };
                match (obj.get("from"), obj.get("to")) {
                    (Some(raw_f), None) => {
                        let from = self.parse_entity_ref(raw_f, params, &format!("{path}.from"))?;
                        let fk = self.possible_kinds(&from, params);
                        if fk.is_disjoint(&rdef.from_kinds) {
                            self.err(
                                DiagnosticCode::TypeMismatch,
                                format!("{path}.from"),
                                format!("from kinds {fk:?} incompatible with relation {rel:?}"),
                            );
                            return None;
                        }
                        Some(PredExpr::RelHasAny {
                            rel: rel.to_owned(),
                            anchor: RelOccupancyAnchor::From(from),
                        })
                    }
                    (None, Some(raw_t)) => {
                        let to = self.parse_entity_ref(raw_t, params, &format!("{path}.to"))?;
                        let tk = self.possible_kinds(&to, params);
                        if tk.is_disjoint(&rdef.to_kinds) {
                            self.err(
                                DiagnosticCode::TypeMismatch,
                                format!("{path}.to"),
                                format!("to kinds {tk:?} incompatible with relation {rel:?}"),
                            );
                            return None;
                        }
                        Some(PredExpr::RelHasAny {
                            rel: rel.to_owned(),
                            anchor: RelOccupancyAnchor::To(to),
                        })
                    }
                    (Some(_), Some(_)) => {
                        self.err(
                            DiagnosticCode::InvalidSchema,
                            path,
                            "rel_has_any accepts exactly one of 'from' or 'to' (use rel_has for both)",
                        );
                        None
                    }
                    (None, None) => {
                        self.err(
                            DiagnosticCode::InvalidSchema,
                            path,
                            "rel_has_any requires either 'from' or 'to'",
                        );
                        None
                    }
                }
            }
            "same_rel_target" => {
                if !self.check_allowed_keys(obj, &["op", "rel_a", "a", "rel_b", "b"], path) {
                    return None;
                }
                let Some(rel_a) = obj.get("rel_a").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "same_rel_target requires 'rel_a'",
                    );
                    return None;
                };
                let Some(rel_b) = obj.get("rel_b").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "same_rel_target requires 'rel_b'",
                    );
                    return None;
                };
                for rname in [rel_a, rel_b] {
                    let Some(rdef) = self.relations.get(rname) else {
                        self.err(
                            DiagnosticCode::UnknownReference,
                            path,
                            format!("unknown relation {rname:?}"),
                        );
                        return None;
                    };
                    if !matches!(
                        rdef.cardinality,
                        crate::model::Cardinality::OneToOne | crate::model::Cardinality::ManyToOne
                    ) {
                        self.err(
                            DiagnosticCode::TypeMismatch,
                            path,
                            format!(
                                "same_rel_target requires single-target relation, got {rname:?}"
                            ),
                        );
                        return None;
                    }
                }
                let raw_a = self.req_field(obj, "a", path)?;
                let raw_b = self.req_field(obj, "b", path)?;
                let a = self.parse_entity_ref(raw_a, params, &format!("{path}.a"))?;
                let b = self.parse_entity_ref(raw_b, params, &format!("{path}.b"))?;
                let ka = self.possible_kinds(&a, params);
                let kb = self.possible_kinds(&b, params);
                if ka.is_disjoint(&self.relations[rel_a].from_kinds) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        format!("{path}.a"),
                        "incompatible from kind for rel_a",
                    );
                    return None;
                }
                if kb.is_disjoint(&self.relations[rel_b].from_kinds) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        format!("{path}.b"),
                        "incompatible from kind for rel_b",
                    );
                    return None;
                }
                Some(PredExpr::SameRelTarget {
                    rel_a: rel_a.to_owned(),
                    a,
                    rel_b: rel_b.to_owned(),
                    b,
                })
            }
            "call_pred" => {
                if !self.check_allowed_keys(obj, &["op", "name", "args"], path) {
                    return None;
                }
                let Some(name) = obj.get("name").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "call_pred requires string 'name'",
                    );
                    return None;
                };
                let Some(sig) = self.pred_sigs.get(name).cloned() else {
                    self.err(
                        DiagnosticCode::UnknownReference,
                        path,
                        format!("unknown predicate {name:?}"),
                    );
                    return None;
                };
                called_preds.insert(name.to_owned());
                let raw_args = match obj.get("args") {
                    Some(v) => match v.as_obj() {
                        Some(m) => m.clone(),
                        None => {
                            self.err(
                                DiagnosticCode::InvalidSchema,
                                format!("{path}.args"),
                                "args must be an object",
                            );
                            return None;
                        }
                    },
                    None => BTreeMap::new(),
                };
                if raw_args.len() != sig.len() {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        path,
                        format!(
                            "predicate {name:?} expects {} arg(s), got {}",
                            sig.len(),
                            raw_args.len()
                        ),
                    );
                    return None;
                }
                let mut args = BTreeMap::new();
                for (pname, expected_kind) in &sig {
                    let Some(rv) = raw_args.get(pname) else {
                        self.err(
                            DiagnosticCode::TypeMismatch,
                            path,
                            format!("missing argument {pname:?} for predicate {name:?}"),
                        );
                        return None;
                    };
                    let expr =
                        self.parse_entity_ref(rv, params, &format!("{path}.args.{pname}"))?;
                    let pk = self.possible_kinds(&expr, params);
                    if !pk.contains(expected_kind) {
                        self.err(
                            DiagnosticCode::TypeMismatch,
                            format!("{path}.args.{pname}"),
                            format!(
                                "argument {pname:?} expected kind {expected_kind:?}, got {pk:?}"
                            ),
                        );
                        return None;
                    }
                    args.insert(pname.clone(), expr);
                }
                Some(PredExpr::CallPred {
                    name: name.to_owned(),
                    args,
                })
            }
            other => {
                self.err(
                    DiagnosticCode::InvalidSchema,
                    path,
                    format!("unknown predicate op {other:?}"),
                );
                None
            }
        }
    }

    pub(crate) fn parse_template(
        &mut self,
        raw: &str,
        params: &BTreeMap<String, String>,
        path: &str,
    ) -> Option<Template> {
        let mut parts = Vec::new();
        let mut lit = String::new();
        let mut chars = raw.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '{' => {
                    if chars.peek() == Some(&'{') {
                        chars.next();
                        lit.push('{');
                        continue;
                    }
                    if !lit.is_empty() {
                        parts.push(TemplatePart::Literal(std::mem::take(&mut lit)));
                    }
                    let mut slot = String::new();
                    let mut closed = false;
                    for sc in chars.by_ref() {
                        if sc == '}' {
                            closed = true;
                            break;
                        }
                        if sc == '{' {
                            self.err(
                                DiagnosticCode::InvalidTemplate,
                                path,
                                "nested '{' in template slot",
                            );
                            return None;
                        }
                        slot.push(sc);
                    }
                    if !closed || slot.is_empty() {
                        self.err(
                            DiagnosticCode::InvalidTemplate,
                            path,
                            "unclosed or empty template slot",
                        );
                        return None;
                    }
                    let (entity_expr, prop) = self.parse_slot(&slot, params, path)?;
                    parts.push(TemplatePart::Slot {
                        entity: entity_expr,
                        prop,
                    });
                }
                '}' => {
                    if chars.peek() == Some(&'}') {
                        chars.next();
                        lit.push('}');
                    } else {
                        self.err(
                            DiagnosticCode::InvalidTemplate,
                            path,
                            "unmatched '}' in template",
                        );
                        return None;
                    }
                }
                _ => lit.push(c),
            }
        }
        if !lit.is_empty() {
            parts.push(TemplatePart::Literal(lit));
        }
        Some(Template { parts })
    }

    fn parse_slot(
        &mut self,
        slot: &str,
        params: &BTreeMap<String, String>,
        path: &str,
    ) -> Option<(EntityRefExpr, String)> {
        let trimmed = slot.trim();
        let Some((lhs, prop)) = trimmed.rsplit_once('.') else {
            self.err(
                DiagnosticCode::InvalidTemplate,
                path,
                format!("template slot {{{trimmed}}} must have form entity.prop, $param.prop, or rel_target(rel, of).prop"),
            );
            return None;
        };
        if prop.is_empty() || prop.contains('.') || prop.contains('(') || prop.contains(')') {
            self.err(
                DiagnosticCode::InvalidTemplate,
                path,
                format!("invalid property name {prop:?} in slot"),
            );
            return None;
        }
        let entity_expr = if let Some(rest) = lhs.strip_prefix("rel_target(") {
            let Some(inner) = rest.strip_suffix(')') else {
                self.err(
                    DiagnosticCode::InvalidTemplate,
                    path,
                    format!("malformed rel_target slot {{{trimmed}}}"),
                );
                return None;
            };
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
                self.err(
                    DiagnosticCode::InvalidTemplate,
                    path,
                    "rel_target slot expects rel_target(rel, entity_or_param)",
                );
                return None;
            }
            self.validate_rel_target(parts[0], parts[1], params, path)?
        } else {
            if lhs.contains('.') {
                self.err(
                    DiagnosticCode::InvalidTemplate,
                    path,
                    "chained property slots are forbidden",
                );
                return None;
            }
            let d = self.parse_direct_ref_str(lhs, params, path)?;
            match d {
                DirectEntityRef::Literal(id) => EntityRefExpr::Literal(id),
                DirectEntityRef::Param(p) => EntityRefExpr::Param(p),
            }
        };
        self.check_prop_ref(&entity_expr, prop, params, path)?;
        Some((entity_expr, prop.to_owned()))
    }

    pub(crate) fn parse_text_spec(
        &mut self,
        obj: &BTreeMap<String, JsonVal>,
        params: &BTreeMap<String, String>,
        path: &str,
        called_preds: &mut BTreeSet<String>,
    ) -> Option<TextSpec> {
        let has_text = obj.contains_key("text");
        let has_variants = obj.contains_key("variants");
        let has_fallback = obj.contains_key("fallback");
        if has_text && (has_variants || has_fallback) {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "conflicting text representation: cannot combine 'text' with 'variants' or 'fallback'",
            );
            return None;
        }
        if let Some(raw_text) = obj.get("text") {
            let Some(simple) = raw_text.as_str() else {
                self.err(
                    DiagnosticCode::TypeMismatch,
                    format!("{path}.text"),
                    "'text' must be a string",
                );
                return None;
            };
            let tmpl = self.parse_template(simple, params, &format!("{path}.text"))?;
            return Some(TextSpec {
                variants: Vec::new(),
                fallback: tmpl,
            });
        }
        let mut variants = Vec::new();
        if let Some(varr) = obj.get("variants") {
            let Some(arr) = varr.as_arr() else {
                self.err(
                    DiagnosticCode::InvalidSchema,
                    format!("{path}.variants"),
                    "variants must be an array",
                );
                return None;
            };
            for (i, item) in arr.iter().enumerate() {
                let vpath = format!("{path}.variants[{i}]");
                let Some(vobj) = item.as_obj() else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        &vpath,
                        "variant must be an object",
                    );
                    return None;
                };
                if !self.check_allowed_keys(vobj, &["when", "text"], &vpath) {
                    return None;
                }
                let Some(wraw) = vobj.get("when") else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        &vpath,
                        "variant requires 'when'",
                    );
                    return None;
                };
                let when = self.parse_pred(wraw, params, &format!("{vpath}.when"), called_preds)?;
                let Some(tstr) = vobj.get("text").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        &vpath,
                        "variant requires string 'text'",
                    );
                    return None;
                };
                let template = self.parse_template(tstr, params, &format!("{vpath}.text"))?;
                variants.push(TextVariant { when, template });
            }
        }
        let Some(fb) = obj.get("fallback").and_then(JsonVal::as_str) else {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "text spec requires string 'text' or string 'fallback'",
            );
            return None;
        };
        let fallback = self.parse_template(fb, params, &format!("{path}.fallback"))?;
        Some(TextSpec { variants, fallback })
    }

    pub(crate) fn parse_effects(
        &mut self,
        raw: &JsonVal,
        params: &BTreeMap<String, String>,
        path: &str,
        called_preds: &mut BTreeSet<String>,
    ) -> Option<Vec<Effect>> {
        let Some(arr) = raw.as_arr() else {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "effects must be an array",
            );
            return None;
        };
        let mut out = Vec::with_capacity(arr.len());
        for (i, item) in arr.iter().enumerate() {
            let epath = format!("{path}[{i}]");
            let eff = self.parse_effect(item, params, &epath, called_preds)?;
            out.push(eff);
        }
        Some(out)
    }

    fn parse_effect(
        &mut self,
        raw: &JsonVal,
        params: &BTreeMap<String, String>,
        path: &str,
        called_preds: &mut BTreeSet<String>,
    ) -> Option<Effect> {
        let Some(obj) = raw.as_obj() else {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "effect must be an object",
            );
            return None;
        };
        let Some(op) = obj.get("op").and_then(JsonVal::as_str) else {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "effect requires string 'op'",
            );
            return None;
        };
        match op {
            "set_prop" => {
                if !self.check_allowed_keys(obj, &["op", "entity", "prop", "value"], path) {
                    return None;
                }
                let raw_e = self.req_field(obj, "entity", path)?;
                let entity = self.parse_entity_ref(raw_e, params, &format!("{path}.entity"))?;
                let Some(prop) = obj.get("prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "set_prop requires string 'prop'",
                    );
                    return None;
                };
                let pt = self.check_prop_ref(&entity, prop, params, path)?;
                let raw_v = self.req_field(obj, "value", path)?;
                let value = self.parse_value_for_prop(raw_v, &pt, &format!("{path}.value"))?;
                Some(Effect::SetProp {
                    entity,
                    prop: prop.to_owned(),
                    value,
                })
            }
            "copy_prop" => {
                if !self.check_allowed_keys(
                    obj,
                    &["op", "from_entity", "from_prop", "to_entity", "to_prop"],
                    path,
                ) {
                    return None;
                }
                let raw_fe = self.req_field(obj, "from_entity", path)?;
                let from_entity =
                    self.parse_entity_ref(raw_fe, params, &format!("{path}.from_entity"))?;
                let Some(from_prop) = obj.get("from_prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "copy_prop requires 'from_prop'",
                    );
                    return None;
                };
                let raw_te = self.req_field(obj, "to_entity", path)?;
                let to_entity =
                    self.parse_entity_ref(raw_te, params, &format!("{path}.to_entity"))?;
                let Some(to_prop) = obj.get("to_prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "copy_prop requires 'to_prop'",
                    );
                    return None;
                };
                let pt_from = self.check_prop_ref(
                    &from_entity,
                    from_prop,
                    params,
                    &format!("{path}.from_prop"),
                )?;
                let pt_to =
                    self.check_prop_ref(&to_entity, to_prop, params, &format!("{path}.to_prop"))?;
                if !pt_from.compatible_for_copy(&pt_to) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        path,
                        format!(
                            "copy_prop incompatible types {} -> {}",
                            pt_from.type_tag(),
                            pt_to.type_tag()
                        ),
                    );
                    return None;
                }
                Some(Effect::CopyProp {
                    from_entity,
                    from_prop: from_prop.to_owned(),
                    to_entity,
                    to_prop: to_prop.to_owned(),
                })
            }
            "adjust_int" => {
                if !self.check_allowed_keys(obj, &["op", "entity", "prop", "delta"], path) {
                    return None;
                }
                let raw_e = self.req_field(obj, "entity", path)?;
                let entity = self.parse_entity_ref(raw_e, params, &format!("{path}.entity"))?;
                let Some(prop) = obj.get("prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "adjust_int requires 'prop'",
                    );
                    return None;
                };
                let pt = self.check_prop_ref(&entity, prop, params, path)?;
                if !matches!(pt, PropType::Int { .. }) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        path,
                        "adjust_int requires int property",
                    );
                    return None;
                }
                let Some(delta) = obj.get("delta").and_then(JsonVal::as_author_i64) else {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        path,
                        "adjust_int.delta must be strict int or canonical DecimalI64 string",
                    );
                    return None;
                };
                Some(Effect::AdjustInt {
                    entity,
                    prop: prop.to_owned(),
                    delta,
                })
            }
            "adjust_int_by_prop" => {
                if !self.check_allowed_keys(
                    obj,
                    &["op", "entity", "prop", "mode", "by_entity", "by_prop"],
                    path,
                ) {
                    return None;
                }
                let raw_e = self.req_field(obj, "entity", path)?;
                let entity = self.parse_entity_ref(raw_e, params, &format!("{path}.entity"))?;
                let Some(prop) = obj.get("prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "adjust_int_by_prop requires string 'prop'",
                    );
                    return None;
                };
                let mode = match obj.get("mode").and_then(JsonVal::as_str) {
                    Some("add") => ArithMode::Add,
                    Some("sub") => ArithMode::Sub,
                    _ => {
                        self.err(
                            DiagnosticCode::InvalidSchema,
                            format!("{path}.mode"),
                            "adjust_int_by_prop.mode must be \"add\" or \"sub\"",
                        );
                        return None;
                    }
                };
                let raw_be = self.req_field(obj, "by_entity", path)?;
                let by_entity =
                    self.parse_entity_ref(raw_be, params, &format!("{path}.by_entity"))?;
                let Some(by_prop) = obj.get("by_prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "adjust_int_by_prop requires string 'by_prop'",
                    );
                    return None;
                };
                let pt_dst = self.check_prop_ref(&entity, prop, params, &format!("{path}.prop"))?;
                let pt_by =
                    self.check_prop_ref(&by_entity, by_prop, params, &format!("{path}.by_prop"))?;
                if !matches!(pt_dst, PropType::Int { .. }) || !matches!(pt_by, PropType::Int { .. })
                {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        path,
                        format!(
                            "adjust_int_by_prop requires int properties, got {} and {}",
                            pt_dst.type_tag(),
                            pt_by.type_tag()
                        ),
                    );
                    return None;
                }
                Some(Effect::AdjustIntByProp {
                    entity,
                    prop: prop.to_owned(),
                    mode,
                    by_entity,
                    by_prop: by_prop.to_owned(),
                })
            }
            "set_rel" => {
                if !self.check_allowed_keys(obj, &["op", "rel", "from", "to"], path) {
                    return None;
                }
                let Some(rel) = obj.get("rel").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "set_rel requires 'rel'",
                    );
                    return None;
                };
                let Some(rdef) = self.relations.get(rel) else {
                    self.err(
                        DiagnosticCode::UnknownReference,
                        path,
                        format!("unknown relation {rel:?}"),
                    );
                    return None;
                };
                if !rdef.mutable {
                    self.err(
                        DiagnosticCode::ImmutableMutation,
                        path,
                        format!("cannot mutate immutable relation {rel:?}"),
                    );
                    return None;
                }
                let raw_f = self.req_field(obj, "from", path)?;
                let raw_t = self.req_field(obj, "to", path)?;
                let from = self.parse_entity_ref(raw_f, params, &format!("{path}.from"))?;
                let to = self.parse_entity_ref(raw_t, params, &format!("{path}.to"))?;
                let fk = self.possible_kinds(&from, params);
                let tk = self.possible_kinds(&to, params);
                if fk.is_disjoint(&rdef.from_kinds) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        format!("{path}.from"),
                        "from kind not permitted by relation",
                    );
                    return None;
                }
                if tk.is_disjoint(&rdef.to_kinds) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        format!("{path}.to"),
                        "to kind not permitted by relation",
                    );
                    return None;
                }
                Some(Effect::SetRel {
                    rel: rel.to_owned(),
                    from,
                    to,
                })
            }
            "clear_rel" => {
                if !self.check_allowed_keys(obj, &["op", "rel", "from", "to"], path) {
                    return None;
                }
                let Some(rel) = obj.get("rel").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "clear_rel requires 'rel'",
                    );
                    return None;
                };
                let Some(rdef) = self.relations.get(rel) else {
                    self.err(
                        DiagnosticCode::UnknownReference,
                        path,
                        format!("unknown relation {rel:?}"),
                    );
                    return None;
                };
                if !rdef.mutable {
                    self.err(
                        DiagnosticCode::ImmutableMutation,
                        path,
                        format!("cannot clear immutable relation {rel:?}"),
                    );
                    return None;
                }
                let raw_f = self.req_field(obj, "from", path)?;
                let from = self.parse_entity_ref(raw_f, params, &format!("{path}.from"))?;
                let to = match obj.get("to") {
                    Some(v) => Some(self.parse_entity_ref(v, params, &format!("{path}.to"))?),
                    None => None,
                };
                let fk = self.possible_kinds(&from, params);
                if fk.is_disjoint(&rdef.from_kinds) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        format!("{path}.from"),
                        "from kind not permitted by relation",
                    );
                    return None;
                }
                if let Some(ref target) = to {
                    let tk = self.possible_kinds(target, params);
                    if tk.is_disjoint(&rdef.to_kinds) {
                        self.err(
                            DiagnosticCode::TypeMismatch,
                            format!("{path}.to"),
                            "to kind not permitted by relation",
                        );
                        return None;
                    }
                }
                Some(Effect::ClearRel {
                    rel: rel.to_owned(),
                    from,
                    to,
                })
            }
            "roll_int" => {
                if !self.check_allowed_keys(obj, &["op", "entity", "prop", "min", "max"], path) {
                    return None;
                }
                let raw_e = self.req_field(obj, "entity", path)?;
                let entity = self.parse_entity_ref(raw_e, params, &format!("{path}.entity"))?;
                let Some(prop) = obj.get("prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "roll_int requires 'prop'",
                    );
                    return None;
                };
                let pt = self.check_prop_ref(&entity, prop, params, path)?;
                if !matches!(pt, PropType::Int { .. }) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        path,
                        "roll_int requires int property",
                    );
                    return None;
                }
                let (Some(min), Some(max)) = (
                    obj.get("min").and_then(JsonVal::as_author_i64),
                    obj.get("max").and_then(JsonVal::as_author_i64),
                ) else {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        path,
                        "roll_int requires strict int or canonical DecimalI64 string min and max",
                    );
                    return None;
                };
                if min > max {
                    self.err(
                        DiagnosticCode::OutOfBounds,
                        path,
                        "roll_int requires min <= max",
                    );
                    return None;
                }
                Some(Effect::RollInt {
                    entity,
                    prop: prop.to_owned(),
                    min,
                    max,
                })
            }
            "call" => {
                if !self.exp1 {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "effect \"call\" requires schema thinkbrain-core-exp-1",
                    );
                    return None;
                }
                if !self.check_allowed_keys(obj, &["op", "block", "args"], path) {
                    return None;
                }
                let Some(name) = obj.get("block").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "call requires string 'block'",
                    );
                    return None;
                };
                let Some(sig) = self.block_sigs.get(name).cloned() else {
                    self.err(
                        DiagnosticCode::UnknownReference,
                        path,
                        format!("unknown block {name:?}"),
                    );
                    return None;
                };
                let empty = BTreeMap::new();
                let raw_args = match obj.get("args") {
                    None => &empty,
                    Some(a) => {
                        let Some(o) = a.as_obj() else {
                            self.err(
                                DiagnosticCode::InvalidSchema,
                                format!("{path}.args"),
                                "call args must be an object",
                            );
                            return None;
                        };
                        o
                    }
                };
                if raw_args.len() != sig.len() {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        path,
                        format!(
                            "block {name:?} expects {} arg(s), got {}",
                            sig.len(),
                            raw_args.len()
                        ),
                    );
                    return None;
                }
                let mut args = BTreeMap::new();
                for (pname, expected_kind) in &sig {
                    let Some(rv) = raw_args.get(pname) else {
                        self.err(
                            DiagnosticCode::TypeMismatch,
                            path,
                            format!("missing argument {pname:?} for block {name:?}"),
                        );
                        return None;
                    };
                    let expr =
                        self.parse_entity_ref(rv, params, &format!("{path}.args.{pname}"))?;
                    let pk = self.possible_kinds(&expr, params);
                    if !pk.contains(expected_kind) {
                        self.err(
                            DiagnosticCode::TypeMismatch,
                            format!("{path}.args.{pname}"),
                            format!(
                                "argument {pname:?} expected kind {expected_kind:?}, got {pk:?}"
                            ),
                        );
                        return None;
                    }
                    args.insert(pname.clone(), expr);
                }
                Some(Effect::Call {
                    block: name.to_owned(),
                    args,
                })
            }
            "first_match" => {
                if !self.exp1 {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "effect \"first_match\" requires schema thinkbrain-core-exp-1",
                    );
                    return None;
                }
                if !self.check_allowed_keys(obj, &["op", "arms", "else"], path) {
                    return None;
                }
                let Some(arr) = obj.get("arms").and_then(JsonVal::as_arr) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "first_match requires 'arms' array",
                    );
                    return None;
                };
                if arr.is_empty() {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "first_match.arms cannot be empty",
                    );
                    return None;
                }
                let mut arms = Vec::with_capacity(arr.len());
                for (i, arm) in arr.iter().enumerate() {
                    let apath = format!("{path}.arms[{i}]");
                    let Some(aobj) = arm.as_obj() else {
                        self.err(
                            DiagnosticCode::InvalidSchema,
                            &apath,
                            "first_match arm must be an object",
                        );
                        return None;
                    };
                    if !self.check_allowed_keys(aobj, &["when", "effects"], &apath) {
                        return None;
                    }
                    let raw_when = self.req_field(aobj, "when", &apath)?;
                    let when =
                        self.parse_pred(raw_when, params, &format!("{apath}.when"), called_preds)?;
                    let raw_effs = self.req_field(aobj, "effects", &apath)?;
                    let effects = self.parse_effects(
                        raw_effs,
                        params,
                        &format!("{apath}.effects"),
                        called_preds,
                    )?;
                    arms.push(FirstMatchArm { when, effects });
                }
                let otherwise = match obj.get("else") {
                    None => Vec::new(),
                    Some(raw_else) => {
                        self.parse_effects(raw_else, params, &format!("{path}.else"), called_preds)?
                    }
                };
                Some(Effect::FirstMatch { arms, otherwise })
            }
            "choose_weighted" => {
                if !self.check_allowed_keys(obj, &["op", "options"], path) {
                    return None;
                }
                let Some(arr) = obj.get("options").and_then(JsonVal::as_arr) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "choose_weighted requires 'options' array",
                    );
                    return None;
                };
                if arr.is_empty() {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "choose_weighted.options cannot be empty",
                    );
                    return None;
                }
                let mut options = Vec::with_capacity(arr.len());
                let mut total_w: u64 = 0;
                for (i, opt) in arr.iter().enumerate() {
                    let opath = format!("{path}.options[{i}]");
                    let Some(oobj) = opt.as_obj() else {
                        self.err(
                            DiagnosticCode::InvalidSchema,
                            &opath,
                            "option must be an object",
                        );
                        return None;
                    };
                    if !self.check_allowed_keys(oobj, &["weight", "effects"], &opath) {
                        return None;
                    }
                    let Some(w_i64) = oobj.get("weight").and_then(JsonVal::as_i64) else {
                        self.err(
                            DiagnosticCode::TypeMismatch,
                            &opath,
                            "option.weight must be positive int",
                        );
                        return None;
                    };
                    let Ok(weight) = u32::try_from(w_i64) else {
                        self.err(
                            DiagnosticCode::OutOfBounds,
                            &opath,
                            "option.weight out of u32 range",
                        );
                        return None;
                    };
                    if weight == 0 {
                        self.err(
                            DiagnosticCode::OutOfBounds,
                            &opath,
                            "option.weight must be > 0",
                        );
                        return None;
                    }
                    total_w = total_w.saturating_add(u64::from(weight));
                    let raw_effs = self.req_field(oobj, "effects", &opath)?;
                    let effects = self.parse_effects(
                        raw_effs,
                        params,
                        &format!("{opath}.effects"),
                        called_preds,
                    )?;
                    options.push(WeightedOption { weight, effects });
                }
                if total_w == 0 {
                    self.err(
                        DiagnosticCode::OutOfBounds,
                        path,
                        "total weight must be > 0",
                    );
                    return None;
                }
                Some(Effect::ChooseWeighted { options })
            }
            "emit" => {
                if obj.contains_key("select") {
                    return self.parse_emit_select(obj, params, path);
                }
                if !self.check_allowed_keys(obj, &["op", "text", "variants", "fallback"], path) {
                    return None;
                }
                let text = self.parse_text_spec(obj, params, path, called_preds)?;
                Some(Effect::Emit { text })
            }
            "emit_cue" => {
                if !self.check_allowed_keys(obj, &["op", "asset_id", "channel", "alt_text"], path) {
                    return None;
                }
                let Some(asset_id) = obj.get("asset_id").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidIdentifier,
                        format!("{path}.asset_id"),
                        "emit_cue requires string 'asset_id'",
                    );
                    return None;
                };
                if !is_lower_ident(asset_id) {
                    self.err(
                        DiagnosticCode::InvalidIdentifier,
                        format!("{path}.asset_id"),
                        format!(
                            "invalid asset_id {asset_id:?}; must match [a-z][a-z0-9_]{{0,63}} (URLs, paths, and commands are forbidden)"
                        ),
                    );
                    return None;
                }
                let channel = match obj.get("channel").and_then(JsonVal::as_str) {
                    Some("sfx") => MediaChannel::Sfx,
                    Some("ambience") => MediaChannel::Ambience,
                    Some("music") => MediaChannel::Music,
                    Some("voice") => MediaChannel::Voice,
                    Some("image") => MediaChannel::Image,
                    _ => {
                        self.err(
                            DiagnosticCode::InvalidSchema,
                            format!("{path}.channel"),
                            "emit_cue.channel must be one of \"sfx\", \"ambience\", \"music\", \"voice\", or \"image\"",
                        );
                        return None;
                    }
                };
                let Some(raw_alt) = obj.get("alt_text").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        format!("{path}.alt_text"),
                        "emit_cue requires mandatory non-empty accessible string 'alt_text'",
                    );
                    return None;
                };
                if raw_alt.trim().is_empty() || raw_alt.len() > MAX_CUE_ALT_TEXT_BYTES {
                    self.err(
                        DiagnosticCode::OutOfBounds,
                        format!("{path}.alt_text"),
                        format!(
                            "emit_cue.alt_text must be non-empty plain text (<= {MAX_CUE_ALT_TEXT_BYTES} bytes)"
                        ),
                    );
                    return None;
                }
                if raw_alt.bytes().any(|b| b < 0x20 || b == 0x7f) {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        format!("{path}.alt_text"),
                        "emit_cue.alt_text cannot contain ASCII control characters",
                    );
                    return None;
                }
                let alt_text = self.parse_template(raw_alt, params, &format!("{path}.alt_text"))?;
                Some(Effect::EmitCue {
                    asset_id: asset_id.to_owned(),
                    channel,
                    alt_text,
                })
            }
            "reject" => {
                if !self.check_allowed_keys(
                    obj,
                    &["op", "code", "text", "variants", "fallback"],
                    path,
                ) {
                    return None;
                }
                let Some(code) = obj.get("code").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "reject requires string 'code'",
                    );
                    return None;
                };
                if code.is_empty() {
                    self.err(
                        DiagnosticCode::InvalidIdentifier,
                        path,
                        "reject.code cannot be empty",
                    );
                    return None;
                }
                let text = self.parse_text_spec(obj, params, path, called_preds)?;
                Some(Effect::Reject {
                    code: code.to_owned(),
                    text,
                })
            }
            other => {
                self.err(
                    DiagnosticCode::InvalidSchema,
                    path,
                    format!("unknown effect op {other:?}"),
                );
                None
            }
        }
    }

    /// exp-1 `emit` with `select`: one of `texts`, chosen by a zero-based integer expression.
    /// May not be mixed with `text`, `variants` or `fallback`.
    fn parse_emit_select(
        &mut self,
        obj: &BTreeMap<String, JsonVal>,
        params: &BTreeMap<String, String>,
        path: &str,
    ) -> Option<Effect> {
        if !self.exp1 {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "emit.select requires schema thinkbrain-core-exp-1",
            );
            return None;
        }
        if !self.check_allowed_keys(obj, &["op", "select"], path) {
            // `text`, `variants` and `fallback` alongside `select` land here.
            return None;
        }
        let raw_sel = obj.get("select")?;
        let spath = format!("{path}.select");
        let Some(sobj) = raw_sel.as_obj() else {
            self.err(
                DiagnosticCode::InvalidSchema,
                &spath,
                "select must be an object",
            );
            return None;
        };
        if !self.check_allowed_keys(sobj, &["index", "texts"], &spath) {
            return None;
        }
        let Some(arr) = sobj.get("texts").and_then(JsonVal::as_arr) else {
            self.err(
                DiagnosticCode::InvalidSchema,
                &spath,
                "select requires 'texts' array",
            );
            return None;
        };
        if arr.is_empty() {
            self.err(
                DiagnosticCode::InvalidSchema,
                &spath,
                "select.texts cannot be empty",
            );
            return None;
        }
        let mut texts = Vec::with_capacity(arr.len());
        for (i, t) in arr.iter().enumerate() {
            let tpath = format!("{spath}.texts[{i}]");
            let Some(tstr) = t.as_str() else {
                self.err(
                    DiagnosticCode::InvalidSchema,
                    &tpath,
                    "select text must be a string",
                );
                return None;
            };
            texts.push(self.parse_template(tstr, params, &tpath)?);
        }
        let raw_idx = self.req_field(sobj, "index", &spath)?;
        let index = self.parse_expr(raw_idx, params, &format!("{spath}.index"), 0)?;
        Some(Effect::EmitSelect { index, texts })
    }

    /// exp-1 bounded integer expression: `{"int": n}`, `{"prop": {entity, prop}}`, `{"sub": [a, b]}`,
    /// `{"rem": [a, b]}`. Literals are a strict JSON integer or a canonical decimal string (full i64).
    pub(crate) fn parse_expr(
        &mut self,
        raw: &JsonVal,
        params: &BTreeMap<String, String>,
        path: &str,
        depth: usize,
    ) -> Option<Expr> {
        if depth >= self.max_expr_depth {
            self.err(
                DiagnosticCode::LimitExceeded,
                path,
                "expression nesting exceeds max_predicate_depth",
            );
            return None;
        }
        let Some(obj) = raw.as_obj() else {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "expression must be an object with exactly one operator",
            );
            return None;
        };
        if obj.len() != 1 {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "expression must have exactly one operator",
            );
            return None;
        }
        let (op, body) = obj.iter().next()?;
        let opath = format!("{path}.{op}");
        match op.as_str() {
            "int" => {
                let Some(n) = body.as_author_i64() else {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        &opath,
                        "int literal must be a strict JSON integer or a canonical decimal i64 string",
                    );
                    return None;
                };
                Some(Expr::Int(n))
            }
            "prop" => {
                let Some(pobj) = body.as_obj() else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        &opath,
                        "prop must be an object",
                    );
                    return None;
                };
                if !self.check_allowed_keys(pobj, &["entity", "prop"], &opath) {
                    return None;
                }
                let raw_e = self.req_field(pobj, "entity", &opath)?;
                let entity = self.parse_entity_ref(raw_e, params, &format!("{opath}.entity"))?;
                let Some(prop) = pobj.get("prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        &opath,
                        "prop requires string 'prop'",
                    );
                    return None;
                };
                let pt = self.check_prop_ref(&entity, prop, params, &opath)?;
                if !matches!(pt, PropType::Int { .. }) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        &opath,
                        "expression property must be an int property",
                    );
                    return None;
                }
                Some(Expr::Prop {
                    entity,
                    prop: prop.to_owned(),
                })
            }
            "sub" | "rem" => {
                let Some(arr) = body.as_arr() else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        &opath,
                        format!("{op} requires an array of exactly two expressions"),
                    );
                    return None;
                };
                if arr.len() != 2 {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        &opath,
                        format!("{op} requires an array of exactly two expressions"),
                    );
                    return None;
                }
                let lhs = self.parse_expr(&arr[0], params, &format!("{opath}[0]"), depth + 1)?;
                let rhs = self.parse_expr(&arr[1], params, &format!("{opath}[1]"), depth + 1)?;
                if op == "rem"
                    && let Expr::Int(n) = &rhs
                    && *n <= 0
                {
                    self.err(
                        DiagnosticCode::OutOfBounds,
                        &opath,
                        "rem divisor literal must be greater than zero",
                    );
                    return None;
                }
                Some(if op == "sub" {
                    Expr::Sub(Box::new(lhs), Box::new(rhs))
                } else {
                    Expr::Rem(Box::new(lhs), Box::new(rhs))
                })
            }
            other => {
                self.err(
                    DiagnosticCode::InvalidSchema,
                    path,
                    format!("unknown expression operator {other:?}"),
                );
                None
            }
        }
    }

    pub(crate) fn parse_param_scope(
        &mut self,
        raw: &JsonVal,
        param_name: &str,
        param_kind: &str,
        all_params: &BTreeMap<String, String>,
        path: &str,
        deps_out: &mut BTreeSet<String>,
    ) -> Option<ParamScope> {
        let Some(obj) = raw.as_obj() else {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "param scope must be an object",
            );
            return None;
        };
        let Some(op) = obj.get("op").and_then(JsonVal::as_str) else {
            self.err(
                DiagnosticCode::InvalidSchema,
                path,
                "param scope requires string 'op'",
            );
            return None;
        };
        match op {
            "rel_to" => {
                if !self.check_allowed_keys(obj, &["op", "rel", "target"], path) {
                    return None;
                }
                let Some(rel) = obj.get("rel").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "rel_to scope requires string 'rel'",
                    );
                    return None;
                };
                let Some(rdef) = self.relations.get(rel) else {
                    self.err(
                        DiagnosticCode::UnknownReference,
                        path,
                        format!("unknown relation {rel:?}"),
                    );
                    return None;
                };
                if !rdef.from_kinds.contains(param_kind) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        path,
                        format!(
                            "param kind {param_kind:?} is not in from_kinds of relation {rel:?}"
                        ),
                    );
                    return None;
                }
                let raw_t = self.req_field(obj, "target", path)?;
                let target = self.parse_entity_ref(raw_t, all_params, &format!("{path}.target"))?;
                let tk = self.possible_kinds(&target, all_params);
                if tk.is_disjoint(&rdef.to_kinds) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        format!("{path}.target"),
                        format!("target kinds {tk:?} incompatible with relation {rel:?}"),
                    );
                    return None;
                }
                if let Some(dep) = entity_ref_param(&target) {
                    if dep == param_name {
                        self.err(
                            DiagnosticCode::CircularScope,
                            format!("{path}.target"),
                            format!("param scope for {param_name:?} cannot reference itself"),
                        );
                        return None;
                    }
                    deps_out.insert(dep.to_owned());
                }
                Some(ParamScope::RelTo {
                    rel: rel.to_owned(),
                    target,
                })
            }
            "rel_from" => {
                if !self.check_allowed_keys(obj, &["op", "rel", "source"], path) {
                    return None;
                }
                let Some(rel) = obj.get("rel").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "rel_from scope requires string 'rel'",
                    );
                    return None;
                };
                let Some(rdef) = self.relations.get(rel) else {
                    self.err(
                        DiagnosticCode::UnknownReference,
                        path,
                        format!("unknown relation {rel:?}"),
                    );
                    return None;
                };
                if !rdef.to_kinds.contains(param_kind) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        path,
                        format!("param kind {param_kind:?} is not in to_kinds of relation {rel:?}"),
                    );
                    return None;
                }
                let raw_s = self.req_field(obj, "source", path)?;
                let source = self.parse_entity_ref(raw_s, all_params, &format!("{path}.source"))?;
                let sk = self.possible_kinds(&source, all_params);
                if sk.is_disjoint(&rdef.from_kinds) {
                    self.err(
                        DiagnosticCode::TypeMismatch,
                        format!("{path}.source"),
                        format!("source kinds {sk:?} incompatible with relation {rel:?}"),
                    );
                    return None;
                }
                if let Some(dep) = entity_ref_param(&source) {
                    if dep == param_name {
                        self.err(
                            DiagnosticCode::CircularScope,
                            format!("{path}.source"),
                            format!("param scope for {param_name:?} cannot reference itself"),
                        );
                        return None;
                    }
                    deps_out.insert(dep.to_owned());
                }
                Some(ParamScope::RelFrom {
                    rel: rel.to_owned(),
                    source,
                })
            }
            "prop_eq" => {
                if !self.check_allowed_keys(obj, &["op", "prop", "value"], path) {
                    return None;
                }
                let Some(prop) = obj.get("prop").and_then(JsonVal::as_str) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "prop_eq scope requires string 'prop'",
                    );
                    return None;
                };
                let pt = match self
                    .kinds
                    .get(param_kind)
                    .and_then(|k| k.properties.get(prop))
                {
                    Some(pt) => pt.clone(),
                    None => {
                        self.err(
                            DiagnosticCode::UnknownReference,
                            format!("{path}.prop"),
                            format!("kind {param_kind:?} has no property {prop:?}"),
                        );
                        return None;
                    }
                };
                let raw_v = self.req_field(obj, "value", path)?;
                let value = self.parse_value_for_prop(raw_v, &pt, &format!("{path}.value"))?;
                Some(ParamScope::PropEq {
                    prop: prop.to_owned(),
                    value,
                })
            }
            "and" => {
                if !self.check_allowed_keys(obj, &["op", "items"], path) {
                    return None;
                }
                let Some(arr) = obj.get("items").and_then(JsonVal::as_arr) else {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "and scope requires array 'items'",
                    );
                    return None;
                };
                if arr.is_empty() {
                    self.err(
                        DiagnosticCode::InvalidSchema,
                        path,
                        "and scope items cannot be empty",
                    );
                    return None;
                }
                let mut items = Vec::with_capacity(arr.len());
                for (i, item) in arr.iter().enumerate() {
                    let sub = self.parse_param_scope(
                        item,
                        param_name,
                        param_kind,
                        all_params,
                        &format!("{path}.items[{i}]"),
                        deps_out,
                    )?;
                    items.push(sub);
                }
                Some(ParamScope::And(items))
            }
            other => {
                self.err(
                    DiagnosticCode::InvalidSchema,
                    path,
                    format!("unknown param scope op {other:?}"),
                );
                None
            }
        }
    }
}

fn entity_ref_param(expr: &EntityRefExpr) -> Option<&str> {
    match expr {
        EntityRefExpr::Literal(_) => None,
        EntityRefExpr::Param(p) => Some(p.as_str()),
        EntityRefExpr::RelTarget { of, .. } => match of.as_ref() {
            DirectEntityRef::Literal(_) => None,
            DirectEntityRef::Param(p) => Some(p.as_str()),
        },
    }
}

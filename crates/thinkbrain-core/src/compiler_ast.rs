//! Condition, effect, and identifier validators for the narrow R1a `declarative-story-v2` subset.

use crate::json_strict::JsonVal;
use crate::model::{
    BoundPolicy, CmpOp, Condition, Diagnostic, DiagnosticCode, Effect, ExitState, FlagSpec,
    FlagType, FlagValue, Limits,
};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn diag(
    code: DiagnosticCode,
    path: impl Into<String>,
    msg: impl Into<String>,
) -> Diagnostic {
    Diagnostic {
        code,
        path: path.into(),
        message: msg.into(),
    }
}

pub(crate) fn is_valid_adventure_id(s: &str) -> bool {
    let b = s.as_bytes();
    if !(3..=64).contains(&b.len()) {
        return false;
    }
    let valid_edge = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    let valid_mid = |c: u8| valid_edge(c) || c == b'-';
    valid_edge(b[0]) && valid_edge(b[b.len() - 1]) && b.iter().all(|&c| valid_mid(c))
}

pub(crate) fn is_valid_entity_id(s: &str) -> bool {
    let b = s.as_bytes();
    if b.is_empty() || b.len() > 64 {
        return false;
    }
    (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

pub(crate) fn is_valid_flag_id(s: &str) -> bool {
    let b = s.as_bytes();
    if b.is_empty() || b.len() > 64 {
        return false;
    }
    b[0].is_ascii_lowercase()
        && b.iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

pub(crate) fn is_valid_verb_id(s: &str) -> bool {
    let Some((ns, name)) = s.split_once(':') else {
        return false;
    };
    if ns == "engine" || ns == "thinkbrain" {
        return false;
    }
    let ok_part = |p: &str| {
        let b = p.as_bytes();
        !b.is_empty()
            && b.len() <= 32
            && b[0].is_ascii_lowercase()
            && b.iter()
                .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
    };
    ok_part(ns) && ok_part(name)
}

pub(crate) fn parse_safe_str<'a>(
    v: &'a JsonVal,
    path: &str,
    max_len: usize,
    errors: &mut Vec<Diagnostic>,
) -> Option<&'a str> {
    let Some(s) = v.as_str() else {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            path,
            "expected a string",
        ));
        return None;
    };
    if s.trim().is_empty() || s.chars().count() > max_len {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            path,
            format!("string must be non-empty and at most {max_len} characters"),
        ));
        return None;
    }
    Some(s)
}

pub(crate) fn parse_line_list(
    v: &JsonVal,
    path: &str,
    min_len: usize,
    max_len: usize,
    max_chars: usize,
    errors: &mut Vec<Diagnostic>,
) -> Vec<String> {
    let Some(arr) = v.as_arr() else {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            path,
            "expected a list of strings",
        ));
        return Vec::new();
    };
    if arr.len() < min_len || arr.len() > max_len {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            path,
            format!("list length must be in {min_len}..={max_len}"),
        ));
        return Vec::new();
    }
    let mut out = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        if let Some(s) = parse_safe_str(item, &format!("{path}[{idx}]"), max_chars, errors) {
            out.push(s.to_owned());
        }
    }
    out
}

pub(crate) fn parse_cmp_op(s: &str) -> Option<CmpOp> {
    match s {
        "eq" | "==" => Some(CmpOp::Eq),
        "ne" | "!=" => Some(CmpOp::Ne),
        "lt" | "<" => Some(CmpOp::Lt),
        "le" | "<=" => Some(CmpOp::Le),
        "gt" | ">" => Some(CmpOp::Gt),
        "ge" | ">=" => Some(CmpOp::Ge),
        _ => None,
    }
}

pub(crate) fn parse_exit_state(s: &str) -> Option<ExitState> {
    match s {
        "open" => Some(ExitState::Open),
        "locked" => Some(ExitState::Locked),
        "hidden" => Some(ExitState::Hidden),
        "disabled" => Some(ExitState::Disabled),
        _ => None,
    }
}

pub(crate) fn parse_bound_policy(s: &str) -> Option<BoundPolicy> {
    match s {
        "clamp" => Some(BoundPolicy::Clamp),
        "reject" => Some(BoundPolicy::Reject),
        _ => None,
    }
}

pub(crate) fn parse_flag_value(v: &JsonVal, expected: FlagType) -> Option<FlagValue> {
    match (expected, v) {
        (FlagType::Bool, JsonVal::Bool(b)) => Some(FlagValue::Bool(*b)),
        (FlagType::Int, _) => v.as_i64().map(FlagValue::Int),
        (FlagType::Str, JsonVal::Str(s)) => Some(FlagValue::Str(s.clone())),
        _ => None,
    }
}

pub(crate) struct CompileEnv<'a> {
    pub caps: &'a BTreeSet<String>,
    pub rooms: &'a BTreeSet<String>,
    pub items: &'a BTreeSet<String>,
    pub flags: &'a BTreeMap<String, FlagSpec>,
    pub resources: &'a BTreeSet<String>,
    pub endings: &'a BTreeSet<String>,
    pub limits: &'a Limits,
}

pub(crate) fn compile_condition(
    raw: &JsonVal,
    path: &str,
    env: &CompileEnv<'_>,
    errors: &mut Vec<Diagnostic>,
) -> Option<Condition> {
    let mut count = 0usize;
    compile_cond_rec(raw, path, 1, &mut count, env, errors)
}

fn compile_cond_rec(
    raw: &JsonVal,
    path: &str,
    depth: usize,
    count: &mut usize,
    env: &CompileEnv<'_>,
    errors: &mut Vec<Diagnostic>,
) -> Option<Condition> {
    if depth > env.limits.max_condition_depth {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            path,
            "condition nesting depth exceeded",
        ));
        return None;
    }
    *count += 1;
    if *count > env.limits.max_conditions_per_rule {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            path,
            "condition node count exceeded",
        ));
        return None;
    }
    let Some(obj) = raw.as_obj() else {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            path,
            "condition must be an object",
        ));
        return None;
    };
    let Some(op) = obj.get("op").and_then(JsonVal::as_str) else {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            format!("{path}.op"),
            "condition op must be a string",
        ));
        return None;
    };

    match op {
        "all" | "any" => {
            let Some(children) = obj.get("conditions").and_then(JsonVal::as_arr) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.conditions"),
                    "conditions must be a non-empty list",
                ));
                return None;
            };
            if children.is_empty() || children.len() > env.limits.max_condition_children {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.conditions"),
                    "conditions child count out of bounds",
                ));
                return None;
            }
            let mut out = Vec::with_capacity(children.len());
            for (i, ch) in children.iter().enumerate() {
                out.push(compile_cond_rec(
                    ch,
                    &format!("{path}.conditions[{i}]"),
                    depth + 1,
                    count,
                    env,
                    errors,
                )?);
            }
            Some(if op == "all" {
                Condition::All(out)
            } else {
                Condition::Any(out)
            })
        }
        "not" => {
            let child = obj.get("condition")?;
            let compiled = compile_cond_rec(
                child,
                &format!("{path}.condition"),
                depth + 1,
                count,
                env,
                errors,
            )?;
            Some(Condition::Not(Box::new(compiled)))
        }
        "in_room" | "visited_room" => {
            let Some(rid) = obj.get("room").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.room"),
                    "expected room string",
                ));
                return None;
            };
            if !env.rooms.contains(rid) {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.room"),
                    format!("unknown room {rid:?}"),
                ));
                return None;
            }
            Some(if op == "in_room" {
                Condition::InRoom(rid.to_owned())
            } else {
                Condition::VisitedRoom(rid.to_owned())
            })
        }
        "has_item" | "item_absent" => {
            let Some(iid) = obj.get("item").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.item"),
                    "expected item string",
                ));
                return None;
            };
            if !env.items.contains(iid) {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.item"),
                    format!("unknown item {iid:?}"),
                ));
                return None;
            }
            Some(if op == "has_item" {
                Condition::HasItem(iid.to_owned())
            } else {
                Condition::ItemAbsent(iid.to_owned())
            })
        }
        "item_in_room" => {
            let Some(iid) = obj.get("item").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.item"),
                    "expected item string",
                ));
                return None;
            };
            let Some(rid) = obj.get("room").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.room"),
                    "expected room string",
                ));
                return None;
            };
            if !env.items.contains(iid) {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.item"),
                    format!("unknown item {iid:?}"),
                ));
                return None;
            }
            if rid != "$current" && !env.rooms.contains(rid) {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.room"),
                    format!("unknown room {rid:?}"),
                ));
                return None;
            }
            Some(Condition::ItemInRoom {
                item: iid.to_owned(),
                room: rid.to_owned(),
            })
        }
        "flag_is" => {
            let Some(fname) = obj.get("flag").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.flag"),
                    "expected flag string",
                ));
                return None;
            };
            let Some(spec) = env.flags.get(fname) else {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.flag"),
                    format!("unknown flag {fname:?}"),
                ));
                return None;
            };
            let Some(val) = obj
                .get("value")
                .and_then(|v| parse_flag_value(v, spec.flag_type))
            else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.value"),
                    "flag value type mismatch",
                ));
                return None;
            };
            Some(Condition::FlagIs {
                flag: fname.to_owned(),
                value: val,
            })
        }
        "flag_cmp" => {
            let Some(fname) = obj.get("flag").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.flag"),
                    "expected flag string",
                ));
                return None;
            };
            let Some(spec) = env.flags.get(fname) else {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.flag"),
                    format!("unknown flag {fname:?}"),
                ));
                return None;
            };
            if spec.flag_type != FlagType::Int {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.flag"),
                    "flag_cmp requires int flag",
                ));
                return None;
            }
            let Some(cmp) = obj
                .get("cmp")
                .and_then(JsonVal::as_str)
                .and_then(parse_cmp_op)
            else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.cmp"),
                    "invalid comparator",
                ));
                return None;
            };
            let Some(val) = obj.get("value").and_then(JsonVal::as_i64) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.value"),
                    "expected strict int",
                ));
                return None;
            };
            Some(Condition::FlagCmp {
                flag: fname.to_owned(),
                cmp,
                value: val,
            })
        }
        "turn_cmp" => {
            let Some(cmp) = obj
                .get("cmp")
                .and_then(JsonVal::as_str)
                .and_then(parse_cmp_op)
            else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.cmp"),
                    "invalid comparator",
                ));
                return None;
            };
            let Some(val) = obj.get("value").and_then(JsonVal::as_i64) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.value"),
                    "expected strict int",
                ));
                return None;
            };
            Some(Condition::TurnCmp { cmp, value: val })
        }
        "resource_cmp" => {
            if !env.caps.contains("declarative_quartermaster_v1") {
                errors.push(diag(
                    DiagnosticCode::UnsupportedCapability,
                    path,
                    "resource_cmp requires declarative_quartermaster_v1",
                ));
                return None;
            }
            let Some(rid) = obj.get("resource").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.resource"),
                    "expected resource string",
                ));
                return None;
            };
            if !env.resources.contains(rid) {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.resource"),
                    format!("unknown resource {rid:?}"),
                ));
                return None;
            }
            let Some(cmp) = obj
                .get("cmp")
                .and_then(JsonVal::as_str)
                .and_then(parse_cmp_op)
            else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.cmp"),
                    "invalid comparator",
                ));
                return None;
            };
            let Some(val) = obj.get("value").and_then(JsonVal::as_i64) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.value"),
                    "expected strict int",
                ));
                return None;
            };
            Some(Condition::ResourceCmp {
                resource: rid.to_owned(),
                cmp,
                value: val,
            })
        }
        "exit_state_is" => {
            if !env.caps.contains("declarative_living_world_v1") {
                errors.push(diag(
                    DiagnosticCode::UnsupportedCapability,
                    path,
                    "exit_state_is requires declarative_living_world_v1",
                ));
                return None;
            }
            let Some(rid) = obj.get("room").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.room"),
                    "expected room string",
                ));
                return None;
            };
            let Some(eid) = obj.get("exit").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.exit"),
                    "expected exit string",
                ));
                return None;
            };
            let Some(st) = obj
                .get("state")
                .and_then(JsonVal::as_str)
                .and_then(parse_exit_state)
            else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.state"),
                    "invalid exit state",
                ));
                return None;
            };
            if !env.rooms.contains(rid) {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.room"),
                    format!("unknown room {rid:?}"),
                ));
                return None;
            }
            Some(Condition::ExitStateIs {
                room: rid.to_owned(),
                exit: eid.to_owned(),
                state: st,
            })
        }
        "direct_is" => {
            let Some(kind) = obj.get("kind").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.kind"),
                    "expected kind string",
                ));
                return None;
            };
            let Some(id) = obj.get("id").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.id"),
                    "expected id string",
                ));
                return None;
            };
            Some(Condition::DirectIs {
                kind: kind.to_owned(),
                id: id.to_owned(),
            })
        }
        other => {
            errors.push(diag(
                DiagnosticCode::UnsupportedCapability,
                format!("{path}.op"),
                format!("unsupported condition op {other:?} in R1a"),
            ));
            None
        }
    }
}

pub(crate) fn compile_effects(
    raw: &JsonVal,
    path: &str,
    env: &CompileEnv<'_>,
    tx_depth: usize,
    errors: &mut Vec<Diagnostic>,
) -> Vec<Effect> {
    let Some(arr) = raw.as_arr() else {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            path,
            "effects must be a list",
        ));
        return Vec::new();
    };
    if arr.len() > env.limits.max_effects_per_rule {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            path,
            "effect count exceeds limit",
        ));
        return Vec::new();
    }
    let mut out = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        if let Some(eff) =
            compile_single_effect(item, &format!("{path}[{idx}]"), env, tx_depth, errors)
        {
            out.push(eff);
        }
    }
    out
}

fn compile_single_effect(
    raw: &JsonVal,
    path: &str,
    env: &CompileEnv<'_>,
    tx_depth: usize,
    errors: &mut Vec<Diagnostic>,
) -> Option<Effect> {
    let Some(obj) = raw.as_obj() else {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            path,
            "effect must be an object",
        ));
        return None;
    };
    let Some(op) = obj.get("op").and_then(JsonVal::as_str) else {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            format!("{path}.op"),
            "effect op must be string",
        ));
        return None;
    };
    match op {
        "set_flag" => {
            let Some(fname) = obj.get("flag").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.flag"),
                    "expected flag string",
                ));
                return None;
            };
            let Some(spec) = env.flags.get(fname) else {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.flag"),
                    format!("unknown flag {fname:?}"),
                ));
                return None;
            };
            let Some(val) = obj
                .get("value")
                .and_then(|v| parse_flag_value(v, spec.flag_type))
            else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.value"),
                    "flag value type mismatch",
                ));
                return None;
            };
            Some(Effect::SetFlag {
                flag: fname.to_owned(),
                value: val,
            })
        }
        "inc_flag" => {
            let Some(fname) = obj.get("flag").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.flag"),
                    "expected flag string",
                ));
                return None;
            };
            let Some(spec) = env.flags.get(fname) else {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.flag"),
                    format!("unknown flag {fname:?}"),
                ));
                return None;
            };
            if spec.flag_type != FlagType::Int {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.flag"),
                    "inc_flag requires int flag",
                ));
                return None;
            }
            let Some(delta) = obj.get("delta").and_then(JsonVal::as_i64) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.delta"),
                    "expected strict int",
                ));
                return None;
            };
            Some(Effect::IncFlag {
                flag: fname.to_owned(),
                delta,
            })
        }
        "give_item" | "remove_item" => {
            let Some(iid) = obj.get("item").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.item"),
                    "expected item string",
                ));
                return None;
            };
            if !env.items.contains(iid) {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.item"),
                    format!("unknown item {iid:?}"),
                ));
                return None;
            }
            Some(if op == "give_item" {
                Effect::GiveItem(iid.to_owned())
            } else {
                Effect::RemoveItem(iid.to_owned())
            })
        }
        "place_item" => {
            let Some(iid) = obj.get("item").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.item"),
                    "expected item string",
                ));
                return None;
            };
            let Some(rid) = obj.get("room").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.room"),
                    "expected room string",
                ));
                return None;
            };
            if !env.items.contains(iid) || (rid != "$current" && !env.rooms.contains(rid)) {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    path,
                    "unknown item or room",
                ));
                return None;
            }
            Some(Effect::PlaceItem {
                item: iid.to_owned(),
                room: rid.to_owned(),
            })
        }
        "move_player" => {
            let Some(rid) = obj.get("room").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.room"),
                    "expected room string",
                ));
                return None;
            };
            if !env.rooms.contains(rid) {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.room"),
                    format!("unknown room {rid:?}"),
                ));
                return None;
            }
            let describe = obj
                .get("describe")
                .and_then(JsonVal::as_bool)
                .unwrap_or(false);
            Some(Effect::MovePlayer {
                room: rid.to_owned(),
                describe,
            })
        }
        "say" => {
            let lines = obj
                .get("lines")
                .map(|v| {
                    parse_line_list(
                        v,
                        &format!("{path}.lines"),
                        1,
                        env.limits.max_lines_per_rule,
                        env.limits.max_line_length,
                        errors,
                    )
                })
                .unwrap_or_default();
            if lines.is_empty() {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.lines"),
                    "say requires 1+ lines",
                ));
                return None;
            }
            Some(Effect::Say(lines))
        }
        "end_game" => {
            let ending_id = obj
                .get("ending")
                .or_else(|| obj.get("ending_id"))
                .and_then(JsonVal::as_str)
                .map(str::to_owned);
            if let Some(ref eid) = ending_id
                && !env.endings.is_empty()
                && !env.endings.contains(eid)
            {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    path,
                    format!("unknown ending {eid:?}"),
                ));
                return None;
            }
            Some(Effect::EndGame { ending_id })
        }
        "unlock_exit" | "lock_exit" | "reveal_exit" | "hide_exit" | "enable_exit"
        | "disable_exit" => {
            if !env.caps.contains("declarative_living_world_v1") {
                errors.push(diag(
                    DiagnosticCode::UnsupportedCapability,
                    path,
                    "exit mutation requires declarative_living_world_v1",
                ));
                return None;
            }
            let Some(rid) = obj.get("room").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.room"),
                    "expected room string",
                ));
                return None;
            };
            let Some(eid) = obj.get("exit").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.exit"),
                    "expected exit string",
                ));
                return None;
            };
            if !env.rooms.contains(rid) {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.room"),
                    format!("unknown room {rid:?}"),
                ));
                return None;
            }
            let state = match op {
                "unlock_exit" | "enable_exit" => ExitState::Open,
                "lock_exit" => ExitState::Locked,
                "hide_exit" => ExitState::Hidden,
                "disable_exit" => ExitState::Disabled,
                _ => obj
                    .get("state")
                    .and_then(JsonVal::as_str)
                    .and_then(parse_exit_state)
                    .unwrap_or(ExitState::Open),
            };
            Some(Effect::SetExitState {
                room: rid.to_owned(),
                exit: eid.to_owned(),
                state,
            })
        }
        "modify_resource" => {
            if !env.caps.contains("declarative_quartermaster_v1") {
                errors.push(diag(
                    DiagnosticCode::UnsupportedCapability,
                    path,
                    "modify_resource requires declarative_quartermaster_v1",
                ));
                return None;
            }
            let Some(rid) = obj.get("resource").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.resource"),
                    "expected resource string",
                ));
                return None;
            };
            if !env.resources.contains(rid) {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.resource"),
                    format!("unknown resource {rid:?}"),
                ));
                return None;
            }
            let Some(delta) = obj.get("delta").and_then(JsonVal::as_i64) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.delta"),
                    "expected strict int",
                ));
                return None;
            };
            let overflow = obj
                .get("overflow")
                .and_then(JsonVal::as_str)
                .and_then(parse_bound_policy);
            let underflow = obj
                .get("underflow")
                .and_then(JsonVal::as_str)
                .and_then(parse_bound_policy);
            Some(Effect::ModifyResource {
                resource: rid.to_owned(),
                delta,
                overflow,
                underflow,
            })
        }
        "set_resource" => {
            if !env.caps.contains("declarative_quartermaster_v1") {
                errors.push(diag(
                    DiagnosticCode::UnsupportedCapability,
                    path,
                    "set_resource requires declarative_quartermaster_v1",
                ));
                return None;
            }
            let Some(rid) = obj.get("resource").and_then(JsonVal::as_str) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.resource"),
                    "expected resource string",
                ));
                return None;
            };
            if !env.resources.contains(rid) {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    format!("{path}.resource"),
                    format!("unknown resource {rid:?}"),
                ));
                return None;
            }
            let Some(value) = obj.get("value").and_then(JsonVal::as_i64) else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{path}.value"),
                    "expected strict int",
                ));
                return None;
            };
            Some(Effect::SetResource {
                resource: rid.to_owned(),
                value,
            })
        }
        "transaction" => {
            if !env.caps.contains("declarative_quartermaster_v1") {
                errors.push(diag(
                    DiagnosticCode::UnsupportedCapability,
                    path,
                    "transaction requires declarative_quartermaster_v1",
                ));
                return None;
            }
            if tx_depth >= 1 {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    path,
                    "nested transactions are forbidden",
                ));
                return None;
            }
            let mut requires = Vec::new();
            if let Some(req_arr) = obj.get("requires").and_then(JsonVal::as_arr) {
                for (i, c) in req_arr.iter().enumerate() {
                    if let Some(cond) =
                        compile_condition(c, &format!("{path}.requires[{i}]"), env, errors)
                    {
                        requires.push(cond);
                    }
                }
            }
            let inner = obj
                .get("effects")
                .map(|v| compile_effects(v, &format!("{path}.effects"), env, tx_depth + 1, errors))
                .unwrap_or_default();
            let success_lines = obj
                .get("success_lines")
                .map(|v| {
                    parse_line_list(
                        v,
                        &format!("{path}.success_lines"),
                        1,
                        env.limits.max_lines_per_rule,
                        env.limits.max_line_length,
                        errors,
                    )
                })
                .unwrap_or_default();
            let failure_lines = obj
                .get("failure_lines")
                .map(|v| {
                    parse_line_list(
                        v,
                        &format!("{path}.failure_lines"),
                        1,
                        env.limits.max_lines_per_rule,
                        env.limits.max_line_length,
                        errors,
                    )
                })
                .unwrap_or_default();
            Some(Effect::Transaction {
                requires,
                effects: inner,
                success_lines,
                failure_lines,
            })
        }
        other => {
            errors.push(diag(
                DiagnosticCode::UnsupportedCapability,
                format!("{path}.op"),
                format!("unsupported effect op {other:?} in R1a"),
            ));
            None
        }
    }
}

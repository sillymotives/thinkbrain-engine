//! Fail-closed validator and compiler for the R1a narrow `declarative-story-v2` subset.

use crate::compiler_ast::{
    CompileEnv, compile_condition, compile_effects, diag, is_valid_adventure_id,
    is_valid_entity_id, is_valid_flag_id, is_valid_verb_id, parse_bound_policy, parse_exit_state,
    parse_flag_value, parse_line_list, parse_safe_str,
};
use crate::json_strict::{JsonVal, parse_strict_json};
use crate::model::{
    BoundPolicy, Diagnostic, DiagnosticCode, EndingSpec, ExitSpec, ExitState, FlagSpec, FlagType,
    ItemSpec, Limits, R1A_SUPPORTED_CAPABILITIES, ResourceSpec, RoomSpec, STORY_SCHEMA_VERSION,
    StoryV2, ValidationReport, VerbPattern, VerbRule, VerbSpec,
};
use std::collections::{BTreeMap, BTreeSet};

const CORE_ROOT_KEYS: &[&str] = &[
    "story_schema_version",
    "adventure_id",
    "capabilities",
    "start_room",
    "opening_lines",
    "rooms",
    "items",
    "ended_lines",
    "initial_inventory",
    "flags",
];

const CAPABILITY_ROOT_KEYS: &[(&str, &str)] = &[
    ("verbs", "declarative_lexicon_v1"),
    ("endings", "declarative_living_world_v1"),
    ("resources", "declarative_quartermaster_v1"),
];

const UNSUPPORTED_ROOT_KEYS: &[(&str, &str)] = &[
    ("characters", "declarative_living_world_v1"),
    ("dialogues", "declarative_living_world_v1"),
    ("events", "declarative_living_world_v1"),
    ("audio_cues", "declarative_audio_cues_v1"),
    ("equipment_slots", "declarative_quartermaster_v1"),
    ("initial_inventory_stacks", "declarative_quartermaster_v1"),
    ("views", "declarative_looking_glass_v1"),
    ("records", "declarative_living_records_v1"),
    ("record_actions", "declarative_living_records_v1"),
    ("deductions", "declarative_deductionist_v1"),
];

const HARD_RESERVED_VERBS: &[&str] = &[
    "look",
    "l",
    "inventory",
    "inv",
    "i",
    "help",
    "?",
    "go",
    "move",
    "walk",
    "n",
    "north",
    "s",
    "south",
    "e",
    "east",
    "w",
    "west",
    "u",
    "up",
    "d",
    "down",
    "in",
    "inside",
    "out",
    "outside",
    "take",
    "get",
    "pick up",
    "drop",
    "inspect",
    "examine",
    "x",
    "speak",
    "talk",
];

/// Validate raw UTF-8 JSON bytes against the R1a narrow `declarative-story-v2` contract.
pub fn validate_story_bytes(raw: &[u8], limits: &Limits) -> ValidationReport {
    let mut errors = Vec::new();
    let parsed = match parse_strict_json(
        raw,
        limits.max_bytes,
        limits.max_json_depth,
        limits.max_json_nodes,
    ) {
        Ok(val) => val,
        Err(err) => {
            errors.push(diag(
                DiagnosticCode::InvalidStorySchema,
                "$",
                err.to_string(),
            ));
            return ValidationReport {
                valid: false,
                story: None,
                errors,
            };
        }
    };

    let Some(root) = parsed.as_obj() else {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            "$",
            "story root must be a JSON object",
        ));
        return ValidationReport {
            valid: false,
            story: None,
            errors,
        };
    };

    // 1. Check story_schema_version BEFORE root keys
    match root.get("story_schema_version") {
        None => {
            errors.push(diag(
                DiagnosticCode::InvalidStorySchema,
                "$.story_schema_version",
                "missing story_schema_version",
            ));
            return ValidationReport {
                valid: false,
                story: None,
                errors,
            };
        }
        Some(v) => {
            match v.as_i64() {
                None => {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        "$.story_schema_version",
                        "story_schema_version must be a strict integer",
                    ));
                    return ValidationReport {
                        valid: false,
                        story: None,
                        errors,
                    };
                }
                Some(ver) if ver != STORY_SCHEMA_VERSION => {
                    errors.push(diag(
                    DiagnosticCode::UnsupportedSchema,
                    "$.story_schema_version",
                    format!("unsupported story_schema_version {ver}; expected {STORY_SCHEMA_VERSION}"),
                ));
                    return ValidationReport {
                        valid: false,
                        story: None,
                        errors,
                    };
                }
                Some(_) => {}
            }
        }
    }

    // 2. Validate capabilities (fail closed on any unsupported capability)
    let mut caps = BTreeSet::new();
    match root.get("capabilities").and_then(JsonVal::as_arr) {
        None => errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            "$.capabilities",
            "capabilities must be a non-empty list of strings",
        )),
        Some([]) => errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            "$.capabilities",
            "capabilities must be non-empty",
        )),
        Some(arr) => {
            for (idx, item) in arr.iter().enumerate() {
                let cpath = format!("$.capabilities[{idx}]");
                let Some(cap) = item.as_str() else {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        cpath,
                        "capability must be a string",
                    ));
                    continue;
                };
                if !caps.insert(cap.to_owned()) {
                    errors.push(diag(
                        DiagnosticCode::DuplicateId,
                        cpath,
                        format!("duplicate capability {cap:?}"),
                    ));
                    continue;
                }
                if !R1A_SUPPORTED_CAPABILITIES.contains(&cap) {
                    errors.push(diag(
                        DiagnosticCode::UnsupportedCapability,
                        cpath,
                        format!("capability {cap:?} is not supported in R1a"),
                    ));
                }
            }
            if !caps.contains("declarative_story_json") {
                errors.push(diag(
                    DiagnosticCode::UnsupportedCapability,
                    "$.capabilities",
                    "capabilities must include 'declarative_story_json'",
                ));
            }
        }
    }

    // 3. Validate root keys
    for key in root.keys() {
        if CORE_ROOT_KEYS.contains(&key.as_str()) {
            continue;
        }
        if let Some((_, req_cap)) = CAPABILITY_ROOT_KEYS
            .iter()
            .find(|(k, _)| *k == key.as_str())
        {
            if !caps.contains(*req_cap) {
                errors.push(diag(
                    DiagnosticCode::UnsupportedCapability,
                    format!("$.{key}"),
                    format!("root section {key:?} requires capability {req_cap:?}"),
                ));
            }
            continue;
        }
        if let Some((_, _)) = UNSUPPORTED_ROOT_KEYS
            .iter()
            .find(|(k, _)| *k == key.as_str())
        {
            errors.push(diag(
                DiagnosticCode::UnsupportedCapability,
                format!("$.{key}"),
                format!("root section {key:?} is outside the R1a narrow subset"),
            ));
            continue;
        }
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            format!("$.{key}"),
            format!("unknown root field {key:?}"),
        ));
    }

    for req in [
        "adventure_id",
        "start_room",
        "opening_lines",
        "rooms",
        "items",
    ] {
        if !root.contains_key(req) {
            errors.push(diag(
                DiagnosticCode::InvalidStorySchema,
                format!("$.{req}"),
                format!("missing required root field {req:?}"),
            ));
        }
    }

    if !errors.is_empty() {
        return ValidationReport {
            valid: false,
            story: None,
            errors,
        };
    }

    // 4. adventure_id, opening_lines, ended_lines
    let adventure_id = match root.get("adventure_id").and_then(JsonVal::as_str) {
        Some(id) if is_valid_adventure_id(id) => id.to_owned(),
        _ => {
            errors.push(diag(
                DiagnosticCode::InvalidAdventureId,
                "$.adventure_id",
                "invalid adventure_id",
            ));
            String::new()
        }
    };

    let opening_lines = parse_line_list(
        &root["opening_lines"],
        "$.opening_lines",
        1,
        64,
        limits.max_line_length,
        &mut errors,
    );
    let ended_lines = root
        .get("ended_lines")
        .map(|v| parse_line_list(v, "$.ended_lines", 1, 8, 300, &mut errors))
        .unwrap_or_default();

    // 5. flags
    let mut flags = BTreeMap::new();
    if let Some(fraw) = root.get("flags") {
        if let Some(fobj) = fraw.as_obj() {
            if fobj.len() > limits.max_flags {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    "$.flags",
                    "flag count exceeds limit",
                ));
            }
            for (fname, fval) in fobj {
                let fpath = format!("$.flags.{fname}");
                if !is_valid_flag_id(fname) {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        &fpath,
                        format!("invalid flag id {fname:?}"),
                    ));
                    continue;
                }
                let Some(spec_obj) = fval.as_obj() else {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        &fpath,
                        "flag spec must be an object",
                    ));
                    continue;
                };
                let ftype = match spec_obj.get("type").and_then(JsonVal::as_str) {
                    Some("bool") => FlagType::Bool,
                    Some("int") => FlagType::Int,
                    Some("str") => FlagType::Str,
                    _ => {
                        errors.push(diag(
                            DiagnosticCode::InvalidStorySchema,
                            format!("{fpath}.type"),
                            "flag type must be bool, int, or str",
                        ));
                        continue;
                    }
                };
                let Some(def) = spec_obj
                    .get("default")
                    .and_then(|d| parse_flag_value(d, ftype))
                else {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        format!("{fpath}.default"),
                        "flag default missing or type mismatch",
                    ));
                    continue;
                };
                flags.insert(
                    fname.clone(),
                    FlagSpec {
                        name: fname.clone(),
                        flag_type: ftype,
                        default: def,
                    },
                );
            }
        } else {
            errors.push(diag(
                DiagnosticCode::InvalidStorySchema,
                "$.flags",
                "flags must be an object",
            ));
        }
    }

    // 6. resources (narrow Quartermaster)
    let mut resources = BTreeMap::new();
    if let Some(rraw) = root.get("resources") {
        if let Some(rarr) = rraw.as_arr() {
            if rarr.len() > limits.max_resources {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    "$.resources",
                    "resource count exceeds limit",
                ));
            }
            for (idx, item) in rarr.iter().enumerate() {
                let rpath = format!("$.resources[{idx}]");
                let Some(robj) = item.as_obj() else {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        &rpath,
                        "resource must be an object",
                    ));
                    continue;
                };
                let Some(rid) = robj
                    .get("id")
                    .and_then(JsonVal::as_str)
                    .filter(|s| is_valid_entity_id(s))
                else {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        format!("{rpath}.id"),
                        "invalid resource id",
                    ));
                    continue;
                };
                if resources.contains_key(rid) {
                    errors.push(diag(
                        DiagnosticCode::DuplicateId,
                        format!("{rpath}.id"),
                        format!("duplicate resource {rid:?}"),
                    ));
                    continue;
                }
                let display_name = robj
                    .get("display_name")
                    .and_then(|v| {
                        parse_safe_str(v, &format!("{rpath}.display_name"), 120, &mut errors)
                    })
                    .unwrap_or("")
                    .to_owned();
                let (Some(initial), Some(min_v), Some(max_v)) = (
                    robj.get("initial").and_then(JsonVal::as_i64),
                    robj.get("min").and_then(JsonVal::as_i64),
                    robj.get("max").and_then(JsonVal::as_i64),
                ) else {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        &rpath,
                        "resource requires strict int initial, min, max",
                    ));
                    continue;
                };
                if min_v > max_v || initial < min_v || initial > max_v {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        &rpath,
                        "resource initial must lie within [min, max]",
                    ));
                    continue;
                }
                let unit = robj
                    .get("unit")
                    .and_then(JsonVal::as_str)
                    .map(str::to_owned);
                let overflow_policy = robj
                    .get("overflow_policy")
                    .and_then(JsonVal::as_str)
                    .and_then(parse_bound_policy)
                    .unwrap_or(BoundPolicy::Clamp);
                let underflow_policy = robj
                    .get("underflow_policy")
                    .and_then(JsonVal::as_str)
                    .and_then(parse_bound_policy)
                    .unwrap_or(BoundPolicy::Clamp);
                resources.insert(
                    rid.to_owned(),
                    ResourceSpec {
                        id: rid.to_owned(),
                        display_name,
                        initial,
                        min_value: min_v,
                        max_value: max_v,
                        unit,
                        overflow_policy,
                        underflow_policy,
                    },
                );
            }
        } else {
            errors.push(diag(
                DiagnosticCode::InvalidStorySchema,
                "$.resources",
                "resources must be a list",
            ));
        }
    }

    // 7. items
    let mut items = BTreeMap::new();
    if let Some(iarr) = root["items"].as_arr() {
        if iarr.len() > limits.max_items {
            errors.push(diag(
                DiagnosticCode::InvalidStorySchema,
                "$.items",
                "item count exceeds limit",
            ));
        }
        for (idx, raw_item) in iarr.iter().enumerate() {
            let ipath = format!("$.items[{idx}]");
            let Some(iobj) = raw_item.as_obj() else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    &ipath,
                    "item must be an object",
                ));
                continue;
            };
            let Some(iid) = iobj
                .get("id")
                .and_then(JsonVal::as_str)
                .filter(|s| is_valid_entity_id(s))
            else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("{ipath}.id"),
                    "invalid item id",
                ));
                continue;
            };
            if items.contains_key(iid) {
                errors.push(diag(
                    DiagnosticCode::DuplicateId,
                    format!("{ipath}.id"),
                    format!("duplicate item {iid:?}"),
                ));
                continue;
            }
            let name = iobj
                .get("name")
                .and_then(|v| parse_safe_str(v, &format!("{ipath}.name"), 120, &mut errors))
                .unwrap_or("")
                .to_owned();
            let description = iobj
                .get("description")
                .and_then(|v| {
                    parse_safe_str(v, &format!("{ipath}.description"), 1_000, &mut errors)
                })
                .unwrap_or("")
                .to_owned();
            let takeable = match iobj.get("takeable") {
                None => true,
                Some(JsonVal::Bool(b)) => *b,
                Some(_) => {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        format!("{ipath}.takeable"),
                        "takeable must be bool",
                    ));
                    true
                }
            };
            let mut aliases = Vec::new();
            if let Some(aarr) = iobj.get("aliases").and_then(JsonVal::as_arr) {
                for (ai, al) in aarr.iter().enumerate() {
                    if let Some(s) =
                        parse_safe_str(al, &format!("{ipath}.aliases[{ai}]"), 120, &mut errors)
                    {
                        aliases.push(s.to_owned());
                    }
                }
            }
            items.insert(
                iid.to_owned(),
                ItemSpec {
                    id: iid.to_owned(),
                    name,
                    description,
                    takeable,
                    aliases,
                },
            );
        }
    } else {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            "$.items",
            "items must be a list",
        ));
    }

    // 8. endings
    let mut endings = BTreeMap::new();
    if let Some(eraw) = root.get("endings") {
        if let Some(earr) = eraw.as_arr() {
            if earr.len() > limits.max_endings {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    "$.endings",
                    "endings count exceeds limit",
                ));
            }
            for (idx, raw_end) in earr.iter().enumerate() {
                let epath = format!("$.endings[{idx}]");
                let Some(eobj) = raw_end.as_obj() else {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        &epath,
                        "ending must be an object",
                    ));
                    continue;
                };
                let Some(eid) = eobj
                    .get("id")
                    .and_then(JsonVal::as_str)
                    .filter(|s| is_valid_entity_id(s))
                else {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        format!("{epath}.id"),
                        "invalid ending id",
                    ));
                    continue;
                };
                if endings.contains_key(eid) {
                    errors.push(diag(
                        DiagnosticCode::DuplicateId,
                        format!("{epath}.id"),
                        format!("duplicate ending {eid:?}"),
                    ));
                    continue;
                }
                let title = eobj
                    .get("title")
                    .and_then(|v| parse_safe_str(v, &format!("{epath}.title"), 120, &mut errors))
                    .unwrap_or("")
                    .to_owned();
                let category = eobj
                    .get("category")
                    .and_then(JsonVal::as_str)
                    .unwrap_or("neutral")
                    .to_owned();
                let lines = eobj
                    .get("lines")
                    .map(|v| {
                        parse_line_list(
                            v,
                            &format!("{epath}.lines"),
                            1,
                            32,
                            limits.max_line_length,
                            &mut errors,
                        )
                    })
                    .unwrap_or_default();
                endings.insert(
                    eid.to_owned(),
                    EndingSpec {
                        id: eid.to_owned(),
                        title,
                        category,
                        lines,
                    },
                );
            }
        } else {
            errors.push(diag(
                DiagnosticCode::InvalidStorySchema,
                "$.endings",
                "endings must be a list",
            ));
        }
    }

    // 9. Pre-scan room IDs for forward references
    let mut room_ids = BTreeSet::new();
    let rooms_arr = root["rooms"].as_arr();
    if let Some(rarr) = rooms_arr {
        if rarr.is_empty() || rarr.len() > limits.max_rooms {
            errors.push(diag(
                DiagnosticCode::InvalidStorySchema,
                "$.rooms",
                "rooms count out of bounds",
            ));
        }
        for (idx, rraw) in rarr.iter().enumerate() {
            if let Some(rid) = rraw
                .as_obj()
                .and_then(|o| o.get("id"))
                .and_then(JsonVal::as_str)
            {
                if !is_valid_entity_id(rid) {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        format!("$.rooms[{idx}].id"),
                        "invalid room id",
                    ));
                } else if !room_ids.insert(rid.to_owned()) {
                    errors.push(diag(
                        DiagnosticCode::DuplicateId,
                        format!("$.rooms[{idx}].id"),
                        format!("duplicate room {rid:?}"),
                    ));
                }
            } else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    format!("$.rooms[{idx}].id"),
                    "missing room id",
                ));
            }
        }
    } else {
        errors.push(diag(
            DiagnosticCode::InvalidStorySchema,
            "$.rooms",
            "rooms must be a list",
        ));
    }

    let item_ids: BTreeSet<String> = items.keys().cloned().collect();
    let res_ids: BTreeSet<String> = resources.keys().cloned().collect();
    let end_ids: BTreeSet<String> = endings.keys().cloned().collect();
    let env = CompileEnv {
        caps: &caps,
        rooms: &room_ids,
        items: &item_ids,
        flags: &flags,
        resources: &res_ids,
        endings: &end_ids,
        limits,
    };

    // 10. initial_inventory + placement tracking
    let mut placed_items: BTreeMap<String, String> = BTreeMap::new();
    let mut initial_inventory = Vec::new();
    if let Some(inv_arr) = root.get("initial_inventory").and_then(JsonVal::as_arr) {
        for (idx, v) in inv_arr.iter().enumerate() {
            let ipath = format!("$.initial_inventory[{idx}]");
            let Some(iid) = v.as_str() else {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    &ipath,
                    "expected item id string",
                ));
                continue;
            };
            if !item_ids.contains(iid) {
                errors.push(diag(
                    DiagnosticCode::BrokenStoryReference,
                    &ipath,
                    format!("unknown item {iid:?}"),
                ));
                continue;
            }
            if placed_items
                .insert(iid.to_owned(), "$inventory".to_owned())
                .is_some()
            {
                errors.push(diag(
                    DiagnosticCode::DuplicatePlacement,
                    &ipath,
                    format!("item {iid:?} placed more than once"),
                ));
                continue;
            }
            initial_inventory.push(iid.to_owned());
        }
    }

    // 11. Compile rooms
    let mut rooms = BTreeMap::new();
    if let Some(rarr) = rooms_arr {
        for (idx, rraw) in rarr.iter().enumerate() {
            let rpath = format!("$.rooms[{idx}]");
            let Some(robj) = rraw.as_obj() else {
                continue;
            };
            let Some(rid) = robj.get("id").and_then(JsonVal::as_str) else {
                continue;
            };
            if rooms.contains_key(rid) {
                continue;
            }
            let name = robj
                .get("name")
                .and_then(|v| parse_safe_str(v, &format!("{rpath}.name"), 120, &mut errors))
                .unwrap_or("")
                .to_owned();
            let description = robj
                .get("description")
                .and_then(|v| {
                    parse_safe_str(v, &format!("{rpath}.description"), 2_000, &mut errors)
                })
                .unwrap_or("")
                .to_owned();

            let mut exits = BTreeMap::new();
            if let Some(ex_obj) = robj.get("exits").and_then(JsonVal::as_obj) {
                if ex_obj.len() > limits.max_exits_per_room {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        format!("{rpath}.exits"),
                        "exit count exceeds limit",
                    ));
                }
                for (eid, eval) in ex_obj {
                    let epath = format!("{rpath}.exits.{eid}");
                    match eval {
                        JsonVal::Str(dest) => {
                            if !room_ids.contains(dest) {
                                errors.push(diag(
                                    DiagnosticCode::BrokenStoryReference,
                                    &epath,
                                    format!("unknown destination room {dest:?}"),
                                ));
                                continue;
                            }
                            exits.insert(
                                eid.clone(),
                                ExitSpec {
                                    id: eid.clone(),
                                    to: dest.clone(),
                                    initial_state: ExitState::Open,
                                    when: None,
                                    blocked_text: None,
                                },
                            );
                        }
                        JsonVal::Obj(eobj) => {
                            if !caps.contains("declarative_living_world_v1") {
                                errors.push(diag(
                                    DiagnosticCode::UnsupportedCapability,
                                    &epath,
                                    "object exits require declarative_living_world_v1",
                                ));
                                continue;
                            }
                            let Some(dest) = eobj.get("to").and_then(JsonVal::as_str) else {
                                errors.push(diag(
                                    DiagnosticCode::InvalidStorySchema,
                                    format!("{epath}.to"),
                                    "exit object requires 'to'",
                                ));
                                continue;
                            };
                            if !room_ids.contains(dest) {
                                errors.push(diag(
                                    DiagnosticCode::BrokenStoryReference,
                                    format!("{epath}.to"),
                                    format!("unknown destination room {dest:?}"),
                                ));
                                continue;
                            }
                            let initial_state = match eobj.get("state") {
                                None => ExitState::Open,
                                Some(v) => match v.as_str().and_then(parse_exit_state) {
                                    Some(st) => st,
                                    None => {
                                        errors.push(diag(
                                            DiagnosticCode::InvalidStorySchema,
                                            format!("{epath}.state"),
                                            "invalid exit state",
                                        ));
                                        ExitState::Open
                                    }
                                },
                            };
                            let when = eobj.get("when").and_then(|c| {
                                compile_condition(c, &format!("{epath}.when"), &env, &mut errors)
                            });
                            let blocked_text = eobj
                                .get("blocked_text")
                                .and_then(|v| {
                                    parse_safe_str(
                                        v,
                                        &format!("{epath}.blocked_text"),
                                        limits.max_line_length,
                                        &mut errors,
                                    )
                                })
                                .map(str::to_owned);
                            exits.insert(
                                eid.clone(),
                                ExitSpec {
                                    id: eid.clone(),
                                    to: dest.to_owned(),
                                    initial_state,
                                    when,
                                    blocked_text,
                                },
                            );
                        }
                        _ => errors.push(diag(
                            DiagnosticCode::InvalidStorySchema,
                            &epath,
                            "exit must be room string or object",
                        )),
                    }
                }
            }

            let mut room_items = Vec::new();
            if let Some(iarr) = robj.get("items").and_then(JsonVal::as_arr) {
                for (ii, iv) in iarr.iter().enumerate() {
                    let ipath = format!("{rpath}.items[{ii}]");
                    let Some(iid) = iv.as_str() else {
                        errors.push(diag(
                            DiagnosticCode::InvalidStorySchema,
                            &ipath,
                            "expected item id string",
                        ));
                        continue;
                    };
                    if !item_ids.contains(iid) {
                        errors.push(diag(
                            DiagnosticCode::BrokenStoryReference,
                            &ipath,
                            format!("unknown item {iid:?}"),
                        ));
                        continue;
                    }
                    if placed_items
                        .insert(iid.to_owned(), rid.to_owned())
                        .is_some()
                    {
                        errors.push(diag(
                            DiagnosticCode::DuplicatePlacement,
                            &ipath,
                            format!("item {iid:?} placed more than once"),
                        ));
                        continue;
                    }
                    room_items.push(iid.to_owned());
                }
            }

            let mut targets = BTreeMap::new();
            if let Some(tobj) = robj.get("targets").and_then(JsonVal::as_obj) {
                for (tk, tv) in tobj {
                    if let Some(desc) =
                        parse_safe_str(tv, &format!("{rpath}.targets.{tk}"), 1_000, &mut errors)
                    {
                        targets.insert(tk.trim().to_lowercase(), desc.to_owned());
                    }
                }
            }

            let mut target_aliases = BTreeMap::new();
            if let Some(taobj) = robj.get("target_aliases").and_then(JsonVal::as_obj) {
                for (ak, av) in taobj {
                    if let Some(tgt) = av.as_str() {
                        let nt = tgt.trim().to_lowercase();
                        if !targets.contains_key(&nt) {
                            errors.push(diag(
                                DiagnosticCode::BrokenStoryReference,
                                format!("{rpath}.target_aliases.{ak}"),
                                format!("unknown scenery target {tgt:?}"),
                            ));
                        } else {
                            target_aliases.insert(ak.trim().to_lowercase(), nt);
                        }
                    }
                }
            }

            rooms.insert(
                rid.to_owned(),
                RoomSpec {
                    id: rid.to_owned(),
                    name,
                    description,
                    exits,
                    initial_items: room_items,
                    targets,
                    target_aliases,
                },
            );
        }
    }

    // 12. start_room
    let start_room = match root.get("start_room").and_then(JsonVal::as_str) {
        Some(sr) if room_ids.contains(sr) => sr.to_owned(),
        _ => {
            errors.push(diag(
                DiagnosticCode::BrokenStoryReference,
                "$.start_room",
                "start_room does not reference a known room",
            ));
            String::new()
        }
    };

    // 13. verbs (narrow Lexicon: 0/1-arity)
    let mut verbs = BTreeMap::new();
    let mut seen_aliases = BTreeSet::new();
    if let Some(vraw) = root.get("verbs") {
        if let Some(varr) = vraw.as_arr() {
            if varr.len() > limits.max_verbs {
                errors.push(diag(
                    DiagnosticCode::InvalidStorySchema,
                    "$.verbs",
                    "verb count exceeds limit",
                ));
            }
            for (idx, item) in varr.iter().enumerate() {
                let vpath = format!("$.verbs[{idx}]");
                let Some(vobj) = item.as_obj() else {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        &vpath,
                        "verb must be an object",
                    ));
                    continue;
                };
                let Some(vid) = vobj
                    .get("id")
                    .and_then(JsonVal::as_str)
                    .filter(|s| is_valid_verb_id(s))
                else {
                    errors.push(diag(
                        DiagnosticCode::InvalidStorySchema,
                        format!("{vpath}.id"),
                        "invalid namespaced verb id",
                    ));
                    continue;
                };
                if verbs.contains_key(vid) {
                    errors.push(diag(
                        DiagnosticCode::DuplicateId,
                        format!("{vpath}.id"),
                        format!("duplicate verb {vid:?}"),
                    ));
                    continue;
                }
                let mut aliases = Vec::new();
                if let Some(aarr) = vobj.get("aliases").and_then(JsonVal::as_arr) {
                    for (ai, av) in aarr.iter().enumerate() {
                        if let Some(s) =
                            parse_safe_str(av, &format!("{vpath}.aliases[{ai}]"), 40, &mut errors)
                        {
                            let norm: String = s
                                .split_whitespace()
                                .collect::<Vec<_>>()
                                .join(" ")
                                .to_lowercase();
                            if HARD_RESERVED_VERBS.contains(&norm.as_str()) {
                                errors.push(diag(
                                    DiagnosticCode::InvalidStorySchema,
                                    format!("{vpath}.aliases[{ai}]"),
                                    format!("verb alias {norm:?} collides with reserved command"),
                                ));
                                continue;
                            }
                            if !seen_aliases.insert(norm.clone()) {
                                errors.push(diag(
                                    DiagnosticCode::DuplicateId,
                                    format!("{vpath}.aliases[{ai}]"),
                                    format!("duplicate verb alias {norm:?}"),
                                ));
                                continue;
                            }
                            aliases.push(norm);
                        }
                    }
                }
                let mut patterns = Vec::new();
                if let Some(parr) = vobj.get("patterns").and_then(JsonVal::as_arr) {
                    for (pi, pv) in parr.iter().enumerate() {
                        let Some(pobj) = pv.as_obj() else {
                            continue;
                        };
                        let Some(arity) = pobj.get("arity").and_then(JsonVal::as_i64) else {
                            errors.push(diag(
                                DiagnosticCode::InvalidStorySchema,
                                format!("{vpath}.patterns[{pi}].arity"),
                                "pattern requires integer arity",
                            ));
                            continue;
                        };
                        if !(0..=1).contains(&arity) {
                            errors.push(diag(
                                DiagnosticCode::UnsupportedCapability,
                                format!("{vpath}.patterns[{pi}].arity"),
                                "R1a supports arity 0 and 1 verbs only",
                            ));
                            continue;
                        }
                        let direct_kinds = pobj
                            .get("direct_kinds")
                            .and_then(JsonVal::as_arr)
                            .map(|a| {
                                a.iter()
                                    .filter_map(JsonVal::as_str)
                                    .map(str::to_owned)
                                    .collect()
                            })
                            .unwrap_or_default();
                        let mut direct_topics = BTreeMap::new();
                        if let Some(tm) = pobj.get("direct_topics").and_then(JsonVal::as_obj) {
                            for (k, v) in tm {
                                if let Some(val) = v.as_str() {
                                    direct_topics
                                        .insert(k.trim().to_lowercase(), val.trim().to_lowercase());
                                }
                            }
                        } else if let Some(ta) = pobj.get("direct_topics").and_then(JsonVal::as_arr)
                        {
                            for t in ta.iter().filter_map(JsonVal::as_str) {
                                let norm = t.trim().to_lowercase();
                                direct_topics.insert(norm.clone(), norm);
                            }
                        }
                        patterns.push(VerbPattern {
                            arity: arity as u8,
                            direct_kinds,
                            direct_topics,
                        });
                    }
                }
                let mut rules = Vec::new();
                if let Some(rarr) = vobj.get("rules").and_then(JsonVal::as_arr) {
                    for (ri, rv) in rarr.iter().enumerate() {
                        let rpath = format!("{vpath}.rules[{ri}]");
                        let Some(robj) = rv.as_obj() else {
                            continue;
                        };
                        let when = robj.get("when").and_then(|c| {
                            compile_condition(c, &format!("{rpath}.when"), &env, &mut errors)
                        });
                        let effects = robj
                            .get("effects")
                            .map(|e| {
                                compile_effects(
                                    e,
                                    &format!("{rpath}.effects"),
                                    &env,
                                    0,
                                    &mut errors,
                                )
                            })
                            .unwrap_or_default();
                        let lines = robj
                            .get("lines")
                            .map(|l| {
                                parse_line_list(
                                    l,
                                    &format!("{rpath}.lines"),
                                    1,
                                    limits.max_lines_per_rule,
                                    limits.max_line_length,
                                    &mut errors,
                                )
                            })
                            .unwrap_or_default();
                        rules.push(VerbRule {
                            when,
                            effects,
                            lines,
                        });
                    }
                }
                let help_syntax = vobj
                    .get("help")
                    .and_then(JsonVal::as_obj)
                    .and_then(|h| h.get("syntax"))
                    .and_then(JsonVal::as_str)
                    .map(str::to_owned);
                let default_lines = vobj
                    .get("default_lines")
                    .map(|l| {
                        parse_line_list(
                            l,
                            &format!("{vpath}.default_lines"),
                            1,
                            4,
                            limits.max_line_length,
                            &mut errors,
                        )
                    })
                    .unwrap_or_default();
                verbs.insert(
                    vid.to_owned(),
                    VerbSpec {
                        id: vid.to_owned(),
                        aliases,
                        patterns,
                        rules,
                        help_syntax,
                        default_lines,
                    },
                );
            }
        } else {
            errors.push(diag(
                DiagnosticCode::InvalidStorySchema,
                "$.verbs",
                "verbs must be a list",
            ));
        }
    }

    if !errors.is_empty() {
        return ValidationReport {
            valid: false,
            story: None,
            errors,
        };
    }

    ValidationReport {
        valid: true,
        story: Some(StoryV2 {
            adventure_id,
            capabilities: caps,
            start_room,
            opening_lines,
            ended_lines,
            initial_inventory,
            flags,
            resources,
            items,
            rooms,
            endings,
            verbs,
        }),
        errors: Vec::new(),
    }
}

/// Validate and compile raw JSON bytes into an immutable [`StoryV2`].
pub fn compile_story_bytes(raw: &[u8], limits: &Limits) -> Result<StoryV2, Vec<Diagnostic>> {
    let report = validate_story_bytes(raw, limits);
    match (report.valid, report.story) {
        (true, Some(story)) => Ok(story),
        _ => Err(report.errors),
    }
}

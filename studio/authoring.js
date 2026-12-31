// ThinkBrain Studio · No-JSON World Authoring & "When → Do" Rule Builder (STUDIO-007).
// Enables creating Items, Actions, Endings, entity state flags, structured Core conditions
// & effects, action grammar routes, and live Rust parser testing without hand-editing JSON.

function makeUniqueWorldId(raw, takenSet, prefix = "entry") {
  let stem = String(raw || prefix)
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "")
    .slice(0, 32);
  if (!/^[a-z]/.test(stem)) stem = prefix + "_" + (stem || "1");
  let id = stem;
  let n = 2;
  while (takenSet.has(id)) id = stem.slice(0, 28) + "_" + n++;
  return id;
}

function detectPlayerEntity() {
  return (
    W.entities.find((e) => ["player", "keeper"].includes(e.id)) ||
    W.entities.find((e) => /^(Player|Actor|Keeper|Character)$/i.test(e.kind)) ||
    W.entities[0]
  );
}

function detectItemKind() {
  for (const k of Object.keys(W.kinds || {})) {
    if (/^(Item|Object|Evidence)$/i.test(k)) return k;
  }
  return null;
}

function detectLocationRelFor(entityKind) {
  const roomKinds = new Set(rooms.map((r) => r.kind));
  for (const [relName, spec] of Object.entries(W.relations || {})) {
    if (
      spec?.mutable &&
      Array.isArray(spec.from_kinds) &&
      spec.from_kinds.includes(entityKind) &&
      Array.isArray(spec.to_kinds) &&
      spec.to_kinds.some((k) => roomKinds.has(k))
    ) {
      return relName;
    }
  }
  return null;
}

function detectCarryRel(itemKind, playerKind) {
  for (const [relName, spec] of Object.entries(W.relations || {})) {
    if (
      spec?.mutable &&
      Array.isArray(spec.from_kinds) &&
      spec.from_kinds.includes(itemKind) &&
      Array.isArray(spec.to_kinds) &&
      spec.to_kinds.includes(playerKind)
    ) {
      return relName;
    }
  }
  return null;
}

function describeCondition(cond) {
  if (!cond || typeof cond !== "object") return "Always";
  switch (cond.op) {
    case "true":
      return "Always";
    case "false":
      return "Never";
    case "and":
      return (cond.items || []).map(describeCondition).join(" AND ") || "Always";
    case "or":
      return "(" + ((cond.items || []).map(describeCondition).join(" OR ") || "Never") + ")";
    case "not":
      return "NOT (" + describeCondition(cond.item) + ")";
    case "prop_eq": {
      const e = typeof cond.entity === "string" ? ent(cond.entity) : null;
      return (e ? name(e) : String(cond.entity)) + "." + cond.prop + " = " + JSON.stringify(cond.value);
    }
    case "prop_cmp": {
      const e = typeof cond.entity === "string" ? ent(cond.entity) : null;
      return (e ? name(e) : String(cond.entity)) + "." + cond.prop + " " + cond.cmp + " " + JSON.stringify(cond.value);
    }
    case "rel_has": {
      const f = typeof cond.from === "string" ? ent(cond.from) : null;
      const t = typeof cond.to === "string" ? ent(cond.to) : null;
      const fLabel = f ? name(f) : JSON.stringify(cond.from);
      const tLabel = t ? name(t) : JSON.stringify(cond.to);
      return fLabel + " " + cond.rel.replaceAll("_", " ") + " " + tLabel;
    }
    case "same_rel_target":
      return String(cond.a) + " shares room with " + String(cond.b);
    default:
      return cond.op + " (custom)";
  }
}

function describeEffect(eff) {
  if (!eff || typeof eff !== "object") return "(empty)";
  switch (eff.op) {
    case "emit":
      return "Say: " + (typeof eff.text === "string" ? eff.text : JSON.stringify(eff.text));
    case "emit_cue":
      return "Audio (" + (eff.channel || "voice") + "): " + (eff.asset_id || "?");
    case "set_prop": {
      const e = typeof eff.entity === "string" ? ent(eff.entity) : null;
      return "Set " + (e ? name(e) : eff.entity) + "." + eff.prop + " = " + JSON.stringify(eff.value);
    }
    case "adjust_int": {
      const e = typeof eff.entity === "string" ? ent(eff.entity) : null;
      const sign = Number(eff.delta) >= 0 ? "+" : "";
      return "Adjust " + (e ? name(e) : eff.entity) + "." + eff.prop + " by " + sign + eff.delta;
    }
    case "set_rel": {
      const f = typeof eff.from === "string" ? ent(eff.from) : null;
      const t = typeof eff.to === "string" ? ent(eff.to) : null;
      return "Move " + (f ? name(f) : JSON.stringify(eff.from)) + " → " + (t ? name(t) : JSON.stringify(eff.to)) + " (" + eff.rel + ")";
    }
    case "clear_rel":
      return "Clear " + eff.rel + " on " + eff.from;
    case "reject":
      return "Refuse (" + (eff.code || "refused") + "): " + (eff.text || "");
    case "first_match":
      return "Conditional branch (" + (eff.arms?.length || 0) + " arms)";
    default:
      return eff.op + " (custom)";
  }
}

function listEntityPropsForUi() {
  const out = [];
  for (const e of W.entities) {
    const props = W.kinds[e.kind]?.properties || {};
    for (const [pName, spec] of Object.entries(props)) {
      if (["bool", "int", "text"].includes(spec?.type)) {
        out.push({ entityId: e.id, entityName: name(e), prop: pName, type: spec.type });
      }
    }
  }
  return out;
}

function coercePropValue(type, rawStr) {
  if (type === "bool") return rawStr === "true" || rawStr === true;
  if (type === "int") {
    const n = Number(rawStr);
    if (!Number.isSafeInteger(n)) throw Error("Expected an integer value.");
    return n;
  }
  return String(rawStr ?? "");
}

function renderConditionPickerHtml(prefix) {
  const player = detectPlayerEntity();
  const itemKind = detectItemKind();
  const items = itemKind ? W.entities.filter((e) => e.kind === itemKind) : [];
  const props = listEntityPropsForUi();
  return (
    '<label class="field">Condition type<select id="' +
    prefix +
    '_kind">' +
    '<option value="in_room">Player is in room…</option>' +
    (items.length && player ? '<option value="has_item">Player carries item…</option>' : "") +
    (props.length ? '<option value="prop_eq">Entity property / flag equals…</option>' : "") +
    '<option value="always">Always true</option>' +
    "</select></label>" +
    '<div id="' +
    prefix +
    '_roomWrap"><label class="field">Room<select id="' +
    prefix +
    '_room">' +
    rooms.map((r) => '<option value="' + esc(r.id) + '">' + esc(name(r)) + "</option>").join("") +
    "</select></label></div>" +
    '<div id="' +
    prefix +
    '_itemWrap" style="display:none"><label class="field">Item<select id="' +
    prefix +
    '_item">' +
    items.map((it) => '<option value="' + esc(it.id) + '">' + esc(name(it)) + "</option>").join("") +
    "</select></label></div>" +
    '<div id="' +
    prefix +
    '_propWrap" style="display:none"><label class="field">Entity &amp; property<select id="' +
    prefix +
    '_prop">' +
    props
      .map(
        (p, i) =>
          '<option value="' +
          i +
          '">' +
          esc(p.entityName + "." + p.prop + " (" + p.type + ")") +
          "</option>",
      )
      .join("") +
    '</select></label><label class="field">Expected value<input id="' +
    prefix +
    '_val" value="true" placeholder="true / false / number / text"></label></div>'
  );
}

function wireConditionPicker(prefix) {
  const sel = $(prefix + "_kind");
  if (!sel) return;
  const sync = () => {
    const v = sel.value;
    if ($(prefix + "_roomWrap")) $(prefix + "_roomWrap").style.display = v === "in_room" ? "" : "none";
    if ($(prefix + "_itemWrap")) $(prefix + "_itemWrap").style.display = v === "has_item" ? "" : "none";
    if ($(prefix + "_propWrap")) $(prefix + "_propWrap").style.display = v === "prop_eq" ? "" : "none";
  };
  sel.onchange = sync;
  sync();
}

function readConditionPicker(prefix) {
  const kind = $(prefix + "_kind").value;
  if (kind === "always") return { op: "true" };
  const player = detectPlayerEntity();
  if (kind === "in_room") {
    const locRel = player ? detectLocationRelFor(player.kind) : null;
    if (!player || !locRel) throw Error("World has no mutable player location relation.");
    return { op: "rel_has", rel: locRel, from: player.id, to: $(prefix + "_room").value };
  }
  if (kind === "has_item") {
    const itemKind = detectItemKind();
    const carryRel = player && itemKind ? detectCarryRel(itemKind, player.kind) : null;
    if (!player || !carryRel) throw Error("World has no mutable item carry relation.");
    return { op: "rel_has", rel: carryRel, from: $(prefix + "_item").value, to: player.id };
  }
  if (kind === "prop_eq") {
    const props = listEntityPropsForUi();
    const spec = props[Number($(prefix + "_prop").value)];
    if (!spec) throw Error("Select a property.");
    const val = coercePropValue(spec.type, $(prefix + "_val").value.trim());
    return { op: "prop_eq", entity: spec.entityId, prop: spec.prop, value: val };
  }
  return { op: "true" };
}

function openAddItemModal() {
  const itemKind = detectItemKind();
  const player = detectPlayerEntity();
  if (!itemKind) {
    modal("Cannot add item", "<p>This world does not declare an <code>Item</code> kind.</p>");
    return;
  }
  const contRel = detectLocationRelFor(itemKind) || (player ? detectCarryRel(itemKind, player.kind) : null);
  const descKey = W.kinds[itemKind]?.properties?.description
    ? "description"
    : W.kinds[itemKind]?.properties?.summary
      ? "summary"
      : null;
  const targets = [
    ...rooms.map((r) => ({ id: r.id, label: "Room: " + name(r) })),
    ...(player && detectCarryRel(itemKind, player.kind)
      ? [{ id: player.id, label: "Carried by " + name(player) }]
      : []),
  ];
  modal(
    "Add an item",
    '<label class="field2">Item name<input id="ai_name" required placeholder="Brass Compass"></label>' +
      (targets.length && contRel
        ? '<label class="field2">Initial location<select id="ai_loc">' +
          targets.map((t) => '<option value="' + esc(t.id) + '">' + esc(t.label) + "</option>").join("") +
          "</select></label>"
        : "") +
      (descKey
        ? '<label class="field2">Description<textarea id="ai_desc" rows="2" placeholder="A weathered brass compass with a cracked glass face."></textarea></label>'
        : "") +
      (grammar
        ? '<label class="field2">Command aliases (comma-separated, optional)<input id="ai_alias" placeholder="compass, brass compass"></label>'
        : ""),
    "Create item",
    () => {
      const itemName = $("ai_name").value.trim();
      if (!itemName) throw Error("Enter an item name.");
      const id = makeUniqueWorldId(itemName, new Set(W.entities.map((e) => e.id)), "item");
      const props = {};
      for (const [pk, ps] of Object.entries(W.kinds[itemKind].properties || {})) {
        if (pk === "name") props.name = itemName;
        else if (pk === descKey && $("ai_desc")) props[pk] = $("ai_desc").value.trim();
        else if (Object.hasOwn(ps, "default")) props[pk] = ps.default;
      }
      record();
      W.entities.push({ id, kind: itemKind, props });
      if (contRel && $("ai_loc")?.value) {
        W.initial_relations.push({ rel: contRel, from: id, to: $("ai_loc").value });
      }
      if (grammar && $("ai_alias")?.value.trim()) {
        const g = JSON.parse(grammar);
        const phrases = $("ai_alias")
          .value.split(",")
          .map((s) => s.trim().toLowerCase())
          .filter(Boolean);
        if (phrases.length) {
          g.lexicon ??= [];
          g.lexicon.push({ entity: id, phrases });
          const nextG = JSON.stringify(g, null, 2);
          pack("check", book, nextG);
          grammar = nextG;
        }
      }
      selected = key("e", id);
      refresh(false);
      toast("Created item " + itemName);
    },
  );
}

function openAddActionModal() {
  const player = detectPlayerEntity();
  const locRel = player ? detectLocationRelFor(player.kind) : null;
  modal(
    "Add an action",
    '<label class="field2">Action label<input id="aa_label" required placeholder="Inspect the barometer"></label>' +
      (rooms.length && player && locRel
        ? '<label class="field2">Where is it available?<select id="aa_scope"><option value="">Anywhere</option>' +
          rooms.map((r) => '<option value="' + esc(r.id) + '">Only in ' + esc(name(r)) + "</option>").join("") +
          "</select></label>"
        : "") +
      '<label class="field2">Response text<textarea id="aa_text" rows="3" required placeholder="The needle trembles just below storm pressure."></textarea></label>' +
      (grammar
        ? '<label class="field2">Free-text command phrase (optional)<input id="aa_phrase" placeholder="check barometer"></label>'
        : ""),
    "Create action",
    () => {
      const label = $("aa_label").value.trim();
      const text = $("aa_text").value.trim();
      if (!label || !text) throw Error("Enter both an action label and response text.");
      W.actions ??= [];
      const id = makeUniqueWorldId(label, new Set(W.actions.map((a) => a.id)), "act");
      const roomScope = $("aa_scope")?.value || "";
      const allowWhen =
        roomScope && player && locRel
          ? { op: "rel_has", rel: locRel, from: player.id, to: roomScope }
          : { op: "true" };
      const newAction = {
        id,
        label,
        params: {},
        allow_when: allowWhen,
        discover_when: { op: "true" },
        rules: [{ effects: [{ op: "emit", text }] }],
      };
      const nextActions = [...W.actions, newAction];
      let nextGrammar = grammar;
      const phrase = $("aa_phrase")?.value.trim().toLowerCase() || "";
      if (grammar && phrase) {
        const g = JSON.parse(grammar);
        g.routes ??= [];
        g.routes.push({ phrase, action_id: id });
        nextGrammar = JSON.stringify(g, null, 2);
      }
      // Validate against Rust Core & text compiler before committing!
      const prevActions = W.actions;
      W.actions = nextActions;
      try {
        pack("check", book, nextGrammar);
      } catch (err) {
        W.actions = prevActions;
        throw err;
      }
      W.actions = prevActions;
      record();
      W.actions.push(newAction);
      grammar = nextGrammar;
      selected = key("a", id);
      refresh(false);
      toast("Created action " + label);
    },
  );
}

function openAddEndingModal() {
  modal(
    "Add an ending",
    '<label class="field2">Ending title / ID<input id="ae_title" required placeholder="Broadcast Sent"></label>' +
      renderConditionPickerHtml("ae_cond") +
      '<label class="field2">Ending epilogue text<textarea id="ae_text" rows="3" required placeholder="Your signal cuts cleanly through the static."></textarea></label>',
    "Create ending",
    () => {
      const rawTitle = $("ae_title").value.trim();
      const text = $("ae_text").value.trim();
      if (!rawTitle || !text) throw Error("Enter an ending title and epilogue text.");
      const when = readConditionPicker("ae_cond");
      W.endings ??= [];
      const id = makeUniqueWorldId(rawTitle, new Set(W.endings.map((z) => z.id)), "ending");
      const nextEnding = { id, when, text };
      W.endings.push(nextEnding);
      try {
        pack("check");
      } catch (err) {
        W.endings.pop();
        throw err;
      }
      W.endings.pop();
      record();
      W.endings.push(nextEnding);
      selected = key("z", id);
      refresh(false);
      toast("Created ending " + id);
    },
  );
  wireConditionPicker("ae_cond");
}

function authoringEntitySection(e, g) {
  let html =
    '<hr><div class="row"><span class="label">State flags &amp; properties</span>' +
    '<button type="button" id="addFlagBtn" class="plain push short">+ Add flag</button></div>';
  const player = detectPlayerEntity();
  if (g === "Objects" && e !== player) {
    html +=
      '<button type="button" id="deleteItemBtn" class="warn" style="margin-top:8px;width:100%">Delete item</button>';
  }
  return html;
}

function authoringActionSection(action) {
  const allowSummary = describeCondition(action.allow_when);
  const rules = Array.isArray(action.rules) ? action.rules : [];
  let html =
    '<hr><div class="row"><span class="label">Availability (When)</span>' +
    '<button type="button" id="addAllowCondBtn" class="plain push short">+ Condition</button></div>' +
    '<div class="cond-pill">' +
    esc(allowSummary) +
    (action.allow_when && action.allow_when.op !== "true"
      ? ' <button type="button" class="plain" id="clearAllowCondBtn" title="Make always available">×</button>'
      : "") +
    "</div>";

  html +=
    '<hr><div class="row"><span class="label">When → Do Rules · ' +
    rules.length +
    '</span><button type="button" id="addRuleBranchBtn" class="plain push short">+ Branch</button></div>';

  rules.forEach((rule, rIdx) => {
    const effs = Array.isArray(rule.effects) ? rule.effects : [];
    html +=
      '<div class="rule-card"><div class="row"><strong>Branch ' +
      (rIdx + 1) +
      '</strong><small class="muted">' +
      esc(rule.when ? "When: " + describeCondition(rule.when) : "Always runs") +
      '</small><button type="button" class="plain push short" data-rule-when="' +
      rIdx +
      '">When…</button>' +
      (rules.length > 1
        ? '<button type="button" class="plain short" data-rule-del="' + rIdx + '">×</button>'
        : "") +
      "</div>";
    effs.forEach((eff, eIdx) => {
      html +=
        '<div class="effect-row"><span>' +
        esc(describeEffect(eff)) +
        '</span><button type="button" class="plain push short" data-eff-del="' +
        rIdx +
        ":" +
        eIdx +
        '">×</button></div>';
    });
    html +=
      '<button type="button" class="short" style="margin-top:6px" data-eff-add="' +
      rIdx +
      '">+ Add effect</button></div>';
  });

  if (grammar) {
    let routes = [];
    try {
      const g = JSON.parse(grammar);
      routes = (g.routes || [])
        .map((r, idx) => ({ r, idx }))
        .filter((x) => x.r.action_id === action.id);
    } catch (_) {}
    html +=
      '<hr><div class="row"><span class="label">Command phrases · ' +
      routes.length +
      "</span></div>";
    if (routes.length) {
      html += routes
        .map(
          ({ r, idx }) =>
            '<div class="effect-row"><code>' +
            esc(r.phrase) +
            '</code><button type="button" class="plain push short" data-route-del="' +
            idx +
            '">×</button></div>',
        )
        .join("");
    } else {
      html += '<p class="muted">No exact free-text routes for this action yet.</p>';
    }
    html +=
      '<div class="row" style="margin-top:8px"><input id="newRoutePhrase" placeholder="Add phrase (e.g. check meter)" style="flex:1">' +
      '<button type="button" id="addRouteBtn">Add</button></div>';
    html +=
      '<div class="parser-test-box"><label class="field" style="margin-top:0">Live parser tester<div class="row" style="margin-top:6px">' +
      '<input id="testPhraseInput" placeholder="Type any player command…" style="flex:1">' +
      '<button type="button" id="testPhraseBtn">Test</button></div></label>' +
      '<div id="testPhraseOut" class="muted" style="margin-top:6px;font-size:12px"></div></div>';
  }

  html +=
    '<hr><button type="button" id="deleteActionBtn" class="warn" style="width:100%">Delete action</button>';
  return html;
}

function authoringEndingSection(ending) {
  return (
    '<hr><div class="row"><span class="label">Trigger condition (When)</span>' +
    '<button type="button" id="editEndingWhenBtn" class="plain push short">Edit…</button></div>' +
    '<div class="cond-pill">' +
    esc(describeCondition(ending.when)) +
    "</div>" +
    '<hr><button type="button" id="deleteEndingBtn" class="warn" style="width:100%">Delete ending</button>'
  );
}

function openAddEffectModal(action, ruleIndex) {
  const props = listEntityPropsForUi();
  const intProps = props.filter((p) => p.type === "int");
  const mutRels = Object.entries(W.relations || {}).filter(([, spec]) => spec?.mutable);
  modal(
    "Add effect to Branch " + (ruleIndex + 1),
    '<label class="field2">Effect type<select id="ef_kind">' +
      '<option value="emit">Say narrative text (emit)</option>' +
      (props.length ? '<option value="set_prop">Set property / flag (set_prop)</option>' : "") +
      (intProps.length ? '<option value="adjust_int">Adjust integer (adjust_int)</option>' : "") +
      (mutRels.length ? '<option value="set_rel">Move entity / give item (set_rel)</option>' : "") +
      '<option value="reject">Refuse action with message (reject)</option>' +
      "</select></label>" +
      '<div id="ef_emitWrap"><label class="field2">Narrative text<textarea id="ef_text" rows="3" placeholder="The machine hums softly."></textarea></label></div>' +
      '<div id="ef_propWrap" style="display:none"><label class="field2">Property<select id="ef_prop">' +
      props.map((p, i) => '<option value="' + i + '">' + esc(p.entityName + "." + p.prop + " (" + p.type + ")") + "</option>").join("") +
      '</select></label><label class="field2">New value<input id="ef_val" value="true"></label></div>' +
      '<div id="ef_intWrap" style="display:none"><label class="field2">Integer property<select id="ef_intProp">' +
      intProps.map((p, i) => '<option value="' + i + '">' + esc(p.entityName + "." + p.prop) + "</option>").join("") +
      '</select></label><label class="field2">Delta (+ / -)<input id="ef_delta" type="number" value="1"></label></div>' +
      '<div id="ef_relWrap" style="display:none"><label class="field2">Relation<select id="ef_rel">' +
      mutRels.map(([k]) => '<option value="' + esc(k) + '">' + esc(k) + "</option>").join("") +
      '</select></label><label class="field2">Subject entity<select id="ef_from">' +
      W.entities.map((e) => '<option value="' + esc(e.id) + '">' + esc(name(e) + " (" + e.kind + ")") + "</option>").join("") +
      '</select></label><label class="field2">Destination entity<select id="ef_to">' +
      W.entities.map((e) => '<option value="' + esc(e.id) + '">' + esc(name(e) + " (" + e.kind + ")") + "</option>").join("") +
      "</select></label></div>" +
      '<div id="ef_rejWrap" style="display:none"><label class="field2">Refusal code<input id="ef_code" value="blocked"></label>' +
      '<label class="field2">Refusal message<input id="ef_rejText" placeholder="That cannot be done right now."></label></div>',
    "Add effect",
    () => {
      const kind = $("ef_kind").value;
      let eff;
      if (kind === "emit") {
        const text = $("ef_text").value.trim();
        if (!text) throw Error("Enter narrative text.");
        eff = { op: "emit", text };
      } else if (kind === "set_prop") {
        const spec = props[Number($("ef_prop").value)];
        eff = { op: "set_prop", entity: spec.entityId, prop: spec.prop, value: coercePropValue(spec.type, $("ef_val").value.trim()) };
      } else if (kind === "adjust_int") {
        const spec = intProps[Number($("ef_intProp").value)];
        const delta = Number($("ef_delta").value);
        if (!Number.isSafeInteger(delta)) throw Error("Delta must be an integer.");
        eff = { op: "adjust_int", entity: spec.entityId, prop: spec.prop, delta };
      } else if (kind === "set_rel") {
        eff = { op: "set_rel", rel: $("ef_rel").value, from: $("ef_from").value, to: $("ef_to").value };
      } else if (kind === "reject") {
        const text = $("ef_rejText").value.trim();
        if (!text) throw Error("Enter a refusal message.");
        eff = { op: "reject", code: $("ef_code").value.trim() || "blocked", text };
      }
      const rule = action.rules[ruleIndex];
      rule.effects ??= [];
      rule.effects.push(eff);
      try {
        pack("check");
      } catch (err) {
        rule.effects.pop();
        throw err;
      }
      rule.effects.pop();
      record();
      rule.effects.push(eff);
      inspect();
      status();
      toast("Added " + kind + " effect");
    },
  );
  const sync = () => {
    const v = $("ef_kind").value;
    $("ef_emitWrap").style.display = v === "emit" ? "" : "none";
    $("ef_propWrap").style.display = v === "set_prop" ? "" : "none";
    $("ef_intWrap").style.display = v === "adjust_int" ? "" : "none";
    $("ef_relWrap").style.display = v === "set_rel" ? "" : "none";
    $("ef_rejWrap").style.display = v === "reject" ? "" : "none";
  };
  $("ef_kind").onchange = sync;
  sync();
}

function wireAuthoringInspector(entry) {
  const { e, k } = entry;
  if (k.startsWith("e:")) {
    if ($("addFlagBtn")) {
      $("addFlagBtn").onclick = () => {
        modal(
          "Add state flag / property to " + e.kind,
          '<label class="field2">Property name<input id="af_name" required placeholder="heard_rumour"></label>' +
            '<label class="field2">Type<select id="af_type"><option value="bool">Boolean flag (true/false)</option><option value="int">Integer counter</option><option value="text">Text note</option></select></label>' +
            '<label class="field2">Default / initial value<input id="af_def" value="false"></label>',
          "Add property",
          () => {
            const kindSpec = W.kinds[e.kind];
            kindSpec.properties ??= {};
            const propId = makeUniqueWorldId($("af_name").value.trim(), new Set(Object.keys(kindSpec.properties)), "flag");
            const type = $("af_type").value;
            const defVal = coercePropValue(type, $("af_def").value.trim());
            const defSpec = type === "text" ? { type: "text", max_bytes: 256, default: defVal } : { type, default: defVal };
            record();
            kindSpec.properties[propId] = defSpec;
            e.props ??= {};
            e.props[propId] = defVal;
            inspect();
            status();
            toast("Added property " + e.kind + "." + propId);
          },
        );
      };
    }
    if ($("deleteItemBtn")) {
      $("deleteItemBtn").onclick = () => {
        if (!confirm("Delete item '" + name(e) + "'?")) return;
        record();
        W.entities = W.entities.filter((x) => x.id !== e.id);
        W.initial_relations = W.initial_relations.filter((r) => r.from !== e.id && r.to !== e.id);
        if (grammar) {
          try {
            const g = JSON.parse(grammar);
            if (Array.isArray(g.lexicon)) {
              g.lexicon = g.lexicon.filter((lx) => lx.entity !== e.id);
              grammar = JSON.stringify(g, null, 2);
            }
          } catch (_) {}
        }
        selected = null;
        refresh(false);
        toast("Deleted item " + name(e));
      };
    }
  } else if (k.startsWith("a:")) {
    if ($("addAllowCondBtn")) {
      $("addAllowCondBtn").onclick = () => {
        modal("Add availability condition", renderConditionPickerHtml("ac"), "Apply condition", () => {
          const next = readConditionPicker("ac");
          const prev = e.allow_when;
          const combined =
            next.op === "true"
              ? { op: "true" }
              : !prev || prev.op === "true"
                ? next
                : prev.op === "and"
                  ? { op: "and", items: [...prev.items, next] }
                  : { op: "and", items: [prev, next] };
          e.allow_when = combined;
          try {
            pack("check");
          } catch (err) {
            e.allow_when = prev;
            throw err;
          }
          e.allow_when = prev;
          record();
          e.allow_when = combined;
          inspect();
          status();
          toast("Updated availability condition");
        });
        wireConditionPicker("ac");
      };
    }
    if ($("clearAllowCondBtn")) {
      $("clearAllowCondBtn").onclick = () => {
        record();
        e.allow_when = { op: "true" };
        inspect();
        status();
      };
    }
    if ($("addRuleBranchBtn")) {
      $("addRuleBranchBtn").onclick = () => {
        record();
        e.rules ??= [];
        e.rules.push({ when: { op: "true" }, effects: [{ op: "emit", text: "Something happens." }] });
        inspect();
        status();
        toast("Added rule branch");
      };
    }
    $("fields")
      .querySelectorAll("[data-rule-when]")
      .forEach((btn) => {
        btn.onclick = () => {
          const rIdx = Number(btn.dataset.ruleWhen);
          modal("Set branch condition", renderConditionPickerHtml("rw"), "Set condition", () => {
            const cond = readConditionPicker("rw");
            record();
            if (cond.op === "true") delete e.rules[rIdx].when;
            else e.rules[rIdx].when = cond;
            inspect();
            status();
          });
          wireConditionPicker("rw");
        };
      });
    $("fields")
      .querySelectorAll("[data-rule-del]")
      .forEach((btn) => {
        btn.onclick = () => {
          const rIdx = Number(btn.dataset.ruleDel);
          record();
          e.rules.splice(rIdx, 1);
          inspect();
          status();
        };
      });
    $("fields")
      .querySelectorAll("[data-eff-add]")
      .forEach((btn) => {
        btn.onclick = () => openAddEffectModal(e, Number(btn.dataset.effAdd));
      });
    $("fields")
      .querySelectorAll("[data-eff-del]")
      .forEach((btn) => {
        btn.onclick = () => {
          const [rIdx, eIdx] = btn.dataset.effDel.split(":").map(Number);
          record();
          e.rules[rIdx].effects.splice(eIdx, 1);
          inspect();
          status();
        };
      });
    if ($("addRouteBtn")) {
      $("addRouteBtn").onclick = () => {
        const phrase = $("newRoutePhrase").value.trim().toLowerCase();
        if (!phrase) return;
        try {
          const g = JSON.parse(grammar);
          g.routes ??= [];
          g.routes.push({ phrase, action_id: e.id });
          const nextG = JSON.stringify(g, null, 2);
          pack("check", book, nextG);
          grammar = nextG;
          inspect();
          status();
          toast("Added phrase: " + phrase);
        } catch (err) {
          toast("Phrase rejected: " + err.message);
        }
      };
    }
    $("fields")
      .querySelectorAll("[data-route-del]")
      .forEach((btn) => {
        btn.onclick = () => {
          const idx = Number(btn.dataset.routeDel);
          const g = JSON.parse(grammar);
          g.routes.splice(idx, 1);
          grammar = JSON.stringify(g, null, 2);
          inspect();
          status();
        };
      });
    if ($("testPhraseBtn")) {
      $("testPhraseBtn").onclick = () => {
        const phrase = $("testPhraseInput").value.trim();
        if (!phrase) return;
        try {
          const str = JSON.stringify(W);
          const r = engine(
            { ...book, op: "test_phrase", grammar, presentation: present(roomArt), input: phrase },
            enc.encode(str === original ? source : str),
          );
          $("testPhraseOut").innerHTML =
            "<strong>" +
            esc(r.outcome) +
            "</strong> (step " +
            esc(r.step) +
            "): " +
            esc((r.lines || []).join(" "));
        } catch (err) {
          $("testPhraseOut").innerHTML = '<span class="warn">' + esc(err.message) + "</span>";
        }
      };
    }
    if ($("deleteActionBtn")) {
      $("deleteActionBtn").onclick = () => {
        if (!confirm("Delete action '" + (e.label || e.id) + "'?")) return;
        record();
        W.actions = (W.actions || []).filter((a) => a.id !== e.id);
        if (grammar) {
          try {
            const g = JSON.parse(grammar);
            if (Array.isArray(g.routes)) {
              g.routes = g.routes.filter((r) => r.action_id !== e.id);
              grammar = JSON.stringify(g, null, 2);
            }
          } catch (_) {}
        }
        selected = null;
        refresh(false);
        toast("Deleted action " + e.id);
      };
    }
  } else if (k.startsWith("z:")) {
    if ($("editEndingWhenBtn")) {
      $("editEndingWhenBtn").onclick = () => {
        modal("Edit ending trigger condition", renderConditionPickerHtml("ew"), "Apply trigger", () => {
          const cond = readConditionPicker("ew");
          const prev = e.when;
          e.when = cond;
          try {
            pack("check");
          } catch (err) {
            e.when = prev;
            throw err;
          }
          e.when = prev;
          record();
          e.when = cond;
          inspect();
          status();
        });
        wireConditionPicker("ew");
      };
    }
    if ($("deleteEndingBtn")) {
      $("deleteEndingBtn").onclick = () => {
        if (!confirm("Delete ending '" + e.id + "'?")) return;
        record();
        W.endings = (W.endings || []).filter((z) => z.id !== e.id);
        selected = null;
        refresh(false);
        toast("Deleted ending " + e.id);
      };
    }
  }
}

if ($("addItemBtn")) $("addItemBtn").onclick = openAddItemModal;
if ($("addActionBtn")) $("addActionBtn").onclick = openAddActionModal;
if ($("addEndingBtn")) $("addEndingBtn").onclick = openAddEndingModal;

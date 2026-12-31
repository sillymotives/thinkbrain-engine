// Work on detached data. A rejected package must leave history and selection intact.
function castActions(w, kind) {
  return (w.actions || []).filter((a) => Object.values(a.params || {}).includes(kind));
}

function castTalk(w) {
  const actions = castActions(w, "Character");
  if (actions.length !== 1) return null;
  const [a] = actions, effect = a.rules?.[0]?.effects?.[0];
  if (a.id !== "talk" || a.params.person !== "Character" ||
      Object.keys(a.params).length !== 1 || a.rules.length !== 1 ||
      Object.keys(a.rules[0]).length !== 1 || a.rules[0].effects.length !== 1 ||
      effect?.op !== "first_match" || !Array.isArray(effect.arms)) return null;
  return effect;
}

function castReply(effect, id) {
  // Only edit an unconditional, speaker-specific line before any shared arms.
  for (const arm of effect?.arms || []) {
    const test = arm.when?.item;
    if (arm.when?.op !== "not" || test?.op !== "entity_neq" ||
        test.a !== "$person" || typeof test.b !== "string" || test.b.startsWith("$")) break;
    if (test.b !== id) continue;
    const line = arm.effects?.[0];
    if (arm.effects?.length === 1 && line.op === "emit" && typeof line.text === "string")
      return line;
    break;
  }
}

function castRooms(w, rel) {
  const spec = w.relations?.[rel];
  return rooms.filter((r) => spec?.to_kinds?.includes(r.kind));
}

function castBlocker() {
  const props = W.kinds.Character?.properties, at = W.relations?.character_at;
  if (props?.name?.type !== "text" || at?.cardinality !== "many_to_one" ||
      !at.from_kinds?.includes("Character") || !castRooms(W, "character_at").length)
    return "Adding NPCs requires a Character with a name and a character_at room relation.";
  if (castActions(W, "Character").length && !castTalk(W))
    return "Adding an NPC could give them another character’s actions. This shared action structure needs individual review.";
  return "";
}

function editCast(current) {
  const fresh = !current;
  let draft = W;
  let person = current || { kind: "Character", props: {} };
  const cast = W.entities.filter((e) => group(e) === "Cast");
  const blocker = castBlocker();
  const roster = cast.map((e, i) =>
    '<button type="button" data-cast="' + i + '" aria-pressed="' + (current === e) +
    '">' + esc(name(e)) + '</button>').join("");
  let body = '<div id="castList">' + roster +
    '<button type="button" id="newCast" aria-pressed="' + fresh + '"' +
    (blocker ? " disabled" : "") + '>+ Add NPC</button></div>';
  if (blocker) body += '<p>' + esc(blocker) + '</p>';
  if (fresh && blocker) {
    modal("Characters", body);
    return;
  }
  const apply = [];
  const props = W.kinds[person.kind].properties || {};
  let g = grammar ? JSON.parse(grammar) : null;
  body += '<div class="tag">' + esc(person.kind) + ' · ' +
    esc(current?.id || "New NPC") + '</div>';
  for (const [k, spec] of Object.entries(props).sort(([a], [b]) =>
    Number(b === "name") - Number(a === "name"))) {
    if (!["text", "bool"].includes(spec.type)) continue;
    const id = k === "name" ? "castName" : "castProp" + apply.length;
    const value = person.props?.[k] ?? spec.default ?? (spec.type === "bool" ? false : "");
    body += '<label class="field2">' + esc(title(k)) +
      (spec.type === "bool" ? '<select id="' + id + '"><option>' + value +
        '</option><option>' + !value + '</option></select>'
        : '<textarea id="' + id + '" rows="' + (k === "name" ? 1 : 3) + '">' +
          esc(value) + '</textarea>') + '</label>';
    apply.push(() => {
      const next = spec.type === "bool" ? $(id).value === "true" : $(id).value;
      if (next === value && !(fresh && k === "name")) return;
      if (spec.max_bytes && bytes(next) > spec.max_bytes)
        throw Error(title(k) + " exceeds " + spec.max_bytes + " bytes.");
      person.props ??= {};
      person.props[k] = next;
    });
  }
  if (g && Array.isArray(g.lexicon)) {
    const entry = g.lexicon.find((x) => x.entity === current?.id);
    if (!entry || (Array.isArray(entry.phrases) && entry.phrases.every((p) => typeof p === "string"))) {
      const aliases = entry?.phrases.join("\n") || "";
      body += '<label class="field2">Command names · one per line<textarea id="castAliases" rows="2" placeholder="Defaults to the new NPC’s name">' +
        esc(aliases) + '</textarea></label>';
      apply.push(() => {
        if (!fresh && $("castAliases").value === aliases) return;
        const phrases = $("castAliases").value.split("\n").map((s) => s.trim()).filter(Boolean);
        if (!phrases.length && fresh) phrases.push(person.props.name.trim().toLowerCase());
        if (!phrases.length) throw Error("Keep at least one command name.");
        if (entry) g.lexicon.find((x) => x.entity === person.id).phrases = phrases;
        else g.lexicon.push({ entity: person.id, phrases });
      });
    }
  }
  const links = fresh ? [{ rel: "character_at", to: focusRoom }]
    : draft.initial_relations.filter((r) => r.from === person.id);
  for (const link of links) {
    const targets = castRooms(W, link.rel);
    if (!targets.length || (!fresh && !targets.some((r) => r.id === link.to))) continue;
    const id = "castRoom" + apply.length;
    body += '<label class="field2">Starting room · ' + esc(title(link.rel)) +
      '<select id="' + id + '">' + targets.map((r) =>
        '<option value="' + esc(r.id) + '"' + (r.id === link.to ? " selected" : "") +
        '>' + esc(name(r)) + '</option>').join("") + '</select></label>';
    const index = draft.initial_relations.indexOf(link);
    apply.push(() => {
      if (fresh) draft.initial_relations.push({ ...link, from: person.id, to: $(id).value });
      else draft.initial_relations[index].to = $(id).value;
    });
  }
  const shared = castActions(W, person.kind);
  if (shared.length) body += '<p class="castSection">Shared actions for ' + esc(person.kind) +
    ' · ' + shared.map((a) => esc(title(a.id))).join(", ") + '</p>';
  const talk = person.kind === "Character" && castTalk(draft);
  const line = talk && !fresh && castReply(talk, person.id);
  if (talk && (fresh || line)) {
    body += '<label class="field2">Personal Talk reply<textarea id="castReply" required rows="3">' +
      esc(line?.text || "") + '</textarea></label>';
    apply.push(() => {
      const text = $("castReply").value;
      if (!text.trim()) throw Error("Write a personal reply.");
      if (line) castReply(castTalk(draft), person.id).text = text;
      else castTalk(draft).arms.unshift({
        when: { op: "not", item: { op: "entity_neq", a: "$person", b: person.id } },
        effects: [{ op: "emit", text }],
      });
    });
  } else if (talk) {
    body += "<p>Talk uses existing conditional replies. They remain unchanged.</p>";
  }
  const initialGrammar = JSON.stringify(g);
  modal("Characters", body, fresh ? "Create NPC" : "Apply", () => {
    // Rebuild on each attempt so retries never accumulate arms, links or aliases.
    draft = clone(W);
    g = grammar ? JSON.parse(grammar) : null;
    person = fresh ? { kind: "Character", props: {} }
      : draft.entities.find((e) => e.id === current.id);
    if (fresh) {
      const label = $("castName").value.trim();
      if (!label) throw Error("Enter a name.");
      const stem = label.toLowerCase().replace(/[^a-z0-9]+/g, "_").slice(0, 32);
      const base = /^[a-z]/.test(stem) ? stem : "npc_" + stem;
      person.id = base;
      for (let i = 2; ent(person.id); i++) person.id = base + "_" + i;
      draft.entities.push(person);
    }
    apply.forEach((fn) => fn());
    const next = JSON.stringify(g) === initialGrammar ? grammar : JSON.stringify(g);
    engine({ ...book, op: "check", grammar: next, presentation: present(roomArt) },
      enc.encode(JSON.stringify(draft)));
    if (next !== grammar || JSON.stringify(draft) !== JSON.stringify(W)) {
      record();
      W = draft;
      grammar = next;
    }
    selected = key("e", person.id);
    refresh();
    if (innerWidth <= 880) tab("right");
  });
  let changed = false;
  $("castList").closest("form").oninput = () => changed = true;
  $("castList").onclick = (event) => {
    const button = event.target.closest("button");
    if (!button || button.getAttribute("aria-pressed") === "true") return;
    if (changed && !confirm("Discard unapplied character edits?")) return;
    editCast(cast[button.dataset.cast]);
  };
}
$("characters").onclick = () => {
  const cast = W.entities.filter((e) => group(e) === "Cast");
  editCast(cast.find((e) => key("e", e.id) === selected) || cast[0]);
};

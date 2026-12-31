"use strict";
const seed = __SEED__,
  door = __DOOR__,
  licence = __LICENSE__;
const $ = (id) => document.getElementById(id),
  esc = (s) =>
    String(s ?? "").replace(
      /[&<>"']/g,
      (c) =>
        ({
          "&": "&amp;",
          "<": "&lt;",
          ">": "&gt;",
          '"': "&quot;",
          "'": "&#39;",
        })[c],
    ),
  title = (s) =>
    String(s)
      .replaceAll("_", " ")
      .replace(/\b\w/g, (x) => x.toUpperCase()),
  clone = structuredClone;
const paths = {
  room: "M3 7l9-5 9 5v10l-9 5-9-5zM3 7l9 5 9-5M12 12v10",
  door: "M5 21V4l12-2v19M2 21h20M13 12h1",
  user: "M8 8a4 4 0 1 0 8 0 4 4 0 1 0-8 0M4 21v-2a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v2",
  bolt: "M14 2L4 14h7l-1 8 10-12h-7z",
  flag: "M5 22V3q4-2 8 0t8 0v10q-4 2-8 0t-8 0",
  item: "M3 9h18v12H3zM6 9V4h12v5M3 14h18M11 14v2h2v-2",
  map: "M3 5l6-3 6 3 6-3v17l-6 3-6-3-6 3zM9 2v17M15 5v17",
  fit: "M3 9V3h6M15 3h6v6M21 15v6h-6M9 21H3v-6",
  open: "M2 19V4h7l3 3h9v3M2 20l3-9h18l-3 9z",
  save: "M12 3v12m-5-5 5 5 5-5M3 15v6h18v-6",
  undo: "M9 5L3 11l6 6M3 11h11q7 0 7 9",
  redo: "M15 5l6 6-6 6m6-6H10q-7 0-7 9",
  ok: "M5 12l5 5L20 6",
  plus: "M12 4v16M4 12h16",
  arrow: "M4 12h16m-6-6 6 6-6 6",
  sliders: "M3 6h4m4 0h10M7 4v4M3 12h12m4 0h2M15 10v4M3 18h4m4 0h10M7 16v4",
  about:
    "M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M9 9a3 3 0 1 1 5 2l-2 2v1M12 17h.01",
};
function icon(k) {
  return (
    '<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7" aria-hidden="true"><path d="' +
    paths[k] +
    '"/></svg>'
  );
}
for (let k of [
  "undo",
  "redo",
  "fit",
  "open",
  "save",
  "about",
  "add",
  "maplabel",
  "inspectHead",
])
  $(k).insertAdjacentHTML(
    "afterbegin",
    icon({ maplabel: "map", inspectHead: "sliders", add: "plus" }[k] || k),
  );
let W,
  original,
  source,
  selected,
  focusRoom,
  undo = [],
  redo = [],
  entries,
  rooms,
  edges,
  points = [],
  scale = 1,
  ox = 0,
  oy = 0,
  last = "",
  issues = [],
  timer,
  bindings = [],
  drag,
  viewTab = "map";
const bytes = (s) => new TextEncoder().encode(s).length;
function toast(s) {
  $("notice").textContent = s;
  clearTimeout(timer);
  timer = setTimeout(() => ($("notice").textContent = ""), 3200);
}
function tab(t) {
  viewTab = t;
  for (let id of ["left", "map", "right"])
    $(id).classList.toggle("show", t === id);
  if (t === "map") fit();
}
$("tabs").onclick = (e) => {
  if (e.target.dataset.tab) tab(e.target.dataset.tab);
};
function modal(label, body, ok, apply) {
  $("modal").innerHTML =
    "<form><h2>" +
    esc(label) +
    "</h2>" +
    body +
    '<p class="warn" role="alert"></p><div class="row"><button type="button" class="push" id="cancel">' +
    (ok ? "Cancel" : "Close") +
    "</button>" +
    (ok ? '<button class="primary">' + esc(ok) + "</button>" : "") +
    "</div></form>";
  $("cancel").onclick = () => $("modal").close();
  $("modal").querySelector("form").onsubmit = (e) => {
    e.preventDefault();
    try {
      if (apply) apply();
      $("modal").close();
    } catch (err) {
      $("modal").querySelector("[role=alert]").textContent = err.message;
    }
  };
  $("modal").showModal();
}
function parse(raw) {
  if (bytes(raw) > 8000000)
    throw Error("Please open a world smaller than 8 MB.");
  let level = 0,
    sets = [];
  for (let [t] of raw.matchAll(
    /"(?:[^"\\]|\\.)*"\s*:?|[{}\[\]]|-?\d+(?:\.\d+)?(?:[Ee][+-]?\d+)?/g,
  )) {
    if (t === "{" || t === "[") {
      if (++level > 120) throw Error("World nested too deeply.");
      sets.push(new Set());
    } else if (t === "}" || t === "]") {
      level--;
      sets.pop();
    } else if (t.endsWith(":")) {
      let key = JSON.parse(t.slice(0, -1));
      if (sets.at(-1)?.has(key)) throw Error("Duplicate JSON key: " + key);
      sets.at(-1)?.add(key);
    } else if (
      !t.startsWith('"') &&
      (!Number.isSafeInteger(+t) || /[.eE]/.test(t))
    )
      throw Error("This version only supports safe integer values.");
  }
  let w = JSON.parse(raw);
  // Core defaults an omitted list to empty. Explicit null is still invalid.
  if (w && typeof w === "object" && !Object.hasOwn(w, "initial_relations"))
    w.initial_relations = [];
  if (
    w?.schema_version !== "thinkbrain-core-exp-1" ||
    typeof w.world_id !== "string" ||
    !Array.isArray(w.entities) ||
    !Array.isArray(w.initial_relations) ||
    !w.kinds
  )
    throw Error("Choose a ThinkBrain Core exp-1 world JSON file.");
  for (let k of ["entities", "actions", "endings"]) {
    let ids = new Set();
    if (!Array.isArray(w[k] ?? [])) throw Error("Invalid " + k);
    for (let e of w[k] ?? []) {
      if (
        !e ||
        typeof e.id !== "string" ||
        ids.has(e.id) ||
        (k === "entities" &&
          (!Object.hasOwn(w.kinds, e.kind) ||
            ("props" in e &&
              (!e.props ||
                typeof e.props !== "object" ||
                Array.isArray(e.props)))))
      )
        throw Error("Unsupported or duplicate entry in " + k);
      ids.add(e.id);
    }
  }
  for (let r of w.initial_relations)
    if (!r || !["from", "to", "rel"].every((k) => typeof r[k] === "string"))
      throw Error("Unsupported relation.");
  return w;
}
function load(raw, meta, g, changed = false, presentation = null) {
  try {
    let w = parse(raw);
    if (
      W &&
      dirty() &&
      !confirm("Discard the current changes and open another world?")
    )
      return;
    roomArt = readArt(presentation, w);
    book = meta;
    grammar = g;
    baseline = changed ? "" : snapshot();
    W = w;
    flowMode = !W.entities.some(e => group(e) === "Rooms");
    $("tree").replaceChildren();
    source = raw;
    original = JSON.stringify(w);
    undo = [];
    redo = [];
    selected = null;
    focusRoom = null;
    last = "";
    $("search").value = "";
    refresh(true);
    tab("map");
  } catch (e) {
    modal("Could not open world", "<p>" + esc(e.message) + "</p>");
  }
}
function dirty() {
  return baseline !== snapshot() || original !== JSON.stringify(W);
}
function record(key = "") {
  if (!key || key !== last) {
    undo.push([clone(W), selected, focusRoom, roomArt]);
    if (undo.length > 40) undo.shift();
  }
  last = key;
  redo = [];
}
function historyStep(from, to) {
  if (!from.length) return;
  to.push([W, selected, focusRoom, roomArt]);
  [W, selected, focusRoom, roomArt] = from.pop();
  last = "";
  refresh(true);
}
$("undo").onclick = () => historyStep(undo, redo);
$("redo").onclick = () => historyStep(redo, undo);
function name(e) {
  return (
    (typeof e?.props?.name === "string" && e.props.name) ||
    title(e?.id || "Unknown")
  );
}
const key = (kind, id) => kind + ":" + id,
  ent = (id) => W.entities.find((e) => e.id === id),
  group = (e) =>
    /^(Room|Location)$/i.test(e.kind)
      ? "Rooms"
      : /^(Exit|Door)$/i.test(e.kind)
        ? "Passages"
        : /^(Character|Actor|Player|Keeper|NPC)$/i.test(e.kind)
          ? "Cast"
          : /^(Item|Evidence|Object)$/i.test(e.kind)
            ? "Objects"
            : "Other entities";
function index() {
  rooms = W.entities.filter((e) => group(e) === "Rooms");
  entries = [
    ...W.entities.map((e) => ({ e, g: group(e), k: key("e", e.id) })),
    ...(W.actions || []).map((e) => ({ e, g: "Actions", k: key("a", e.id) })),
    ...(W.endings || []).map((e) => ({ e, g: "Endings", k: key("z", e.id) })),
  ];
  edges = [];
  for (let { e, g } of entries)
    if (g === "Passages") {
      let rels = W.initial_relations.filter((r) => r.from === e.id),
        a = rels.find((r) => /_from$/.test(r.rel)),
        b = rels.find((r) => /_to$/.test(r.rel));
      if (a && b) edges.push({ e, a, b });
    }
  if (!entries.some((x) => x.k === selected))
    selected = rooms.length ? key("e", rooms[0].id) : entries[0]?.k;
  $("add").disabled = !rooms.length;
  $("add").title = "Add a room from " + name(ent(focusRoom || rooms[0]?.id));
  if (!rooms.some((e) => e.id === focusRoom)) focusRoom = rooms[0]?.id;
}
let icons = {
  Rooms: "room",
  Cast: "user",
  Objects: "item",
  Passages: "door",
  Actions: "bolt",
  Endings: "flag",
  "Other entities": "room",
};
function tree() {
  let q = $("search").value.toLowerCase(),
    opened = [...$("tree").querySelectorAll("details[open]")].map(
      (d) => d.dataset.g,
    ),
    init = !$("tree").children.length;
  $("tree").innerHTML =
    Object.keys(icons)
      .map((g) => {
        let arr = entries.filter(
          (x) =>
            x.g === g &&
            [x.e.id, name(x.e), x.e.kind, x.e.label, x.e.text]
              .join(" ")
              .toLowerCase()
              .includes(q),
        );
        if (!arr.length) return "";
        return (
          '<details data-g="' +
          g +
          '" ' +
          (q ||
          opened.includes(g) ||
          (init && ["Rooms", "Cast", "Objects"].includes(g)) ||
          arr.some((x) => x.k === selected)
            ? "open"
            : "") +
          "><summary>" +
          g +
          "<span>" +
          arr.length +
          "</span></summary>" +
          arr
            .map(
              (x) =>
                '<button class="entry plain ' +
                (selected === x.k ? "active" : "") +
                '" data-key="' +
                esc(x.k) +
                '" title="' +
                esc(x.e.id) +
                '">' +
                icon(icons[g]) +
                '<span class="cut">' +
                esc(name(x.e)) +
                "</span></button>",
            )
            .join("") +
          "</details>"
        );
      })
      .join("") || '<p class="panel muted">No matches</p>';
}
$("search").oninput = tree;
function select(k) {
  last = "";
  selected = k;
  let x = entries.find((x) => x.k === k);
  if (x?.g === "Rooms") focusRoom = x.e.id;
  $("add").title = "Add a room from " + name(ent(focusRoom));
  tree();
  inspect();
  if (innerWidth <= 880) tab("right");
}
document.addEventListener("click", (e) => {
  let b = e.target.closest("[data-key]");
  if (b) select(b.dataset.key);
});
function layout() {
  points = rooms.map((e, i) => {
    let loc =
      rooms.length >= 5 && W.world_id === "seed_vault"
        ? i < 5
          ? [
              [0, 0],
              [0, -207],
              [-242, 0],
              [242, 0],
              [0, 207],
            ][i]
          : [(Math.floor((i - 5) / 3) + 2) * 242, (((i - 5) % 3) - 1) * 207]
        : [
            (i % Math.ceil(Math.sqrt(rooms.length))) * 250,
            Math.floor(i / Math.ceil(Math.sqrt(rooms.length))) * 212,
          ];
    return { id: e.id, x: loc[0], y: loc[1] };
  });
}
function draw() {
  $("map").classList.toggle("flow", flowMode);
  $("map").setAttribute("aria-label", flowMode ? "Story flow" : "World map");
  $("maplabel").lastChild.textContent = flowMode ? "Story flow" : "World map";
  $("flowToggle").textContent = flowMode ? "World map" : "Story flow";
  $("flowToggle").disabled = !rooms.length;
  $("flowToggle").hidden = !rooms.length;
  $("flowNote").hidden = !flowMode;
  if (flowMode) return drawFlow();
  flowBounds = null;
  let paths = "",
    seen = new Set(),
    start = W.initial_relations.find(
      (r) =>
        ["keeper", "player"].includes(r.from) &&
        rooms.some((e) => e.id === r.to),
    )?.to;
  for (let { a, b } of edges) {
    let u = points.find((p) => p.id === a.to),
      v = points.find((p) => p.id === b.to);
    if (!u || !v || u === v) continue;
    let token = JSON.stringify([a.to, b.to].sort());
    if (seen.has(token)) continue;
    seen.add(token);
    let rev = edges.some((x) => x.a.to === b.to && x.b.to === a.to),
      dx = v.x - u.x,
      dy = v.y - u.y,
      f = 1 / Math.max(Math.abs(dx) / 99, Math.abs(dy) / 79),
      ln = Math.hypot(dx, dy);
    let sourceX = u.x + dx * f,
      sourceY = u.y + dy * f,
      targetX = v.x - dx * f,
      targetY = v.y - dy * f;
    paths +=
      '<path d="M' +
      sourceX +
      " " +
      sourceY +
      " L" +
      targetX +
      " " +
      targetY +
      '" stroke="#6c9a9a" stroke-width="2.3" marker-end="url(#arr)" ' +
      (rev ? 'marker-start="url(#arr)"' : "") +
      "/>";
  }
  $("stage").innerHTML =
    '<svg class="links" width="1" height="1"><defs><marker id="arr" orient="auto-start-reverse" markerWidth="6" markerHeight="6" refX="4" refY="3"><path fill="#8ed1be" d="M0 0L5 3L0 6Z"/></marker></defs>' +
    paths +
    "</svg>" +
    rooms
      .map((e, i) => {
        let point = points[i],
          n = edges.filter((x) => x.a.to === e.id).length;
        return (
          '<button class="node ' +
          (selected === key("e", e.id) ? "sel" : "") +
          '" style="left:' +
          point.x +
          "px;top:" +
          point.y +
          'px" data-key="' +
          esc(key("e", e.id)) +
          '">' +
          (e.id === start ? "<i>Start</i>" : "") +
          roomPic(e) +
          '<span class="cut">' +
          esc(name(e)) +
          "</span><small>" +
          n +
          " exit" +
          (n === 1 ? "" : "s") +
          "</small></button>"
        );
      })
      .join("");
}
function transform() {
  $("stage").style.transform =
    "translate(" + ox + "px," + oy + "px) scale(" + scale + ")";
  $("percent").textContent = Math.round(scale * 100) + "%";
}
function fit() {
  let m = $("map");
  if (!m.clientWidth) return;
  if (flowMode) return fitFlow(m);
  let xs = points.map((p) => p.x),
    ys = points.map((p) => p.y);
  if (!xs.length) return;
  let x = Math.min(...xs),
    y = Math.min(...ys),
    w = Math.max(...xs) - x,
    h = Math.max(...ys) - y;
  scale = Math.min(
    1.35,
    (m.clientWidth - 32) / (w + 190),
    (m.clientHeight - 137) / (h + 151),
  );
  scale = Math.max(0.08, scale);
  ox = m.clientWidth / 2 - (x + w / 2) * scale;
  oy = m.clientHeight / 2 - (y + h / 2) * scale;
  transform();
}
function zoom(f, x = $("map").clientWidth / 2, y = $("map").clientHeight / 2) {
  let n = Math.min(2.4, Math.max(0.08, scale * f));
  ox = x + ((ox - x) * n) / scale;
  oy = y + ((oy - y) * n) / scale;
  scale = n;
  transform();
}
$("minus").onclick = () => zoom(0.84);
$("plus").onclick = () => zoom(1.2);
$("fit").onclick = fit;
new ResizeObserver(fit).observe($("map"));
$("map").onwheel = (e) => {
  e.preventDefault();
  let r = $("map").getBoundingClientRect();
  zoom(e.deltaY < 0 ? 1.12 : 0.89, e.clientX - r.left, e.clientY - r.top);
};
$("map").onpointerdown = (e) => {
  if (e.target.closest("button,.tools,#zoom")) return;
  drag = [e.clientX - ox, e.clientY - oy];
  $("map").setPointerCapture(e.pointerId);
};
$("map").onpointermove = (e) => {
  if (drag) {
    ox = e.clientX - drag[0];
    oy = e.clientY - drag[1];
    transform();
  }
};
$("map").onlostpointercapture =
  $("map").onpointerup =
  $("map").onpointercancel =
    () => (drag = null);
function field(obj, k, label, limit, choices) {
  let i = bindings.length;
  bindings.push({ obj, k, limit });
  let val = obj[k],
    options = choices || (typeof val === "boolean" ? [true, false] : null);
  return (
    '<label class="field">' +
    (limit
      ? '<small id="cnt' + i + '">' + bytes(val) + " / " + limit + " B</small>"
      : "") +
    esc(label) +
    (options
      ? '<select data-i="' +
        i +
        '">' +
        options
          .map(
            (v) =>
              '<option value="' +
              esc(v) +
              '" ' +
              (v === val ? "selected" : "") +
              ">" +
              esc(choices ? name(ent(v)) : String(v)) +
              "</option>",
          )
          .join("") +
        "</select>"
      : /name|label|title/i.test(k)
        ? '<input data-i="' + i + '" value="' + esc(val) + '">'
        : '<textarea data-i="' + i + '">' + esc(val) + "</textarea>") +
    "</label>"
  );
}
function inspect() {
  draw();
  bindings = [];
  let x = entries.find((x) => x.k === selected);
  $("right").scrollTop = 0;
  if (!x) {
    $("fields").textContent = "Choose a world entry.";
    return;
  }
  let { e, g } = x,
    h =
      '<div class="tag">' +
      esc(e.kind || g) +
      '</div><h2 id="heading">' +
      esc(name(e)) +
      '</h2><span class="id">' +
      esc(e.id) +
      "</span>";
  if (g === "Rooms") h += artButton(e);
  if (x.k.startsWith("e:")) {
    for (let [k, val] of Object.entries(e.props || {}).sort(
      ([a], [b]) => Number(b === "name") - Number(a === "name"),
    )) {
      let spec = W.kinds[e.kind]?.properties?.[k];
      if (
        typeof val === "boolean" ||
        (typeof val === "string" && spec?.type === "text")
      )
        h += field(e.props, k, title(k), spec?.max_bytes);
    }
    for (let r of W.initial_relations.filter((r) => r.from === e.id)) {
      let targets = rooms.filter((t) =>
        W.relations?.[r.rel]?.to_kinds?.includes(t.kind),
      );
      if (targets.some((t) => t.id === r.to))
        h += field(
          r,
          "to",
          title(r.rel),
          null,
          targets.map((t) => t.id),
        );
    }
    if (g === "Rooms") {
      let out = edges.filter((z) => z.a.to === e.id);
      h +=
        '<hr><div class="row"><span class="label">Exits · ' +
        out.length +
        '</span><button id="link" class="plain push short">+ Link</button></div>';
      for (let z of out)
        h +=
          '<button class="edge plain" data-key="' +
          esc(key("e", z.e.id)) +
          '">' +
          icon("arrow") +
          '<span class="cut">' +
          esc(name(ent(z.b.to))) +
          '</span><small class="cut">' +
          esc(name(z.e)) +
          "</small></button>";
      let here = W.initial_relations
        .filter((r) => r.to === e.id)
        .map((r) => ent(r.from))
        .filter((t) => t && group(t) !== "Passages");
      if (here.length)
        h +=
          '<hr><div class="label">Initially here</div>' +
          here
            .map(
              (t) =>
                '<button class="edge plain" data-key="' +
                esc(key("e", t.id)) +
                '">' +
                icon(icons[group(t)]) +
                esc(name(t)) +
                "</button>",
            )
            .join("");
    }
    if (typeof authoringEntitySection === "function") {
      h += authoringEntitySection(e, g);
    }
  } else {
    if (flowMode && flowBounds) {
      const related = flowBounds.links.filter(l => l.from.k === x.k || l.to.k === x.k);
      if (related.length) h += '<div class="flowRelated">' + related.map(l => {
        const incoming = l.to.k === x.k, other = incoming ? l.from : l.to;
        if (!other.index) return "<small>Matches the initial state</small>";
        return '<button data-key="' + esc(other.k) + '">' +
          (incoming ? "From " : "To ") + esc(other.label) +
          '<small>' + esc(l.reason) + '</small></button>';
      }).join("") + "</div>";
    }
    if (typeof e.label === "string") h += field(e, "label", "Action label");
    if (typeof e.text === "string") h += field(e, "text", "Ending text");
    let n = 0;
    function walk(v) {
      if (!v || typeof v !== "object") return;
      if (v.op === "emit" && typeof v.text === "string")
        h += field(v, "text", "Response " + ++n);
      Object.values(v).forEach(walk);
    }
    walk(e.rules);
    if (x.k.startsWith("a:") && typeof authoringActionSection === "function") {
      h += authoringActionSection(e);
    }
    if (x.k.startsWith("z:") && typeof authoringEndingSection === "function") {
      h += authoringEndingSection(e);
    }
    if (x.k.startsWith("a:") && typeof audioCuesSection === "function") {
      h += audioCuesSection(e);
    }
    h += '<p class="muted">Keep the original {placeholders} in story text.</p>';
  }
  h +=
    '<hr><details style="margin:0"><summary>Source preview</summary><pre id="raw">' +
    esc(JSON.stringify(e, null, 2)) +
    "</pre></details>";
  $("fields").innerHTML = h;
  if ($("chooseArt")) $("chooseArt").onclick = () => pickArt(e);
  if ($("link")) $("link").onclick = () => addRoom(true);
  if (typeof wireAuthoringInspector === "function") wireAuthoringInspector(x);
  if (x.k.startsWith("a:") && typeof wireAudioCues === "function") wireAudioCues(e);
}
$("fields").oninput = (ev) => {
  let el = ev.target;
  if (!el.hasAttribute("data-i")) return;
  let i = el.dataset.i,
    { obj, k, limit } = bindings[i];
  record(selected + "#" + i);
  obj[k] = typeof obj[k] === "boolean" ? el.value === "true" : el.value;
  if (limit) {
    $("cnt" + i).textContent = bytes(el.value) + " / " + limit + " B";
    el.classList.toggle("bad", bytes(el.value) > limit);
  }
  let x = entries.find((x) => x.k === selected);
  $("heading").textContent = name(x.e);
  $("raw").textContent = JSON.stringify(x.e, null, 2);
  index();
  tree();
  draw();
  status();
};
$("fields").onfocusout = () => (last = "");
function status() {
  issues = [];
  let ids = new Set(W.entities.map((e) => e.id));
  for (let r of W.initial_relations)
    if (!ids.has(r.to) || !ids.has(r.from))
      issues.push("Unknown endpoint on " + r.rel + " from " + r.from);
  for (let e of W.entities)
    for (let [k, v] of Object.entries(e.props || {})) {
      let max = W.kinds[e.kind]?.properties?.[k]?.max_bytes;
      if (max && bytes(v) > max)
        issues.push(e.id + " · " + k + " exceeds " + max + " bytes");
    }
  let seen = new Set();
  for (let z of edges) {
    let k = JSON.stringify([z.a.to, name(z.e)]);
    if (seen.has(k)) issues.push("Duplicate passage name in " + z.a.to);
    seen.add(k);
  }
  $("world").textContent = book.title + " ▾";
  $("undo").disabled = !undo.length;
  $("redo").disabled = !redo.length;
  $("saveState").textContent = dirty() ? "• Edited" : "";
  $("check").classList.toggle("warn", !!issues.length);
  $("check").innerHTML = issues.length
    ? issues.length + " map or text warning(s)"
    : icon("ok") + "Check package";
  $("stats").textContent =
    rooms.length +
    " rooms · " +
    edges.length +
    " exits · " +
    (W.actions || []).length +
    " actions";
}
function refresh(reflow = false) {
  index();
  if (reflow) layout();
  tree();
  inspect();
  status();
  if (reflow) fit();
}
function addRoom(link) {
  let src = ent(focusRoom),
    ex = edges.find((z) => z.a.to === focusRoom) || edges[0];
  if (
    !src ||
    !ex ||
    !["Exit", "Door"].includes(ex.e.kind) ||
    !["Room", "Location"].includes(src.kind) ||
    !["exit_from", "door_from"].includes(ex.a.rel) ||
    !["exit_to", "door_to"].includes(ex.b.rel)
  ) {
    modal(
      "Unsupported map",
      "<p>Adding routes requires an existing Exit or Door using the standard from/to relations.</p>",
    );
    return;
  }
  let desc = Object.hasOwn(src.props || {}, "summary")
    ? "summary"
    : "description";
  modal(
    link ? "Link rooms" : "Add a room",
    "<p>From <strong>" +
      esc(name(src)) +
      "</strong></p>" +
      (link
        ? '<label class="field">Destination<select id="dest">' +
          rooms
            .filter((t) => t !== src)
            .map(
              (t) =>
                '<option value="' +
                esc(t.id) +
                '">' +
                esc(name(t)) +
                "</option>",
            )
            .join("") +
          "</select></label>"
        : '<label class="field">Room name<input id="rn" required placeholder="Reading Room"></label>') +
      '<label class="field">Exit name<input id="go" required placeholder="Upstairs"></label><label class="field">Return exit (optional)<input id="back" placeholder="Downstairs"></label><p class="muted">Adds initial links. Check movement rules and any separate text grammar before playing.</p>',
    link ? "Link rooms" : "Create room",
    () => {
      let go = $("go").value.trim(),
        back = $("back").value.trim(),
        rn = link ? "" : $("rn").value.trim();
      if (!go || (!link && !rn) || (link && !$("dest").value))
        throw Error("Please complete the required fields.");
      let allocated = new Set(W.entities.map((e) => e.id));
      function unique(s) {
        let stem = s
          .toLowerCase()
          .replace(/[^a-z0-9]+/g, "_")
          .replace(/_+$/, "")
          .slice(0, 32);
        if (!/^[a-z]/.test(stem)) stem = "room_" + stem;
        let id = stem,
          i = 2;
        while (allocated.has(id)) id = stem + "_" + i++;
        allocated.add(id);
        return id;
      }
      let dest = link ? $("dest").value : unique(rn);
      function check(a, b) {
        if (
          edges.some(
            (z) => z.a.to === a && name(z.e).toLowerCase() === b.toLowerCase(),
          )
        )
          throw Error("An exit with this name already exists.");
      }
      check(src.id, go);
      if (back) check(dest, back);
      record();
      if (!link) {
        let props = { name: rn };
        if (W.kinds[src.kind].properties?.[desc]?.type === "text")
          props[desc] = "";
        W.entities.push({ id: dest, kind: src.kind, props });
      }
      function make(a, b, n) {
        let id = unique(a + "_" + n);
        let props = { name: n };
        if (ex.e.kind === "Door") {
          for (let attr of ["locked", "hidden"])
            if (W.kinds.Door.properties?.[attr]?.type === "bool")
              props[attr] = false;
        }
        W.entities.push({ id, kind: ex.e.kind, props });
        W.initial_relations.push(
          { from: id, rel: ex.a.rel, to: a },
          { from: id, rel: ex.b.rel, to: b },
        );
      }
      make(src.id, dest, go);
      if (back) make(dest, src.id, back);
      selected = key("e", dest);
      focusRoom = dest;
      refresh(true);
      toast(link ? "Passage added" : "Room created");
    },
  );
}
$("add").onclick = () => addRoom(false);

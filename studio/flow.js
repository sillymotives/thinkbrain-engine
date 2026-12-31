// Static authoring aid. Never execute or rewrite the world to draw a link.
let flowMode = false, flowBounds = null;

function storyFlow(world) {
  const nodes = [{ k: "", type: "Origin", label: "Start", depth: 0 }];
  const links = [], readers = new Map(), pairs = new Set();
  const entities = new Map(world.entities.map(e => [e.id, e]));
  let limited = false;

  // Recognise direct conditions only. Unknowns cannot establish a start link.
  function test(p, node) {
    if (!p || p.op === "true") return true;
    if (p.op === "false") return false;
    if (p.op === "and" || p.op === "or") {
      const parts = (p.items || []).map(item => test(item, node));
      const any = p.op === "or";
      return parts.includes(any) ? any : parts.includes(null) ? null : !any;
    }
    if (p.op !== "prop_eq" && p.op !== "prop_cmp") return null;
    const e = entities.get(p.entity);
    if (!e) return null;
    const value = e.props?.[p.prop] ?? world.kinds[e.kind]?.properties?.[p.prop]?.default;
    const id = JSON.stringify([p.entity, p.prop]);
    if (!readers.has(id)) readers.set(id, []);
    const matches = v => {
      if (p.op === "prop_eq") return v === p.value;
      if (!Number.isSafeInteger(v) || !Number.isSafeInteger(p.value)) return null;
      return new Map([["lt", v < p.value], ["le", v <= p.value],
        ["gt", v > p.value], ["ge", v >= p.value]]).get(p.cmp) ?? null;
    };
    readers.get(id).push({ node, matches });
    return value === undefined ? null : matches(value);
  }

  function connect(from, to, reason) {
    const id = from.index + ":" + to.index;
    if (pairs.has(id)) return;
    if (links.length >= 1500) { limited = true; return; }
    pairs.add(id);
    links.push({ from, to, reason });
    from.next.push(to);
  }
  nodes[0].index = 0;
  nodes[0].next = [];
  for (const [kind, list] of [["a", world.actions], ["z", world.endings]]) {
    for (const entry of list || []) {
      const ending = kind === "z";
      const node = {
        index: nodes.length, k: key(kind, entry.id), entry, next: [],
        type: ending ? "Ending" : "Action",
        label: entry.label || title(entry.id),
      };
      nodes.push(node);
      const condition = ending ? entry.when : entry.allow_when;
      if (test(condition, node) === true && !Object.keys(entry.params || {}).length)
        connect(nodes[0], node, "Initial conditions match");
    }
  }
  // Cap fan-out and comparisons even when many actions share a single flag.
  let comparisons = 0;
  function effects(list, from) {
    for (const effect of list || []) {
      if (limited) return;
      if (effect.op === "first_match") {
        for (const arm of effect.arms || []) effects(arm.effects, from);
        effects(effect.else, from);
      } else if (effect.op === "set_prop") {
        const id = JSON.stringify([effect.entity, effect.prop]);
        for (const { node, matches } of readers.get(id) || []) {
          if (++comparisons > 25000 || links.length >= 1500) {
            limited = true;
            return;
          }
          if (matches(effect.value))
            connect(from, node, title(effect.prop) + " = " + String(effect.value));
        }
      }
    }
  }
  for (const node of nodes) {
    for (const rule of node.entry?.rules || []) effects(rule.effects, node);
  }

  // Breadth-first layers keep cycles finite. Keep unmatched entries visible.
  const queue = [nodes[0]];
  for (const from of queue) {
    for (const to of from.next) {
      if (to.depth !== undefined) continue;
      to.depth = from.depth + 1;
      queue.push(to);
    }
  }
  let last = 0;
  for (const node of nodes) {
    if (node.type === "Action") last = Math.max(last, node.depth ?? 1);
  }
  const columns = new Map();
  for (const node of nodes) {
    const depth = node.type === "Ending" ? last + 1 : node.depth ?? 1;
    if (!columns.has(depth)) columns.set(depth, []);
    columns.get(depth).push(node);
  }
  let height = 0;
  for (const [depth, column] of columns) {
    height = Math.max(height, column.length * 98);
    column.forEach((node, i) => {
      node.x = depth * 246 + (depth ? 0 : 42);
      node.y = (i - (column.length - 1) / 2) * 98;
    });
  }
  return { nodes, links, limited, width: Math.max(184, columns.size * 246 - 144), height };
}

function drawFlow() {
  const graph = storyFlow(W);
  const resize = graph.width !== flowBounds?.width || graph.height !== flowBounds?.height;
  flowBounds = graph;
  if (resize) fit();
  $("flowNote").textContent = graph.limited ? "Link limit reached · partial chart" :
    graph.nodes.length === 1 ? "Add an action or ending to begin" :
    !graph.links.length ? "No direct property links inferred · Use Playtest to explore" :
    "Arrows show possible condition matches · Playtest to verify";
  const paths = graph.links.map(({ from, to, reason }) => {
    const active = from.k === selected || to.k === selected;
    const x = from.x + (from.index ? 92 : 50), y = from.y;
    const u = to.x - 92, v = to.y;
    let d;
    if (u > x && u - x < 246) {
      d = `M${x} ${y} C${x+36} ${y} ${u-36} ${v} ${u} ${v}`;
    } else if (from.x === to.x) {
      d = `M${x} ${y-10} C${x+38} ${y-28} ${x+38} ${v+28} ${x} ${v+10}`;
    } else {
      const top = -graph.height / 2 - 12;
      const a = from.x + 110, b = u - 18;
      d = `M${x} ${y} H${a} V${top} H${b} V${v} H${u}`;
    }
    return `<path d="${d}" class="${active ? "hot" : ""}" marker-end="url(#flowArrow)"><title>${esc(reason)}</title></path>`;
  });
  $("stage").innerHTML =
    '<svg class="links flowLinks" width="1" height="1" aria-hidden="true"><defs><marker id="flowArrow" orient="auto" markerWidth="6" markerHeight="6" refX="5" refY="3"><path fill="#72ddc0" d="M0 0L6 3L0 6Z"/></marker></defs>' +
    paths.join("") + "</svg>" + graph.nodes.map(n => {
      const style = `left:${n.x}px;top:${n.y}px`;
      if (!n.index) return `<span class="flowStart" style="${style}">Start</span>`;
      const label = esc(n.label);
      return `<button class="flowCard ${n.type}" style="${style}" data-key="${esc(n.k)}"
        aria-pressed="${selected === n.k}" title="${label}">
        <small>${n.type}${n.depth === undefined ? " · Untraced" : ""}</small>
        <span>${label}</span></button>`;
    }).join("");
}

function fitFlow(m) {
  if (!flowBounds) return;
  const { width, height } = flowBounds;
  scale = Math.max(0.08, Math.min(1.25, (m.clientWidth - 36) / width,
    (m.clientHeight - 154) / (height + 28)));
  ox = m.clientWidth / 2 - (width / 2 - 8) * scale;
  oy = m.clientHeight / 2 + 8;
  transform();
}

$("flowToggle").onclick = () => {
  flowMode = !flowMode;
  inspect();
  fit();
};

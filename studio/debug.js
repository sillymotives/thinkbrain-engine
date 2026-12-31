// ThinkBrain Studio · Playtest Debugger, Snapshot Checkpoints, Story Linter & Script Export (STUDIO-008).
// Uses thinkbrain-core's native inspect_debug() and snapshot export/restore inside WASM.
let playCheckpoints = [];
let playDebugOpen = false;

function resetPlayDebugState() {
  playCheckpoints = [];
  playDebugOpen = false;
}

function renderPlayDebugPanelContent() {
  let dbg;
  try {
    dbg = engine({ op: "play_debug" });
  } catch (err) {
    return '<p class="warn">' + esc(err.message) + "</p>";
  }
  const rels = [];
  for (const [relName, pairs] of Object.entries(dbg.mutable_rels || {})) {
    for (const pair of pairs || []) {
      const f = ent(pair[0]);
      const t = ent(pair[1]);
      rels.push(
        "<li><code>" +
          esc(relName) +
          "</code>: " +
          esc(f ? name(f) : pair[0]) +
          " → <strong>" +
          esc(t ? name(t) : pair[1]) +
          "</strong></li>",
      );
    }
  }
  const propRows = [];
  for (const [entId, pmap] of Object.entries(dbg.props || {})) {
    const interesting = Object.entries(pmap || {}).filter(
      ([k]) => k !== "name" && k !== "description" && k !== "summary",
    );
    if (!interesting.length) continue;
    const eObj = ent(entId);
    propRows.push(
      "<li><strong>" +
        esc(eObj ? name(eObj) : entId) +
        "</strong>: " +
        interesting.map(([k, v]) => "<code>" + esc(k) + "=" + esc(JSON.stringify(v)) + "</code>").join(", ") +
        "</li>",
    );
  }
  return (
    '<div class="debug-meta">Step <b>' +
    esc(dbg.step) +
    "</b> · RNG <code>" +
    esc(dbg.rng_seed) +
    "/" +
    esc(dbg.rng_state) +
    "</code> · Digest <code>" +
    esc(String(dbg.world_digest || "").slice(0, 12)) +
    "…</code>" +
    (dbg.ended ? " · Ended: <b>" + esc(dbg.ended) + "</b>" : "") +
    "</div>" +
    '<div class="debug-col"><strong>Live state flags &amp; properties</strong><ul>' +
    (propRows.join("") || '<li class="muted">(no custom state properties)</li>') +
    "</ul></div>" +
    '<div class="debug-col"><strong>Live mutable relations</strong><ul>' +
    (rels.join("") || '<li class="muted">(none)</li>') +
    "</ul></div>"
  );
}

function renderPlayDebugToolbarHtml() {
  const cpButtons = playCheckpoints
    .map(
      (cp, idx) =>
        '<button type="button" class="short" data-restore-cp="' +
        idx +
        '" title="Restore Turn ' +
        esc(cp.step) +
        '">↺ ' +
        esc(cp.label) +
        "</button>",
    )
    .join("");
  return (
    '<div class="debug-bar">' +
    '<button type="button" id="playDebugToggle" class="short">' +
    (playDebugOpen ? "▾ Hide State" : "▸ Inspect State") +
    "</button>" +
    '<button type="button" id="playSaveCpBtn" class="short">⚑ Save checkpoint</button>' +
    cpButtons +
    "</div>" +
    '<div id="playDebugPane" class="debug-pane" style="' +
    (playDebugOpen ? "" : "display:none") +
    '">' +
    (playDebugOpen ? renderPlayDebugPanelContent() : "") +
    "</div>"
  );
}

function wirePlayDebug(renderPlayFn) {
  const toggleBtn = $("playDebugToggle");
  if (toggleBtn) {
    toggleBtn.onclick = () => {
      playDebugOpen = !playDebugOpen;
      toggleBtn.textContent = playDebugOpen ? "▾ Hide State" : "▸ Inspect State";
      const pane = $("playDebugPane");
      if (pane) {
        pane.style.display = playDebugOpen ? "" : "none";
        if (playDebugOpen) pane.innerHTML = renderPlayDebugPanelContent();
      }
    };
  }
  const saveCpBtn = $("playSaveCpBtn");
  if (saveCpBtn) {
    saveCpBtn.onclick = () => {
      try {
        const cp = engine({ op: "play_checkpoint" });
        const label = "T" + cp.step + " (#" + (playCheckpoints.length + 1) + ")";
        playCheckpoints.push({ label, step: cp.step, snapshot: cp.snapshot });
        if (playCheckpoints.length > 8) playCheckpoints.shift();
        toast("Saved test checkpoint " + label);
        // Refresh debug toolbar in-place without advancing turns
        const bar = document.querySelector(".debug-bar");
        if (bar) {
          bar.outerHTML = renderPlayDebugToolbarHtml().split('<div id="playDebugPane"')[0];
          wirePlayDebug(renderPlayFn);
        }
      } catch (err) {
        toast("Checkpoint failed: " + err.message);
      }
    };
  }
  $("modal")
    .querySelectorAll("[data-restore-cp]")
    .forEach((btn) => {
      btn.onclick = () => {
        const cp = playCheckpoints[Number(btn.dataset.restoreCp)];
        if (!cp) return;
        try {
          const restored = engine({ op: "play_restore" }, enc.encode(cp.snapshot));
          toast("Restored checkpoint " + cp.label);
          renderPlayFn(restored);
        } catch (err) {
          fail(err);
        }
      };
    });
}

function runStoryLinter(checkResp) {
  const warnings = [];
  const infos = [];

  // 1. Audio cue audit from Rust package verifier
  const audit = checkResp?.audio_cue_audit;
  if (audit) {
    if (audit.missing_ids?.length) {
      warnings.push("Missing bundled audio for referenced cue(s): " + audit.missing_ids.join(", "));
    }
    if (audit.unused_ids?.length) {
      infos.push("Unused bundled audio clip(s): " + audit.unused_ids.join(", "));
    }
  }

  // 2. Reachability BFS from starting room across directed map exits
  const player = typeof detectPlayerEntity === "function" ? detectPlayerEntity() : null;
  const startRel = player
    ? W.initial_relations.find((r) => r.from === player.id && rooms.some((rm) => rm.id === r.to))
    : null;
  if (startRel && rooms.length > 1) {
    const visited = new Set([startRel.to]);
    const queue = [startRel.to];
    while (queue.length) {
      const cur = queue.shift();
      for (const z of edges) {
        if (z.a.to === cur && !visited.has(z.b.to)) {
          visited.add(z.b.to);
          queue.push(z.b.to);
        }
      }
    }
    const unreachable = rooms.filter((r) => !visited.has(r.id));
    if (unreachable.length) {
      warnings.push(
        "Unreachable room(s) from " +
          name(ent(startRel.to)) +
          ": " +
          unreachable.map((r) => name(r)).join(", "),
      );
    }
    // Dead-end rooms (no outgoing exits and not targeted by an ending)
    const endingRoomText = JSON.stringify(W.endings || []);
    const deadEnds = rooms.filter(
      (r) => !edges.some((z) => z.a.to === r.id) && !endingRoomText.includes('"' + r.id + '"'),
    );
    if (deadEnds.length) {
      infos.push("Dead-end room(s) with 0 outgoing exits: " + deadEnds.map((r) => name(r)).join(", "));
    }
  }

  // 3. Unrouted zero-param actions when text grammar is active
  if (grammar) {
    try {
      const g = JSON.parse(grammar);
      const routed = new Set([
        ...(g.routes || []).map((r) => r.action_id),
        ...(g.patterns || []).map((p) => p.action_id),
      ]);
      const unrouted = (W.actions || []).filter(
        (a) => Object.keys(a.params || {}).length === 0 && !routed.has(a.id),
      );
      if (unrouted.length) {
        infos.push(
          "Action(s) without a free-text command route: " +
            unrouted
              .slice(0, 8)
              .map((a) => a.id)
              .join(", ") +
            (unrouted.length > 8 ? " (+" + (unrouted.length - 8) + " more)" : ""),
        );
      }
    } catch (_) {}
  }

  return { warnings, infos };
}

function buildStoryScriptMarkdown() {
  const out = [];
  out.push("# " + (book?.title || W.world_id) + " — Proofreading & Voice Script");
  out.push("");
  out.push("- **World ID:** `" + W.world_id + "`");
  out.push("- **Version:** " + (book?.version || "0.1.0") + " · **Tier:** " + (book?.tier || "conservative"));
  out.push("- **Rooms:** " + rooms.length + " · **Actions:** " + (W.actions || []).length + " · **Endings:** " + (W.endings || []).length);
  out.push("");
  out.push("## Rooms");
  for (const r of rooms) {
    out.push("### " + name(r) + " (`" + r.id + "`)");
    const desc = r.props?.description || r.props?.summary || "";
    if (desc) out.push(desc);
    out.push("");
  }
  out.push("## Actions, Dialogue & Audio Cues");
  for (const act of W.actions || []) {
    out.push("### " + (act.label || act.id) + " (`" + act.id + "`)");
    function walk(node) {
      if (!node || typeof node !== "object") return;
      if (node.op === "emit" && typeof node.text === "string") {
        out.push("> " + node.text);
      } else if (node.op === "emit_cue") {
        out.push(
          "- **[AUDIO · " +
            (node.channel || "voice").toUpperCase() +
            " · `" +
            (node.asset_id || "?") +
            "`]** " +
            (node.alt_text || ""),
        );
      }
      if (Array.isArray(node)) node.forEach(walk);
      else Object.values(node).forEach(walk);
    }
    walk(act.rules);
    out.push("");
  }
  if ((W.endings || []).length) {
    out.push("## Endings");
    for (const z of W.endings) {
      out.push("### " + z.id);
      if (z.text) out.push("> " + z.text);
      out.push("");
    }
  }
  return out.join("\n");
}

// Run only from package verification or the offline compatibility suite.
// Each choice starts from the same Rust snapshot, independent of UI history.
function probeOpening(render = false) {
  const initial = pack("play");
  try {
    if (render) renderPlay(initial);
    const choices = initial.view.ended ? [] : initial.view.affordances;
    const turns = [], refused = [];
    const snapshot = choices.length ? enc.encode(engine({ op: "play_checkpoint" }).snapshot) : null;
    for (const [index, choice] of choices.entries()) {
      if (index) engine({ op: "play_restore" }, snapshot);
      const after = engine({ op: "turn", index });
      if (Number(after.view.step) <= Number(initial.view.step))
        refused.push(choice.label || choice.action_id);
      if (render) turns.push(after);
    }
    return { initial, turns, refused, count: choices.length,
      advanced: choices.length - refused.length };
  } finally {
    engine({ op: "close" });
  }
}

function renderCheckReportModal(r) {
  const lint = runStoryLinter(r);
  const tierLimit = book.tier === "workshop-large" ? 2 * 1024 * 1024 : 256 * 1024;
  const worldPct = Math.min(100, Math.round(((r.world_bytes || 0) / tierLimit) * 100));
  const audioPct = Math.min(100, Math.round(((r.audio_bytes || 0) / (24 * 1024 * 1024)) * 100));
  const allWarnings = [...issues, ...lint.warnings];
  modal(
    "Package verified & Story Linter",
    "<p>Unsigned draft · <strong>" +
      r.bytes.toLocaleString() +
      " bytes</strong> · Core digest <code>" +
      esc(String(r.world_digest || "").slice(0, 12)) +
      "…</code></p>" +
      '<div class="audio-budget">' +
      "<div>World JSON: <strong>" +
      formatBytes(r.world_bytes || 0) +
      " / " +
      formatBytes(tierLimit) +
      "</strong> (" +
      worldPct +
      "% of " +
      esc(book.tier) +
      ")</div>" +
      (r.grammar_bytes
        ? "<div>Grammar JSON: <strong>" + formatBytes(r.grammar_bytes) + " / 512.0 KiB</strong></div>"
        : "") +
      "<div>Audio payload: <strong>" +
      formatBytes(r.audio_bytes || 0) +
      " / 24.00 MiB</strong> (" +
      audioPct +
      "%)</div></div>" +
      '<button type="button" id="probeOpening">Test opening choices</button>' +
      '<p id="openingReport" role="status"></p>' +
      (allWarnings.length
        ? "<h3>Warnings (" +
          allWarnings.length +
          ")</h3>" +
          allWarnings.map((w) => '<p class="warn">⚠ ' + esc(w) + "</p>").join("")
        : '<p style="color:var(--hi)">✓ Zero structural or audio-cue errors.</p>') +
      (lint.infos.length
        ? "<h3>Notes (" +
          lint.infos.length +
          ")</h3>" +
          lint.infos.map((n) => '<p class="muted">• ' + esc(n) + "</p>").join("")
        : "") +
      '<div class="row" style="margin-top:12px"><button type="button" id="exportScriptBtn">⬇ Export proofreading &amp; voice script (.md)</button></div>',
  );
  $("probeOpening").onclick = () => {
    const report = $("openingReport");
    try {
      const { initial, count, advanced, refused } = probeOpening();
      report.className = advanced || initial.view.ended ? "" : "warn";
      report.textContent = initial.view.ended ? "The adventure opens at an ending." :
        !count ? "No opening choices. Check text commands in Playtest." :
        advanced + " of " + count + " opening choices advanced a turn." +
        (refused.length ? " No turn taken for " + refused.join(", ") + "." : "");
    } catch (error) {
      report.className = "warn";
      report.textContent = "Opening test failed. " + error.message;
    }
  };
  if ($("exportScriptBtn")) {
    $("exportScriptBtn").onclick = () => {
      download((book.id || "adventure") + "-script.md", enc.encode(buildStoryScriptMarkdown()));
      toast("Downloaded proofreading & voice script (.md)");
    };
  }
}

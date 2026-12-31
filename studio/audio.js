// ThinkBrain Studio · Audio Library workspace and MediaCue authoring (AUDIO-001D).
// Stores raw audio bytes inside WASM AUDIO_STORE so unchanged assets round-trip
// byte-for-byte on export without inflating JavaScript JSON state.
let audioCatalog = [];
let audioBudget = { used_bytes: 0, max_bytes: 24 * 1024 * 1024, count: 0, max_count: 64 };
let audioRevision = 0;
let previewAudioEl = null;
let previewAudioUrl = null;

function syncAudioState(resp, markEdited = false) {
  if (Array.isArray(resp?.audio_assets)) audioCatalog = resp.audio_assets;
  if (resp?.audio_budget) audioBudget = resp.audio_budget;
  if (markEdited) audioRevision += 1;
}

function clearAudioStore() {
  stopAudioPreview();
  const r = engine({ op: "audio_clear" });
  syncAudioState(r, false);
  audioRevision = 0;
}

function stopAudioPreview() {
  if (previewAudioEl) {
    try {
      previewAudioEl.pause();
      previewAudioEl.removeAttribute("src");
    } catch (_) {}
    previewAudioEl = null;
  }
  if (previewAudioUrl) {
    URL.revokeObjectURL(previewAudioUrl);
    previewAudioUrl = null;
  }
}

function previewAudioAsset(assetId) {
  const meta = audioCatalog.find((a) => a.asset_id === assetId);
  if (!meta) return;
  stopAudioPreview();
  const bytes = engine({ op: "audio_bytes", id: assetId });
  previewAudioUrl = URL.createObjectURL(new Blob([bytes], { type: meta.media_type }));
  previewAudioEl = new Audio(previewAudioUrl);
  previewAudioEl.onended = () => stopAudioPreview();
  previewAudioEl.play().catch((err) => toast("Audio preview unavailable: " + err.message));
}

function inferAudioMediaType(file) {
  const name = (file.name || "").toLowerCase();
  if (name.endsWith(".wav") || file.type === "audio/wav" || file.type === "audio/x-wav")
    return "audio/wav";
  if (name.endsWith(".opus") || file.type === "audio/opus") return "audio/opus";
  if (name.endsWith(".ogg") || file.type === "audio/ogg") return "audio/ogg";
  throw Error("Unsupported audio file. Choose a .wav, .ogg (Vorbis), or .opus file.");
}

function makeStableAssetId(rawName) {
  let stem = String(rawName || "recording")
    .replace(/\.[^.]+$/, "")
    .toLowerCase()
    .replace(/[^a-z0-9_-]+/g, "_")
    .replace(/^[^a-z0-9]+/, "")
    .replace(/_+$/, "")
    .slice(0, 56);
  if (!stem) stem = "recording";
  let candidate = stem;
  let n = 2;
  const taken = new Set(audioCatalog.map((a) => a.asset_id));
  while (taken.has(candidate)) {
    candidate = stem.slice(0, 56) + "_" + n++;
  }
  return candidate;
}

function formatDuration(ms) {
  const totalSec = Math.max(0, Number(ms || 0) / 1000);
  const mins = Math.floor(totalSec / 60);
  const secs = (totalSec % 60).toFixed(1).padStart(4, "0");
  return mins + ":" + secs;
}

function formatBytes(n) {
  if (n >= 1024 * 1024) return (n / (1024 * 1024)).toFixed(2) + " MiB";
  if (n >= 1024) return (n / 1024).toFixed(1) + " KiB";
  return n + " B";
}

function collectAudioCueReferences(world = W) {
  const refs = new Map();
  if (!world || !Array.isArray(world.actions)) return refs;
  for (const act of world.actions) {
    function walk(node) {
      if (!node || typeof node !== "object") return;
      if (node.op === "emit_cue" && typeof node.asset_id === "string" && node.asset_id) {
        if (!refs.has(node.asset_id)) refs.set(node.asset_id, []);
        const list = refs.get(node.asset_id);
        if (!list.includes(act.id)) list.push(act.id);
      }
      if (Array.isArray(node)) node.forEach(walk);
      else Object.values(node).forEach(walk);
    }
    walk(act.rules);
  }
  return refs;
}

function openAudioLibraryModal() {
  stopAudioPreview();
  const refs = collectAudioCueReferences(W);
  const pct = audioBudget.max_bytes
    ? Math.min(100, Math.round((audioBudget.used_bytes / audioBudget.max_bytes) * 100))
    : 0;
  const rows = audioCatalog.length
    ? audioCatalog
        .map((a) => {
          const usedBy = refs.get(a.asset_id) || [];
          const badge = usedBy.length
            ? '<span class="audio-pill used" title="' +
              esc("Referenced by: " + usedBy.join(", ")) +
              '">Used · ' +
              usedBy.length +
              "</span>"
            : '<span class="audio-pill unused">Unused</span>';
          return (
            '<div class="audio-card" data-asset-card="' +
            esc(a.asset_id) +
            '"><div class="audio-card-head"><div><strong>' +
            esc(a.name || title(a.asset_id)) +
            '</strong> <span class="id">' +
            esc(a.asset_id) +
            "</span></div>" +
            badge +
            '</div><div class="audio-meta">' +
            esc(a.media_type) +
            " · " +
            formatDuration(a.duration_ms) +
            " · " +
            a.sample_rate +
            " Hz · " +
            a.channels +
            " ch · " +
            formatBytes(a.size_bytes) +
            '</div><div class="row audio-actions">' +
            '<button type="button" data-audio-play="' +
            esc(a.asset_id) +
            '">▶ Preview</button>' +
            '<button type="button" data-audio-rename="' +
            esc(a.asset_id) +
            '">Rename</button>' +
            '<button type="button" data-audio-replace="' +
            esc(a.asset_id) +
            '">Replace</button>' +
            '<button type="button" data-audio-del="' +
            esc(a.asset_id) +
            '">Delete</button>' +
            "</div></div>"
          );
        })
        .join("")
    : '<p class="muted">No bundled audio recordings yet. Import a local WAV, Ogg Vorbis, or Opus file below.</p>';

  modal(
    "Audio Library",
    '<p>Manage offline recordings bundled inside this <code>.tbp</code> v2 package. Unchanged assets round-trip byte-for-byte on export.</p>' +
      '<div class="audio-budget"><span>Package audio budget: <strong>' +
      formatBytes(audioBudget.used_bytes) +
      " / " +
      formatBytes(audioBudget.max_bytes) +
      "</strong> (" +
      pct +
      "%) · " +
      audioBudget.count +
      " / " +
      audioBudget.max_count +
      " clips</span>" +
      '<div class="audio-bar"><div style="width:' +
      pct +
      '%"></div></div></div>' +
      '<div class="row" style="margin:12px 0"><button type="button" class="primary" id="audioImportBtn">+ Import audio (.wav, .ogg, .opus)</button>' +
      '<button type="button" id="audioStopPreviewBtn">■ Stop preview</button>' +
      '<input type="file" id="audioImportInput" accept=".wav,.ogg,.opus,audio/wav,audio/ogg,audio/opus" hidden>' +
      '<input type="file" id="audioReplaceInput" accept=".wav,.ogg,.opus,audio/wav,audio/ogg,audio/opus" hidden></div>' +
      '<div class="audio-list">' +
      rows +
      "</div>",
  );

  let replaceTargetId = null;
  $("audioStopPreviewBtn").onclick = stopAudioPreview;
  $("audioImportBtn").onclick = () => $("audioImportInput").click();
  $("audioImportInput").onchange = async (ev) => {
    const file = ev.target.files[0];
    ev.target.value = "";
    if (!file) return;
    try {
      const mediaType = inferAudioMediaType(file);
      if (file.size > 4 * 1024 * 1024) throw Error("Single audio asset exceeds 4 MiB limit.");
      const raw = new Uint8Array(await file.arrayBuffer());
      const defaultName = file.name.replace(/\.[^.]+$/, "").replace(/[_-]+/g, " ").trim() || "Recording";
      const suggestedId = makeStableAssetId(file.name);
      const chosenName = prompt("Human-readable recording name:", defaultName);
      if (chosenName === null) return;
      const chosenId = prompt(
        "Stable asset ID (lowercase letters, digits, _ or -):",
        suggestedId,
      );
      if (chosenId === null) return;
      const cleanId = chosenId.trim();
      const resp = engine(
        { op: "audio_put", id: cleanId, media_type: mediaType, name: chosenName.trim() || defaultName },
        raw,
      );
      syncAudioState(resp, true);
      status();
      inspect();
      toast("Imported audio asset " + cleanId);
      openAudioLibraryModal();
    } catch (err) {
      $("modal").querySelector("[role=alert]").textContent = err.message;
    }
  };
  $("audioReplaceInput").onchange = async (ev) => {
    const file = ev.target.files[0];
    ev.target.value = "";
    const targetId = replaceTargetId;
    replaceTargetId = null;
    if (!file || !targetId) return;
    try {
      const mediaType = inferAudioMediaType(file);
      if (file.size > 4 * 1024 * 1024) throw Error("Single audio asset exceeds 4 MiB limit.");
      const raw = new Uint8Array(await file.arrayBuffer());
      const existing = audioCatalog.find((a) => a.asset_id === targetId);
      const resp = engine(
        {
          op: "audio_put",
          id: targetId,
          media_type: mediaType,
          name: existing?.name || title(targetId),
        },
        raw,
      );
      syncAudioState(resp, true);
      status();
      inspect();
      toast("Replaced " + targetId + " (references preserved)");
      openAudioLibraryModal();
    } catch (err) {
      $("modal").querySelector("[role=alert]").textContent = err.message;
    }
  };
  $("modal")
    .querySelectorAll("[data-audio-play]")
    .forEach((btn) => (btn.onclick = () => previewAudioAsset(btn.dataset.audioPlay)));
  $("modal")
    .querySelectorAll("[data-audio-rename]")
    .forEach((btn) => {
      btn.onclick = () => {
        const id = btn.dataset.audioRename;
        const existing = audioCatalog.find((a) => a.asset_id === id);
        const nextName = prompt("Display name for " + id + ":", existing?.name || title(id));
        if (nextName === null || !nextName.trim()) return;
        const resp = engine({ op: "audio_rename", id, name: nextName.trim() });
        syncAudioState(resp, true);
        status();
        openAudioLibraryModal();
      };
    });
  $("modal")
    .querySelectorAll("[data-audio-replace]")
    .forEach((btn) => {
      btn.onclick = () => {
        replaceTargetId = btn.dataset.audioReplace;
        $("audioReplaceInput").click();
      };
    });
  $("modal")
    .querySelectorAll("[data-audio-del]")
    .forEach((btn) => {
      btn.onclick = () => {
        const id = btn.dataset.audioDel;
        const usedBy = refs.get(id) || [];
        if (usedBy.length) {
          $("modal").querySelector("[role=alert]").textContent =
            "Cannot delete referenced audio asset '" +
            id +
            "' (used by: " +
            usedBy.join(", ") +
            "). Remove its audio cues first or use Replace.";
          return;
        }
        if (!confirm("Delete unused audio asset '" + id + "' from this package?")) return;
        const resp = engine({ op: "audio_delete", id });
        syncAudioState(resp, true);
        status();
        inspect();
        toast("Deleted audio asset " + id);
        openAudioLibraryModal();
      };
    });
}

function collectActionCueSlots(action) {
  const slots = [];
  function walk(node) {
    if (!node || typeof node !== "object") return;
    if (Array.isArray(node.effects)) {
      node.effects.forEach((eff, idx) => {
        if (eff && eff.op === "emit_cue") {
          slots.push({ container: node.effects, index: idx, cue: eff });
        }
      });
    }
    if (Array.isArray(node)) node.forEach(walk);
    else Object.values(node).forEach(walk);
  }
  walk(action.rules);
  return slots;
}

function findPrimaryEffectsArray(action) {
  if (!Array.isArray(action.rules)) return null;
  for (const rule of action.rules) {
    if (Array.isArray(rule?.effects)) return rule.effects;
    if (Array.isArray(rule?.then)) return rule.then;
  }
  return null;
}

function audioCuesSection(action) {
  const slots = collectActionCueSlots(action);
  const canAttach = findPrimaryEffectsArray(action) !== null;
  let html =
    '<hr><div class="row"><span class="label">Audio cues · ' +
    slots.length +
    '</span><button type="button" id="openAudioFromInspector" class="plain push short">Library (' +
    audioCatalog.length +
    ")</button></div>";
  if (slots.length) {
    html += slots
      .map(
        (s, i) =>
          '<div class="audio-cue-row"><div class="row"><strong>' +
          esc(s.cue.asset_id || "(unassigned)") +
          '</strong><span class="audio-pill used">' +
          esc(s.cue.channel || "voice") +
          '</span><button type="button" class="plain push short" data-cue-remove="' +
          i +
          '">Remove</button></div>' +
          '<small class="muted">' +
          esc(s.cue.alt_text || "(no transcript)") +
          "</small></div>",
      )
      .join("");
  } else {
    html += '<p class="muted">No audio cues attached to this action.</p>';
  }
  if (canAttach) {
    const assetOptions = audioCatalog.length
      ? audioCatalog
          .map(
            (a) =>
              '<option value="' +
              esc(a.asset_id) +
              '">' +
              esc((a.name || title(a.asset_id)) + " (" + a.asset_id + ")") +
              "</option>",
          )
          .join("")
      : '<option value="">(Import audio in Library first)</option>';
    html +=
      '<label class="field">Attach recording<select id="cueAssetSelect">' +
      assetOptions +
      '</select></label>' +
      '<label class="field">Channel &amp; playback behaviour<select id="cueChannelSelect">' +
      '<option value="voice">voice — foreground, replayable recording</option>' +
      '<option value="sfx">sfx — short one-shot effect</option>' +
      '<option value="ambience">ambience — optional looping atmosphere</option>' +
      '<option value="music">music — optional looping score</option>' +
      "</select></label>" +
      '<label class="field">Transcript / accessible description<input id="cueAltInput" placeholder="Spoken transcript or sound description"></label>' +
      '<button type="button" id="attachCueBtn" style="margin-top:8px;width:100%">+ Attach audio cue</button>';
  }
  return html;
}

function wireAudioCues(action) {
  const libBtn = $("openAudioFromInspector");
  if (libBtn) libBtn.onclick = openAudioLibraryModal;
  const slots = collectActionCueSlots(action);
  $("fields")
    .querySelectorAll("[data-cue-remove]")
    .forEach((btn) => {
      btn.onclick = () => {
        const slot = slots[Number(btn.dataset.cueRemove)];
        if (!slot) return;
        record();
        slot.container.splice(slot.index, 1);
        inspect();
        status();
        toast("Removed audio cue");
      };
    });
  const attachBtn = $("attachCueBtn");
  if (attachBtn) {
    attachBtn.onclick = () => {
      const assetId = $("cueAssetSelect").value.trim();
      const channel = $("cueChannelSelect").value.trim() || "voice";
      const altText = $("cueAltInput").value.trim();
      if (!assetId) {
        toast("Import a recording in Audio Library first.");
        openAudioLibraryModal();
        return;
      }
      if (!altText) {
        toast("Provide a transcript or accessible description for the cue.");
        return;
      }
      const targetEffects = findPrimaryEffectsArray(action);
      if (!targetEffects) return;
      record();
      targetEffects.push({
        op: "emit_cue",
        asset_id: assetId,
        channel,
        alt_text: altText,
      });
      inspect();
      status();
      toast("Attached " + channel + " cue (" + assetId + ")");
    };
  }
}

function renderPlayAudioCuesHtml(cues) {
  if (!Array.isArray(cues) || !cues.length) return "";
  return (
    '<div class="audio-play-cues">' +
    cues
      .map((c) => {
        const hasAsset = audioCatalog.some((a) => a.asset_id === c.asset_id);
        return (
          '<div class="row"><span>🔊 <b>' +
          esc(c.asset_id) +
          "</b> (" +
          esc(c.channel) +
          "): " +
          esc(c.alt_text) +
          "</span>" +
          (hasAsset
            ? '<button type="button" class="push" data-play-cue="' + esc(c.asset_id) + '">▶ Play</button>'
            : '<small class="muted push">transcript only</small>') +
          "</div>"
        );
      })
      .join("") +
    "</div>"
  );
}

// Coordination hook for STUDIO-006 (Dramatis Personae) so character dialogue branches
// can attach recordings directly without a hard dependency between draft PRs.
window.thinkbrainAudioCueHook = {
  listAssets: () => audioCatalog.map((a) => ({ ...a })),
  referencedAssetIds: () => Array.from(collectAudioCueReferences(W).keys()),
  attachCueToEffects(effectsArray, { assetId, channel = "voice", altText }) {
    if (!Array.isArray(effectsArray)) throw Error("effectsArray must be an array");
    if (!assetId || !altText) throw Error("assetId and altText are required");
    record();
    effectsArray.push({ op: "emit_cue", asset_id: assetId, channel, alt_text: altText });
    status();
  },
  openAudioLibrary: openAudioLibraryModal,
};

if ($("audioLib")) $("audioLib").onclick = openAudioLibraryModal;

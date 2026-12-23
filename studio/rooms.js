const roomStyles = [
  "Library",
  "Office",
  "Tavern",
  "Bedroom",
  "Laboratory",
  "Storeroom",
  "Stairs",
  "Vault",
  "Dungeon",
  "Cave",
  "Kitchen",
  "Workshop",
  "Forest",
  "Courtyard",
  "Dock",
  "Great hall",
];
const matchStyle = [
  /library|archive|books?|reading|ledger/,
  /office|study|desk|reception/,
  /tavern|inn|pub|bar|saloon/,
  /bedroom|dormitory|bedchamber|bed|quarters/,
  /lab|laboratory|cold|science|clinic|medical/,
  /storage|storeroom|store|loading|warehouse|pantry|stockroom/,
  /stairs?|staircase|stairwell|landing/,
  /vault|treasury|safe|bank/,
  /jail|prison|cell|dungeon|gaol/,
  /cavern|cave|mine|grotto|crystal/,
  /kitchen|cookhouse|bakery|hearth/,
  /workshop|forge|boiler|bindery|engine|machine|factory/,
  /forest|woods?|trees?|clearing|grove|woodland/,
  /garden|courtyard|fountain|park|plaza/,
  /docks?|harbou?r|pier|quay|wharf|jetty|port/,
  /hall|hallway|palace|foyer|atrium|anteroom/,
];
const artId = (i) => roomStyles[i].toLowerCase().replace(" ", "_");
function guessRoom(e) {
  for (let text of [name(e), e.id]) {
    let tokens = text.toLowerCase().split(/[^a-z]+/);
    let idx = matchStyle.findIndex((rx) =>
      tokens.some((t) => new RegExp("^(?:" + rx.source + ")$").test(t)),
    );
    if (idx >= 0) return idx;
  }
  return 15;
}
// Map<sceneId, { preset: string, alt_text?: string }>
// Absence of an entry means default/auto; there is no legacy 0.3 property or "auto" sentinel.
let roomArt = new Map();
function presetIndex(preset) {
  return preset ? roomStyles.findIndex((_, i) => artId(i) === preset) : -1;
}
function present(map) {
  if (!map.size) return null;
  const scenes = Object.create(null);
  for (const [id, entry] of map.entries()) {
    const obj = {};
    if (entry.preset) obj.art = "preset:" + entry.preset;
    if (entry.alt_text) obj.alt_text = entry.alt_text;
    if (obj.art || obj.alt_text) scenes[id] = obj;
  }
  return Object.keys(scenes).length
    ? JSON.stringify({ schema_version: 1, scenes })
    : null;
}
function readArt(text, world) {
  const map = new Map();
  if (!text) return map;
  const doc = JSON.parse(text);
  const scenes = doc.scenes || {};
  const entityIds = new Set((world.entities || []).map((e) => e.id));
  for (const [id, spec] of Object.entries(scenes)) {
    if (!entityIds.has(id)) {
      throw Error("Unknown scene entity in presentation.json: " + id);
    }
    const preset =
      typeof spec.art === "string" && spec.art.startsWith("preset:")
        ? spec.art.slice(7)
        : null;
    const alt_text = typeof spec.alt_text === "string" ? spec.alt_text : null;
    if (preset || alt_text) {
      map.set(id, { preset, alt_text });
    }
  }
  return map;
}
function sprite(i) {
  return (
    '<span aria-hidden="true" class="mini" style="background-position:' +
    ((i % 4) * 100) / 3 +
    "% " +
    (Math.floor(i / 4) * 100) / 3 +
    '%"></span>'
  );
}
function roomPic(e) {
  const entry = roomArt.get(e.id);
  const idx = presetIndex(entry?.preset);
  // Gracefully fall back to auto preview sprite when preset is absent or unknown to Studio.
  return sprite(idx < 0 ? guessRoom(e) : idx);
}
function artButton(e) {
  const entry = roomArt.get(e.id);
  const idx = presetIndex(entry?.preset);
  let badge = "Auto";
  let label = roomStyles[guessRoom(e)];
  if (entry?.preset) {
    if (idx >= 0) {
      badge = "Custom";
      label = roomStyles[idx];
    } else {
      badge = "External preset (fallback preview)";
      label = entry.preset;
    }
  }
  return (
    '<button id="chooseArt" title="Choose scene art">' +
    roomPic(e) +
    "<span><small>Scene art · " +
    esc(badge) +
    "</small><br>" +
    esc(label) +
    '</span><b class="push">Change</b></button>'
  );
}
function pickArt(e) {
  const entry = roomArt.get(e.id);
  const currentPreset = entry?.preset || null;
  const ix = presetIndex(currentPreset);
  const unknownNote =
    currentPreset && ix < 0
      ? '<p class="warn">This scene uses preset <code>' +
        esc(currentPreset) +
        "</code>, which has no built-in preview in Studio. Leaving it unchanged preserves the preset cleanly; choosing another preset replaces it.</p>"
      : "";
  modal(
    "Scene art · " + name(e),
    "<p>Choose a declarative scene preset saved in <code>presentation.json</code> inside your <code>.tbp</code>. Changing artwork never alters the world digest or breaks saves. Readers without a preset fall back gracefully to text.</p>" +
      unknownNote +
      '<button type="button" data-pic="-1" aria-pressed="' +
      (!currentPreset) +
      '">Auto (unassigned) · ' +
      roomStyles[guessRoom(e)] +
      '</button><div id="gallery">' +
      roomStyles
        .map(
          (n, i) =>
            '<button type="button" data-pic="' +
            i +
            '" aria-pressed="' +
            (ix === i) +
            '">' +
            sprite(i) +
            n +
            "</button>",
        )
        .join("") +
      "</div>",
  );
  $("modal")
    .querySelectorAll("[data-pic]")
    .forEach(
      (btn) =>
        (btn.onclick = () => {
          let i = Number(btn.dataset.pic);
          if (i < 0 && !currentPreset) {
            $("modal").close();
            return;
          }
          if (i >= 0 && ix === i) {
            $("modal").close();
            return;
          }
          try {
            const next = new Map(roomArt);
            if (i < 0) {
              // Auto clears the art choice only. A scene description can stand alone.
              if (entry?.alt_text) {
                next.set(e.id, { preset: null, alt_text: entry.alt_text });
              } else {
                next.delete(e.id);
              }
            } else {
              next.set(e.id, {
                preset: artId(i),
                alt_text: entry?.alt_text || null,
              });
            }
            pack("check", book, grammar, next);
            record();
            roomArt = next;
            $("modal").close();
            refresh();
          } catch (err) {
            $("modal").querySelector("[role=alert]").textContent = err.message;
          }
        }),
    );
}

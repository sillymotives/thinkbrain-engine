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
const artKey = "tb_studio_room_art",
  artId = (i) => roomStyles[i].toLowerCase().replace(" ", "_");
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
let roomArt = new Map();
function legacyArt(e) {
  return roomStyles.findIndex((_, i) => artId(i) === e.props?.[artKey]);
}
function choice(e) {
  return roomArt.has(e.id)
    ? roomStyles.findIndex((_, i) => artId(i) === roomArt.get(e.id))
    : legacyArt(e);
}
function present(map) {
  return map.size
    ? JSON.stringify({ version: 1, rooms: Object.fromEntries(map) })
    : null;
}
function readArt(text, world) {
  const map = new Map(text ? Object.entries(JSON.parse(text).rooms) : []);
  const ids = new Set(
    world.entities.filter((e) => group(e) === "Rooms").map((e) => e.id),
  );
  for (const id of map.keys())
    if (!ids.has(id)) throw Error("Unknown room in presentation: " + id);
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
  let i = choice(e);
  return sprite(i < 0 ? guessRoom(e) : i);
}
function artButton(e) {
  return (
    '<button id="chooseArt" title="Choose room art">' +
    roomPic(e) +
    "<span><small>Room art · " +
    (choice(e) < 0 ? "Auto" : "Custom") +
    "</small><br>" +
    roomStyles[choice(e) < 0 ? guessRoom(e) : choice(e)] +
    '</span><b class="push">Change</b></button>'
  );
}
function pickArt(e) {
  let ix = choice(e);
  modal(
    "Room art · " + name(e),
    '<p>Choose an illustration for the Studio map. Studio saves new artwork choices separately inside your .tbp. For older readers, use Guide → Export compatible copy.</p><button type="button" data-pic="-1" aria-pressed="' +
      (ix < 0) +
      '">Auto · ' +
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
          if (i === ix) {
            $("modal").close();
            return;
          }
          try {
            const next = new Map(roomArt);
            if (i === legacyArt(e)) next.delete(e.id);
            else next.set(e.id, i < 0 ? "auto" : artId(i));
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

let book, grammar, baseline;
const snapshot = () => JSON.stringify([book, grammar, present(roomArt)]),
  enc = new TextEncoder(),
  decode64 = (s) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
const wasm = new WebAssembly.Instance(
  new WebAssembly.Module(decode64("__WASM__")),
).exports;
function engine(req, raw = new Uint8Array()) {
  const h = enc.encode(
      JSON.stringify({ ...req, now: Math.floor(Date.now() / 1000) }),
    ),
    size = h.length + raw.length,
    ptr = wasm.prepare(size),
    m = new Uint8Array(wasm.memory.buffer, ptr, size);
  m.set(h);
  m.set(raw, h.length);
  const addr = wasm.process(h.length),
    out = new Uint8Array(wasm.memory.buffer, addr, wasm.length()).slice();
  if (req.op === "save" && out[0] === 80) return out;
  let r = JSON.parse(new TextDecoder().decode(out));
  if (r.error) throw Error(r.error);
  return r;
}
function pack(op, b = book, g = grammar, map = roomArt) {
  let str = JSON.stringify(W);
  return engine(
    { ...b, op, grammar: g, presentation: present(map) },
    enc.encode(str === original ? source : str),
  );
}
function defaults(t) {
  return {
    title: t,
    id:
      t
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, "-")
        .slice(0, 48)
        .replace(/^-|-$/g, "") || "adventure",
    publisher: "Local author",
    genre: "Interactive fiction",
    summary: "An adventure created in ThinkBrain Studio.",
    cover: "LOCAL_IMPORT",
    tier: "conservative",
    version: "0.1.0",
    seq: 1,
  };
}
function start(d, t, changed = true) {
  load(d ? door : seed, defaults(t), d ? __DG__ : __SG__, changed);
}
function bookField(k, label, val) {
  return (
    '<label class="field2">' +
    label +
    '<input id="f_' +
    k +
    '" required value="' +
    esc(val) +
    '"></label>'
  );
}
$("examples").onclick = () =>
  modal(
    "New adventure",
    bookField("name", "Book title", "My adventure") +
      '<label class="field2">Start from<select id="template"><option>Seed Vault · five rooms</option><option>The Locked Door · key puzzle</option></select></label><p>Start with a working game. Edit its rooms, writing and commands, then save a single .tbp.</p>',
    "Create",
    () =>
      start(
        !!$("template").selectedIndex,
        $("f_name").value.trim() || "My adventure",
      ),
  );
$("details").onclick = $("world").onclick = () => {
  const fields = {
    title: "Title",
    id: "Adventure ID",
    publisher: "Publisher",
    summary: "Summary",
    genre: "Genre",
    version: "Version",
    seq: "Release sequence",
    cover: "Cover ID",
    tier: "Admission tier",
  };
  modal(
    "Adventure details",
    "<p>Unsigned local draft · " +
      esc(book.id) +
      ".tbp</p>" +
      Object.entries(fields)
        .map(([k, l]) => bookField(k, l, book[k]))
        .join("") +
      "<p>Use conservative or workshop-large. The internal world ID stays " +
      esc(W.world_id) +
      ".</p>",
    "Apply",
    () => {
      let b = {};
      for (let k in fields) b[k] = $("f_" + k).value.trim();
      b.seq = Number(b.seq);
      pack("check", b);
      book = b;
      status();
    },
  );
};
$("words").onclick = () =>
  modal(
    "Text commands",
    '<p>Edit command phrases, routes and opening lines. Clear this field for a choice-only book. Studio checks the grammar against the world before applying.</p><label class="field2">Grammar JSON<textarea id="grammar" spellcheck="false"></textarea></label>',
    "Apply",
    () => {
      let g =
        $("grammar").value === (grammar || "").replace(/\r\n?/g, "\n")
          ? grammar
          : $("grammar").value.trim()
            ? $("grammar").value
            : null;
      pack("check", book, g);
      grammar = g;
      status();
    },
  );
const rawCommands = $("words").onclick;
$("words").onclick = () => {
  if (!grammar) {
    rawCommands();
    return;
  }
  let g = JSON.parse(grammar),
    routes = (g.routes || []).filter((r) => typeof r.phrase === "string"),
    lines = g.presentation?.opening_lines || [];
  let body =
    '<p>Edit the words players see and type. Each phrase keeps its existing action and bindings.</p><button type="button" id="advanced">Advanced JSON</button><label class="field2">Opening lines<textarea id="opening" rows="4"></textarea></label>' +
    routes
      .map((r, i) =>
        bookField(
          "phrase" + i,
          title(r.action_id || "Command") +
            (r.bindings
              ? " · " + Object.values(r.bindings).map(String).join(", ")
              : ""),
          r.phrase,
        ),
      )
      .join("");
  modal("Text commands", body, "Apply", () => {
    let changed = false;
    if ($("opening").value !== lines.join("\n")) {
      g.presentation ??= {};
      g.presentation.opening_lines = $("opening").value
        ? $("opening").value.split("\n")
        : [];
      changed = true;
    }
    routes.forEach((r, i) => {
      let v = $("f_phrase" + i).value;
      if (r.phrase !== v) {
        changed = true;
        r.phrase = v;
      }
    });
    if (changed) {
      let next = JSON.stringify(g, null, 2);
      pack("check", book, next);
      grammar = next;
      status();
    }
  });
  $("opening").value = lines.join("\n");
  $("advanced").onclick = () => {
    if (
      ($("opening").value !== lines.join("\n") ||
        routes.some((r, i) => $("f_phrase" + i).value !== r.phrase)) &&
      !confirm("Discard changes in this form?")
    )
      return;
    rawCommands();
    $("grammar").value = grammar;
  };
};
function fail(e) {
  modal(
    "Package check failed",
    '<p class="warn">' +
      esc(e.message) +
      "</p><p>Your current work is still open.</p>",
  );
}
$("check").onclick = () => {
  try {
    let r = pack("check");
    modal(
      "Package verified",
      "<p>Unsigned draft · " +
        r.bytes.toLocaleString() +
        " bytes</p><p>The Rust package loader reopened this draft and compiled the world" +
        (grammar ? " and text grammar" : "") +
        ".</p>" +
        issues.map((i) => '<p class="warn">' + esc(i) + "</p>").join(""),
    );
  } catch (e) {
    fail(e);
  }
};
function download(name, data) {
  let u = URL.createObjectURL(
      new Blob([data], { type: "application/octet-stream" }),
    ),
    a = document.createElement("a");
  a.href = u;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(u), 60000);
}
$("save").onclick = () => {
  try {
    download(book.id + ".tbp", pack("save"));
    toast("Unsigned .tbp sent to downloads");
  } catch (e) {
    fail(e);
  }
};
$("open").onclick = () => $("file").click();
function readBook(raw, registry = "") {
  try {
    let r = engine({ op: "open", registry }, raw),
      m = r.manifest,
      d = m.display;
    let b = {
      title: d.title,
      id: m.adventure_id,
      publisher: d.publisher,
      summary: d.summary,
      genre: d.genre,
      cover: d.cover_id,
      tier: m.admission_tier,
      version: m.release_version,
      seq: m.release_sequence,
    };
    if (r.signed) {
      if (
        !confirm(
          "Signature verified for " +
            m.key_id +
            ". Create an unsigned working copy?",
        )
      )
        return;
      Object.assign(b, {
        id: b.id.slice(0, 48).replace(/-+$/, "") + "-copy",
        publisher: "Local author",
        version: "0.1.0",
        seq: 1,
      });
    }
    load(r.world, b, r.grammar, r.signed, r.presentation);
  } catch (e) {
    if (
      !registry &&
      /UnknownKey|untrusted|trusted key|unknown.*key/i.test(e.message)
    ) {
      modal(
        "Verify signed book",
        "<p>" +
          esc(e.message) +
          '</p><p>Choose a public trusted_keys.json registry from a source you trust independently. Never select a private key.</p><input id="registry" type=file accept=".json">',
      );
      $("registry").onchange = async (e) => {
        let f = e.target.files[0];
        if (!f) return;
        $("modal").close();
        try {
          if (f.size > 1000000) throw Error("Registry too large");
          readBook(raw, await f.text());
        } catch (err) {
          fail(err);
        }
      };
      return;
    }
    fail(e);
  }
}
$("file").onchange = async (e) => {
  let f = e.target.files[0];
  e.target.value = "";
  if (!f) return;
  try {
    if (f.size > 32000000) throw Error("File exceeds 32 MB");
    let raw = new Uint8Array(await f.arrayBuffer());
    if (/\.json$/i.test(f.name)) {
      let s = new TextDecoder("utf-8", { fatal: true }).decode(raw);
      load(s, defaults(title(parse(s).world_id)), null, true);
    } else readBook(raw);
  } catch (err) {
    fail(err);
  }
};
$("guide").onclick = $("about").onclick = () => {
  modal(
    "ThinkBrain Studio · 0.4",
    '<p>Custom artwork uses an optional presentation.json entry in the .tbp. Older readers may reject it. A compatible copy omits these overrides and retains any original 0.3 room settings.</p><button type="button" id="compat">Export compatible copy</button><p>New starts a template. Open reads .tbp or imports an older world JSON. Select a room and choose Change to set its illustration. Auto guesses from its name. Custom artwork IDs travel inside the .tbp. Pictures are built into Studio. Reverse exits are independent. Undo covers world edits.</p><p>Book edits package details. Commands edits the grammar. Playtest runs the Rust engine with seed 42. Save downloads an unsigned TBP v2 draft. Check your downloads before closing. Edited status stays on until you reopen the file.</p><p>Signed books require a trusted public registry and open as separate unsigned copies. Publisher signing happens outside Studio. This build uses the draft engine from PR #112.</p><button type="button" id="src">Source &amp; licences (.zip)</button><details><summary>MPL 2.0</summary><pre>' +
      esc(licence) +
      "</pre></details>",
  );
  $("compat").onclick = () => {
    try {
      download(
        book.id + "-compatible.tbp",
        pack("save", book, grammar, new Map()),
      );
      $("modal").close();
    } catch (err) {
      fail(err);
    }
  };
  $("src").onclick = () => download("Studio-source.zip", decode64("__SRC__"));
};
$("play").onclick = () => {
  try {
    renderPlay(pack("play"));
  } catch (e) {
    fail(e);
  }
};
function renderPlay(r) {
  const v = r.view;
  modal(
    "Playtest · " + book.title,
    '<div id="scene"><p class="lines">' +
      esc(r.lines.join("\n")) +
      "</p>" +
      v.views
        .map(
          (x) =>
            "<strong>" +
            esc(x.title) +
            "</strong>" +
            x.sections
              .map(
                (s) =>
                  "<p>" +
                  esc(
                    [
                      s.title,
                      s.text,
                      s.items?.map((i) => i.label).join(", "),
                      s.entries
                        ?.map((i) => i.label + " · " + JSON.stringify(i.value))
                        .join("\n"),
                    ]
                      .filter(Boolean)
                      .join("\n"),
                  ) +
                  "</p>",
              )
              .join(""),
        )
        .join("") +
      "</div><p>Turn " +
      v.step +
      (v.ended ? " · Ending · " + esc(v.ended) : "") +
      '</p><div class="choices">' +
      (v.ended
        ? ""
        : v.affordances
            .map(
              (a, i) =>
                '<button type="button" data-act="' +
                i +
                '">' +
                esc(a.label || a.action_id) +
                "</button>",
            )
            .join("")) +
      "</div>" +
      (grammar && !v.ended
        ? '<label class="field2">Command<input id="cmd" placeholder="Type a command and press Enter" autocomplete="off"></label>'
        : "") +
      '<button type="button" id="restart">Restart</button>',
    grammar && !v.ended ? "Go" : null,
  );
  let turn = (q) => {
    try {
      renderPlay(engine({ op: "turn", ...q }));
    } catch (e) {
      fail(e);
    }
  };
  $("modal").querySelector("form").onsubmit = (e) => {
    e.preventDefault();
    if ($("cmd")) turn({ input: $("cmd").value });
  };
  $("modal")
    .querySelectorAll("[data-act]")
    .forEach((el) => (el.onclick = () => turn({ index: +el.dataset.act })));
  $("restart").onclick = $("play").onclick;
  $("cancel").textContent = "Close";
  $("cmd")?.focus();
}
$("modal").addEventListener("close", () => engine({ op: "close" }));

window.onbeforeunload = (e) => {
  if (dirty()) {
    e.preventDefault();
    e.returnValue = "";
  }
};
document.addEventListener("keydown", (e) => {
  if ($("modal").open || !(e.ctrlKey || e.metaKey)) return;
  let k = e.key.toLowerCase();
  if (k === "s" || k === "o") {
    e.preventDefault();
    $(k === "s" ? "save" : "open").click();
  } else if (k === "z" && !e.target.matches("input,textarea,select")) {
    e.preventDefault();
    $(e.shiftKey ? "redo" : "undo").click();
  }
});

start(false, "Seed Vault", false);

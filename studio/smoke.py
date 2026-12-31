"""Optional browser smoke test. Requires Playwright with Chromium."""
from pathlib import Path
import os
import sys
from playwright.sync_api import sync_playwright, expect

artifact = Path(sys.argv[1]).resolve()
with sync_playwright() as playwright:
    browser = playwright.chromium.launch(executable_path=os.getenv("CHROMIUM"))
    page = browser.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.on("dialog", lambda dialog: dialog.accept())
    page.route("https://**/*", lambda route: route.abort())
    page.route("http://**/*", lambda route: route.abort())
    page.goto(artifact.as_uri())
    expect(page.locator("dialog")).not_to_be_visible()
    expect(page.locator("#chooseArt")).to_be_visible()
    page.click("#play")
    page.click('[data-act="0"]')
    expect(page.locator("dialog")).to_contain_text("Turn 1")
    page.click("#cancel")
    for index in range(16):
        page.click("#chooseArt")
        page.click(f'[data-pic="{index}"]')
        expect(page.locator("dialog")).not_to_be_visible()
    with page.expect_download() as event:
        page.click("#save")
    page.reload()
    page.set_input_files("#file", {"name": "book.tbp", "mimeType": "application/octet-stream",
                                    "buffer": event.value.path().read_bytes()})
    expect(page.locator("#chooseArt")).to_contain_text("Great hall")
    # Build a valid external preset with the same package writer used by Save.
    # Reopen it through the normal file picker and inspect the exported package.
    external = page.evaluate("""() => {
        const id = roomArt.keys().next().value;
        const map = new Map([[id, {preset: "future_hall", alt_text: "A vaulted hall."}]]);
        return Array.from(pack("save", book, grammar, map));
    }""")
    page.set_input_files("#file", {"name": "external.tbp", "mimeType": "application/octet-stream",
                                   "buffer": bytes(external)})
    expect(page.locator("#chooseArt")).to_contain_text("External preset")
    for auto in (False, True):
        if auto:
            page.click("#chooseArt")
            page.click('[data-pic="-1"]')
            expect(page.locator("#chooseArt")).to_contain_text("Auto")
        with page.expect_download() as saved:
            page.click("#save")
        scene = page.evaluate("""bytes => {
            const result = engine({op: "open"}, new Uint8Array(bytes));
            return Object.values(JSON.parse(result.presentation).scenes)[0];
        }""", list(saved.value.path().read_bytes()))
        expected = {"alt_text": "A vaulted hall."}
        if not auto:
            expected["art"] = "preset:future_hall"
        assert scene == expected, scene
    page.click("#examples")
    page.select_option("#template", index=1)
    page.click("dialog button.primary")
    page.click("#play")
    for command in ("take key", "unlock door", "go door"):
        page.fill("#cmd", command)
        page.press("#cmd", "Enter")
    expect(page.locator("dialog")).to_contain_text("entered_vault")
    page.click("#cancel")
    # Synthetic roomless world. Omitted relations must survive the package path.
    page.click("#flowToggle")
    expect(page.locator(".flowCard").first).to_be_visible()
    page.click("#flowToggle")
    expect(page.locator("#stage .node").first).to_be_visible()
    page.evaluate("""() => {
        const flag = {op: "prop_eq", entity: "plot", prop: "done", value: true};
        const story = {
          schema_version: "thinkbrain-core-exp-1", world_id: "signal",
          kinds: {Story: {properties: {done: {type: "bool", default: false}}}},
          entities: [{id: "plot", kind: "Story"}],
          actions: [{id: "send", label: "Send signal", allow_when: {op: "true"},
            discover_when: {op: "true"}, rules: [{effects: [
              {op: "set_prop", entity: "plot", prop: "done", value: true}]}]}],
          views: [{id: "watch", title: "Watch", sections: [
            {kind: "text", variants: [{when: {op: "true"}, text: "On watch."}]}]}],
          endings: [{id: "sent", when: flag, text: "Received."}]
        };
        for (const bad of [null, false, {}, [{}]]) {
          let rejected = false;
          try { parse(JSON.stringify({...story, initial_relations: bad})); }
          catch { rejected = true; }
          if (!rejected) throw Error("Invalid initial_relations accepted");
        }
        load(JSON.stringify(story), defaults("Signal"), null);
        if (dirty() || "initial_relations" in JSON.parse(source)) throw Error("Changed source");
        readBook(pack("save"));
    }""")
    expect(page.locator("#modal")).not_to_be_visible()
    page.click("#check")
    page.click("#probeOpening")
    expect(page.locator("#openingReport")).to_contain_text("1 of 1 opening choices advanced")
    page.click("#cancel")
    expect(page.locator("#stage .flowCard")).to_have_count(2)
    expect(page.locator(".flowLinks > path")).to_have_count(2)
    page.click('#stage [data-key="a:send"]')
    page.click('#fields .flowRelated [data-key="z:sent"]')
    expect(page.locator("#heading")).to_have_text("Sent")
    page.locator("#fields textarea[data-i]").first.fill("Signal received.")
    page.click("#undo")
    expect(page.locator("#fields textarea[data-i]").first).to_have_value("Received.")
    assert not errors, errors
    browser.close()

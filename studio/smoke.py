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
    # One undo unit covers the NPC, its Talk arm, starting room and lexicon.
    original = page.evaluate("JSON.stringify([W, grammar])")
    page.click("#characters")
    page.click("#newCast")
    page.fill("#castName", "Corvin")
    page.fill("#castAliases", "corvin\nprofessor")
    page.select_option("dialog select", "vault_hall")
    page.fill("#castReply", "Perfectly ordinary Wednesday.")
    page.click("dialog button.primary")
    expect(page.locator("dialog")).not_to_be_visible()
    page.click("#undo")
    assert page.evaluate("JSON.stringify([W, grammar])") == original
    page.click("#redo")
    with page.expect_download() as saved:
        page.click("#save")
    page.reload()
    page.set_input_files("#file", {"name": "cast.tbp", "mimeType": "application/octet-stream",
                                   "buffer": saved.value.path().read_bytes()})
    expect(page.locator('[data-key="e:corvin"]').first).to_be_attached()
    page.click("#play")
    for command, reply in (("talk to professor", "Perfectly ordinary Wednesday."),
                           ("talk to ines", "Ines looks up from her clipboard")):
        page.fill("#cmd", command)
        page.press("#cmd", "Enter")
        expect(page.locator("#scene .lines")).to_contain_text(reply)
    page.click("#cancel")
    page.click("#examples")
    page.select_option("#template", index=1)
    page.click("dialog button.primary")
    page.click("#play")
    for command in ("take key", "unlock door", "go door"):
        page.fill("#cmd", command)
        page.press("#cmd", "Enter")
    expect(page.locator("dialog")).to_contain_text("entered_vault")
    assert not errors, errors
    browser.close()

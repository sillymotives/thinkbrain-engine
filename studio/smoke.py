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

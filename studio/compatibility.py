"""Exercise the built offline Studio on public fixtures and optional private books."""
import argparse
import json
import os
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = [
    "scenarios/locked_door.json", "scenarios/errant_record.json",
    "scenarios/the_witness.json", "scenarios/merchants_stall.json",
    "scenarios/the_relay_tape.json", "authoring_trial/trial_world.json",
    "synthetic/seed_vault/world.json",
]

# Use the actual WASM bridge. Restart before each opening choice. A refusal
# must not be reported as a successful turn. Keep traces in memory only.
PROBE = """() => {
  if (document.querySelector("#modal").open) throw Error($("modal").innerText);
  const check = pack("check");
  if (!check.world_digest) throw Error("Missing world digest");
  const { initial, turns, advanced, count } = probeOpening(true);
  if (!$("scene")) throw Error("Playtest did not render");
  if (count !== document.querySelectorAll("[data-act]").length)
    throw Error("Missing choice buttons");
  $("modal").close();
  if (!advanced && !initial.view.ended) throw Error("No opening choice advanced a turn");
  return {digest: check.world_digest, initial, turns,
          advanced, count, cards: storyFlow(W).nodes.length - 1};
}"""


def open_book(page, path, registry):
    page.set_input_files("#file", path)
    page.wait_for_function('W !== window.previousWorld || $("modal").open')
    if page.locator("#registry").count():
        if not registry:
            raise ValueError("Signed book needs --registry trusted_keys.json")
        page.set_input_files("#registry", registry)
        page.wait_for_function('W !== window.previousWorld || $("modal").open')
    if page.evaluate('$("modal").open'):
        raise ValueError(page.locator("#modal").inner_text()[:400])
    if page.evaluate("W === window.previousWorld"):
        raise ValueError("Import did not replace the template")


def exercise(browser, artifact, path, registry):
    if path.suffix.lower() not in (".json", ".tbp"):
        raise ValueError("Expected a world JSON or TBP")
    context = browser.new_context(accept_downloads=True)
    errors = []
    try:
        context.route("https://**/*", lambda route: route.abort())
        context.route("http://**/*", lambda route: route.abort())
        def fresh():
            page = context.new_page()
            page.set_default_timeout(30000)
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.on("dialog", lambda dialog: dialog.accept())
            page.goto(artifact.as_uri())
            page.evaluate("() => { window.previousWorld = W; }")
            return page

        first = fresh()
        open_book(first, path, registry)
        before = first.evaluate(PROBE)
        with first.expect_download() as saved:
            first.click("#save")
        copy = saved.value.path()
        # Playwright's temporary download name has no extension.
        second = fresh()
        open_book(second, copy, None)
        after = second.evaluate(PROBE)
        if errors:
            raise ValueError(errors[0])
        if before != after:
            raise ValueError("Changed after save/reopen: " +
                             ", ".join(k for k in before if before[k] != after[k]))
        return {key: before[key] for key in ("digest", "advanced", "count", "cards")}
    finally:
        context.close()


def main():
    from playwright.sync_api import sync_playwright
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("html", type=Path)
    parser.add_argument("books", type=Path, nargs="*")
    parser.add_argument("--registry", type=Path, help="Independently trusted public registry")
    args = parser.parse_args()
    cases = [ROOT / "fixtures" / name for name in FIXTURES] + args.books
    failures = 0
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=os.getenv("CHROMIUM"))
        for path in cases:
            try:
                result = exercise(browser, args.html.resolve(), path, args.registry)
                print(json.dumps({"book": path.name, "status": "PASS", **result}), flush=True)
            except Exception as error:
                failures += 1
                print(json.dumps({"book": path.name, "status": "FAIL",
                                  "reason": str(error)[:600]}), flush=True)
        browser.close()
    print(f"{len(cases)-failures}/{len(cases)} worlds passed", file=sys.stderr)
    return int(bool(failures))


if __name__ == "__main__":
    sys.exit(main())

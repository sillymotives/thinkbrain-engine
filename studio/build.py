"""Build a local Studio review artifact. Run from the workspace root."""
import base64
import io
import json
from pathlib import Path
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parent.parent
UI = ROOT / "studio"
TARGET = "wasm32-unknown-unknown"
INPUTS = {
    "SEED": "fixtures/synthetic/seed_vault/world.json",
    "SG": "fixtures/synthetic/seed_vault/grammar.json",
    "DOOR": "fixtures/scenarios/locked_door.json",
    "DG": "studio/locked_door.grammar.json",
    "LICENSE": "LICENSE",
}


def encode(data):
    return base64.b64encode(data).decode("ascii")


def source_zip(metadata):
    # Keep the source button offline. Only bundle public build inputs.
    files = set(INPUTS.values()) | {"Cargo.toml", "Cargo.lock"}
    from compatibility import FIXTURES
    files.update("fixtures/" + name for name in FIXTURES)
    files.update("studio/" + name for name in (
        "index.html", "style.css", "editor.js", "flow.js", "audio.js", "authoring.js", "debug.js", "package.js", "rooms.js",
        "rooms.png", "build.py", "README.md", "smoke.py", "compatibility.py",
    ))
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as archive:
        for package in metadata["packages"]:
            directory = Path(package["manifest_path"]).parent
            if package["id"] in metadata["workspace_members"]:
                files.add(str((directory / "Cargo.toml").relative_to(ROOT)))
                for path in (directory / "src").rglob("*.rs"):
                    if not path.is_symlink():
                        files.add(str(path.relative_to(ROOT)))
            else:
                for path in sorted(directory.glob("LICENSE*")):
                    if path.is_file():
                        archive.write(path, f"licenses/{directory.name}/{path.name}")
        for name in sorted(files):
            path = (ROOT / name).resolve()
            path.relative_to(ROOT)
            archive.write(path, name)
    return buf.getvalue()


def build():
    subprocess.run(["cargo", "build", "--release", "--locked", "-p", "thinkbrain-studio",
                    "--target", TARGET], cwd=ROOT, check=True)
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked"], cwd=ROOT))
    target = Path(metadata["target_directory"])
    wasm = target / TARGET / "release" / "thinkbrain_studio.wasm"
    css = (UI / "style.css").read_text(encoding="utf-8").replace(
        "__SHEET__", encode((UI / "rooms.png").read_bytes()))
    js = "\n".join((UI / name).read_text(encoding="utf-8")
                   for name in ("editor.js", "flow.js", "rooms.js", "audio.js", "authoring.js", "debug.js", "package.js"))
    for key, name in INPUTS.items():
        value = json.dumps((ROOT / name).read_bytes().decode("utf-8")).replace("<", "\\u003c")
        js = js.replace(f"__{key}__", value)
    js = js.replace("__WASM__", encode(wasm.read_bytes())).replace("__SRC__", encode(source_zip(metadata)))
    html = (UI / "index.html").read_text(encoding="utf-8")
    output = target / "ThinkBrain-Studio-0.5.html"
    output.write_text(html.replace("__CSS__", css).replace("__CODE__", js), encoding="utf-8")
    print(output)


if __name__ == "__main__":
    build()

"""Run WKWebView feedback checks in a new fixture library using the macOS Accessibility API."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import sqlite3
import subprocess
import tempfile
import time

from macos_ui_evidence import APP, PRESET, settings_digests, visible_target

ROOT = Path(__file__).resolve().parents[1]


def desktop(*args):
    result = subprocess.run(["agent-desktop", *args], capture_output=True, text=True, timeout=30)
    result = json.loads(result.stdout)
    if not result["ok"]:
        raise RuntimeError(result["error"])
    return result["data"]


def wait(read, description):
    stop = time.monotonic() + 25
    while time.monotonic() < stop:
        value = read()
        if value:
            return value
        time.sleep(0.25)
    raise TimeoutError(description)


class Window:
    def __init__(self, output, process, report):
        self.output = output
        self.report = report

        def own_window():
            if process.poll() is not None:
                raise RuntimeError(f"fixture exited before its window opened ({process.returncode}), see app.log")
            apps = [a["pid"] for a in desktop("list-apps")["apps"] if a.get("name") == APP]
            if any(other != process.pid for other in apps):
                raise RuntimeError("another RSS Reader window is open")
            if apps:
                return next(iter(desktop("list-windows", "--app", APP)), None)
            return None

        window = wait(own_window, "fixture application window")
        report["windowId"] = window["id"]
        report["snapshots"] = {}
        self.scope = ["--app", APP, "--window-id", window["id"]]

    def observe(self, step):
        def read():
            snap = desktop("snapshot", *self.scope, "--max-depth", "28", "--timeout-ms", "12000")
            if snap["app"] != APP or snap["window"]["id"] != self.report["windowId"]:
                raise RuntimeError("the accessibility driver changed windows at " + step)
            match = visible_target(snap, step)
            if match:
                raw = json.dumps(snap, ensure_ascii=False).encode()
                (self.output / (step + ".json")).write_bytes(raw)
                self.report["snapshots"][step] = hashlib.sha256(raw).hexdigest()
                print(f"AX {step} · {snap['snapshot_id']} · {match['role']} · {match['name']}", flush=True)
            return match
        return wait(read, step)

    def click(self, step):
        desktop("click", self.observe(step)["ref_id"])


def prepare_library(profile, fixture):
    seeds = profile / "seeds"
    seeds.mkdir()
    for path in (ROOT / "tests/fixtures/browser_state").glob("directory_contract_*.json"):
        data = json.loads(path.read_text())
        if path.name.endswith("_core.json"):
            data["settings"]["archive_after_months"] = 120
        (seeds / path.name).write_text(json.dumps(data))
    library = profile / "Library/Application Support/RSS-Reader"
    subprocess.run([fixture, "--data-dir", library, "--seed", "directory-contract", "--seeds", seeds,
                    "--feed-base", "http://127.0.0.1:9"], check=True)
    return library / "library.sqlite3"


def read_settings(library):
    with sqlite3.connect(library.as_uri() + "?mode=ro", uri=True) as db:
        row = db.execute("SELECT value FROM app_settings WHERE key = 'user_settings'").fetchone()
        return json.loads(row[0])


def directory(window):
    desktop("resize-window", *window.scope, "--width", "720", "--height", "800")
    window.click("directory-open")
    window.observe("directory-modal")
    window.click("directory-close")
    window.observe("directory-return")


def theme(window, library):
    samples = window.report["settings"] = {}

    def sample(step):
        settings = read_settings(library)
        samples[step] = settings_digests(settings)
        print(f"SQLite {step} · {json.dumps(samples[step])}", flush=True)
        return settings

    before = sample("before")
    window.click("settings-entry")
    window.click("theme-preview")
    window.observe("theme-dirty")
    if sample("preview") != before:
        raise AssertionError("preview wrote the library")
    window.click("theme-save")
    window.observe("theme-saved")
    expected = {**before, "custom_css": PRESET.read_text(encoding="utf-8")}
    if sample("saved") != expected:
        raise AssertionError("saved feedback and SQLite settings disagree")
    window.click("home")
    window.click("settings-again")
    window.observe("theme-selected")
    if sample("reopened") != expected:
        raise AssertionError("reopened theme and SQLite settings disagree")


def run(output):
    if platform.system() != "Darwin":
        raise RuntimeError("requires a macOS graphical session")
    if any(a.get("name") == APP for a in desktop("list-apps")["apps"]):
        raise RuntimeError("an RSS Reader instance is already running; this test needs its own window")
    # The checkout supplies both executables. Keep the run bound to the compiled candidate.
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    inputs = ["crates", "assets", "icons", "vendor", "build-support", "Dioxus.toml", "Cargo.toml", "Cargo.lock"]
    if subprocess.check_output(["git", "status", "--porcelain", "--", *inputs], cwd=ROOT):
        raise RuntimeError("the native build inputs differ from the checkout")
    subprocess.run(["cargo", "build", "--locked", "-p", APP, "--bin", APP, "-p", "rssr-infra",
                    "--example", "browser_fixture_library"], cwd=ROOT, check=True)
    metadata = subprocess.check_output(["cargo", "metadata", "--no-deps", "--format-version=1"], cwd=ROOT)
    debug = Path(json.loads(metadata)["target_directory"]) / "debug"
    binary = debug / APP
    with binary.open("rb") as executable:
        digest = hashlib.file_digest(executable, "sha256").hexdigest()
    report = {"suite": "macos_wkwebview", "commit": commit, "binarySha256": digest, "host": platform.platform(),
              "status": "failed", "cases": []}
    try:
        with tempfile.TemporaryDirectory(dir=output) as temp, (output / "app.log").open("w") as log:
            profile = Path(temp).resolve()
            library = prepare_library(profile, debug / "examples/browser_fixture_library")
            process = subprocess.Popen([binary], cwd=ROOT, env={**os.environ, "HOME": str(profile)},
                                       stdout=log, stderr=subprocess.STDOUT)
            try:
                window = Window(output, process, report)
                for name, check in [("directory-modal", lambda: directory(window)), ("theme-persistence", lambda: theme(window, library))]:
                    try:
                        check()
                    except Exception as error:
                        report["cases"].append({"name": name, "status": "failed", "error": str(error)})
                        raise
                    report["cases"].append({"name": name, "status": "passed"})
            finally:
                process.terminate()
                process.wait(timeout=15)
        report["status"] = "passed"
    except Exception as error:
        report["error"] = str(error)
        raise
    finally:
        (output / "acceptance.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    output = parser.parse_args().output
    output.mkdir(parents=True, exist_ok=True)
    if any(output.iterdir()):
        parser.error("use an empty macOS evidence directory to preserve earlier runs")
    (output / "acceptance.json").write_text(json.dumps({"suite": "macos_wkwebview", "status": "running", "cases": []}))
    run(output)

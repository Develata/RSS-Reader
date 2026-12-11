"""Run the native UI drivers against one freshly seeded candidate on each host."""
import argparse
import hashlib
import json
from pathlib import Path
import sqlite3
import subprocess
import sys
import time
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
DRIVERS = ROOT / "scripts/browser"


def sha(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def checkout():
    return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()


def run(*args, **kwargs):
    return subprocess.run(args, cwd=ROOT, check=True, **kwargs)


def wait_page(url, alive):
    deadline = time.monotonic() + 65
    while time.monotonic() < deadline:
        if not alive():
            raise RuntimeError("candidate process exited before its WebView opened")
        try:
            with urllib.request.urlopen(url + "/json/list", timeout=2) as response:
                if any(t["type"] == "page" and "dioxus" in t["url"] for t in json.load(response)):
                    return
        except OSError:
            pass
        time.sleep(0.25)
    raise TimeoutError(f"no Dioxus page on {url}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=["windows", "android"])
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--fixture-bin", type=Path, required=True)
    parser.add_argument("--binary", type=Path, required=True, help="Windows EXE or directory of verified Android inputs")
    parser.add_argument("--serial", help="fresh Android emulator")
    args = parser.parse_args()
    if args.platform == "windows":
        from windows import session
    else:
        from android import session
    root = args.output.resolve()
    if not root.is_relative_to(ROOT / "target"):
        parser.error("use a new evidence directory under target/")
    root.mkdir(parents=True, exist_ok=False)
    seed, feeds = root / "seed", root / "feeds"
    run(sys.executable, "scripts/seed_reading_native.py", seed, "--fixture-bin", args.fixture_bin.resolve(),
        "--fixture-dir", feeds, "--fixture-base", "http://127.0.0.1:9299", "--entries", "100")
    # Keep fixed-date fixture articles visible and avoid periodic refresh during native checks.
    with sqlite3.connect(seed / "library.sqlite3") as db:
        db.execute("""UPDATE app_settings SET value=json_set(value, '$.archive_after_months', 0,
                   '$.refresh_interval_minutes', 525600) WHERE key='user_settings'""")
    suites = [("back", "rssr_back_navigation_acceptance.cjs", []),
              ("reader", "rssr_back_navigation_acceptance.cjs", ["--reader-only", "true", "--reader-host", "true"])]
    if args.platform == "android":
        suites.append(("input", "android_input_workflows.cjs", []))
        suites.append(("files", "rssr_theme_import_android.mjs", []))
    else:
        suites.append(("files", "windows_file_workflows.cjs", []))
    failures = []
    for name, driver, options in suites:
        work = root / "processes" / name
        work.mkdir(parents=True)
        output = root / args.platform / name
        output.parent.mkdir(exist_ok=True)
        try:
            with session(args, work, seed) as identity:
                record = work / "process.json"
                record.write_text(json.dumps(identity), encoding="utf-8")
                cmd = ["node", DRIVERS / driver, "--process-file", record, "--artifact-dir", output]
                if name in ("back", "reader"):
                    cmd.extend(["--fixture-dir", feeds])
                run(*cmd, *options, timeout=480)
        except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
            failures.append(name)
            print(f"{name}: {error}", file=sys.stderr, flush=True)
    result = subprocess.run([sys.executable, ROOT / "scripts/check_ui_feedback_matrix.py", "--profile", args.platform,
                             "--evidence", root, "--output", root / "workflow-results.json"], cwd=ROOT)
    if failures:
        sys.exit("failed native suites: " + ", ".join(failures))
    sys.exit(result.returncode)


if __name__ == "__main__":
    main()

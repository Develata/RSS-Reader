"""Run the native UI drivers against one freshly seeded candidate on each host."""

import argparse
import hashlib
import json
import sqlite3
import subprocess
import sys
import time
import urllib.request
from contextlib import closing, nullcontext
from pathlib import Path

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
    local = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    last = None
    while time.monotonic() < deadline:
        if not alive():
            raise RuntimeError("candidate process exited before its WebView opened")
        try:
            with local.open(url + "/json/list", timeout=2) as response:
                last = [(t["type"], t["url"]) for t in json.load(response)]
                if any(kind == "page" and "dioxus" in location for kind, location in last):
                    return
        except OSError as error:
            last = str(error)
        time.sleep(0.25)
    raise TimeoutError(f"no Dioxus page on {url}: {last}")


def seed_library(fixture_bin, library, feeds):
    run(
        sys.executable,
        ROOT / "scripts/seed_reading_native.py",
        library,
        "--fixture-bin",
        fixture_bin.resolve(),
        "--fixture-dir",
        feeds,
        "--fixture-base",
        "http://127.0.0.1:9299",
        "--entries",
        "100",
    )
    # Native launchers copy just the closed main file. Commit and checkpoint the seed's WAL first.
    with closing(sqlite3.connect(library / "library.sqlite3")) as db:
        with db:
            db.execute("""UPDATE app_settings SET value=json_set(value, '$.archive_after_months', 1200,
                       '$.refresh_interval_minutes', 525600) WHERE key='user_settings'""")
        if db.execute("PRAGMA wal_checkpoint(TRUNCATE)").fetchone()[0]:
            raise RuntimeError("seed WAL still has an active writer")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=["windows", "android"])
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--fixture-bin", type=Path, required=True)
    parser.add_argument(
        "--binary", type=Path, required=True, help="Windows EXE or directory of verified Android inputs"
    )
    parser.add_argument(
        "--suite",
        action="append",
        choices=("back", "reader", "files", "input", "home", "release-exit"),
        help="only run selected suites locally; overall grading still reports missing evidence",
    )
    parser.add_argument("--serial", help="fresh Android emulator")
    args = parser.parse_args()
    if args.platform == "windows":
        from windows import session

        provision = nullcontext(lambda work, seed: session(args, work, seed))
    else:
        from android import installed_emulator

        provision = installed_emulator(args)
    if args.platform == "android" and not args.serial:
        parser.error("Android requires --serial for the test emulator")
    root = args.output.resolve()
    if not root.is_relative_to(ROOT / "target"):
        parser.error("use a new evidence directory under target/")
    root.mkdir(parents=True, exist_ok=False)
    seed, feeds = root / "seed", root / "feeds"
    suites = [
        ("back", "rssr_back_navigation_acceptance.cjs", []),
        ("reader", "rssr_back_navigation_acceptance.cjs", ["--reader-only", "true", "--reader-host", "true"]),
    ]
    if args.platform == "android":
        suites.append(("home", "rssr_back_navigation_acceptance.cjs", ["--home-only", "true"]))
        suites.append(("input", "android_input_workflows.cjs", []))
        suites.append(("files", "rssr_theme_import_android.mjs", []))
    else:
        suites.append(("files", "windows_file_workflows.cjs", []))
    selected = [suite for suite in suites if not args.suite or suite[0] in args.suite]
    supported = {name for name, _, _ in suites}
    if args.platform == "android":
        supported.add("release-exit")
    if missing := set(args.suite or []) - supported:
        parser.error(f"{args.platform} has no suite {', '.join(sorted(missing))}")
    if selected:
        seed_library(args.fixture_bin, seed, feeds)
    failures = []
    with (provision if selected else nullcontext()) as start:
        for name, driver, options in selected:
            work = root / "processes" / name
            work.mkdir(parents=True)
            output = root / args.platform / name
            output.parent.mkdir(exist_ok=True)
            try:
                with start(work, seed) as identity:
                    record = work / "process.json"
                    record.write_text(json.dumps(identity), encoding="utf-8")
                    cmd = ["node", DRIVERS / driver, "--process-file", record, "--artifact-dir", output]
                    if name in ("back", "reader", "home"):
                        cmd.extend(["--fixture-dir", feeds])
                    # The sibling back suite owns the complete image/toolbar witness at each width.
                    if name == "reader" and (not args.suite or "back" in args.suite):
                        cmd.extend(["--paired-back-suite", "true"])
                    run(*cmd, *options, timeout=480)
            except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
                failures.append(name)
                print(f"{name}: {error}", file=sys.stderr, flush=True)
    if args.platform == "android" and (not args.suite or "release-exit" in args.suite):
        try:
            run("node", DRIVERS / "android_release_exit_workflow.cjs", args.serial, args.binary.resolve(),
                root / "android/release-exit", timeout=150)
        except (OSError, subprocess.SubprocessError) as error:
            failures.append("release-exit")
            print(f"release-exit: {error}", file=sys.stderr, flush=True)
    result = subprocess.run(
        [
            sys.executable,
            ROOT / "scripts/check_ui_feedback_matrix.py",
            "--profile",
            args.platform,
            "--evidence",
            root,
            "--output",
            root / "workflow-results.json",
        ],
        cwd=ROOT,
        check=False,
    )
    if failures:
        sys.exit("failed native suites: " + ", ".join(failures))
    sys.exit(result.returncode)


if __name__ == "__main__":
    main()

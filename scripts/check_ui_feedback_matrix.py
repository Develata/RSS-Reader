"""Check the UI inventory, then grade the requested host using its actual execution reports."""
import argparse
from collections import defaultdict
from dataclasses import dataclass
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import re
import subprocess
import sys

import android_ui_evidence as android
import macos_ui_evidence as macos


ROOT = Path(__file__).resolve().parents[1]
MATRIX = ROOT / "docs/testing/release-ui-coverage-matrix.md"


@dataclass(frozen=True)
class Source:
    path: str
    suite: str
    records: str
    preset: str | None = None
    profile: str = "web"


SOURCES = {
    "WEB": Source("web/default/assertions.json", "regression", "assertions", "default"),
    "GLASS": Source("web/amethyst-glass/assertions.json", "regression", "assertions", "amethyst-glass"),
    "THEME": Source("web/theme-matrix/assertions.json", "theme-matrix", "assertions", "default"),
    "FEED": Source("web/feed-smoke/assertions.json", "feed-smoke", "assertions", "default"),
    "SERVER": Source("web/acceptance/assertions.json", "acceptance", "scenarios"),
    "UI": Source("workspace/ui_feedback/feedback.json", "ui_feedback", "cases"),
    "CSS": Source("workspace/css_shell/acceptance.json", "css_shell", "results"),
    "WS": Source("workspace/workspace/acceptance.json", "workspace", "results"),
    "LIFE": Source("workspace/entries_lifecycle/acceptance.json", "entries_lifecycle", "results"),
    "PREF": Source("workspace/native_preparation/acceptance.json", "native_preparation", "results"),
    "HOST": Source("workspace/reader_host/acceptance.json", "reader_host", "checks"),
    "WINDOW": Source("workspace/directory_window_review/review.json", "directory_window_review", "results"),
    "PAGE": Source("workspace/directory_page_order/acceptance.json", "directory_page_order", "results"),
    "ORACLE": Source("workspace/feedback_oracles/controls.json", "feedback_oracles", "results"),
    "WIN": Source("windows/back/acceptance.json", "native_back", "checks", profile="windows"),
    "WINREADER": Source("windows/reader/acceptance.json", "native_reader", "checks", profile="windows"),
    "ANDROID": Source("android/back/acceptance.json", "native_back", "checks", profile="android"),
    "ANDROIDHOME": Source("android/home/acceptance.json", "native_home_exit", "checks", profile="android"),
    "ANDROIDREL": Source("android/release-exit/acceptance.json", "android_release_exit", "checks", profile="android"),
    "ANDROIDREADER": Source("android/reader/acceptance.json", "native_reader", "checks", profile="android"),
    "WINFILES": Source("windows/files/acceptance.json", "native_files", "checks", profile="windows"),
    "ANDROIDFILES": Source("android/files/acceptance.json", "native_files", "checks", profile="android"),
    "INPUT": Source("android/input/acceptance.json", "native_input", "checks", profile="android"),
    "GTK": Source("linux/acceptance.json", "linux_webkitgtk", "cases", profile="linux"),
    "MAC": Source("macos/acceptance.json", "macos_wkwebview", "cases", profile="macos"),
    "DEMO": Source("result.json", "pages", "cases", profile="pages"),
}
AXES = {
    "palette": ("default-light", "default-dark", "amethyst-glass-light", "amethyst-glass-dark"),
    "width": ("320", "480", "720", "1000", "1001", "1440"),
    "scale": ("100%", "200%"),
    "workspaceWidth": ("1536", "390"),
    "readerWidth": ("1280", "390"),
    "orderView": ("1278-light", "1278-dark", "760-light", "390-dark"),
}
CASE_ID = re.compile(r"[A-Z]\d{2}")
ATTRIBUTE = r"data-(action|nav|field)"
PUBLIC_RSX = re.compile(r'"' + ATTRIBUTE + r'"\s*:\s*"([a-z][a-z0-9-]+)"')
PUBLIC_JS = re.compile(r"""setAttribute\(['"]""" + ATTRIBUTE + r"""['"],\s*['"]([a-z][a-z0-9-]+)['"]""")


def expand(name):
    axes = re.findall(r"\{(\w+)\}", name)
    if len(axes) != len(set(axes)) or any(axis not in AXES for axis in axes):
        raise ValueError(f"unknown or repeated matrix dimension in {name!r}")
    for values in product(*(AXES[axis] for axis in axes)):
        yield name.format(**dict(zip(axes, values)))


def inventory():
    entries = set()
    for file in (ROOT / "crates/rssr-app/src").rglob("*"):
        if file.suffix in {".rs", ".js"}:
            pattern = PUBLIC_RSX if file.suffix == ".rs" else PUBLIC_JS
            entries.update(f"{kind}/{name}" for kind, name in pattern.findall(file.read_text(encoding="utf-8")))
    return entries


def declared_entries(cells):
    return set(re.findall(r"`((?:action|nav|field)/[a-z][a-z0-9-]+)`", cells))


def load_matrix():
    cases, covered = {}, set()
    for line in MATRIX.read_text(encoding="utf-8").splitlines():
        cells = [cell.strip() for cell in line.strip("|").split("|")]
        key = cells[0]
        if not CASE_ID.fullmatch(key):
            continue
        if key in cases or len(cells) != 6 or not all(cells):
            raise ValueError(f"{key}: duplicate or incomplete workflow")
        covered.update(declared_entries(cells[1]))
        if key.startswith("H") and cells[-1] == "实机专项":
            cases[key] = ("device", [])
            continue
        refs = []
        for item in cells[-1].split("、"):
            match = re.fullmatch(r"`([A-Z]+)/([^`]+)`", item)
            if not match or match[1] not in SOURCES:
                raise ValueError(f"{key}: invalid witness {item}")
            refs.extend((match[1], name) for name in expand(match[2]))
        if len(set(refs)) != len(refs):
            raise ValueError(f"{key}: duplicate witness")
        profiles = {SOURCES[alias].profile for alias, _ in refs}
        if len(profiles) != 1:
            raise ValueError(f"{key}: use one execution host per row")
        cases[key] = (profiles.pop(), refs)
    missing = inventory() - covered
    if missing:
        raise ValueError("unmapped UI entries: " + ", ".join(sorted(missing)))
    if {profile for profile, _ in cases.values()} != {"device", "pages", "macos", "web", "windows", "android", "linux"}:
        raise ValueError("missing host workflows")
    return cases, covered


PASS = ("pass", "passed")


def build_identity(root, source, data, commit):
    if source.profile == "pages":
        package = json.loads((root / "pages-build.json").read_text())
        digest = package["wasm"][data["wasmPath"]]
        for actual, expected in [(data["indexSha256"], package["indexSha256"]), (data["wasmSha256"], digest)]:
            if not re.fullmatch("[0-9a-f]{64}", actual) or actual != expected:
                raise ValueError("Pages entry document or WASM digest mismatch")
        if package["commit"] != commit:
            raise ValueError("Pages packaging commit mismatch")
        return {"indexSha256": data["indexSha256"], "wasmSha256": digest, "wasmPath": data["wasmPath"]}
    if source.profile in ("android", "windows"):
        identity = data["identity"]
        if identity["platform"] != source.profile or identity["source"] != commit or identity.get("sourcePatchSha256"):
            raise ValueError("native host or candidate mismatch")
        if not re.fullmatch("[0-9a-f]{64}", identity["artifactSha256"]):
            raise ValueError("missing executable or installed APK digest")
        if source.suite == "android_release_exit":
            mapping = identity["r8MappingSha256"]
            if (identity["package"] != "io.github.develata.rssreader" or identity.get("debuggable") is not False
                    or not re.fullmatch("[0-9a-f]{64}", mapping)):
                raise ValueError("expected the installed non-debuggable R8 release APK")
            return {"artifactSha256": identity["artifactSha256"], "r8MappingSha256": mapping, "platform": "android"}
        widths = data["viewportWidths"]
        if not isinstance(widths, list) or not widths or not all(type(w) is int and w > 0 for w in widths):
            raise ValueError("missing measured viewport")
        if (source.profile == "windows" and source.suite in ("native_back", "native_reader")
                and data["status"] in PASS and sorted(widths) != sorted(map(int, AXES["readerWidth"]))):
            raise ValueError("expected both WebView2 viewports exactly once")
        if source.profile == "android" and (len(widths) != 1 or identity["package"] != "io.github.develata.rssreader.backpolicytest"):
            raise ValueError("unexpected Android test package or viewport")
        return {"artifactSha256": identity["artifactSha256"], "viewportWidths": widths, "platform": identity["platform"]}
    if source.profile in ("linux", "macos"):
        if data["commit"] != commit or not re.fullmatch("[0-9a-f]{64}", data["binarySha256"]):
            raise ValueError(f"{source.profile} build identity missing or mismatched")
        return {"binarySha256": data["binarySha256"], "host": data["host"]}
    expected = f"dev-{commit[:12]}"
    if data.get("serverBuild") != expected:
        raise ValueError(f"expected {expected}, received {data.get('serverBuild')!r}")
    return {"serverBuild": expected}


def check_status(row):
    status = row.get("status")
    if "pass" in row:
        if not isinstance(row["pass"], bool):
            raise ValueError("pass must be a boolean")
        expected = PASS if row["pass"] else ("fail", "failed")
        if "status" in row and status not in expected:
            raise ValueError("pass and status disagree")
        return "passed" if row["pass"] else "failed"
    if status in PASS:
        return "passed"
    if status in ("fail", "failed"):
        return "failed"
    if status == "skipped":
        return "skipped"
    raise ValueError("unknown or missing result")


def check_shell_evidence(name, evidence):
    if not isinstance(evidence, (list, dict)) or not evidence:
        raise ValueError("missing CSS shell observations")
    if name == "readerOptIn":
        counts = [evidence[key] for key in ("defaultLoads", "drawerLoads", "railLoads")]
        if (not all(type(n) is int for n in counts) or counts != [0, 1, 1]
                or not isinstance(evidence["queries"], list) or len(evidence["queries"]) != sum(counts)):
            raise ValueError("unexpected default, drawer or rail directory loads")
    if name == "latePreference":
        if not isinstance(evidence, dict) or (evidence["entry"], evidence["filter"], evidence["loads"]) != (72, "unread_only", 2):
            raise ValueError("expected one unread directory reread after the detached preference save")
    if name == "oneAxis":
        expected = set(product(("light", "dark"), ((1200, 936), (760, 1024), (390, 844))))
        cases = evidence["cases"]
        measured = {(c["mode"], (c["width"], c["height"])) for c in cases if c["list"] and c["reader"]}
        if len(cases) != len(expected) or measured != expected:
            raise ValueError("expected one list and reader measurement per theme and viewport")


def verify_observation(source, row, data, directory):
    name = row["name"]
    if source.suite == "css_shell":
        return check_shell_evidence(name, row["evidence"])
    if source.profile == "windows" and source.suite == "native_files" and name == "select-preview-save-reopen":
        cancel, select = data["dialogs"]
        pid = data["identity"]["pid"]
        if (type(pid) is not int or pid <= 0 or any(
            dialog["pid"] != pid or dialog["action"] != action or dialog["closed"] is not True
            for dialog, action in ((cancel, "cancel"), (select, "select"))
        )):
            raise ValueError("expected cancellation and selection in the candidate file dialog")
        if select["fieldClass"] != "Edit" or select["controlId"] != 1148:
            raise ValueError("expected the native file name edit in the Windows picker")
        # Compare the raw text. Normalizing separators could conceal an input error.
        if not isinstance(data["filePath"], str) or not data["filePath"] or select["path"] != data["filePath"]:
            raise ValueError("Windows file name read-back does not match the requested path")
        if not re.fullmatch(r"[0-9A-F]{4}", select["inputLanguage"]) or select["inputLanguage"] == "0000":
            raise ValueError("missing keyboard input language for Windows file selection")
        return {"inputLanguage": select["inputLanguage"]}
    if (source.profile == "windows" and source.suite == "native_reader"
            and name.startswith("reader-shortcuts-flags-and-return-")):
        # Both widths share a process. Check the same diagnostic line, not the
        # example source printed underneath or a warning from another page.
        log = (directory.parents[1] / "processes/reader/app.log").read_bytes()
        if not log.strip():
            raise ValueError("empty Windows reader process log")
        hoists = sum(b"dioxus_signals::warnings::__copy_value_hoisted" in line and b"reader_page" in line
                     for line in log.splitlines())
        if hoists:
            raise ValueError(f"reader signal used outside its owner scope ({hoists} warnings)")
        return {"logSha256": sha256(log).hexdigest()}
    if source.suite == "native_home_exit":
        return android.home_exit(data, name)
    if source.suite == "android_release_exit":
        return android.release_exit(data, directory, row)
    if source.suite == "macos_wkwebview":
        return macos.check_case(data, directory, name)
    if source.suite == "native_input":
        return android.INPUT_CHECKS[name](data, directory)
    if source.suite == "native_files" and source.profile == "android":
        # The final check owns the full sequence, including the retry after disposal.
        if name == "page-disposal-releases-waiter-and-old-provider-cannot-revive":
            android.picker_launches(data)
    if source.suite == "native_reader" and source.profile == "android":
        if name == f"controls-tap-{data['viewportWidths'][0]}":
            android.reader_frames(data, directory)
        if name == f"controls-search-tap-{data['viewportWidths'][0]}":
            android.search_tap_pair(data)


def read_source(root, source, commit, entries):
    path = root / source.path
    if not path.exists():
        return {"path": source.path, "status": "missing", "reason": "report absent"}, {}
    meta = {"path": source.path}
    records = defaultdict(list)
    try:
        raw = path.read_bytes()
        meta["sha256"] = sha256(raw).hexdigest()
        data = json.loads(raw)
        if data["suite"] != source.suite or (source.preset and data["preset"] != source.preset):
            raise ValueError("wrong suite or theme")
        meta.update(build_identity(root, source, data, commit))
        if source.suite == "ui_feedback":
            observed = data["observedEntries"]
            if not observed or not isinstance(observed, list):
                raise ValueError("no rendered UI entry inventory")
            unknown = set(observed) - entries
            if unknown:
                raise ValueError("unmapped rendered UI entries: " + ", ".join(sorted(unknown)))
        for row in data[source.records]:
            if not isinstance(row, dict):
                raise ValueError("expected a named result")
            name = row["name"]
            if not isinstance(name, str) or not name.strip():
                raise ValueError("expected a nonempty result name")
            repeated_capture = source.suite == "native_back" and name == "capture-normal"
            if records[name] and source.suite != "regression" and not repeated_capture:
                raise ValueError(f"duplicate result for {name!r}")
            try:
                status = check_status(row)
                if status == "passed":
                    if source.suite == "acceptance" and (
                            not row["checks"] or not all(check["ok"] is True for check in row["checks"])):
                        raise ValueError(f"scenario without successful assertions: {name}")
                    details = verify_observation(source, row, data, path.parent)
                    if details:
                        meta.setdefault("observations", {})[name] = details
            except (ValueError, TypeError, KeyError, AttributeError, OSError) as error:
                # A bad individual observation must not erase another case's evidence.
                status = "invalid"
                meta.setdefault("evidenceErrors", {})[name] = str(error)
            records[name].append(status)
        if data["status"] not in PASS or any(data.get(k) for k in ("consoleErrors", "pageErrors", "errors", "cleanupError")):
            meta.update(status="failed", reason=data.get("error") or "suite failed or reported unexpected errors")
        else:
            meta["status"] = "passed"
    except (ValueError, TypeError, KeyError, OSError) as error:
        meta.update(status="invalid", reason=str(error))
    return meta, records


def check_native_artifacts(sources):
    # No report is authoritative on its own. Back, reader, files and input use
    # copies of one EXE / installed test APK. Release has a separate package.
    primary = [s for key, s in sources.items() if key != "ANDROIDREL" and "artifactSha256" in s]
    digests = {s["artifactSha256"] for s in primary}
    if len(digests) > 1:
        for source in primary:
            source.update(status="invalid", reason="conflicting binary digests across native suites")
    release = sources.get("ANDROIDREL")
    if release and release.get("artifactSha256") in digests:
        release.update(status="invalid", reason="Release and test APK have identical bytes")


def grade(cases, entries, profile, root, commit):
    sources, results = {}, {}
    aliases = dict.fromkeys(alias for host, refs in cases.values() if host == profile for alias, _ in refs)
    for alias in aliases:
        sources[alias], results[alias] = read_source(root, SOURCES[alias], commit, entries)
    check_native_artifacts(sources)
    rows = {}
    for key, (host, refs) in cases.items():
        if host != profile:
            rows[key] = {"host": host, "status": "manual" if host == "device" else "other-host"}
            continue
        checks = []
        for alias, name in refs:
            source = sources[alias]
            status = source["status"]
            if host == "android" and source.get("viewportWidths"):
                name = name.replace("@width", str(source["viewportWidths"][0]))
            if status in ("passed", "failed"):
                status = "passed"
                matches = results[alias].get(name, [])
                if not matches:
                    status = "missing"
                elif "invalid" in matches:
                    status = "invalid"
                elif "failed" in matches:
                    status = "failed"
                elif "skipped" in matches:
                    status = "skipped"
            checks.append({"source": alias, "name": name, "status": status})
        statuses = {item["status"] for item in checks}
        verdict = next((s for s in ("invalid", "failed", "missing", "skipped") if s in statuses), "passed")
        unhealthy = sorted({c["source"] for c in checks if sources[c["source"]]["status"] == "failed"})
        if unhealthy and verdict == "passed":
            verdict = "failed"
        rows[key] = {"host": host, "status": verdict, "checks": checks}
        if unhealthy:
            rows[key]["failedSuites"] = unhealthy
    return {"commit": commit, "profile": profile, "sources": sources, "workflows": rows}


def run():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", choices=("web", "pages", "macos", "windows", "android", "linux"))
    parser.add_argument("--evidence", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--commit", help="full commit of the tested build (defaults to checkout HEAD)")
    args = parser.parse_args()
    cases, entries = load_matrix()
    if args.profile is None and args.evidence is None and args.output is None and args.commit is None:
        print(f"{len(cases)} workflow definitions, {len(inventory())} literal UI entries; execution not graded")
        return 0
    if not (args.profile and args.evidence and args.output):
        parser.error("grading requires --profile, --evidence and --output")
    commit = args.commit or subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    if not re.fullmatch("[0-9a-f]{40}", commit):
        parser.error("expected a full Git commit")
    receipt = grade(cases, entries, args.profile, args.evidence, commit)
    if run_id := os.environ.get("GITHUB_RUN_ID"):
        receipt["ci"] = {"workflow": os.environ.get("GITHUB_WORKFLOW"), "runId": run_id,
                         "attempt": os.environ.get("GITHUB_RUN_ATTEMPT")}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(receipt, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"### UI 流程验收 · {args.profile} · `{commit[:12]}`\n\n| 流程 | 平台 | 结果 | 明细 |\n| --- | --- | --- | --- |")
    passed = True
    for key, row in receipt["workflows"].items():
        checks = row.get("checks", [])
        issues = [c["source"] + "/" + c["name"] for c in checks if c["status"] != "passed"]
        issues.extend(row.get("failedSuites", []))
        label = "；".join(issues) if issues else (str(len(checks)) if checks else "—")
        print(f"| {key} | {row['host']} | {row['status']} | {label} |")
        if row["host"] == args.profile and row["status"] != "passed":
            passed = False
    for alias, source in receipt["sources"].items():
        if "reason" in source:
            print(f"\n{alias} {source['status']} · {source['reason']}")
        for name, reason in source.get("evidenceErrors", {}).items():
            # Diagnostics outside the numbered rows can also carry invalid evidence.
            passed = False
            print(f"\n{alias}/{name} invalid · {reason}")
    return 0 if passed else 1


if __name__ == "__main__":
    try:
        sys.exit(run())
    except (OSError, ValueError) as err:
        sys.exit(str(err))

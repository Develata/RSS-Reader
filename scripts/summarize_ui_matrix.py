"""Replay each host's archived evidence and reconcile it with its original workflow table."""
import argparse
import json
import os
import re
import subprocess
import sys
from collections import Counter
from hashlib import sha256
from pathlib import Path

from check_ui_feedback_matrix import ROOT, grade, load_matrix


def latest_attempt(directory):
    """Resolve a host independently. Unqualified archives also work for local and legacy runs."""
    prefix = directory.name + "-attempt-"
    latest, selected = 1, directory
    for path in directory.parent.glob(prefix + "*"):
        suffix = path.name.removeprefix(prefix)
        if not re.fullmatch("[1-9][0-9]*", suffix) or int(suffix) < 2:
            raise ValueError(f"invalid CI attempt directory: {path.name}")
        if int(suffix) > latest:
            latest, selected = int(suffix), path
    return selected, str(latest) if latest > 1 else None


def replay(cases, entries, commit, host, directory, run_id):
    metadata = {}
    try:
        attempt = None
        if host != "pages":
            directory, attempt = latest_attempt(directory)
        raw = (directory / "workflow-results.json").read_bytes()
        metadata["receiptSha256"] = sha256(raw).hexdigest()
        receipt = json.loads(raw)
        if receipt["profile"] != host or receipt["commit"] != commit:
            raise ValueError("receipt belongs to another host or commit")
        if run_id and receipt.get("ci", {}).get("runId") != run_id:
            raise ValueError("receipt belongs to another CI run")
        if attempt and receipt.get("ci", {}).get("attempt") != attempt:
            raise ValueError("receipt belongs to another CI attempt")
        if "ci" in receipt:
            metadata["ci"] = receipt["ci"]
        # Rebuild every check from the extracted files, including hashes, widths and actual UI observations.
        actual = grade(cases, entries, host, directory, commit)
        sources, recorded = receipt["sources"], receipt["workflows"]
        if not isinstance(sources, dict) or not isinstance(recorded, dict):
            raise TypeError("malformed receipt")
        if set(sources) - set(actual["sources"]) or set(recorded) != set(cases):
            raise ValueError("unexpected sources or workflow inventory")
        changed = sorted(key for key, data in actual["sources"].items() if sources.get(key) != data)
        rows = {}
        for key, row in actual["workflows"].items():
            if row["host"] != host:
                if row != recorded[key]:
                    raise ValueError(f"receipt claims another host's workflow: {key}")
                continue
            # A missing screenshot must not invalidate an unrelated source on the same device.
            mismatch = [alias for alias, _ in cases[key][1] if alias in changed]
            if row != recorded[key] or mismatch:
                metadata.setdefault("differences", {})[key] = sorted(set(mismatch)) or ["workflow"]
                row = {**row, "status": "invalid", "replayedStatus": row["status"]}
            rows[key] = row
        if host == "android" and rows.get("B09", {}).get("status") == "passed":
            # Use only the reconciled observation. Never promote an old or mismatched transcript.
            observations = actual["sources"].get("ANDROIDREL", {}).get("observations", {})
            hint = observations.get("release-first-back-shows-exit-hint", {})
            if "firstInstall" in hint:
                metadata["firstInstallScreen"] = hint["firstInstall"]["screen"]
    except (OSError, ValueError, TypeError, AttributeError, KeyError) as error:
        metadata["error"] = str(error)
        status = "missing" if isinstance(error, FileNotFoundError) else "invalid"
        rows = {key: {"host": host, "status": status} for key, (owner, _) in cases.items() if host == owner}
    metadata["counts"] = dict(Counter(row["status"] for row in rows.values()))
    return metadata, rows


def summarize(cases, entries, commit, root, pages=None, run_id=None):
    hosts, workflows, counts = {}, {}, Counter()
    for host in sorted({owner for owner, _ in cases.values()} - {"device"}):
        if host == "pages":
            if pages is None:
                continue  # Pages is produced by a different workflow.
            directory = pages
        else:
            directory = root / ("ci-ui-workflow-results" if host == "web" else "ci-native-" + host)
        meta, rows = replay(cases, entries, commit, host, directory, None if host == "pages" else run_id)
        hosts[host] = meta
        counts.update(meta["counts"])
        workflows.update(rows)
    manual = [key for key, (owner, _) in cases.items() if owner == "device"]
    external = [key for key in cases if key not in workflows and key not in manual]
    return {"commit": commit, "hosts": hosts, "counts": dict(counts), "workflows": workflows,
            "external": external, "manual": manual}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--evidence", type=Path, required=True, help="parent directory of the unpacked CI artifacts")
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--ci", action="store_true", help="grade CI hosts only, leaving Pages explicitly external")
    group.add_argument("--pages", type=Path, help="include a Pages run at the same commit")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--commit", help="full tested commit, defaults to checkout HEAD")
    args = parser.parse_args()
    commit = args.commit or subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    if not re.fullmatch("[0-9a-f]{40}", commit):
        parser.error("expected a full Git commit")
    cases, entries = load_matrix()
    report = summarize(cases, entries, commit, args.evidence, args.pages, os.environ.get("GITHUB_RUN_ID"))
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    passed, total = report["counts"].get("passed", 0), len(report["workflows"])
    print(f"### 同一候选的证据复核 · `{commit[:12]}` · {passed}/{total}\n")
    print("| 平台 | 通过 | 未通过的流程 |\n| --- | ---: | --- |")
    for host, data in report["hosts"].items():
        issues = [f"{key} ({row['status']})" for key, row in report["workflows"].items()
                  if row["host"] == host and row["status"] != "passed"]
        print(f"| {host} | {data['counts'].get('passed', 0)} | {'、'.join(issues) or '—'} |")
        if "error" in data:
            print(host, data["error"], file=sys.stderr)
    if "B09" in report["workflows"]:
        screen = report["hosts"]["android"].get("firstInstallScreen")
        description = {
            "empty-library": "识别到单个标题和空库提示",
            "repeated-title": "标题重复，需排查重影",
            "unconfirmed": "未确认标题和空库提示",
        }.get(screen, "缺少可复核的全新安装记录")
        print(f"\nAndroid 首次返回前的首页 OCR 显示「{description}」（单列）。")
    if report["external"]:
        print("\n独立工作流另验 " + "、".join(report["external"]))
    print("\n实机单列 " + "、".join(report["manual"]))
    return 0 if passed == total and not any("error" in host for host in report["hosts"].values()) else 1


if __name__ == "__main__":
    sys.exit(main())

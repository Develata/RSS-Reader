"""Recompute feed-limit comparisons and check the recorded UI and storage results."""

import csv
import hashlib
import json
from collections import defaultdict
from datetime import datetime
from pathlib import Path
from statistics import median

ROOT = Path(__file__).resolve().parent
SAMPLES = json.loads((ROOT / "samples.json").read_text(encoding="utf-8"))
MIB = 1 << 20
FULL = SAMPLES["inputs"]["daily-math-all"]


def require(condition, detail):
    if not condition:
        raise ValueError(detail)


def table(name, count, key):
    path = ROOT / f"{name}.csv"
    require(hashlib.sha256(path.read_bytes()).hexdigest() == SAMPLES["files"][path.name], name)
    with path.open(encoding="utf-8", newline="") as source:
        rows = list(csv.DictReader(source))
    require(all(None not in row and None not in row.values() for row in rows), name)
    distinct = {tuple(row[k] for k in key.split()) for row in rows}
    require(len(distinct) == len(rows) == count, f"{name}: row count or duplicates")
    return rows


def cli():
    limits = {"baseline": 8, "control64": 64, "candidate32": 32}
    compare = defaultdict(list)
    bodies = {FULL["bytes"]: FULL["sha256"]}
    for r in table("cli", 74, "series build action sources run decoded"):
        n, size = int(r["sources"]), int(r["decoded"])
        require(n == int(r["requests"]) and n in (1, 4), r)
        require(bodies.setdefault(size, r["sha256"]) == r["sha256"], r)
        valid = size <= limits[r["build"]] * MIB
        seed = 14 if r["action"] == "refresh" else 0
        expected = seed
        if valid:
            expected = int(r["items"]) + (0 if size == FULL["bytes"] else seed)
        require((r["exit"] == "0") == valid, r)
        require(int(r["rows"]) == int(r["html"]) == n * expected, r)
        if seed:
            require(r["seen"] == r["starred"] == "1", r)
        if valid and size == FULL["bytes"]:
            require(int(r["html_bytes"]) == n * 8335961, r)
        if r["series"] in ("paired", "dedicated"):
            compare[r["series"], size, n, r["build"]].append(r)
    require(len(compare) == 12, "missing CLI comparison")
    for key, runs in sorted(compare.items()):
        require(len(runs) == 4 and all(r["exit"] == "0" for r in runs), key)
        rss = median(int(r["max_rss"]) for r in runs) / MIB
        elapsed = median(float(r["ms"]) for r in runs)
        print(*key, f"{rss:.2f} MiB  {elapsed:.2f} ms")


def journeys():
    cases = defaultdict(dict)
    for row in table("journeys", 38, "case step"):
        cases[row["case"]][row["step"]] = row
    require(set(cases) == {"old", "new", "direct", "mixed-old", "mixed-new", "android"}, "cases")
    for name, steps in cases.items():
        old = name.endswith("old")
        require(SAMPLES["flows"][name]["build"] == SAMPLES["base" if old else "candidate"], name)
        marked = steps["mark" if name == "android" else "read-star"]
        stored = marked if old else steps.get("update", marked)
        before = marked if old else steps["repeat"]
        refused = steps["old-limit" if old else "over"]
        require(refused["phase"] == "error", name)
        require(("8 MiB" if old else "32 MiB") in refused["feedback"], name)
        if "mixed" in name:
            require("部分订阅失败" in refused["feedback"], name)
        require(refused["last_success"] == before["last_success"] != "", name)
        count = 14 if old else 144
        checked = [marked, refused, steps["reopen"]] if old else [
            stored, before, refused, steps["recover"], steps["reopen"]
        ]
        for step in checked:
            require(step["content_sha256"] == stored["content_sha256"] != "", name)
            require(int(step["rows"]) == count + (2 if "mixed" in name else 0), name)
            require(int(step["html"]) == count, name)
            require(step["starred"] == step["seen"] == "1", name)
        if not old:
            times = [datetime.fromisoformat(s["last_success"].replace("Z", "+00:00"))
                     for s in (refused, steps["recover"])]
            require(times[1] > times[0], name)
            for step in [before, steps["recover"]]:
                require(step["phase"] == "finished" and step["feedback"] == "没有新文章。", name)
            if name != "direct":
                require(stored["phase"] == "finished" and stored["feedback"] == "新增 130 篇文章。", name)
                require(int(stored["rows"]) - int(marked["rows"]) == 130, name)
    for field in ["reader_sha256", "content_sha256"]:
        require(cases["new"]["reopen"][field] == cases["android"]["reopen"][field] != "", field)
    return cases["new"]["reopen"]["reader_sha256"]


def mobile(reader):
    for r in table("android", 10, "sources step"):
        if r["step"] == "first":
            require(r["feedback_or_hash"] == f"新增 {574 * int(r['sources'])} 篇文章。", r)
        if r["step"] == "second":
            require(r["feedback_or_hash"] == "没有新文章。", r)
        if r["step"] == "reader":
            require(r["feedback_or_hash"] == reader, r)
            print(f"Android {r['sources']} sources: VmHWM {int(r['vm_hwm_kib']) / 1024:.2f} MiB")
    for data in table("queue", 5, "offered extra_key_bytes"):
        r = {k: int(v) for k, v in data.items()}
        require(r["jobs"] * r["charge"] == r["total"] <= r["global_budget"], r)
        require(r["admitted"] <= r["article_count"] and r["charge"] <= r["job_budget"], r)
        if r["offered"] == 144:
            require(r["admitted"] == 144 and r["charge"] == 48528, r)


if __name__ == "__main__":
    cli()
    mobile(journeys())
    marks = SAMPLES["mixed_ms"]
    require(marks["normal-published"] < marks["mixed-end"] < marks["retry-end"], marks)
    print("Feed samples verified.")

"""Check the recorded samples and recompute medians without running the product."""

import csv
import hashlib
import json
from collections import Counter
from itertools import product
from pathlib import Path
from statistics import median

ROOT = Path(__file__).resolve().parent
MIB = 1 << 20


def require(ok, message):
    if not ok:
        raise ValueError(message)


def values(row, keys):
    return tuple(row[key] for key in keys.split())


def check_rows(name, count, keys):
    file = ROOT / f"{name}.csv"
    with file.open(encoding="utf-8", newline="") as stream:
        rows = list(csv.DictReader(stream))
    unique = {values(r, keys) for r in rows}
    require(len(unique) == len(rows) == count, f"{name} missing or repeated sample")
    require(all(None not in r and None not in r.values() for r in rows), f"{name} malformed row")
    return rows


def same_result(rows, keys, result):
    reference = {}
    for row in rows:
        key = values(row, keys)
        recorded = values(row, result)
        require(recorded == reference.setdefault(key, recorded), f"{key} inconsistent {result}")


def compare(rows, builds, column, scale=1, **case):
    samples = {key: [] for key in builds.split()}
    for row in rows:
        if row["build"] in samples and all(row[k] == str(v) for k, v in case.items()):
            fields = [k for k in row if k.startswith("ns_")] if column == "ns_*" else [column]
            samples[row["build"]].extend(float(row[k]) for k in fields)
    sizes = {len(v) for v in samples.values()}
    require(len(sizes) == 1 and 0 not in sizes, f"{case} incomplete pair")
    print(column, *case.values(), *(round(median(v) / scale, 4) for v in samples.values()))


def main():
    hashes = json.loads((ROOT / "samples.json").read_text(encoding="utf-8"))
    for name, expected in hashes["files"].items():
        require(hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == expected, name)
    history = check_rows("history", 324, "build run trial history returned")
    mix = check_rows("mix", 84, "build run trial case")
    payload = check_rows("payload", 216, "build run trial bytes case")
    rss = check_rows("resident", 24, "build run html_kib")
    projection = check_rows("projection", 96, "build run entries mode path")
    alloc = check_rows("projection-alloc", 96, "build seed n mode case")
    redraw = check_rows("rerender", 360, "build run sources selected trial")
    html = check_rows("html", 120, "build run case path")
    html_alloc = check_rows("html-alloc", 30, "build case path")
    same_result(html + html_alloc, "case path", "input_bytes output_bytes")
    stress = check_rows("stress", 78, "build run fixture")
    identity = check_rows("stress-identity", 13, "fixture")
    require(Counter(r["fixture"] for r in stress) == {r["fixture"]: 6 for r in identity}, "stress")
    workers = check_rows("worker", 132, "fixture build run body")
    extra = check_rows("worker-base", 48, "fixture build run body")
    for row in workers + extra:
        hits = 1 + 5 * int(row["count"]) if row["fixture"] == "miss" else 0
        require(int(row["loopback_404_hits"]) == hits, "unexpected request count")
    check_rows("sqlite-cache", 16, "readers fields")
    http = check_rows("http", 48, "build run fixture_bytes sources")
    same_result(http, "fixture_bytes sources", "embedded_copies output_bytes sha256")
    writes = check_rows("writeback", 48, "build run mode source_bytes")
    same_result(writes, "source_bytes", "stored_bytes sha256")
    for row in writes:
        require(int(row["stored_bytes"]) == int(row["source_bytes"]) + 21, "writeback length")
    taps = check_rows("android-taps", 14, "run query")
    exits = check_rows("android-exits", 8, "api pid")
    require(all(r["reason"] == "EXIT_SELF" and r["status"] == r["late_markers"] == "0"
                for r in exits), "unexpected exit")
    require(Counter((r["api"], r["suite"]) for r in exits) ==
            dict.fromkeys(product(("35", "36"), ("home", "release-exit")), 2), "exit coverage")
    require(all(r["tap"] == "PASS" and r["strict_nonempty_focus_first"] == "False"
                and r["contracted"] == "False" for r in taps), "tap classification")
    require(sum(r["nonempty_focus_first"] == "True" for r in taps) == 7, "focus-first count")
    require(sum(r["ime_frame_px"] == "912" for r in taps) == 4, "IME observations")
    print(hashes["candidate"], len(hashes["files"]), "files checked")
    for n in (0, 1, 100):
        compare(history, "base final", "refresh_us", 1000, history=250000, returned=n)
    for kind in ("new", "retitled", "mixed"):
        compare(mix, "base final", "refresh_us", 1000, case=kind)
    for size, kind in ((512, "changed"), (4194304, "same")):
        compare(payload, "base final", "refresh_us", 1000, bytes=size, case=kind)
    for size in (4096, 8192):
        compare(rss, "base final", "maximum_rss_bytes", MIB, html_kib=size)
    for mode in ("Time", "Source"):
        compare(projection, "before after", "ns", 1000, entries=5000, mode=mode, path="presenter")
        compare(alloc, "before final", "peak_live_bytes", seed=0, n=5000, mode=mode, case="cold")
    for pair in ("filter-before filter-arc", "query-keysbefore query-shared"):
        compare(redraw, pair, "ns_per_render", 1000, sources=5000, selected=2500)
    compare(html, "before retained", "ns_*", 1e6, case="paragraphs", path="reader")
    compare(html_alloc, "before retained", "allocations", case="paragraphs", path="display")
    compare(stress, "before retained", "elapsed_ms", fixture="corpus:1")
    for fixture, body in (("worker", "long"), ("worker", "text"), ("miss", "text")):
        compare(workers, "before retained", "ns_*", 1e6, fixture=fixture, body=body)
        compare(workers, "before retained", "peak_rss", MIB, fixture=fixture, body=body)
        compare(extra, "before-base with-base", "peak_rss", MIB, fixture=fixture, body=body)
    for count in (7, 9):
        compare(http, "original retained", "peak_live_bytes", MIB, fixture_bytes=2 * MIB, sources=count)
    for mode in ("reader", "background"):
        compare(writes, "before-base with-base", "requested_bytes", mode=mode, source_bytes=655360)


if __name__ == "__main__":
    main()

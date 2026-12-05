"""Summarize the archived measurements; times are in milliseconds."""
import csv
import math
import statistics
from collections import defaultdict
from pathlib import Path


HERE = Path(__file__).resolve().parent


def read(name):
    with (HERE / name).open(newline="", encoding="utf-8") as source:
        return list(csv.DictReader(source))


def percentiles(values):
    ordered = sorted(values)
    return round(statistics.median(ordered), 2), round(ordered[math.ceil(len(ordered) * 0.95) - 1], 2)


def show_phases(name, order_hashes):
    rows = read(name)
    assert len(rows) == 320
    by_cell = defaultdict(list)
    for row in rows:
        page = (row["count"], row["mode"], row["next"])
        assert order_hashes.setdefault(page, row["orderHash"]) == row["orderHash"]
        by_cell[row["count"], row["mode"], row["build"]].append(row)
    for (count, mode, build), group in sorted(by_cell.items()):
        assert len(group) == 40
        metrics = ("dom", "twoRaf") if build == "official" else ("full", "model", "directory", "presenter")
        print(name, count, mode, build,
              {metric: percentiles(float(r[metric]) for r in group) for metric in metrics})


def show_pairs(name):
    rows = read(name)
    assert len(rows) == 960
    by_cell = defaultdict(lambda: defaultdict(dict))
    for row in rows:
        pair = int(row["pair"])
        turn = (row["previous"], row["next"])
        slots = by_cell[row["count"], row["mode"]][pair]
        cell = slots.setdefault(int(row["slot"]), {})
        assert turn not in cell
        cell[turn] = row
    for (count, mode), pairs in sorted(by_cell.items()):
        dom = {"A": [], "B": []}
        frames = {"A": [], "B": []}
        aa, ab = [], []
        assert len(pairs) == 12
        for _, slots in sorted(pairs.items()):
            left, right = slots[1], slots[2]
            assert len(left) == 10 and left.keys() == right.keys()
            first = next(iter(left.values()))["arm"]
            second = next(iter(right.values()))["arm"]
            sign = 1 if first == "A" else -1
            delta = statistics.median(sign * (float(left[t]["dom"]) - float(right[t]["dom"])) for t in left)
            if first == second:
                assert first == "A"
                aa.append(round(delta, 2))
            else:
                ab.append(round(delta, 2))
                for arm, sample in ((first, left), (second, right)):
                    dom[arm].extend(float(r["dom"]) for r in sample.values())
                    frames[arm].extend(float(r["twoRaf"]) for r in sample.values())
        assert len(aa) == 4 and len(ab) == 8
        print(name, count, mode, "DOM", {arm: percentiles(v) for arm, v in dom.items()},
              "two rAF", {arm: percentiles(v) for arm, v in frames.items()}, "AA", aa, "AB", ab)


if __name__ == "__main__":
    hashes = {}
    for filename in ("baseline.csv", "candidate.csv"):
        show_phases(filename, hashes)
    for filename in ("experiment-pairs.csv", "final-pairs.csv"):
        show_pairs(filename)

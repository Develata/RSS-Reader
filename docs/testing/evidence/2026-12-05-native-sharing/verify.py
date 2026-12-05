"""Check the inventory against its Git baseline and exercise nine shell-independent rules."""

from argparse import ArgumentParser
from collections import Counter
import csv
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = "fcbc09d142acd02b1ba78ff5048a137ee348d0fc"
APP = ROOT / "crates/rssr-app/src"
MODULES = (
    "components/entry_filters/source_draft.rs",
    "pages/entries_page/directory/controller.rs",
    "pages/entries_page/directory/window.rs",
    "pages/entries_page/pull_refresh/gesture.rs",
    "hooks/use_mobile_back_navigation/policy.rs",
    "ui/reading_position/controller.rs",
    "ui/shell/settings_read_lifecycle.rs",
    "pages/settings_page/sync/state.rs",
    "pages/settings_page/themes/theme_preset.rs",
)


def check_map():
    tracked = subprocess.check_output(
        ["git", "ls-tree", "-r", "--name-only", BASE, "crates", "android"],
        cwd=ROOT, text=True, encoding="utf-8",
    ).splitlines()
    rust_and_js = {p for p in tracked if p.startswith("crates/") and "/src/" in p
                   and p.endswith((".rs", ".js"))}
    android = {p for p in tracked if p.startswith("android/") and p.endswith((".kt", ".java"))}
    expected = rust_and_js | android
    with (HERE / "source-map.tsv").open(encoding="utf-8", newline="") as source:
        rows = list(csv.DictReader(source, delimiter="\t"))
    counts = Counter(row["path"] for row in rows)
    if expected != set(counts) or any(n != 1 for n in counts.values()):
        raise ValueError(f"Missing {sorted(expected - counts.keys())}, "
                         f"extra {sorted(counts.keys() - expected)}, "
                         f"duplicates {sorted(path for path, n in counts.items() if n > 1)}")
    if any(not row["归属"] or not row["职责"] for row in rows):
        raise ValueError("Missing ownership or responsibility")
    items = {str(n) for n in range(1, 14)}
    referenced = set()
    for row in rows:
        value = row["工作项"]
        if value == "—" and row["归属"] not in {"含待抽规则", "壳内规则", "库入口待开放"}:
            continue
        numbers = set(value.split(","))
        if not numbers <= items:
            raise ValueError(f"Invalid work item reference in {row['path']}: {value}")
        referenced.update(numbers)
    if referenced != items:
        raise ValueError(f"Unreferenced work items: {sorted(items - referenced)}")
    print(f"{len(rows)} paths match {BASE[:8]}: "
          f"{dict(sorted(Counter(Path(p).suffix for p in counts).items()))}", flush=True)


def test_rules():
    # The inventory is frozen. The tests always use the actual files in the current checkout.
    modules_in_app = list(MODULES)
    moved = [path for path in ("pages/entries_page/directory/controller.rs",
                               "components/entry_filters/source_draft.rs",
                               "ui/reading_position/controller.rs") if not (APP / path).is_file()]
    if moved:
        subprocess.run(["cargo", "test", "--locked", "-p", "rssr-presentation", "--lib"],
                       cwd=ROOT, check=True)
        modules_in_app = [path for path in modules_in_app if path not in moved]
    inputs = [str((APP / path).relative_to(ROOT)) for path in MODULES]
    changed = subprocess.check_output(
        ["git", "diff", "--name-only", BASE, "--", *inputs, "crates/rssr-api",
         "crates/rssr-application", "crates/rssr-domain", "Cargo.toml", "Cargo.lock",
         "scripts/check_rule_boundary.py"], cwd=ROOT, text=True, encoding="utf-8",
    ).splitlines()
    print(f"Testing current checkout. Changed paths among the audit inputs: {len(changed)}",
          flush=True)
    sys.path.insert(0, str(ROOT / "scripts"))
    from check_rule_boundary import build_dependencies

    target = ROOT / "target"
    libraries, directories, _ = build_dependencies("rssr-api", target)
    with TemporaryDirectory(prefix="native-sharing-", dir=target) as scratch:
        source = Path(scratch) / "supplementary.rs"
        exe = Path(scratch) / ("supplementary.exe" if os.name == "nt" else "supplementary")
        modules = []
        for relative in modules_in_app:
            path = APP / relative
            literal = json.dumps(path.as_posix(), ensure_ascii=False)
            modules.append(f"#[path = {literal}] mod {path.parent.name}_{path.stem};")
        source.write_text("#![allow(dead_code)]\n" + "\n".join(modules) + "\n", encoding="utf-8")
        command = ["rustc", "--edition=2024", "--test", "--deny=warnings", str(source), "-o", str(exe)]
        for name in ("rssr_application", "serde", "serde_json", "time", "url"):
            command.extend(["--extern", f"{name}={libraries[name]}"])
        for directory in sorted(directories):
            command.extend(["-L", f"dependency={directory}"])
        subprocess.run(command, cwd=ROOT, check=True)
        subprocess.run([str(exe)], cwd=ROOT, check=True)


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--map-only", action="store_true", help="check the frozen file list only")
    args = parser.parse_args()
    check_map()
    if not args.map_only:
        test_rules()

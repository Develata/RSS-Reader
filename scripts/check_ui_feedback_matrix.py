"""Fail CI when a public UI entry or the scenario named by a matrix row goes missing."""
from pathlib import Path
import re
import sys


ROOT = Path(__file__).resolve().parents[1]
MATRIX = ROOT / "docs/testing/release-ui-coverage-matrix.md"
ATTRIBUTE = r"data-(?:action|nav|field)"
PUBLIC_RSX = re.compile(r'"' + ATTRIBUTE + r'"\s*:\s*"([a-z][a-z0-9-]+)"')
PUBLIC_JS = re.compile(r"""setAttribute\(['"]""" + ATTRIBUTE + r"""['"],\s*['"]([a-z][a-z0-9-]+)['"]""")
CASE = re.compile(r"[A-Z]\d{2}")


def main():
    suites, entries, covered, cases, errors = {}, set(), set(), set(), []
    for line in MATRIX.read_text(encoding="utf-8").splitlines():
        suite = re.fullmatch(r"\| `([A-Z]+)` \| \[[^]]+\]\(([^)]+)\) \|", line)
        if suite:
            name, link = suite.groups()
            path = (MATRIX.parent / link).resolve()
            if not path.is_file() or not path.is_relative_to(ROOT):
                errors.append(f"{name}: cannot read {link}")
            elif name in suites:
                errors.append(f"duplicate suite {name}")
            else:
                suites[name] = path.read_text(encoding="utf-8")
            continue
        cells = [cell.strip() for cell in line.strip("|").split("|")]
        if not CASE.fullmatch(cells[0]):
            continue
        case = cells[0]
        if case in cases or len(cells) != 6 or not all(cells):
            errors.append(f"{case}: duplicate or incomplete workflow row")
            continue
        cases.add(case)
        covered.update(re.findall(r"`([a-z][a-z0-9-]+)`", cells[1]))
        refs = re.findall(r"`([A-Z]+)/([^`]+)`", cells[-1])
        if not refs:
            errors.append(f"{case}: missing executable scenario")
        for name, scenario in refs:
            if scenario not in suites.get(name, ""):
                errors.append(f"{case}: cannot find {name}/{scenario}")

    for source in (ROOT / "crates/rssr-app/src").rglob("*"):
        if source.suffix in {".rs", ".js"}:
            pattern = PUBLIC_RSX if source.suffix == ".rs" else PUBLIC_JS
            entries.update(pattern.findall(source.read_text(encoding="utf-8")))
    for entry in sorted(entries - covered):
        errors.append(f"unmapped UI entry: {entry}")
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print(f"{len(cases)} workflows, {len(entries)} literal UI entry names, {len(suites)} executable sources")
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Compile and test production UI rules using only their non-UI Cargo dependencies."""
import argparse
import json
import os
from pathlib import Path
import subprocess


ROOT = Path(__file__).resolve().parent.parent
# Each key names the corresponding rssr-app/tests/<name>_rules.rs harness.
SUITES = {
    "entries": ("rssr-presentation", ("rssr_domain", "rssr_presentation")),
    "entries_state": ("rssr-presentation/command-types", ("rssr_api", "rssr_domain", "rssr_presentation", "time")),
    "feeds": ("rssr-presentation/command-types", ("rssr_api", "rssr_application", "rssr_domain", "rssr_presentation", "time", "url")),
    "settings": ("rssr-presentation/command-types", ("rssr_api", "rssr_application", "rssr_domain", "rssr_presentation")),
    "reader": ("rssr-presentation/commands", ("rssr_api", "rssr_domain", "rssr_presentation", "serde", "url")),
}


def build_dependencies(package, target):
    crate, _, feature = package.partition("/")
    selection = ["-p", crate]
    if feature:
        selection.extend(["--features", package])
    build = subprocess.run(
        ["cargo", "build", "--lib", *selection, "--locked", "--target-dir", str(target),
         "--message-format=json-render-diagnostics"],
        cwd=ROOT, text=True, encoding="utf-8", stdout=subprocess.PIPE, check=True,
    )
    libraries = {}
    directories = set()
    compiled = set()
    for line in build.stdout.splitlines():
        artifact = json.loads(line)
        if artifact.get("reason") != "compiler-artifact":
            continue
        name = artifact["target"]["name"]
        compiled.add(name)
        for filename in artifact["filenames"]:
            # Include proc-macro and transitive artifact directories from this build.
            path = Path(filename)
            directories.add(path.parent)
            if path.suffix == ".rlib":
                libraries[name] = path
    forbidden = sorted(
        name for name in compiled if name.startswith(("dioxus", "web_sys", "wry", "tao"))
    )
    if forbidden:
        raise RuntimeError(f"UI dependencies in {package}: {forbidden}")
    if package in ("rssr-presentation", "rssr-presentation/command-types"):
        forbidden = {"rssr_infra", "rusqlite", "reqwest"}
        if package == "rssr-presentation":
            forbidden.update({"rssr_api", "rssr_application", "tokio"})
        if unexpected := compiled.intersection(forbidden):
            raise RuntimeError(f"Unexpected {package} dependencies: {sorted(unexpected)}")
    return libraries, directories, compiled


def check_suite(name, externs, dependencies, target):
    libraries, directories, compiled = dependencies
    executable = target / (name + ("-rules.exe" if os.name == "nt" else "-rules"))
    command = [
        "rustc", "--edition=2024", "--test", "--deny=warnings", f"--crate-name={name}_rules",
        f"crates/rssr-app/tests/{name}_rules.rs", "-o", str(executable),
    ]
    for crate in externs:
        command.extend(["--extern", f"{crate}={libraries[crate]}"])
    for directory in sorted(directories):
        command.extend(["-L", f"dependency={directory}"])
    subprocess.run(command, cwd=ROOT, check=True)
    tests = subprocess.run([str(executable)], cwd=ROOT, text=True, encoding="utf-8",
                           stdout=subprocess.PIPE)
    print(tests.stdout, end="", flush=True)
    tests.check_returncode()
    receipt = {"externCrates": list(externs), "compiledDependencies": sorted(compiled),
               "rustc": command, "result": tests.stdout, "frameworkFree": True}
    (target / f"{name}-rule-boundary.json").write_text(
        json.dumps(receipt, ensure_ascii=False, indent=2), encoding="utf-8"
    )


def main(suite=None):
    parser = argparse.ArgumentParser(description=__doc__)
    if suite is None:
        parser.add_argument("suites", choices=SUITES, nargs="+")
    parser.add_argument("--target-dir", type=Path)
    args = parser.parse_args()
    names = [suite] if suite is not None else list(dict.fromkeys(args.suites))
    default_dir = f"{names[0]}-rule-check" if len(names) == 1 else "rule-check"
    target = (args.target_dir or Path("target", default_dir)).resolve()
    target.mkdir(parents=True, exist_ok=True)
    for name in names:
        (target / f"{name}-rule-boundary.json").unlink(missing_ok=True)
    # Cargo replaces the same top-level .rlib when features change. Finish every
    # consumer of a variant before the next build, even for interleaved input.
    groups = {}
    for name in names:
        package, externs = SUITES[name]
        groups.setdefault(package, []).append((name, externs))
    for package, suites in groups.items():
        dependencies = build_dependencies(package, target)
        for name, externs in suites:
            print(f"Checking {name} rules with {package}", flush=True)
            check_suite(name, externs, dependencies, target)


if __name__ == "__main__":
    main()

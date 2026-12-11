"""Package the already built Android library with a private application ID and test DocumentsProvider."""

import argparse
import json
import re
import shutil
import zipfile
from hashlib import sha256
from pathlib import Path

from android_release_apk import package_release
from host import ROOT, checkout, run, sha

PACKAGE = "io.github.develata.rssreader.backpolicytest"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--project", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--target", choices=("aarch64-linux-android", "x86_64-linux-android"), required=True)
    parser.add_argument("--linker", required=True)
    args = parser.parse_args()
    project = args.project.resolve()
    if not project.is_relative_to(ROOT / "target"):
        parser.error("expected the generated Gradle project under target")
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=False)
    module = project / "app"
    gradle = module / "build.gradle.kts"
    main_dir = module / "src/main"
    manifest = main_dir / "AndroidManifest.xml"
    provider = main_dir / "kotlin/dev/dioxus/main/ThemeImportDocuments.kt"
    if provider.exists():
        raise ValueError("expected a fresh packaging project")
    original_gradle = gradle.read_bytes()
    original_manifest = manifest.read_bytes()
    updated, count = re.subn(
        rb'(applicationId\s*=\s*")io\.github\.develata\.rssreader(")',
        rb"\g<1>" + PACKAGE.encode() + rb"\2",
        original_gradle,
    )
    if count != 1:
        raise ValueError("unexpected generated applicationId")
    apk = module / "build/outputs/apk/debug/app-debug.apk"
    abi = "arm64-v8a" if args.target.startswith("aarch64") else "x86_64"
    native = f"lib/{abi}/libmain.so"
    with zipfile.ZipFile(apk) as production:
        original_lib = production.read(native)
    release = package_release(project, out)
    try:
        gradle.write_bytes(updated)
        run("node", ROOT / "scripts/android/theme-import/install-fixture.cjs", main_dir)
        run(project / "gradlew", "-p", project, ":app:assembleDebug", "--console=plain")
        with zipfile.ZipFile(apk) as instrumented:
            if instrumented.read(native) != original_lib:
                raise ValueError("test APK contains a different native library")
        shutil.copyfile(apk, out / "host.apk")
    finally:
        gradle.write_bytes(original_gradle)
        manifest.write_bytes(original_manifest)
        provider.unlink(missing_ok=True)
    profile = ROOT / "target" / args.target / "android-release/build"
    libs = sorted(
        p for p in profile.rglob("libsqlite3.a") if any(n.startswith("libsqlite3-sys") for n in p.parts)
    )
    if len({sha(p) for p in libs}) != 1:
        raise ValueError("missing or ambiguous candidate SQLite archive: " + str(profile))
    run(
        "rustc",
        "--edition=2024",
        "--target",
        args.target,
        "-C",
        "linker=" + args.linker,
        "-C",
        "strip=symbols",
        "-L",
        "native=" + str(libs[0].parent),
        ROOT / "scripts/native_back_save_lock.rs",
        "-o",
        out / "save-lock",
    )
    (out / "build.json").write_text(
        json.dumps(
            {
                "commit": checkout(),
                "release": release,
                "package": PACKAGE,
                "abi": abi,
                "apk": sha(out / "host.apk"),
                "lock": sha(out / "save-lock"),
                "libmain": sha256(original_lib).hexdigest(),
            },
            indent=2,
        )
    )


if __name__ == "__main__":
    main()

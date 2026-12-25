"""Build two stable, isolated Android QA packages from the matrix's generated Gradle project."""

import argparse
import json
import os
import re
import shutil
import subprocess
import tempfile
import zipfile
from hashlib import sha256
from pathlib import Path

from android_release_apk import check_r8
from host import ROOT, run, sha

ROLES = {
    "tap": ("tap1a0c", "RSSR Tap 1A", "debug"),
    "cold": ("cold0a01", "RSSR Cold QA", "release"),
}
BASE = "io.github.develata.rssreader"
NATIVE = "lib/arm64-v8a/libmain.so"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def patch_gradle(text, version):
    require(98766 <= version <= 2100000000, "expected a new QA versionCode")
    require(text.count('applicationId = "' + BASE + '"') == 1 and "applicationIdSuffix" not in text,
            "expected unchanged Android applicationId")
    for key, value in (("versionCode", str(version)), ("versionName", f'"qa.{version}"')):
        text, count = re.subn(r"(?m)^(\s*" + key + r"\s*=\s*)[^\n]+$", lambda m: m[1] + value, text)
        require(count == 1, f"unexpected {key}")
    for suffix, _, variant in ROLES.values():
        header = f'getByName("{variant}") {{'
        require(text.count(header) == 1, f"missing or ambiguous {variant} block")
        text = text.replace(header, header + f'\n            applicationIdSuffix = ".{suffix}"')
    return text


def prepare(project, work, version):
    # Never edit the original project or reuse another run's Gradle outputs.
    for name in ["gradlew", "gradlew.bat", "gradle", "gradle.properties", "build.gradle.kts",
                 "settings.gradle", "app/src/main", "app/build.gradle.kts", "app/proguard-rules.pro"]:
        src, dest = project / name, work / name
        dest.parent.mkdir(exist_ok=True, parents=True)
        if src.is_dir():
            shutil.copytree(src, dest)
        else:
            shutil.copy2(src, dest)
    gradle = work / "app/build.gradle.kts"
    gradle.write_text(patch_gradle(gradle.read_text(), version))
    for _, label, variant in ROLES.values():
        res = work / "app/src" / variant / "res/values"
        res.mkdir(parents=True)
        (res / "strings.xml").write_text(f'<resources><string name="app_name">{label}</string></resources>\n')


def verify_input(project, inputs):
    build = json.loads((inputs / "build.json").read_bytes())
    require(re.fullmatch("[a-f0-9]{40}", build["commit"]) and build["abi"] == "arm64-v8a",
            "expected the arm64 matrix build")
    require(sha(inputs / "host.apk") == build["apk"] and sha(inputs / "release.apk") == build["release"]["apk"],
            "matrix APK changed")
    for name in ["host.apk", "release.apk"]:
        with zipfile.ZipFile(inputs / name) as apk:
            require(sha256(apk.read(NATIVE)).hexdigest() == build["libmain"], "matrix native library mismatch")
    native = project / "app/src/main/jniLibs/arm64-v8a/libmain.so"
    require(sha(native) == build["libmain"], "stale Gradle project")
    return build


def read_pins(directory):
    pins = json.loads((directory / "signers.json").read_bytes())
    require(set(pins) == set(ROLES) and all(re.fullmatch("[a-f0-9]{64}", v) for v in pins.values())
            and pins["cold"] != pins["tap"], "expected two distinct pinned QA certificates")
    return pins


def verify_role(role, version, cert, badging, verification):
    suffix, label, _ = ROLES[role]
    package = f"{BASE}.{suffix}"
    require(badging.startswith(f"package: name='{package}' versionCode='{version}' versionName='qa.{version}' "),
            "wrong package or version")
    lines = badging.splitlines()
    require(f"application-label:'{label}'" in lines and "native-code: 'arm64-v8a'" in lines,
            "wrong label or ABI")
    require(("application-debuggable" in lines) == (role == "tap"), "wrong debugging mode")
    digest = re.findall(r"(?im)^.*?certificate SHA-256 digest: ([a-f0-9]{64})$", verification)
    require(digest == [cert], "unexpected signing certificate")
    return package


def sign_cold(tools, directory, unsigned, output):
    key, password = directory / "cold.p12", directory / "cold.pass"
    for f in (key, password):
        require(f.is_file() and not f.is_symlink() and not (f.stat().st_mode & 0o077),
                "missing or insufficiently protected QA signing file")
    run(tools / "apksigner", "sign", "--ks", key, "--ks-key-alias", "rssr-cold-qa",
        "--ks-pass", f"file:{password}", "--v4-signing-enabled", "false", "--out", output, unsigned)


def inspect(tools, apk, role, version, pin, native):
    aapt = tools / ("aapt2.exe" if os.name == "nt" else "aapt2")
    signer = tools / ("apksigner.bat" if os.name == "nt" else "apksigner")
    badging = subprocess.check_output([aapt, "dump", "badging", apk], encoding="utf-8")
    verification = subprocess.check_output([signer, "verify", "--print-certs", apk], encoding="utf-8")
    package = verify_role(role, version, pin, badging, verification)
    with zipfile.ZipFile(apk) as archive:
        require(archive.namelist().count(NATIVE) == 1 and sha256(archive.read(NATIVE)).hexdigest() == native,
                "wrong native library")
    return {"package": package, "versionCode": version, "certificate": pin, "sha256": sha(apk)}


def collect(work, tools, signing, version, build, output):
    pins = read_pins(signing)
    output.mkdir(parents=True, exist_ok=False)
    home = work / "app/build/outputs"
    mapping = check_r8(home)
    shutil.copyfile(home / "apk/debug/app-debug.apk", output / "tap.apk")
    sign_cold(tools, signing, home / "apk/release/app-release-unsigned.apk", output / "cold.apk")
    apks = {role: inspect(tools, output / f"{role}.apk", role, version, pins[role], build["libmain"])
            for role in ROLES}
    report = {"commit": build["commit"], "libmain": build["libmain"], "abi": build["abi"],
              "mapping": mapping, "apks": apks}
    (output / "build.json").write_text(json.dumps(report, indent=2) + "\n")
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--project", type=Path, required=True)
    parser.add_argument("--inputs", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--version-code", type=int, required=True)
    parser.add_argument("--tools", type=Path, required=True)
    parser.add_argument("--signing-dir", type=Path, default=Path.home() / ".local/share/rss-reader/android-qa")
    args = parser.parse_args()
    project, output, signing = (p.resolve() for p in (args.project, args.output, args.signing_dir))
    require(all(p.is_relative_to(ROOT / "target") for p in (project, output)), "use local target directories")
    require(not signing.is_relative_to(ROOT), "signing material must be outside the checkout")
    require(not output.exists(), "use a fresh output directory")
    read_pins(signing)
    build = verify_input(project, args.inputs)
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as temporary:
        work = Path(temporary)
        prepare(project, work, args.version_code)
        run(work / "gradlew", "-p", work, ":app:assembleDebug", ":app:assembleRelease", "--console=plain")
        report = collect(work, args.tools.resolve(), signing, args.version_code, build, output)
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()

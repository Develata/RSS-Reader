"""Reuse or explicitly provision one pinned Android QA app. No reset or installer automation."""

import argparse
import json
import re
import subprocess
from pathlib import Path

from android_field_apks import ROLES, inspect, require


def component(value):
    package, _, activity = value.partition("/")
    require(re.fullmatch(r"[\w.]+", package) and re.fullmatch(r"[\w.$]+", activity), "unknown activity")
    return package, package + activity if activity.startswith(".") else activity


def check_device(shell, model):
    require(shell("getprop", "ro.product.model") == model, "device model changed")
    require(shell("am", "get-current-user") == "0", "expected user 0")
    policy = shell("dumpsys", "window", "policy")
    for field, expected in (("showing", "false"), ("inputRestricted", "false"),
                            ("interactiveState", "INTERACTIVE_STATE_AWAKE")):
        require(re.findall(rf"(?m)^\s*{field}=(\S+)", policy) == [expected], "device locked or state unknown")
    home = shell("cmd", "package", "resolve-activity", "--brief", "--user", "0",
                 "-a", "android.intent.action.MAIN", "-c", "android.intent.category.HOME").splitlines()
    focus = re.findall(r"mCurrentFocus=Window\{\S+ u0 ([^\s}]+)\}", shell("dumpsys", "window", "displays"))
    require(home and len(focus) == 1 and component(focus[0]) == component(home[-1]), "return to the launcher first")


def installed(shell, package):
    listing = shell("pm", "list", "packages", "-u", "--user", "0", package)
    data = shell("dumpsys", "package", package)
    if not listing and data == "Unable to find package: " + package:
        return None
    require(listing == "package:" + package and f"Package [{package}]" in data,
            "ambiguous, missing or retained package")
    users = re.findall(r"(?m)^\s*User (\d+):[^\n]*\binstalled=(true|false)\b", data)
    require([user for user, active in users if active == "true"] == ["0"], "unexpected package users")
    versions = re.findall(r"(?m)^\s*versionCode=(\d+)\b", data)
    require(len(versions) == 1, "ambiguous version")
    path = shell("pm", "path", "--user", "0", package)
    require(re.fullmatch(r"package:/data/app/[A-Za-z0-9~_+=./-]+/base\.apk", path), "expected one installed APK")
    file = path.removeprefix("package:")
    result = shell("sha256sum", file)
    require(re.fullmatch(r"[a-f0-9]{64}  " + re.escape(file), result), "unreadable installed APK")
    return {"versionCode": int(versions[0]), "sha256": result[:64]}


def decide(before, target, previous, first):
    if before == target:
        return "reuse"
    if before is None:
        require(first and not previous, "first installation not enabled")
        return "install"
    require(not first and before["sha256"] == previous, "unexpected installed APK")
    require(before["versionCode"] < target["versionCode"], "version must increase")
    return "update"


def provision(adb, model, apk, info, previous, first, report):
    def shell(*args):
        return adb("shell", *args)

    target = {k: info[k] for k in ("sha256", "versionCode")}
    check_device(shell, model)
    before = installed(shell, info["package"])
    report["before"] = before
    action = decide(before, target, previous, first)
    report["action"] = action
    if action != "reuse":
        check_device(shell, model)
        # -R rejects an existing package, -r preserves the data on update. Never retry or fall back.
        result = adb("install", "-R" if first else "-r", "--user", "0", str(apk))
        require("Success" in result.splitlines(), "installation unconfirmed")
        require(installed(shell, info["package"]) == target, "installed APK does not match the build")
    report["after"] = target


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("serial", "model", "candidate", "certificate", "sha256"):
        parser.add_argument("--" + field, required=True)
    parser.add_argument("--role", choices=ROLES, required=True)
    for field in ("packages", "tools", "output"):
        parser.add_argument("--" + field, type=Path, required=True)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--first-install", action="store_true")
    modes.add_argument("--upgrade-from", metavar="INSTALLED_SHA256")
    args = parser.parse_args()
    build = json.loads((args.packages / "build.json").read_bytes())
    require(re.fullmatch("[0-9a-f]{40}", args.candidate) and build["commit"] == args.candidate,
            "wrong build candidate")
    apk = (args.packages / f"{args.role}.apk").resolve()
    target = build["apks"][args.role]
    require(type(target["versionCode"]) is int and 98766 <= target["versionCode"] <= 2100000000,
            "unexpected QA version")
    info = inspect(args.tools, apk, args.role, target["versionCode"], args.certificate, build["libmain"])
    require(info == target and info["sha256"] == args.sha256, "APK or receipt mismatch")

    def adb(*command):
        result = subprocess.run(["adb", "-s", args.serial, *command], capture_output=True,
                                text=True, encoding="utf-8", errors="replace", timeout=60)
        require(result.returncode == 0, "device command failed, check device before continuing")
        return result.stdout.strip()

    report = {"candidate": args.candidate, "apk": info, "status": "incomplete"}
    with args.output.open("x", encoding="utf-8") as record:
        try:
            provision(adb, args.model, apk, info, args.upgrade_from, args.first_install, report)
            report["status"] = "verified"
        finally:
            json.dump(report, record, indent=2)
            record.write("\n")
    print(report["action"], info["package"], info["sha256"])


if __name__ == "__main__":
    main()

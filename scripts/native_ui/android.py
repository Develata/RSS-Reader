"""Install only into an empty emulator test namespace, with per-suite SQLite and ADB ownership."""

import json
import subprocess
import time
from contextlib import contextmanager
from dataclasses import dataclass
from pathlib import Path

from android_package import PACKAGE
from host import checkout, run, sha, wait_page


@dataclass(frozen=True)
class Emulator:
    serial: str
    inputs: Path
    build: dict

    def adb(self, *args, **kwargs):
        return run("adb", "-s", self.serial, *args, **kwargs)

    def read(self, *args):
        return self.adb(*args, capture_output=True, text=True).stdout.strip()

    def wait_for_process(self):
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            pid = subprocess.run(
                ["adb", "-s", self.serial, "shell", "pidof", "-s", PACKAGE],
                capture_output=True,
                text=True,
                check=False,
            ).stdout.strip()
            if pid.isdigit():
                return int(pid)
            time.sleep(0.25)
        raise TimeoutError("Android Activity did not start its process")

    def write_private(self, path, data):
        self.adb("shell", "-T", f"run-as {PACKAGE} sh -c 'cat > {path}'", input=data)

    @contextmanager
    def session(self, work, seed):
        if self.read("shell", "pm", "clear", PACKAGE) != "Success":
            raise RuntimeError("could not reset the isolated test package")
        self.adb("shell", "run-as", PACKAGE, "mkdir", "-p", "files/RSS-Reader")
        source = seed / "library.sqlite3"
        target = "files/RSS-Reader/library.sqlite3"
        self.write_private(target, source.read_bytes())
        if self.read("shell", "run-as", PACKAGE, "sha256sum", target).split()[0] != sha(source):
            raise RuntimeError("installed SQLite seed does not match the candidate fixture")
        self.write_private("files/RSS-Reader/.android-storage-v1", b"rss-reader Android filesDir v1\n")
        self.write_private("files/native-back-save-lock", (self.inputs / "save-lock").read_bytes())
        self.adb("shell", "run-as", PACKAGE, "chmod", "500", "files/native-back-save-lock")
        self.adb("shell", "am", "start", "-W", "-n", PACKAGE + "/dev.dioxus.main.MainActivity")
        pid = self.wait_for_process()
        port = int(self.read("forward", "tcp:0", f"localabstract:webview_devtools_remote_{pid}"))
        cdp = f"http://127.0.0.1:{port}"
        try:
            wait_page(cdp, lambda: self.read("shell", "pidof", "-s", PACKAGE) == str(pid))
            yield {
                "platform": "android",
                "serial": self.serial,
                "pid": pid,
                "package": PACKAGE,
                "apk": str(self.inputs / "host.apk"),
                "source": self.build["commit"],
                "artifactSha256": self.build["apk"],
                "lockHelperSha256": self.build["lock"],
                "fixtureEntries": 100,
                "cdp": cdp,
                "abi": self.build["abi"],
            }
        finally:
            # A CDP disconnect alone cannot establish whether the process crashed.
            with (work / "crash.log").open("wb") as crash:
                subprocess.run(
                    ["adb", "-s", self.serial, "logcat", "-d", "-b", "crash", f"--pid={pid}", "-v", "epoch"],
                    stdout=crash,
                    check=False,
                )
            if work.name == "files":
                # Collect resume times only. Document URIs and intent data are not needed.
                events = subprocess.run(
                    ["adb", "-s", self.serial, "logcat", "-d", "-b", "events", "-v", "epoch",
                     "-s", "wm_on_resume_called:I"],
                    stdout=subprocess.PIPE,
                    check=False,
                )
                with (work / "picker.log").open("wb") as picker:
                    for line in events.stdout.splitlines(keepends=True):
                        if b"documentsui.picker.PickActivity" in line:
                            picker.write(line)
            if work.name == "reader":
                # Match B08 wallMs to the app's IME callbacks, including late onHidden.
                with (work / "ime.log").open("wb") as ime:
                    subprocess.run(
                        ["adb", "-s", self.serial, "logcat", "-d", f"--pid={pid}", "-v", "epoch", "-s", "ImeTracker:I"],
                        stdout=ime,
                        check=False,
                    )
            with (work / "app.log").open("wb") as log:
                subprocess.run(
                    ["adb", "-s", self.serial, "logcat", "-d", f"--pid={pid}", "-t", "1500"],
                    stdout=log,
                    check=False,
                )
            if any(
                row.split()[:2] == [self.serial, f"tcp:{port}"]
                for row in self.read("forward", "--list").splitlines()
            ):
                self.adb("forward", "--remove", f"tcp:{port}")
            self.adb("shell", "am", "force-stop", PACKAGE)


@contextmanager
def installed_emulator(args):
    binary = args.binary.resolve()
    build = json.loads((binary / "build.json").read_text())
    apk, helper = binary / "host.apk", binary / "save-lock"
    if (build["commit"], build["package"], build["apk"], build["lock"]) != (
        checkout(),
        PACKAGE,
        sha(apk),
        sha(helper),
    ):
        raise ValueError("Android package inputs do not match this candidate")
    if not args.serial or not args.serial.startswith("emulator-"):
        raise ValueError("expected a fresh emulator serial")
    device = Emulator(args.serial, binary, build)
    read = device.read
    if read("shell", "getprop", "ro.kernel.qemu") != "1" or build["abi"] not in read(
        "shell", "getprop", "ro.product.cpu.abilist"
    ).split(","):
        raise ValueError("the target emulator cannot execute the candidate ABI")
    if read("shell", "pm", "list", "packages", PACKAGE):
        raise ValueError("refusing to replace an existing test package")
    if any("tcp:9299" in row.split() for row in read("reverse", "--list").splitlines()):
        raise ValueError("test fixture reverse port already owned")
    device.adb("install", str(apk))
    try:
        if read("shell", "run-as", PACKAGE, "pwd") != "/data/user/0/" + PACKAGE:
            raise ValueError("unexpected package data directory")
        device.adb("reverse", "--no-rebind", "tcp:9299", "tcp:9299")
        try:
            yield device.session
        finally:
            if any("tcp:9299" in row.split() for row in read("reverse", "--list").splitlines()):
                device.adb("reverse", "--remove", "tcp:9299")
    finally:
        device.adb("uninstall", PACKAGE)

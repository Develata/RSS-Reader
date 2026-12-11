"""Install only into an empty emulator test namespace, with per-suite SQLite and ADB ownership."""
from contextlib import contextmanager
import json
import subprocess

from host import checkout, run, sha, wait_page
from android_package import PACKAGE


@contextmanager
def installed_emulator(args):
    binary = args.binary.resolve()
    build = json.loads((binary / "build.json").read_text())
    apk, helper = binary / "host.apk", binary / "save-lock"
    if (build["commit"], build["package"], build["apk"], build["lock"]) != (checkout(), PACKAGE, sha(apk), sha(helper)):
        raise ValueError("Android package inputs do not match this candidate")
    if not args.serial or not args.serial.startswith("emulator-"):
        raise ValueError("expected a fresh emulator serial")
    adb = ["adb", "-s", args.serial]

    def read(*args):
        return subprocess.check_output([*adb, *args], text=True).strip()

    if read("shell", "getprop", "ro.kernel.qemu") != "1" or build["abi"] not in read("shell", "getprop", "ro.product.cpu.abilist").split(","):
        raise ValueError("the target emulator cannot execute the candidate ABI")
    if read("shell", "pm", "list", "packages", PACKAGE):
        raise ValueError("refusing to replace an existing test package")
    if any("tcp:9299" in row.split() for row in read("reverse", "--list").splitlines()):
        raise ValueError("test fixture reverse port already owned")
    run(*adb, "install", str(apk))
    try:
        if read("shell", "run-as", PACKAGE, "pwd") != "/data/user/0/" + PACKAGE:
            raise ValueError("unexpected package data directory")
        run(*adb, "reverse", "--no-rebind", "tcp:9299", "tcp:9299")
        try:
            @contextmanager
            def start(work, seed):
                # Only this newly installed disposable package is cleared between suites.
                if read("shell", "pm", "clear", PACKAGE) != "Success":
                    raise RuntimeError("could not reset the isolated test package")
                def write(path, data):
                    run(*adb, "shell", "-T", f"run-as {PACKAGE} sh -c 'cat > {path}'", input=data)
                run(*adb, "shell", "run-as", PACKAGE, "mkdir", "-p", "files/RSS-Reader")
                write("files/RSS-Reader/library.sqlite3", (seed / "library.sqlite3").read_bytes())
                write("files/RSS-Reader/.android-storage-v1", b"rss-reader Android filesDir v1\n")
                write("files/native-back-save-lock", helper.read_bytes())
                run(*adb, "shell", "run-as", PACKAGE, "chmod", "500", "files/native-back-save-lock")
                run(*adb, "shell", "am", "start", "-W", "-n", PACKAGE + "/dev.dioxus.main.MainActivity")
                pid = int(read("shell", "pidof", "-s", PACKAGE))
                port = int(read("forward", "tcp:0", f"localabstract:webview_devtools_remote_{pid}"))
                cdp = f"http://127.0.0.1:{port}"
                try:
                    wait_page(cdp, lambda: read("shell", "pidof", "-s", PACKAGE) == str(pid))
                    yield {"platform": "android", "serial": args.serial, "pid": pid, "package": PACKAGE, "apk": str(apk),
                           "source": build["commit"], "artifactSha256": build["apk"], "lockHelperSha256": build["lock"],
                           "fixtureEntries": 100, "cdp": cdp, "abi": build["abi"]}
                finally:
                    with (work / "app.log").open("wb") as log:
                        subprocess.run([*adb, "logcat", "-d", f"--pid={pid}", "-t", "1500"], stdout=log)
                    run(*adb, "forward", "--remove", f"tcp:{port}")
                    run(*adb, "shell", "am", "force-stop", PACKAGE)
            yield start
        finally:
            run(*adb, "reverse", "--remove", "tcp:9299")
    finally:
        run(*adb, "uninstall", PACKAGE)

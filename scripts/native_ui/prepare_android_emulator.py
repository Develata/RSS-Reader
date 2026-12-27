"""Prepare only the disposable AVD created by run_android_emulator.sh."""

import argparse
import re
import subprocess
import time


def prepare_emulator(adb, serial, avd):
    if not re.fullmatch(r"emulator-\d+", serial) or not avd:
        raise ValueError("expected a dedicated emulator and its AVD name")

    def device(*args):
        return adb("-s", serial, *args).strip()

    def shell(*args):
        return device("shell", *args)

    if (shell("getprop", "ro.kernel.qemu") != "1"
            or device("emu", "avd", "name").splitlines()[:1] != [avd]
            or shell("am", "get-current-user") != "0"):
        raise ValueError("unexpected emulator, AVD or Android user")

    setup = {"device_provisioned": "global", "user_setup_complete": "secure"}
    for key, scope in setup.items():
        shell("settings", "put", scope, key, "1")
    shell("settings", "put", "system", "screen_off_timeout", "1800000")
    shell("svc", "power", "stayon", "true")
    shell("cmd", "connectivity", "airplane-mode", "enable")
    for scale in ("window_animation_scale", "transition_animation_scale", "animator_duration_scale"):
        shell("settings", "put", "global", scale, "0")
    shell("input", "keyevent", "KEYCODE_WAKEUP")
    shell("wm", "dismiss-keyguard")

    # API 35 setup can restore user_setup_complete=0 even after bootanim stops.
    # Wait for the actual launcher and check again after any late writes.
    repaired = False
    for _ in range(60):
        home = shell("cmd", "role", "get-role-holders", "android.app.role.HOME")
        focus = re.findall(r"mCurrentFocus=Window\{\S+ u0 ([\w.]+)/", shell("dumpsys", "window", "displays"))
        flags = {key: shell("settings", "get", scope, key) for key, scope in setup.items()}
        if home and focus == [home]:
            if all(value == "1" for value in flags.values()):
                print(f"Android home ready: {home}, {flags}, repaired={repaired}", flush=True)
                return
            if not repaired:
                for key, value in flags.items():
                    if value == "0":
                        shell("settings", "put", setup[key], key, "1")
                        repaired = True
        time.sleep(0.5)
    raise TimeoutError(f"Android home not ready: home={home!r}, focus={focus}, {flags}")


def run_adb(*args):
    return subprocess.run(["adb", *args], text=True, stdout=subprocess.PIPE, check=True, timeout=10).stdout


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--avd", required=True)
    args = parser.parse_args()
    prepare_emulator(run_adb, args.serial, args.avd)

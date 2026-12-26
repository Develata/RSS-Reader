"""Offline tests for the isolated phone APK builder and provisioning guards."""
import unittest
from copy import deepcopy
from unittest.mock import Mock

from android_field_apks import BASE, ROLES, patch_gradle, verify_role
from android_field_device import decide, installed, provision
from android_installed_relaunch import verify_exit, verify_resume


PACKAGE = BASE + ".tap1a0c"
OLD, NEW = "a" * 64, "b" * 64
TARGET = {"versionCode": 98766, "sha256": NEW}
INFO = {**TARGET, "package": PACKAGE}
HOME = "test.home/.Home"
POLICY = "showing=false\ninputRestricted=false\ninteractiveState=INTERACTIVE_STATE_AWAKE"
PATH = f"/data/app/~~group/{PACKAGE}-abc==/base.apk"


class Fixture:
    def __init__(self, existing=True):
        self.installations = []
        self.policy = POLICY
        self.focus = "test.home/test.home.Home"
        self.current = (98765, OLD) if existing else None

    def __call__(self, *args):
        if args[0] == "install":
            self.installations.append(args)
            self.current = (98766, NEW)
            return "Success"
        command = " ".join(args)
        if command.startswith("shell cmd package resolve-activity"):
            return HOME
        version, digest = self.current or (0, "")
        responses = {
            "shell getprop ro.product.model": "fixture",
            "shell am get-current-user": "0",
            "shell dumpsys window policy": self.policy,
            "shell dumpsys window displays": "mCurrentFocus=Window{abc u0 " + self.focus + "}",
            "shell pm list packages -u --user 0 " + PACKAGE: "package:" + PACKAGE if version else "",
            "shell dumpsys package " + PACKAGE: (f"Package [{PACKAGE}]\n versionCode={version} minSdk=24\n"
                                                 " User 0: installed=true") if version else
                                                 "Unable to find package: " + PACKAGE,
            "shell pm path --user 0 " + PACKAGE: "package:" + PATH,
            "shell sha256sum " + PATH: digest + "  " + PATH,
        }
        return responses[command]


class FieldPackages(unittest.TestCase):
    def test_gradle_identity_survives_versions(self):
        raw = f'applicationId = "{BASE}"\nversionCode = 15\nversionName = "x"\n' + (
            'getByName("debug") {\n}\ngetByName("release") {\n}\n')
        for number in (98766, 98767):
            result = patch_gradle(raw, number)
            for suffix, _, variant in ROLES.values():
                self.assertIn(f'getByName("{variant}") {{\n            applicationIdSuffix = ".{suffix}"', result)
            self.assertIn(f'versionName = "qa.{number}"', result)
            self.assertRaises(ValueError, patch_gradle, result, number)
        self.assertRaises(ValueError, patch_gradle, raw, 98765)
        self.assertRaises(ValueError, patch_gradle, raw.replace("debug", "other"), 98766)

    def test_apk_role_and_signer_must_match(self):
        cert = "V2 Signer: certificate SHA-256 digest: " + NEW + "\n"
        for role, (suffix, label, _) in ROLES.items():
            body = (f"package: name='{BASE}.{suffix}' versionCode='98766' versionName='qa.98766' sdk=34\n"
                    f"application-label:'{label}'\nnative-code: 'arm64-v8a'\n")
            debug = "application-debuggable\n"
            good = body + (debug if role == "tap" else "")
            self.assertEqual(verify_role(role, 98766, NEW, good, cert), BASE + "." + suffix)
            for bad in (body + (debug if role != "tap" else ""), good.replace("." + suffix, ""),
                        good.replace("98766", "98767"), good.replace("arm64-v8a", "x86_64"),
                        good.replace(label, "RSS-Reader")):
                self.assertRaises(ValueError, verify_role, role, 98766, NEW, bad, cert)
            for signer in ("", cert + cert, cert.replace(NEW, OLD)):
                self.assertRaises(ValueError, verify_role, role, 98766, NEW, good, signer)

    def test_update_preserves_data_and_next_run_skips_install(self):
        device = Fixture()
        for action in ["update", "reuse"]:
            report = {}
            provision(device, "fixture", "tap.apk", INFO, OLD, False, report)
            self.assertEqual(report["action"], action)
            self.assertEqual(report["after"], TARGET)
        self.assertEqual(device.installations, [("install", "-r", "--user", "0", "tap.apk")])

    def test_first_install_needs_a_proven_empty_slot(self):
        device = Fixture(existing=False)
        self.assertRaises(ValueError, provision, device, "fixture", "tap.apk", INFO, OLD, False, {})
        provision(device, "fixture", "tap.apk", INFO, None, True, {})
        self.assertEqual(device.installations, [("install", "-R", "--user", "0", "tap.apk")])
        ambiguous = Mock(side_effect=["", ""])
        self.assertRaises(ValueError, installed, ambiguous, PACKAGE)

    def test_unknown_or_retained_install_and_version_regression(self):
        for user in ["User 0: installed=false", "User 0: installed=true\nUser 10: installed=true"]:
            shell = Mock(side_effect=["package:" + PACKAGE, f"Package [{PACKAGE}]\nversionCode=98765\n" + user])
            self.assertRaises(ValueError, installed, shell, PACKAGE)
        for version, pin, first in [(98765, None, False), (98765, NEW, False), (98765, OLD, True),
                                    (98766, OLD, False), (98767, OLD, False)]:
            before = {"versionCode": version, "sha256": OLD}
            self.assertRaises(ValueError, decide, before, TARGET, pin, first)

    def test_foreground_lock_and_identity_are_checked_before_install(self):
        for field, value in (("policy", ""), ("policy", POLICY + "\nshowing=true"),
                             ("focus", "personal/.Home")):
            device = Fixture()
            setattr(device, field, value)
            self.assertRaises(ValueError, provision, device, "fixture", "tap.apk", INFO, OLD, False, {})
            self.assertFalse(device.installations)
        self.assertRaises(ValueError, provision, Fixture(), "another", "tap.apk", INFO, OLD, False, {})

    def test_no_retry_after_cancellation_or_unverified_success(self):
        for result in ("Failure [INSTALL_FAILED_USER_RESTRICTED]", "Success"):
            device = Fixture()
            calls = []

            def adb(*args):
                if args[0] != "install":
                    return device(*args)
                calls.append(args)
                return result

            self.assertRaises(ValueError, provision, adb, "fixture", "tap.apk", INFO, OLD, False, {})
            self.assertEqual(len(calls), 1)


class DelayedExit(unittest.TestCase):
    def setUp(self):
        pkg = BASE + ".cold0a01"
        process = {
            "pid": 21,
            "events": [f"am_proc_start: [0,21,1000,{pkg},activity]",
                       f"wm_finish_activity: [0,99,13,{pkg}/dev.dioxus.main.MainActivity,finish-activity]",
                       f"am_proc_died: [0,21,{pkg},0]"],
            "exitInfo": f"pid=21 realUid=1000 process={pkg} reason=1 (EXIT_SELF) status=0",
            "crash": "",
        }
        state = {"activities": [], "recents": [], "foreground": HOME, "processExit": process}
        self.result = {"identity": {"pid": 21, "package": pkg}, "removed": state,
                       "rechecked": deepcopy(state), "recheckDelayMs": 1500}

    def test_recheck_is_bound_to_the_same_exit(self):
        self.assertEqual(verify_exit(self.result, 13)["pid"], 21)
        for delay in [1499, True, None]:
            self.assertRaises(ValueError, verify_exit, dict(self.result, recheckDelayMs=delay), 13)
        for key, value in (("pid", 22), ("exitInfo", "other " + self.result["removed"]["processExit"]["exitInfo"])):
            data = deepcopy(self.result)
            data["rechecked"]["processExit"][key] = value
            self.assertRaises(ValueError, verify_exit, data, 13)

    def test_resume_needs_the_original_task_on_the_launcher_then_the_original_pid(self):
        pkg = self.result["identity"]["package"]
        reader = {"foreground": pkg + "/dev.dioxus.main.MainActivity", "foregroundTask": 13,
                  "activities": [13], "recents": [13]}
        self.result.update(launcherBefore=HOME, background=dict(reader, foreground=HOME, foregroundTask=7),
                           resumedTask=reader, launches={"release-resume": {
                               "launch": {"pid": "21", "launchState": "HOT"}, "samples": [{"hint": False}]}})
        verify_resume(self.result, 13)
        for key, value in [("foreground", "other/.Window"), ("foregroundTask", 13),
                           ("activities", []), ("recents", [13, 14])]:
            data = deepcopy(self.result)
            data["background"][key] = value
            self.assertRaises(ValueError, verify_resume, data, 13)
        for key, value in [("pid", "22"), ("launchState", "COLD")]:
            data = deepcopy(self.result)
            data["launches"]["release-resume"]["launch"][key] = value
            self.assertRaises(ValueError, verify_resume, data, 13)
        data = deepcopy(self.result)
        data["resumedTask"].update(activities=[14], recents=[14], foregroundTask=14)
        self.assertRaises(ValueError, verify_resume, data, 13)
        self.result["launches"]["release-resume"]["samples"].insert(0, {"hint": True})
        self.assertRaises(ValueError, verify_resume, self.result, 13)

    def test_no_clean_sample_can_hide_a_fault_in_the_other_sample(self):
        for stage in ("removed", "rechecked"):
            for crash in ("Fatal signal 11 (SIGSEGV), fault addr 0x40 in tid 24 (RenderThread)",
                          "Fatal signal 11 (SIGSEGV), fault addr 0x0 in tid 25 (Thread-6)",
                          "FORTIFY: pthread_mutex_lock called on a destroyed mutex"):
                data = deepcopy(self.result)
                data[stage]["processExit"]["crash"] = crash
                self.assertRaisesRegex(ValueError, "crash evidence", verify_exit, data, 13)


if __name__ == "__main__":
    unittest.main()

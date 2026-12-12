"""Counterexamples to a green UI workflow result. No browser or network is required."""
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from android_ui_evidence import release_hint_evidence
from check_ui_feedback_matrix import SOURCES, expand, grade, load_matrix


class WorkflowResultsTests(unittest.TestCase):
    commit = "0123456789abcdef" * 2 + "01234567"

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.cases = {"A01": ("web", [("WEB", "correct feedback")]),
                      "P01": ("pages", [("DEMO", "deep-link-reader")]), "H01": ("device", [])}
        self.report = {"suite": "regression", "preset": "default",
                       "serverBuild": "dev-" + self.commit[:12], "status": "pass",
                       "assertions": [{"name": "correct feedback", "status": "pass"}]}

    def write(self, alias, report):
        path = self.root / SOURCES[alias].path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(report))
        return path

    def receipt(self, profile="web"):
        return grade(self.cases, set(), profile, self.root, self.commit)

    def test_matching_run_records_source_bytes_and_separates_hosts(self):
        raw = self.write("WEB", self.report).read_bytes()
        receipt = self.receipt()
        self.assertEqual(receipt["sources"]["WEB"]["sha256"], hashlib.sha256(raw).hexdigest())
        rows = receipt["workflows"]
        self.assertEqual([rows[key]["status"] for key in self.cases], ["passed", "other-host", "manual"])

    def test_absent_report_and_scenario_are_missing(self):
        self.assertEqual(self.receipt()["workflows"]["A01"]["status"], "missing")
        for name in ["correct feedback extra", "prefix correct feedback"]:
            with self.subTest(name=name):
                self.report["assertions"][0].update(name=name, details="correct feedback")
                self.write("WEB", self.report)
                self.assertEqual(self.receipt()["workflows"]["A01"]["status"], "missing")

    def test_wrong_candidate_preset_suite_and_dirty_build_are_invalid(self):
        for key, value in [("serverBuild", "dev-aabbccddeeff"), ("preset", "amethyst-glass"),
                           ("suite", "feed-smoke"), ("serverBuild", self.report["serverBuild"] + "-dirty-abcdef")]:
            with self.subTest(key=key, value=value):
                self.write("WEB", {**self.report, key: value})
                self.assertEqual(self.receipt()["workflows"]["A01"]["status"], "invalid")

    def test_one_failed_repetition_or_one_skipped_check_blocks_the_row(self):
        for label, expected in [("fail", "failed"), ("skipped", "skipped")]:
            with self.subTest(label=label):
                other = {"name": "correct feedback", "status": label}
                self.write("WEB", {**self.report, "assertions": self.report["assertions"] + [other]})
                self.assertEqual(self.receipt()["workflows"]["A01"]["status"], expected)

    def test_unexpected_page_error_or_aborted_suite_blocks_green_checks(self):
        for change in [{"pageErrors": ["TypeError"]}, {"status": "failed"}]:
            with self.subTest(change=change):
                self.write("WEB", {**self.report, **change})
                self.assertEqual(self.receipt()["workflows"]["A01"]["status"], "failed")

    def test_aborted_suite_keeps_unattempted_witness_distinct_from_failure(self):
        self.cases["A02"] = ("web", [("WEB", "not reached")])
        self.write("WEB", {**self.report, "status": "fail"})
        rows = self.receipt()["workflows"]
        self.assertEqual(rows["A01"]["checks"][0]["status"], "passed")
        self.assertEqual(rows["A01"]["failedSuites"], ["WEB"])
        self.assertEqual(rows["A02"]["checks"][0]["status"], "missing")
        self.assertEqual(rows["A02"]["status"], "missing")

    def test_native_witness_requires_its_own_host_report_and_binary_digest(self):
        self.cases["P03"] = ("macos", [("MAC", "directory-modal")])
        self.write("WEB", self.report)
        self.assertEqual(self.receipt("macos")["workflows"]["P03"]["status"], "missing")
        report = {"suite": "macos_wkwebview", "commit": self.commit, "host": "macOS fixture",
                  "binarySha256": "a" * 64, "status": "passed",
                  "cases": [{"name": "directory-modal", "status": "passed"}]}
        for change, expected in [({}, "passed"), ({"commit": "f" * 40}, "invalid"), ({"binarySha256": ""}, "invalid")]:
            with self.subTest(change=change):
                self.write("MAC", {**report, **change})
                self.assertEqual(self.receipt("macos")["workflows"]["P03"]["status"], expected)

    def test_android_requires_measured_viewport_and_installed_candidate(self):
        self.cases["B01"] = ("android", [("ANDROID", "directory-@width")])
        identity = {"platform": "android", "source": self.commit, "artifactSha256": "a" * 64,
                    "package": "io.github.develata.rssreader.backpolicytest"}
        report = {"suite": "native_back", "status": "passed", "identity": identity,
                  "viewportWidths": [392], "checks": [{"name": "directory-392", "pass": True}]}
        variants = [({}, "passed"), ({"viewportWidths": [390]}, "missing"), ({"viewportWidths": []}, "invalid"),
                    ({"checks": [{"name": "directory", "pass": True}]}, "missing"),
                    ({"cleanupError": "failed to restore the test host"}, "failed")]
        for key, value in [("platform", "windows"), ("package", "wrong"), ("source", "0" * 40),
                           ("artifactSha256", ""), ("sourcePatchSha256", "f" * 64)]:
            variants.append(({"identity": {**identity, key: value}}, "invalid"))
        for change, expected in variants:
            with self.subTest(change=change):
                self.write("ANDROID", {**report, **change})
                row = self.receipt("android")["workflows"]["B01"]
                self.assertEqual(row["status"], expected)
                if expected == "passed":
                    self.assertEqual(row["checks"][0]["name"], "directory-392")

    def android_exit_reports(self):
        package = "io.github.develata.rssreader"
        identity = {"platform": "android", "source": self.commit, "artifactSha256": "a" * 64}

        def active(pkg, task):
            return {"foreground": pkg + "/dev.dioxus.main.MainActivity", "foregroundTask": task,
                    "activities": [task], "recents": [task]}

        def exited():
            return {"foreground": "launcher/.Home", "foregroundTask": 1, "activities": [], "recents": []}

        debug = package + ".backpolicytest"
        home = {"suite": "native_home_exit", "status": "passed", "viewportWidths": [393],
                "identity": {**identity, "package": debug},
                "hintLifetimeMs": 5000, "hintText": "再按一次返回键退出",
                "confirmedExit": {"before": active(debug, 10), "after": exited()},
                "starBeforeExit": {"articleId": "100", "previous": "false", "saved": "true"},
                "relaunch": {"task": active(debug, 11), "articleId": "100", "saved": "true"},
                "rapidExit": exited(), "checks": [{"name": name, "pass": True} for name in (
                    "home-hint-expires-and-rearms", "home-resume-cancels-exit-and-old-timeout",
                    "home-confirmed-back-removes-activity-and-recents", "launcher-opens-new-task-with-saved-article",
                    "home-two-immediate-system-backs-remove-new-task")]}
        release = {"suite": "android_release_exit", "status": "passed", "identity": {
            **identity, "package": package, "debuggable": False, "r8MappingSha256": "b" * 64},
            "checks": [
                {"name": "release-first-back-shows-exit-hint", "pass": True,
                 "facts": {**active(package, 14), "visibleText": home["hintText"]}},
                {"name": "release-confirmed-exit-removes-task", "pass": True, "facts": exited()},
                {"name": "release-relaunch-and-immediate-double-back", "pass": True,
                 "facts": {"fresh": active(package, 15), "after": exited()}},
            ]}
        directory = (self.root / SOURCES["ANDROIDREL"].path).parent
        directory.mkdir(parents=True, exist_ok=True)
        for label in ("release-home", "release-resume", "release-relaunch"):
            (directory / (label + ".xml")).write_text(f'<hierarchy><node package="{package}" text="文章"/></hierarchy>')
        for label, text in [("release-before-back", "文章"), ("release-first-back", home["hintText"])]:
            (directory / (label + ".png")).write_bytes(b"\x89PNG\r\n\x1a\n" + label.encode())
            (directory / (label + ".ocr.txt")).write_text(text)
        return home, release

    def test_rapid_exit_needs_both_the_home_session_and_release(self):
        cases, _ = load_matrix()
        self.cases = {"B11": cases["B11"]}
        self.assertEqual(set(dict(cases["B11"][1])), {"ANDROIDHOME", "ANDROIDREL"})
        home, release = self.android_exit_reports()
        self.write("ANDROIDREL", release)
        self.assertEqual(self.receipt("android")["workflows"]["B11"]["status"], "missing")
        self.write("ANDROIDHOME", {**home, "suite": "native_back"})
        self.assertEqual(self.receipt("android")["workflows"]["B11"]["status"], "invalid")
        self.write("ANDROIDHOME", home)
        self.assertEqual(self.receipt("android")["workflows"]["B11"]["status"], "passed")

    def test_release_exit_requires_the_installed_non_debuggable_production_apk(self):
        self.cases["B10"] = ("android", [("ANDROIDREL", "release-confirmed-exit-removes-task")])
        _, report = self.android_exit_reports()
        for change, expected in [
            ({}, "passed"), ({"debuggable": True}, "invalid"),
            ({"package": report["identity"]["package"] + ".backpolicytest"}, "invalid"),
            ({"r8MappingSha256": ""}, "invalid"),
        ]:
            with self.subTest(change=change):
                self.write("ANDROIDREL", {**report, "identity": {**report["identity"], **change}})
                self.assertEqual(self.receipt("android")["workflows"]["B10"]["status"], expected)
        report["checks"][1]["name"] = "backgrounded"
        self.write("ANDROIDREL", report)
        self.assertEqual(self.receipt("android")["workflows"]["B10"]["status"], "missing")

    def test_exit_rejects_contradictory_results_even_when_all_checks_claim_pass(self):
        cases, _ = load_matrix()
        self.cases = {key: cases[key] for key in ("B09", "B10", "B11")}
        for case, corrupt in [
            ("B09", lambda h, r: h.update(hintLifetimeMs=300)),
            ("B09", lambda h, r: h.update(hintText="已退出")),
            ("B09", lambda h, r: r[0].update(visibleText="已退出")),
            ("B10", lambda h, r: h["confirmedExit"]["after"].update(recents=[10])),
            ("B10", lambda h, r: h["relaunch"].update(task=h["confirmedExit"]["before"])),
            ("B10", lambda h, r: h["relaunch"].update(articleId="99")),
            ("B10", lambda h, r: h["starBeforeExit"].update(previous="true")),
            ("B10", lambda h, r: h["relaunch"].update(saved="false")),
            ("B10", lambda h, r: r[1].update(activities=[14])),
            ("B11", lambda h, r: h["rapidExit"].update(activities=[11])),
            ("B11", lambda h, r: r[2].update(fresh=r[0])),
            ("B11", lambda h, r: r[2]["after"].update(recents=[15])),
        ]:
            with self.subTest(case=case, corrupt=corrupt):
                home, release = self.android_exit_reports()
                corrupt(home, [row["facts"] for row in release["checks"]])
                self.write("ANDROIDHOME", home)
                self.write("ANDROIDREL", release)
                self.assertEqual(self.receipt("android")["workflows"][case]["status"], "invalid")

    def test_relaunch_needs_the_release_home_tree_without_the_old_hint(self):
        cases, _ = load_matrix()
        self.cases = {"B10": cases["B10"]}
        home, release = self.android_exit_reports()
        self.write("ANDROIDHOME", home)
        tree = self.write("ANDROIDREL", release).with_name("release-relaunch.xml")
        original = tree.read_text()
        self.assertEqual(self.receipt("android")["workflows"]["B10"]["status"], "passed")
        for xml in ["<", original.replace("文章", "设置"), original.replace("rssreader", "other"),
                    original.replace('text="文章"', 'text="文章" content-desc="再按一次返回键退出"')]:
            with self.subTest(xml=xml):
                tree.write_text(xml)
                self.assertEqual(self.receipt("android")["workflows"]["B10"]["status"], "invalid")

    def test_search_tap_needs_focus_trusted_touch_and_one_in_place_transition(self):
        cases, _ = load_matrix()
        self.cases = {"B08": cases["B08"]}
        self.assertIn(("ANDROIDREADER", "controls-search-tap-@width"), cases["B08"][1])
        report = {"suite": "native_reader", "status": "passed", "viewportWidths": [393],
                  "identity": {"platform": "android", "source": self.commit, "artifactSha256": "a" * 64,
                               "package": "io.github.develata.rssreader.backpolicytest"},
                  "checks": [{"name": name.replace("@width", "393"), "pass": True} for _, name in cases["B08"][1]]}
        self.write("ANDROIDREADER", report)
        self.assertEqual(self.receipt("android")["workflows"]["B08"]["status"], "invalid")
        base = dict(article="reader:100", ready="true", bars="visible", scroll=1300, search=False)
        point = dict(base, paragraph=True, pointer="touch", trusted=True, selected=False, id=6, focus="toggle-search")
        events = [dict(base, type="start"), dict(base, type="escape", search=True, focus="INPUT"),
                  dict(point, type="pointerdown"), dict(point, type="pointerup"),
                  dict(point, type="click", focus="reader-shortcut-scope", detail=1),
                  dict(base, type="data-reader-controls", bars="hidden"), dict(base, type="end", bars="hidden")]
        for index, change in [(0, {}), (2, {"focus": "INPUT"}), (2, {"paragraph": False}), (3, {"id": 8}),
                              (3, {"type": "pointercancel"}), (4, {"trusted": False}), (4, {"detail": 2}),
                              (4, {"selected": True}), (5, {"bars": "visible"}), (6, {"scroll": 1302}),
                              (6, {"article": "reader:99"})]:
            with self.subTest(change=change):
                trace = events.copy()
                trace[index] = {**trace[index], **change}
                report["searchTap"] = {"width": 393, "events": trace}
                self.write("ANDROIDREADER", report)
                self.assertEqual(self.receipt("android")["workflows"]["B08"]["status"], "invalid" if change else "passed")

    def test_archived_first_back_requires_new_pixels_and_the_complete_new_message(self):
        prefix = b"\x89PNG\r\n\x1a\n"
        for label in ("release-before-back", "release-first-back"):
            (self.root / (label + ".png")).write_bytes(prefix + label.encode())
        before, after = (self.root / (label + ".ocr.txt") for label in ("release-before-back", "release-first-back"))
        before.write_text("文章", encoding="utf-8")
        after.write_text("再按一次返回键", encoding="utf-8")
        with self.assertRaises(ValueError):
            release_hint_evidence(self.root)
        after.write_text("再 按 一 次 返 回 键 退 出", encoding="utf-8")
        self.assertEqual(len(release_hint_evidence(self.root)), 2)
        before.write_bytes(after.read_bytes())
        with self.assertRaises(ValueError):
            release_hint_evidence(self.root)
        before.write_text("文章", encoding="utf-8")
        (self.root / "release-first-back.png").write_bytes((self.root / "release-before-back.png").read_bytes())
        with self.assertRaises(ValueError):
            release_hint_evidence(self.root)

    def test_windows_reader_requires_both_viewports_and_reader_suite(self):
        refs = [("WINREADER", name) for name in expand("reader-{readerWidth}")]
        self.cases["W02"] = ("windows", refs)
        report = {"suite": "native_reader", "status": "passed", "viewportWidths": [1280, 390],
                  "identity": {"platform": "windows", "source": self.commit, "artifactSha256": "b" * 64},
                  "checks": [{"name": name, "pass": True} for _, name in refs]}
        for change, expected in [({}, "passed"), ({"checks": report["checks"][:1]}, "missing"),
                                 ({"suite": "native_back"}, "invalid")]:
            with self.subTest(change=change):
                self.write("WINREADER", {**report, **change})
                self.assertEqual(self.receipt("windows")["workflows"]["W02"]["status"], expected)

    def test_named_server_case_requires_actual_successful_checks(self):
        self.cases["A01"] = ("web", [("SERVER", "recovery")])
        for checks in [[], [{"ok": False}]]:
            with self.subTest(checks=checks):
                self.write("SERVER", {"suite": "acceptance", "serverBuild": self.report["serverBuild"],
                                      "status": "pass", "scenarios": [{"name": "recovery", "status": "pass", "checks": checks}]})
                self.assertEqual(self.receipt()["workflows"]["A01"]["status"], "invalid")

    def test_ui_rejects_unregistered_rendered_controls_and_duplicate_records(self):
        self.cases["A01"] = ("web", [("UI", "reader")])
        self.write("UI", {"suite": "ui_feedback", "serverBuild": self.report["serverBuild"], "status": "passed",
                          "cases": [{"name": "reader", "status": "passed"}], "observedEntries": ["field/new"]})
        self.assertEqual(self.receipt()["workflows"]["A01"]["status"], "invalid")
        self.write("UI", {"suite": "ui_feedback", "serverBuild": self.report["serverBuild"], "status": "passed",
                          "cases": [{"name": "reader", "status": "passed"}] * 2, "observedEntries": ["field/new"]})
        receipt = grade(self.cases, {"field/new"}, "web", self.root, self.commit)
        self.assertEqual(receipt["workflows"]["A01"]["status"], "invalid")

    def test_pages_needs_matching_entry_document_wasm_and_packaging_commit(self):
        wasm, index = "a" * 64, "b" * 64
        package = {"commit": self.commit, "indexSha256": index, "wasm": {"assets/app.wasm": wasm}}
        path = self.root / "pages-build.json"
        self.write("DEMO", {"suite": "pages", "status": "pass", "wasmPath": "assets/app.wasm",
                            "wasmSha256": wasm, "indexSha256": index, "cases": [{"name": "deep-link-reader", "status": "passed"}]})
        for change, expected in [({}, "passed"), ({"wasm": {"assets/app.wasm": "c" * 64}}, "invalid"),
                                 ({"commit": "d" * 40}, "invalid"), ({"indexSha256": "e" * 64}, "invalid")]:
            with self.subTest(change=change):
                path.write_text(json.dumps({**package, **change}))
                self.assertEqual(self.receipt("pages")["workflows"]["P01"]["status"], expected)

    def test_native_matrix_requires_specific_host_and_separate_manual_receipts(self):
        cases, entries = load_matrix()
        self.assertEqual({k for k, (host, _) in cases.items() if host == "device"},
                         {f"H{i:02}" for i in range(1, 7)})
        expected = {"windows": {"W01", "W02", "W03", "W04"}, "android": {f"B{i:02}" for i in range(1, 12)},
                    "linux": {"G01", "G02"}}
        for host, keys in expected.items():
            with self.subTest(host=host):
                rows = grade(cases, entries, host, self.root, self.commit)["workflows"]
                self.assertEqual({k for k, row in rows.items() if row["status"] == "missing"}, keys)
                self.assertEqual(rows["H01"]["status"], "manual")
        self.assertEqual({source for source, _ in cases["B07"][1]}, {"ANDROIDFILES"})
        self.assertEqual({source for source, _ in cases["W03"][1]}, {"WINFILES"})

    def test_every_required_geometry_cell_is_distinct(self):
        cells = set(expand("LIST {palette} {width} {scale}"))
        self.assertEqual(len(cells), 48)
        cases, entries = load_matrix()
        self.assertTrue({("UI", cell) for cell in cells} <= set(cases["L04"][1]))
        self.assertIn("action/open-directory", entries)
        with self.assertRaises(ValueError):
            list(expand("LIST {any}"))


if __name__ == "__main__":
    unittest.main()

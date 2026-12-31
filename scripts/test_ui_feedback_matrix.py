"""Counterexamples to a green UI workflow result. No browser or network is required."""
import hashlib
import io
import json
import tempfile
import unittest
from contextlib import redirect_stdout
from copy import deepcopy
from pathlib import Path
from unittest.mock import patch

from android_search_timing import main as timing_main, search_timing
from android_ui_evidence import release_hint_evidence, search_tap
from check_ui_feedback_matrix import SOURCES, expand, grade, load_matrix, run
from macos_ui_evidence import PRESET, settings_digests
from summarize_ui_matrix import replay


class WorkflowResultsTests(unittest.TestCase):
    commit = "0123456789abcdef" * 2 + "01234567"

    @classmethod
    def setUpClass(cls):
        cls.matrix, cls.entries = load_matrix()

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

    def test_each_declared_witness_is_required_by_exactly_its_listed_workflows(self):
        # Isolate the full dependency map from the platform-specific parsers tested below.
        for profile in {host for host, _ in self.matrix.values()} - {"device"}:
            cases = {key: refs for key, (host, refs) in self.matrix.items() if host == profile}
            required = {ref for refs in cases.values() for ref in refs}
            records = {}
            for alias, name in required:
                records.setdefault(SOURCES[alias].path, {})[name] = ["passed"]

            def parsed(_root, source, _commit, _entries, records=records):
                return {"status": "passed"}, records[source.path]

            with patch("check_ui_feedback_matrix.read_source", parsed):
                for alias, name in sorted(required):
                    source = records[SOURCES[alias].path]
                    for status in ("missing", "failed", "skipped", "invalid"):
                        with self.subTest(profile=profile, alias=alias, name=name, status=status):
                            source[name] = [] if status == "missing" else [status]
                            rows = grade(self.matrix, self.entries, profile, self.root, self.commit)["workflows"]
                            actual = {key: rows[key]["status"] for key in cases}
                            expected = {key: status if (alias, name) in refs else "passed"
                                        for key, refs in cases.items()}
                            self.assertEqual(actual, expected)
                    source[name] = ["passed"]

    def test_matching_run_records_source_bytes_and_separates_hosts(self):
        raw = self.write("WEB", self.report).read_bytes()
        receipt = self.receipt()
        self.assertEqual(receipt["sources"]["WEB"]["sha256"], hashlib.sha256(raw).hexdigest())
        rows = receipt["workflows"]
        self.assertEqual([rows[key]["status"] for key in self.cases], ["passed", "other-host", "manual"])

    def test_reader_preference_receipt_requires_one_reread_in_the_same_scope(self):
        self.cases = {"R02": ("web", [("CSS", "latePreference")])}
        observed = {"entry": 72, "filter": "unread_only", "loads": 2}
        for change in [{}, {"loads": 1}, {"loads": 3}, {"entry": 70}, {"filter": "all"}]:
            with self.subTest(change=change):
                self.write("CSS", {"suite": "css_shell", "serverBuild": self.report["serverBuild"], "status": "passed",
                                   "results": [{"name": "latePreference", "pass": True, "evidence": {**observed, **change}}]})
                status = self.receipt()["workflows"]["R02"]["status"]
                self.assertEqual(status, "invalid" if change else "passed")

    def test_css_shell_requires_real_observations_for_each_layout_and_default_reader(self):
        self.cases = {"R01": ("web", [("CSS", "readerOptIn")]), "S03": ("web", [("CSS", "oneAxis")])}
        reader = {"defaultLoads": 0, "drawerLoads": 1, "railLoads": 1, "queries": [{"limit": None}] * 2}
        cases = [{"mode": mode, "width": w, "height": h, "list": {"x": 0}, "reader": {"x": 0}}
                 for mode in ("light", "dark") for w, h in [(390, 844), (760, 1024), (1200, 936)]]

        def statuses(loads=reader, cells=cases, build=self.report["serverBuild"]):
            self.write("CSS", {"suite": "css_shell", "serverBuild": build, "status": "passed", "results": [
                {"name": "readerOptIn", "pass": True, "evidence": loads},
                {"name": "oneAxis", "pass": True, "evidence": {"cases": cells}},
            ]})
            rows = self.receipt()["workflows"]
            return [rows[key]["status"] for key in self.cases]

        self.assertEqual(statuses(), ["passed", "passed"])
        self.assertEqual(statuses(build="dev-aabbccddeeff"), ["invalid", "invalid"])
        for loads in [None, {}, True, {**reader, "defaultLoads": False}, {**reader, "defaultLoads": 1},
                      {**reader, "queries": reader["queries"][:1]}]:
            with self.subTest(loads=loads):
                self.assertEqual(statuses(loads=loads), ["invalid", "passed"])
        for cells in [cases[:-1], cases + cases[:1], cases[:-1] + cases[:1],
                      cases[:-1] + [{**cases[-1], "reader": {}}]]:
            with self.subTest(cells=cells):
                self.assertEqual(statuses(cells=cells), ["passed", "invalid"])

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

    def test_contradictory_results_cannot_override_one_another(self):
        self.cases["A02"] = ("web", [("WEB", "independent")])
        for flag, status, verdict in [
            (True, "failed", "invalid"), (True, "skipped", "invalid"), (False, "pass", "invalid"),
            ("true", "pass", "invalid"), (True, "passed", "passed"), (False, "fail", "failed"),
        ]:
            with self.subTest(flag=flag, status=status):
                self.write("WEB", {**self.report, "assertions": [
                    {"name": "correct feedback", "pass": flag, "status": status},
                    {"name": "independent", "pass": True},
                ]})
                rows = self.receipt()["workflows"]
                self.assertEqual(rows["A01"]["status"], verdict)
                self.assertEqual(rows["A02"]["status"], "passed")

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

    def mac_report(self):
        cases = self.matrix
        self.cases = {key: cases[key] for key in ("P03", "P04")}
        initial = settings_digests({"custom_css": "", "limit": 20})
        saved = settings_digests({"custom_css": PRESET.read_text(encoding="utf-8"), "limit": 20})
        report = {"suite": "macos_wkwebview", "commit": self.commit, "host": "macOS fixture",
                  "binarySha256": "a" * 64, "status": "passed", "windowId": "w-1", "snapshots": {},
                  "settings": {"before": initial, "preview": initial, "saved": saved, "reopened": saved},
                  "cases": [{"name": name, "status": "passed"} for name in ("directory-modal", "theme-persistence")]}
        self.write("MAC", report)
        for step, label in [("directory-open", "打开目录"), ("directory-modal", "文章目录"),
                            ("directory-close", "收起目录"), ("directory-return", "打开目录"),
                            ("settings-entry", "设置"), ("theme-preview", "预览主题：Amethyst Glass"),
                            ("theme-dirty", "正在预览 Amethyst Glass。 尚未保存。"), ("theme-save", "保存设置"),
                            ("theme-saved", "设置已保存。"), ("home", "Read / 首页"), ("settings-again", "设置"),
                            ("theme-selected", "当前已选：Amethyst Glass")]:
            node = {"role": "button", "name": label, "available_actions": ["Click"]}
            if step == "directory-modal":
                node.update(role="dialog")
            elif step == "directory-return":
                node.update(states=["focused"])
            elif step in ("theme-preview", "theme-selected"):
                selected = step == "theme-selected"
                node.update(role="switch", states=["checked"] if selected else [], value="1" if selected else "0")
            raw = json.dumps({"app": "rssr-app", "complete": True, "window": {"id": "w-1"},
                              "snapshot_id": step, "tree": node}).encode()
            (self.root / "macos" / (step + ".json")).write_bytes(raw)
            report["snapshots"][step] = hashlib.sha256(raw).hexdigest()
        return report

    def test_native_witness_requires_its_own_host_report_and_binary_digest(self):
        self.cases["P03"] = ("macos", [("MAC", "directory-modal")])
        self.write("WEB", self.report)
        self.assertEqual(self.receipt("macos")["workflows"]["P03"]["status"], "missing")
        report = self.mac_report()
        for change, expected in [({}, "passed"), ({"commit": "f" * 40}, "invalid"), ({"binarySha256": ""}, "invalid"),
                                 ({"snapshots": {}}, "invalid"), ({"windowId": "w-2"}, "invalid")]:
            with self.subTest(change=change):
                self.write("MAC", {**report, **change})
                self.assertEqual(self.receipt("macos")["workflows"]["P03"]["status"], expected)

    def test_mac_directory_requires_real_modal_and_complete_return_in_same_window(self):
        for step, change in [("directory-modal", {"tree": {"role": "button", "name": "文章目录"}}),
                             ("directory-return", {"complete": False}), ("directory-open", {"app": "other"}),
                             ("directory-close", {"window": {"id": "w-2"}}), ("directory-return", None)]:
            with self.subTest(step=step, change=change):
                report = self.mac_report()
                path = self.root / "macos" / (step + ".json")
                if change:
                    raw = json.dumps({**json.loads(path.read_bytes()), **change}).encode()
                    path.write_bytes(raw)
                    report["snapshots"][step] = hashlib.sha256(raw).hexdigest()
                else:
                    path.unlink()
                self.write("MAC", report)
                rows = self.receipt("macos")["workflows"]
                self.assertEqual([rows[k]["status"] for k in self.cases], ["invalid", "passed"])

    def test_mac_requires_distinct_snapshots_focus_and_the_actual_switch(self):
        for step, change in [
            ("directory-return", {"snapshot_id": "directory-open"}),
            ("directory-return", {"tree": {"states": []}}),
            ("directory-return", {"tree": {"children": [{"role": "dialog", "name": "设置"}]}}),
            ("settings-again", {"snapshot_id": "settings-entry"}),
            ("theme-preview", {"tree": {"value": "1", "states": ["checked"]}}),
            ("theme-selected", {"tree": {"role": "statictext"}}),
            ("theme-selected", {"tree": {"value": "0"}}),
            ("theme-selected", {"tree": {"states": []}}),
        ]:
            with self.subTest(step=step, change=change):
                report = self.mac_report()
                file = self.root / "macos" / (step + ".json")
                snap = json.loads(file.read_bytes())
                if "tree" in change:
                    snap["tree"].update(change["tree"])
                else:
                    snap.update(change)
                raw = json.dumps(snap).encode()
                file.write_bytes(raw)
                report["snapshots"][step] = hashlib.sha256(raw).hexdigest()
                self.write("MAC", report)
                rows = self.receipt("macos")["workflows"]
                expected = ["invalid", "passed"] if step.startswith("directory-") else ["passed", "invalid"]
                self.assertEqual([rows[k]["status"] for k in self.cases], expected)

    def test_mac_theme_needs_unmodified_preview_saved_css_and_durable_result(self):
        report = self.mac_report()
        for step, change in [("preview", "css"), ("saved", "css"), ("saved", "other"), ("reopened", "other")]:
            with self.subTest(step=step, change=change):
                settings = report["settings"]
                self.write("MAC", {**report, "settings": {**settings, step: {**settings[step], change: "f" * 64}}})
                rows = self.receipt("macos")["workflows"]
                self.assertEqual([rows[k]["status"] for k in self.cases], ["passed", "invalid"])
        self.write("MAC", report)
        (self.root / "macos/theme-saved.json").write_bytes(b"{}")
        self.assertEqual(self.receipt("macos")["workflows"]["P04"]["status"], "invalid")

    def test_windows_rejects_mixed_binaries_and_missing_or_repeated_measured_widths(self):
        self.cases = {"W01": ("windows", [("WIN", "back")]), "W02": ("windows", [("WINREADER", "reader")])}
        identity = {"platform": "windows", "source": self.commit, "artifactSha256": "a" * 64}
        report = {"suite": "native_back", "status": "passed", "identity": identity, "viewportWidths": [1280, 390],
                  "checks": [{"name": "back", "pass": True}]}
        self.write("WIN", report)
        for change, expected in [({}, ["passed", "passed"]), ({"viewportWidths": [390]}, ["passed", "invalid"]),
                                 ({"viewportWidths": [390, 390]}, ["passed", "invalid"]),
                                 ({"identity": {**identity, "artifactSha256": "b" * 64}}, ["invalid", "invalid"])]:
            with self.subTest(change=change):
                self.write("WINREADER", {**report, "suite": "native_reader", **change,
                                         "checks": [{"name": "reader", "pass": True}]})
                rows = self.receipt("windows")["workflows"]
                self.assertEqual([rows[k]["status"] for k in self.cases], expected)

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

    def input_report(self):
        cases = self.matrix
        self.cases = {key: cases[key] for key in ("B04", "B05", "B06")}
        return {"suite": "native_input", "status": "passed", "viewportWidths": [393],
                "identity": {"platform": "android", "source": self.commit, "artifactSha256": "a" * 64, "pid": 33,
                             "package": "io.github.develata.rssreader.backpolicytest"},
                "checks": [{"name": name, "pass": True} for name in ("system-keyboard-back-keeps-search",
                            "long-press-copy-and-paste", "system-font-scale-and-action-hit-test")],
                "keyboard": {"before": True, "after": False, "typed": "baseline", "retained": "baseline",
                             "entries": True, "hints": 0},
                "treeSamples": {"reader": ["null-root", "ready"], "selection": ["ready"]},
                "selected": "Reading", "pasted": "Reading", "fontHeights": {"before": 17, "after": 32, "pid": 33, "scale": 2},
                "readerActions": [{"label": text, "action": key, "hit": True, "onScreen": True, "width": 44, "height": 44}
                                  for key, text in (("previous-unread-entry", "上一未读"), ("mark-read", "未读"),
                                                    ("toggle-starred", "收藏"), ("next-unread-entry", "下一未读"))],
                "star": {"previous": "false", "pressed": "true", "restored": "true", "article": "reader:8",
                         "entry": "8", "state": "starred", "label": "取消收藏"}}

    def test_android_input_checks_each_observation_independently(self):
        report = self.input_report()
        xml = self.write("INPUT", report).with_name("selection.xml")
        xml.write_text('<root><node content-desc="Copy" bounds="[1,2][3,4]"/></root>')
        for case, corrupt in [
            (None, lambda d: None),
            ("B04", lambda d: d["keyboard"].update(before=False)),
            ("B04", lambda d: d["keyboard"].update(after=True)),
            ("B04", lambda d: d["keyboard"].update(retained="")),
            ("B04", lambda d: d["keyboard"].update(hints=1)),
            ("B05", lambda d: d.update(selected="", pasted="")),
            ("B05", lambda d: d.update(pasted="different")),
            ("B05", lambda d: d.pop("treeSamples")),
            ("B05", lambda d: d["treeSamples"].update(reader=["null-root"])),
            ("B05", lambda d: d["treeSamples"].update(reader=["null-root"] * 3 + ["ready"])),
            ("B05", lambda d: d["treeSamples"].update(selection=["invalid", "ready"])),
            ("B06", lambda d: d["fontHeights"].update(pid=34)),
            ("B06", lambda d: d["fontHeights"].update(after=16)),
            ("B06", lambda d: d["readerActions"].pop()),
            ("B06", lambda d: d["readerActions"][0].update(width=43)),
            ("B06", lambda d: d["readerActions"][1].update(hit=False)),
            ("B06", lambda d: d["readerActions"][2].update(action="mark-read")),
            ("B06", lambda d: d["readerActions"][3].update(onScreen=False)),
            ("B06", lambda d: d["readerActions"][3].update(label="上一未读")),
            ("B06", lambda d: d["star"].update(state="unstarred")),
            ("B06", lambda d: d["star"].update(label="收藏文章")),
            ("B06", lambda d: d["star"].update(entry="9")),
            ("B06", lambda d: d["star"].update(previous="true")),
            ("B06", lambda d: d["star"].update(restored="false")),
        ]:
            changed = deepcopy(report)
            corrupt(changed)
            with self.subTest(case=case, corrupt=corrupt):
                self.write("INPUT", changed)
                rows = self.receipt("android")["workflows"]
                for key, row in rows.items():
                    self.assertEqual(row["status"], "invalid" if key == case else "passed")
        self.write("INPUT", report)
        for bad in ["<", "<root/>", '<node text="Copy" bounds="[1,2][1,2]"/>']:
            xml.write_text(bad)
            self.assertEqual(self.receipt("android")["workflows"]["B05"]["status"], "invalid")

    def test_asset_path_diagnostic_checks_continuous_edits_without_adding_a_matrix_row(self):
        report = self.input_report()
        xml = self.write("INPUT", report).with_name("selection.xml")
        xml.write_text('<root><node text="Copy" bounds="[1,2][3,4]"/></root>')
        name = "system-asset-paths-keep-settings-draft"
        report["checks"].append({"name": name, "pass": True})
        facts = {"status": "passed", "pid": 33, "activity": "54da263", "sequences": [5, 6, 7],
                 "overlay": "com.android.theme.font.notoserifsource", "initialValue": "73",
                 "edits": [{"enabled": True, "retained": "73", "updated": "74"},
                           {"enabled": False, "retained": "74", "updated": "75"}]}
        output = self.root / "graded.json"
        args = ["grade", "--profile", "android", "--commit", self.commit,
                "--evidence", str(self.root), "--output", str(output)]
        for corrupt in (None, lambda d: d.update(status="unavailable"), lambda d: d.update(pid=34),
                        lambda d: d.update(activity=""), lambda d: d.update(sequences=[5, 6, 6]),
                        lambda d: d["edits"].pop(), lambda d: d["edits"][1].update(enabled=True),
                        lambda d: d["edits"][1].update(retained="73"),
                        lambda d: d["edits"][1].update(updated="74")):
            sample = deepcopy(facts)
            if corrupt:
                corrupt(sample)
            self.write("INPUT", {**report, "assetPaths": sample})
            with self.subTest(sample=sample), patch("sys.argv", args), redirect_stdout(io.StringIO()), \
                    patch("check_ui_feedback_matrix.load_matrix", return_value=(self.cases, set())):
                self.assertEqual(run(), int(corrupt is not None))
                result = json.loads(output.read_text())
                self.assertTrue(all(row["status"] == "passed" for row in result["workflows"].values()))
                key = "evidenceErrors" if corrupt else "observations"
                self.assertIn(name, result["sources"]["INPUT"][key])

    def test_android_requires_ordered_single_click_imports_and_a_separate_busy_tap(self):
        self.cases = {"B07": self.matrix["B07"]}
        labels = ("cancel", "valid", "invalid-utf8", "oversize", "invalid-css", "read-failure",
                  "boundary", "delayed-edit", "delayed-duplicate", "delayed-leave", "retry-after-disposal")
        launches = [{"label": label, "trusted": True, "clickObservedMs": 10, "eventStatus": [200],
                     "pickerResumed": True, "pickerObservedMs": 180} for label in labels]
        report = {"suite": "native_files", "status": "pass", "viewportWidths": [393],
                  "identity": {"platform": "android", "source": self.commit, "artifactSha256": "a" * 64,
                               "package": "io.github.develata.rssreader.backpolicytest"},
                  "checks": [{"name": name, "pass": True} for _, name in self.cases["B07"][1]]}

        repeat = {"label": "repeat-while-reading", "trusted": True, "clickObservedMs": 10,
                  "eventStatus": [200], "busy": True, "pendingPreview": "19",
                  "importedPreview": "37", "draftMatchesFirst": True}

        preview = {"label": "preview-before-repeat", "trusted": True, "clickObservedMs": 32,
                   "eventStatus": [200]}

        homes = [dict(preview, label=label, focused=True, hit=[34, 30], entriesObservedMs=40)
                 for label in ("leave-pending-import", "leave-saved-settings")]
        report["homeNavigations"] = homes

        def grade(rows, duplicate=repeat, setup=preview):
            data = {**report, "pickerLaunches": rows}
            if setup is not None:
                data["previewClick"] = setup
            if duplicate is not None:
                data["duplicateImport"] = duplicate
            self.write("ANDROIDFILES", data)
            return self.receipt("android")["workflows"]["B07"]["status"]

        self.assertEqual(grade(launches), "passed")
        for broken in ([], homes[:1], homes[::-1], homes + homes):
            report["homeNavigations"] = broken
            self.assertEqual(grade(launches), "invalid")
        for patch in ({"trusted": False}, {"eventStatus": []}, {"eventStatus": [200, 200]},
                      {"focused": False}, {"hit": []}, {"entriesObservedMs": 10}, {"failedMs": 43}):
            report["homeNavigations"] = [dict(homes[0], **patch), homes[1]]
            self.assertEqual(grade(launches), "invalid")
        report["homeNavigations"] = homes
        self.assertEqual(grade(launches, setup=None), "invalid")
        for change in ({"label": "wrong"}, {"trusted": False}, {"failedMs": 100},
                       {"eventStatus": [500]}, {"eventStatus": [200, 200]}, {"pickerResumed": True}):
            with self.subTest(preview=change):
                self.assertEqual(grade(launches, setup={**preview, **change}), "invalid")
        self.assertEqual(grade(launches, None), "invalid")
        for change in ({"label": "wrong"}, {"trusted": False}, {"clickObservedMs": -1},
                       {"failedMs": 100}, {"eventStatus": []}, {"eventStatus": [200, 200]},
                       {"pickerResumed": True}, {"busy": False}, {"pendingPreview": "37"},
                       {"importedPreview": "19"}, {"draftMatchesFirst": False}):
            with self.subTest(duplicate=change):
                self.assertEqual(grade(launches, {**repeat, **change}), "invalid")
        for broken in ([], launches[1:], launches[::-1], launches + launches[-1:], launches[7:8]):
            self.assertEqual(grade(broken), "invalid")
        for item in launches:
            for patch_data in ({"trusted": False}, {"pickerResumed": False}, {"pickerObservedMs": 5},
                               {"failedMs": 190}, {"eventStatus": []}, {"eventStatus": [200, 200]},
                               {"eventStatus": [500]}):
                with self.subTest(label=item["label"], patch=patch_data):
                    self.assertEqual(grade([{**x, **patch_data} if x is item else x for x in launches]), "invalid")

    def test_android_release_and_debug_cannot_be_the_same_apk(self):
        cases = self.matrix
        self.cases = {"B11": cases["B11"]}
        home, release = self.android_exit_reports()
        release["identity"]["artifactSha256"] = home["identity"]["artifactSha256"]
        self.write("ANDROIDHOME", home)
        self.write("ANDROIDREL", release)
        self.assertEqual(self.receipt("android")["workflows"]["B11"]["status"], "invalid")

    def android_exit_reports(self):
        package = "io.github.develata.rssreader"
        identity = {"platform": "android", "source": self.commit, "artifactSha256": "a" * 64}

        def active(pkg, task):
            return {"foreground": pkg + "/dev.dioxus.main.MainActivity", "foregroundTask": task,
                    "activities": [task], "recents": [task]}

        def exited(pkg, task, pid):
            process = {
                "pid": pid,
                "events": [
                    f"am_proc_start: [0,{pid},10168,{pkg},activity,{{{pkg}/dev.dioxus.main.MainActivity}}]",
                    f"wm_finish_activity: [0,123,{task},{pkg}/dev.dioxus.main.MainActivity,finish-activity]",
                    f"am_proc_died: [0,{pid},{pkg},905,19]",
                ],
                "exitInfo": f"timestamp=2026-12-17 20:49:36.825 pid={pid} realUid=10168 packageUid=10168 "
                            f"definingUid=10168 user=0\nprocess={pkg} reason=1 (EXIT_SELF) subreason=0 (UNKNOWN) status=0",
                "crash": "",
            }
            return {"foreground": "launcher/.Home", "foregroundTask": 1, "activities": [], "recents": [],
                    "processExit": process}

        debug = package + ".backpolicytest"
        home = {"suite": "native_home_exit", "status": "passed", "viewportWidths": [393],
                "identity": {**identity, "package": debug, "pid": 1001}, "launcher": {"pid": "1002"},
                "hintLifetimeMs": 5000, "hintText": "再按一次返回键退出",
                "initialTask": active(debug, 10), "rapidStart": active(debug, 11),
                "resumes": [{"task": active(debug, 10), "hintCount": 0} for _ in range(2)],
                "confirmedExit": {"before": active(debug, 10), "after": exited(debug, 10, 1001)},
                "starBeforeExit": {"articleId": "100", "previous": "false", "saved": "true"},
                "relaunch": {"task": active(debug, 11), "articleId": "100", "saved": "true"},
                "rapidExit": exited(debug, 11, 1002), "checks": [{"name": name, "pass": True} for name in (
                    "home-hint-expires-and-rearms", "home-resume-cancels-exit-and-old-timeout",
                    "home-confirmed-back-removes-activity-and-recents", "launcher-opens-new-task-with-saved-article",
                    "home-two-immediate-system-backs-remove-new-task")]}
        release = {"suite": "android_release_exit", "status": "passed", "identity": {
            **identity, "pid": 2001, "artifactSha256": "c" * 64, "package": package, "debuggable": False, "r8MappingSha256": "b" * 64},
            "launcher": {"pid": "2002"}, "initialTask": active(package, 14), "resumedTask": active(package, 14),
            "checks": [
                {"name": "release-first-back-shows-exit-hint", "pass": True,
                 "facts": {**active(package, 14), "visibleText": home["hintText"]}},
                {"name": "release-confirmed-exit-removes-task", "pass": True, "facts": exited(package, 14, 2001)},
                {"name": "release-relaunch-and-immediate-double-back", "pass": True,
                 "facts": {"fresh": active(package, 15), "after": exited(package, 15, 2002)}},
            ]}
        directory = (self.root / SOURCES["ANDROIDREL"].path).parent
        directory.mkdir(parents=True, exist_ok=True)
        release["launches"] = {}
        for label in ("release-home", "release-resume", "release-relaunch"):
            pid = "2002" if label == "release-relaunch" else "2001"
            release["launches"][label] = {
                "launch": {"pid": pid},
                "samples": [{"nodes": 1, "home": True, "hint": False, "elapsedMs": 30}],
            }
            (directory / (label + ".xml")).write_text(
                f'<hierarchy><node package="{package}" text="文章" bounds="[2,8][32,28]"/></hierarchy>')
        for label, text in [("release-before-back", "文章"), ("release-first-back", home["hintText"])]:
            (directory / (label + ".png")).write_bytes(b"\x89PNG\r\n\x1a\n" + label.encode())
            (directory / (label + ".ocr.txt")).write_text(text)
        return home, release

    def test_fresh_install_binds_the_first_frame_and_empty_state_to_one_cold_launch(self):
        self.cases = {"B09": self.matrix["B09"]}
        home, release = self.android_exit_reports()
        self.write("ANDROIDHOME", home)
        release["install"] = {"user": 0, "previous": [], "before": {"stopped": True, "notLaunched": True},
                              "after": {"stopped": False, "notLaunched": False}}
        visit = release["launches"]["release-home"]
        visit["launch"]["launchState"] = "COLD"
        visit["earlyFrame"] = {"file": "release-home-early.png", "beginMs": 5, "elapsedMs": 10}
        visit["samples"][0].update(nodes=2, beginMs=11)
        directory = self.write("ANDROIDREL", release).parent
        (directory / "release-home-early.png").write_bytes(b"\x89PNG\r\n\x1a\nearly")
        xml = directory / "release-home.xml"
        empty = "还没有订阅，前往订阅页添加订阅并刷新。"
        node = f'<node package="{release["identity"]["package"]}" text="{empty}" bounds="[2,29][32,48]"/>'
        valid = xml.read_text().replace("</hierarchy>", node + "</hierarchy>")
        xml.write_text(valid)
        transcript = directory / "release-before-back.ocr.txt"
        for text, result in [("文章 0 篇\n" + empty, "empty-library"), ("文章vs\n文章os", "repeated-title"),
                             ("文章局\n文章局", "repeated-title"), ("文章", "unconfirmed")]:
            transcript.write_text(text)
            graded = self.receipt("android")
            self.assertEqual(graded["workflows"]["B09"]["status"], "passed")
            observations = graded["sources"]["ANDROIDREL"]["observations"]
            self.assertEqual(observations["release-first-back-shows-exit-hint"]["firstInstall"]["screen"], result)
            (self.root / "workflow-results.json").write_text(json.dumps(graded))
            meta, rows = replay(self.cases, set(), self.commit, "android", self.root, None)
            self.assertEqual(meta["firstInstallScreen"], result)
            self.assertEqual(meta["counts"], {"passed": 1})
            self.assertEqual(rows, graded["workflows"])
        # A valid-looking replacement transcript must not supply a fresh screen observation.
        transcript.write_text("文章 0 篇\n" + empty)
        meta, rows = replay(self.cases, set(), self.commit, "android", self.root, None)
        self.assertEqual(rows["B09"]["status"], "invalid")
        self.assertNotIn("firstInstallScreen", meta)
        missing = deepcopy(release)
        frame = missing["launches"]["release-home"]["earlyFrame"]
        del frame["file"]
        frame["error"] = "capture failed"
        self.write("ANDROIDREL", missing)
        evidence = self.receipt("android")["sources"]["ANDROIDREL"]["observations"]
        self.assertIsNone(evidence["release-first-back-shows-exit-hint"]["firstInstall"]["earlySha256"])
        for mutation in [lambda r: r["install"].update(previous=["retained"]),
                         lambda r: r["install"]["before"].update(notLaunched=False),
                         lambda r: r["install"]["after"].update(stopped=True),
                         lambda r: r["install"].update(user=10),
                         lambda r: r["launches"]["release-home"]["launch"].update(launchState="HOT"),
                         lambda r: r["launches"]["release-home"]["earlyFrame"].update(elapsedMs=12),
                         lambda r: r["launches"]["release-home"]["samples"][0].update(beginMs=32)]:
            invalid = deepcopy(release)
            mutation(invalid)
            self.write("ANDROIDREL", invalid)
            self.assertEqual(self.receipt("android")["workflows"]["B09"]["status"], "invalid")
        self.write("ANDROIDREL", release)
        for broken in [valid.replace(empty, "正在准备你的阅读入口…"), valid.replace("32,48", "32,29")]:
            xml.write_text(broken)
            self.assertEqual(self.receipt("android")["workflows"]["B09"]["status"], "invalid")

    def test_android_exit_missing_failed_and_skipped_checks_stay_local(self):
        self.cases = {key: self.matrix[key] for key in ("B09", "B10", "B11")}
        for key, (_, refs) in self.cases.items():
            for alias, name in refs:
                for status in ("missing", "failed", "skipped"):
                    with self.subTest(key=key, name=name, status=status):
                        home, release = self.android_exit_reports()
                        checks = (home if alias == "ANDROIDHOME" else release)["checks"]
                        row = next(row for row in checks if row["name"] == name)
                        if status == "missing":
                            checks.remove(row)
                        else:
                            row.clear()
                            row.update(name=name, status=status)
                        self.write("ANDROIDHOME", home)
                        self.write("ANDROIDREL", release)
                        rows = self.receipt("android")["workflows"]
                        self.assertEqual({k: v["status"] for k, v in rows.items()},
                                         {k: status if k == key else "passed" for k in self.cases})

    def test_android_exit_rejects_mismatched_task_transitions(self):
        self.cases = {key: self.matrix[key] for key in ("B09", "B10", "B11")}
        for key, change in [
            ("B09", lambda h, r: h["resumes"].pop()),
            ("B09", lambda h, r: h["resumes"][1].update(hintCount=1)),
            ("B09", lambda h, r: h["resumes"][0].update(task=h["relaunch"]["task"])),
            ("B09", lambda h, r: r["checks"][0]["facts"].update(r["checks"][2]["facts"]["fresh"])),
            ("B10", lambda h, r: h["confirmedExit"].update(before=h["relaunch"]["task"])),
            ("B10", lambda h, r: r.update(resumedTask=r["checks"][2]["facts"]["fresh"])),
            ("B11", lambda h, r: h.update(rapidStart=h["initialTask"])),
        ]:
            with self.subTest(key=key, change=change):
                home, release = self.android_exit_reports()
                change(home, release)
                self.write("ANDROIDHOME", home)
                self.write("ANDROIDREL", release)
                rows = self.receipt("android")["workflows"]
                self.assertEqual({k: v["status"] for k, v in rows.items()},
                                 {k: "invalid" if k == key else "passed" for k in self.cases})

    def test_android_exit_process_evidence_is_required_per_task_and_package(self):
        self.cases = {key: self.matrix[key] for key in ("B09", "B10", "B11")}
        home, release = self.android_exit_reports()
        for key, report, state in [
            ("B10", home, home["confirmedExit"]["after"]),
            ("B11", home, home["rapidExit"]),
            ("B10", release, release["checks"][1]["facts"]),
            ("B11", release, release["checks"][2]["facts"]["after"]),
        ]:
            pkg = report["identity"]["package"]
            record = state["processExit"]
            events, info = record["events"], record["exitInfo"]
            # A native crash may be reported by system_server, not by the app PID.
            crash = f"am_crash: [553,0,{pkg},820559428,Native crash,Segmentation fault,unknown,0,0]"
            for defect, changes in [
                ("missing", None),
                ("wrong PID", {"pid": record["pid"] + 1}),
                ("wrong task", {"events": [events[0], events[1].replace(",123,", ",123,999"), events[2]]}),
                ("wrong package", {"exitInfo": info.replace("rssreader", "rssreader.other")}),
                ("no main exit yet", {"exitInfo": ""}),
                ("ambiguous main exits", {"exitInfo": info + "\n" + info}),
                ("wrong UID", {"exitInfo": info.replace("realUid=10168", "realUid=99001")}),
                ("wrong order", {"events": events[::-1]}),
                ("missing death", {"events": events[:-1]}),
                ("crash event", {"events": [*events[:2], crash, events[2]]}),
                ("native exit", {"exitInfo": info.replace("1 (EXIT_SELF)", "5 (APP CRASH(NATIVE))")}),
                ("nonzero", {"exitInfo": info.replace("status=0", "status=11")}),
                ("FORTIFY", {"crash": "F libc: FORTIFY: pthread_mutex_lock called on a destroyed mutex"}),
                ("fault stack with missing signal log", {"nativeFault": {"thread": "RenderThread"}}),
                ("failed stack capture with missing signal log", {"nativeFaultError": "native stack unavailable"}),
                # Both observed faults must override a superficially clean system exit independently.
                ("HWUI without FORTIFY", {"crash": "F libc: Fatal signal 11 (SIGSEGV), fault addr 0x40 "
                                                   "in tid 20227 (RenderThread)"}),
                ("WebView after FORTIFY", {"crash": "F libc: FORTIFY: pthread_mutex_lock called on a destroyed mutex\n"
                                                   "F libc: Fatal signal 11 (SIGSEGV), fault addr 0x0 in tid 3204 (Thread-6)"}),
            ]:
                with self.subTest(key=key, package=pkg, defect=defect):
                    if changes is None:
                        state.pop("processExit")
                    else:
                        state["processExit"] = {**record, **changes}
                    self.write("ANDROIDHOME", home)
                    self.write("ANDROIDREL", release)
                    rows = self.receipt("android")["workflows"]
                    self.assertEqual({k: v["status"] for k, v in rows.items()},
                                     {k: "invalid" if k == key else "passed" for k in self.cases})
            state["processExit"] = record

    def test_rapid_exit_needs_both_the_home_session_and_release(self):
        cases = self.matrix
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
        cases = self.matrix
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
        cases = self.matrix
        self.cases = {"B10": cases["B10"]}
        home, release = self.android_exit_reports()
        self.write("ANDROIDHOME", home)
        tree = self.write("ANDROIDREL", release).with_name("release-relaunch.xml")
        original = tree.read_text()
        self.assertEqual(self.receipt("android")["workflows"]["B10"]["status"], "passed")
        for xml in ["<", original.replace("文章", "设置"), original.replace("rssreader", "other"),
                    original.replace("[32,28]", "[32,8]"), original.replace("[32,28]", "[2,28]"),
                    original.replace('text="文章"', 'text="文章" content-desc="再按一次返回键退出"')]:
            with self.subTest(xml=xml):
                tree.write_text(xml)
                self.assertEqual(self.receipt("android")["workflows"]["B10"]["status"], "invalid")

    def test_android_ready_tree_cannot_override_a_failed_or_foreign_launch(self):
        self.cases = {key: self.matrix[key] for key in ("B09", "B10", "B11")}
        for label, affected in [("release-home", {"B09"}), ("release-resume", {"B10"}),
                                ("release-relaunch", {"B10", "B11"})]:
            for field, mutate in [
                ("wrong pid", lambda r: r["launch"].update(pid="7999")),
                ("failed", lambda r: r.update(failure={})),
                ("no samples", lambda r: r.update(samples=[])),
                ("shell only", lambda r: r["samples"][-1].update(home=False)),
                ("tree mismatch", lambda r: r["samples"][-1].update(nodes=4)),
                ("collapsed main", lambda r: r["samples"][-1].update(mainBounds="[22,158][1061,158]")),
                ("stale hint", lambda r: r["samples"][-1].update(hint=True)),
                ("no tree", lambda r: r["samples"][-1].update(unavailable="null-root")),
                ("time reversed", lambda r: r["samples"].insert(0, {"home": False, "elapsedMs": 40})),
            ]:
                with self.subTest(label=label, change=field):
                    home, release = self.android_exit_reports()
                    mutate(release["launches"][label])
                    self.write("ANDROIDHOME", home)
                    self.write("ANDROIDREL", release)
                    rows = self.receipt("android")["workflows"]
                    self.assertEqual({key for key, row in rows.items() if row["status"] == "invalid"}, affected)

    def test_release_title_cannot_outvote_a_collapsed_main_in_both_sources(self):
        self.cases = {"B09": self.matrix["B09"]}
        for bounds, expected in [("[22,158][1061,158]", "invalid"), ("[22,158][1061,1200]", "passed")]:
            with self.subTest(bounds=bounds):
                home, release = self.android_exit_reports()
                launch = release["launches"]["release-home"]
                launch["samples"][0].update(mainBounds=bounds, nodes=2)
                self.write("ANDROIDHOME", home)
                xml = self.write("ANDROIDREL", release).parent / "release-home.xml"
                main = f'<node package="{release["identity"]["package"]}" resource-id="main" bounds="{bounds}"/>'
                xml.write_text(xml.read_text().replace("</hierarchy>", main + "</hierarchy>"))
                self.assertEqual(self.receipt("android")["workflows"]["B09"]["status"], expected)

    def test_search_tap_needs_focus_trusted_touch_and_one_in_place_transition(self):
        cases = self.matrix
        self.cases = {"B08": cases["B08"]}
        self.assertIn(("ANDROIDREADER", "controls-search-tap-@width"), cases["B08"][1])
        report = {"suite": "native_reader", "status": "passed", "viewportWidths": [393],
                  "identity": {"platform": "android", "source": self.commit, "artifactSha256": "a" * 64,
                               "package": "io.github.develata.rssreader.backpolicytest"},
                  "checks": [{"name": name.replace("@width", "393"), "pass": True} for _, name in cases["B08"][1]]}
        directory = self.write("ANDROIDREADER", report).parent
        report["screens"] = {}
        for bars in ("visible", "hidden"):
            name = "393-bars-" + bars
            png = b"\x89PNG\r\n\x1a\n" + bars.encode() + bytes.fromhex("0000000049454e44ae426082")
            (directory / (name + ".png")).write_bytes(png)
            report["screens"][name] = dict(navigation=100, article="reader:100", visible=True, width=393,
                                             bars=bars, sha256=hashlib.sha256(png).hexdigest())
        self.write("ANDROIDREADER", report)
        self.assertEqual(self.receipt("android")["workflows"]["B08"]["status"], "invalid")
        for change in ({"navigation": 200}, {"article": "reader:2"}, {"sha256": "a" * 64},
                       {"width": 390}, {"visible": False}, {"bars": "visible"}):
            bad = deepcopy(report)
            bad["screens"]["393-bars-hidden"].update(change)
            self.write("ANDROIDREADER", bad)
            with self.subTest(change=change):
                self.assertIn("controls-tap-393", self.receipt("android")["sources"]["ANDROIDREADER"]["evidenceErrors"])
        base = {"article": "reader:100", "ready": "true", "bars": "visible", "scroll": 1300, "search": False}
        point = dict(base, paragraph=True, pointer="touch", trusted=True, selected=False, id=6, focus="toggle-search",
                     x=196.55, y=365.2, hitParagraph=True, primary=True, button=0, modified=False, overlays=[])
        events = [dict(base, type="start"), dict(base, type="escape", search=True, focus="INPUT", queryLength=0),
                  dict(point, type="pointerdown", time=47692, now=47958.8), dict(point, type="pointerup", time=48142),
                  dict(point, type="click", time=48142, now=48437.7, focus="reader-shortcut-scope", detail=1),
                  dict(base, type="data-reader-controls", bars="hidden"), dict(base, type="end", bars="hidden")]
        filled = {"width": 393, "events": deepcopy(events)}
        filled["events"][1]["queryLength"] = 4
        for index, change in [(1, {"queryLength": 0}), (1, {"queryLength": True}),
                              (2, {"trusted": False}), (4, {"detail": 2})]:
            bad = deepcopy(filled)
            bad["events"][index].update(change)
            report["searchTap"] = {"width": 393, "nonempty": bad, "events": events}
            self.write("ANDROIDREADER", report)
            self.assertEqual(self.receipt("android")["workflows"]["B08"]["status"], "invalid")
        # 450 ms is eligible even with slower callback delivery. The observed 738.1 ms
        # event gap cannot explain a transition, even if a report claims one.
        for index, change in [(0, {}), (2, {"focus": "INPUT"}), (2, {"paragraph": False}), (3, {"id": 8}),
                              (2, {"primary": False}), (2, {"modified": True}), (2, {"button": 1}),
                              (3, {"modified": True}), (4, {"modified": True}),
                              (2, {"hitParagraph": False}), (3, {"time": 48143}), (3, {"time": 47691}),
                              (3, {"type": "pointercancel"}), (4, {"trusted": False}), (4, {"detail": 2}),
                              (4, {"id": 7}), (4, {"x": None}),
                              (4, {"time": 48430.1}), (4, {"time": 48142.1, "now": 48143}),
                              (4, {"time": 47691}), (2, {"time": None}), (4, {"time": True}),
                              (4, {"selected": True}), (5, {"bars": "visible"}), (6, {"scroll": 1302}),
                              (6, {"article": "reader:99"})]:
            with self.subTest(change=change):
                trace = events.copy()
                trace[index] = {**trace[index], **change}
                report["searchTap"] = {"width": 393, "nonempty": filled, "events": trace}
                self.write("ANDROIDREADER", report)
                self.assertEqual(self.receipt("android")["workflows"]["B08"]["status"], "invalid" if change else "passed")

        # The physical WebView sometimes delivered only Escape keyup while closing the IME.
        # In a different trace the viewport moved after pointerup, so click hit another paragraph.
        keyup = dict(events[1], type="escape-up")
        resize = dict(base, type="viewport-resize", offset=0, viewportHeight=818)
        for keydown, same_paragraph, expected in [(True, True, "passed"), (False, True, "invalid"),
                                                  (True, False, "invalid")]:
            with self.subTest(escape_keydown=keydown, click_on_original=same_paragraph):
                trace = [events[0], *([events[1]] if keydown else []), keyup,
                         *[dict(e, offset=298.18, viewportHeight=520) for e in events[2:4]], resize,
                         dict(events[4], offset=0, viewportHeight=818, paragraph=same_paragraph,
                              hitParagraph=same_paragraph), *events[5:]]
                report["searchTap"] = {"width": 393, "nonempty": filled, "events": trace}
                self.write("ANDROIDREADER", report)
                self.assertEqual(self.receipt("android")["workflows"]["B08"]["status"], expected)

        # A later hidden state cannot rescue an obstructed touch or a tap cancelled by toolbar focus.
        for index in (2, 3, 4):
            for overlays in (None, ["app-nav-search"], ["DIALOG"]):
                with self.subTest(boundary=index, overlays=overlays):
                    trace = events.copy()
                    trace[index] = {**trace[index], "overlays": overlays}
                    if overlays is None:
                        del trace[index]["overlays"]
                    report["searchTap"] = {"width": 393, "nonempty": filled, "events": trace}
                    self.write("ANDROIDREADER", report)
                    self.assertEqual(self.receipt("android")["workflows"]["B08"]["status"], "invalid")
        for at, focus, expected in [(2, "toggle-search", "passed"), (3, "toggle-search", "invalid"),
                                    (4, "toggle-search", "invalid"), (5, "toggle-search", "invalid"),
                                    (4, "reader-shortcut-scope", "passed")]:
            with self.subTest(focus_at=at, focus=focus):
                event = dict(base, type="focusin", focus=focus)
                report["searchTap"] = {"width": 393, "nonempty": filled, "events": events[:at] + [event] + events[at:]}
                self.write("ANDROIDREADER", report)
                self.assertEqual(self.receipt("android")["workflows"]["B08"]["status"], expected)

        # Returning focus can scroll the reader even when the test later re-centers it.
        for offset, expected in [(1, "passed"), (-334.545, "invalid"), (float("nan"), "invalid")]:
            with self.subTest(search_focus_scroll=offset):
                focus = dict(base, type="focusin", focus="toggle-search", scroll=base["scroll"] + offset)
                report["searchTap"] = {"width": 393, "nonempty": filled, "events": events[:2] + [focus] + events[2:]}
                self.write("ANDROIDREADER", report)
                self.assertEqual(self.receipt("android")["workflows"]["B08"]["status"], expected)

        for extra, expected in [
            (dict(point, type="pointermove", y=point["y"] + 8), "passed"),
            (dict(point, type="pointermove", y=point["y"] + 8.1), "invalid"),
            (dict(point, type="pointermove", x=float("inf")), "invalid"),
            (dict(base, type="contextmenu"), "invalid"),
            (dict(base, type="selectionchange", selected=True), "invalid"),
        ]:
            for at in [3, 5]:
                with self.subTest(interruption=extra, at=at):
                    report["searchTap"] = {"width": 393, "nonempty": filled, "events": events[:at] + [extra] + events[at:]}
                    self.write("ANDROIDREADER", report)
                    status = self.receipt("android")["workflows"]["B08"]["status"]
                    self.assertEqual(status, "passed" if at == 5 and extra["type"] == "pointermove" else expected)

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

    def test_windows_picker_requires_the_exact_path_read_back_from_its_dialog(self):
        self.cases = {"W03": self.matrix["W03"]}
        path = r"C:\test files\RSS Reader 中文 + (sample).css"
        selection = {"pid": 23, "action": "select", "closed": True, "path": path, "inputLanguage": "0804",
                     "fieldClass": "Edit", "controlId": 1148}
        report = {
            "suite": "native_files", "status": "passed", "viewportWidths": [1280],
            "identity": {"platform": "windows", "source": self.commit, "artifactSha256": "b" * 64, "pid": 23},
            "filePath": path,
            "checks": [{"name": name, "pass": True} for _, name in self.cases["W03"][1]],
        }
        for change, expected in [
            ({}, "passed"), ({"inputLanguage": "0809"}, "passed"),
            ({"fieldClass": "ComboBox"}, "invalid"), ({"controlId": 1149}, "invalid"),
            ({"path": path.replace("\\", "、")}, "invalid"), ({"path": path.replace(":", "：")}, "invalid"),
            ({"path": path + "x"}, "invalid"), ({"path": None}, "invalid"),
            ({"pid": 24}, "invalid"), ({"closed": False}, "invalid"), ({"inputLanguage": ""}, "invalid"),
        ]:
            with self.subTest(change=change):
                report["dialogs"] = [{"pid": 23, "action": "cancel", "closed": True}, {**selection, **change}]
                self.write("WINFILES", report)
                self.assertEqual(self.receipt("windows")["workflows"]["W03"]["status"], expected)
        report["filePath"] = path.replace("\\", "/")
        report["dialogs"][1] = {**selection, "path": report["filePath"].replace("/", "、")}
        self.write("WINFILES", report)
        self.assertEqual(self.receipt("windows")["workflows"]["W03"]["status"], "invalid")

    def test_windows_flag_writes_require_a_reader_log_without_signal_hoists(self):
        self.cases = {k: self.matrix[k] for k in ("W02", "W04")}
        self.write("WINREADER", {
            "suite": "native_reader", "status": "passed", "viewportWidths": [1280, 390],
            "identity": {"platform": "windows", "source": self.commit, "artifactSha256": "b" * 64},
            "checks": [{"name": name, "pass": True} for _, refs in self.cases.values() for _, name in refs],
        })
        log = self.root / "processes/reader/app.log"
        log.parent.mkdir(parents=True)
        warning = b"WARN dioxus_signals::warnings::__copy_value_hoisted: A Copy Value created in "
        for raw, expected in [(None, "invalid"), (b"", "invalid"), (b" \r\n", "invalid"),
                              (warning + b"rssr_app::pages::reader_page::ReaderPage\r\n", "invalid"),
                              (warning + b"another_page\r\nINFO reader_page\r\n", "passed")]:
            with self.subTest(log=raw):
                if raw is not None:
                    log.write_bytes(raw)
                receipt = self.receipt("windows")
                self.assertEqual(receipt["workflows"]["W02"]["status"], expected)
                self.assertEqual(receipt["workflows"]["W04"]["status"], "passed")
                if expected == "passed":
                    obs = receipt["sources"]["WINREADER"]["observations"]
                    for width in [1280, 390]:
                        self.assertEqual(obs[f"reader-shortcuts-flags-and-return-{width}"]["logSha256"],
                                         hashlib.sha256(raw).hexdigest())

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
        cases, entries = self.matrix, self.entries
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
        cases, entries = self.matrix, self.entries
        self.assertTrue({("UI", cell) for cell in cells} <= set(cases["L04"][1]))
        self.assertIn("action/open-directory", entries)
        with self.assertRaises(ValueError):
            list(expand("LIST {any}"))


class AndroidSearchTimingTests(unittest.TestCase):
    def setUp(self):
        self.lines = ["10.124 4375 4375 I ImeTracker: app.reader:a916b9a7: onRequestHide",
                      "10.633 4375 4375 I ImeTracker: app.reader:a916b9a7: onHidden"]
        base = {"article": "reader:100", "ready": "true", "bars": "visible", "scroll": 1135, "search": False,
                "focus": "toggle-search", "offset": 298.18, "viewportHeight": 520, "height": 818}
        point = {"paragraph": True, "pointer": "touch", "trusted": True, "selected": False, "id": 6,
                 "x": 196, "y": 546, "hitParagraph": True, "primary": True, "button": 0, "modified": False,
                 "overlays": []}

        def event(kind, now, **fields):
            return dict(base, **fields, type=kind, now=now, wallMs=10000 + now)

        self.events = [
            event("start", 60, search=True, focus="INPUT"),
            event("escape", 78, search=True, focus="INPUT", trusted=True),
            event("search-removed", 116), event("focusin", 123),
            event("pointerdown", 152, time=137.2, **point), event("pointerup", 154, time=137.5, **point),
            event("click", 156, time=137.5, detail=1, focus="reader-shortcut-scope", **point),
            event("data-reader-controls", 450, bars="hidden"), event("end", 570, bars="hidden"),
        ]

    def result(self, lines=None):
        return search_timing({"width": 392, "events": self.events}, "app.reader", 4375,
                             self.lines if lines is None else lines)

    def focus_first(self):
        self.events[1].update(target="INPUT", time=77, queryLength=2, composing=False, modified=False, repeat=False)
        focus, removed = self.events[2:4]
        focus.update(type="focusin", target="toggle-search", trusted=True, search=True, expanded="true",
                     overlays=["app-nav-search"])
        removed.update(type="search-removed", overlays=[])

    def test_focus_first_hit_and_contracted_ime_are_independent(self):
        self.focus_first()
        self.assertTrue(self.result()["focusFirstTap"])
        self.assertTrue(self.result()["strictNonempty"])
        # F2: the viewport recovered before pointerdown, onHidden came later.
        for e in self.events[4:]:
            e.update(offset=0, viewportHeight=818)
        result = self.result()
        self.assertEqual((result["focusFirstTap"], result["strictNonempty"], result["ime"]),
                         (True, False, "hiding"))
        self.assertTrue(self.result([])["focusFirstTap"])
        # F8: a hit at down and up cannot vouch for the subsequent click.
        self.events[6].update(paragraph=False, hitParagraph=False, y=248)
        self.assertFalse(self.result()["focusFirstTap"])

    def test_valid_strict_input_remains_visible_when_the_bars_do_not_hide(self):
        self.focus_first()
        result = self.result()
        self.assertTrue(result["strictFocusFirstInput"])
        self.assertTrue(result["strictFocusFirst"])
        self.assertEqual(result["toolbar"], {"changes": ["hidden"], "end": "hidden", "observedAfterClickMs": 414})
        self.events.pop(-2)
        self.events[-1]["bars"] = "visible"
        result = self.result()
        self.assertTrue(result["strictFocusFirstInput"])
        self.assertFalse(result["strictFocusFirst"])
        self.assertNotEqual(result["tap"], "PASS")
        self.assertEqual(result["toolbar"], {"changes": [], "end": "visible", "observedAfterClickMs": 414,
                                            "endedBeforeTapDelay": False})
        with self.assertRaisesRegex(ValueError, "one toolbar transition"):
            search_tap({"searchTap": {"width": 392, "events": self.events}, "viewportWidths": [392]})
        self.assertFalse(self.result([])["strictFocusFirstInput"])
        self.events[-1].update(now=161, wallMs=10161)
        self.assertEqual(self.result()["toolbar"]["observedAfterClickMs"], 5)

    def test_delayed_webview_click_does_not_spend_the_toolbar_timer_before_delivery(self):
        # WebView 133 delivered click 300.9 ms after pointerup, but the event times were adjacent.
        self.focus_first()
        self.events.pop(-2)
        self.events[6].update(now=454.9, wallMs=10455)
        for elapsed, early in [(255.6, True), (279.9, True), (280, False), (560, False)]:
            with self.subTest(elapsed=elapsed):
                self.events[-1].update(now=454.9 + elapsed, wallMs=round(10454.9 + elapsed), bars="visible")
                result = self.result()
                self.assertTrue(result["strictFocusFirstInput"])
                self.assertFalse(result["strictFocusFirst"])
                self.assertEqual(result["toolbar"]["observedAfterClickMs"], elapsed)
                self.assertIs(result["toolbar"]["endedBeforeTapDelay"], early)
                with self.assertRaisesRegex(ValueError, "one toolbar transition"):
                    search_tap({"searchTap": {"width": 392, "events": self.events}, "viewportWidths": [392]})

    def test_a_second_transition_is_an_output_failure_even_if_the_click_was_valid(self):
        self.focus_first()
        self.events.insert(-1, dict(self.events[-2], now=490, wallMs=10490, bars="visible"))
        self.events[-1]["bars"] = "visible"
        result = self.result()
        self.assertTrue(result["strictFocusFirstInput"])
        self.assertFalse(result["strictFocusFirst"])
        self.assertEqual(result["toolbar"]["changes"], ["hidden", "visible"])
        self.assertNotEqual(result["tap"], "PASS")

    def test_no_transition_must_not_mask_invalid_touch_or_focus_evidence(self):
        self.focus_first()
        self.events.pop(-2)
        self.events[-1]["bars"] = "visible"
        for index, change in [(4, {"offset": 0, "viewportHeight": 818}), (4, {"bars": "hidden"}),
                              (5, {"overlays": ["app-nav-search"]}), (6, {"hitParagraph": False}),
                              (6, {"id": 19}), (6, {"trusted": False})]:
            with self.subTest(change=change):
                with patch.dict(self.events[index], change):
                    self.assertFalse(self.result()["strictFocusFirstInput"])
        for kind, fields in [("focusin", {"focus": "toggle-search"}), ("selectionchange", {"selected": True}),
                             ("pointercancel", {}), ("contextmenu", {}), ("click", {})]:
            with self.subTest(kind=kind):
                self.events.insert(-1, dict(self.events[6], type=kind, **fields))
                self.assertFalse(self.result()["strictFocusFirstInput"])
                self.events.pop(-2)

    def test_late_resize_notification_does_not_prove_a_contracted_press(self):
        # Xiaomi Q8: the live viewport had recovered at down, but its resize
        # notification arrived after the click. IME onHidden was later still.
        self.focus_first()
        for e in self.events:
            e.update(offset=0)
        for e in self.events[4:]:
            e.update(viewportHeight=818.18)
        resize = dict(self.events[3], type="viewport-resize", now=163, wallMs=10163,
                      viewportHeight=818.18, focus="reader-shortcut-scope")
        self.events.insert(7, resize)
        result = self.result()
        self.assertTrue(result["focusFirstTap"])
        self.assertEqual(result["ime"], "hiding")
        self.assertFalse(result["contracted"])
        self.assertFalse(result["strictNonempty"])
        # Same callback order with an actually contracted down is eligible.
        self.events[4].update(viewportHeight=520)
        self.assertTrue(self.result()["strictNonempty"])

    def test_strict_focus_first_cannot_combine_two_different_taps(self):
        self.focus_first()
        nonempty = {"width": 392, "events": self.events}
        empty = deepcopy(nonempty)
        empty["events"][1]["queryLength"] = 0
        empty["nonempty"] = nonempty
        receipt = {"identity": {"package": "app.reader", "pid": 4375}, "searchTap": empty}
        with tempfile.TemporaryDirectory() as tmp:
            log, report = Path(tmp) / "ime.log", Path(tmp) / "acceptance.json"
            log.write_text("\n".join(self.lines))

            def analyze(*options):
                report.write_text(json.dumps(receipt))
                output = io.StringIO()
                with redirect_stdout(output):
                    timing_main([str(report), *options])
                return json.loads(output.getvalue())

            self.assertFalse(analyze("--nonempty")["strictFocusFirst"])
            self.assertFalse(analyze("--ime-log", str(log))["strictFocusFirst"])
            self.assertTrue(analyze("--nonempty", "--ime-log", str(log))["strictFocusFirst"])
            # A strict empty hit in the outer trace cannot qualify a restored nonempty hit.
            self.events[4].update(offset=0, viewportHeight=818)
            result = analyze("--nonempty", "--ime-log", str(log))
            self.assertTrue(result["focusFirstTap"])
            self.assertFalse(result["strictFocusFirst"])
            self.assertEqual(result["firstRestored"], {"event": "pointerdown", "afterRemovalMs": 29})
            self.events[1]["queryLength"] = 0
            self.assertFalse(analyze("--nonempty", "--ime-log", str(log))["strictFocusFirst"])
            del empty["nonempty"]
            with redirect_stdout(io.StringIO()), self.assertRaisesRegex(ValueError, "searchTap.nonempty"):
                analyze("--nonempty")

    def test_ime_hiding_with_a_restored_viewport_at_delivery_is_not_strict_input(self):
        self.focus_first()
        # Xiaomi V1–V8: removal at 520px, delivery at 818.18px. The resize
        # notification can fall on either side of the native press time (137.2).
        for event in self.events:
            event.update(offset=0)
            if event.get("paragraph"):
                event.update(y=339)
        for event in self.events[4:]:
            event.update(viewportHeight=818.18)
        resize = dict(self.events[3], type="viewport-resize", viewportHeight=818.18)
        self.events.insert(4, resize)
        for now in (133, 141):
            with self.subTest(resize=now):
                resize.update(now=now, wallMs=10000 + now)
                result = self.result()
                self.assertTrue(result["contractedAtRemoval"])
                self.assertEqual(result["firstRestored"],
                                 {"event": "viewport-resize", "afterRemovalMs": now - 123})
                self.assertFalse(result["contracted"])
                self.assertFalse(result["strictFocusFirstInput"])
                self.assertFalse(result["strictFocusFirst"])
                self.assertTrue(result["focusFirstTap"])
                self.assertEqual(result["ime"], "hiding")

    def test_pre_escape_or_overlapping_ime_requests_cannot_certify_this_dismissal(self):
        self.focus_first()
        start, end = self.lines
        other = start.replace("10.124", "10.190").replace("a916b9a7", "ee")
        for lines in [[start.replace("10.124", "10.074"), end],
                      [start, other, end], [start, other.replace("Hide", "Show"), end]]:
            with self.subTest(lines=lines):
                result = self.result(lines)
                self.assertEqual(result["ime"], "unknown")
                self.assertTrue(result["focusFirstTap"])
                self.assertFalse(result["strictFocusFirst"])
        self.assertTrue(self.result([start, end, other.replace("10.190", "10.700")])["strictFocusFirst"])
        self.assertTrue(self.result([start, other + " reason HIDE_SOFT_INPUT_ON_ANIMATION_STATE_CHANGED", end])
                        ["strictFocusFirst"])

    def test_focus_first_requires_one_continuous_return_before_the_input_timestamp(self):
        self.focus_first()
        for index, change in [
            (1, {"queryLength": 0}), (2, {"trusted": False}), (2, {"target": "INPUT"}),
            (2, {"expanded": "false"}), (2, {"search": False}), (2, {"overlays": []}),
            (3, {"focus": "BODY"}), (3, {"overlays": ["settings"]}),
            (3, {"now": 116, "wallMs": 10116}), (4, {"time": 123}), (4, {"time": 122}),
            (4, {"wallMs": 10400}), (5, {"hitParagraph": False}), (7, {"bars": "visible"}),
        ]:
            with self.subTest(change=change):
                original = self.events[index]
                self.events[index] = dict(original, **change)
                self.assertFalse(self.result()["focusFirstTap"])
                self.events[index] = original
        for kind in ("focusout", "focusin", "search-removed", "viewport-resize"):
            with self.subTest(kind=kind):
                self.events.insert(4, dict(self.events[3], type=kind, search=kind == "viewport-resize"))
                self.assertFalse(self.result()["focusFirstTap"])
                del self.events[4]

    def test_nonempty_is_measured_at_keydown_even_if_search_clears_before_blur(self):
        self.events[1].update(target="INPUT", time=77, queryLength=2, composing=False, modified=False, repeat=False)
        self.events[2:2] = [dict(self.events[1], type=kind, queryLength=0, time=t, now=t, wallMs=10000 + t)
                            for kind, t in [("input", 82), ("search", 89), ("change", 100)]]
        result = self.result()
        self.assertEqual(result["queryAtEscape"], "nonempty")
        self.assertEqual(result["focusToRemovalMs"], -7)
        self.assertFalse(result["focusFirstTap"])
        self.assertTrue(result["strictNonempty"])
        self.events[5:7] = [dict(self.events[6], now=102, wallMs=10102), self.events[5]]
        self.assertEqual(self.result()["focusToRemovalMs"], 14)
        self.assertTrue(self.result()["strictNonempty"])
        self.events[5].update(now=90, wallMs=10090)
        self.assertFalse(self.result()["strictNonempty"], "out-of-order callbacks")

    def test_nonempty_requires_one_direct_unmodified_search_key_and_a_complete_tap(self):
        key = self.events[1]
        self.assertEqual(self.result()["queryAtEscape"], "unknown")
        key.update(target="INPUT", time=77, queryLength=2, composing=False, modified=False, repeat=False)
        for field, invalid in [("target", "BUTTON"), ("modified", True), ("repeat", True),
                               ("composing", True), ("trusted", False), ("queryLength", False),
                               ("queryLength", -1), ("queryLength", 0.5), ("time", 79), ("time", None)]:
            with self.subTest(field=field, invalid=invalid):
                original, key[field] = key[field], invalid
                self.assertFalse(self.result()["strictNonempty"])
                key[field] = original
        key["queryLength"] = 0
        self.assertEqual(self.result()["queryAtEscape"], "empty")
        self.assertFalse(self.result()["strictNonempty"])
        key["queryLength"] = 2
        self.events[6].update(hitParagraph=False)
        self.assertTrue(self.result()["strictDown"])
        self.assertFalse(self.result()["strictNonempty"])
        self.events[6].update(hitParagraph=True)
        self.events[4].update(offset=0, viewportHeight=818)
        self.assertFalse(self.result()["strictNonempty"])
        self.assertFalse(self.result([])["strictNonempty"])

    def test_offset_at_down_and_system_hide_are_independent(self):
        timing = self.result()
        self.assertEqual((timing["strictDown"], timing["tap"], timing["deliveryLagMs"]), (True, "PASS", 14.8))
        self.assertEqual((timing["requestToDeliveryMs"], timing["deliveryToHiddenMs"]), (28, 481))
        self.events[4].update(offset=0, viewportHeight=818)
        self.assertEqual(self.result()["ime"], "hiding")
        self.assertFalse(self.result()["strictDown"])
        self.events[4].update(viewportHeight=520)
        self.assertTrue(self.result()["strictDown"])

    def test_changed_paragraph_rejects_the_tap_even_when_down_qualified_and_bars_hid(self):
        self.events[6].update(offset=0, viewportHeight=818, y=248, paragraph=False, hitParagraph=False)
        timing = self.result()
        self.assertTrue(timing["strictDown"])
        self.assertEqual(timing["hits"], [True, True, False])
        self.assertIn("intended", timing["tap"])

    def test_delivery_after_removal_is_not_proof_of_an_input_after_removal(self):
        self.events[2:4] = self.events[3:1:-1]
        self.events[3].update(now=145, wallMs=10145)
        timing = self.result()
        self.assertEqual(timing["tap"], "PASS")
        self.assertTrue(timing["closedAtDelivery"])
        self.assertFalse(timing["strictDown"])
        self.assertEqual(timing["removalToDownMs"], -7.8)

    def test_missing_conflicting_or_other_process_tracker_cannot_prove_the_window(self):
        start, end = self.lines
        for lines in [[], [start], [start, end.replace("4375", "4376")],
                      [start, end.replace("app.reader", "app.reader.other")],
                      [start, end.replace("a916b9a7", "cc")], [start, end, end],
                      [start, end.replace("onHidden", "onCancelled"), end],
                      [start, start.replace("a916b9a7", "cc"), end],
                      [start.replace("10.124", "10.140"), end],
                      [start, end.replace("10.633", "10.152")]]:
            with self.subTest(lines=lines):
                self.assertEqual(self.result(lines)["ime"], "unknown")
                self.assertFalse(self.result(lines)["strictDown"])
        self.assertEqual(self.result([start, end.replace("10.633", "10.130")])["ime"], "hidden")
        self.events[-1]["wallMs"] += 1000
        self.assertEqual(self.result()["ime"], "unknown")

    def test_untrusted_escape_cannot_certify_the_dismissal(self):
        self.events[1]["trusted"] = False
        self.assertFalse(self.result()["strictDown"])

    def test_composing_escape_can_clear_the_editor_without_closing_or_sending_a_tap(self):
        key = self.events[1]
        key.update(target="INPUT", time=77, queryLength=2, composing=True, modified=False, repeat=False)
        edited = dict(key, type="input", queryLength=0)
        events = [*self.events[:2], edited, dict(edited, type="search"), dict(edited, type="end")]
        timing = search_timing({"width": 392, "events": events}, "app.reader", 4375, self.lines)
        self.assertTrue(timing["composingAtEscape"])
        self.assertTrue(timing["searchAtEnd"])
        self.assertEqual(timing["queryAtEscape"], "unknown")
        self.assertFalse(timing["strictNonempty"])
        self.assertFalse(self.result()["strictDown"], "later actions cannot make a composing key eligible")

    def test_focus_can_return_while_search_is_still_expanded(self):
        self.events[2:4] = [dict(self.events[3], now=96, wallMs=10096, expanded="true", search=True),
                            self.events[2]]
        timing = self.result()
        self.assertEqual(timing["focusToRemovalMs"], 20)
        self.assertTrue(timing["searchAtFocus"])
        self.assertEqual(timing["expandedAtFocus"], "true")
        self.assertTrue(timing["strictDown"])

    def test_missing_or_invalid_times_never_default_to_a_window(self):
        for index, key in [(4, "time"), (2, "now"), (5, "wallMs")]:
            with self.subTest(key=key):
                value = self.events[index].pop(key)
                self.assertFalse(self.result()["strictDown"])
                self.events[index][key] = value
        self.events[4]["time"] = 155
        self.assertFalse(self.result()["strictDown"])

    def test_animation_state_request_is_not_the_original_hide_request(self):
        start, end = self.lines
        callback = start.replace("a916b9a7", "23").replace("10.124", "10.129")
        callback += " at ORIGIN_CLIENT reason HIDE_SOFT_INPUT_ON_ANIMATION_STATE_CHANGED fromUser false"
        timing = self.result([start, callback, end.replace("10.633", "10.130")])
        self.assertEqual(timing["ime"], "hidden")
        self.assertFalse(timing["strictDown"])
        self.assertEqual(self.result([callback, end.replace("a916b9a7", "23")])["ime"], "unknown")

    def test_unsent_gesture_is_only_a_setup_observation(self):
        result = search_timing({"bodySent": False}, "app.reader", 4375, [])
        self.assertEqual(result["tap"], "not sent")
        self.assertFalse(result["strictDown"])
        trace = {"bodySent": False, "width": 392, "events": self.events}
        self.assertFalse(search_timing(trace, "app.reader", 4375, self.lines)["strictDown"])


if __name__ == "__main__":
    unittest.main()

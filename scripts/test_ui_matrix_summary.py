"""The aggregate must follow original bytes, candidate and host rather than copied green rows."""
from copy import deepcopy
import json
from pathlib import Path
from shutil import copytree
import tempfile
import unittest

from check_ui_feedback_matrix import grade
from summarize_ui_matrix import summarize


class SummaryTests(unittest.TestCase):
    commit = "a" * 40
    cases = {"A01": ("web", [("WEB", "read")]), "A02": ("web", [("GLASS", "read")]),
             "G01": ("linux", [("GTK", "navigate")]), "P01": ("pages", [("DEMO", "open")]),
             "H01": ("device", [])}

    def write(self, path, item):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(item))

    def store(self, host, directory):
        receipt = grade(self.cases, set(), host, directory, self.commit)
        receipt["ci"] = {"runId": "100" if host != "pages" else "101"}
        self.write(directory / "workflow-results.json", receipt)
        return receipt

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.web = self.root / "ci-ui-workflow-results"
        self.linux = self.root / "ci-native-linux"
        self.pages = self.root / "pages-run"
        for name, preset in (("default", "default"), ("amethyst-glass", "amethyst-glass")):
            self.write(self.web / f"web/{name}/assertions.json", {
                "suite": "regression", "serverBuild": "dev-" + self.commit[:12], "preset": preset,
                "assertions": [{"name": "read", "pass": True}], "status": "passed"})
        self.receipt = self.store("web", self.web)
        self.write(self.linux / "linux/acceptance.json", {
            "suite": "linux_webkitgtk", "commit": self.commit, "host": "Linux", "binarySha256": "b" * 64,
            "status": "passed", "cases": [{"name": "navigate", "pass": True}]})
        self.store("linux", self.linux)
        self.write(self.pages / "pages-build.json", {
            "commit": self.commit, "indexSha256": "c" * 64, "wasm": {"app.wasm": "d" * 64}})
        self.write(self.pages / "result.json", {
            "suite": "pages", "indexSha256": "c" * 64, "wasmSha256": "d" * 64, "wasmPath": "app.wasm",
            "status": "passed", "cases": [{"name": "open", "pass": True}]})
        self.store("pages", self.pages)

    def report(self, pages=None):
        return summarize(self.cases, set(), self.commit, self.root, pages, "100")

    def retry(self, attempt):
        directory = self.web.with_name(f"{self.web.name}-attempt-{attempt}")
        copytree(self.web, directory)
        receipt = deepcopy(self.receipt)
        receipt["ci"]["attempt"] = str(attempt)
        self.write(directory / "workflow-results.json", receipt)
        return directory, receipt

    def test_latest_attempt_wins_per_host_even_when_downloaded_first(self):
        self.retry(10)
        older, _ = self.retry(9)
        (older / "workflow-results.json").unlink()
        (self.web / "workflow-results.json").unlink()
        report = self.report(self.pages)
        self.assertEqual(report["counts"], {"passed": 4})
        self.assertEqual(report["hosts"]["web"]["ci"]["attempt"], "10")

    def test_damaged_retry_cannot_fall_back_to_a_passing_attempt(self):
        directory, receipt = self.retry(2)
        path = directory / "workflow-results.json"
        path.unlink()
        self.assertEqual(self.report()["counts"], {"missing": 2, "passed": 1})
        for field, value in [("attempt", "1"), ("attempt", None), ("runId", "101")]:
            with self.subTest(field=field, value=value):
                wrong = deepcopy(receipt)
                wrong["ci"][field] = value
                self.write(path, wrong)
                self.assertEqual(self.report()["counts"], {"invalid": 2, "passed": 1})
        self.write(path, receipt)
        (directory / "web/default/assertions.json").unlink()
        self.assertEqual(self.report()["workflows"]["A01"]["status"], "invalid")

    def test_native_retry_is_independent_of_web_and_pages(self):
        directory = self.root / "ci-native-linux-attempt-2"
        self.linux.rename(directory)
        receipt = self.store("linux", directory)
        receipt["ci"]["attempt"] = "2"
        self.write(directory / "workflow-results.json", receipt)
        self.assertEqual(self.report(self.pages)["counts"], {"passed": 4})
        directory.rename(self.root / "ci-native-linux-attempt-02")
        self.assertEqual(self.report()["workflows"]["G01"]["status"], "invalid")

    def test_external_pages_and_manual_cannot_inflate_the_total(self):
        report = self.report()
        self.assertEqual(report["counts"], {"passed": 3})
        self.assertEqual(report["external"], ["P01"])
        self.assertEqual(report["manual"], ["H01"])
        self.assertEqual(self.report(self.pages)["counts"], {"passed": 4})
        self.assertEqual(self.report(self.root / "absent")["counts"], {"passed": 3, "missing": 1})
        self.write(self.pages / "pages-build.json", {"commit": "f" * 40})
        self.assertEqual(self.report(self.pages)["workflows"]["P01"]["status"], "invalid")

    def test_wrong_identity_or_cross_host_claim_is_rejected(self):
        for change in [{"profile": "linux"}, {"commit": "c" * 40}, {"ci": {"runId": "102"}},
                       {"ci": None}, {"workflows": {}}, {"sources": []},
                       {"workflows": {**self.receipt["workflows"], "H01": {"host": "device", "status": "passed"}}}]:
            with self.subTest(change=change):
                self.write(self.web / "workflow-results.json", {**self.receipt, **change})
                self.assertEqual(self.report()["counts"], {"passed": 1, "invalid": 2})

    def test_changed_source_and_missing_check_affect_only_their_consumers(self):
        original = self.web / "web/default/assertions.json"
        raw = original.read_bytes()
        original.write_bytes(raw + b" ")
        report = self.report()
        self.assertEqual(report["hosts"]["web"]["differences"], {"A01": ["WEB"]})
        self.assertEqual(report["counts"], {"passed": 2, "invalid": 1})
        original.write_bytes(raw)
        copy = deepcopy(self.receipt)
        copy["workflows"]["A02"]["checks"] = []
        self.write(self.web / "workflow-results.json", copy)
        self.assertEqual(self.report()["hosts"]["web"]["differences"], {"A02": ["workflow"]})

    def test_missing_corrupt_and_failed_receipts_stay_distinct(self):
        receipt = self.linux / "workflow-results.json"
        receipt.unlink()
        self.assertEqual(self.report()["workflows"]["G01"]["status"], "missing")
        receipt.write_bytes(b"{")
        self.assertEqual(self.report()["workflows"]["G01"]["status"], "invalid")
        source = self.linux / "linux/acceptance.json"
        item = json.loads(source.read_bytes())
        item["cases"][0]["pass"] = False
        self.write(source, item)
        self.store("linux", self.linux)
        self.assertEqual(self.report()["workflows"]["G01"]["status"], "failed")


if __name__ == "__main__":
    unittest.main()

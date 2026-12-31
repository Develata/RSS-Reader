"""Exercise feature switches without a Rust toolchain or the user's build tree."""
import sys
import tempfile
import unittest
from unittest.mock import patch

import check_rule_boundary as boundary


class RuleBoundaryTests(unittest.TestCase):
    def test_interleaved_suites_use_their_own_presentation_library(self):
        # Cargo's top-level .rlib path stays the same across feature changes.
        def build(package, target):
            library = target / "librssr_presentation.rlib"
            library.write_text(package, encoding="utf-8")
            return library

        checked = []

        def check(name, externs, library, target):
            self.assertEqual(library.read_text(encoding="utf-8"), boundary.SUITES[name][0])
            checked.append(name)

        names = ["entries", "entries_state", "reader", "feeds", "settings"]
        with tempfile.TemporaryDirectory() as tmp, \
                patch.object(sys, "argv", ["check", *names, "feeds", "--target-dir", tmp]), \
                patch.object(boundary, "build_dependencies", side_effect=build) as compile_lib, \
                patch.object(boundary, "check_suite", side_effect=check):
            boundary.main()
            self.assertCountEqual(checked, names)
            self.assertEqual(compile_lib.call_count, len({boundary.SUITES[n][0] for n in names}))


if __name__ == "__main__":
    unittest.main()

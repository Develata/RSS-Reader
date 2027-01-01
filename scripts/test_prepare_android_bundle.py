"""Keep MainActivity's existing flags when adding resource and text changes."""
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

from prepare_android_bundle import android_attr, patch_manifest


class ActivityConfigTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name) / "AndroidManifest.xml"

    def manifest(self, flags):
        self.path.write_text(
            '<manifest xmlns:android="http://schemas.android.com/apk/res/android"><application>'
            f'<activity android:name="dev.dioxus.main.MainActivity" android:configChanges="{flags}"/>'
            '<activity android:name=".Other" android:configChanges="uiMode"/>'
            '</application></manifest>', encoding="utf-8"
        )

    def mask(self):
        main, other = ET.parse(self.path).findall("application/activity")
        key = android_attr("configChanges")
        self.assertEqual(other.get(key), "uiMode")
        name = main.attrib[key].removeprefix("@integer/")
        resource = ET.parse(self.path.parent / "res" / "values" / f"{name}.xml")
        return int(resource.findtext(f"integer[@name='{name}']"), 0)

    def test_current_flags_survive_packaging_and_repackaging(self):
        self.manifest("orientation|screenLayout|screenSize|keyboardHidden")
        for _ in range(2):
            patch_manifest(self.path)
            self.assertEqual(self.mask(), 0xC0000DA0)

    def test_does_not_invent_unrelated_template_flags(self):
        self.manifest("screenSize|fontScale")
        patch_manifest(self.path)
        self.assertEqual(self.mask(), 0xC0000C00)

    def test_template_can_already_handle_smallest_width(self):
        self.manifest("screenSize|smallestScreenSize|screenLayout")
        patch_manifest(self.path)
        self.assertEqual(self.mask(), 0xC0000D00)

    def previous_mask(self, value):
        self.manifest("@integer/rssr_activity_config_changes")
        resource = self.path.parent / "res/values/rssr_activity_config_changes.xml"
        resource.parent.mkdir(parents=True)
        resource.write_text(
            f'<resources><integer name="rssr_activity_config_changes">{value}</integer></resources>',
            encoding="utf-8",
        )
        return resource

    def test_repackaging_upgrades_the_previous_generated_mask(self):
        resource = self.previous_mask("0xc00005a0")
        patch_manifest(self.path)
        self.assertEqual(self.mask(), 0xC0000DA0)
        upgraded = resource.read_bytes()
        patch_manifest(self.path)
        self.assertEqual(resource.read_bytes(), upgraded)

    def test_repackaging_rejects_unrecognized_generated_bits(self):
        resource = self.previous_mask("0xc00005a1")
        original = resource.read_bytes()
        with self.assertRaisesRegex(ValueError, "unrecognized generated configChanges"):
            patch_manifest(self.path)
        self.assertEqual(resource.read_bytes(), original)

    def test_repackaging_rejects_empty_generated_mask(self):
        self.previous_mask("")
        with self.assertRaisesRegex(ValueError, "missing generated configChanges"):
            patch_manifest(self.path)

    def test_unrecognized_template_changes_are_not_silently_dropped(self):
        self.manifest("orientation|newFlag")
        with self.assertRaisesRegex(ValueError, "newFlag"):
            patch_manifest(self.path)


if __name__ == "__main__":
    unittest.main()

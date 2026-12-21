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
            self.assertEqual(self.mask(), 0xC00005A0)

    def test_only_resource_paths_and_font_scale_are_added(self):
        self.manifest("screenSize|fontScale")
        patch_manifest(self.path)
        self.assertEqual(self.mask(), 0xC0000400)

    def test_unrecognized_template_changes_are_not_silently_dropped(self):
        self.manifest("orientation|newFlag")
        with self.assertRaisesRegex(ValueError, "newFlag"):
            patch_manifest(self.path)


if __name__ == "__main__":
    unittest.main()

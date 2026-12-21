"""Observations shared by the WKWebView driver and offline matrix checks."""
from hashlib import sha256
import json
from pathlib import Path
import re


APP = "rssr-app"
PRESET = Path(__file__).resolve().parents[1] / "assets/themes/amethyst-glass.css"
CLICK = {
    "directory-open": "打开目录", "directory-close": "收起目录", "directory-return": "打开目录",
    "settings-entry": "设置", "theme-preview": "预览主题：Amethyst Glass", "theme-save": "保存设置",
    "home": "Read / 首页", "settings-again": "设置",
}
STEPS = {
    "directory-modal": ("directory-open", "directory-modal", "directory-close", "directory-return"),
    "theme-persistence": ("settings-entry", "theme-preview", "theme-dirty", "theme-save", "theme-saved",
                          "home", "settings-again", "theme-selected"),
}


def nodes(tree):
    yield tree
    for child in tree.get("children", []):
        yield from nodes(child)


def visible_target(snapshot, step):
    elements = list(nodes(snapshot["tree"]))
    dialog = next((n for n in elements if n.get("role") == "dialog" and n.get("name") == "文章目录"), None)
    if step == "directory-modal":
        return dialog
    if step == "directory-return" and (snapshot["complete"] is not True or any(n.get("role") == "dialog" for n in elements)):
        return None
    for node in elements:
        name = node.get("name") or ""
        states = node.get("states", [])
        if step == "directory-return" and "focused" not in states:
            continue
        if step in ("theme-preview", "theme-selected"):
            selected = step == "theme-selected"
            if (node.get("role") != "switch" or ("checked" in states) != selected
                    or node.get("value") != ("1" if selected else "0")):
                continue
        if step in CLICK and name == CLICK[step] and "Click" in node.get("available_actions", []):
            return node
        if step == "theme-dirty" and "尚未保存" in name and "Amethyst Glass" in name:
            return node
        if step == "theme-saved" and "设置已保存" in name:
            return node
        if step == "theme-selected" and name == "当前已选：Amethyst Glass":
            return node
    return None


def settings_digests(settings):
    rest = dict(settings)
    css = rest.pop("custom_css", None) or ""
    return {"css": sha256(css.encode()).hexdigest(), "other": sha256(json.dumps(rest, sort_keys=True).encode()).hexdigest()}


def check_settings(samples):
    before = samples["before"]
    expected = sha256(PRESET.read_text(encoding="utf-8").encode()).hexdigest()
    if (not all(re.fullmatch("[0-9a-f]{64}", before[key]) for key in ("css", "other"))
            or before["css"] == expected or samples["preview"] != before):
        raise ValueError("theme preview already present or prematurely persisted")
    if samples["saved"] != {"css": expected, "other": before["other"]} or samples["reopened"] != samples["saved"]:
        raise ValueError("saved theme or unrelated SQLite settings disagree on re-entry")


def check_case(data, directory, name):
    digests = {}
    captures = set()
    for step in STEPS[name]:
        raw = (directory / (step + ".json")).read_bytes()
        digest = sha256(raw).hexdigest()
        if data["snapshots"][step] != digest:
            raise ValueError("AX snapshot digest mismatch at " + step)
        snapshot = json.loads(raw)
        capture = snapshot["snapshot_id"]
        if not isinstance(capture, str) or not capture.strip() or capture in captures:
            raise ValueError("missing or reused AX capture at " + step)
        captures.add(capture)
        if (snapshot["app"] != APP or not data["windowId"] or snapshot["window"]["id"] != data["windowId"]
                or not visible_target(snapshot, step)):
            raise ValueError("wrong window or missing AX feedback at " + step)
        digests[step] = digest
    if name == "theme-persistence":
        check_settings(data["settings"])
    return digests

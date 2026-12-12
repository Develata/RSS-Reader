"""Cross-check successful Android assertions against their recorded inputs and outcomes."""
from hashlib import sha256
import math
import re
from xml.etree import ElementTree


HINT = "再按一次返回键退出"


def keyboard(data, _directory):
    facts = data["keyboard"]
    if (facts["before"] is not True or facts["after"] is not False or facts["entries"] is not True
            or facts["typed"] != "baseline" or facts["retained"] != facts["typed"] or facts["hints"] != 0):
        raise ValueError("system Back should only dismiss the IME and preserve the query")


def copy_paste(data, directory):
    selected = data["selected"]
    if not isinstance(selected, str) or not selected.strip() or data["pasted"] != selected:
        raise ValueError("pasted text differs from the long-press selection")
    xml = (directory / "selection.xml").read_bytes()
    try:
        root = ElementTree.fromstring(xml)
    except ElementTree.ParseError as error:
        raise ValueError("invalid selection menu XML") from error
    for node in root.iter("node"):
        if not {node.get("text"), node.get("content-desc")} & {"Copy", "COPY", "复制"}:
            continue
        bounds = re.fullmatch(r"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", node.get("bounds", ""))
        if bounds:
            left, top, right, bottom = map(int, bounds.groups())
            if left < right and top < bottom:
                return {"menuSha256": sha256(xml).hexdigest()}
    raise ValueError("no Copy action with a nonempty target in the system menu")


def font_actions(data, _directory):
    glyph = data["fontHeights"]
    if (glyph["pid"] != data["identity"]["pid"] or glyph["scale"] != 2
            or not (math.isfinite(glyph["after"]) and glyph["after"] > glyph["before"] * 1.25 > 0)):
        raise ValueError("missing font enlargement in the original process")
    buttons = data["readerActions"]
    if [b["action"] for b in buttons] != ["previous-unread-entry", "mark-read", "toggle-starred", "next-unread-entry"]:
        raise ValueError("missing or reordered reading actions")
    for button, label in zip(buttons, ("上一未读", "[未已]读", "收藏", "下一未读")):
        if (not re.fullmatch(label + r"(?:\s*（[KMFJ]）)?", button["label"])
                or button["hit"] is not True or button["onScreen"] is not True
                or not all(math.isfinite(button[axis]) and button[axis] >= 44 for axis in ("width", "height"))):
            raise ValueError("reading action too small, obscured or off screen")
    star = data["star"]
    expected = ("starred", "取消收藏") if star["pressed"] == "true" else ("unstarred", "收藏文章")
    if ((star["state"], star["label"]) != expected or not re.fullmatch(r"[1-9]\d*", star["entry"]) or star["article"] != "reader:" + star["entry"]
            or {star["previous"], star["pressed"]} != {"true", "false"} or star["pressed"] != star["restored"]):
        raise ValueError("reader feedback and list star disagree on the same article")


INPUT_CHECKS = {
    "system-keyboard-back-keeps-search": keyboard,
    "long-press-copy-and-paste": copy_paste,
    "system-font-scale-and-action-hit-test": font_actions,
}


def search_tap(data):
    trace = data["searchTap"]
    events = trace["events"]
    if trace.get("captureError") or [trace["width"]] != data["viewportWidths"] or not isinstance(events, list) or not events:
        raise ValueError("incomplete Android search tap trace")
    if events[0]["type"] != "start" or events[-1]["type"] != "end":
        raise ValueError("missing search tap boundaries")
    article = events[0]["article"]
    if not re.fullmatch(r"reader:[1-9]\d*", article) or any(
        event["article"] != article or event["ready"] != "true" for event in events
    ):
        raise ValueError("article changed or was not ready during search tap")
    actions = [e for e in events if e["type"] in
               ("escape", "pointerdown", "pointerup", "pointercancel", "click", "data-reader-controls")]
    if [e["type"] for e in actions] != ["escape", "pointerdown", "pointerup", "click", "data-reader-controls"]:
        raise ValueError("expected Escape, one complete touch, one click and one toolbar transition")
    escape, down, up, click, change = actions
    if not (escape["search"] and escape["focus"] == "INPUT" and down["focus"] == "toggle-search"):
        raise ValueError("Escape did not restore focus to search before touch")
    if type(down["id"]) is not int or down["id"] != up["id"] or click["detail"] != 1 or any(
        e["trusted"] is not True or e["pointer"] != "touch" or e["paragraph"] is not True
        or e["search"] is not False or e["selected"] is not False
        for e in (down, up, click)
    ):
        raise ValueError("expected one trusted tap on the intended, unselected paragraph")
    if any(e["bars"] != "visible" for e in (escape, down, up, click)) or any(
        e["bars"] != "hidden" or e["search"] or abs(e["scroll"] - down["scroll"]) > 1
        for e in (change, events[-1])
    ):
        raise ValueError("search tap did not hide both bars in place")


def active_task(state, package):
    task = state["foregroundTask"]
    if (type(task) is not int or task <= 0 or state["foreground"] != package + "/dev.dioxus.main.MainActivity"
            or state["activities"] != [task] or state["recents"] != [task]):
        raise ValueError("expected the foreground reader task in both Android services")
    return task


def removed(state, package):
    foreground = state["foreground"]
    if (state["activities"] != [] or state["recents"] != [] or not re.fullmatch(r"[^/]+/.+", foreground)
            or foreground.startswith(package + "/")):
        raise ValueError("reader still in foreground, Activity stack or recent tasks")


def home_exit(data):
    package = data["identity"]["package"]
    if data["hintText"] != HINT or not 4500 <= data["hintLifetimeMs"] < 6500:
        raise ValueError("missing or mistimed Android exit hint")
    original = active_task(data["confirmedExit"]["before"], package)
    removed(data["confirmedExit"]["after"], package)
    before, after = data["starBeforeExit"], data["relaunch"]
    if active_task(after["task"], package) == original:
        raise ValueError("relaunch reused the original task")
    if (not re.fullmatch(r"[1-9]\d*", before["articleId"]) or before["articleId"] != after["articleId"]
            or {before["previous"], before["saved"]} != {"false", "true"} or before["saved"] != after["saved"]):
        raise ValueError("relaunch did not preserve the changed star on the same article")
    removed(data["rapidExit"], package)


def release_hint_evidence(directory):
    digests = {}
    for label, visible in [("release-before-back", False), ("release-first-back", True)]:
        image = (directory / (label + ".png")).read_bytes()
        transcript = (directory / (label + ".ocr.txt")).read_bytes()
        if not image.startswith(b"\x89PNG\r\n\x1a\n"):
            raise ValueError("missing Android system screenshot: " + label)
        lines = {"".join(line.split()) for line in transcript.decode("utf-8").splitlines()}
        if (HINT in lines) != visible:
            raise ValueError("exit hint in captured screen disagrees with the first Back: " + label)
        digests[label] = {"png": sha256(image).hexdigest(), "ocr": sha256(transcript).hexdigest()}
    if digests["release-before-back"]["png"] == digests["release-first-back"]["png"]:
        raise ValueError("first Back reused the unchanged screen")
    return digests


def release_exit(data, directory):
    package = data["identity"]["package"]
    checks = {row["name"]: row["facts"] for row in data["checks"]}
    first = checks["release-first-back-shows-exit-hint"]
    original = active_task(first, package)
    if first["visibleText"] != HINT:
        raise ValueError("wrong Release first Back text")
    # The matrix reports absent check names as missing. Cross-check the facts actually supplied.
    if "release-confirmed-exit-removes-task" in checks:
        removed(checks["release-confirmed-exit-removes-task"], package)
    if "release-relaunch-and-immediate-double-back" in checks:
        rapid = checks["release-relaunch-and-immediate-double-back"]
        if active_task(rapid["fresh"], package) == original:
            raise ValueError("Release did not relaunch in a new task")
        removed(rapid["after"], package)
    trees = {}
    for label in ("release-home", "release-resume", "release-relaunch"):
        xml = (directory / (label + ".xml")).read_bytes()
        try:
            root = ElementTree.fromstring(xml)
        except ElementTree.ParseError as error:
            raise ValueError("invalid Android window tree: " + label) from error
        labels = {node.get(key) for node in root.iter("node") if node.get("package") == package
                  for key in ("text", "content-desc")}
        if "文章" not in labels or HINT in labels:
            raise ValueError("expected reader home without a stale hint: " + label)
        trees[label] = sha256(xml).hexdigest()
    return trees

"""Cross-check successful Android assertions against their recorded inputs and outcomes."""
import math
import re
from hashlib import sha256
from xml.etree import ElementTree

HINT = "再按一次返回键退出"
EMPTY_LIBRARY = "还没有订阅，前往订阅页添加订阅并刷新。"


def keyboard(data, _directory):
    facts = data["keyboard"]
    if (facts["before"] is not True or facts["after"] is not False or facts["entries"] is not True
            or facts["typed"] != "baseline" or facts["retained"] != facts["typed"] or facts["hints"] != 0):
        raise ValueError("system Back should only dismiss the IME and preserve the query")


def copy_paste(data, directory):
    for step in ("reader", "selection"):
        samples = data["treeSamples"][step]
        if samples not in (["ready"], ["null-root", "ready"], ["null-root", "null-root", "ready"]):
            raise ValueError(f"invalid fresh tree samples for {step}")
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


def asset_paths(data, _directory):
    facts = data["assetPaths"]
    if (facts["status"] != "passed" or facts["pid"] != data["identity"]["pid"]
            or not re.fullmatch("[0-9a-fA-F]+", facts["activity"])
            or facts["overlay"] != "com.android.theme.font.notoserifsource"):
        raise ValueError("missing original Activity or system font overlay")
    sequences = facts["sequences"]
    if (not isinstance(sequences, list) or len(sequences) != 3
            or any(type(value) is not int for value in sequences)
            or len(set(sequences)) != 3):
        raise ValueError("expected distinct asset sequences before, during and after the overlay")
    value = facts["initialValue"]
    edits = facts["edits"]
    if not re.fullmatch("[1-9][0-9]{0,5}", value) or not isinstance(edits, list) or len(edits) != 2:
        raise ValueError("missing settings draft or overlay transitions")
    for enabled, edit in zip((True, False), edits):
        if (edit["enabled"] is not enabled or edit["retained"] != value
                or edit["updated"] != str(int(value) + 1)):
            raise ValueError("draft did not survive the overlay or could not be edited again")
        value = edit["updated"]
    return facts


INPUT_CHECKS = {
    "system-keyboard-back-keeps-search": keyboard,
    "long-press-copy-and-paste": copy_paste,
    "system-font-scale-and-action-hit-test": font_actions,
    "system-asset-paths-keep-settings-draft": asset_paths,
}


def theme_click(attempt):
    click = attempt["clickObservedMs"]
    if (attempt["trusted"] is not True or type(click) is not int or click < 0
            or "failedMs" in attempt or attempt["eventStatus"] != [200]):
        raise ValueError(f"{attempt['label']}: expected one acknowledged theme click")
    return click


def picker_launches(data):
    labels = ["cancel", "valid", "invalid-utf8", "oversize", "invalid-css", "read-failure",
              "boundary", "delayed-edit", "delayed-duplicate", "delayed-leave", "retry-after-disposal"]
    attempts = data["pickerLaunches"]
    if [item["label"] for item in attempts] != labels:
        raise ValueError("expected one ordered DocumentsUI launch per import")
    for attempt in attempts:
        click, picker = theme_click(attempt), attempt["pickerObservedMs"]
        if attempt["pickerResumed"] is not True or type(picker) is not int or picker < click:
            raise ValueError(f"{attempt['label']}: expected one trusted import event and DocumentsUI")
    homes = data["homeNavigations"]
    if [item["label"] for item in homes] != ["leave-pending-import", "leave-saved-settings"]:
        raise ValueError("expected both settings departures in order")
    for home in homes:
        click, arrived = theme_click(home), home["entriesObservedMs"]
        hit = home["hit"]
        if (home["focused"] is not True or type(arrived) is not int or arrived < click
                or not isinstance(hit, list) or len(hit) != 2
                or not all(type(axis) in (int, float) and axis >= 0 for axis in hit)):
            raise ValueError(f"{home['label']}: missing focused tap or entries arrival")
    preview = data["previewClick"]
    theme_click(preview)
    if preview["label"] != "preview-before-repeat" or "pickerResumed" in preview:
        raise ValueError("expected the CSS preview before the duplicate import")
    repeat = data["duplicateImport"]
    theme_click(repeat)
    if (repeat["label"] != "repeat-while-reading" or repeat["busy"] is not True
            or repeat["pendingPreview"] != "19" or repeat["importedPreview"] != "37"
            or repeat["draftMatchesFirst"] is not True or "pickerResumed" in repeat):
        raise ValueError("expected a rejected duplicate tap and the first file's unsaved preview")


def reader_frames(data, directory):
    width, = data["viewportWidths"]
    frames = []
    for bars in ("visible", "hidden"):
        name = f"{width}-bars-{bars}"
        frame = data["screens"][name]
        raw = (directory / (name + ".png")).read_bytes()
        if (not raw.startswith(b"\x89PNG\r\n\x1a\n") or not raw.endswith(bytes.fromhex("0000000049454e44ae426082"))
                or sha256(raw).hexdigest() != frame["sha256"] or frame["bars"] != bars
                or frame["width"] != width or frame["visible"] is not True
                or not re.fullmatch(r"reader:\d+", frame["article"]) or not frame["navigation"] > 0):
            raise ValueError(f"invalid reader screenshot: {name}")
        frames.append(frame)
    shown, hidden = frames
    if (shown["sha256"] == hidden["sha256"] or shown["navigation"] != hidden["navigation"]
            or shown["article"] != hidden["article"]):
        raise ValueError("expected two distinct toolbar states in the same document and article")


def touch_point(event):
    x, y = event["x"], event["y"]
    if any(type(v) not in (int, float) or not math.isfinite(v) for v in (x, y)):
        raise ValueError("missing or invalid Android touch coordinates")
    return x, y


def search_tap_pair(data):
    empty = data["searchTap"]
    nonempty = empty["nonempty"]
    for trace, filled in [(nonempty, True), (empty, False)]:
        search_tap({"searchTap": trace, "viewportWidths": data["viewportWidths"]})
        escape = next(event for event in trace["events"] if event["type"] == "escape")
        length = escape.get("queryLength")
        if type(length) is not int or length < 0 or (length > 0) != filled:
            raise ValueError("expected a nonempty and an empty query at Escape")
    if nonempty["events"][0]["article"] != empty["events"][0]["article"]:
        raise ValueError("search comparisons must use the same article")


def search_tap(data):
    failure = search_tap_feedback(data)
    if failure:
        raise ValueError(failure)


def search_tap_feedback(data):
    """Reject invalid input. For a valid tap, return any toolbar failure separately."""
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
    if [e["type"] for e in actions[:4]] != ["escape", "pointerdown", "pointerup", "click"]:
        raise ValueError("expected Escape, one complete touch and one click")
    escape, down, up, click = actions[:4]
    if not (escape["search"] and escape["focus"] == "INPUT" and down["focus"] == "toggle-search"):
        raise ValueError("Escape did not restore focus to search before touch")
    for event in events[events.index(escape):]:
        y = event.get("scroll")
        if type(y) not in (int, float) or not math.isfinite(y) or abs(y - escape["scroll"]) > 1:
            raise ValueError("search dismissal moved the reading position")
    if down["primary"] is not True or down["button"] != 0:
        raise ValueError("expected a primary touch")
    if any(e.get("overlays") != [] or e.get("modified") is not False for e in (down, up, click)):
        raise ValueError("expected unobstructed, unmodified Android touch boundaries")
    if click["detail"] != 1 or any(
        type(e["id"]) is not int or e["id"] != down["id"] or e["hitParagraph"] is not True
        or e["trusted"] is not True or e["pointer"] != "touch" or e["paragraph"] is not True
        or e["search"] is not False or e["selected"] is not False
        for e in (down, up, click)
    ):
        raise ValueError("expected one trusted tap on the intended, unselected paragraph")
    origin = touch_point(down)
    touch_point(up)
    touch_point(click)
    # Match reading_controls.js. Listener delivery (now) can lag the event by
    # hundreds of milliseconds and pointerup is not the end of this check.
    start, lifted, end = down.get("time"), up.get("time"), click.get("time")
    if any(type(t) not in (int, float) or not math.isfinite(t) or t < 0 for t in (start, lifted, end)):
        raise ValueError("missing or invalid Android tap event timestamps")
    if not start <= lifted <= end:
        raise ValueError("Android tap event timestamps out of order")
    if not 0 <= end - start <= 450:
        raise ValueError(f"pointerdown to click outside the 0–450 ms tap interval: {end - start:.3f} ms")
    changes = actions[4:]
    if any(e["type"] != "data-reader-controls" for e in changes):
        raise ValueError("expected only one Android tap")
    if any(e["bars"] != "visible" for e in (escape, down, up, click)):
        raise ValueError("expected the bars to remain visible through the click")
    # Without a transition, keep checking for cancellation through the end.
    stop = events.index(changes[0]) if changes else len(events)
    during_touch = True
    for event in events[events.index(down) + 1:stop]:
        if event["type"] == "focusin" and event.get("focus") == "toggle-search":
            raise ValueError("search button regained focus during tap or pending toolbar change")
        if event is click:
            during_touch = False
        if event["type"] == "contextmenu" or (event["type"] == "selectionchange" and event["selected"]):
            raise ValueError("context menu or selection cancelled the tap")
        if during_touch and event["type"] == "touchmove" and event.get("touches") != 1:
            raise ValueError("multi-touch is not a tap")
        if (during_touch and event["type"] == "pointermove" and event["id"] == down["id"]
                and math.dist(origin, touch_point(event)) > 8):
            raise ValueError("pointer moved outside the tap radius")
    if len(changes) != 1:
        return "expected one toolbar transition after the click"
    if any(
        e["bars"] != "hidden" or e["search"] or abs(e["scroll"] - down["scroll"]) > 1
        for e in (changes[0], events[-1])
    ):
        return "search tap did not hide both bars in place"


def active_task(state, package):
    task = state["foregroundTask"]
    if (type(task) is not int or task <= 0 or state["foreground"] != package + "/dev.dioxus.main.MainActivity"
            or state["activities"] != [task] or state["recents"] != [task]):
        raise ValueError("expected the foreground reader task in both Android services")
    return task


def removed(state, data, task, *, relaunched=False):
    package = data["identity"]["package"]
    foreground = state["foreground"]
    if (state["activities"] != [] or state["recents"] != [] or not re.fullmatch(r"[^/]+/.+", foreground)
            or foreground.startswith(package + "/")):
        raise ValueError("reader still in foreground, Activity stack or recent tasks")

    # A WebView child or a previous exit of this package cannot vouch for the main process.
    record = state["processExit"]
    pid = record["pid"]
    expected = data["launcher"]["pid"] if relaunched else data["identity"]["pid"]
    if (type(pid) is not int or pid <= 0 or str(pid) != str(expected)
            or (relaunched and str(pid) == str(data["identity"]["pid"]))):
        raise ValueError("wrong Android process for this exit")
    pkg = re.escape(package)
    events = record["events"]
    if not isinstance(events, list) or not events:
        raise ValueError("missing Android process history")
    if any(event.startswith(("am_crash:", "am_anr:")) for event in events):
        raise ValueError(f"Android reported a crash or ANR during exit of PID {pid}")
    if len(events) != 3:
        raise ValueError("missing or unexpected Android exit events")
    start, finish, death = events
    match = re.fullmatch(rf"am_proc_start: \[0,{pid},(\d+),{pkg},.*\]", start)
    if (not match or not re.fullmatch(
            rf"wm_finish_activity: \[0,\d+,{task},{pkg}/dev\.dioxus\.main\.MainActivity,finish-activity\]", finish)
            or not re.fullmatch(rf"am_proc_died: \[0,{pid},{pkg},.*\]", death)):
        raise ValueError("Android exit events do not match the process and task")
    info = record["exitInfo"]
    if (len(re.findall(r"\bpid=", info)) != 1 or not re.search(rf"\bpid={pid} realUid={match[1]}\b", info)
            or not re.search(rf"\bprocess={pkg} reason=1 \(EXIT_SELF\).*? status=0\b", info)):
        raise ValueError(f"missing or abnormal ApplicationExitInfo for PID {pid}")
    if record["crash"] != "" or "nativeFault" in record or "nativeFaultError" in record:
        raise ValueError(f"Android crash evidence for PID {pid} (including FORTIFY)")
    return {"pid": pid, "task": task, "exitInfoSha256": sha256(info.encode()).hexdigest()}


def home_exit(data, name):
    package = data["identity"]["package"]
    original = active_task(data["initialTask"], package)
    if name == "home-hint-expires-and-rearms":
        if data["hintText"] != HINT or not 4500 <= data["hintLifetimeMs"] < 6500:
            raise ValueError("missing or mistimed Android exit hint")
    elif name == "home-resume-cancels-exit-and-old-timeout":
        resumes = data["resumes"]
        if not isinstance(resumes, list) or len(resumes) != 2:
            raise ValueError("expected both returns from Home")
        for resume in resumes:
            if (active_task(resume["task"], package) != original
                    or type(resume["hintCount"]) is not int or resume["hintCount"] != 0):
                raise ValueError("resume changed tasks or kept a stale exit hint")
    elif name == "home-confirmed-back-removes-activity-and-recents":
        if active_task(data["confirmedExit"]["before"], package) != original:
            raise ValueError("confirmation started in a different task")
        return removed(data["confirmedExit"]["after"], data, original)
    elif name == "launcher-opens-new-task-with-saved-article":
        before, after = data["starBeforeExit"], data["relaunch"]
        if active_task(after["task"], package) == original:
            raise ValueError("relaunch reused the original task")
        if (not re.fullmatch(r"[1-9]\d*", before["articleId"]) or before["articleId"] != after["articleId"]
                or {before["previous"], before["saved"]} != {"false", "true"} or before["saved"] != after["saved"]):
            raise ValueError("relaunch did not preserve the changed star on the same article")
    elif name == "home-two-immediate-system-backs-remove-new-task":
        fresh = active_task(data["rapidStart"], package)
        if fresh == original or fresh != active_task(data["relaunch"]["task"], package):
            raise ValueError("rapid Back did not start in the relaunched task")
        return removed(data["rapidExit"], data, fresh, relaunched=True)
    else:
        raise ValueError("unknown Android home check: " + name)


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


def fresh_home_evidence(data, directory):
    """Keep the pre-Back screen observation separate from the exit prompt check."""
    visit = data["launches"]["release-home"]
    install = data["install"]
    if (type(install["user"]) is not int or install["user"] != 0 or install["previous"] != []
            or visit["launch"]["launchState"] != "COLD" or any(
                install[phase][field] is not expected
                for phase, expected in (("before", True), ("after", False))
                for field in ("stopped", "notLaunched"))):
        raise ValueError("unverified first launch after clean installation")
    frame = visit["earlyFrame"]
    end = 0
    for item in [frame, *visit["samples"]]:
        begin, finish = item["beginMs"], item["elapsedMs"]
        if type(begin) is not int or type(finish) is not int or not end <= begin <= finish:
            raise ValueError("overlapping Android screen and tree captures")
        end = finish
    early = None
    if "error" not in frame:
        if frame["file"] != "release-home-early.png":
            raise ValueError("wrong Android pre-tree frame")
        png = (directory / frame["file"]).read_bytes()
        if not png.startswith(b"\x89PNG\r\n\x1a\n"):
            raise ValueError("invalid Android pre-tree frame")
        early = sha256(png).hexdigest()
    # A single heading in the tree can coexist with duplicated pixels in
    # screencap. Preserve repeated OCR lines, including identical ones.
    text = (directory / "release-before-back.ocr.txt").read_text(encoding="utf-8")
    lines = ["".join(line.split()) for line in text.splitlines()]
    titles = sum("文章" in line and "篇文章" not in line for line in lines)
    screen = "unconfirmed"
    if titles > 1:
        screen = "repeated-title"
    elif titles == 1 and EMPTY_LIBRARY in "".join(lines):
        screen = "empty-library"
    return {"earlySha256": early, "screen": screen}


def release_home_tree(data, directory, label):
    # Only the final sample is eligible. An old, valid XML file cannot vouch
    # for a failed launch, a replacement process or an empty WebView shell.
    visit = data["launches"][label]
    pid = data["launcher" if label == "release-relaunch" else "identity"]["pid"]
    if "failure" in visit or visit["launch"]["pid"] != str(pid):
        raise ValueError("failed or mismatched Android launch: " + label)
    samples = visit["samples"]
    if not isinstance(samples, list) or not samples:
        raise ValueError("missing Android launch samples: " + label)
    elapsed = 0
    for sample in samples:
        if type(sample["elapsedMs"]) is not int or sample["elapsedMs"] < elapsed:
            raise ValueError("out-of-order Android launch samples: " + label)
        elapsed = sample["elapsedMs"]
    last = samples[-1]
    if last["home"] is not True or last["hint"] is not False or "unavailable" in last:
        raise ValueError("Android launch did not reach a ready home: " + label)
    xml = (directory / (label + ".xml")).read_bytes()
    try:
        root = ElementTree.fromstring(xml)
    except ElementTree.ParseError as error:
        raise ValueError("invalid Android window tree: " + label) from error
    nodes = [n for n in root.iter("node") if n.get("package") == data["identity"]["package"]]
    if type(last["nodes"]) is not int or last["nodes"] != len(nodes):
        raise ValueError("home tree and final sample disagree: " + label)

    def visible(bounds):
        match = re.fullmatch(r"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", bounds)
        if not match:
            return False
        left, top, right, bottom = map(int, match.groups())
        return left < right and top < bottom

    main = next((n.get("bounds") for n in nodes if n.get("resource-id") == "main"), None)
    if (main != last.get("mainBounds") or last.get("collapsed")
            or (main is not None and not visible(main))):
        raise ValueError("collapsed or inconsistent Android main area: " + label)
    ready = empty = preparing = False
    for node in nodes:
        labels = (node.get("text"), node.get("content-desc"))
        if HINT in labels:
            raise ValueError("stale Android exit hint: " + label)
        if "文章" in labels:
            ready |= visible(node.get("bounds", ""))
        if EMPTY_LIBRARY in labels:
            empty |= visible(node.get("bounds", ""))
        if "正在准备你的阅读入口…" in labels:
            preparing |= visible(node.get("bounds", ""))
    if label == "release-home" and "install" in data and (not empty or preparing):
        raise ValueError("empty library not ready after installation")
    if not ready:
        raise ValueError("missing Android home title with nonempty bounds: " + label)
    return sha256(xml).hexdigest()


def release_exit(data, directory, row):
    package = data["identity"]["package"]
    original = active_task(data["initialTask"], package)
    name, facts = row["name"], row["facts"]
    evidence = {}
    if name == "release-first-back-shows-exit-hint":
        if active_task(facts, package) != original or facts["visibleText"] != HINT:
            raise ValueError("wrong Release first Back task or text")
        evidence["hintEvidence"] = release_hint_evidence(directory)
        if "install" in data or "earlyFrame" in data["launches"]["release-home"]:
            evidence["firstInstall"] = fresh_home_evidence(data, directory)
        windows = ("release-home",)
    elif name == "release-confirmed-exit-removes-task":
        if active_task(data["resumedTask"], package) != original:
            raise ValueError("Release confirmation resumed a different task")
        evidence.update(removed(facts, data, original))
        windows = ("release-resume", "release-relaunch")
    elif name == "release-relaunch-and-immediate-double-back":
        fresh = active_task(facts["fresh"], package)
        if fresh == original:
            raise ValueError("Release did not relaunch in a new task")
        evidence.update(removed(facts["after"], data, fresh, relaunched=True))
        windows = ("release-relaunch",)
    else:
        raise ValueError("unknown Release check: " + name)
    evidence["homeTrees"] = {label: release_home_tree(data, directory, label) for label in windows}
    return evidence

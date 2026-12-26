"""Explain one Android B08 trace. Timing evidence is separate from the matrix verdict."""
import argparse
import json
import math
import re
from itertools import pairwise
from pathlib import Path

from android_ui_evidence import search_tap_feedback

# reading_controls.js starts this timer when it handles click, not at event.timeStamp.
TAP_DELAY_MS = 280


def hide_interval(lines, package, pid, start, down):
    """Pair the app's own ImeTracker request and completion, including late replies."""
    pattern = re.compile(
        rf"^\s*(\d+)\.(\d+)\s+{re.escape(str(pid))}\s+\d+\s+I\s+ImeTracker:\s+"
        rf"{re.escape(package)}:([0-9a-fA-F]+):\s+(\w+)\b"
    )
    requests = {}
    transitions = []
    for line in lines:
        match = pattern.match(line)
        if not match:
            continue
        seconds, fraction, token, action = match.groups()
        at = int(seconds) * 1000 + int(fraction.ljust(3, "0")[:3])
        if at < start:
            continue
        if action in ("onRequestShow", "onRequestHide"):
            # On the tested WebViews the animation state change logs its own
            # token just before onHidden. It cannot start the original hide.
            if action == "onRequestHide" and " reason HIDE_SOFT_INPUT_ON_ANIMATION_STATE_CHANGED " in line + " ":
                continue
            transitions.append(at)
            if action != "onRequestHide" or at > down:
                continue
            # A second request on the same token is ambiguous, even if only one completed.
            if token in requests:
                return None
            requests[token] = [at]
        elif token in requests and action in ("onHidden", "onCancelled", "onFailed", "onTimeout"):
            requests[token].append(at if action == "onHidden" else None)
    if len(requests) != 1:
        return None
    times = next(iter(requests.values()))
    if len(times) != 2 or times[1] is None or times[1] <= times[0]:
        return None
    # A second transition can interrupt the hide after down but before onHidden.
    if sum(times[0] <= at <= times[1] for at in transitions) != 1:
        return None
    return times


def query_at_escape(event):
    """Only the focused editor samples its length, before the browser's default action."""
    length = event.get("queryLength")
    time = event.get("time")
    if (event.get("target") != "INPUT" or event.get("composing") is not False
            or event.get("modified") is not False or event.get("repeat") is not False
            or type(length) is not int or length < 0 or type(time) not in (float, int)
            or not 0 <= time <= event["now"]):
        return "unknown"
    return "nonempty" if length else "empty"


def focus_first(before, pressed):
    """Bound one continuous focus return by the observed removal and native press time."""
    focus = [i for i, e in enumerate(before) if e["type"] == "focusin"]
    removal = [i for i, e in enumerate(before) if e["type"] == "search-removed"]
    if len(focus) != 1 or len(removal) != 1:
        return False
    start, end = focus[0], removal[0]
    button = before[start]
    if not (button.get("trusted") is True and button.get("target") == "toggle-search"
            and button.get("expanded") == "true" and button.get("search") is True
            and button.get("overlays") == ["app-nav-search"]
            and button["now"] < before[end]["now"] < pressed):
        return False
    return (all(e.get("focus") == "toggle-search" and e["type"] != "focusout" for e in before[start:])
            and all(e.get("search") is False and e.get("overlays") == [] for e in before[end:]))


def contracted(event):
    offset, visible, height = (event.get(k) for k in ("offset", "viewportHeight", "height"))
    if not all(type(n) in (float, int) and math.isfinite(n) for n in (offset, visible, height)):
        return None
    if offset < 0 or min(visible, height) <= 0:
        return None
    return offset > 0 or visible < height - 1


def search_timing(trace, package, pid, ime_log):
    """Never equate listener order with event time or viewport height with IME status."""
    result = {"tap": "not sent", "strictDown": False, "ime": "unknown",
              "queryAtEscape": "unknown", "strictNonempty": False, "focusFirstTap": False,
              "strictFocusFirstInput": False, "strictFocusFirst": False}
    events = trace.get("events") or []
    escapes = [e for e in events if e["type"] == "escape"]
    key = escapes[0] if len(escapes) == 1 else None
    search_key = (key is not None and key.get("trusted") is True
                  and key.get("focus") == "INPUT" and key.get("search") is True)
    if search_key:
        result["composingAtEscape"] = key.get("composing")
        if events[-1]["type"] == "end":
            result["searchAtEnd"] = events[-1].get("search")
    if trace.get("bodySent") is False:
        return result
    if not events:
        result["tap"] = "missing events"
        return result
    valid_input = False
    try:
        verdict = search_tap_feedback({"searchTap": trace, "viewportWidths": [trace["width"]]}) or "PASS"
        valid_input = True
    except ValueError as error:
        verdict = str(error)
    result["tap"] = verdict
    presses = [i for i, e in enumerate(events) if e["type"] == "pointerdown"]
    if len(presses) != 1:
        return result
    index = presses[0]
    down = events[index]
    before = events[:index]
    boundaries = [e for e in events if e["type"] in ("pointerdown", "pointerup", "click")]
    result["offsets"] = [e.get("offset") for e in boundaries]
    result["hits"] = [e.get("paragraph") is True and e.get("hitParagraph") is True for e in boundaries]
    result["closedAtDelivery"] = down.get("search") is False and down.get("focus") == "toggle-search"
    if (not search_key or key not in before or trace.get("captureError")
            or key.get("composing") or key.get("modified") or key.get("repeat")):
        return result
    # A late or incomplete observer must not turn a delivery snapshot into
    # evidence about the moment the input occurred.
    if (any(type(e.get("wallMs")) is not int or type(e.get("now")) not in (int, float)
            or not math.isfinite(e["now"]) for e in events)
            or type(down.get("time")) not in (int, float) or not math.isfinite(down["time"])):
        return result
    result["queryAtEscape"] = query_at_escape(key)
    before = before[before.index(key) + 1:]
    removed = [e for e in before if e["type"] == "search-removed" and e["search"] is False]
    focused = [e for e in before if e["type"] == "focusin" and e["focus"] == "toggle-search"]
    pressed = down["time"]
    if len(removed) == 1 and focused:
        result["searchAtFocus"] = focused[-1].get("search")
        result["expandedAtFocus"] = focused[-1].get("expanded")
        result["focusToRemovalMs"] = round(removed[0]["now"] - focused[-1]["now"], 3)
        result["removalToDownMs"] = round(pressed - removed[0]["now"], 3)
        result["focusToDownMs"] = round(pressed - focused[-1]["now"], 3)
    # The visual viewport can recover before the system's onHidden.
    result["contracted"] = contracted(down)
    # Date.now() records delivery, not the native event. Reject clock jumps
    # and millisecond ties instead of claiming coverage at a boundary.
    origins = [e["wallMs"] - e["now"] for e in events]
    lag = down["now"] - pressed
    if lag < 0 or max(origins) - min(origins) > 2 or any(
        b["now"] < a["now"] for a, b in pairwise(events)
    ):
        return result
    delivered = down["wallMs"]
    result["deliveryLagMs"] = round(lag, 3)
    if len(removed) == 1:
        removal = removed[0]
        result["contractedAtRemoval"] = contracted(removal)
        if result["contractedAtRemoval"]:
            # This is the first *observation*, possibly down itself, never an inferred frame time.
            for event in events[events.index(removal) + 1:index + 1]:
                if contracted(event) is False:
                    result["firstRestored"] = {"event": event["type"],
                                               "afterRemovalMs": round(event["now"] - removal["now"], 3)}
                    break
    # The order and the hit remain observable even if ImeTracker is missing.
    if valid_input:
        changes = [e["bars"] for e in events if e["type"] == "data-reader-controls"]
        observed = round(events[-1]["now"] - boundaries[-1]["now"], 3)
        result["toolbar"] = {"changes": changes, "end": events[-1]["bars"], "observedAfterClickMs": observed}
        if not changes:
            result["toolbar"]["endedBeforeTapDelay"] = observed < TAP_DELAY_MS
    focus_first_input = valid_input and result["queryAtEscape"] == "nonempty" and focus_first(before, pressed)
    result["focusFirstTap"] = focus_first_input and verdict == "PASS"
    interval = hide_interval(ime_log, package, pid, events[0]["wallMs"], delivered)
    if not interval or interval[0] < key["wallMs"]:
        return result
    request, hidden = interval
    result["requestToDeliveryMs"] = delivered - request
    result["deliveryToHiddenMs"] = hidden - delivered
    # Bracket both the estimated event and callback with a 1 ms rounding margin.
    earliest = pressed + min(origins) - 1
    if hidden < earliest:
        result["ime"] = "hidden"
    elif request < earliest and delivered + 1 < hidden:
        result["ime"] = "hiding"
    result["strictDown"] = (
        result["ime"] == "hiding" and result.get("contracted") is True
        and result["closedAtDelivery"] and result["hits"][0]
        and result.get("removalToDownMs", 0) > 0 and result.get("focusToDownMs", 0) > 0
        and trace.get("imeBefore") is not False
        and down["trusted"] is True and down["pointer"] == "touch" and down["primary"] is True
        and down["button"] == 0 and down.get("overlays") == [] and down.get("modified") is False
        and down["selected"] is False and down["ready"] == "true" and down["article"] == events[0]["article"]
    )
    result["strictNonempty"] = (
        result["strictDown"] and result["queryAtEscape"] == "nonempty" and verdict == "PASS"
    )
    result["strictFocusFirstInput"] = result["strictDown"] and focus_first_input
    result["strictFocusFirst"] = result["focusFirstTap"] and result["strictNonempty"]
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    parser.add_argument("--ime-log", type=Path)
    parser.add_argument("--nonempty", action="store_true", help="select searchTap.nonempty in a paired receipt")
    args = parser.parse_args(argv)
    report = json.loads(args.receipt.read_bytes())
    identity = report.get("identity", report)
    trace = report.get("searchTap", report)
    if args.nonempty:
        if not isinstance(report.get("searchTap", {}).get("nonempty"), dict):
            raise ValueError("paired receipt is missing searchTap.nonempty")
        trace = trace["nonempty"]
    lines = args.ime_log.read_text(encoding="utf-8").splitlines() if args.ime_log else report.get("imeLog", [])
    timing = search_timing(trace, identity.get("package") or identity["pkg"], identity["pid"], lines)
    print(json.dumps(timing, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()

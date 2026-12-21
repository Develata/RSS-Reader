"""Real WebKitGTK / AT-SPI keyboard and portal checks on a private X11 display and D-Bus."""

import argparse
import json
import os
import shutil
import sqlite3
import subprocess
import time
from pathlib import Path

import pyatspi as ax
from gi.repository import GLib
from host import checkout, run, seed_library, sha


def wait(fn, label, timeout=20):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        try:
            result = fn()
            if result:
                return result
        except (LookupError, RuntimeError, NotImplementedError, GLib.Error):
            pass
        time.sleep(0.15)
    raise TimeoutError(label)


def walk(node):
    yield node
    for child in node:
        if child is not None:
            yield from walk(child)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--fixture-bin", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    root = args.output.resolve()
    root.mkdir(parents=True, exist_ok=False)
    work = root / "process"
    work.mkdir()
    exe = work / "rssr-app"
    shutil.copy2(args.binary, exe)
    library = work / "RSS-Reader"
    seed_library(args.fixture_bin, library, work / "feeds")

    def stored():
        with sqlite3.connect(f"file:{library / 'library.sqlite3'}?mode=ro", uri=True) as db:
            return json.loads(
                db.execute("SELECT value FROM app_settings WHERE key='user_settings'").fetchone()[0]
            )

    original = stored()
    output = root / "linux"
    output.mkdir()
    report = {
        "suite": "linux_webkitgtk",
        "commit": checkout(),
        "binarySha256": sha(exe),
        "host": f"Linux {os.uname().machine} / WebKitGTK",
        "status": "failed",
        "cases": [],
    }

    def keys(*args):
        run("xdotool", "key", "--clearmodifiers", *args)

    # xdg-open hands the fixture URL to our per-user HTTP handler; no external site is contacted.
    handler = work / "original-link"
    handler.write_text('#!/bin/sh\nprintf "%s\\n" "$1" > "$RSSR_OPENED_URI"\n')
    handler.chmod(0o755)
    data = work / "xdg-data"
    apps = data / "applications"
    apps.mkdir(parents=True)
    (apps / "rssr-original.desktop").write_text(
        "[Desktop Entry]\nType=Application\nName=RSSR URL receipt\nExec="
        + str(handler)
        + " %u\nMimeType=x-scheme-handler/http;x-scheme-handler/https;\n"
    )
    config = work / "xdg-config"
    config.mkdir()
    (config / "mimeapps.list").write_text(
        "[Default Applications]\nx-scheme-handler/http=rssr-original.desktop\nx-scheme-handler/https=rssr-original.desktop\n"
    )
    link = work / "opened-uri.txt"
    env = {
        **os.environ,
        "XDG_DATA_HOME": str(data),
        "XDG_CONFIG_HOME": str(config),
        "RSSR_OPENED_URI": str(link),
        "BROWSER": str(handler),
        "GTK_A11Y": "1",
    }
    log = (work / "app.log").open("w")
    proc = subprocess.Popen([exe], cwd=work, env=env, stdout=log, stderr=subprocess.STDOUT)
    desktop = ax.Registry.getDesktop(0)

    def process_tree():
        return next((a for a in desktop if a and a.get_process_id() == proc.pid), None)

    def find(predicate, label):
        def query():
            app = process_tree()
            return next((n for n in walk(app) if predicate(n)), None) if app else None

        return wait(query, label)

    def named(text):
        return find(lambda n: n.name == text, text)

    def focus_with_tab(node):
        # WebKitGTK does not support AT-SPI grabFocus on every HTML control.
        for _ in range(340):
            if node.getState().contains(ax.STATE_FOCUSED):
                return
            keys("Tab")
            time.sleep(0.035)
        raise RuntimeError("Tab could not reach " + node.name)

    def activate(node, keyboard=False):
        if keyboard:
            focus_with_tab(node)
            keys("Return")
        else:
            action = node.queryAction()
            if not action.doAction(0):
                raise RuntimeError("could not activate " + node.name)

    def content(node):
        try:
            return node.queryText().getText(0, -1)
        except (NotImplementedError, RuntimeError):
            return ""

    def seen(text):
        return find(lambda n: text in (n.name or "") or text in content(n), text)

    def case(name, fn):
        try:
            fn()
            report["cases"].append({"name": name, "status": "passed"})
        except Exception as error:
            report["cases"].append({"name": name, "status": "failed", "error": str(error)})
            raise

    try:
        win = wait(
            lambda: subprocess.run(
                ["xdotool", "search", "--onlyvisible", "--pid", str(proc.pid), "--name", "RSS-Reader"],
                capture_output=True,
                check=False,
                text=True,
            ).stdout.strip(),
            "RSS Reader X11 window",
        ).splitlines()[0]
        run("xdotool", "windowsize", win, "720", "800")
        run("xdotool", "windowactivate", "--sync", win)
        find(lambda n: "Reading baseline" in (n.name or ""), "seeded workspace loaded")

        def navigation():
            activate(named("打开目录"), True)
            find(lambda n: n.name == "文章目录" and n.getRoleName() == "dialog", "AT-SPI directory dialog")
            keys("Tab", "Escape")
            find(
                lambda n: n.name == "打开目录" and n.getState().contains(ax.STATE_FOCUSED),
                "directory trigger regains focus",
            )
            source = find(lambda n: (n.name or "").startswith("筛选来源："), "source filter")
            activate(source, True)
            find(lambda n: n.getRoleName() == "dialog" and "来源" in n.name, "source filter dialog")
            keys("Escape")
            find(
                lambda n: (n.name or "").startswith("筛选来源：") and n.getState().contains(ax.STATE_FOCUSED),
                "source trigger regains focus",
            )
            article = find(
                lambda n: (
                    n.getRoleName() in ("link", "button", "push button")
                    and "Reading baseline" in (n.name or "")
                ),
                "seeded article",
            )
            title = article.name
            focus_with_tab(article)

            def row_y():
                return article.queryComponent().getExtents(ax.DESKTOP_COORDS).y

            initial_y = row_y()
            keys("Page_Down")
            wait(lambda: row_y() < initial_y - 60, "Page Down scrolls the article list")
            keys("Page_Up")
            wait(lambda: 0 <= row_y() < 800, "return the same article to the visible window")
            activate(article, True)
            seen(title)
            original_link = named("打开原文")
            activate(original_link, True)
            expected_id = int(title.split("文章 ")[1].split()[0])
            wait(
                lambda: (
                    link.exists() and link.read_text().strip() == f"http://127.0.0.1:9299/entry/{expected_id}"
                ),
                "OS received the selected article URL",
            )
            keys("Page_Down")
            activate(named("返回"), True)
            # The same title is still present in the outgoing reader until routing completes.
            find(
                lambda n: n.name == title and n.getRoleName() in ("link", "button", "push button"),
                "selected article in the returned list",
            )
            find(lambda n: (n.name or "").startswith("筛选来源："), "returned list controls")

        case("keyboard-overlays-reader-and-original", navigation)

        def files():
            activate(named("设置"))
            activate(
                find(lambda n: "高级" in (n.name or "") and "自定义 CSS" in n.name, "advanced CSS"), True
            )
            field = find(
                lambda n: n.name == "自定义 CSS" and n.getRoleName() in ("text", "entry"), "CSS editor"
            )
            before_draft = "/* unsaved GTK draft */"
            focus_with_tab(field)
            keys("ctrl+a")
            run("xdotool", "type", "--clearmodifiers", before_draft)
            wait(lambda: content(field) == before_draft, "typed CSS draft")
            trigger = named("导入主题文件")
            css = ":root { --rssr-linux-picker: 17; }"
            file = work / "Linux theme.css"
            file.write_text(css)

            def chooser():
                activate(trigger, True)

                def visible():
                    return next(
                        (
                            n
                            for a in desktop
                            if a and a.get_process_id() != proc.pid
                            for n in a
                            if n
                            and n.getRoleName() in ("file chooser", "dialog")
                            and n.getState().contains(ax.STATE_SHOWING)
                        ),
                        None,
                    )

                dialog = wait(visible, "GTK file chooser from desktop portal")
                dialog_win = wait(
                    lambda: subprocess.run(
                        [
                            "xdotool",
                            "search",
                            "--onlyvisible",
                            "--pid",
                            str(dialog.get_process_id()),
                            "--name",
                            dialog.name,
                        ],
                        capture_output=True,
                        check=False,
                        text=True,
                    ).stdout.strip(),
                    "portal X11 dialog",
                ).splitlines()[-1]
                run("xdotool", "windowactivate", "--sync", dialog_win)
                report.setdefault("dialogs", []).append({"name": dialog.name, "role": dialog.getRoleName()})
                return dialog

            chooser()
            keys("Escape")
            seen("已取消载入 CSS 文件")
            assert content(field) == before_draft
            assert stored() == original
            dialog = chooser()
            keys("ctrl+l")
            entry = wait(
                lambda: next(
                    (
                        n
                        for n in walk(dialog)
                        if n.getRoleName() in ("text", "entry") and n.getState().contains(ax.STATE_FOCUSED)
                    ),
                    None,
                ),
                "focused GTK location entry",
            )
            run("xdotool", "type", "--clearmodifiers", str(file))
            wait(lambda: content(entry) == str(file), "GTK location contains the complete fixture path")
            # Let GTK finish resolving its location entry before invoking the actual Open button.
            opener = wait(
                lambda: next(
                    (
                        n
                        for n in walk(dialog)
                        if n.name in ("Open", "打开", "_Open", "Select", "_Select", "选择")
                        and n.getRoleName() in ("button", "push button")
                        and n.getState().contains(ax.STATE_ENABLED)
                    ),
                    None,
                ),
                "enabled GTK Open button",
            )
            opener.queryAction().doAction(0)
            seen("已从文件载入并预览")
            find(lambda n: n.name == "自定义 CSS" and content(n) == css, "imported CSS is visible in the editor")
            assert stored() == original
            activate(named("保存设置"), True)
            seen("设置已保存")
            assert stored() == {**original, "custom_css": css}

        case("system-file-cancel-import-save", files)
        report["status"] = "passed"
    finally:
        if report["status"] != "passed":
            app = process_tree()
            if app:
                (output / "failure-tree.txt").write_text(
                    "\n".join(f"{n.getRoleName()} {n.name} {content(n)[:180]}" for n in walk(app))
                )
        (output / "acceptance.json").write_text(json.dumps(report, ensure_ascii=False, indent=2))
        proc.terminate()
        proc.wait(timeout=10)
        log.close()


if __name__ == "__main__":
    main()

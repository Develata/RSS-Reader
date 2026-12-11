"""Real WebKitGTK / AT-SPI keyboard and portal checks on a private X11 display and D-Bus."""
import argparse
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import time

import pyatspi as ax

from host import ROOT, checkout, run, sha


def wait(fn, label, timeout=20):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        try:
            result = fn()
            if result:
                return result
        except (LookupError, RuntimeError, NotImplementedError):
            pass
        time.sleep(.15)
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
    run(sys.executable, ROOT / "scripts/seed_reading_native.py", library, "--fixture-bin", args.fixture_bin.resolve(),
        "--fixture-dir", work / "feeds", "--fixture-base", "http://127.0.0.1:9299", "--entries", "100")
    with sqlite3.connect(library / "library.sqlite3") as db:
        db.execute("""UPDATE app_settings SET value=json_set(value, '$.archive_after_months', 0,
                   '$.refresh_interval_minutes',525600) WHERE key='user_settings'""")
    def stored():
        with sqlite3.connect(f"file:{library / 'library.sqlite3'}?mode=ro", uri=True) as db:
            return json.loads(db.execute("SELECT value FROM app_settings WHERE key='user_settings'").fetchone()[0])
    original = stored()
    output = root / "linux"
    output.mkdir()
    report = {"suite": "linux_webkitgtk", "commit": checkout(), "binarySha256": sha(exe),
              "host": f"Linux {os.uname().machine} / WebKitGTK", "status": "failed", "cases": []}
    def keys(*args):
        run("xdotool", "key", "--clearmodifiers", *args)
    # xdg-open hands the fixture URL to our per-user HTTP handler; no external site is contacted.
    handler = work / "original-link"
    handler.write_text('#!/bin/sh\nprintf "%s\\n" "$1" > "$RSSR_OPENED_URI"\n')
    handler.chmod(0o755)
    data = work / "xdg-data"
    apps = data / "applications"
    apps.mkdir(parents=True)
    (apps / "rssr-original.desktop").write_text("[Desktop Entry]\nType=Application\nName=RSSR URL receipt\nExec=" + str(handler) + " %u\nMimeType=x-scheme-handler/http;x-scheme-handler/https;\n")
    config = work / "xdg-config"
    config.mkdir()
    (config / "mimeapps.list").write_text("[Default Applications]\nx-scheme-handler/http=rssr-original.desktop\nx-scheme-handler/https=rssr-original.desktop\n")
    link = work / "opened-uri.txt"
    env = {**os.environ, "XDG_DATA_HOME":str(data), "XDG_CONFIG_HOME":str(config),
           "RSSR_OPENED_URI":str(link), "BROWSER":str(handler), "GTK_A11Y":"1"}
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
    def activate(node, keyboard=False):
        if keyboard:
            if not node.queryComponent().grabFocus():
                raise RuntimeError("could not focus " + node.name)
            keys("Return")
        else:
            action = node.queryAction()
            if not action.doAction(0):
                raise RuntimeError("could not activate " + node.name)
    def seen(text):
        return find(lambda n: text in (n.name or "") or (n.getRoleName() in ("text","static","paragraph") and text in n.queryText().getText(0,-1)), text)
    def case(name, fn):
        try:
            fn()
            report["cases"].append({"name":name,"status":"passed"})
        except Exception as error:
            report["cases"].append({"name":name,"status":"failed","error":str(error)})
            raise
    try:
        win = wait(lambda: subprocess.run(["xdotool","search","--onlyvisible","--pid",str(proc.pid),"--name","RSS-Reader"],capture_output=True,text=True).stdout.strip(), "RSS Reader X11 window").splitlines()[0]
        run("xdotool","windowsize",win,"720","800")
        run("xdotool","windowactivate","--sync",win)
        def navigation():
            activate(named("打开目录"),True)
            find(lambda n:n.name=="文章目录" and n.getRoleName()=="dialog","AT-SPI directory dialog")
            keys("Tab", "Escape")
            find(lambda n:n.name=="打开目录" and n.getState().contains(ax.STATE_FOCUSED),"directory trigger regains focus")
            source=find(lambda n:n.getRoleName() in ("push button","toggle button") and "来源" in (n.name or "") and ("全部" in n.name or "筛选" in n.name),"source filter")
            activate(source,True)
            find(lambda n:n.getRoleName()=="dialog" and "来源" in n.name,"source filter dialog")
            keys("Escape")
            article=find(lambda n:n.getRoleName() in ("link","push button") and "Reading baseline" in (n.name or ""),"seeded article")
            title=article.name
            activate(article,True)
            seen(title)
            original_link=named("打开原文")
            activate(original_link,True)
            expected_id=int(title.split("文章 ")[1].split()[0])
            wait(lambda: link.exists() and link.read_text().strip()==f"http://127.0.0.1:9299/entry/{expected_id}","OS received the selected article URL")
            keys("Page_Down")
            activate(named("返回"),True)
            seen(title)
        case("keyboard-overlays-reader-and-original",navigation)
        def files():
            activate(named("设置"))
            activate(find(lambda n:"高级" in (n.name or "") and "自定义 CSS" in n.name,"advanced CSS"))
            trigger=named("导入主题文件")
            css=":root { --rssr-linux-picker: 17; }"
            file=work / "Linux theme.css"
            file.write_text(css)
            def chooser():
                activate(trigger)
                def visible():
                    return next((n for a in desktop if a and a.get_process_id()!=proc.pid for n in a if n and n.getRoleName() in ("file chooser","dialog") and n.getState().contains(ax.STATE_SHOWING)),None)
                dialog=wait(visible,"GTK file chooser from desktop portal")
                report.setdefault("dialogs",[]).append({"name":dialog.name,"role":dialog.getRoleName()})
            chooser();keys("Escape")
            seen("已取消载入 CSS 文件")
            assert stored()==original
            chooser();keys("ctrl+l")
            run("xdotool","type","--clearmodifiers",str(file))
            keys("Return")
            seen("已从文件载入并预览")
            assert stored()==original
            activate(named("保存设置"))
            seen("设置已保存")
            assert stored()=={**original,"custom_css":css}
        case("system-file-cancel-import-save",files)
        report["status"]="passed"
    finally:
        if report["status"]!="passed":
            app=process_tree()
            if app:
                (output / "failure-tree.txt").write_text("\n".join(f"{n.getRoleName()} {n.name}" for n in walk(app)))
        (output/"acceptance.json").write_text(json.dumps(report,ensure_ascii=False,indent=2))
        proc.terminate()
        proc.wait(timeout=10)
        log.close()


if __name__ == "__main__":
    main()

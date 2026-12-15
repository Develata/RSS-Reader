"""Start one private WebView2 process and leave the seed available for independent reads."""

import ctypes
import os
import shutil
import subprocess
import time
import winreg
from contextlib import contextmanager
from uuid import uuid4

from host import ROOT, checkout, sha, wait_page

DEBUG_FLAGS = "--remote-debugging-port=0 --remote-debugging-address=127.0.0.1"


@contextmanager
def debug_scope(exe):
    # An elevated WebView2 ignores user flags. On the disposable Actions VM use the
    # documented machine override for this randomly named test copy only.
    if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted" or not ctypes.windll.shell32.IsUserAnAdmin():
        yield
        return
    path = r"SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
    with winreg.CreateKeyEx(
        winreg.HKEY_LOCAL_MACHINE, path, 0, winreg.KEY_READ | winreg.KEY_SET_VALUE
    ) as key:
        try:
            winreg.QueryValueEx(key, exe.name)
        except FileNotFoundError:
            pass
        else:
            raise RuntimeError("test executable name already has a WebView2 policy")
        winreg.SetValueEx(key, exe.name, 0, winreg.REG_SZ, DEBUG_FLAGS)
        try:
            yield
        finally:
            winreg.DeleteValue(key, exe.name)


@contextmanager
def session(args, work, seed):
    library = work / "RSS-Reader"
    library.mkdir()
    shutil.copyfile(seed / "library.sqlite3", library / "library.sqlite3")
    exe = work / f"rssr-ui-{uuid4().hex}.exe"
    shutil.copyfile(args.binary, exe)
    profile = work / "webview"
    env = {
        **os.environ,
        "RUST_LOG": ((os.environ.get("RUST_LOG") or "info,dioxus_desktop::edits=off")
                     + ",dioxus_signals::warnings::__copy_value_hoisted=warn"),
        "WEBVIEW2_USER_DATA_FOLDER": str(profile),
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": DEBUG_FLAGS,
    }
    with debug_scope(exe), (work / "app.log").open("w", encoding="utf-8") as log:
        proc = subprocess.Popen([exe], cwd=work, env=env, stdout=log, stderr=subprocess.STDOUT)
        try:
            deadline = time.monotonic() + 35
            while time.monotonic() < deadline and proc.poll() is None:
                endpoint = next(profile.rglob("DevToolsActivePort"), None) if profile.exists() else None
                try:
                    contents = endpoint.read_text().splitlines() if endpoint else []
                except (PermissionError, FileNotFoundError):
                    # Evergreen briefly holds the new port file exclusively while publishing it.
                    contents = []
                if contents:
                    port = int(contents[0])
                    break
                time.sleep(0.2)
            else:
                raise TimeoutError("WebView2 did not publish DevToolsActivePort in the owned profile")
            cdp = f"http://127.0.0.1:{port}"
            wait_page(cdp, lambda: proc.poll() is None)
            yield {
                "platform": "windows",
                "pid": proc.pid,
                "exe": str(exe),
                "profile": str(profile),
                "source": checkout(),
                "cdp": cdp,
                "artifactSha256": sha(exe),
                "fixtureEntries": 100,
            }
        except (OSError, RuntimeError, subprocess.SubprocessError):
            with (work / "host-state.log").open("w") as evidence:
                subprocess.run(
                    [
                        "powershell.exe",
                        "-NoProfile",
                        "-File",
                        str(ROOT / "scripts/native_ui/windows_state.ps1"),
                        "-AppPid",
                        str(proc.pid),
                        "-ProfilePath",
                        str(profile),
                    ],
                    stdout=evidence,
                    check=False,
                )
            raise
        finally:
            if proc.poll() is None:
                proc.terminate()
            proc.wait(timeout=15)

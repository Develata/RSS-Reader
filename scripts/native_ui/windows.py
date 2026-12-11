"""Start one private WebView2 process and leave the seed available for independent reads."""
from contextlib import contextmanager
import os
import shutil
import time
import subprocess

from host import ROOT, checkout, sha, wait_page


@contextmanager
def session(args, work, seed):
    library = work / "RSS-Reader"
    library.mkdir()
    shutil.copyfile(seed / "library.sqlite3", library / "library.sqlite3")
    exe = work / "rssr-app.exe"
    shutil.copyfile(args.binary, exe)
    profile = work / "webview"
    env = {**os.environ, "WEBVIEW2_USER_DATA_FOLDER": str(profile),
           "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": "--remote-debugging-port=0 --disable-gpu"}
    with (work / "app.log").open("w", encoding="utf-8") as log:
        proc = subprocess.Popen([exe], cwd=work, env=env, stdout=log, stderr=subprocess.STDOUT)
        try:
            deadline = time.monotonic() + 35
            while time.monotonic() < deadline and proc.poll() is None:
                endpoint = next(profile.rglob("DevToolsActivePort"), None) if profile.exists() else None
                if endpoint and (contents := endpoint.read_text().splitlines()):
                    port = int(contents[0])
                    break
                time.sleep(.2)
            else:
                raise TimeoutError("WebView2 did not publish DevToolsActivePort in the owned profile")
            cdp = f"http://127.0.0.1:{port}"
            wait_page(cdp, lambda: proc.poll() is None)
            yield {"platform": "windows", "pid": proc.pid, "exe": str(exe), "profile": str(profile),
                   "source": checkout(), "cdp": cdp, "artifactSha256": sha(exe), "fixtureEntries": 100}
        except (OSError, RuntimeError, subprocess.SubprocessError):
            with (work / "host-state.log").open("w") as evidence:
                subprocess.run(["powershell.exe","-NoProfile","-File",
                    str(ROOT / "scripts/native_ui/windows_state.ps1"),"-AppPid",str(proc.pid),
                    "-ProfilePath",str(profile)], stdout=evidence)
            raise
        finally:
            if proc.poll() is None:
                proc.terminate()
            proc.wait(timeout=15)

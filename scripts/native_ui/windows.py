"""Start one private WebView2 process and leave the seed available for independent reads."""
from contextlib import contextmanager
import os
import shutil
import socket
import subprocess

from host import checkout, sha, wait_page


@contextmanager
def session(args, work, seed):
    library = work / "RSS-Reader"
    library.mkdir()
    shutil.copyfile(seed / "library.sqlite3", library / "library.sqlite3")
    exe = work / "rssr-app.exe"
    shutil.copyfile(args.binary, exe)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    profile = work / "webview"
    cdp = f"http://127.0.0.1:{port}"
    env = {**os.environ, "WEBVIEW2_USER_DATA_FOLDER": str(profile),
           "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": f"--remote-debugging-port={port}"}
    with (work / "app.log").open("w", encoding="utf-8") as log:
        proc = subprocess.Popen([exe], cwd=work, env=env, stdout=log, stderr=subprocess.STDOUT)
        try:
            wait_page(cdp, lambda: proc.poll() is None)
            yield {"platform": "windows", "pid": proc.pid, "exe": str(exe), "profile": str(profile),
                   "source": checkout(), "cdp": cdp, "artifactSha256": sha(exe), "fixtureEntries": 100}
        except (OSError, RuntimeError, subprocess.SubprocessError):
            with (work / "host-state.log").open("w") as evidence:
                subprocess.run(["powershell.exe","-NoProfile","-Command",
                    f"Get-Process -Id {proc.pid} | Select-Object Id,SessionId,MainWindowTitle,MainWindowHandle;"
                    "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | Select-Object ProcessId,ParentProcessId,ExecutablePath;"
                    f"Get-NetTCPConnection -LocalPort {port} -ErrorAction SilentlyContinue | Select-Object OwningProcess,State"], stdout=evidence)
            raise
        finally:
            if proc.poll() is None:
                proc.terminate()
            proc.wait(timeout=15)

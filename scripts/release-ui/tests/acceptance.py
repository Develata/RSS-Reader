"""Black-box release CLI tests. Uses only Python stdlib plus installed rustc/Bash.

Run after cargo build; optional args: --binary PATH --bash PATH.
Artifacts remain under target/release-ui-acceptance for diagnosis.
"""
import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import shutil
import shlex
import signal
import socket
import subprocess
import sys
import time
import unittest

ROOT = Path(__file__).resolve().parents[3]
WINDOWS = os.name == "nt"
SUFFIX = ".exe" if WINDOWS else ""
parser = argparse.ArgumentParser()
parser.add_argument("--binary", type=Path, default=ROOT / "target/release-ui-runner/debug" / ("release-ui" + SUFFIX))
parser.add_argument("--bash", default=os.environ.get("RSSR_BASH", "bash"))
parser.add_argument("--artifacts-root", type=Path,
                    help="Parent for isolated test runs; use a short path on Windows for MSVC")
ARGS, remaining = parser.parse_known_args()
BINARY = ARGS.binary.resolve()
RUN = (ARGS.artifacts_root or ROOT / "target/release-ui-acceptance").resolve() / str(time.time_ns())
RUN.mkdir(parents=True)
FIXTURE = RUN / ("fixture" + SUFFIX)
subprocess.run(["rustc", "--edition=2024", str(Path(__file__).with_name("fixture.rs")), "-o", str(FIXTURE)], check=True)


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def smoke_port():
    """A free port the browser smokes accept: their DevTools port, 10000 higher, must exist."""
    for port in range(20000 + os.getpid() % 30000, 55534):
        with socket.socket() as probe:
            try:
                probe.bind(("127.0.0.1", port))
            except OSError:
                continue
            return port
    raise RuntimeError("no free smoke port")


def alive(pid):
    if WINDOWS:
        kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        kernel.OpenProcess.restype = ctypes.c_void_p
        handle = kernel.OpenProcess(0x1000, False, pid)
        if not handle:
            return False
        code = ctypes.c_ulong()
        kernel.GetExitCodeProcess(ctypes.c_void_p(handle), ctypes.byref(code))
        kernel.CloseHandle(ctypes.c_void_p(handle))
        return code.value == 259
    try:
        # Killed descendants may remain zombies until the container init reaps.
        stat = Path(f"/proc/{pid}/stat")
        if stat.exists() and stat.read_text().split(") ")[1].startswith("Z"):
            return False
        os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False


def console_event(pid, event):
    # Attach a helper to THIS test process's hidden private console only. Never
    # broadcast into the user's console or another application's process group.
    code = """
import ctypes, sys, time
k = ctypes.WinDLL('kernel32', use_last_error=True)
k.FreeConsole()
assert k.AttachConsole(int(sys.argv[1])), ctypes.get_last_error()
handler = ctypes.WINFUNCTYPE(ctypes.c_int, ctypes.c_ulong)(lambda _: 1)
assert k.SetConsoleCtrlHandler(handler, True), ctypes.get_last_error()
assert k.GenerateConsoleCtrlEvent(int(sys.argv[2]), 0), ctypes.get_last_error()
time.sleep(.2)
k.FreeConsole()
"""
    subprocess.run([sys.executable, "-c", code, str(pid), str(event)], check=True, timeout=5)


class Acceptance(unittest.TestCase):
    def setUp(self):
        # A short, Unicode, spaced name: the full method name pushed Cargo's build paths (one
        # directory per crate since Rust 1.100) past Windows' 260-character limit. The name is
        # kept beside the artifacts for diagnosis.
        digest = hashlib.sha1(self._testMethodName.encode("utf-8")).hexdigest()[:8]
        self.root = RUN / (digest + " 中文 space")
        self.root.mkdir()
        (self.root / "TEST_NAME").write_text(self._testMethodName + "\n", encoding="utf-8")
        (self.root / "scripts").mkdir()
        (self.root / "scripts/run_server_web_regression.sh").touch()
        tools = self.root / "tools"
        tools.mkdir()
        for name in ["cargo", "dx", "bash", "curl"]:
            shutil.copy2(FIXTURE, tools / (name + SUFFIX))
        self.env = dict(os.environ, PATH=str(tools) + os.pathsep + os.environ["PATH"], RSSR_BASH=str(tools / ("bash" + SUFFIX)))
        self.log = self.root / "结果 logs"
        self.processes = []

    def tearDown(self):
        for proc in self.processes:
            if proc.poll() is None:
                proc.kill()
                proc.wait(timeout=8)
        # Also clean known fixture descendants when testing a regressed runner.
        # Assertions run before this safety net and must prove runner-owned cleanup.
        auth_pids = self.root / "auth-pids.json"
        if auth_pids.exists():
            for pid in json.loads(auth_pids.read_text()):
                if alive(pid):
                    os.kill(pid, signal.SIGTERM if WINDOWS else signal.SIGKILL)
        for name in ["branch.pid", "leaf.pid"]:
            path = self.root / name
            if path.exists():
                pid = int(path.read_text())
                if alive(pid):
                    os.kill(pid, signal.SIGTERM if WINDOWS else signal.SIGKILL)

    def command(self, *args):
        return [str(BINARY), "--repo-root", str(self.root), "--log-dir", str(self.log), *args]

    def run_cli(self, *args, code=0):
        result = subprocess.run(self.command(*args), env=self.env, cwd=RUN, capture_output=True, timeout=25)
        self.assertEqual(result.returncode, code, result.stdout.decode(errors="replace") + result.stderr.decode(errors="replace"))
        return result

    def report(self):
        return json.loads((self.log / "summary.json").read_text(encoding="utf-8"))

    def stage(self, name):
        return next(s for s in self.report()["steps"] if s["name"] == name)

    def bundle(self):
        (self.root / "target/dx/rssr-app/debug/web/public").mkdir(parents=True)

    def start(self, *args, unread=False):
        kwargs = {}
        if WINDOWS:
            info = subprocess.STARTUPINFO()
            info.dwFlags |= subprocess.STARTF_USESHOWWINDOW
            info.wShowWindow = 0
            kwargs.update(creationflags=subprocess.CREATE_NEW_CONSOLE, startupinfo=info)
        output = open(self.root / "console.log", "wb")
        proc = subprocess.Popen(self.command(*args), env=self.env, cwd=RUN, stdout=subprocess.PIPE if unread else output, stderr=subprocess.STDOUT, **kwargs)
        output.close()
        self.processes.append(proc)
        if unread:
            self.addCleanup(proc.stdout.close)
        return proc

    def until(self, predicate, proc=None):
        deadline = time.monotonic() + 12
        while time.monotonic() < deadline:
            try:
                if predicate():
                    return
            except (FileNotFoundError, json.JSONDecodeError):
                pass
            if proc is not None and proc.poll() is not None:
                self.fail((self.root / "console.log").read_text(errors="replace"))
            time.sleep(.04)
        self.fail("condition timed out")

    def no_tree(self):
        pids = [int((self.root / name).read_text()) for name in ["branch.pid", "leaf.pid"]]
        self.until(lambda: all(not alive(pid) for pid in pids))
        self.assert_port_free(int(self.env["FIXTURE_PORT"]))

    def assert_port_free(self, port):
        with socket.socket() as probe:
            probe.settimeout(.2)
            self.assertNotEqual(probe.connect_ex(("127.0.0.1", port)), 0, "listener still reachable")
        with socket.socket() as probe:
            # A completed HTTP probe can leave TIME_WAIT after every PID exited.
            # On Unix reuse that state, never a live listener (no SO_REUSEPORT).
            # Windows SO_REUSEADDR has different semantics; keep its strict bind.
            if not WINDOWS:
                probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            probe.bind(("127.0.0.1", port))

    def test_parameters_and_plan_have_no_side_effects(self):
        for args in [["--port"], ["--web-port"], ["--log-dir"], ["--what"], ["--port", "0"], ["--port", "65536"], ["--full", "--port", "55525"], ["--with-fixed-smokes", "--web-port", "55525"], ["--with-rssr-web", "--web-port", "55535"], ["--no-serve"]]:
            self.run_cli(*args, code=1)
        self.run_cli("--help")
        plan = json.loads(self.run_cli("--plan", "--full", "--release", "--debug").stdout)
        self.assertEqual(sum(s["name"] == "web-bundle" and s["enabled"] for s in plan), 1)
        self.assertFalse(self.log.exists())
        self.assertFalse((self.root / "trace.txt").exists())

    def test_bash_stage_preserves_caller_tools(self):
        self.env["RSSR_BASH"] = ARGS.bash
        shutil.copy2(FIXTURE, self.root / "tools" / ("uname" + SUFFIX))
        if WINDOWS:
            # Seed PATH in Bash itself: MSYS may import a cached native PATH.
            # Unset the hook so a nested interpreter cannot undo a bad prepend.
            startup = self.root / "caller-bash-env"
            startup.write_text('unset BASH_ENV\nexport PATH="$(/usr/bin/cygpath -u "$FIXTURE_TOOLS"):$PATH"\n', encoding="utf-8")
            self.env.update(BASH_ENV=startup.as_posix(), FIXTURE_TOOLS=str(self.root / "tools"))
        (self.root / "scripts/run_wasm_contract_harness.sh").write_text(
            'set -eu\nuname > selected-tool.txt\n', encoding="utf-8")
        self.run_cli("--skip-automated", "--with-browser-contracts")
        self.assertEqual((self.root / "selected-tool.txt").read_text().strip(), "caller-selected-uname")

    @unittest.skipIf(WINDOWS, "alternate Bash executable identity is checked on Unix")
    def test_explicit_bash_is_not_replaced(self):
        chosen = self.root / "selected-bash"
        chosen.symlink_to(Path(shutil.which(ARGS.bash) or ARGS.bash).resolve())
        self.env["RSSR_BASH"] = str(chosen)
        (self.root / "scripts/run_wasm_contract_harness.sh").write_text(
            'printf "%s" "$BASH" > selected-shell.txt\n', encoding="utf-8")
        self.run_cli("--skip-automated", "--with-browser-contracts")
        self.assertEqual((self.root / "selected-shell.txt").read_text(), str(chosen))

    def test_unread_stdout_does_not_block_cancellation(self):
        self.env.update(HOLD_STAGE="wasm-check", FIXTURE_PORT=str(free_port()), NOISY="1")
        proc = self.start("--full", unread=True)
        self.until(lambda: (self.root / "noise-ready").exists(), proc)
        time.sleep(.2)  # Give the supervisor time to fill the unread stdout pipe.
        started = time.monotonic()
        if WINDOWS:
            console_event(proc.pid, 1)
        else:
            proc.send_signal(signal.SIGTERM)
        self.assertEqual(proc.wait(timeout=5), 130 if WINDOWS else 143)
        self.assertLess(time.monotonic() - started, 5)
        self.assertEqual(self.stage("wasm-check")["status"], "interrupted")
        self.assertEqual(self.stage("app-tests")["status"], "blocked")
        self.assertGreater((self.log / "automated-gates.log").stat().st_size, 4 * 1024 * 1024)
        self.no_tree()

    def test_git_revision_in_linked_worktree_and_separate_gitdir(self):
        def git(*args):
            return subprocess.check_output(["git", "-C", str(self.root), *args], stderr=subprocess.STDOUT).decode().strip()
        git("init", "-q")
        git("add", "scripts")
        git("-c", "user.name=CLI fixture", "-c", "user.email=fixture@example.invalid", "commit", "-qm", "fixture")
        expected = git("rev-parse", "HEAD")
        git("pack-refs", "--all")
        self.run_cli("--skip-automated")
        self.assertEqual(self.report()["commit"], expected)
        linked = self.root / "linked 中文 worktree"
        git("worktree", "add", "--detach", str(linked), "HEAD")
        self.assertTrue((linked / ".git").is_file())
        self.run_cli("--repo-root", str(linked), "--skip-automated")
        self.assertEqual(self.report()["commit"], expected)
        git("worktree", "remove", str(linked))
        git("init", "--separate-git-dir", str(self.root / "git storage"))
        self.assertTrue((self.root / ".git").is_file())
        self.run_cli("--skip-automated")
        self.assertEqual(self.report()["commit"], expected)

    def test_git_probe_cancellation_owns_descendants(self):
        (self.root / ".git").touch()
        shutil.copy2(FIXTURE, self.root / "tools" / ("git" + SUFFIX))
        self.env.update(HOLD_STAGE="git-revision", FIXTURE_PORT=str(free_port()))
        proc = self.start()
        self.until(lambda: (self.root / "tree-ready").exists(), proc)
        if WINDOWS:
            console_event(proc.pid, 0)
        else:
            proc.send_signal(signal.SIGTERM)
        self.assertEqual(proc.wait(timeout=5), 130 if WINDOWS else 143)
        self.assertEqual(self.report()["outcome"], "interrupted")
        self.no_tree()

    def test_real_launcher_target_config_and_stale_binary(self):
        # Real cargo builds the real CLI through the real shell entry point.
        # The fixture repository lives under this checkout's ignored target, not C:.
        shutil.copy2(ROOT / "scripts/run_release_ui_regression.sh", self.root / "scripts/run_release_ui_regression.sh")
        shutil.copytree(ROOT / "scripts/release-ui", self.root / "scripts/release-ui", ignore=shutil.ignore_patterns("target", "__pycache__"))
        env = dict(os.environ, CARGO_NET_OFFLINE="true")
        host = next(line.split(": ", 1)[1] for line in subprocess.check_output(["rustc", "-vV"]).decode().splitlines() if line.startswith("host: "))
        target = self.root / "target/release-ui-runner"
        stale = target / "debug" / ("release-ui" + SUFFIX)
        stale.parent.mkdir(parents=True)
        shutil.copy2(FIXTURE, stale)  # Any accidental execution cannot print a JSON plan.
        config = self.root / ".cargo/config.toml"
        config.parent.mkdir()
        cargo_wrapper = self.root / "caller tools"
        cargo_wrapper.mkdir()
        marker = self.root / "caller-cargo.txt"
        real_cargo = Path(shutil.which("cargo")).as_posix()
        wrapper = cargo_wrapper / "cargo"
        wrapper.write_text(f'#!/bin/bash\nprintf "selected\\n" >> {shlex.quote(marker.as_posix())}\nexec {shlex.quote(real_cargo)} "$@"\n', encoding="utf-8")
        wrapper.chmod(0o755)
        env["FIXTURE_TOOLS"] = str(cargo_wrapper)
        # Establish caller preference immediately before invoking the actual
        # launcher. Positional argv preserves spaces and avoids shell injection.
        invoke = 'tools="$1"; shift; if [[ "$OSTYPE" == msys* || "$OSTYPE" == cygwin* ]]; then tools="$(/usr/bin/cygpath -u "$tools")"; fi; export PATH="$tools:$PATH"; exec "$BASH" "$@"'
        for mode in ["environment", "config", "missing-unqualified"]:
            with self.subTest(mode=mode):
                if mode == "environment":
                    env["CARGO_BUILD_TARGET"] = host
                else:
                    env.pop("CARGO_BUILD_TARGET", None)
                    config.write_text(f'[build]\ntarget = "{host}"\n', encoding="utf-8")
                    if mode == "missing-unqualified":
                        stale.unlink(missing_ok=True)
                result = subprocess.run([ARGS.bash, "--noprofile", "--norc", "-c", invoke, "test-launcher", str(cargo_wrapper), str(self.root / "scripts/run_release_ui_regression.sh"), "--full", "--plan"], env=env, cwd=RUN, capture_output=True, timeout=180)
                (self.root / f"launcher-{mode}.log").write_bytes(result.stdout + result.stderr)
                self.assertEqual(result.returncode, 0, result.stderr.decode(errors="replace"))
                self.assertTrue(any(s["name"] == "web-bundle" for s in json.loads(result.stdout)))
        self.assertEqual(marker.read_text().splitlines(), ["selected"] * 3)

    def test_launcher_artifact_path_has_no_line_ending(self):
        # Exercise the actual embedded reader with native Python too; the
        # launcher's preferred python3 may be an MSYS build on Windows.
        launcher = (ROOT / "scripts/run_release_ui_regression.sh").read_text(encoding="utf-8")
        reader = launcher.split('| "$python" -X utf8 -c \'\n', 1)[1].split("\n')\"", 1)[0]
        executable = self.root / ("release-ui" + SUFFIX)
        artifact = {
            "reason": "compiler-artifact",
            "target": {"name": "release-ui", "kind": ["bin"]},
            "profile": {"test": False},
            "executable": str(executable),
        }
        result = subprocess.run([sys.executable, "-X", "utf8", "-c", reader], input=(json.dumps(artifact) + "\n").encode(), capture_output=True, timeout=15)
        self.assertEqual(result.returncode, 0, result.stderr.decode(errors="replace"))
        self.assertEqual(result.stdout, executable.as_posix().encode("utf-8"))

    def test_real_launcher_respects_configured_compiler(self):
        # A real compiler remains available by absolute path while a native
        # poison executable shadows bare rustc, including under Git Bash.
        launcher = self.root / "scripts/run_release_ui_regression.sh"
        shutil.copy2(ROOT / "scripts/run_release_ui_regression.sh", launcher)
        shutil.copytree(ROOT / "scripts/release-ui", self.root / "scripts/release-ui", ignore=shutil.ignore_patterns("target", "__pycache__"))
        sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"]).decode().strip())
        compiler = sysroot / "bin" / ("rustc" + SUFFIX)
        self.assertTrue(compiler.is_file())
        poison = self.root / "poison tools"
        poison.mkdir()
        poison_rustc = poison / ("rustc" + SUFFIX)
        shutil.copy2(FIXTURE, poison_rustc)
        config = self.root / ".cargo/config.toml"
        config.parent.mkdir()
        stale = self.root / "target/release-ui-runner/debug" / ("release-ui" + SUFFIX)
        stale.parent.mkdir(parents=True)
        shutil.copy2(FIXTURE, stale)
        # This is the pre-fix launcher probe, retained only as an A/B fixture.
        old_probe = self.root / "scripts/old-rustc-probe.sh"
        old_probe.write_text(
            'set -euo pipefail\nhost=""\n'
            'while IFS=" " read -r key value; do\n'
            '  if [[ "$key" == host: ]]; then host="$value"; fi\n'
            'done <<< "$(rustc -vV)"\n'
            'if [[ -z "$host" ]]; then echo "Could not resolve rustc host target" >&2; exit 1; fi\n',
            encoding="utf-8")
        invoke = 'tools="$1"; shift; if [[ "$OSTYPE" == msys* || "$OSTYPE" == cygwin* ]]; then tools="$(/usr/bin/cygpath -u "$tools")"; fi; export PATH="$tools:$PATH"; exec "$BASH" "$@"'
        for mode in ["RUSTC", "CARGO_BUILD_RUSTC", "config"]:
            with self.subTest(mode=mode):
                env = dict(os.environ, CARGO_NET_OFFLINE="true", CARGO_BUILD_TARGET="wasm32-unknown-unknown")
                env.pop("RUSTC", None)
                env.pop("CARGO_BUILD_RUSTC", None)
                configured = compiler if mode == "config" else poison_rustc
                config.write_text(
                    '[build]\ntarget = "wasm32-unknown-unknown"\n'
                    f'rustc = {json.dumps(configured.as_posix())}\n', encoding="utf-8")
                if mode != "config":
                    env[mode] = str(compiler)
                if mode == "RUSTC":
                    env["CARGO_BUILD_RUSTC"] = str(poison_rustc)
                command = [ARGS.bash, "--noprofile", "--norc", "-c", invoke, "test-launcher", str(poison)]
                before = subprocess.run([*command, str(old_probe)], env=env, cwd=self.root, capture_output=True, timeout=15)
                (self.root / f"compiler-{mode}-before.log").write_bytes(before.stdout + before.stderr)
                self.assertNotEqual(before.returncode, 0, "old bare-rustc probe unexpectedly succeeded")
                self.assertIn(b"Could not resolve rustc host target", before.stderr)
                after = subprocess.run([*command, str(launcher), "--full", "--plan"], env=env, cwd=RUN, capture_output=True, timeout=180)
                (self.root / f"compiler-{mode}-after.log").write_bytes(after.stdout + after.stderr)
                self.assertEqual(after.returncode, 0, after.stderr.decode(errors="replace"))
                self.assertTrue(any(s["name"] == "web-bundle" for s in json.loads(after.stdout)))
        # Missing compiler must fail even with a previously built host artifact.
        env["RUSTC"] = str(self.root / "missing-rustc")
        failed = subprocess.run([*command, str(launcher), "--plan"], env=env, cwd=RUN, capture_output=True, timeout=15)
        (self.root / "compiler-missing.log").write_bytes(failed.stdout + failed.stderr)
        self.assertNotEqual(failed.returncode, 0)
        self.assertEqual(failed.stdout, b"", "failed Cargo build must not execute a cached plan")

    def test_full_order_and_build_once_unicode_paths(self):
        self.run_cli("--full", "--release")
        trace = (self.root / "trace.txt").read_text(encoding="utf-8")
        names = [line.split("\t")[0] for line in trace.splitlines()]
        self.assertEqual(names, ["wasm-check", "app-tests", "host-contracts", "web-tests", "browser-contracts", "web-bundle", "cargo-run", "web-auth", "reader-theme-matrix", "small-viewport", "browser-feed"])
        self.assertEqual(names.count("web-bundle"), 1)
        self.assertIn("中文 space", trace)
        self.assertIn("结果 logs", trace)
        self.assertIn("--release", trace)
        self.assertEqual(self.stage("web-browser-feed")["status"], "skipped")
        for log in ["automated-gates.log", "browser-contracts.log", "fixed-smokes.log"]:
            output = (self.log / log).read_text()
            self.assertIn("fixture stdout:", output)
            self.assertIn("fixture stderr:", output)

    def test_every_stage_failure_is_terminal_and_keeps_exit(self):
        stages = ["wasm-check", "app-tests", "host-contracts", "web-tests", "browser-contracts", "web-bundle", "web-auth", "reader-theme-matrix", "small-viewport", "browser-feed"]
        for stage in stages:
            with self.subTest(stage=stage):
                self.env["FAIL_STAGE"] = stage
                self.run_cli("--full", code=23)
                report = self.report()
                self.assertEqual(report["outcome"], "failed")
                self.assertEqual(report["exit_code"], 23)
                failed = [s for s in report["steps"] if s["status"] == "failed"]
                self.assertEqual(len(failed), 1)
                index = report["steps"].index(failed[0])
                self.assertTrue(all(s["status"] in ["blocked", "skipped"] for s in report["steps"][index+1:]))
                self.assertFalse(any(s["status"] == "pending" for s in report["steps"]))
        self.env["FAIL_STAGE"] = "browser-feed"
        self.run_cli("--with-rssr-web", code=23)
        self.assertEqual(self.stage("web-browser-feed")["status"], "failed")

    def test_skip_semantics_and_missing_bundle(self):
        self.run_cli("--skip-automated", "--skip-build")
        self.assertTrue(all(s["status"] == "skipped" for s in self.report()["steps"]))
        self.run_cli("--skip-automated", "--skip-build", "--with-fixed-smokes", code=1)
        self.assertEqual(self.stage("web-bundle")["status"], "failed")
        self.bundle()
        self.run_cli("--skip-automated", "--skip-build", "--with-fixed-smokes")
        self.assertEqual(self.stage("web-bundle")["status"], "reused")
        self.assertEqual(self.stage("wasm-check")["status"], "skipped")
        self.assertNotIn("web-bundle", (self.root / "trace.txt").read_text(encoding="utf-8"))

    def test_fixed_browser_feed_failure_fails_the_run(self):
        self.env["FAIL_STAGE"] = "browser-feed"
        self.run_cli("--full", code=23)
        self.assertEqual(self.stage("fixed-browser-feed")["status"], "failed")
        self.assertEqual(self.report()["outcome"], "failed")

    def test_missing_build_output_and_spawn_error(self):
        self.env["MISSING_BUNDLE"] = "1"
        self.run_cli("--skip-automated", "--with-fixed-smokes", code=1)
        self.assertEqual(self.stage("web-bundle")["status"], "failed")
        self.env["RSSR_BASH"] = str(self.root / "missing-bash")
        self.run_cli("--skip-automated", "--with-browser-contracts", code=1)
        self.assertEqual(self.stage("browser-contracts")["status"], "failed")

    def test_optimizer_failure_with_zero_exit_blocks_bundle_consumers(self):
        args = ("--skip-automated", "--with-fixed-smokes", "--release")
        self.env["FAILED_WASM_OPT"] = "1"
        self.run_cli(*args, code=1)
        self.assertTrue((self.root / "target/dx/rssr-app/release/web/public").is_dir())
        self.assertEqual(self.stage("web-bundle")["status"], "failed")
        self.assertIn("wasm-opt failure despite exit 0", self.stage("web-bundle")["detail"])
        for name in ["reader-theme-matrix", "small-viewport", "fixed-browser-feed"]:
            self.assertEqual(self.stage(name)["status"], "blocked")
        build_args = self.stage("web-bundle")["args"]
        self.assertEqual(build_args[build_args.index("--debug-symbols") + 1], "false")
        # A fresh successful run in the same log directory must not reuse the old failure.
        del self.env["FAILED_WASM_OPT"]
        self.run_cli(*args)
        self.assertEqual(self.stage("web-bundle")["status"], "passed")
        self.assertEqual(self.stage("fixed-browser-feed")["status"], "passed")

    def test_owned_descendants_after_success_and_failure(self):
        self.env.update(HOLD_STAGE="wasm-check", FIXTURE_PORT=str(free_port()), ORPHAN="1")
        for fail in ["", "wasm-check"]:
            self.env["FAIL_STAGE"] = fail
            for name in ["branch.pid", "leaf.pid", "tree-ready"]:
                (self.root / name).unlink(missing_ok=True)
            self.run_cli(code=23 if fail else 0)
            self.no_tree()

    def test_cancellation_and_forced_termination(self):
        events = ["ctrl-c", "ctrl-break", "git-bash-term", "terminate"] if WINDOWS else [signal.SIGINT, signal.SIGTERM]
        for event in events:
            with self.subTest(event=event):
                self.log = self.root / (f"event-{event} 结果 logs")
                self.env.update(HOLD_STAGE="wasm-check", FIXTURE_PORT=str(free_port()))
                for name in ["branch.pid", "leaf.pid", "tree-ready"]:
                    (self.root / name).unlink(missing_ok=True)
                proc = self.start("--full")
                self.until(lambda: (self.root / "tree-ready").exists(), proc)
                if WINDOWS and event == "terminate":
                    proc.terminate()
                elif WINDOWS and event == "git-bash-term":
                    subprocess.run([ARGS.bash, "--noprofile", "--norc", "-c", '/usr/bin/kill -fW -TERM "$1"', "test-signal", str(proc.pid)], check=True, timeout=5)
                elif WINDOWS:
                    console_event(proc.pid, 0 if event == "ctrl-c" else 1)
                else:
                    proc.send_signal(event)
                code = proc.wait(timeout=8)
                (self.root / f"event-{event}.json").write_text(json.dumps({"event": str(event), "process_exit": code, "report_outcome": self.report()["outcome"], "stage_status": self.stage("wasm-check")["status"]}, indent=2), encoding="utf-8")
                if event in ["terminate", "git-bash-term"]:
                    self.assertNotEqual(code, 0)
                    self.assertIn(self.report()["outcome"], ["running", "failed", "interrupted"])
                    self.assertNotEqual(self.stage("wasm-check")["status"], "passed")
                else:
                    self.assertEqual(code, 130 if WINDOWS else 128 + event)
                    self.assertEqual(self.stage("wasm-check")["status"], "interrupted")
                    self.assertEqual(self.stage("app-tests")["status"], "blocked")
                self.no_tree()

    def test_smoke_early_exit_and_port_conflict(self):
        self.bundle()
        self.env["FAIL_STAGE"] = "reader-theme-matrix"
        self.run_cli("--skip-automated", "--skip-build", "--with-fixed-smokes", code=23)
        self.assertEqual(self.stage("reader-theme-matrix")["status"], "failed")
        self.env.pop("FAIL_STAGE")
        # Fixed smokes validate --port <= 55524, so stay below the ephemeral range.
        base = 20000 + os.getpid() % 10000
        for stage, offset in [("reader-theme-matrix", 10), ("small-viewport", 11 + 10000)]:
            with self.subTest(stage=stage), socket.socket() as listener:
                # The smoke port, and the DevTools port the wrapper derives from it, must be free.
                listener.bind(("127.0.0.1", base + offset))
                listener.listen()
                with self.assertRaises(AssertionError):
                    self.assert_port_free(base + offset)
                self.run_cli("--skip-automated", "--skip-build", "--with-fixed-smokes", "--port", str(base), code=1)
                self.assertIn("unavailable", self.stage(stage)["detail"])
                self.assertEqual(listener.getsockname()[1], base + offset)

    def real_scripts(self):
        self.env["RSSR_BASH"] = ARGS.bash
        for name in ["run_rssr_web_auth_smoke.sh", "run_rssr_web_auth_assertions.sh"]:
            shutil.copy2(ROOT / "scripts" / name, self.root / "scripts" / name)
        (self.root / "tools" / ("curl" + SUFFIX)).unlink()
        self.bundle()
        (self.root / "target/dx/rssr-app/debug/web/public/index.html").write_text("real bundle fixture", encoding="utf-8")

    def test_real_auth_service_early_exit_and_conflict(self):
        self.real_scripts()
        self.env["FAIL_STAGE"] = "cargo-run"
        self.run_cli("--skip-automated", "--skip-build", "--with-rssr-web", "--web-port", str(smoke_port()), code=1)
        self.assertEqual(self.stage("web-auth")["status"], "failed")
        self.assertIn("exited before readiness", (self.log / "rssr-web-auth-smoke.log").read_text(encoding="utf-8"))
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", smoke_port()))
            listener.listen()
            self.run_cli("--skip-automated", "--skip-build", "--with-rssr-web", "--web-port", str(listener.getsockname()[1]), code=1)
            self.assertIn("unavailable", self.stage("web-auth")["detail"])

    def auth_fixture(self):
        self.real_scripts()
        self.env.update(AUTH_FIXTURE_SERVER=str(Path(__file__).with_name("auth_server.py")),
                        AUTH_FIXTURE_PYTHON=sys.executable,
                        NO_PROXY="127.0.0.1,localhost", no_proxy="127.0.0.1,localhost")
        return free_port()

    def auth_requests(self):
        return [json.loads(line) for line in
                (self.root / "auth-requests.jsonl").read_text(encoding="utf-8").splitlines()]

    def no_auth_tree(self, port):
        pids = json.loads((self.root / "auth-pids.json").read_text())
        self.until(lambda: all(not alive(pid) for pid in pids))
        self.assert_port_free(port)

    def test_web_auth_real_contract_profile_and_plan(self):
        port = self.auth_fixture()
        plan = json.loads(self.run_cli("--web-auth-only", "--release", "--plan").stdout)
        self.assertEqual([s["name"] for s in plan], ["web-auth"])
        self.assertEqual(plan[0]["program"], "release-ui")
        self.assertIn("--web-auth-only", plan[0]["args"])
        self.run_cli("--web-auth-only", "--release", "--web-port", str(port))
        self.assertEqual(self.stage("web-auth")["status"], "passed")
        self.assertEqual((self.root / "service-args.txt").read_text().splitlines(),
                         ["run", "--locked", "-p", "rssr-web"])
        self.assertEqual((self.root / "service-static-dir.txt").read_text(),
                         "target/dx/rssr-app/release/web/public")
        requests = self.auth_requests()
        self.assertEqual([(r["method"], r["path"]) for r in requests], [
            ("GET", "/healthz"), ("GET", "/login"), ("GET", "/entries"),
            ("POST", "/login"), ("POST", "/login"), ("GET", "/feeds"),
            ("GET", "/settings"), ("GET", "/api/v1/session"), ("GET", "/feeds"),
            ("GET", "/logout"), ("POST", "/logout"), ("GET", "/feeds"),
            ("GET", "/api/v1/session"), ("POST", "/login"), ("GET", "/feeds")])
        self.assertEqual(requests[3]["origin"], "http://127.0.0.1:1")
        self.assertEqual(requests[4]["origin"], f"http://127.0.0.1:{port}")
        self.assertEqual(requests[4]["form"]["next"], ["/feeds"])
        self.assertEqual(requests[8]["cookie"], "rssr_web_session=fixture-token-1")
        self.assertEqual(requests[10]["form"], {"csrf": ["fixture-csrf-1"]})
        self.assertEqual(requests[11]["cookie"], "rssr_web_session=fixture-token-1")
        self.assertEqual(requests[12]["cookie"], "")
        self.assertEqual(requests[14]["cookie"], "rssr_web_session=fixture-token-2")
        self.assertEqual(self.report()["schema_version"], 1)
        self.no_auth_tree(port)
        self.assertIn("auth fixture listening", (self.log / "rssr-web.log").read_text())
        self.assertNotIn("auth fixture listening", (self.log / "rssr-web-auth-smoke.log").read_text())

    def test_web_auth_ascii_curl_files_and_caller_path(self):
        port = self.auth_fixture()
        real_curl = shutil.which("curl")
        self.assertIsNotNone(real_curl)
        # Exercise a relative curl path while keeping the mock cargo service on its absolute PATH.
        caller_dir = "tools/caller"
        curl_tools = self.root / caller_dir
        curl_tools.mkdir()
        shutil.copy2(FIXTURE, curl_tools / ("curl" + SUFFIX))
        trace = self.root / "curl-calls.txt"
        caller_tools = str(curl_tools) if WINDOWS else caller_dir
        self.env.update(FIXTURE_REAL_CURL=real_curl, FIXTURE_CURL_TRACE=str(trace),
                        PATH=caller_tools + os.pathsep + self.env["PATH"])
        if WINDOWS:
            # As in the existing caller-tools test, seed Bash's own PATH after
            # MSYS imports/prepends native paths. The nested Bash must preserve it.
            startup = self.root / "caller-bash-env"
            startup.write_text(f'unset BASH_ENV\nexport PATH="{caller_dir}:$PATH"\n', encoding="utf-8")
            self.env["BASH_ENV"] = startup.as_posix()
        self.run_cli("--web-auth-only", "--web-port", str(port))
        calls = trace.read_text(encoding="utf-8").splitlines()
        # Readiness and all 14 requests must honor the selected caller curl.
        self.assertGreaterEqual(len(calls), 15)
        for line in calls:
            self.assertEqual(line.count("\t"), 1, "interleaved curl trace")
            self.assertTrue(line.split("\t")[1].startswith("[") and line.endswith("]"))
        self.assertEqual(sum('"-D"' in line for line in calls), 14)
        self.assertIn("rssr_web_session", (self.log / "rssr-web.cookies").read_text())
        for name in ["login", "entries", "login-foreign", "login-post", "feeds",
                     "settings", "api-session", "session-replay", "logout-page", "logout", "revoked",
                     "api-unauthenticated", "relogin", "relogin-probe"]:
            self.assertTrue((self.log / f"rssr-web-{name}.headers").is_file())
        self.no_auth_tree(port)

    @unittest.skipIf(WINDOWS, "Unix process-group grace")
    def test_web_auth_grace_survives_leader_exit_with_stubborn_leaf(self):
        port = self.auth_fixture()
        self.env.update(AUTH_STUBBORN_LEAF="1", AUTH_SLOW_ATTEMPTS="30", AUTH_DELAY="60")
        proc = self.start("--web-auth-only", "--web-port", str(port))
        self.until(lambda: any(r["path"] == "/healthz" for r in self.auth_requests()), proc)
        service_pid = self.stage("web-auth")["pid"]
        leaf_pid = json.loads((self.root / "auth-pids.json").read_text())[1]
        started = time.monotonic()
        proc.send_signal(signal.SIGTERM)
        # Cargo/root may exit immediately. Its stubborn grandchild must still
        # receive the full grace; early leader exit must not skip group cleanup.
        self.until(lambda: not alive(service_pid))
        self.assertTrue(alive(leaf_pid))
        self.assertEqual(proc.wait(timeout=8), 143)
        self.assertGreaterEqual(time.monotonic() - started, 1.5)
        self.assertEqual(self.stage("web-auth")["status"], "interrupted")
        self.no_auth_tree(port)

    def test_web_auth_slow_readiness_and_bad_redirect(self):
        port = self.auth_fixture()
        self.env.update(AUTH_SLOW_ATTEMPTS="1", AUTH_DELAY="1.2")
        self.run_cli("--web-auth-only", "--web-port", str(port))
        self.no_auth_tree(port)
        self.env["AUTH_BAD_REDIRECT"] = "1"
        port = free_port()
        self.run_cli("--web-auth-only", "--web-port", str(port), code=1)
        self.assertEqual(self.stage("web-auth")["status"], "failed")
        self.no_auth_tree(port)

    def test_web_auth_readiness_can_exceed_30_seconds(self):
        port = self.auth_fixture()
        self.env.update(AUTH_SLOW_ATTEMPTS="3", AUTH_DELAY="11")
        started = time.monotonic()
        result = subprocess.run(self.command("--web-auth-only", "--web-port", str(port)),
                                env=self.env, capture_output=True, timeout=55)
        self.assertEqual(result.returncode, 0, result.stderr.decode(errors="replace"))
        self.assertGreater(time.monotonic() - started, 30)
        self.assertLess(time.monotonic() - started, 50)
        requests = self.auth_requests()
        self.assertEqual(sum(r["path"] == "/healthz" for r in requests), 4)
        self.no_auth_tree(port)

    def test_web_auth_cancel_hung_request_and_tree(self):
        port = self.auth_fixture()
        self.env.update(AUTH_SLOW_ATTEMPTS="30", AUTH_DELAY="60")
        proc = self.start("--web-auth-only", "--web-port", str(port), unread=True)
        self.until(lambda: any(r["path"] == "/healthz" for r in self.auth_requests()), proc)
        if WINDOWS:
            console_event(proc.pid, 0)
        else:
            proc.send_signal(signal.SIGTERM)
        self.assertEqual(proc.wait(timeout=8), 130 if WINDOWS else 143)
        self.assertEqual(self.stage("web-auth")["status"], "interrupted")
        self.no_auth_tree(port)

    def test_web_auth_unread_assertion_output_and_descendants(self):
        self.env.update(HOLD_STAGE="web-auth", FIXTURE_PORT=str(free_port()), NOISY="1")
        proc = self.start("--web-auth-only", "--web-port", str(free_port()), unread=True)
        self.until(lambda: (self.root / "noise-ready").exists(), proc)
        service_pid = self.stage("web-auth")["pid"]
        if WINDOWS:
            console_event(proc.pid, 1)
        else:
            proc.send_signal(signal.SIGTERM)
        self.assertEqual(proc.wait(timeout=8), 130 if WINDOWS else 143)
        self.no_tree()
        self.until(lambda: not alive(service_pid))
        self.assertGreater((self.log / "rssr-web-auth-smoke.log").stat().st_size, 4 * 1024 * 1024)

    def test_web_auth_service_exits_during_assertions(self):
        port = self.auth_fixture()
        self.env["AUTH_EXIT_DURING_ASSERTIONS"] = "1"
        result = subprocess.run(self.command("--web-auth-only", "--web-port", str(port)),
                                env=self.env, capture_output=True, timeout=25)
        # A closed TCP response is empty-reply (52) on Unix or reset (56) on
        # Windows. Preserve whichever error curl actually emitted.
        self.assertIn(result.returncode, [52, 56])
        output = (self.log / "rssr-web-auth-smoke.log").read_text()
        self.assertIn(f"curl: ({result.returncode})", output)
        self.assertEqual(self.stage("web-auth")["exit_code"], result.returncode)
        self.assertEqual(self.stage("web-auth")["status"], "failed")
        self.no_auth_tree(port)


if __name__ == "__main__":
    print(f"Acceptance artifacts: {RUN}", flush=True)
    unittest.main(argv=[sys.argv[0], *remaining], verbosity=2)

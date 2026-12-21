"""Build a separate emulator probe from HEAD. Never inject delays into the checkout or release APK."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import tarfile

from host import DRIVERS, ROOT, checkout, run, sha


def insert_after(path, needle, extra):
    text = path.read_text()
    if text.count(needle) != 1:
        raise ValueError(f"expected one {needle!r} in {path.name}")
    path.write_text(text.replace(needle, needle + extra))


def export_source(work, commit):
    work.mkdir(parents=True, exist_ok=False)
    with subprocess.Popen(["git", "archive", commit], cwd=ROOT, stdout=subprocess.PIPE) as archive:
        with tarfile.open(fileobj=archive.stdout, mode="r|") as files:
            files.extractall(work, filter="data")
        if archive.wait():
            raise RuntimeError("cannot export startup fixture")

    # Hold only the first resume on Tao's thread. The Activity and WebView keep
    # running. Both events must actually be enqueued before this hold ends.
    main = work / "crates/rssr-app/src/main.rs"
    insert_after(main, "let mut activity_destroyed = false;", "\n    let mut first_resume = true;")
    insert_after(main, ".with_custom_event_handler(move |event, _| match event {", """
            Event::Resumed if first_resume => {
                first_resume = false;
                let context = ndk_context::android_context();
                // The host owns both JNI handles throughout this callback.
                let vm = unsafe { jni::JavaVM::from_raw(context.vm().cast()) }.unwrap();
                let mut env = vm.attach_current_thread().unwrap();
                let activity = unsafe { jni::objects::JObject::from_raw(context.context().cast()) };
                env.call_method(&activity, "awaitStartupOverlap", "()V", &[]).unwrap();
            }""")


def build(work, target):
    env = dict(os.environ, CARGO_TARGET_DIR=str(work / "target"))
    subprocess.run(["dx", "build", "--platform", "android", "--package", "rssr-app", "--target",
                    target, "--release", "--locked", "--debug-symbols", "false"], cwd=work, env=env, check=True)
    project = work / "target/dx/rssr-app/release/android/app"
    module = project / "app"
    kotlin = module / "src/main/kotlin/dev/dioxus/main"
    # Give the diagnostic APK its own sandbox. Report only a fixed marker
    # after dispatch, never the IPC body, URL or any article content.
    insert_after(module / "build.gradle.kts", 'applicationId = "io.github.develata.rssreader"',
                 '\n        applicationIdSuffix = ".startupoverlap"')
    insert_after(kotlin / "MainActivity.kt", "class MainActivity : WryActivity() {", """
    object Probe {
        val focus = java.util.concurrent.CountDownLatch(1)
        val initialize = java.util.concurrent.CountDownLatch(1)
    }

    @Keep
    fun awaitStartupOverlap() {
        check(android.os.Looper.myLooper() != android.os.Looper.getMainLooper())
        android.util.Log.i("RSSR", "rssr-probe-hold")
        val unit = java.util.concurrent.TimeUnit.SECONDS
        val ready = Probe.focus.await(10, unit) && Probe.initialize.await(10, unit)
        android.util.Log.i("RSSR", if (ready) "rssr-probe-release" else "rssr-probe-timeout")
    }
""")
    insert_after(kotlin / "WryActivity.kt", "focus(hasFocus)", """
        if (hasFocus) {
            android.util.Log.i("RSSR", "rssr-probe-focus")
            MainActivity.Probe.focus.countDown()
        }""")
    insert_after(kotlin / "Ipc.kt", "this.ipc(webViewClient.currentUrl, m)", """
            if (m.startsWith("{\\"method\\":\\"initialize\\"")) {
                android.util.Log.i("RSSR", "rssr-probe-initialize")
                MainActivity.Probe.initialize.countDown()
            }""")
    subprocess.run([project / "gradlew", ":app:assembleDebug", "--console=plain"], cwd=project, env=env, check=True)
    return module / "build/outputs/apk/debug/app-debug.apk"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--target", choices=["aarch64-linux-android", "x86_64-linux-android"], required=True)
    args = parser.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=False)
    commit = checkout()
    export_source(out / "source", commit)
    apk = build(out / "source", args.target)
    (out / "probe.json").write_text(json.dumps({"commit": commit, "apk": sha(apk)}, indent=2))
    run("node", DRIVERS / "android_startup_overlap.cjs", args.serial, out, apk)


if __name__ == "__main__":
    main()

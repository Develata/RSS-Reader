"""Prepare the unmodified, R8-optimized APK with a throwaway signing key for the emulator."""
import os
from pathlib import Path
import subprocess
import tempfile

from host import run, sha

PACKAGE = "io.github.develata.rssreader"


def sign_for_emulator(unsigned, signed):
    tools = Path(os.environ.get("ANDROID_SDK_ROOT") or os.environ["ANDROID_HOME"]) / "build-tools/34.0.0"
    badging = subprocess.check_output([tools / "aapt", "dump", "badging", unsigned], text=True)
    if not badging.startswith("package: name='" + PACKAGE + "'") or "application-debuggable" in badging:
        raise ValueError("expected the production application ID and a non-debuggable release APK")
    with tempfile.TemporaryDirectory() as tmp:
        key = Path(tmp) / "acceptance.p12"
        run("keytool", "-genkeypair", "-keystore", key, "-storepass", "android", "-keypass", "android",
            "-alias", "acceptance", "-keyalg", "RSA", "-keysize", "2048", "-validity", "2",
            "-dname", "CN=RSS Reader Emulator")
        signer = tools / "apksigner"
        run(signer, "sign", "--ks", key, "--ks-pass", "pass:android", "--v4-signing-enabled", "false", "--out", signed, unsigned)
        run(signer, "verify", signed)


def check_r8(outputs):
    mapping = outputs / "mapping/release/mapping.txt"
    seeds = set((mapping.parent / "seeds.txt").read_text().splitlines())
    for signature in ("void finishReaderTask()", "void requestThemeCssExport(java.lang.String,java.lang.String)",
                      "void requestThemeCssImport(long,int)", "void cancelThemeCssImport(long)"):
        if "dev.dioxus.main.MainActivity: " + signature not in seeds:
            raise ValueError("R8 did not retain the JNI entry point: " + signature)
    return sha(mapping)


def package_release(project, out):
    run(project / "gradlew", "-p", project, ":app:assembleRelease", "--console=plain")
    outputs = project / "app/build/outputs"
    mapping = check_r8(outputs)
    apk = out / "release.apk"
    sign_for_emulator(outputs / "apk/release/app-release-unsigned.apk", apk)
    return {"apk": sha(apk), "mapping": mapping}

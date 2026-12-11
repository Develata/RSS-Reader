#!/usr/bin/env bash
# Boot a fresh AVD in the job's temporary directory; keep every other ADB target untouched.
set -euo pipefail
: "${ANDROID_HOME:?}" "${RUNNER_TEMP:?}"
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH"
export ANDROID_AVD_HOME
ANDROID_AVD_HOME="$(mktemp -d "$RUNNER_TEMP/rssr-avd.XXXXXX")"
image="system-images;android-35;google_apis;x86_64"
if [[ ! -c /dev/kvm ]]; then echo "Android UI requires a KVM runner" >&2; exit 1; fi
if [[ ! -w /dev/kvm ]]; then sudo setfacl -m "u:$(id -un):rw" /dev/kvm; fi
sdkmanager "platform-tools" "emulator" "$image"
adb version
avdmanager create avd -n rssr-ci -k "$image" --device pixel_5 < /dev/null
if adb devices | awk '{print $1}' | grep -qx emulator-5572; then echo "emulator port occupied" >&2; exit 1; fi
"$ANDROID_HOME/emulator/emulator" -avd rssr-ci -port 5572 -no-window -no-audio -no-boot-anim -no-snapshot \
    -gpu swiftshader_indirect -memory 3072 > "$RUNNER_TEMP/rssr-emulator.log" 2>&1 &
emu_pid=$!
trap 'kill "$emu_pid" 2>/dev/null || true; wait "$emu_pid" 2>/dev/null || true' EXIT
for ((attempt=0; attempt<120; attempt++)); do
    kill -0 "$emu_pid" || { tail -40 "$RUNNER_TEMP/rssr-emulator.log"; exit 1; }
    boot="$(adb -s emulator-5572 shell getprop sys.boot_completed 2>/dev/null || true)"
    if [[ "${boot//$'\r'/}" == 1 ]]; then break; fi
    sleep 2
done
[[ "${boot//$'\r'/}" == 1 ]]
adb -s emulator-5572 shell input keyevent KEYCODE_WAKEUP
adb -s emulator-5572 shell wm dismiss-keyguard
python3 scripts/native_ui/host.py android --serial emulator-5572 "$@"

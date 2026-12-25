"""Recheck an installed empty-library Android test APK, without installing or resetting it."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

from host import DRIVERS, ROOT

sys.path.insert(0, str(ROOT / 'scripts'))
from android_ui_evidence import active_task, release_home_tree, removed


def verify_exit(data, task):
    first = removed(data['removed'], data, task)
    delay = data['recheckDelayMs']
    if type(delay) is not int or delay < 1500 or removed(data['rechecked'], data, task) != first:
        raise ValueError('missing or inconsistent delayed exit verification')
    return {**first, 'recheckDelayMs': delay}


def verify(directory, package, digest, previous):
    data = json.loads((directory / 'round.json').read_bytes())
    identity = data['identity']
    label = 'release-home'
    if ('error' in data or identity['package'] != package or identity['artifactSha256'] != digest
            or data['launches'][label]['launch']['launchState'] != 'COLD'
            or str(data['launches'][label]['launch']['pid']) != str(identity['pid'])):
        raise ValueError('unexpected APK or incomplete cold launch')
    task = active_task(data['task'], package)
    if previous and (previous['task'] == task or previous['pid'] == identity['pid']):
        raise ValueError('expected a new reader task and process')
    return {**verify_exit(data, task), 'homeSha256': release_home_tree(data, directory, label)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--serial', required=True)
    parser.add_argument('--package', required=True)
    parser.add_argument('--sha256', required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    rounds = []
    for label in ['initial', 'reopened']:
        directory = output / label
        subprocess.run(['node', DRIVERS / 'android_installed_relaunch.cjs', args.serial,
                        args.package, args.sha256, directory], cwd=ROOT, check=True)
        rounds.append(verify(directory, args.package, args.sha256, rounds[0] if rounds else None))
    summary = {'package': args.package, 'apk': args.sha256, 'rounds': rounds}
    (output / 'verified.json').write_text(json.dumps(summary, indent=2) + '\n')
    print(json.dumps(summary))


if __name__ == '__main__':
    main()
